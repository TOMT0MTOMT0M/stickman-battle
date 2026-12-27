//! Hop sous rollback (spec 017, critère 12 et tâche 8). Sans réseau : une session de test de
//! synchronisation, puis des prédictions fausses jouées à la main.
//!
//! **`SyncTestSession`.** Les manches écrites de `hop/pilot.rs` à 2, 5 et 8 joueurs, entières et
//! 60 pas de plus, avec des retours en arrière de 2 et de 7 pas. Les moments qui comptent
//! (`EVENTS`) sont lus de dehors, dans les vues d'une partie jouée d'une traite ; le journal de la
//! session dit quels pas chaque retour a rejoués, et chaque moment doit l'avoir été.
//!
//! **Prédiction fausse.** `SyncTestSession` n'appelle jamais le prédicteur (ADR 0007). Ici, depuis
//! un pas confirmé `c`, la partie est sauvegardée et joue jusqu'à 8 pas où le joueur local a ses
//! vraies entrées et les autres la prédiction de `HeldPredictor`, tirée de leur entrée du pas `c`
//! (tout est vide avant le premier pas) ; cette branche est jetée, la sauvegarde rechargée, et les
//! mêmes pas rejoués avec les vraies entrées. Tout passe par `apply_requests`, comme en ligne.
//!
//! - Pas rejoués : la somme de la partie jouée d'une traite, à chaque pas.
//! - Branche prédite : ce que la spec dit toujours juste (« En ligne », tableau « Attendre ? »)
//!   l'est à chaque pas : les lasers, la mort subite, le corps et l'élimination du joueur local,
//!   `over_at`, et le classement d'une fin qui n'est pas la fin de sûreté.
//! - Le test ne passe pas à vide : il compte les éliminations, les places et les pas E que la
//!   prédiction avait faux.
//!
//! Le même essai se refait autour de la fin de sûreté (`LATE_ROUNDS`), où une chute fausse et la
//! fin de la manche tiennent dans la même prédiction.

mod common;
#[path = "../../sb_sim/tests/hop/pilot.rs"]
mod pilot;

use common::duel::Logged;
use common::sync::{SyncSettings, assert_not_idle, delayed, run_sync_test};
use common::{advance, load, save};
use ggrs::{Frame, GameStateCell, GgrsRequest, InputPredictor, InputStatus};
use pilot::{Fault, ROUNDS, Round, round_inputs};
use sb_net::{HeldPredictor, INPUT_DELAY, MAX_PREDICTION, NetInput, apply_requests};
use sb_sim::{Beam, BeamView, Hop, MiniGame, StepInput};

/// Steps played after the end of the round, where only the step goes on.
const AFTER_OVER: usize = 60;

/// A round longer than this is stuck.
const MAX_STEPS: u32 = 12_000;

/// Safety end of a versus round (spec 017, « Réglages »).
const SAFETY_END: usize = 10_800;

const BEAMS: [Beam; 2] = [Beam::Low, Beam::High];

/// A round played straight through, with the inputs as a session with `INPUT_DELAY` gives them.
struct Straight {
    round: Round,
    /// What the players give: `given[i]` is played at step `i + 1 + INPUT_DELAY`.
    given: Vec<Vec<StepInput>>,
    /// `received[i]`: inputs of step `i + 1`.
    received: Vec<Vec<StepInput>>,
    /// `games[i]`: the game after `i` steps.
    games: Vec<Hop>,
    /// `sums[i]`: checksum after `i` steps.
    sums: Vec<u64>,
    over_at: usize,
}

impl Straight {
    fn play(round: &Round) -> Self {
        let delay = u32::try_from(INPUT_DELAY).unwrap();
        let after = u32::try_from(AFTER_OVER).unwrap();
        // The last `INPUT_DELAY` inputs are given to the session, never played.
        let (given, over_at) = round_inputs(round, delay, after + delay, MAX_STEPS);
        let over_at = over_at as usize;
        assert!(over_at != 0, "{round:?}: the round never ends");
        assert_eq!(given.len(), over_at + AFTER_OVER, "{round:?}");
        let received = delayed(&given, INPUT_DELAY);
        let mut game = Hop::new(round.players, round.game_seed);
        let mut games = vec![game.clone()];
        // Read in the game itself, never cloned nor loaded: a bad clone cannot hide here.
        let mut sums = vec![game.checksum()];
        for inputs in &received {
            game.advance(inputs);
            games.push(game.clone());
            sums.push(game.checksum());
        }
        assert_eq!(game.round_view().over_at as usize, over_at, "{round:?}");
        Straight {
            round: *round,
            given,
            received,
            games,
            sums,
            over_at,
        }
    }

    /// Last step played.
    fn end(&self) -> usize {
        self.received.len()
    }
}

// ---------------------------------------------------------------------------------------------
// The sync test.

const EVENTS: [&str; 11] = [
    "a beam enters",
    "a beam turns back",
    "a feint slows down",
    "a feint is over",
    "low pass",
    "high pass",
    "elimination",
    "step E",
    "closing",
    "over_at",
    "after the end",
];

/// Way of a beam from one pass to the next, in angle units.
const HALF_TURN: i32 = 2_048;

/// How fast a beam goes, next to the steady path between the same two passes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pace {
    Steady,
    Fast,
    Slow,
}

/// Reads, from the views alone, how one beam goes from its last pass to the next.
#[derive(Clone, Copy, Default)]
struct BeamReader {
    /// The pass this path starts from.
    from: u32,
    direction: i32,
    pace: Option<Pace>,
    feints: bool,
}

/// What a beam did in one step.
#[derive(Clone, Copy, Default)]
struct Moves {
    enters: bool,
    turns_back: bool,
    slows_down: bool,
    feint_over: bool,
}

impl BeamReader {
    fn step(&mut self, before: Option<BeamView>, now: Option<BeamView>) -> Moves {
        let mut moves = Moves::default();
        let Some(now) = now else {
            return moves;
        };
        let Some(before) = before else {
            moves.enters = true;
            return moves;
        };
        // An entry has no trick, and does not cover half a turn.
        if before.last_pass == 0 {
            return moves;
        }
        if before.last_pass != self.from {
            *self = BeamReader {
                from: before.last_pass,
                ..BeamReader::default()
            };
        }
        let covered = now.angle - now.prev_angle;
        let direction = covered.signum();
        if direction != 0 {
            moves.turns_back = self.direction == -direction;
            self.direction = direction;
        }
        // A feint goes at 160 %, then 40 %, then 100 % of the steady pace. Halfway between those,
        // well over the one unit that the divisions may move.
        let length = i32::try_from(before.next_pass - before.last_pass).unwrap();
        let tenths = covered.abs() * length * 10 / HALF_TURN;
        let pace = match tenths {
            13.. => Pace::Fast,
            7..=12 => Pace::Steady,
            _ => Pace::Slow,
        };
        if self.pace == Some(Pace::Fast) && pace == Pace::Slow {
            moves.slows_down = true;
            self.feints = true;
        }
        if self.feints && self.pace == Some(Pace::Slow) && pace == Pace::Steady {
            moves.feint_over = true;
        }
        self.pace = Some(pace);
        moves
    }
}

/// `events[i]`: what happens at step `i + 1` of a round, one bit per name of `EVENTS`.
fn events(run: &Straight) -> Vec<u32> {
    let mut readers = [BeamReader::default(); 2];
    run.games
        .windows(2)
        .map(|pair| {
            let [before, now] = pair else { unreachable!() };
            let step = now.step();
            let (was, is) = (before.round_view(), now.round_view());
            let mut bits = 0;
            let mut set = |event: usize, on: bool| bits |= u32::from(on) << event;
            for (index, beam) in BEAMS.into_iter().enumerate() {
                let view = now.beam_view(beam);
                let moves = readers[index].step(before.beam_view(beam), view);
                set(0, moves.enters);
                // The beams stop with the round.
                let playing = was.over_at == 0;
                set(1, playing && moves.turns_back);
                set(2, playing && moves.slows_down);
                set(3, playing && moves.feint_over);
                set(4 + index, view.is_some_and(|view| view.last_pass == step));
            }
            set(6, is.survivors < was.survivors);
            set(7, is.decided_at == step);
            set(8, was.decided_at != 0 && was.over_at == 0);
            set(9, is.over_at == step);
            set(10, was.over_at != 0);
            bits
        })
        .collect()
}

fn named(counts: [usize; EVENTS.len()]) -> String {
    EVENTS
        .iter()
        .zip(counts)
        .map(|(name, count)| format!("{name}: {count}"))
        .collect::<Vec<_>>()
        .join(", ")
}

// Critère 12 : une manche entière sous `SyncTestSession`, sans un écart de somme, et des retours
// en arrière qui ont rejoué chaque moment de `EVENTS`.
fn sync_test_passes(players: usize) {
    let round = ROUNDS.iter().find(|r| r.players == players).unwrap();
    let run = Straight::play(round);
    let truth = events(&run);
    let happened = std::array::from_fn(|event| {
        let steps = truth.iter().filter(|&&bits| bits & (1 << event) != 0);
        steps.count()
    });
    println!(
        "Hop, {players} players, {} steps, over at {}; steps with each event: {}",
        run.end(),
        run.over_at,
        named(happened)
    );

    for check_distance in [2, 7] {
        let settings = SyncSettings {
            players,
            check_distance,
            input_delay: INPUT_DELAY,
        };
        let context = format!("Hop, {settings:?}");
        let (mut game, log) = Logged::new(run.games[0].clone());
        let session = run_sync_test(&mut game, settings, &run.given)
            .unwrap_or_else(|failure| panic!("{context}: {failure:?}"));
        assert_not_idle(&session, settings, run.end(), &context);
        assert!(
            session.inputs == run.received,
            "{context}: inputs received by the game"
        );
        let log = log.borrow();
        for (pass, sums) in [
            ("first", session.sums.clone()),
            ("last", log.last.iter().map(|(_, sum)| *sum).collect()),
        ] {
            assert_eq!(sums.len(), run.end(), "{context}: {pass} pass");
            let wrong = sums.iter().zip(&run.sums[1..]).position(|(a, b)| a != b);
            assert_eq!(wrong, None, "{context}: {pass} pass, step with another sum");
        }
        assert_eq!(&game.game, run.games.last().unwrap(), "{context}");

        // For each event, the rollbacks that replayed a step where it happens.
        let rollbacks = log.rollbacks();
        let crossed = std::array::from_fn(|event| {
            rollbacks
                .iter()
                .filter(|rollback| {
                    truth[rollback.from as usize - 1..rollback.to as usize]
                        .iter()
                        .any(|bits| bits & (1 << event) != 0)
                })
                .count()
        });
        println!(
            "{context}: {} rollbacks; through each event: {}",
            rollbacks.len(),
            named(crossed)
        );
        for (name, count) in EVENTS.iter().zip(crossed) {
            assert!(count > 0, "{context}: no rollback through \"{name}\"");
        }
    }
}

#[test]
fn sync_test_passes_on_a_whole_round_of_2() {
    sync_test_passes(2);
}

#[test]
fn sync_test_passes_on_a_whole_round_of_5() {
    sync_test_passes(5);
}

#[test]
fn sync_test_passes_on_a_whole_round_of_8() {
    sync_test_passes(8);
}

// ---------------------------------------------------------------------------------------------
// The wrong predictions.

/// What the predicted branches had wrong, then corrected. One count per branch and per fact.
#[derive(Clone, Copy, Debug, Default)]
struct Corrected {
    branches: usize,
    /// Predicted steps with another checksum than the true one.
    divergent_steps: usize,
    /// Another player predicted out, really in play.
    false_eliminations: usize,
    /// Another player predicted in play, really out.
    missed_eliminations: usize,
    /// Places, the one of the local player included.
    places: usize,
    own_places: usize,
    /// E predicted, not reached; reached, not predicted.
    false_ends: usize,
    missed_ends: usize,
    /// Predicted steps where the round is over: `over_at` was right at each of them.
    steps_over: usize,
    /// Branches that showed a wrong ranking, at the safety end.
    rankings: usize,
    /// Those of `rankings` that showed a round already decided, with one survivor or none, while
    /// several players really hold until the safety end.
    rankings_decided: usize,
}

impl Corrected {
    fn add(&mut self, other: Corrected) {
        let Corrected {
            branches,
            divergent_steps,
            false_eliminations,
            missed_eliminations,
            places,
            own_places,
            false_ends,
            missed_ends,
            steps_over,
            rankings,
            rankings_decided,
        } = other;
        self.branches += branches;
        self.divergent_steps += divergent_steps;
        self.false_eliminations += false_eliminations;
        self.missed_eliminations += missed_eliminations;
        self.places += places;
        self.own_places += own_places;
        self.false_ends += false_ends;
        self.missed_ends += missed_ends;
        self.steps_over += steps_over;
        self.rankings += rankings;
        self.rankings_decided += rankings_decided;
    }
}

fn frame(step: usize) -> Frame {
    Frame::try_from(step).unwrap()
}

/// Plays `run` as `local` lives it online, from the confirmed step `from` to the end: branches of
/// `MAX_PREDICTION` predicted steps, each one thrown away and replayed with the true inputs.
fn play_online(run: &Straight, local: usize, from: usize) -> Corrected {
    let players = run.round.players;
    let mut corrected = Corrected::default();
    let mut game = run.games[from].clone();
    let mut confirmed = from;
    while confirmed < run.end() {
        let last = run.end().min(confirmed + MAX_PREDICTION);
        // As GGRS: predicted once from the last input received, then repeated.
        let guess: Vec<NetInput> = match confirmed.checked_sub(1) {
            Some(index) => run.received[index]
                .iter()
                .map(|&input| HeldPredictor::predict(NetInput::from(input)))
                .collect(),
            None => vec![NetInput::default(); players],
        };
        let cell = GameStateCell::default();
        apply_requests(&mut game, players, vec![save(&cell, frame(confirmed))]).unwrap();
        corrected.add(predicted_branch(run, local, &mut game, &guess, last));

        let mut requests = vec![load(&cell, frame(confirmed))];
        for step in confirmed + 1..=last {
            requests.push(advance(&run.received[step - 1]));
            apply_requests(&mut game, players, std::mem::take(&mut requests)).unwrap();
            assert_eq!(
                game.checksum(),
                run.sums[step],
                "replay of step {step} from step {confirmed}, slot {local} local, {:?}",
                run.round
            );
        }
        confirmed = last;
    }
    assert_eq!(&game, run.games.last().unwrap(), "{:?}", run.round);
    corrected
}

/// Plays `game` to the step `last`, the other players following `guess`, and compares each step to
/// the true one: what the spec says always right has to be, the rest is counted when wrong.
fn predicted_branch(
    run: &Straight,
    local: usize,
    game: &mut Hop,
    guess: &[NetInput],
    last: usize,
) -> Corrected {
    let players = run.round.players;
    let confirmed = game.step() as usize;
    let mut corrected = Corrected {
        branches: 1,
        ..Corrected::default()
    };
    // One bit per slot.
    let [mut falsely_out, mut missed_out] = [0_u32; 2];
    let [mut place, mut own_place, mut false_end, mut missed_end] = [false; 4];
    let [mut ranking, mut ranking_decided] = [false; 2];
    for step in confirmed + 1..=last {
        let inputs = (0..players)
            .map(|slot| {
                if slot == local {
                    let input = NetInput::from(run.received[step - 1][slot]);
                    (input, InputStatus::Confirmed)
                } else {
                    (guess[slot], InputStatus::Predicted)
                }
            })
            .collect();
        apply_requests(game, players, vec![GgrsRequest::AdvanceFrame { inputs }]).unwrap();

        let truth = &run.games[step];
        let case = || {
            format!(
                "step {step} predicted from step {confirmed}, slot {local} local, {:?}\n\
                 predicted inputs: {:?}\ntrue inputs: {:?}",
                run.round,
                guess
                    .iter()
                    .map(|&input| StepInput::from(input))
                    .collect::<Vec<_>>(),
                &run.received[confirmed..step]
            )
        };
        for beam in BEAMS {
            let (seen, real) = (game.beam_view(beam), truth.beam_view(beam));
            assert!(
                seen == real,
                "{beam:?} beam {seen:?} != {real:?}, {}",
                case()
            );
        }
        let (seen, real) = (game.round_view(), truth.round_view());
        assert!(
            seen.sudden_death == real.sudden_death,
            "sudden death, {}",
            case()
        );
        assert!(
            seen.over_at == real.over_at,
            "{seen:?} != {real:?}, {}",
            case()
        );
        assert!(
            game.player_view(local) == truth.player_view(local),
            "local body, {}",
            case()
        );
        assert!(
            game.hopper_view(local).eliminated_at == truth.hopper_view(local).eliminated_at,
            "local elimination, {}",
            case()
        );
        if real.over_at != 0 {
            corrected.steps_over += 1;
            if game.ranking() != truth.ranking() {
                assert!(
                    real.over_at as usize == SAFETY_END,
                    "ranking before the safety end, {}",
                    case()
                );
                ranking = true;
                ranking_decided |= seen.decided_at != 0 && real.decided_at == 0;
            }
        }

        corrected.divergent_steps += usize::from(game.checksum() != run.sums[step]);
        for slot in 0..players {
            let (seen, real) = (game.hopper_view(slot), truth.hopper_view(slot));
            let out = |at: u32| u32::from(at != 0) << slot;
            falsely_out |= out(seen.eliminated_at) & !out(real.eliminated_at);
            missed_out |= out(real.eliminated_at) & !out(seen.eliminated_at);
            place |= seen.place != real.place;
            own_place |= slot == local && seen.place != real.place;
        }
        false_end |= seen.decided_at != 0 && real.decided_at == 0;
        missed_end |= seen.decided_at == 0 && real.decided_at != 0;
    }
    corrected.false_eliminations = falsely_out.count_ones() as usize;
    corrected.missed_eliminations = missed_out.count_ones() as usize;
    corrected.places = usize::from(place);
    corrected.own_places = usize::from(own_place);
    corrected.false_ends = usize::from(false_end);
    corrected.missed_ends = usize::from(missed_end);
    corrected.rankings = usize::from(ranking);
    corrected.rankings_decided = usize::from(ranking_decided);
    corrected
}

/// A whole round, each slot local in turn. The branches of two slots do not start at the same
/// steps.
fn wrong_predictions_are_corrected(players: usize) {
    let round = ROUNDS.iter().find(|r| r.players == players).unwrap();
    let run = Straight::play(round);
    let mut corrected = Corrected::default();
    for local in 0..players {
        corrected.add(play_online(&run, local, local));
    }
    println!("Hop, {players} players, whole round: {corrected:?}");
    assert!(corrected.false_eliminations > 0, "{corrected:?}");
    assert!(corrected.places > 0, "{corrected:?}");
    assert!(corrected.false_ends > 0, "{corrected:?}");
    // Each slot saw the end and what comes after it.
    assert_eq!(corrected.steps_over, players * (AFTER_OVER + 1));
}

#[test]
fn wrong_predictions_are_corrected_over_a_whole_round_of_2() {
    wrong_predictions_are_corrected(2);
}

#[test]
fn wrong_predictions_are_corrected_over_a_whole_round_of_5() {
    wrong_predictions_are_corrected(5);
}

#[test]
fn wrong_predictions_are_corrected_over_a_whole_round_of_8() {
    wrong_predictions_are_corrected(8);
}

/// Rounds that reach the safety end, for the predictions around it. The seeds are chosen (first 150
/// seeds read): a high pass 0 to 5 steps before the safety end, and players who crouch at the
/// last moment. The faults start at that very pass, so nobody could predict them.
const LATE_ROUNDS: [Round; 4] = [
    // Both hold. The high pass is at the safety end itself.
    Round {
        players: 2,
        game_seed: 90,
        faults: &[],
    },
    // Slot 1 falls 5 steps before: E is known, and `over_at` stays at the safety end.
    Round {
        players: 2,
        game_seed: 14,
        faults: &[(1, 10_795, Fault::Stands)],
    },
    Round {
        players: 5,
        game_seed: 2,
        faults: &[(1, 10_799, Fault::Stands)],
    },
    Round {
        players: 8,
        game_seed: 90,
        faults: &[(1, 10_800, Fault::Stands)],
    },
];

/// Confirmed step from which the predictions around the safety end start.
const LATE_FROM: usize = SAFETY_END - 100;

// Autour de la fin de sûreté, avec plusieurs survivants ou un seul : `over_at` reste juste dans
// chaque branche prédite, le classement non. Chaque emplacement est local à son tour, et les
// branches partent de chaque pas.
#[test]
fn wrong_predictions_are_corrected_around_the_safety_end() {
    let mut total = Corrected::default();
    let mut survivors = Vec::new();
    for round in &LATE_ROUNDS {
        let run = Straight::play(round);
        assert_eq!(run.over_at, SAFETY_END, "{round:?}");
        survivors.push(run.games[SAFETY_END].round_view().survivors);
        let mut corrected = Corrected::default();
        for local in 0..round.players {
            for phase in 0..MAX_PREDICTION {
                corrected.add(play_online(&run, local, LATE_FROM + phase));
            }
        }
        println!("Hop, {round:?}: {corrected:?}");
        assert!(corrected.false_eliminations > 0, "{round:?}: {corrected:?}");
        assert!(corrected.places > 0, "{round:?}: {corrected:?}");
        assert!(corrected.rankings > 0, "{round:?}: {corrected:?}");
        assert_eq!(
            corrected.steps_over,
            round.players * MAX_PREDICTION * (AFTER_OVER + 1),
            "{round:?}"
        );
        total.add(corrected);
    }
    assert_eq!(survivors, [2, 1, 4, 7]);
    assert!(total.missed_eliminations > 0, "{total:?}");
    assert!(total.own_places > 0, "{total:?}");
    assert!(total.false_ends > 0, "{total:?}");
    assert!(total.missed_ends > 0, "{total:?}");
    // A round that looks won, over and all, while two players really hold.
    assert!(total.rankings_decided > 0, "{total:?}");
}

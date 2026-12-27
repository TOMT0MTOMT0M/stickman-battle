//! Déterminisme du Duel au sabre (spec 003, critère 9), par l'interface publique seule : mêmes
//! graine et entrées, mêmes sommes ; clone au milieu puis reprise ; rollback ; et une partie
//! longue à sommes figées (tâche 4), la même sous Windows et Linux, en debug et en release.

use sb_sim::{
    Button, FighterAction, FighterView, Horizontal, MatchPhase, MiniGame, PlayerView, Pose,
    SIM_VERSION, Sabre, StepInput, Vertical,
};

const STEPS: u32 = 3600;

/// Test-only draw (SplitMix64, as in `determinism.rs`).
struct Draw(u64);

impl Draw {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u32) -> u32 {
        u32::try_from(((self.next_u64() >> 32) * u64::from(n)) >> 32).unwrap()
    }
}

/// A direction kept for a while, jump held, buttons tapped now and then: dashes, parries on
/// their own button (spec 005), rests and every move of the kit happen.
fn draw_input(draw: &mut Draw, last: StepInput) -> StepInput {
    let mut input = last;
    if draw.below(20) == 0 {
        input.direction.horizontal = [
            Horizontal::None,
            Horizontal::Left,
            Horizontal::Right,
            Horizontal::Right,
        ][draw.below(4) as usize];
    }
    if draw.below(40) == 0 {
        input.direction.vertical =
            [Vertical::None, Vertical::Up, Vertical::Down][draw.below(3) as usize];
    }
    if draw.below(8) == 0 {
        let down = !input.jump.held;
        input.jump = Button {
            pressed: down || draw.below(4) == 0,
            held: down,
        };
    } else {
        input.jump.pressed = draw.below(30) == 0;
    }
    input.action.pressed = draw.below(50) == 0;
    input.defense.pressed = draw.below(25) == 0;
    input.parry = if draw.below(40) == 0 {
        PRESSED
    } else {
        Button::default()
    };
    input
}

const PRESSED: Button = Button {
    pressed: true,
    held: true,
};

/// The inputs of `STEPS` steps for both players, drawn from `seed`.
fn drawn_inputs(seed: u64) -> Vec<[StepInput; 2]> {
    let mut draw = Draw(seed);
    let mut last = [StepInput::default(); 2];
    (0..STEPS)
        .map(|_| {
            for input in &mut last {
                *input = draw_input(&mut draw, *input);
            }
            last
        })
        .collect()
}

/// Plays `inputs` from the step of `game` to `last` included; checksum after each step.
fn play(game: &mut Sabre, inputs: &[[StepInput; 2]], last: u32) -> Vec<u64> {
    let mut sums = Vec::new();
    while game.step() < last {
        game.advance(&inputs[game.step() as usize]);
        sums.push(game.checksum());
    }
    sums
}

/// Everything the views show of a game, to compare two games through the public API.
fn views(game: &Sabre) -> ([PlayerView; 2], [FighterView; 2], sb_sim::MatchView) {
    (
        [game.player_view(0), game.player_view(1)],
        [game.fighter_view(0), game.fighter_view(1)],
        game.match_view(),
    )
}

// Mêmes graine et entrées : mêmes sommes à chaque pas sur 3 600 pas ; un clone pris au milieu
// reprend à l'identique ; une autre graine donne une autre somme dès le départ.
#[test]
fn same_seed_and_inputs_give_same_checksums() {
    let inputs = drawn_inputs(2026);
    let mut a = Sabre::new(2, 0x5eed_0003);
    let mut b = Sabre::new(2, 0x5eed_0003);
    let sums_a = play(&mut a, &inputs, STEPS);
    let sums_b = play(&mut b, &inputs, STEPS);
    assert_eq!(sums_a.len(), STEPS as usize);
    assert_eq!(sums_a, sums_b);
    assert_eq!(a, b);

    let mut game = Sabre::new(2, 0x5eed_0003);
    let head = play(&mut game, &inputs, STEPS / 2);
    let mut saved = game.clone();
    let tail = play(&mut game, &inputs, STEPS);
    assert_eq!(play(&mut saved, &inputs, STEPS), tail);
    assert_eq!([head, tail].concat(), sums_a);
    assert_eq!(views(&saved), views(&a));

    assert_ne!(
        Sabre::new(2, 1).checksum(),
        Sabre::new(2, 2).checksum(),
        "the seed is in the state"
    );
}

// Les entrées tirées font vraiment bouger les combattants : dashs, temps morts, combat.
#[test]
fn drawn_inputs_dash_and_rest() {
    let inputs = drawn_inputs(2026);
    let mut game = Sabre::new(2, 0x5eed_0003);
    let (mut dashes, mut rests, mut fighting) = (0, 0, 0);
    for step in 1..=STEPS {
        game.advance(&inputs[step as usize - 1]);
        fighting += u32::from(game.match_view().phase == MatchPhase::Fighting);
        for slot in 0..2 {
            let p = game.player_view(slot);
            dashes += u32::from(p.pose == Pose::Dash && p.pose_since == step);
            rests += u32::from(game.fighter_view(slot).dash_rest_left > 0);
        }
    }
    assert!(fighting >= STEPS / 2, "only {fighting} fighting steps");
    assert!(dashes >= 20, "only {dashes} dashes");
    assert!(rests >= 100, "only {rests} steps of rest");
}

// ---------------------------------------------------------------------------------------------
// Partie longue à sommes figées (tâche 4, critère 9). Le tirage ci-dessus donne peu de parades
// réussies et de chocs : celui-ci lit la partie (poursuite de l'adversaire, réactions aux
// préparations, attaques simultanées), et donne à chaque reprise du combat, de temps en temps, un
// combat passif (personne n'attaque) pour que le chrono aille au bout. Après la fin d'un match,
// `advance` ne fait plus qu'augmenter le pas (critère 25) : la partie longue enchaîne donc des
// matchs, chacun avec sa graine, et regarde chaque fin de match pendant `AFTER_OVER` pas.

/// Steps of the long run: 3 minutes of play, several matches.
const LONG_STEPS: u32 = 10_800;

/// Seed of the drawn inputs of the long run.
const LONG_DRAW_SEED: u64 = 2000;

/// Seed of the first match of the long run; the next ones take the following seeds.
const MATCH_SEED: u64 = 0x5eed_0004;

/// Steps played in the `Over` phase before the next match starts.
const AFTER_OVER: u32 = 60;

/// Odds, one in so many steps, of the drawn inputs: Action pressed, a parry pressed, a turn
/// towards the other fighter, both attacking at once, a reaction to an attack in preparation
/// (a parry); and one in so many fights, a passive fight, with no attack, until the next phase.
const ACTION_ODDS: u32 = 35;
const PARRY_ODDS: u32 = 60;
const CHASE_ODDS: u32 = 6;
const BOTH_ODDS: u32 = 40;
const REACT_ODDS: u32 = 8;
const PASSIVE_ODDS: u32 = 12;

/// Odds of an attack at each step when the other fighter is within `CLOSE_PX`, out of a
/// passive fight.
const CLOSE_ODDS: u32 = 6;
const CLOSE_PX: i32 = 140;

/// Matches played one after the other: `AFTER_OVER` steps after the end of a match, the next
/// one starts, with the next seed. Compared and cloned as a whole, as a rollback would.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Matches {
    game: Sabre,
    /// Matches over before the current one.
    played: u64,
    /// Steps played by all the matches.
    steps: u32,
}

impl Matches {
    fn new() -> Self {
        Self {
            game: Sabre::new(2, MATCH_SEED),
            played: 0,
            steps: 0,
        }
    }

    fn advance(&mut self, inputs: &[StepInput; 2]) {
        let m = self.game.match_view();
        if m.phase == MatchPhase::Over && self.game.step() + 1 >= m.phase_since + AFTER_OVER {
            self.played += 1;
            self.game = Sabre::new(2, MATCH_SEED + self.played);
        }
        self.game.advance(inputs);
        self.steps += 1;
    }
}

/// The drawn inputs of the long run, which read the game.
struct Reader {
    draw: Draw,
    last: [StepInput; 2],
    /// `phase_since` of the phase the temper was drawn for.
    segment: u32,
    passive: bool,
}

impl Reader {
    fn new(seed: u64) -> Self {
        Self {
            draw: Draw(seed),
            last: [StepInput::default(); 2],
            segment: u32::MAX,
            passive: false,
        }
    }

    /// The inputs of the next step of `game`.
    fn inputs(&mut self, game: &Sabre) -> [StepInput; 2] {
        let m = game.match_view();
        if m.phase_since != self.segment {
            self.segment = m.phase_since;
            self.passive = self.draw.below(PASSIVE_ODDS) == 0;
        }
        // The sudden death is fought.
        if m.sudden_death {
            self.passive = false;
        }
        for slot in 0..2 {
            let mut input = draw_input(&mut self.draw, self.last[slot]);
            input.action.pressed = !self.passive && self.draw.below(ACTION_ODDS) == 0;
            input.parry = if self.draw.below(PARRY_ODDS) == 0 {
                PRESSED
            } else {
                Button::default()
            };
            let me = game.player_view(slot).pos.x;
            let other = game.player_view(1 - slot).pos.x;
            // Close to the other one, out of a passive fight: now and then, stand and attack.
            if !self.passive && (other - me).abs() < CLOSE_PX * 256 {
                if self.draw.below(2) == 0 {
                    input.direction.horizontal = Horizontal::None;
                }
                input.action.pressed |= self.draw.below(CLOSE_ODDS) == 0;
            }
            if !self.passive && self.draw.below(CHASE_ODDS) == 0 {
                input.direction.horizontal = match other.cmp(&me) {
                    std::cmp::Ordering::Greater => Horizontal::Right,
                    std::cmp::Ordering::Less => Horizontal::Left,
                    std::cmp::Ordering::Equal => Horizontal::None,
                };
            }
            // Now and then, against an attack in preparation, a parry facing the other one (a
            // parry from behind never parries, spec 005). Since spec 005, there is no guard to
            // set: the vertical direction changes nothing in the rules.
            let toward = match game.player_view(1 - slot).pos.x.cmp(&me) {
                std::cmp::Ordering::Greater => Horizontal::Right,
                std::cmp::Ordering::Less => Horizontal::Left,
                std::cmp::Ordering::Equal => Horizontal::None,
            };
            let other = game.fighter_view(1 - slot);
            if other.action == FighterAction::Preparation && self.draw.below(REACT_ODDS) == 0 {
                input.parry = PRESSED;
                input.direction.horizontal = toward;
            }
            self.last[slot] = input;
        }
        // Now and then, both attack at the same step.
        if !self.passive && self.draw.below(BOTH_ODDS) == 0 {
            for input in &mut self.last {
                input.action.pressed = true;
            }
        }
        self.last
    }
}

/// The long run drawn from `seed`: its inputs, the checksum after each step, and the end.
fn long_run(seed: u64) -> (Vec<[StepInput; 2]>, Vec<u64>, Matches) {
    let mut reader = Reader::new(seed);
    let mut matches = Matches::new();
    let mut inputs = Vec::new();
    let mut sums = Vec::new();
    for _ in 0..LONG_STEPS {
        let step = reader.inputs(&matches.game);
        matches.advance(&step);
        inputs.push(step);
        sums.push(matches.game.checksum());
    }
    (inputs, sums, matches)
}

/// Plays `inputs` from the step of `matches` to `last` included; checksum after each step.
fn replay(matches: &mut Matches, inputs: &[[StepInput; 2]], last: u32) -> Vec<u64> {
    let mut sums = Vec::new();
    while matches.steps < last {
        matches.advance(&inputs[matches.steps as usize]);
        sums.push(matches.game.checksum());
    }
    sums
}

/// FNV-1a 64 of the checksums of a run, little-endian bytes, one after the other (as in
/// `determinism.rs`).
fn digest(sums: &[u64]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in sums.iter().flat_map(|sum| sum.to_le_bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Frozen values of the long run, for `SIM_VERSION` 14 (the same as for 11, the parry window of 14 steps and draw seed 2000: the flat arena keeps its sums, spec 016):
/// checksum of the state after the last step, `digest` of the checksums, one per step, and the
/// matches over. The same on Windows and Linux, in debug and in release (criterion 9). Version 3
/// was recorded again without a bump by spec 005, tasks 4 (a single guard) and 5 (no replacement
/// after a touch, invincibility), as its criterion 19 allows.
///
/// After a change of the rules of the sabre duel (bump `SIM_VERSION`, ADR 0002 and ADR 0009
/// point 9), the failure message of `long_run_is_deterministic_and_frozen` prints the new
/// values to copy here; the procedure of `SIM_VERSION` then records the frozen replays of
/// `sb_replay` again, `sabre.sbr` included.
const FROZEN_SABRE_RUN: (u64, u64, u64) = (0xf52f_ad4a_97cd_862f, 0x4ca5_01b2_a496_6f6e, 3);

// Critère 9 et tests attendus : deux exécutions identiques de la partie longue (entrées tirées
// en lisant la partie, mêmes entrées, mêmes sommes, même état) ; les mêmes entrées, passées par
// le format compact (`to_bits`, `from_bits`) et rejouées seules, redonnent les mêmes sommes ;
// clone au milieu, suite, restauration et reprise ; rollback : une partie sauvegardée au milieu
// joue 120 pas d'une autre branche, est écrasée par la sauvegarde et reprend à l'identique. Enfin
// la somme du dernier état, l'empreinte des sommes et le nombre de matchs finis sont figés.
#[test]
fn long_run_is_deterministic_and_frozen() {
    let (inputs, sums, end) = long_run(LONG_DRAW_SEED);
    let (inputs_b, sums_b, end_b) = long_run(LONG_DRAW_SEED);
    assert_eq!(sums.len(), LONG_STEPS as usize);
    assert_eq!(inputs, inputs_b);
    assert_eq!(sums, sums_b);
    assert_eq!(end, end_b);

    let inputs: Vec<[StepInput; 2]> = inputs
        .iter()
        .map(|step| step.map(|input| StepInput::from_bits(input.to_bits()).unwrap()))
        .collect();
    let mut game = Matches::new();
    assert_eq!(replay(&mut game, &inputs, LONG_STEPS), sums);
    assert_eq!(game, end);

    let middle = LONG_STEPS / 2;
    let mut game = Matches::new();
    let head = replay(&mut game, &inputs, middle);
    let saved = game.clone();
    let tail = replay(&mut game, &inputs, LONG_STEPS);
    assert_eq!([&head[..], &tail[..]].concat(), sums);
    let mut restored = saved.clone();
    assert_eq!(replay(&mut restored, &inputs, LONG_STEPS), tail);
    assert_eq!(restored, end);

    // Rollback: the live game plays another branch, then the save is loaded into it.
    let (other, _, _) = long_run(LONG_DRAW_SEED + 1);
    let mut live = Matches::new();
    replay(&mut live, &inputs, middle);
    let save = live.clone();
    let branch = replay(&mut live, &other, middle + 120);
    assert_ne!(branch, tail[..120], "the branch must differ");
    assert_eq!(save, saved, "the branch moved the save");
    live.clone_from(&save);
    assert_eq!(replay(&mut live, &inputs, LONG_STEPS), tail);
    assert_eq!(live, end);

    assert_eq!(
        SIM_VERSION, 14,
        "new simulation version: freeze the new values below"
    );
    let actual = (end.game.checksum(), digest(&sums), end.played);
    assert_eq!(
        actual, FROZEN_SABRE_RUN,
        "the long run of the sabre duel changed. These sums also depend on the test \
         harness of this file (draw_input, Reader, AFTER_OVER, MATCH_SEED): if only the \
         harness changed, copy the new sums without bumping SIM_VERSION. If the simulation \
         changed on purpose (SIM_VERSION bumped), copy into FROZEN_SABRE_RUN: (0x{:016x}, 0x{:016x}, {})",
        actual.0, actual.1, actual.2
    );
}

/// What the long run goes through, counted from the views.
#[derive(Debug, Default)]
struct Seen {
    touches: u32,
    parried: u32,
    missed_parries: u32,
    /// Counted once per fighter.
    clashes: u32,
    rounds_on_touch: u32,
    rounds_on_clock: u32,
    drawn_rounds: u32,
    sudden_deaths: u32,
    matches_over: u32,
    /// Invincibilities given after a touch (spec 005 criterion 16), counted once per fighter.
    invincibilities: u32,
    /// Attacks whose active steps ended, with no touch and no clash, while the other fighter was
    /// invincible (spec 005 criterion 16): in reach or not, the views do not say.
    attacks_on_invincible: u32,
    /// Steps at which the walls moved (spec 009 criterion 5).
    wall_advances: u32,
}

// La partie longue n'est pas à vide : elle traverse des touches, des parades réussies et ratées,
// des chocs (plus de bloc depuis la spec 005), des manches gagnées par les touches et au chrono, une mort
// subite et des fins de match. Les compteurs sont lus dans les vues, pas après pas. La manche
// nulle (deux touches au même pas) ne peut plus arriver en jouant depuis la spec 005 (deux coups
// vivants font toujours un choc) : elle est couverte par les tests unitaires
// (`games/sabre/tests/rounds.rs`), sur un état posé à la main. La graine du tirage
// (`LONG_DRAW_SEED`) a été choisie parmi celles qui traversent tout le reste (2050 depuis la
// spec 005, tâche 5, qui ajoute les invincibilités après une touche et des attaques pendant
// l'invincibilité de l'autre ; 2020 depuis la spec 009, tâche 1 : avec l'étourdi figé, la
// glissade du choc et l'invincibilité perdue en attaquant, 2050 ne donnait plus qu'une parade
// réussie et aucune mort subite ; 2003 depuis la spec 009, tâche 6 : avec la parade ratée immobile,
// 2020 ne donnait plus qu'une parade réussie ; 2029 depuis la spec 009, tâche 2 : avec les murs
// qui se rapprochent, 2003 ne donnait plus aucune manche gagnée au chrono ;
// 2000 depuis la fenêtre de parade de 14 pas, `SIM_VERSION` 11 : 2029 ne donnait plus que 16
// touches, aucune mort subite et une seule fin de match). Elle traverse aussi l'avance des murs
// (1 200 pas d'avance en tout).
#[test]
fn long_run_goes_through_every_rule() {
    let (seen, matches) = seen_in(LONG_DRAW_SEED);
    println!("{seen:?}, {} matches over", matches.played);
    assert!(goes_through_every_rule(&seen), "{seen:?}");
    let last_over = matches.game.match_view().phase == MatchPhase::Over;
    assert_eq!(
        u64::from(seen.matches_over),
        matches.played + u64::from(last_over)
    );
}

/// The long run drawn from `seed` goes through every rule, counted in `seen`.
fn goes_through_every_rule(seen: &Seen) -> bool {
    seen.touches >= 20
        && seen.parried >= 2
        && seen.missed_parries >= 10
        && seen.clashes >= 2
        && seen.rounds_on_touch >= 3
        && seen.rounds_on_clock >= 1
        && seen.sudden_deaths >= 1
        && seen.matches_over >= 2
        && seen.invincibilities >= 10
        && seen.attacks_on_invincible >= 1
        && seen.wall_advances >= 1
}

/// What the long run drawn from `seed` goes through, read in the views step by step, and the
/// matches at its end. Checks the ranking at each step.
fn seen_in(seed: u64) -> (Seen, Matches) {
    let (inputs, _, _) = long_run(seed);
    let mut matches = Matches::new();
    let mut seen = Seen::default();
    for step in &inputs {
        let played = matches.played;
        let before_match = matches.game.match_view();
        let before: Vec<FighterView> = (0..2).map(|s| matches.game.fighter_view(s)).collect();
        let walls_before = matches.game.walls_view().advance_steps;
        matches.advance(step);
        let game = &matches.game;
        let t = game.step();
        let m = game.match_view();
        seen.wall_advances += u32::from(game.walls_view().advance_steps > walls_before);
        let after: Vec<FighterView> = (0..2).map(|s| game.fighter_view(s)).collect();
        for (slot, (was, v)) in before.iter().zip(&after).enumerate() {
            seen.invincibilities += u32::from(was.invincible_left == 0 && v.invincible_left > 0);
            let other = (&before[1 - slot], &after[1 - slot]);
            seen.attacks_on_invincible += u32::from(
                was.action == FighterAction::Active
                    && v.action == FighterAction::Recovery
                    && v.clashed_at != t
                    && other.0.invincible_left > 0
                    && other.1.hit_at != t,
            );
        }
        for v in &after {
            seen.touches += u32::from(v.hit_at == t);
            seen.parried += u32::from(v.parried_at == t);
            seen.clashes += u32::from(v.clashed_at == t);
            seen.missed_parries +=
                u32::from(v.action == FighterAction::ParryMissed && v.action_since == t);
        }
        if matches.played != played {
            continue;
        }
        let won = |views: &[FighterView]| views.iter().map(|v| u32::from(v.rounds_won)).sum();
        let (won_before, won_after): (u32, u32) = (won(&before), won(&after));
        match before_match.phase {
            MatchPhase::HitStop if won_after > won_before => seen.rounds_on_touch += 1,
            MatchPhase::HitStop
                if m.phase != MatchPhase::HitStop
                    && (before_match.sudden_death
                        || before.iter().any(|v| v.touches_left == 0)) =>
            {
                seen.drawn_rounds += 1;
            }
            MatchPhase::Fighting if won_after > won_before => seen.rounds_on_clock += 1,
            _ => {}
        }
        seen.sudden_deaths += u32::from(m.sudden_death && !before_match.sudden_death);
        seen.matches_over +=
            u32::from(m.phase == MatchPhase::Over && before_match.phase != MatchPhase::Over);
        if m.phase == MatchPhase::Over {
            let ranking = game.ranking();
            assert!(ranking == [1, 2] || ranking == [2, 1], "{ranking:?}");
        } else {
            assert!(game.ranking().is_empty());
        }
    }
    (seen, matches)
}

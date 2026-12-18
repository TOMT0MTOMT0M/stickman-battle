//! Deux `DuelSession` reliées par le transport en mémoire (spec 003, critères 30 à 34), sur le
//! bac à sable à 2 joueurs, avec les entrées tirées et les réglages de l'ADR 0010 (délai
//! d'entrée de 2 images, 8 images de prédiction). Conduite : `common/duel.rs`.
//!
//! Chaque combinaison synchronise les deux sessions, puis joue jusqu'à ce que chaque bout ait
//! simulé `CHECKED_STEPS + MAX_PREDICTION` pas, pour que ses `CHECKED_STEPS` premiers pas soient
//! confirmés. Puis :
//!
//! - critère 32 : sur ces pas, les deux bouts ont reçu les entrées tirées décalées de 2 images
//!   (l'entrée vide aux pas 1 et 2) et ont les sommes d'une partie jouée d'une traite avec
//!   elles ;
//! - critère 31, retard de 3 tours ou plus : chaque bout a rechargé et rejoué au moins une fois,
//!   et au moins une somme de premier passage diffère de la somme confirmée du même pas ;
//! - critère 33, à chaque appel : au plus une entrée prise d'avance sur les pas simulés, et les
//!   entrées reçues sont exactement les entrées tirées, donc aucun appui perdu ni doublé ;
//! - critère 34 : à chaque appel, les pas de `take_confirmed` suivent les précédents et vont
//!   exactement jusqu'où GGRS les dit confirmés (`common/duel.rs`). À la fin, les suites
//!   (entrées, somme) des deux bouts sont égales entre elles sur leur partie commune et à la
//!   partie jouée d'une traite ; enregistrées par `sb_replay` jusqu'au même pas, elles donnent
//!   deux fichiers égaux octet pour octet, qui se rejouent à l'identique. Avec un retard de
//!   3 tours ou plus, l'enregistrement du premier passage du même match (entrées et sommes au
//!   moment où chaque pas a été simulé pour la première fois) ne se rejoue pas à l'identique.
//!
//! La perte n'est mise qu'une fois les deux bouts synchronisés : pendant la poignée de main,
//! GGRS ne relance une demande perdue qu'après 200 ms d'horloge réelle, ce qui rendrait le test
//! lent. En jeu, une perte est presque toujours couverte par le message suivant (GGRS renvoie
//! toutes les entrées non acquittées) ; sinon la conduite attend la relance de GGRS.

mod common;

use std::time::{Duration, Instant};

use common::duel::{Behaviour, Duel};
use common::sync::{delayed, straight_sums};
use common::{DRAWN_SEED, DRAWN_STEPS, drawn_inputs};
use sb_net::transport::memory::LinkSettings;
use sb_net::{INPUT_DELAY, MAX_PREDICTION};
use sb_replay::{
    DEFAULT_CHECKPOINT_INTERVAL, GameSetup, Header, Recorder, Replay, Verdict, play_back,
};
use sb_sim::{ArenaId, Sandbox, StepInput};

const GAME_SEED: u64 = 0x5eed_0006;

/// Seed of the losses and jitter of the memory link.
const LINK_SEED: u64 = 0x0003_0006;

/// Steps checked against a game played straight through: one minute of play.
const CHECKED_STEPS: usize = DRAWN_STEPS;

/// Steps each side simulates, so that the checked ones are confirmed (`common/duel.rs`).
const TARGET_STEPS: u32 = (CHECKED_STEPS + MAX_PREDICTION) as u32;

/// Real time after which a combination is declared stuck.
const DEADLINE: Duration = Duration::from_secs(120);

/// Most tours allowed for the handshake. GGRS needs 5 round trips, each of `2 × (delay + 1)`
/// tours at most here: 70 tours with a delay of 6, well under this ceiling.
const SYNC_TOURS: usize = 200;

fn sandbox(arena: ArenaId) -> Sandbox {
    Sandbox::new(2, GAME_SEED, arena)
}

/// Enough drawn inputs for each side: one per frame, a side being at most one frame ahead of
/// its steps and stopping at `TARGET_STEPS`.
fn inputs() -> Vec<Vec<StepInput>> {
    drawn_inputs(DRAWN_SEED, 2, TARGET_STEPS as usize + 1)
}

/// Inputs and checksums of the checked steps, from a game played straight through.
fn truth(arena: ArenaId, inputs: &[Vec<StepInput>]) -> (Vec<Vec<StepInput>>, Vec<u64>) {
    let (mut expected, mut sums) = whole_truth(arena, inputs);
    expected.truncate(CHECKED_STEPS);
    sums.truncate(CHECKED_STEPS);
    (expected, sums)
}

/// Inputs and checksums of every step the drawn inputs reach, from a game played straight
/// through: beyond any step a side simulates.
fn whole_truth(arena: ArenaId, inputs: &[Vec<StepInput>]) -> (Vec<Vec<StepInput>>, Vec<u64>) {
    let expected = delayed(inputs, INPUT_DELAY);
    let sums = straight_sums(&mut sandbox(arena), &expected);
    (expected, sums)
}

/// The replay of `steps`, `(inputs, checksum)` of steps 1, 2… in order, for the game of this
/// file in `arena`.
fn record<'a>(arena: ArenaId, steps: impl IntoIterator<Item = (&'a [StepInput], u64)>) -> Replay {
    let header = Header {
        game: GameSetup::Sandbox { arena },
        players: 2,
        seed: GAME_SEED,
        checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
    };
    let mut recorder = Recorder::new(header).unwrap();
    for (index, (inputs, sum)) in steps.into_iter().enumerate() {
        let step = u32::try_from(index + 1).unwrap();
        recorder.record(step, inputs, sum).unwrap();
    }
    recorder.finish()
}

/// Critère 34, after a combination: the confirmed steps of both sides against each other and
/// against the truth, their replays, and, if `mispredicted`, the replay of the first pass.
fn assert_confirmed_replays(
    duel: &Duel<Sandbox>,
    arena: ArenaId,
    mispredicted: bool,
    context: &str,
) {
    let (expected, sums) = whole_truth(arena, &duel.inputs);
    let confirmed = [&duel.sides[0].confirmed, &duel.sides[1].confirmed];
    let common = confirmed[0].len().min(confirmed[1].len());
    assert!(
        common >= CHECKED_STEPS,
        "{context}: {common} steps in common"
    );
    for (slot, steps) in confirmed.iter().enumerate() {
        for (index, step) in steps.iter().enumerate() {
            assert_eq!(step.step as usize, index + 1, "{context}: side {slot}");
            assert_eq!(
                (&step.inputs, step.checksum),
                (&expected[index], sums[index]),
                "{context}: side {slot}, step {} against the game played straight through",
                step.step
            );
        }
    }
    assert_eq!(confirmed[0][..common], confirmed[1][..common], "{context}");

    // Recorded up to the same step: two equal files, which play back identically.
    let files = confirmed.map(|steps| {
        record(
            arena,
            steps[..common]
                .iter()
                .map(|step| (step.inputs.as_slice(), step.checksum)),
        )
        .to_bytes()
    });
    assert!(files[0] == files[1], "{context}: the two files differ");
    let replay = Replay::from_bytes(&files[0]).unwrap();
    assert_eq!(replay.step_count() as usize, common, "{context}");
    assert_eq!(play_back(&replay), Ok(Verdict::Identical), "{context}");

    // Contre-preuve : le premier passage du même match, enregistré jusqu'au même pas, ne se
    // rejoue pas à l'identique. Ses entrées sont en partie des prédictions, et ses sommes
    // celles des états prédits du moment.
    if mispredicted {
        for (slot, side) in duel.sides.iter().enumerate() {
            let log = side.log.borrow();
            let first = &log.first[..common];
            assert!(
                first
                    .iter()
                    .zip(&expected)
                    .any(|((inputs, _), want)| inputs != want),
                "{context}: side {slot} predicted every input right"
            );
            let replay = record(
                arena,
                first.iter().map(|(inputs, sum)| (inputs.as_slice(), *sum)),
            );
            let replay = Replay::from_bytes(&replay.to_bytes()).unwrap();
            assert!(
                matches!(play_back(&replay), Ok(Verdict::Diverged(_))),
                "{context}: side {slot}, the first pass plays back {:?}",
                play_back(&replay)
            );
        }
    }
}

/// Synchronizes and plays one combination, then checks criteria 31 to 33.
fn play_combination(arena: ArenaId, delay_tours: u32, loss_percent: u8) {
    let context = format!("{arena:?}, delay {delay_tours} tours, loss {loss_percent} %");
    let started = Instant::now();
    let inputs = inputs();
    let (expected, sums) = truth(arena, &inputs);
    let settings = LinkSettings {
        delay_tours,
        ..LinkSettings::default()
    };
    let mut duel = Duel::new(sandbox(arena), inputs, settings, LINK_SEED);

    let sync_tours = duel.synchronize(SYNC_TOURS);
    let sent_at_sync = duel.link.stats().sent;
    duel.link.set_settings(LinkSettings {
        loss_percent,
        ..settings
    });
    duel.play_until(TARGET_STEPS, DEADLINE, |_| [Behaviour::Play; 2]);

    duel.assert_confirmed_steps(&expected, &sums, &context);
    assert_confirmed_replays(&duel, arena, delay_tours >= 3, &context);
    let divergent = [0, 1].map(|slot| duel.divergent_steps(slot, &sums));
    let stats = duel.link.stats();
    eprintln!(
        "{context}: synchronized in {sync_tours} tours, {} tours in all, {:?}; \
         side 0 {:?}, {} divergent steps; side 1 {:?}, {} divergent steps; link {stats:?}",
        duel.link.tour(),
        started.elapsed(),
        duel.sides[0].stats,
        divergent[0],
        duel.sides[1].stats,
        divergent[1],
    );

    if delay_tours >= 3 {
        for (slot, side) in duel.sides.iter().enumerate() {
            assert!(
                side.stats.rollbacks > 0,
                "{context}: side {slot} never rolled back"
            );
            assert!(side.stats.replayed >= side.stats.rollbacks);
            assert!(
                divergent[slot] > 0,
                "{context}: side {slot} never had a wrong first pass, the test proves nothing"
            );
        }
    }
    if loss_percent > 0 {
        let sent = stats.sent - sent_at_sync;
        let lost = stats.lost;
        assert!(
            lost * 100 >= sent * u64::from(loss_percent) / 2
                && lost * 100 <= sent * u64::from(loss_percent) * 2,
            "{context}: {lost} lost out of {sent} sent in game"
        );
    }
}

// Critères 30 à 34 : retard de 0, 3 et 6 tours sans perte, dans l'arène et sur la piste.
#[test]
fn no_delay_in_the_arena() {
    play_combination(ArenaId::TestArena, 0, 0);
}

#[test]
fn no_delay_on_the_track() {
    play_combination(ArenaId::TestTrack, 0, 0);
}

#[test]
fn delay_of_3_tours_in_the_arena() {
    play_combination(ArenaId::TestArena, 3, 0);
}

#[test]
fn delay_of_3_tours_on_the_track() {
    play_combination(ArenaId::TestTrack, 3, 0);
}

#[test]
fn delay_of_6_tours_in_the_arena() {
    play_combination(ArenaId::TestArena, 6, 0);
}

#[test]
fn delay_of_6_tours_on_the_track() {
    play_combination(ArenaId::TestTrack, 6, 0);
}

// Critères 30 à 34 : retard de 3 tours et 10 % de perte, dans l'arène.
#[test]
fn delay_of_3_tours_and_10_percent_loss_in_the_arena() {
    play_combination(ArenaId::TestArena, 3, 10);
}

// Critère 33 : fenêtre de prédiction pleine. Le bout 1 se fige (aucun appel) deux fois 40 tours ;
// le bout 0 continue d'appeler `advance`. Il remplit sa fenêtre : ses appels rendent `Ok` sans
// nouveau pas, GGRS ne prend que la première entrée de l'image bloquée et ignore les suivantes,
// et il n'a jamais plus de `MAX_PREDICTION + INPUT_DELAY` pas d'avance. Puis le bout 1 repart,
// rattrape, et les vérifications du critère 32 passent : aucun appui perdu ni doublé.
#[test]
fn a_full_prediction_window_takes_each_local_input_once() {
    let arena = ArenaId::TestArena;
    let inputs = inputs();
    let (expected, sums) = truth(arena, &inputs);
    let settings = LinkSettings {
        delay_tours: 3,
        ..LinkSettings::default()
    };
    let mut duel = Duel::new(sandbox(arena), inputs.clone(), settings, LINK_SEED);
    duel.synchronize(SYNC_TOURS);

    let frozen = |tour: usize| (300..340).contains(&tour) || (1500..1540).contains(&tour);
    duel.play_until(TARGET_STEPS, DEADLINE, |tour| {
        if frozen(tour) {
            [Behaviour::Play, Behaviour::Idle]
        } else {
            [Behaviour::Play; 2]
        }
    });

    let [side_0, side_1] = [&duel.sides[0].stats, &duel.sides[1].stats];
    eprintln!(
        "full window: side 0 {side_0:?}; side 1 {side_1:?}; max lead {} steps",
        duel.max_lead
    );
    assert!(
        side_0.blocked >= 2 * 20,
        "side 0 blocked {} times, expected its window full during both freezes",
        side_0.blocked
    );
    assert!(side_0.inputs_refused > 0);
    assert!(
        side_0.inputs_refused <= side_0.blocked,
        "an input is refused only on a blocked frame"
    );
    let lead = (MAX_PREDICTION + INPUT_DELAY) as u32;
    assert!(
        duel.max_lead <= lead,
        "lead of {} steps, beyond the prediction window",
        duel.max_lead
    );
    assert!(
        duel.max_lead >= MAX_PREDICTION as u32,
        "the window never filled"
    );
    assert!(
        side_1.rollbacks > 0,
        "side 1 corrected its predictions when it came back"
    );

    duel.assert_confirmed_steps(&expected, &sums, "full window");
    for (slot, side) in duel.sides.iter().enumerate() {
        let simulated = side.log.borrow().simulated;
        assert_eq!(
            simulated,
            side.stats.new_steps + side.stats.replayed,
            "side {slot}: every simulated step is a new one or a replayed one"
        );
    }
    let traps = duel.sides[0].traps;
    assert!(
        traps >= side_0.blocked,
        "side 0 got {traps} traps while blocked"
    );
    // Aucun appui perdu ni doublé, compté bouton par bouton pour l'emplacement de chaque bout.
    for (slot, side) in duel.sides.iter().enumerate() {
        let log = side.log.borrow();
        let presses = |inputs: &mut dyn Iterator<Item = StepInput>| {
            inputs.fold([0; 3], |count, input| {
                [
                    count[0] + usize::from(input.jump.pressed),
                    count[1] + usize::from(input.action.pressed),
                    count[2] + usize::from(input.defense.pressed),
                ]
            })
        };
        let received = presses(&mut log.last[..CHECKED_STEPS].iter().map(|(i, _)| i[slot]));
        let given = presses(
            &mut inputs[..CHECKED_STEPS - INPUT_DELAY]
                .iter()
                .map(|i| i[slot]),
        );
        assert_eq!(received, given, "side {slot}: presses received and given");
        assert!(given.iter().all(|&count| count > 0));
    }
}

// Critère 33 : `advance` rend le compte exact de ce qu'il a simulé. Chaque pas simulé par le
// jeu est soit un nouveau pas, soit un pas rejoué, et il y a un nouveau pas par pas atteint. Sur
// la piste, avec un retard de 4 tours et du désordre (critère 29), 300 pas.
#[test]
fn advance_reports_new_steps_and_replays_consistently() {
    let inputs = drawn_inputs(DRAWN_SEED ^ 1, 2, 400);
    let settings = LinkSettings {
        delay_tours: 4,
        jitter_tours: 2,
        ..LinkSettings::default()
    };
    let mut duel = Duel::new(sandbox(ArenaId::TestTrack), inputs, settings, LINK_SEED);
    duel.synchronize(SYNC_TOURS);
    duel.play_until(300, DEADLINE, |_| [Behaviour::Play; 2]);
    for (slot, side) in duel.sides.iter().enumerate() {
        let log = side.log.borrow();
        assert_eq!(
            side.stats.new_steps,
            side.step() as usize,
            "side {slot}: one new step per step"
        );
        assert_eq!(
            log.simulated,
            side.stats.new_steps + side.stats.replayed,
            "side {slot}: every simulated step is a new one or a replayed one"
        );
        assert!(side.stats.replayed > 0, "side {slot}");
    }
}

// Critère 34 : l'image confirmée n'est retenue qu'à un `advance`, jamais pendant un `poll`
// (ADR 0010). Tous les 150 pas, le bout 1 se fige 6 tours, pendant lesquels le bout 0 joue en
// prédisant ses entrées ; puis le bout 0 ne fait que `poll` pendant 30 tours, pendant que le
// bout 1 joue jusqu'à remplir sa fenêtre. À la fin de la pause, toutes les entrées du bout 1
// jusqu'à l'image courante du bout 0 sont arrivées : GGRS les compte comme confirmées, mais
// les pas du bout 0 qui les avaient prédites n'ont pas encore été rejoués. `take_confirmed` n'en
// rend aucun ; au moins une fois sur l'ensemble des pauses, l'un d'eux porte encore une
// prédiction fausse, ce qu'une lecture pendant le `poll` aurait enregistré. Au `advance`
// suivant, le bout 0 rejoue et rend ces pas, conformes à la partie jouée d'une traite.
#[test]
fn confirmed_steps_are_never_taken_at_a_poll() {
    let arena = ArenaId::TestArena;
    let inputs = inputs();
    let (expected, sums) = whole_truth(arena, &inputs);
    let settings = LinkSettings {
        delay_tours: 3,
        ..LinkSettings::default()
    };
    let mut duel = Duel::new(sandbox(arena), inputs, settings, LINK_SEED);
    duel.synchronize(SYNC_TOURS);

    let mut pauses = 0;
    let mut wrong_at_a_pause = 0;
    while duel.sides[0].step() < 3000 {
        duel.play_until(duel.sides[0].step() + 150, DEADLINE, |_| {
            [Behaviour::Play; 2]
        });
        for _ in 0..6 {
            duel.tour([Behaviour::Play, Behaviour::Idle]);
        }
        // `tour` checks that no step comes out of a poll.
        for _ in 0..30 {
            duel.tour([Behaviour::Poll, Behaviour::Play]);
        }
        // Le bout 1 a rattrapé le bout 0 puis rempli sa fenêtre bien avant la fin de la pause :
        // ses entrées jusqu'à l'image courante du bout 0 sont parties plus de 3 tours avant, donc
        // arrivées. Pas de contrôle sur `in_flight` : GGRS envoie aussi des messages au rythme
        // de l'horloge réelle (maintien de la liaison, qualité), qui peuvent être en route.
        let side = &duel.sides[0];
        let step = side.step() as usize;
        assert!(
            duel.sides[1].step() as usize >= step + MAX_PREDICTION - INPUT_DELAY,
            "side 1 caught up and filled its window: steps {} and {step}",
            duel.sides[1].step()
        );
        let taken = side.confirmed.len();
        assert!(
            taken < step,
            "steps {} to {step} still to confirm",
            taken + 1
        );
        let log = side.log.borrow();
        let pending = &log.last[taken..step];
        let wrong = pending
            .iter()
            .zip(&expected[taken..step])
            .zip(&sums[taken..step])
            .any(|(((inputs, sum), want), want_sum)| inputs != want || sum != want_sum);
        drop(log);
        pauses += 1;
        wrong_at_a_pause += usize::from(wrong);

        duel.tour([Behaviour::Play, Behaviour::Poll]);
        let side = &duel.sides[0];
        assert!(
            side.confirmed.len() >= step,
            "the next advance confirms up to step {step}: {} taken",
            side.confirmed.len()
        );
    }
    duel.play_until(TARGET_STEPS, DEADLINE, |_| [Behaviour::Play; 2]);
    eprintln!("poll pauses: {pauses}, {wrong_at_a_pause} with a wrong step pending");
    assert!(
        wrong_at_a_pause > 0,
        "no pause left a wrong prediction pending, the test proves nothing"
    );
    let (checked, checked_sums) = truth(arena, &duel.inputs);
    duel.assert_confirmed_steps(&checked, &checked_sums, "poll pauses");
    assert_confirmed_replays(&duel, arena, true, "poll pauses");
}

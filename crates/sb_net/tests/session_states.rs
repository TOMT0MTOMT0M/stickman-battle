//! États d'une `DuelSession` (spec 003, critères 35 à 38 ; ADR 0010, points 2 et 3) : reprise
//! après un gel, interruption puis déconnexion, désynchronisation, ping et conseil d'attente.
//! Deux sessions reliées par le transport en mémoire ; conduite : `common/duel.rs`.
//!
//! Les délais de GGRS se mesurent en temps réel. Les tests passent des délais courts par
//! `DuelSettings` (interruption après 400 ms, déconnexion après 3 s quand le test l'attend) et
//! attendent chaque état sans durée fixe, jusqu'à une échéance large : aucun test ne dépend
//! d'une marge serrée. 400 ms, c'est le double de l'écart entre deux messages de maintien de
//! GGRS quand le jeu est bloqué ; 2,6 s séparent l'interruption de la déconnexion, pour qu'une
//! machine lente voie la première avant la seconde.

mod common;

use std::time::{Duration, Instant};

use common::duel::{Behaviour, Duel, in_game};
use common::sync::{delayed, straight_sums};
use common::{DRAWN_SEED, drawn_inputs};
use sb_net::transport::memory::{Cut, LinkSettings, MemoryLink};
use sb_net::{
    Advance, ConfirmedStep, DESYNC_INTERVAL, DuelSession, DuelSettings, INPUT_DELAY,
    MAX_PREDICTION, NetError, PeerId, SessionStatus,
};
use sb_sim::{ArenaId, MiniGame, Sandbox, StepInput};

const GAME_SEED: u64 = 0x5eed_0007;

/// Seed of the memory link (no loss nor jitter here: only its cuts matter).
const LINK_SEED: u64 = 0x0003_0007;

/// Most tours allowed for the handshake, as in `duel_session.rs`.
const SYNC_TOURS: usize = 200;

/// Real time after which a test is declared stuck: far beyond every delay it waits for.
const DEADLINE: Duration = Duration::from_secs(60);

/// Silence after which GGRS signals an interruption, in these tests.
const NOTIFY: Duration = Duration::from_millis(400);

/// Silence (or blocking) after which a disconnection is declared, in the tests that wait for it.
const SHORT_TIMEOUT: Duration = Duration::from_secs(3);

/// Steps played before a cut.
const BEFORE_CUT: u32 = 200;

/// Drawn inputs: one per frame and side, beyond any step reached here.
const INPUTS: usize = 3000;

fn sandbox() -> Sandbox {
    Sandbox::new(2, GAME_SEED, ArenaId::TestArena)
}

/// Settings of ADR 0010 with an interruption after `NOTIFY` and a disconnection after
/// `timeout`.
fn settings(timeout: Duration) -> DuelSettings {
    DuelSettings {
        disconnect_notify_delay: NOTIFY,
        disconnect_timeout: timeout,
        ..DuelSettings::default()
    }
}

/// Two synchronized sessions over the sandbox, with `settings`.
fn duel(settings: DuelSettings, inputs: usize) -> Duel<Sandbox> {
    let inputs = drawn_inputs(DRAWN_SEED, 2, inputs);
    let mut duel = Duel::with_settings(
        sandbox(),
        inputs,
        LinkSettings::default(),
        LINK_SEED,
        settings,
    );
    duel.synchronize(SYNC_TOURS);
    duel
}

/// Inputs and checksums of every step the drawn inputs of `duel` reach, from a game played
/// straight through.
fn truth(duel: &Duel<Sandbox>) -> (Vec<Vec<StepInput>>, Vec<u64>) {
    let expected = delayed(&duel.inputs, INPUT_DELAY);
    let sums = straight_sums(&mut sandbox(), &expected);
    (expected, sums)
}

/// Tours with `behaviours` until `done(duel)`, sleeping 1 ms after a tour that simulated
/// nothing: GGRS waits for its real-time clock. Returns the number of tours.
fn tour_until(
    duel: &mut Duel<Sandbox>,
    behaviours: [Behaviour; 2],
    what: &str,
    mut done: impl FnMut(&Duel<Sandbox>) -> bool,
) -> usize {
    let start = Instant::now();
    let mut tours = 0;
    while !done(duel) {
        if !duel.tour(behaviours) {
            std::thread::sleep(Duration::from_millis(1));
        }
        tours += 1;
        assert!(
            start.elapsed() < DEADLINE,
            "{what}: not reached after {tours} tours and {:?}, statuses {:?} and {:?}",
            start.elapsed(),
            duel.sides[0].session.status(),
            duel.sides[1].session.status()
        );
    }
    tours
}

fn interrupted(status: SessionStatus) -> bool {
    matches!(status, SessionStatus::Interrupted { .. })
}

/// Every step `take_confirmed` gave each side is the step of the game played straight through
/// (inputs and checksum): the two sides agree on their common part. Returns the steps taken
/// by each side.
fn assert_taken_steps_are_the_truth(duel: &Duel<Sandbox>, context: &str) -> [usize; 2] {
    let (expected, sums) = truth(duel);
    [0, 1].map(|slot| {
        let taken = &duel.sides[slot].confirmed;
        for step in taken {
            let index = step.step as usize - 1;
            assert_eq!(
                (&step.inputs, step.checksum),
                (&expected[index], sums[index]),
                "{context}: side {slot}, step {} taken",
                step.step
            );
        }
        taken.len()
    })
}

/// Critère 35, after a cut of `cut`: the sides in `silent` are interrupted by the silence of the
/// other one, the steps stop; once the link is back, both sides run again, play 600 more steps,
/// and everything confirmed is the game played straight through.
fn the_game_resumes_after(cut: Cut, silent: &[usize]) {
    let context = format!("{cut:?}");
    let mut duel = duel(settings(Duration::from_secs(60)), INPUTS);
    duel.play_until(BEFORE_CUT, DEADLINE, |_| [Behaviour::Play; 2]);

    duel.link.set_cut(cut);
    tour_until(&mut duel, [Behaviour::Play; 2], "interruption", |duel| {
        silent
            .iter()
            .all(|&slot| interrupted(duel.sides[slot].session.status()))
    });
    for &slot in silent {
        let status = duel.sides[slot].session.status();
        let SessionStatus::Interrupted {
            slot: other,
            remaining,
        } = status
        else {
            unreachable!()
        };
        assert_eq!(other, 1 - slot, "{context}: side {slot}");
        assert!(
            remaining <= Duration::from_secs(60) - NOTIFY,
            "{context}: side {slot}, {remaining:?} left"
        );
    }
    // La pause : fenêtres pleines, plus aucun pas.
    let steps = [duel.sides[0].step(), duel.sides[1].step()];
    for _ in 0..20 {
        assert!(
            !duel.tour([Behaviour::Play; 2]),
            "{context}: a step during the cut"
        );
    }
    assert_eq!(steps, [duel.sides[0].step(), duel.sides[1].step()]);

    duel.link.set_cut(Cut::None);
    tour_until(&mut duel, [Behaviour::Play; 2], "resumption", |duel| {
        duel.sides
            .iter()
            .all(|side| side.session.status() == SessionStatus::Running)
    });
    let target = steps[0].max(steps[1]) + 600;
    duel.play_until(target, DEADLINE, |_| [Behaviour::Play; 2]);

    let (expected, sums) = truth(&duel);
    let checked = target as usize + 1 - MAX_PREDICTION;
    duel.assert_confirmed_steps(&expected[..checked], &sums[..checked], &context);
    let taken = assert_taken_steps_are_the_truth(&duel, &context);
    assert!(
        taken.iter().all(|&count| count >= checked),
        "{context}: {taken:?}"
    );
}

// Critère 35 : coupure dans les deux sens, les deux bouts sont interrompus, puis la partie
// reprend et les sommes restent égales.
#[test]
fn the_game_resumes_after_a_cut_both_ways() {
    the_game_resumes_after(Cut::Both, &[0, 1]);
}

// Critère 35 : le bout 1 cesse de recevoir (l'autre sens reste ouvert). Il est interrompu par
// le silence ; le bout 0, qui reçoit toujours, par le blocage de sa fenêtre pleine. Puis la
// partie reprend.
#[test]
fn the_game_resumes_after_a_side_stopped_receiving() {
    the_game_resumes_after(Cut::Toward(PeerId(1)), &[0, 1]);
}

/// What a side was seen in, in order, without repeats: `Interrupted` counted once whatever its
/// remaining time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seen {
    Running,
    Interrupted,
    Disconnected,
}

/// Critère 36, after a cut of `cut`. Each side goes from `Running` to `Interrupted` then to
/// `Disconnected` of the other slot. The remaining time is above 0 at its first reading, at most
/// 2.6 s, and goes down with time. Then the game no longer advances: `advance` gives `Ok`
/// without a step nor an input taken, no step is confirmed any more, no ping. The steps given
/// before are those of the game played straight through. If `still_receiving` names a side, it
/// is interrupted while the other side is still in game: by its own blocking, not because the
/// other side fell silent after declaring its disconnection.
fn a_peer_cut_off_is_interrupted_then_disconnected(cut: Cut, still_receiving: Option<usize>) {
    let context = format!("{cut:?}");
    let mut duel = duel(settings(SHORT_TIMEOUT), INPUTS);
    duel.play_until(BEFORE_CUT, DEADLINE, |_| [Behaviour::Play; 2]);

    duel.link.set_cut(cut);
    let mut seen = [vec![Seen::Running], vec![Seen::Running]];
    let mut first_remaining: [Option<Duration>; 2] = [None; 2];
    let mut decreasing = [false; 2];
    let mut other_in_game = [false; 2];
    tour_until(&mut duel, [Behaviour::Play; 2], "disconnection", |duel| {
        for (slot, side) in duel.sides.iter().enumerate() {
            let other_playing = in_game(duel.sides[1 - slot].session.status());
            let now = match side.session.status() {
                SessionStatus::Running => Seen::Running,
                SessionStatus::Interrupted {
                    slot: other,
                    remaining,
                } => {
                    assert_eq!(other, 1 - slot, "{context}");
                    if first_remaining[slot].is_none() {
                        assert!(remaining > Duration::ZERO, "{context}: side {slot}");
                        assert!(
                            remaining <= SHORT_TIMEOUT - NOTIFY,
                            "{context}: side {slot}, {remaining:?} left"
                        );
                        first_remaining[slot] = Some(remaining);
                        other_in_game[slot] = other_playing;
                        // Le temps restant suit l'horloge, sans appel à la session.
                        std::thread::sleep(Duration::from_millis(100));
                        let SessionStatus::Interrupted {
                            remaining: later, ..
                        } = side.session.status()
                        else {
                            panic!("{context}: side {slot} left the interruption without a call")
                        };
                        decreasing[slot] = later < remaining;
                    }
                    Seen::Interrupted
                }
                SessionStatus::Disconnected { slot: other } => {
                    assert_eq!(other, 1 - slot, "{context}");
                    Seen::Disconnected
                }
                status => panic!("{context}: side {slot}, {status:?}"),
            };
            if seen[slot].last() != Some(&now) {
                seen[slot].push(now);
            }
        }
        seen.iter()
            .all(|seen| seen.last() == Some(&Seen::Disconnected))
    });
    for slot in 0..2 {
        assert_eq!(
            seen[slot],
            [Seen::Running, Seen::Interrupted, Seen::Disconnected],
            "{context}: side {slot}"
        );
        assert!(decreasing[slot], "{context}: side {slot}");
    }
    if let Some(slot) = still_receiving {
        assert!(
            other_in_game[slot],
            "{context}: side {slot} was interrupted only once the other side stopped"
        );
    }

    let steps = [duel.sides[0].step(), duel.sides[1].step()];
    let taken = assert_taken_steps_are_the_truth(&duel, &context);
    duel.link.set_cut(Cut::None);
    for _ in 0..20 {
        for (slot, side) in duel.sides.iter_mut().enumerate() {
            side.session.poll();
            assert_eq!(
                side.session.advance(StepInput::default()),
                Ok(Advance::default())
            );
            assert_eq!(side.session.take_confirmed(), Vec::new());
            assert_eq!(side.session.ping_ms(), None);
            assert_eq!(
                side.session.status(),
                SessionStatus::Disconnected { slot: 1 - slot }
            );
        }
        duel.link.next_tour();
    }
    assert_eq!(steps, [duel.sides[0].step(), duel.sides[1].step()]);
    assert_eq!(taken, assert_taken_steps_are_the_truth(&duel, &context));
    assert!(taken.iter().all(|&count| count as u32 >= BEFORE_CUT - 1));
}

// Critère 36 : coupure dans les deux sens, chaque bout cesse de recevoir.
#[test]
fn a_silent_peer_is_interrupted_then_disconnected_and_the_game_stops() {
    a_peer_cut_off_is_interrupted_then_disconnected(Cut::Both, None);
}

// Critère 36, coupure d'un seul sens : le bout 0 reçoit toujours (maintien, qualité, renvois),
// GGRS ne lui signale rien ; c'est le blocage de sa fenêtre pleine qui le fait passer à
// « interrompu » puis à « déconnecté » dans les mêmes délais (ADR 0010, point 3). Le bout 1,
// qui ne reçoit plus, passe par GGRS.
#[test]
fn a_side_that_still_receives_is_interrupted_then_disconnected_when_blocked() {
    a_peer_cut_off_is_interrupted_then_disconnected(Cut::Toward(PeerId(1)), Some(0));
}

/// Revue de la tâche 7a : le bout 0 cesse de recevoir et finit par déclarer le bout 1
/// déconnecté, en le lisant pendant un `advance` (`side_0` joue) ou pendant un `poll` (`side_0`
/// ne fait que recevoir). GGRS retire alors le bout 1 de son image confirmée ; la session
/// n'en rend aucun pas de plus, et le jeu ne bouge pas pendant l'appel qui lit la déconnexion.
/// Les pas rendus par les deux bouts restent ceux de la partie jouée d'une traite, donc égaux
/// sur leur partie commune, avant comme après.
fn taken_steps_agree_when_side_0_disconnects(side_0: Behaviour) {
    let context = format!("side 0 {side_0:?}");
    let mut duel = duel(settings(SHORT_TIMEOUT), INPUTS);
    duel.play_until(BEFORE_CUT, DEADLINE, |_| [Behaviour::Play; 2]);

    duel.link.set_cut(Cut::Toward(PeerId(0)));
    let start = Instant::now();
    loop {
        // Seuls les appels du bout 0 changent son état : l'appel qui lit la déconnexion est le
        // sien dans ce tour.
        let side = &duel.sides[0];
        let before = (side.step(), side.session.game().checksum());
        let progress = duel.tour([side_0, Behaviour::Play]);
        let side = &duel.sides[0];
        if side.session.status() == (SessionStatus::Disconnected { slot: 1 }) {
            let after = (side.step(), side.session.game().checksum());
            assert_eq!(after, before, "{context}: the game moved during that call");
            break;
        }
        if !progress {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(start.elapsed() < DEADLINE, "{context}: no disconnection");
    }
    let step = duel.sides[0].step();
    let taken = assert_taken_steps_are_the_truth(&duel, &context);
    // Le bout 0 joue encore : rien n'avance, rien n'est confirmé de plus.
    for _ in 0..30 {
        duel.tour([Behaviour::Play; 2]);
    }
    assert_eq!(duel.sides[0].step(), step, "{context}");
    let after = assert_taken_steps_are_the_truth(&duel, &context);
    assert_eq!(
        after[0], taken[0],
        "{context}: steps taken after the disconnection"
    );
    assert!(after[0] as u32 >= BEFORE_CUT - 1, "{context}: {after:?}");
    assert!(after[1] > 0, "{context}: {after:?}");
}

#[test]
fn taken_steps_agree_when_a_disconnection_is_read_by_advance() {
    taken_steps_agree_when_side_0_disconnects(Behaviour::Play);
}

#[test]
fn taken_steps_agree_when_a_disconnection_is_read_by_poll() {
    taken_steps_agree_when_side_0_disconnects(Behaviour::Poll);
}

/// A game whose state depends on the machine: from step `DRIFT_AT` on, the side built with
/// `drift` adds 1 to its running sum, and every later checksum differs.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Drifting {
    step: u32,
    sum: u64,
    drift: bool,
}

const DRIFT_AT: u32 = 95;

impl MiniGame for Drifting {
    fn advance(&mut self, inputs: &[StepInput]) {
        assert_eq!(inputs.len(), 2);
        self.step += 1;
        let pressed = inputs.iter().filter(|input| input.jump.pressed).count() as u64;
        self.sum = self
            .sum
            .wrapping_mul(0x0000_0100_0000_01b3)
            .wrapping_add(u64::from(self.step) + pressed);
        if self.drift && self.step == DRIFT_AT {
            self.sum += 1;
        }
    }

    fn step(&self) -> u32 {
        self.step
    }

    fn checksum(&self) -> u64 {
        self.sum
    }

    fn ranking(&self) -> Vec<u8> {
        Vec::new()
    }
}

// Critère 37, et revue de la tâche 7a : le bout 1 calcule autrement à partir du pas 95. Les
// deux sessions passent à « désynchronisé » avec `NetError::Desync` sur un pas vérifié à partir
// du 95 ; le jeu ne bouge pas pendant l'appel qui la lit, ni ensuite. `take_confirmed`, appelé
// après chaque `advance`, ne rend plus rien après la détection ; les pas rendus avant sont égaux
// d'un bout à l'autre jusqu'au pas 94, et diffèrent déjà au pas signalé : la détection arrive
// après la faute (ADR 0010).
#[test]
fn a_desync_stops_both_sessions_for_good() {
    let (link, socket_0, socket_1) =
        MemoryLink::new([PeerId(0), PeerId(1)], LinkSettings::default(), LINK_SEED);
    let new = |slot: usize, socket| {
        let game = Drifting {
            step: 0,
            sum: 0,
            drift: slot == 1,
        };
        let peer = (1 - slot, PeerId(1 - slot as u64));
        DuelSession::new(game, 2, slot, &[peer], socket, DuelSettings::default()).unwrap()
    };
    let mut sessions = [new(0, socket_0), new(1, socket_1)];
    let mut taken: [Vec<ConfirmedStep>; 2] = [Vec::new(), Vec::new()];
    let mut errors: [Option<NetError>; 2] = [None, None];
    let start = Instant::now();
    while errors.iter().any(Option::is_none) {
        for (slot, session) in sessions.iter_mut().enumerate() {
            let before = session.game().clone();
            let mut input = StepInput::default();
            input.jump.pressed = before.step % 5 == slot as u32;
            match (session.advance(input), &errors[slot]) {
                (Ok(_), None) => taken[slot].extend(session.take_confirmed()),
                (Err(error), None) => {
                    assert_eq!(session.game(), &before, "side {slot}: game put back");
                    errors[slot] = Some(error);
                }
                (result, Some(error)) => {
                    assert_eq!(result, Err(error.clone()), "side {slot}");
                    assert_eq!(session.game(), &before, "side {slot}: nothing advances");
                }
            }
            if errors[slot].is_some() {
                assert_eq!(session.take_confirmed(), Vec::new(), "side {slot}");
                assert_eq!(session.status(), SessionStatus::Desynchronized);
                assert_eq!(session.ping_ms(), None);
                session.poll();
            }
        }
        link.next_tour();
        assert!(
            start.elapsed() < DEADLINE,
            "errors {errors:?} at steps {} and {}",
            sessions[0].game().step,
            sessions[1].game().step
        );
    }

    let steps = errors.clone().map(|error| match error {
        Some(NetError::Desync { step }) => step,
        other => panic!("{other:?}"),
    });
    eprintln!(
        "desync read at step {steps:?}, steps taken {} and {}",
        taken[0].len(),
        taken[1].len()
    );
    // Premier pas vérifié à partir de la faute : 100 avec l'intervalle de 10.
    let checked = DRIFT_AT.div_ceil(DESYNC_INTERVAL) * DESYNC_INTERVAL;
    assert_eq!(checked, 100);
    assert_eq!(steps, [checked; 2]);
    for (slot, &step) in steps.iter().enumerate() {
        assert!(
            taken[slot].len() >= step as usize,
            "side {slot}: {} steps taken, desync at step {step}",
            taken[slot].len()
        );
        for (index, confirmed) in taken[slot].iter().enumerate() {
            assert_eq!(confirmed.step as usize, index + 1);
        }
    }
    let common = taken[0].len().min(taken[1].len());
    let before = DRIFT_AT as usize - 1;
    assert_eq!(taken[0][..before], taken[1][..before]);
    let step = steps[0].min(steps[1]) as usize;
    assert!(step <= common);
    assert_eq!(taken[0][step - 1].inputs, taken[1][step - 1].inputs);
    assert_ne!(
        taken[0][step - 1].checksum,
        taken[1][step - 1].checksum,
        "steps taken before the detection already differ"
    );

    let games = [sessions[0].game().clone(), sessions[1].game().clone()];
    for _ in 0..20 {
        for (slot, session) in sessions.iter_mut().enumerate() {
            session.poll();
            assert_eq!(
                session.advance(StepInput::default()),
                Err(errors[slot].clone().unwrap())
            );
            assert_eq!(session.take_confirmed(), Vec::new());
            assert_eq!(session.game(), &games[slot]);
        }
        link.next_tour();
    }
}

// Critère 38 : pas de ping au premier appel (synchronisation), ni pendant la première seconde ;
// puis une valeur, sous 50 ms avec le transport en mémoire sans retard (les deux bouts ne font
// que recevoir, sans pause entre les tours : l'aller-retour ne dure que deux tours, souvent
// moins d'une milliseconde). Puis un retard de 3 tours, avec une pause de 1 ms par tour :
// l'aller-retour dure au moins 8 tours, donc au moins 8 ms, et une mesure au-dessus de 0
// prouve que la valeur rendue est bien mesurée.
#[test]
fn the_ping_comes_after_one_second_and_is_measured() {
    let inputs = drawn_inputs(DRAWN_SEED, 2, INPUTS);
    let mut duel = Duel::new(sandbox(), inputs, LinkSettings::default(), LINK_SEED);
    let after_creation = Instant::now();
    for side in &duel.sides {
        assert_eq!(side.session.ping_ms(), None, "first call");
    }
    duel.synchronize(SYNC_TOURS);
    // GGRS compte la seconde depuis la création, avant `after_creation`.
    while after_creation.elapsed() < Duration::from_millis(1200) {
        duel.tour([Behaviour::Poll; 2]);
        std::thread::yield_now();
    }
    let pings = [0, 1].map(|slot| duel.sides[slot].session.ping_ms());
    for (slot, ping) in pings.iter().enumerate() {
        let ping = ping.unwrap_or_else(|| panic!("side {slot}: no ping after one second"));
        assert!(ping < 50, "side {slot}: ping of {ping} ms");
    }

    duel.link.set_settings(LinkSettings {
        delay_tours: 3,
        ..LinkSettings::default()
    });
    let start = Instant::now();
    while duel
        .sides
        .iter()
        .any(|side| side.session.ping_ms().unwrap_or(0) == 0)
    {
        duel.tour([Behaviour::Poll; 2]);
        std::thread::sleep(Duration::from_millis(1));
        assert!(start.elapsed() < DEADLINE, "no ping measured");
    }
    let delayed = [0, 1].map(|slot| duel.sides[slot].session.ping_ms());
    eprintln!("pings {pings:?} without delay, {delayed:?} with 3 tours of delay");
}

// Critère 38 : le bout 1 se fige 30 tours, le bout 0 avance seul jusqu'à remplir sa fenêtre ;
// puis les deux jouent au même rythme, le bout 0 gardant son avance. GGRS conseille au bout 0
// d'attendre au moins 3 images (son seuil), jamais au bout 1, qui est en retard. Chaque lecture
// remet le conseil à zéro. Une pause de 1 ms par tour laisse passer les rapports de qualité de
// GGRS (toutes les 200 ms), qui affinent l'estimation de l'avance.
#[test]
fn a_side_left_ahead_is_advised_to_wait() {
    let mut duel = duel(DuelSettings::default(), 30_000);
    duel.play_until(120, DEADLINE, |_| [Behaviour::Play; 2]);
    for side in &mut duel.sides {
        side.session.skip_frames();
    }
    for _ in 0..30 {
        duel.tour([Behaviour::Play, Behaviour::Idle]);
    }
    assert!(
        duel.sides[0].step() >= duel.sides[1].step() + MAX_PREDICTION as u32,
        "side 0 filled its window: steps {} and {}",
        duel.sides[0].step(),
        duel.sides[1].step()
    );

    let mut advice = [0; 2];
    let start = Instant::now();
    while advice[0] == 0 {
        duel.tour([Behaviour::Play; 2]);
        for (slot, side) in duel.sides.iter_mut().enumerate() {
            let skip = side.session.skip_frames();
            advice[slot] = advice[slot].max(skip);
            assert_eq!(side.session.skip_frames(), 0, "read once");
        }
        std::thread::sleep(Duration::from_millis(1));
        assert!(start.elapsed() < DEADLINE, "no advice to side 0");
    }
    eprintln!(
        "advice {advice:?} at steps {} and {}",
        duel.sides[0].step(),
        duel.sides[1].step()
    );
    assert!(advice[0] >= 3, "advice of {} frames", advice[0]);
    assert_eq!(advice[1], 0, "side 1 is behind");
    assert!(in_game(duel.sides[0].session.status()));
}

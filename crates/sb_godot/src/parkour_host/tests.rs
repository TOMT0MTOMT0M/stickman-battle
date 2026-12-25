use sb_sim::{
    Button, PARKOUR_COUNTDOWN_STEPS, PARKOUR_RESTART_STEPS, Parkour, RunStatus, SoloPhase,
};

use super::*;
use crate::input::{Control, InputAccumulator, binding};

#[path = "../../../sb_sim/tests/parkour/pilot.rs"]
mod pilot;

const STEP: f64 = 1.0 / 60.0;
const COUNTDOWN: u32 = PARKOUR_COUNTDOWN_STEPS as u32;

fn idle(host: &mut FlowHost, steps: u32) {
    for _ in 0..steps {
        host.run_frame(STEP * 1.000_001, StepInput::default)
            .expect("a step");
    }
}

fn right() -> StepInput {
    let mut acc = InputAccumulator::default();
    acc.set(Control::Right, binding::DIRECTION_KEYS, true);
    acc.take_step()
}

fn phase(host: &FlowHost) -> SoloPhase {
    host.solo().expect("a game").phase()
}

fn step_count(host: &FlowHost) -> u32 {
    use sb_sim::MiniGame;
    host.solo().expect("a game").game().step()
}

#[test]
fn the_countdown_lasts_3_s_then_the_clock_starts() {
    let mut host = FlowHost::new(CourseId::Test);
    idle(&mut host, COUNTDOWN - 1);
    assert_eq!(phase(&host), SoloPhase::Countdown { left: 1 });
    assert_eq!(step_count(&host), 0);
    idle(&mut host, 1);
    assert_eq!(phase(&host), SoloPhase::Running);
    idle(&mut host, 60);
    assert_eq!(step_count(&host), 60);
    assert_eq!(host.solo().unwrap().game().run_view().elapsed_ms, 1000);
}

#[test]
fn a_restart_is_given_to_one_step_only() {
    let mut host = FlowHost::new(CourseId::Test);
    idle(&mut host, COUNTDOWN + 10);
    host.request_restart();
    // Image sans pas : la demande attend.
    assert_eq!(host.run_frame(STEP / 4.0, StepInput::default), Ok(0));
    assert_eq!(phase(&host), SoloPhase::Running);
    // Plusieurs pas d'un coup : le premier la prend, les suivants non.
    assert_eq!(host.run_frame(3.0 * STEP, StepInput::default), Ok(3));
    assert_eq!(
        phase(&host),
        SoloPhase::Restarting {
            left: PARKOUR_RESTART_STEPS - 2
        }
    );
    idle(&mut host, u32::from(PARKOUR_RESTART_STEPS) - 2);
    assert_eq!(phase(&host), SoloPhase::Ready);
    assert_eq!(host.attempts(), 1);
    assert_eq!(step_count(&host), 0);
    // Le prochain essai part au premier mouvement, sans autre relance.
    idle(&mut host, 30);
    assert_eq!(phase(&host), SoloPhase::Ready);
    host.run_frame(STEP * 1.000_001, right).unwrap();
    assert_eq!(phase(&host), SoloPhase::Running);
    assert_eq!(host.attempts(), 1);
}

#[test]
fn walking_right_dies_on_the_course_and_a_new_attempt_follows() {
    let mut host = FlowHost::new(CourseId::Test);
    idle(&mut host, COUNTDOWN);
    let mut steps = 0;
    while phase(&host) == SoloPhase::Running && steps < 1000 {
        host.run_frame(STEP * 1.000_001, right).unwrap();
        steps += 1;
    }
    assert!(matches!(phase(&host), SoloPhase::Restarting { .. }));
    let dead = host.solo().unwrap();
    assert_ne!(dead.game().run_view().status, RunStatus::Running);
    idle(&mut host, 2);
    // Figé : rien à interpoler.
    let view = host.solo().unwrap().player_view();
    assert_eq!(view.prev_pos, view.pos);
    idle(&mut host, u32::from(PARKOUR_RESTART_STEPS));
    assert_eq!(phase(&host), SoloPhase::Ready);
    assert_eq!(host.attempts(), 1);
}

#[test]
fn an_open_menu_stops_the_clock_and_drops_the_restart() {
    let mut host = FlowHost::new(CourseId::Test);
    idle(&mut host, COUNTDOWN + 5);
    host.request_restart();
    host.set_menu_open(true);
    host.request_restart();
    let mut reads = 0;
    for _ in 0..30 {
        assert_eq!(
            host.run_frame(5.0 * STEP, || {
                reads += 1;
                StepInput::default()
            }),
            Ok(0)
        );
    }
    assert_eq!((step_count(&host), reads), (5, 30));
    host.set_menu_open(false);
    // Pas de rattrapage, pas de Recommencer en retard.
    idle(&mut host, 1);
    assert_eq!(step_count(&host), 6);
    assert_eq!(phase(&host), SoloPhase::Running);
}

#[test]
fn a_long_stall_catches_up_five_steps_and_drops_the_rest() {
    let mut host = FlowHost::new(CourseId::Test);
    assert_eq!(host.run_frame(2.0, StepInput::default), Ok(5));
    assert_eq!(
        phase(&host),
        SoloPhase::Countdown {
            left: PARKOUR_COUNTDOWN_STEPS - 5
        }
    );
}

#[test]
fn a_press_between_two_steps_arrives_exactly_once() {
    let mut host = FlowHost::new(CourseId::Test);
    idle(&mut host, COUNTDOWN + 2);
    let mut acc = InputAccumulator::default();
    let mut seen: Vec<Button> = Vec::new();
    let mut frame = |host: &mut FlowHost, acc: &mut InputAccumulator, dt: f64| {
        host.run_frame(dt, || {
            let input = acc.take_step();
            seen.push(input.jump);
            input
        })
        .unwrap();
    };
    frame(&mut host, &mut acc, STEP / 4.0);
    acc.set(Control::Jump, binding::SPACE, true);
    acc.set(Control::Jump, binding::SPACE, false);
    frame(&mut host, &mut acc, STEP / 4.0);
    frame(&mut host, &mut acc, 3.0 * STEP);
    assert_eq!(seen.iter().filter(|b| b.pressed).count(), 1, "{seen:?}");
}

#[test]
fn a_panic_stops_the_game_for_good() {
    let mut host = FlowHost::new(CourseId::Test);
    host.provoke_panic();
    let error = host
        .run_frame(STEP * 1.000_001, StepInput::default)
        .unwrap_err();
    assert_eq!(error, StepError::Panicked("panic asked by a test".into()));
    assert!(host.solo().is_none());
    assert_eq!(host.failure(), Some("panic asked by a test"));
    assert_eq!(
        host.run_frame(1.0, StepInput::default),
        Err(StepError::Stopped)
    );
}

/// Une graine du pilote de `sb_sim` qui atteint l'arrivée du parcours de test.
fn finishes(seed: u64) -> Option<FlowHost> {
    let mut host = FlowHost::new(CourseId::Test);
    idle(&mut host, COUNTDOWN);
    let mut pilot = pilot::Pilot::new(seed, 0);
    for _ in 0..3000 {
        let game: &Parkour = host.solo()?.game();
        let input = pilot.input(game);
        host.run_frame(STEP * 1.000_001, || input).ok()?;
        match phase(&host) {
            SoloPhase::Finished => return Some(host),
            SoloPhase::Running => {}
            _ => return None,
        }
    }
    None
}

#[test]
fn a_finish_waits_for_a_restart() {
    let mut host = (0..200).find_map(finishes).expect("a seed that finishes");
    let run = host.solo().unwrap().game().run_view();
    assert_eq!(run.status, RunStatus::Finished);
    idle(&mut host, 120);
    assert_eq!(phase(&host), SoloPhase::Finished);
    assert_eq!(
        host.solo().unwrap().game().run_view().elapsed_ms,
        run.elapsed_ms
    );
    host.request_restart();
    idle(&mut host, u32::from(PARKOUR_RESTART_STEPS) + 1);
    assert_eq!(phase(&host), SoloPhase::Ready);
    assert_eq!(host.attempts(), 1);
}

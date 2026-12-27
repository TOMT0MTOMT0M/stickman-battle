use sb_sim::{
    Button, PARKOUR_COUNTDOWN_STEPS, PARKOUR_RESTART_STEPS, Parkour, RunStatus, SoloPhase,
};

use super::*;
use crate::input::{Control, InputAccumulator, binding};

use crate::parkour_pilot as pilot;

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

/// Un dossier à part dans le dossier temporaire du système, effacé à la fin : jamais celui du
/// joueur.
struct Folder(std::path::PathBuf);

impl Folder {
    fn new(tag: &str) -> Self {
        let name = format!("sb_godot-flow-host-{tag}-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        Folder(dir)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Joue le pilote de la graine `seed`, à partir d'un essai au départ. Vrai s'il atteint
/// l'arrivée.
fn race(host: &mut FlowHost, seed: u64) -> bool {
    let mut pilot = pilot::Pilot::new(seed, 0);
    for _ in 0..3000 {
        let input = pilot.input(host.solo().expect("a game").game());
        host.run_frame(STEP * 1.000_001, || input).expect("a step");
        match phase(host) {
            SoloPhase::Finished => return true,
            SoloPhase::Running | SoloPhase::Ready => {}
            _ => return false,
        }
    }
    false
}

fn restart(host: &mut FlowHost) {
    host.request_restart();
    idle(host, u32::from(PARKOUR_RESTART_STEPS) + 1);
    assert_eq!(phase(host), SoloPhase::Ready);
}

#[test]
fn a_finish_writes_the_record_and_says_whether_it_is_beaten() {
    let folder = Folder::new("record");
    let seed = (0..200)
        .find(|&seed| finishes(seed).is_some())
        .expect("a seed that finishes");
    let mut host = FlowHost::with_records(CourseId::Test, &folder.0);
    assert!(host.record().is_none());
    idle(&mut host, COUNTDOWN);
    assert!(race(&mut host, seed));
    assert!(host.new_record());
    assert_eq!(host.record_notice_key(), None);
    let time = host.record().expect("a record").time_ms;
    assert!(folder.0.join("parkour-255.rec").exists());
    restart(&mut host);
    assert!(!host.new_record());
    // La même course, à la session suivante, n'est pas meilleure.
    let mut host = FlowHost::with_records(CourseId::Test, &folder.0);
    idle(&mut host, COUNTDOWN);
    assert!(race(&mut host, seed));
    assert!(!host.new_record());
    assert_eq!(host.record().unwrap().time_ms, time);
    // Relu à l'ouverture suivante.
    let again = FlowHost::with_records(CourseId::Test, &folder.0);
    assert_eq!(again.record().map(|record| record.time_ms), Some(time));
}

/// Tout ce que le HUD peut dire du record existe dans les trois catalogues (critère 30).
#[test]
fn every_record_notice_is_in_the_three_catalogues() {
    let catalogues = [
        include_str!("../../../../godot/menus/text/menu_fr.po"),
        include_str!("../../../../godot/menus/text/menu_en.po"),
        include_str!("../../../../godot/menus/text/menu_es.po"),
    ];
    let hud = include_str!("../../../../godot/parkour_hud.gd");
    let mut keys = 0;
    for source in [
        include_str!("../parkour_host.rs"),
        include_str!("../parkour_record.rs"),
    ] {
        for key in source.split('"').filter(|text| {
            text.starts_with("FLOW_RECORD_") && !text.contains(|c: char| c.is_whitespace())
        }) {
            keys += 1;
            for catalogue in catalogues {
                let entry = format!("msgid \"{key}\"");
                let mut lines = catalogue.lines().skip_while(|line| *line != entry);
                assert!(lines.next().is_some(), "{key}");
                let text = lines.next().unwrap_or_default();
                assert!(
                    text.starts_with("msgstr \"") && text != "msgstr \"\"",
                    "{key}"
                );
            }
            assert!(hud.contains(&format!("return tr(&\"{key}\")")), "{key}");
        }
    }
    assert_eq!(keys, 7);
}

/// Le message dure tant que le record n'est pas écrit, même après une arrivée plus lente.
#[test]
fn a_record_waiting_keeps_its_notice_until_it_is_written() {
    let folder = Folder::new("waiting-notice");
    let temporary = format!("parkour-255.{}.tmp", std::process::id());
    std::fs::create_dir_all(folder.0.join(&temporary)).unwrap();
    let seed = (0..200)
        .find(|&seed| finishes(seed).is_some())
        .expect("a seed that finishes");
    let mut host = FlowHost::with_records(CourseId::Test, &folder.0);
    idle(&mut host, COUNTDOWN);
    assert!(race(&mut host, seed));
    assert!(host.new_record());
    assert_eq!(host.record_notice_key(), Some("FLOW_RECORD_NOT_SAVED"));
    restart(&mut host);
    assert!(race(&mut host, seed));
    assert!(!host.new_record());
    assert_eq!(host.record_notice_key(), Some("FLOW_RECORD_NOT_SAVED"));
    std::fs::remove_dir(folder.0.join(&temporary)).unwrap();
    restart(&mut host);
    assert_eq!(host.record_notice_key(), None);
    assert!(folder.0.join("parkour-255.rec").exists());
}

#[test]
fn without_a_folder_there_is_no_record() {
    let host = (0..200).find_map(finishes).expect("a seed that finishes");
    assert!(host.record().is_none());
    assert!(!host.new_record());
}

#[test]
fn only_a_death_on_spikes_has_an_age() {
    let mut host = FlowHost::new(CourseId::Test);
    idle(&mut host, COUNTDOWN + 5);
    host.request_restart();
    idle(&mut host, 2);
    assert_eq!(host.spike_death_age(), None, "a restart asked is no death");
    idle(&mut host, u32::from(PARKOUR_RESTART_STEPS));
    let mut steps = 0;
    while !matches!(phase(&host), SoloPhase::Restarting { .. }) && steps < 1000 {
        host.run_frame(STEP * 1.000_001, right).unwrap();
        steps += 1;
    }
    assert_eq!(
        host.solo().unwrap().game().run_view().status,
        RunStatus::Spiked
    );
    let first = host.spike_death_age().expect("dead on spikes");
    idle(&mut host, 3);
    assert!(host.spike_death_age().expect("still dead") > first + 2.0);
    idle(&mut host, u32::from(PARKOUR_RESTART_STEPS));
    assert_eq!(host.spike_death_age(), None);
}

/// Joue les entrées `inputs` et note les écarts montrés.
fn play(host: &mut FlowHost, inputs: &[StepInput]) -> Vec<Gap> {
    let mut gaps: Vec<Gap> = Vec::new();
    for input in inputs {
        host.run_frame(STEP * 1.000_001, || *input).expect("a step");
        gaps.extend(host.gap().filter(|gap| gaps.last() != Some(gap)));
    }
    gaps
}

/// Une course qui arrive, `wait` pas plus lente que la meilleure.
fn finishing(wait: usize) -> Vec<StepInput> {
    let (run, _, status) = pilot::run_inputs(0, 0, 0, 0);
    assert_eq!(status, RunStatus::Finished);
    let mut inputs = vec![StepInput::default(); wait];
    inputs.extend(run);
    inputs
}

fn ghost_step(host: &FlowHost) -> Option<u32> {
    let ghost = host.ghost()?;
    ghost.view().map(|_| ghost.step())
}

#[test]
fn a_session_races_the_ghost_of_its_record_with_its_gaps() {
    let folder = Folder::new("ghost");
    let (slow, fast) = (finishing(30), finishing(0));
    let steps = |inputs: &[StepInput]| u32::try_from(inputs.len()).unwrap();
    let mut host = FlowHost::with_records(CourseId::Test, &folder.0);
    idle(&mut host, COUNTDOWN);
    // Première course : ni fantôme, ni écart, ni temps battu.
    assert!(play(&mut host, &slow).is_empty());
    assert_eq!((host.new_record(), host.beaten_ms()), (true, None));
    assert_eq!(ghost_step(&host), None);
    let first = host.record().unwrap().time_ms;

    // Nouvelle session : le fantôme et les écarts du record relu, dès le premier essai.
    let mut host = FlowHost::with_records(CourseId::Test, &folder.0);
    idle(&mut host, COUNTDOWN);
    assert_eq!(ghost_step(&host), Some(0));
    let gaps = play(&mut host, &fast);
    assert!(!gaps.is_empty());
    assert!(
        gaps.iter().all(|gap| gap.text == "\u{2212}0,50 s"),
        "{gaps:?}"
    );
    assert_eq!((host.new_record(), host.beaten_ms()), (true, Some(first)));
    assert_eq!(ghost_step(&host), Some(steps(&fast)));
    idle(&mut host, 60);
    assert_eq!(ghost_step(&host), Some(steps(&slow)), "its own finish");

    // L'essai suivant court contre le nouveau record ; la pause arrête aussi le fantôme.
    restart(&mut host);
    assert_eq!((ghost_step(&host), host.gap()), (Some(0), None));
    play(&mut host, &fast[..20]);
    host.set_menu_open(true);
    idle(&mut host, 30);
    assert_eq!(ghost_step(&host), Some(20));
    host.set_menu_open(false);
    let gaps = play(&mut host, &fast[20..]);
    assert!(gaps.iter().all(|gap| gap.text == "0,00 s"), "{gaps:?}");
    idle(&mut host, 60);
    assert_eq!(ghost_step(&host), Some(steps(&fast)), "the new ghost");
    assert_eq!((host.new_record(), host.beaten_ms()), (false, None));
}

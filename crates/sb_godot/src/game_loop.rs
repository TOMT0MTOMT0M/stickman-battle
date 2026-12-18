//! Boucle à 60 pas par seconde et garde-fou de panique (tâche 11, ADR 0002 et 0006).
//!
//! Sans Godot, donc testable avec `cargo test`. Rien ici ne décide d'une règle de jeu : la boucle
//! demande à l'horloge combien de pas sont dus, prend une entrée par pas et les passe à la partie.
//!
//! Panique : la partie est sortie de son `Option`, avancée sous `catch_unwind`, puis remise. Si
//! le pas panique, elle n'est jamais remise : il n'y a plus de partie, donc jamais de reprise
//! sur un état à moitié calculé (ADR 0002).

use std::panic::{AssertUnwindSafe, catch_unwind};

use sb_sim::{MAX_PLAYERS, MiniGame, StepInput};

use crate::recording::Recording;
use crate::view::StepClock;

/// Pourquoi un pas n'a pas eu lieu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepError {
    /// Ce pas a paniqué : la partie est perdue. Le message vient de la panique.
    Panicked(String),
    /// Il n'y a plus de partie (panique plus tôt, ou jamais créée) : rien n'a été simulé.
    Stopped,
}

/// Une partie qui peut disparaître. Seul endroit où `advance` est appelé.
#[derive(Clone, Debug)]
pub struct Session<G: MiniGame> {
    game: Option<G>,
    failure: Option<String>,
}

impl<G: MiniGame> Session<G> {
    pub fn new(game: G) -> Self {
        Self {
            game: Some(game),
            failure: None,
        }
    }

    /// La partie, tant qu'elle existe. Jamais un état à moitié calculé.
    pub fn game(&self) -> Option<&G> {
        self.game.as_ref()
    }

    /// Message de la panique qui a arrêté la partie, s'il y en a eu une.
    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// Arrête la partie sans pas : la lecture des entrées a paniqué avant le pas. Même résultat
    /// qu'une panique du pas : plus de partie, un message jamais vide.
    pub fn abort(&mut self, message: String) -> StepError {
        let message = non_empty(message);
        self.game = None;
        if self.failure.is_none() {
            self.failure = Some(message.clone());
        }
        StepError::Panicked(message)
    }

    /// Un pas. Sans partie, ne fait rien et rend `Stopped` : l'appelant le sait.
    pub fn advance(&mut self, inputs: &[StepInput]) -> Result<(), StepError> {
        self.advance_checked(inputs, false).map(|_| ())
    }

    /// Un pas, et la somme de l'état après lui si `with_checksum` (calculée sous le même garde
    /// que le pas : une panique de `checksum` perd la partie comme une panique de `advance`).
    fn advance_checked(
        &mut self,
        inputs: &[StepInput],
        with_checksum: bool,
    ) -> Result<Option<(u32, u64)>, StepError> {
        let Some(mut game) = self.game.take() else {
            return Err(StepError::Stopped);
        };
        // `game` est déplacée dans la fermeture : si `advance` panique, elle est perdue avec elle.
        let result = catch_unwind(AssertUnwindSafe(move || {
            game.advance(inputs);
            let mark = with_checksum.then(|| (game.step(), game.checksum()));
            (game, mark)
        }));
        match result {
            Ok((game, mark)) => {
                self.game = Some(game);
                Ok(mark)
            }
            Err(payload) => {
                let message = panic_message(payload.as_ref());
                self.failure = Some(message.clone());
                Err(StepError::Panicked(message))
            }
        }
    }
}

pub(crate) fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    let message = if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        String::new()
    };
    non_empty(message)
}

/// L'écran d'erreur ne montre jamais un message vide.
fn non_empty(message: String) -> String {
    if message.trim().is_empty() {
        "panic without a message".to_owned()
    } else {
        message
    }
}

/// Partie, horloge et nombre de joueurs : tout ce qu'il faut pour traiter une image affichée.
#[derive(Clone, Debug)]
pub struct FrameLoop<G: MiniGame> {
    pub session: Session<G>,
    pub clock: StepClock,
    players: usize,
    /// Enregistrement de la partie depuis son pas 0, s'il a été demandé (`start_recording`).
    recording: Option<Recording>,
}

impl<G: MiniGame> FrameLoop<G> {
    pub fn new(game: G, players: usize) -> Self {
        assert!(
            (1..=MAX_PLAYERS).contains(&players),
            "1 to {MAX_PLAYERS} players"
        );
        Self {
            session: Session::new(game),
            clock: StepClock::default(),
            players,
            recording: None,
        }
    }

    /// Enregistre la partie à partir de maintenant : à appeler quand elle est à son pas 0, sinon
    /// le replay ne pourrait pas la reconstruire (refusé, rien n'est enregistré).
    pub fn start_recording(&mut self, recording: Recording) -> bool {
        if self.session.game().is_none_or(|g| g.step() != 0) {
            return false;
        }
        self.recording = Some(recording);
        true
    }

    /// L'enregistrement en cours, s'il y en a un.
    pub fn recording(&self) -> Option<&Recording> {
        self.recording.as_ref()
    }

    /// Traite une image affichée de `dt` secondes : simule les pas dus (au plus
    /// `StepClock::MAX_STEPS_PER_FRAME`, le retard au-delà est abandonné) et rend leur nombre.
    /// `next_input` est appelée une fois par pas simulé, jamais pour une image sans pas : les
    /// appuis restent donc en attente chez l'appelant jusqu'au prochain pas. Le joueur 0 reçoit
    /// l'entrée, les autres n'ont rien d'enfoncé (H, tâche 11).
    ///
    /// Une panique arrête la boucle : le pas fautif rend `Panicked`, les appels suivants `Stopped`
    /// sans toucher à l'horloge ni appeler `next_input`.
    pub fn run_frame(
        &mut self,
        dt: f64,
        mut next_input: impl FnMut() -> StepInput,
    ) -> Result<u32, StepError> {
        if self.session.game().is_none() {
            return Err(StepError::Stopped);
        }
        let steps = self.clock.push(dt);
        for _ in 0..steps {
            let mut inputs = [StepInput::default(); MAX_PLAYERS];
            // La lecture des entrées est gardée comme le pas : une panique y arrête la partie.
            inputs[0] = match catch_unwind(AssertUnwindSafe(&mut next_input)) {
                Ok(input) => input,
                Err(payload) => return Err(self.session.abort(panic_message(payload.as_ref()))),
            };
            let inputs = &inputs[..self.players];
            let mark = self
                .session
                .advance_checked(inputs, self.recording.is_some())?;
            // Les entrées notées sont celles que la simulation vient de recevoir.
            if let (Some(recording), Some((step, state))) = (self.recording.as_mut(), mark) {
                recording.record(step, inputs, state);
            }
        }
        Ok(steps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Control, InputAccumulator, binding};
    use sb_sim::{ArenaId, Sandbox};

    const STEP: f64 = 1.0 / 60.0;

    /// Jeu de test qui panique au pas demandé (et garde la trace des entrées reçues).
    #[derive(Clone)]
    struct Bomb {
        step: u32,
        explode_at: u32,
        seen: Vec<StepInput>,
    }

    impl MiniGame for Bomb {
        fn advance(&mut self, inputs: &[StepInput]) {
            self.step += 1;
            self.seen.push(inputs[0]);
            assert!(self.step != self.explode_at, "boom at step {}", self.step);
        }
        fn step(&self) -> u32 {
            self.step
        }
        fn checksum(&self) -> u64 {
            u64::from(self.step)
        }
        fn ranking(&self) -> Vec<u8> {
            Vec::new()
        }
    }

    fn bomb(explode_at: u32) -> FrameLoop<Bomb> {
        FrameLoop::new(
            Bomb {
                step: 0,
                explode_at,
                seen: Vec::new(),
            },
            1,
        )
    }

    #[test]
    fn a_panic_removes_the_game_and_the_next_call_does_nothing_and_says_so() {
        let mut lp = bomb(3);
        // (le harnais de test capture le message de la panique attendue)
        assert_eq!(lp.run_frame(STEP, StepInput::default), Ok(1));
        assert_eq!(lp.run_frame(STEP, StepInput::default), Ok(1));
        let err = lp.run_frame(STEP, StepInput::default).unwrap_err();
        assert_eq!(err, StepError::Panicked("boom at step 3".into()));
        assert!(lp.session.game().is_none(), "no half-computed state kept");
        assert_eq!(lp.session.failure(), Some("boom at step 3"));
        // Les appels suivants ne simulent rien, n'appellent pas l'entrée, et le signalent.
        let mut calls = 0;
        let r = lp.run_frame(10.0, || {
            calls += 1;
            StepInput::default()
        });
        assert_eq!(r, Err(StepError::Stopped));
        assert_eq!(calls, 0);
        assert_eq!(
            lp.session.advance(&[StepInput::default()]),
            Err(StepError::Stopped)
        );
        // Le message de la première panique reste.
        assert_eq!(lp.session.failure(), Some("boom at step 3"));
    }

    #[test]
    fn a_panic_in_the_middle_of_a_catch_up_stops_the_remaining_steps() {
        let mut lp = bomb(2);
        let mut calls = 0;
        let r = lp.run_frame(4.0 * STEP + 0.001, || {
            calls += 1;
            StepInput::default()
        });
        assert_eq!(r, Err(StepError::Panicked("boom at step 2".into())));
        assert_eq!(calls, 2, "steps 3 and 4 never ran");
    }

    #[test]
    fn the_real_game_panics_on_a_wrong_input_count_and_is_caught() {
        let mut session = Session::new(Sandbox::new(2, 1, ArenaId::TestArena));
        let err = session.advance(&[StepInput::default()]).unwrap_err();
        assert!(matches!(err, StepError::Panicked(_)), "{err:?}");
        assert!(session.game().is_none());
    }

    #[test]
    fn a_panic_while_reading_the_input_stops_the_game_cleanly() {
        let mut lp = bomb(u32::MAX);
        assert_eq!(lp.run_frame(STEP, StepInput::default), Ok(1));
        let err = lp
            .run_frame(3.0 * STEP, || panic!("input reader broke"))
            .unwrap_err();
        assert_eq!(err, StepError::Panicked("input reader broke".into()));
        assert!(lp.session.game().is_none());
        assert_eq!(lp.session.failure(), Some("input reader broke"));
        assert_eq!(
            lp.run_frame(STEP, StepInput::default),
            Err(StepError::Stopped)
        );
    }

    #[test]
    fn the_failure_message_is_never_empty() {
        let mut lp = bomb(u32::MAX);
        let err = lp
            .run_frame(STEP, || std::panic::panic_any(7_u32))
            .unwrap_err();
        assert_eq!(err, StepError::Panicked("panic without a message".into()));
        let mut session = Session::new(Bomb {
            step: 0,
            explode_at: u32::MAX,
            seen: Vec::new(),
        });
        assert!(!matches!(session.abort(String::new()), StepError::Panicked(m) if m.is_empty()));
        assert_eq!(session.failure(), Some("panic without a message"));
        let mut empty = bomb(1);
        let e = empty.run_frame(STEP, || panic!("")).unwrap_err();
        assert_eq!(e, StepError::Panicked("panic without a message".into()));
    }

    #[test]
    fn a_good_step_puts_the_game_back() {
        let mut session = Session::new(Sandbox::new(1, 1, ArenaId::TestArena));
        assert_eq!(session.advance(&[StepInput::default()]), Ok(()));
        assert_eq!(session.game().map(MiniGame::step), Some(1));
        assert_eq!(session.failure(), None);
    }

    #[test]
    fn several_steps_in_one_frame_give_pressed_to_the_first_one_only() {
        let mut lp = bomb(u32::MAX);
        let mut acc = InputAccumulator::default();
        acc.set(Control::Jump, binding::SPACE, true);
        // 3,5 pas d'un coup : 3 pas.
        let steps = lp.run_frame(3.5 * STEP, || acc.take_step()).unwrap();
        assert_eq!(steps, 3);
        let seen = &lp.session.game().unwrap().seen;
        assert_eq!(seen.len(), 3);
        assert!(seen[0].jump.pressed && seen[0].jump.held);
        assert!(!seen[1].jump.pressed && seen[1].jump.held);
        assert!(!seen[2].jump.pressed && seen[2].jump.held);
    }

    #[test]
    fn a_press_between_two_steps_arrives_exactly_once() {
        let mut lp = bomb(u32::MAX);
        let mut acc = InputAccumulator::default();
        // Image 1 : aucun pas dû (un 144 Hz). Appui, puis relâchement avant le prochain pas.
        assert_eq!(lp.run_frame(STEP / 4.0, || acc.take_step()), Ok(0));
        acc.set(Control::Jump, binding::SPACE, true);
        assert_eq!(lp.run_frame(STEP / 4.0, || acc.take_step()), Ok(0));
        acc.set(Control::Jump, binding::SPACE, false);
        assert_eq!(lp.run_frame(STEP / 4.0, || acc.take_step()), Ok(0));
        // Le pas arrive : l'appui est là, la touche n'est plus tenue.
        assert_eq!(lp.run_frame(STEP / 2.0, || acc.take_step()), Ok(1));
        // Deux pas de plus : plus aucun appui.
        assert_eq!(lp.run_frame(2.0 * STEP, || acc.take_step()), Ok(2));
        let seen = &lp.session.game().unwrap().seen;
        assert_eq!(seen.len(), 3);
        assert!(seen[0].jump.pressed && !seen[0].jump.held, "{:?}", seen[0]);
        assert!(!seen[1].jump.pressed && !seen[2].jump.pressed);
        let total = seen.iter().filter(|s| s.jump.pressed).count();
        assert_eq!(total, 1, "one press, one step");
    }

    #[test]
    fn a_frame_without_a_step_does_not_read_the_input() {
        let mut lp = bomb(u32::MAX);
        let mut calls = 0;
        assert_eq!(
            lp.run_frame(STEP / 3.0, || {
                calls += 1;
                StepInput::default()
            }),
            Ok(0)
        );
        assert_eq!(calls, 0);
    }

    #[test]
    fn a_long_stall_catches_up_five_steps_and_drops_the_rest() {
        let mut lp = bomb(u32::MAX);
        assert_eq!(lp.run_frame(2.0, StepInput::default), Ok(5));
        assert_eq!(lp.session.game().unwrap().step, 5);
        // Le retard est abandonné : l'image suivante ne rattrape rien de plus qu'un pas normal.
        assert_eq!(lp.run_frame(STEP * 1.01, StepInput::default), Ok(1));
        assert_eq!(lp.session.game().unwrap().step, 6);
    }

    #[test]
    fn only_slot_zero_gets_the_input() {
        let mut lp = FrameLoop::new(Sandbox::new(3, 1, ArenaId::TestArena), 3);
        let mut acc = InputAccumulator::default();
        acc.set(Control::Right, binding::DIRECTION_KEYS, true);
        for _ in 0..10 {
            lp.run_frame(STEP, || acc.take_step()).unwrap();
        }
        let game = lp.session.game().unwrap();
        assert!(game.view(0).pos.x > game.view(1).pos.x);
        assert_eq!(game.view(1).pos, game.view(2).pos);
    }

    fn recording_of(players: u8) -> Recording {
        Recording::new(sb_replay::Header {
            game: sb_replay::GameSetup::Sandbox {
                arena: ArenaId::TestArena,
            },
            players,
            seed: 1,
            checkpoint_interval: sb_replay::DEFAULT_CHECKPOINT_INTERVAL,
        })
        .unwrap()
    }

    #[test]
    fn the_recording_holds_the_inputs_the_game_received_and_replays_identically() {
        let mut lp = FrameLoop::new(Sandbox::new(2, 1, ArenaId::TestArena), 2);
        assert!(lp.start_recording(recording_of(2)));
        let mut acc = InputAccumulator::default();
        acc.set(Control::Right, binding::DIRECTION_KEYS, true);
        for i in 0..90 {
            if i == 30 {
                acc.set(Control::Jump, binding::SPACE, true);
            }
            if i == 40 {
                acc.set(Control::Jump, binding::SPACE, false);
            }
            // Images de durées variées : 0, 1 ou 2 pas par image.
            lp.run_frame(STEP * [0.5, 1.0, 1.5, 2.0][i % 4], || acc.take_step())
                .unwrap();
        }
        let steps = lp.session.game().unwrap().step();
        let rec = lp.recording().unwrap();
        assert_eq!(rec.step_count(), steps);
        let replay = rec.replay().unwrap();
        // Slot 0 : l'entrée lue ; slot 1 : rien d'enfoncé. Un seul appui de saut enregistré.
        assert!(replay.steps().all(|s| s[1] == StepInput::default()));
        assert_eq!(replay.steps().filter(|s| s[0].jump.pressed).count(), 1);
        assert_eq!(
            sb_replay::play_back(&replay),
            Ok(sb_replay::Verdict::Identical)
        );
        // Même fin que la partie jouée : la dernière somme est celle du jeu.
        let last = replay.checkpoints().last().unwrap();
        assert_eq!(last.step, steps);
        assert_eq!(last.state, lp.session.game().unwrap().checksum());
    }

    #[test]
    fn a_game_not_at_step_zero_cannot_be_recorded() {
        let mut lp = FrameLoop::new(Sandbox::new(1, 1, ArenaId::TestArena), 1);
        lp.run_frame(STEP, StepInput::default).unwrap();
        assert!(!lp.start_recording(recording_of(1)));
        assert!(lp.recording().is_none());
        // Sans enregistrement, la boucle marche comme avant.
        lp.run_frame(STEP, StepInput::default).unwrap();
    }

    #[test]
    fn a_panic_stops_the_game_and_the_recording_keeps_only_whole_steps() {
        let mut lp = bomb(3);
        assert!(lp.start_recording(recording_of(1)));
        assert!(lp.run_frame(10.0 * STEP, StepInput::default).is_err());
        // Pas 1 et 2 notés ; le pas 3 a paniqué : il n'est pas noté, la partie n'existe plus.
        assert_eq!(lp.recording().unwrap().step_count(), 2);
        assert!(lp.session.game().is_none());
    }
}

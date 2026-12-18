//! Boucle en ligne du pont (tâche 12a, ADR 0010 et 0011) : une `DuelSession` conduite à 60 pas par
//! seconde, à côté de la boucle locale de `game_loop.rs`, qu'elle ne remplace pas.
//!
//! Sans Godot, donc testable avec `cargo test` et le transport en mémoire. Rien ici ne décide
//! d'une règle de jeu, et aucun type de GGRS n'apparaît : tout passe par l'API de `sb_net`.
//!
//! Règles de l'appelant (ADR 0010), toutes tenues par `run_frame` :
//!
//! - à chaque image : `poll`, puis au plus le nombre de pas dus par l'horloge (5 au plus) ;
//! - tant que la session se synchronise, aucun pas et aucune lecture de l'entrée locale : les
//!   appuis restent en attente chez l'appelant ;
//! - l'entrée locale lue pour un `advance` que GGRS n'a pas pris (`input_taken` faux : fenêtre
//!   de prédiction pleine) est gardée et fusionnée avec la lecture suivante : un appui n'est ni
//!   perdu ni joué deux fois ;
//! - le conseil d'attente (`skip_frames`) retire autant de pas dus, sans `advance`, en gardant
//!   `poll` à chaque image ;
//! - `take_confirmed` est appelé après chaque `advance`, enregistrement ou pas ; les pas rendus
//!   sont donnés à l'appelant dans `OnlineFrame::confirmed` (de quoi brancher les replays, tâche
//!   13) et ne sont jamais gardés ici ;
//! - un état final (`Disconnected`, `Desynchronized`, `Failed`) arrête la boucle sans panique : la
//!   session n'est plus appelée, l'état reste lisible. Une panique du jeu, elle, supprime la
//!   session (ADR 0002), comme en boucle locale.

// Rien ne crée encore une boucle en ligne hors des tests : le lancement arrive à la tâche 12b.
#![allow(dead_code)]

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use sb_net::{ConfirmedStep, DuelSession, SessionStatus};
use sb_sim::{Button, MiniGame, StepInput};

use crate::game_loop::{StepError, panic_message};
use crate::view::StepClock;

/// Où en est la partie en ligne, sans type de GGRS.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnlineStatus {
    /// Poignée de main : rien n'avance, l'entrée locale n'est pas lue.
    Synchronizing,
    /// La partie avance.
    Running,
    /// L'emplacement `slot` ne répond plus ; forfait dans `remaining` s'il ne revient pas.
    Interrupted { slot: usize, remaining: Duration },
    /// L'emplacement `slot` est déclaré déconnecté : la partie est finie, sans erreur. Final.
    Disconnected { slot: usize },
    /// Les machines ont calculé des états différents. Final.
    Desynchronized,
    /// Erreur de la session ou du rollback, avec son message. Final.
    Failed(String),
}

impl OnlineStatus {
    /// La boucle ne reprendra pas.
    pub fn is_final(&self) -> bool {
        matches!(
            self,
            OnlineStatus::Disconnected { .. }
                | OnlineStatus::Desynchronized
                | OnlineStatus::Failed(_)
        )
    }
}

/// Ce que le traitement d'une image a fait.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OnlineFrame {
    /// Appels à `advance` qui ont simulé un pas nouveau.
    pub new_steps: u32,
    /// Pas rejoués après un chargement (rollback) pendant cette image.
    pub replayed: usize,
    /// Pas dus retirés par le conseil d'attente de GGRS.
    pub skipped: u32,
    /// Rien n'a pu avancer faute de mieux : synchronisation, ou fenêtre de prédiction pleine.
    pub waiting: bool,
    /// Pas confirmés pris pendant cette image, dans l'ordre (tâche 13 : replays en ligne).
    pub confirmed: Vec<ConfirmedStep>,
}

/// Une session de duel, son horloge et ce qu'il faut pour la conduire correctement.
pub struct OnlineLoop<G: MiniGame + 'static> {
    /// Sans session après une panique du jeu.
    session: Option<DuelSession<G>>,
    pub clock: StepClock,
    /// Pas dus à laisser passer sans `advance` (conseil d'attente non encore épuisé).
    skip_left: u32,
    /// Entrée lue pour un `advance` que GGRS n'a pas pris, à redonner avec la suivante.
    held_back: Option<StepInput>,
    /// État final atteint : plus aucun appel à la session.
    stopped: Option<OnlineStatus>,
    /// Message de la panique qui a supprimé la session.
    failure: Option<String>,
    waiting: bool,
}

impl<G: MiniGame + 'static> std::fmt::Debug for OnlineLoop<G> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OnlineLoop")
            .field("status", &self.status())
            .field("step", &self.game().map(MiniGame::step))
            .finish_non_exhaustive()
    }
}

impl<G: MiniGame + 'static> OnlineLoop<G> {
    pub fn new(session: DuelSession<G>) -> Self {
        Self {
            session: Some(session),
            clock: StepClock::default(),
            skip_left: 0,
            held_back: None,
            stopped: None,
            failure: None,
            waiting: false,
        }
    }

    /// Le jeu de la session, après le dernier pas simulé (prédictions et pas rejoués compris) :
    /// c'est ce que l'affichage lit. `None` après une panique.
    pub fn game(&self) -> Option<&G> {
        self.session.as_ref().map(DuelSession::game)
    }

    /// Emplacement du joueur local.
    pub fn local_slot(&self) -> Option<usize> {
        self.session.as_ref().map(DuelSession::local_slot)
    }

    /// Message de la panique qui a supprimé la session.
    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// Rien n'avance en ce moment (synchronisation, fenêtre pleine, attente conseillée).
    pub fn waiting(&self) -> bool {
        self.waiting
    }

    /// L'état de la partie : l'état final une fois atteint, sinon celui de la session.
    pub fn status(&self) -> OnlineStatus {
        if let Some(stopped) = &self.stopped {
            return stopped.clone();
        }
        match self.session.as_ref().map(DuelSession::status) {
            Some(status) => convert(status),
            None => OnlineStatus::Failed(self.failure.clone().unwrap_or_default()),
        }
    }

    /// Traite une image affichée de `dt` secondes. `next_input` lit l'entrée locale (appuis
    /// vidés à la lecture) ; elle n'est appelée que pour un `advance`, jamais pendant la
    /// synchronisation ni pour une image sans pas dû.
    ///
    /// `Err(Panicked)` : le jeu ou la lecture de l'entrée a paniqué, la session est supprimée.
    /// `Err(Stopped)` : il n'y a plus de session. Un état final n'est pas une erreur : l'appel
    /// rend une image vide et `status` le dit.
    pub fn run_frame(
        &mut self,
        dt: f64,
        mut next_input: impl FnMut() -> StepInput,
    ) -> Result<OnlineFrame, StepError> {
        let Some(session) = self.session.as_mut() else {
            return Err(StepError::Stopped);
        };
        let mut frame = OnlineFrame::default();
        if self.stopped.is_some() {
            return Ok(frame);
        }
        session.poll();
        self.skip_left = self.skip_left.max(session.skip_frames());
        self.note_final(None);
        if matches!(self.status(), OnlineStatus::Synchronizing) {
            self.waiting = true;
            frame.waiting = true;
        }
        let due = if self.stopped.is_some() {
            0
        } else {
            self.clock.push(dt)
        };
        for _ in 0..due {
            let Some(session) = self.session.as_mut() else {
                break;
            };
            if self.stopped.is_some() {
                break;
            }
            if matches!(session.status(), SessionStatus::Synchronizing) {
                self.waiting = true;
                frame.waiting = true;
                break;
            }
            if self.skip_left > 0 {
                self.skip_left -= 1;
                frame.skipped += 1;
                continue;
            }
            // La lecture de l'entrée est gardée comme le pas : une panique y supprime la session.
            let fresh = match catch_unwind(AssertUnwindSafe(&mut next_input)) {
                Ok(input) => input,
                Err(payload) => return Err(self.abort(panic_message(payload.as_ref()))),
            };
            let input = match self.held_back.take() {
                Some(old) => merge(old, fresh),
                None => fresh,
            };
            let result = catch_unwind(AssertUnwindSafe(|| {
                let advance = session.advance(input);
                // Après chaque `advance`, même sans enregistrement : sinon le journal grossit.
                let confirmed = session.take_confirmed();
                (advance, confirmed, session.skip_frames())
            }));
            let (advance, confirmed, skip) = match result {
                Ok(done) => done,
                Err(payload) => return Err(self.abort(panic_message(payload.as_ref()))),
            };
            frame.confirmed.extend(confirmed);
            self.skip_left = self.skip_left.max(skip);
            match advance {
                Ok(advance) => {
                    if !advance.input_taken {
                        self.held_back = Some(input);
                    }
                    frame.new_steps += u32::from(advance.new_step);
                    frame.replayed += advance.replayed;
                    self.waiting = !advance.new_step;
                    frame.waiting = self.waiting;
                    self.note_final(None);
                    // Sans pas nouveau (fenêtre pleine, ou fin), un autre appel serait la même
                    // image : le retard est abandonné, comme en boucle locale.
                    if !advance.new_step {
                        break;
                    }
                }
                Err(error) => {
                    self.note_final(Some(error.to_string()));
                    break;
                }
            }
        }
        Ok(frame)
    }

    /// Retient l'état final de la session, s'il est atteint. `message` : l'erreur que `advance`
    /// vient de rendre, pour `Failed`.
    fn note_final(&mut self, message: Option<String>) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let status = match session.status() {
            SessionStatus::Disconnected { slot } => OnlineStatus::Disconnected { slot },
            SessionStatus::Desynchronized => OnlineStatus::Desynchronized,
            SessionStatus::Failed => {
                OnlineStatus::Failed(message.unwrap_or_else(|| "session failed".to_owned()))
            }
            _ => return,
        };
        self.stopped = Some(status);
        self.waiting = false;
        self.held_back = None;
    }

    /// Supprime la session après une panique : plus de jeu, un message jamais vide.
    fn abort(&mut self, message: String) -> StepError {
        let message = if message.trim().is_empty() {
            "panic without a message".to_owned()
        } else {
            message
        };
        self.session = None;
        self.held_back = None;
        self.failure = Some(message.clone());
        StepError::Panicked(message)
    }
}

fn convert(status: SessionStatus) -> OnlineStatus {
    match status {
        SessionStatus::Synchronizing => OnlineStatus::Synchronizing,
        SessionStatus::Running => OnlineStatus::Running,
        SessionStatus::Interrupted { slot, remaining } => {
            OnlineStatus::Interrupted { slot, remaining }
        }
        SessionStatus::Disconnected { slot } => OnlineStatus::Disconnected { slot },
        SessionStatus::Desynchronized => OnlineStatus::Desynchronized,
        SessionStatus::Failed => OnlineStatus::Failed("session failed".to_owned()),
    }
}

/// Entrée gardée (`old`) et entrée lue ensuite (`new`) en une seule : un appui de l'une reste un
/// appui, le reste (tenu, directions) est celui de la lecture la plus récente.
fn merge(old: StepInput, new: StepInput) -> StepInput {
    let button = |old: Button, new: Button| Button {
        pressed: old.pressed || new.pressed,
        held: new.held,
    };
    StepInput {
        direction: new.direction,
        jump: button(old.jump, new.jump),
        action: button(old.action, new.action),
        defense: button(old.defense, new.defense),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Control, InputAccumulator, binding};
    use sb_net::transport::memory::{Cut, LinkSettings, MemoryLink};
    use sb_net::{DuelSettings, PeerId};
    use sb_replay::Game;
    use sb_sim::Sabre;
    use std::time::Instant;

    const STEP: f64 = 1.0 / 60.0;
    const DEADLINE: Duration = Duration::from_secs(30);

    /// Deux hôtes du même Sabre dans le même processus, reliés par le transport en mémoire.
    /// Un tour : une image de `STEP` secondes pour chaque hôte choisi.
    struct Pair {
        link: MemoryLink,
        loops: [OnlineLoop<Game>; 2],
        acc: [InputAccumulator; 2],
        confirmed: [Vec<ConfirmedStep>; 2],
        replayed: [usize; 2],
        skipped: [u32; 2],
        waited: [u32; 2],
        reads: [u32; 2],
    }

    fn pair(link: LinkSettings, duel: DuelSettings) -> Pair {
        let ids = [PeerId(0), PeerId(1)];
        let (link, a, b) = MemoryLink::new(ids, link, 7);
        let mut sockets = [Some(a), Some(b)];
        let loops = [0, 1].map(|slot| {
            let session = DuelSession::new(
                Game::Sabre(Sabre::new(2, 1)),
                2,
                slot,
                &[(1 - slot, ids[1 - slot])],
                sockets[slot].take().unwrap(),
                duel,
            )
            .unwrap();
            OnlineLoop::new(session)
        });
        Pair {
            link,
            loops,
            acc: Default::default(),
            confirmed: Default::default(),
            replayed: [0; 2],
            skipped: [0; 2],
            waited: [0; 2],
            reads: [0; 2],
        }
    }

    impl Pair {
        /// Une image pour chaque hôte de `who`, puis la fin du tour. Rend ce que chacun a fait.
        fn tour(&mut self, who: [bool; 2]) -> [Option<OnlineFrame>; 2] {
            let mut out = [None, None];
            for slot in 0..2 {
                if !who[slot] {
                    continue;
                }
                let acc = &mut self.acc[slot];
                let reads = &mut self.reads[slot];
                let frame = self.loops[slot]
                    .run_frame(STEP, || {
                        *reads += 1;
                        acc.take_step()
                    })
                    .expect("no panic");
                self.confirmed[slot].extend(frame.confirmed.iter().cloned());
                self.replayed[slot] += frame.replayed;
                self.skipped[slot] += frame.skipped;
                self.waited[slot] += u32::from(frame.waiting);
                out[slot] = Some(frame);
            }
            self.link.next_tour();
            out
        }

        fn run(&mut self, tours: usize) {
            for _ in 0..tours {
                self.tour([true; 2]);
            }
        }
    }

    /// La partie jouée d'une traite avec les entrées confirmées d'un hôte : mêmes sommes.
    fn assert_straight_game(confirmed: &[ConfirmedStep]) {
        let mut game = Game::Sabre(Sabre::new(2, 1));
        for step in confirmed {
            game.advance(&step.inputs);
            assert_eq!(game.step(), step.step);
            assert_eq!(game.checksum(), step.checksum, "step {}", step.step);
        }
    }

    fn presses(confirmed: &[ConfirmedStep], slot: usize) -> usize {
        confirmed
            .iter()
            .filter(|s| s.inputs[slot].jump.pressed)
            .count()
    }

    #[test]
    fn two_hosts_with_delay_play_the_same_game_as_a_straight_one() {
        let mut pair = pair(
            LinkSettings {
                delay_tours: 2,
                jitter_tours: 2,
                loss_percent: 5,
            },
            DuelSettings::default(),
        );
        for t in 0..400_usize {
            for (slot, acc) in pair.acc.iter_mut().enumerate() {
                let right = (t / 17 + slot) % 2 == 0;
                acc.set(Control::Right, binding::DIRECTION_KEYS, right);
                acc.set(Control::Left, binding::DIRECTION_KEYS, !right);
                acc.set(Control::Jump, binding::SPACE, (t + 7 * slot) % 23 < 2);
                acc.set(
                    Control::Action,
                    binding::MOUSE_LEFT,
                    (t + 5 * slot) % 31 < 3,
                );
                acc.set(Control::Defense, binding::MOUSE_RIGHT, (t + slot) % 41 < 4);
            }
            pair.tour([true; 2]);
        }
        assert!(
            pair.replayed.iter().sum::<usize>() > 0,
            "rollbacks happened"
        );
        let (a, b) = (&pair.confirmed[0], &pair.confirmed[1]);
        assert!(a.len() > 250 && b.len() > 250, "{} {}", a.len(), b.len());
        let common = a.len().min(b.len());
        assert_eq!(a[..common], b[..common], "both machines confirmed the same");
        assert!(a.iter().enumerate().all(|(i, s)| s.step as usize == i + 1));
        assert_straight_game(a);
        assert_straight_game(b);
        // L'affichage lit le jeu de la session, qui a avancé pendant les pas rejoués.
        for slot in 0..2 {
            let game = pair.loops[slot].game().unwrap();
            assert!(game.step() as usize >= pair.confirmed[slot].len());
        }
        assert_eq!(pair.loops[0].local_slot(), Some(0));
        assert_eq!(pair.loops[1].local_slot(), Some(1));
        assert_eq!(pair.loops[0].status(), OnlineStatus::Running);
    }

    #[test]
    fn nothing_is_read_or_simulated_while_synchronizing_and_the_press_waits() {
        let mut pair = pair(LinkSettings::default(), DuelSettings::default());
        pair.acc[0].set(Control::Jump, binding::SPACE, true);
        // Seul l'hôte 0 tourne : la poignée de main ne peut pas finir.
        for _ in 0..20 {
            let [frame, _] = pair.tour([true, false]);
            assert!(frame.unwrap().waiting);
        }
        assert_eq!(pair.reads[0], 0, "the local input was never read");
        assert_eq!(pair.loops[0].status(), OnlineStatus::Synchronizing);
        assert!(pair.loops[0].waiting());
        assert_eq!(pair.loops[0].game().unwrap().step(), 0);
        pair.acc[0].set(Control::Jump, binding::SPACE, false);
        pair.run(80);
        assert_eq!(pair.loops[0].status(), OnlineStatus::Running);
        assert_eq!(presses(&pair.confirmed[0], 0), 1, "the press played once");
        assert_eq!(presses(&pair.confirmed[1], 0), 1);
    }

    #[test]
    fn a_press_made_while_the_window_is_full_is_taken_once() {
        let mut pair = pair(LinkSettings::default(), DuelSettings::default());
        pair.run(30);
        pair.link.set_cut(Cut::Both);
        pair.run(25);
        assert!(pair.waited.iter().all(|&w| w > 0), "windows are full");
        let frozen = pair.loops[0].game().unwrap().step();
        pair.run(3);
        assert_eq!(pair.loops[0].game().unwrap().step(), frozen, "no step");
        // L'appui arrive, et la touche est relâchée, pendant que la fenêtre est pleine.
        pair.acc[0].set(Control::Jump, binding::SPACE, true);
        pair.run(2);
        pair.acc[0].set(Control::Jump, binding::SPACE, false);
        pair.run(3);
        pair.link.set_cut(Cut::None);
        // GGRS ne renvoie, fenêtre pleine, que toutes les 200 ms : il faut du temps réel.
        let start = Instant::now();
        while pair.confirmed[0].len() < 100 || pair.confirmed[1].len() < 100 {
            pair.tour([true; 2]);
            std::thread::sleep(Duration::from_millis(1));
            assert!(start.elapsed() < DEADLINE, "the game never resumed");
        }
        assert_eq!(
            presses(&pair.confirmed[0], 0),
            1,
            "neither lost nor doubled"
        );
        assert_eq!(presses(&pair.confirmed[1], 0), 1);
        let (a, b) = (&pair.confirmed[0], &pair.confirmed[1]);
        assert!(a.len() >= 100);
        assert_eq!(a[..a.len().min(b.len())], b[..a.len().min(b.len())]);
        assert_straight_game(a);
    }

    #[test]
    fn the_wait_advice_lets_steps_pass_without_advancing() {
        let mut pair = pair(LinkSettings::default(), DuelSettings::default());
        pair.run(120);
        pair.skipped = [0; 2];
        // L'hôte 1 se fige, l'hôte 0 remplit sa fenêtre seul.
        for _ in 0..30 {
            pair.tour([true, false]);
        }
        let start = Instant::now();
        let mut checked = false;
        while pair.skipped[0] == 0 {
            let before = pair.loops[0].game().unwrap().step();
            let [frame, _] = pair.tour([true; 2]);
            let frame = frame.unwrap();
            if frame.skipped > 0 {
                // Un pas dû, laissé passer : aucun `advance` n'a simulé de pas nouveau.
                assert_eq!(frame.new_steps, 0);
                assert_eq!(pair.loops[0].game().unwrap().step(), before);
                checked = true;
            }
            std::thread::sleep(Duration::from_millis(1));
            assert!(start.elapsed() < DEADLINE, "no wait advice");
        }
        assert!(checked);
        pair.run(60);
        assert!(!pair.loops[0].status().is_final());
    }

    #[test]
    fn a_cut_link_interrupts_then_stops_the_loop_without_a_panic() {
        let duel = DuelSettings {
            disconnect_notify_delay: Duration::from_millis(400),
            disconnect_timeout: Duration::from_millis(900),
            ..DuelSettings::default()
        };
        let mut pair = pair(LinkSettings::default(), duel);
        pair.run(40);
        pair.link.set_cut(Cut::Both);
        let start = Instant::now();
        let mut interrupted = false;
        while !pair.loops[0].status().is_final() {
            pair.tour([true; 2]);
            interrupted |= matches!(pair.loops[0].status(), OnlineStatus::Interrupted { .. });
            std::thread::sleep(Duration::from_millis(1));
            assert!(start.elapsed() < DEADLINE, "no disconnection");
        }
        assert!(interrupted, "the pause came first");
        assert!(matches!(
            pair.loops[0].status(),
            OnlineStatus::Disconnected { slot: 1 }
        ));
        // La boucle est arrêtée : plus de lecture d'entrée, plus de pas, aucune erreur.
        let (step, reads) = (pair.loops[0].game().unwrap().step(), pair.reads[0]);
        for _ in 0..10 {
            let [frame, _] = pair.tour([true, false]);
            assert_eq!(frame.unwrap(), OnlineFrame::default());
        }
        assert_eq!(pair.loops[0].game().unwrap().step(), step);
        assert_eq!(pair.reads[0], reads);
        assert!(pair.loops[0].failure().is_none());
        assert_straight_game(&pair.confirmed[0]);
    }

    #[test]
    fn a_panic_reading_the_input_removes_the_session() {
        let mut pair = pair(LinkSettings::default(), DuelSettings::default());
        pair.run(30);
        let err = pair.loops[0]
            .run_frame(STEP, || panic!("input reader broke"))
            .unwrap_err();
        assert_eq!(err, StepError::Panicked("input reader broke".into()));
        assert!(pair.loops[0].game().is_none());
        assert_eq!(pair.loops[0].failure(), Some("input reader broke"));
        assert_eq!(
            pair.loops[0]
                .run_frame(STEP, StepInput::default)
                .unwrap_err(),
            StepError::Stopped
        );
        assert!(
            matches!(pair.loops[0].status(), OnlineStatus::Failed(m) if m == "input reader broke")
        );
    }

    #[test]
    fn a_long_stall_catches_up_five_steps_at_most() {
        let mut pair = pair(LinkSettings::default(), DuelSettings::default());
        pair.run(30);
        let before = pair.loops[0].game().unwrap().step();
        let frame = pair.loops[0].run_frame(2.0, StepInput::default).unwrap();
        let after = pair.loops[0].game().unwrap().step();
        assert!(frame.new_steps <= StepClock::MAX_STEPS_PER_FRAME);
        assert!(after - before <= StepClock::MAX_STEPS_PER_FRAME);
    }

    #[test]
    fn merging_a_held_back_input_keeps_every_press_and_the_latest_hold() {
        use sb_sim::{Direction, Horizontal};
        let old = StepInput {
            jump: Button {
                pressed: true,
                held: false,
            },
            ..StepInput::default()
        };
        let new = StepInput {
            direction: Direction {
                horizontal: Horizontal::Left,
                ..Direction::default()
            },
            action: Button {
                pressed: true,
                held: true,
            },
            ..StepInput::default()
        };
        let merged = merge(old, new);
        assert!(merged.jump.pressed && !merged.jump.held);
        assert!(merged.action.pressed && merged.action.held);
        assert_eq!(merged.direction.horizontal, Horizontal::Left);
    }
}

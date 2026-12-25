//! Hôte solo de Flow (spec 007, tâche 15 ; ADR 0023, points 7 et 10), sans Godot : testé avec
//! `cargo test`. Un appel à `ParkourSolo::tick` par pas de l'horloge à 60 pas par seconde.
//!
//! `ParkourSolo` n'est pas un `MiniGame` : il a sa boucle à lui, avec les mêmes garanties que
//! `FrameLoop` et `Host` (rattrapage borné, panique attrapée, pause par le menu, un appui entre
//! deux pas arrive une seule fois). Aucune règle de jeu ici.

use std::panic::{AssertUnwindSafe, catch_unwind};

use sb_sim::{CourseId, ParkourSolo, StepInput};

use crate::game_loop::{StepError, panic_message};
use crate::view::StepClock;

pub struct FlowHost {
    /// `None` après une panique : jamais de reprise sur un état à moitié calculé (ADR 0002).
    solo: Option<ParkourSolo>,
    clock: StepClock,
    /// Recommencer demandé, pas encore donné à un pas.
    restart_pending: bool,
    menu_open: bool,
    failure: Option<String>,
    /// Nombre d'essais remplacés par un neuf : l'affichage remet alors ses repères à zéro.
    attempts: u32,
    /// Test seulement : le prochain pas panique.
    provoke_panic: bool,
}

impl FlowHost {
    pub fn new(course: CourseId) -> Self {
        Self {
            solo: Some(ParkourSolo::new(course)),
            clock: StepClock::default(),
            restart_pending: false,
            menu_open: false,
            failure: None,
            attempts: 0,
            provoke_panic: false,
        }
    }

    pub fn solo(&self) -> Option<&ParkourSolo> {
        self.solo.as_ref()
    }

    pub fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    pub fn attempts(&self) -> u32 {
        self.attempts
    }

    /// Un appui sur Recommencer : il part avec le prochain pas, une seule fois.
    pub fn request_restart(&mut self) {
        if !self.menu_open {
            self.restart_pending = true;
        }
    }

    pub fn set_menu_open(&mut self, open: bool) {
        self.menu_open = open;
        if open {
            self.restart_pending = false;
        }
    }

    pub fn is_paused(&self) -> bool {
        self.menu_open
    }

    pub fn provoke_panic(&mut self) {
        self.provoke_panic = true;
    }

    /// Avancement dans le pas courant.
    pub fn alpha(&self) -> f64 {
        self.clock.alpha()
    }

    /// Une image de `dt` secondes : les pas dus (au plus `StepClock::MAX_STEPS_PER_FRAME`), avec
    /// un appel de `next_input` par pas. En pause, les appuis sont lus et jetés et le temps n'est
    /// pas compté.
    pub fn run_frame(
        &mut self,
        dt: f64,
        mut next_input: impl FnMut() -> StepInput,
    ) -> Result<u32, StepError> {
        if self.solo.is_none() {
            return Err(StepError::Stopped);
        }
        if self.is_paused() {
            let _ = next_input();
            return Ok(0);
        }
        let steps = self.clock.push(dt);
        for _ in 0..steps {
            // Sortie de son `Option` : si le pas panique, elle n'est jamais remise.
            let Some(mut solo) = self.solo.take() else {
                return Err(StepError::Stopped);
            };
            let restart = std::mem::take(&mut self.restart_pending);
            let provoke = std::mem::take(&mut self.provoke_panic);
            let result = catch_unwind(AssertUnwindSafe(|| {
                assert!(!provoke, "panic asked by a test");
                let tick = solo.tick(&next_input(), restart);
                (solo, tick)
            }));
            match result {
                Ok((solo, tick)) => {
                    self.solo = Some(solo);
                    self.attempts += u32::from(tick.new_attempt);
                }
                Err(payload) => {
                    let message = panic_message(payload.as_ref());
                    self.failure = Some(message.clone());
                    return Err(StepError::Panicked(message));
                }
            }
        }
        Ok(steps)
    }
}

#[cfg(test)]
mod tests;

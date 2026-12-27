//! Hôte solo de Flow (spec 007, tâche 15 ; ADR 0023, points 7 et 10), sans Godot : testé avec
//! `cargo test`. Un appel à `ParkourSolo::tick` par pas de l'horloge à 60 pas par seconde.
//!
//! `ParkourSolo` n'est pas un `MiniGame` : il a sa boucle à lui, avec les mêmes garanties que
//! `FrameLoop` et `Host` (rattrapage borné, panique attrapée, pause par le menu, un appui entre
//! deux pas arrive une seule fois). Aucune règle de jeu ici.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use sb_sim::{
    CourseId, MiniGame, PARKOUR_RESTART_STEPS, ParkourSolo, RunStatus, SoloPhase, StepInput,
};

use crate::game_loop::{StepError, panic_message};
use crate::parkour_ghost::RecordGhost;
use crate::parkour_record::{LocalRecord, ParkourRecords, RunOutcome};
use crate::parkour_splits::{Gap, SplitGaps};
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
    /// Record local, `None` sans dossier.
    records: Option<ParkourRecords>,
    /// Ce que l'arrivée de l'essai affiché a donné.
    outcome: Option<RunOutcome>,
    /// Écarts de l'essai avec le record de son départ.
    gaps: SplitGaps,
    /// Fantôme du record, `None` sans dossier.
    ghost: Option<RecordGhost>,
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
            records: None,
            outcome: None,
            gaps: SplitGaps::default(),
            ghost: None,
        }
    }

    /// Comme [`FlowHost::new`], avec le record local du parcours, lu et écrit dans `dir`.
    pub fn with_records(course: CourseId, dir: &Path) -> Self {
        let records = ParkourRecords::open(dir, course);
        let record = records.record();
        Self {
            gaps: SplitGaps::new(record.map_or(&[], |record| &record.gate_ms)),
            ghost: Some(RecordGhost::new(course, record)),
            records: Some(records),
            ..Self::new(course)
        }
    }

    pub fn record(&self) -> Option<&LocalRecord> {
        self.records.as_ref()?.record()
    }

    /// L'arrivée affichée a battu le record (ou c'est le premier).
    pub fn new_record(&self) -> bool {
        matches!(self.outcome, Some(RunOutcome::NewRecord { .. }))
    }

    /// Le temps que l'arrivée affichée vient de battre ; `None` pour un premier record.
    pub fn beaten_ms(&self) -> Option<i32> {
        match self.outcome {
            Some(RunOutcome::NewRecord { previous_ms, .. }) => previous_ms,
            _ => None,
        }
    }

    /// Écart avec le record au dernier point de passage, tant qu'il est affiché.
    pub fn gap(&self) -> Option<Gap> {
        self.gaps.shown()
    }

    pub fn ghost(&self) -> Option<&RecordGhost> {
        self.ghost.as_ref()
    }

    /// Clé de catalogue du message sur le record, `None` s'il n'y a rien à dire.
    pub fn record_notice_key(&self) -> Option<&'static str> {
        match &self.outcome {
            Some(RunOutcome::Refused(_)) => Some("FLOW_RECORD_REFUSED"),
            // Tant qu'un record attend d'être écrit, même après une arrivée plus lente.
            _ if self.not_saved().is_some() => Some("FLOW_RECORD_NOT_SAVED"),
            Some(_) => None,
            None => self.records.as_ref()?.notice_key(),
        }
    }

    /// Le détail en français du même message, pour la console.
    pub fn record_detail(&self) -> Option<&str> {
        match &self.outcome {
            Some(RunOutcome::Refused(why)) => Some(why),
            _ if self.not_saved().is_some() => self.not_saved(),
            Some(_) => None,
            None => self.records.as_ref()?.notice(),
        }
    }

    /// En quittant le parcours : dernière tentative d'écrire un record en attente. Rend, en
    /// français et sans dossier, pourquoi il est perdu.
    pub fn close(&mut self) -> Option<String> {
        let why = self.records.as_mut()?.close()?;
        Some(format!(
            "record perdu, il n'a pas pu être enregistré : {why}"
        ))
    }

    /// Pourquoi un record de la session n'est pas encore écrit.
    fn not_saved(&self) -> Option<&str> {
        self.records.as_ref()?.not_saved()
    }

    /// Pas écoulés (interpolés) depuis la mort dans les piques, tant que l'essai mort est affiché.
    pub fn spike_death_age(&self) -> Option<f64> {
        let solo = self.solo.as_ref()?;
        let SoloPhase::Restarting { left } = solo.phase() else {
            return None;
        };
        (solo.game().run_view().status == RunStatus::Spiked)
            .then(|| f64::from(PARKOUR_RESTART_STEPS - left) + self.alpha())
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
            let records = &mut self.records;
            let result = catch_unwind(AssertUnwindSafe(|| {
                assert!(!provoke, "panic asked by a test");
                let tick = solo.tick(&next_input(), restart);
                let outcome = records
                    .as_mut()
                    .and_then(|records| records.on_tick(tick, solo.game()));
                (solo, tick, outcome)
            }));
            match result {
                Ok((solo, tick, outcome)) => {
                    let record = self.records.as_ref().and_then(ParkourRecords::record);
                    let gates = record.map_or(&[][..], |record| &record.gate_ms);
                    self.gaps
                        .on_tick(tick.new_attempt, &solo.game().run_view(), gates);
                    if let Some(ghost) = &mut self.ghost {
                        if outcome.is_some() {
                            ghost.prepare(record);
                        }
                        ghost.after_tick(tick, solo.game().step(), record);
                    }
                    self.solo = Some(solo);
                    self.attempts += u32::from(tick.new_attempt);
                    if tick.new_attempt {
                        self.outcome = None;
                    }
                    if outcome.is_some() {
                        self.outcome = outcome;
                    }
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

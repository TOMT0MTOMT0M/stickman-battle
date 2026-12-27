//! Écart avec le record aux points de passage et médailles de Flow (spec 007, critères 32 et 33 ;
//! ADR 0022, point 6). Sans Godot, testé avec `cargo test`. Aucune règle ici : les temps de
//! passage viennent de `sb_sim`, ceux du record du rejeu de son replay ([`LocalRecord::gate_ms`]).
//!
//! La durée d'affichage se compte en pas de la boucle solo, jamais avec une horloge. Le numéro de
//! pas de l'essai ne suffirait pas : il s'arrête à l'arrivée, l'écart resterait à l'écran.
//!
//! Le signe **(P)** marque un choix provisoire que la spec ne tranche pas.
//!
//! [`LocalRecord::gate_ms`]: crate::parkour_record::LocalRecord::gate_ms

// Pas encore branché dans `parkour_host.rs` et `flow_display.rs` : à retirer à ce moment-là.
#![cfg_attr(not(test), allow(dead_code))]

use sb_sim::RunView;

use crate::parkour_display::{passed_splits, time_text};

/// 2 s (Hugo, 20/12, réponse 43).
pub const GAP_STEPS: u8 = 120;

/// L'écart affiché, et combien de pas il reste encore à l'écran.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shown {
    gap_ms: i32,
    left: u8,
}

/// Suit les points franchis par l'essai en cours et les compare à ceux du record.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SplitGaps {
    /// Temps de passage du record au départ de l'essai ; vide sans record. Une copie : à
    /// l'arrivée, le record peut devenir l'essai lui-même.
    reference: Vec<i32>,
    /// Points de l'essai déjà vus.
    seen: usize,
    shown: Option<Shown>,
}

impl SplitGaps {
    /// Pour un premier essai. `record_gates` : les temps de passage du record, vide sans record.
    pub fn new(record_gates: &[i32]) -> Self {
        Self {
            reference: record_gates.to_vec(),
            ..Self::default()
        }
    }

    /// À appeler après chaque `ParkourSolo::tick`, avec son `new_attempt` et l'essai affiché.
    /// `record_gates` n'est lu que si l'essai est neuf.
    pub fn on_tick(&mut self, new_attempt: bool, run: &RunView, record_gates: &[i32]) {
        if new_attempt {
            *self = Self::new(record_gates);
        }
        self.shown = self.shown.and_then(|shown| {
            let left = shown.left.checked_sub(1).filter(|&left| left > 0)?;
            Some(Shown { left, ..shown })
        });
        let splits = passed_splits(run);
        if splits.len() <= self.seen {
            return;
        }
        self.seen = splits.len();
        // Deux points au même pas : le dernier. Un point que le record n'a pas franchi n'a pas
        // d'écart, et celui du point d'avant ne reste pas à sa place.
        let last = splits.len() - 1;
        self.shown = self.reference.get(last).map(|&record_ms| Shown {
            gap_ms: splits[last] - record_ms,
            left: GAP_STEPS,
        });
    }

    /// L'écart à afficher, `None` s'il n'y en a pas.
    pub fn shown(&self) -> Option<Gap> {
        self.shown.map(|shown| Gap::new(shown.gap_ms))
    }
}

/// Un écart prêt à être dessiné.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gap {
    /// « −0,32 s » : plus rapide que le record ; « +0,32 s » : plus lent.
    pub text: String,
    /// Plus lent que le record, au centième affiché.
    pub behind: bool,
}

impl Gap {
    /// Au centième, le reste coupé (P) : l'écart écrit n'est jamais plus grand que le vrai, et
    /// moins d'un centième s'écrit « 0,00 s », sans signe.
    fn new(gap_ms: i32) -> Self {
        let hundredths = gap_ms / 10;
        let sign = match hundredths {
            ..0 => "\u{2212}",
            0 => "",
            1.. => "+",
        };
        let size = hundredths.unsigned_abs();
        Self {
            text: format!("{sign}{},{:02} s", size / 100, size % 100),
            behind: hundredths > 0,
        }
    }
}

/// Les trois temps de médaille d'un parcours, en ms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MedalTimes {
    pub gold: i32,
    pub silver: i32,
    pub bronze: i32,
}

/// Or +10 %, argent +25 %, bronze +50 % du temps du créateur, chacun arrondi au centième de
/// seconde vers le haut (Hugo, 20/12, réponse 42 et série 2, n° 31). `None` si le temps du
/// créateur n'en est pas un. À remplacer par la fonction de `sb_replay` quand elle existera.
pub fn medal_times(creator_ms: i32) -> Option<MedalTimes> {
    let creator = u64::try_from(creator_ms).ok().filter(|&ms| ms > 0)?;
    let at = |percent: u64| i32::try_from((creator * percent).div_ceil(1000) * 10).ok();
    Some(MedalTimes {
        gold: at(110)?,
        silver: at(125)?,
        bronze: at(150)?,
    })
}

/// Une ligne du tableau des 4 temps à battre.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MedalRow {
    /// Clé du nom dans les catalogues de Godot.
    pub key: &'static str,
    /// Le temps à faire, ou « ??? » pour celui du créateur tant que l'or n'est pas obtenu.
    pub time: String,
    /// Obtenue : le record fait ce temps ou mieux (P : l'égalité suffit).
    pub reached: bool,
}

/// Les 4 temps à battre, du plus rapide au plus lent. Vide sans temps du créateur (ADR 0022,
/// point 6). `record_ms` : le record du joueur.
pub fn medal_rows(creator_ms: Option<i32>, record_ms: Option<i32>) -> Vec<MedalRow> {
    let Some((creator, medals)) = creator_ms.and_then(|ms| Some((ms, medal_times(ms)?))) else {
        return Vec::new();
    };
    let reached = |ms: i32| record_ms.is_some_and(|record| record <= ms);
    let row = |key, ms| MedalRow {
        key,
        time: time_text(ms),
        reached: reached(ms),
    };
    let mut rows = vec![
        row("FLOW_MEDAL_CREATOR", creator),
        row("FLOW_MEDAL_GOLD", medals.gold),
        row("FLOW_MEDAL_SILVER", medals.silver),
        row("FLOW_MEDAL_BRONZE", medals.bronze),
    ];
    if !reached(medals.gold) {
        rows[0].time = "???".to_owned();
    }
    rows
}

#[cfg(test)]
mod tests;

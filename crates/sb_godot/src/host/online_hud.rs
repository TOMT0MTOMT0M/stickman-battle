//! Ce que la partie en ligne affiche en plus du jeu (spec 003, critères 48 et 49), d'après l'état de
//! l'hôte : les textes sont dans `online_texts`, ici seulement lequel. Rien n'y est décidé.

use super::{Host, RematchState};
use crate::match_end::end_step;
use crate::online_texts::{self, Banner, Hud};

impl Host {
    /// Le texte et le ping de la partie en ligne, `None` hors ligne.
    ///
    /// « Forfait dans 60 s » et « Victoire par forfait » ne se lisent que dans un match qui se joue :
    /// une fin affichée, même seulement prédite, ou une revanche qui s'ouvre ont leurs propres mots.
    pub fn online_hud(&self) -> Option<Hud> {
        let online = self.online.as_ref()?;
        let status = online.status();
        let group = online.group_view();
        let mut hud = online_texts::hud_for(&status, online.local_slot(), online.ping_ms(), group);
        let special = if self.rematch.is_opening() {
            online_texts::rematch_opening_banner(&status, group)
        } else if self.online_round_settled() {
            online_texts::after_round_banner(&status, group, self.sabre().is_some())
        } else if self.game().and_then(end_step).is_some() {
            online_texts::unconfirmed_end_banner(&status, group)
        } else {
            None
        };
        if let Some(banner) = special {
            hud.banner = banner;
        }
        // La revanche ne s'est pas ouverte : l'écran de résultat dit pourquoi, plus rien n'est
        // attendu ici.
        let left = self.rematch_state() == RematchState::Left;
        if left && (self.rematch.is_parked() || !status.is_final()) {
            hud.banner = Banner::default();
        }
        Some(hud)
    }
}

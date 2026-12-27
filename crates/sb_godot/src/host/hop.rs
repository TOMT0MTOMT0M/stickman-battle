//! Hop dans l'hôte (spec 017, tâche 6) : la partie locale de F10 et de `--hop=<n>`, et ce que
//! l'affichage lit en plus de ses vues. Comme pour les autres jeux, tout est décidé ici et
//! `main.gd` ne fait que demander et afficher la réponse.

use sb_replay::GameSetup;
use sb_sim::{HOP_SOLO_SEED, Hop};

use super::{Host, ONLINE_REFUSAL, STOPPED, Start};

/// Nombre de joueurs de F10 quand rien ne le précise : 1, le solo (spec 017, découpage).
pub const LOCAL_HOP_PLAYERS: usize = 1;

/// Graine du Hop local à plusieurs : fixe, écrite ici, comme celle du Last Stand local (H).
pub const LOCAL_HOP_SEED: u64 = 1;

impl Start {
    /// Hop local de `players` joueurs (1 à 8, sinon `Host::start` refuse). Seul, la graine publique
    /// du solo : un record ne se compare que sur la même suite de lasers (spec 017).
    pub fn hop(players: usize) -> Self {
        Self {
            players,
            seed: if players == 1 {
                HOP_SOLO_SEED
            } else {
                LOCAL_HOP_SEED
            },
            game: GameSetup::Hop,
        }
    }
}

impl Host {
    /// Le Hop affiché, si le jeu affiché en est un.
    pub fn hop(&self) -> Option<&Hop> {
        self.game()?.as_hop()
    }

    /// Le joueur de cet écran : celui de la session en ligne, le premier en local, personne
    /// pendant une relecture.
    pub fn local_slot(&self) -> Option<usize> {
        match (&self.replay, &self.online) {
            (Some(_), _) => None,
            (None, Some(online)) => online.local_slot(),
            (None, None) => self.lp.as_ref().map(|_| 0),
        }
    }

    /// F10 et `--hop=<n>` : une partie neuve de Hop à `players` joueurs (1 à 8, le joueur 1 aux
    /// commandes, les autres sans entrée), même si Hop est déjà affiché ; F4 ou F8 en sortent (P).
    /// Refusé pendant une relecture, une partie en ligne ou après une panique, et avec un `--duel`
    /// ou un `--room` sur la ligne de commande (`online_asked`) ; rien n'est alors touché. `Ok` :
    /// le texte à afficher.
    pub fn start_hop(&mut self, players: usize, online_asked: bool) -> Result<String, String> {
        if online_asked {
            return Err(
                "--hop est réservé au jeu local : retire --hop, ou --duel et --room.".to_owned(),
            );
        }
        if self.online_active() {
            return Err(ONLINE_REFUSAL.replace("{key}", "F10"));
        }
        if self.is_stopped() {
            return Err(STOPPED.to_owned());
        }
        if self.replay.is_some() {
            return Err("F10 est ignoré pendant une relecture : F6 d'abord.".to_owned());
        }
        if !(Hop::MIN_PLAYERS..=Hop::MAX_PLAYERS).contains(&players) {
            return Err(players_refusal(players));
        }
        if !self.start(Start::hop(players)) {
            return Err("F10 : la partie n'a pas pu démarrer.".to_owned());
        }
        let who = if players == 1 {
            "Hop en solo.".to_owned()
        } else {
            format!(
                "Hop local à {players} joueurs : le joueur 1 est aux commandes, les autres \
                 restent immobiles."
            )
        };
        Ok(format!("{who} F10 recommence, F4 ou F8 changent de jeu."))
    }
}

/// Refus d'un nombre de joueurs, quel que soit son texte (`-1` : illisible).
pub fn players_refusal(players: impl std::fmt::Display) -> String {
    format!(
        "Hop se joue de {} à {} joueurs, pas {players} (--hop=<n>).",
        Hop::MIN_PLAYERS,
        Hop::MAX_PLAYERS
    )
}

#[cfg(test)]
mod tests {
    use sb_replay::HOP_GAME_ID;
    use sb_sim::{ArenaId, MiniGame, StepInput};

    use super::*;

    const STEP: f64 = 1.0 / 60.0;

    fn idle(host: &mut Host, steps: u32) {
        for _ in 0..steps {
            host.update(STEP, StepInput::default).unwrap();
        }
    }

    fn header_seed(host: &Host) -> u64 {
        let recording = host.lp().unwrap().recording().unwrap();
        recording.replay().unwrap().header().seed
    }

    #[test]
    fn the_solo_has_the_public_seed_and_a_local_group_its_own() {
        let mut host = Host::default();
        host.start_hop(1, false).unwrap();
        assert_eq!(header_seed(&host), HOP_SOLO_SEED);
        for players in [2, 8] {
            host.start_hop(players, false).unwrap();
            assert_eq!(header_seed(&host), LOCAL_HOP_SEED);
            assert_eq!(host.hop().unwrap().player_count(), players);
        }
    }

    #[test]
    fn f10_starts_again_and_the_other_keys_leave() {
        let mut host = Host::default();
        assert!(host.start(Start::sandbox(1, 1, ArenaId::TestArena)));
        host.start_hop(1, false).unwrap();
        assert_eq!(host.game_id(), Some(HOP_GAME_ID));
        idle(&mut host, 20);
        host.start_hop(1, false).unwrap();
        assert_eq!(host.hop().unwrap().step(), 0, "a new game, not the sandbox");
        assert!(host.switch_arena().unwrap_err().contains("Hop"));
        host.toggle_sabre().unwrap();
        assert!(host.hop().is_none() && host.sabre().is_some());
        host.start_hop(3, false).unwrap();
        host.toggle_last_stand(2).unwrap();
        assert!(host.hop().is_none() && host.last_stand().is_some());
    }

    #[test]
    fn a_refused_hop_leaves_the_game_shown() {
        let mut host = Host::default();
        assert!(host.start(Start::sandbox(1, 1, ArenaId::TestArena)));
        let epoch = host.epoch();
        for players in [0, 9] {
            assert!(
                host.start_hop(players, false)
                    .unwrap_err()
                    .contains("1 à 8")
            );
        }
        assert!(host.start_hop(1, true).unwrap_err().contains("jeu local"));
        assert_eq!(host.epoch(), epoch);
    }
}

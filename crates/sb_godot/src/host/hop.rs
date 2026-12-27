//! Hop dans l'hôte (spec 017, tâche 6) : la partie locale de F10 et de `--hop=<n>`, et ce que
//! l'affichage lit en plus de ses vues. Comme pour les autres jeux, tout est décidé ici et
//! `main.gd` ne fait que demander et afficher la réponse.

use sb_replay::GameSetup;
use sb_sim::{HOP_SOLO_SEED, Hop};

use super::{Host, ONLINE_REFUSAL, STOPPED, Start};

/// Nombre de joueurs de F10 quand rien ne le précise : 1, le solo (spec 017, découpage).
pub const LOCAL_HOP_PLAYERS: usize = 1;

impl Start {
    /// Hop local de `players` joueurs (1 à 8, sinon `Host::start` refuse).
    pub fn hop(players: usize) -> Self {
        Self {
            players,
            seed: HOP_SOLO_SEED,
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

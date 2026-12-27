//! Textes affichés pendant un duel en ligne (spec 003, critères 48 et 49, tâche 13) : ping,
//! avertissement de ping, synchronisation, pause, forfait, erreur. Fonctions pures, testées sans
//! Godot : elles lisent l'état de la boucle en ligne (`OnlineStatus`, ping) et ne décident
//! d'aucune règle de jeu. Le forfait est annoncé par le pont, pas par `ranking()` (décision du
//! jour, `docs/decisions-jour.md`).

use std::time::Duration;

use sb_net::transport::card::MatchDifference;
use sb_net::transport::pairing::PairingError;
use sb_net::{GROUP_SYNC_TIMEOUT, NetError, PeerLink, PeerView, SyncProgress};
use sb_sim::{LastStandArenaId, MAX_PLAYERS as PAIRING_MAX, SabreArenaId};

use crate::duel::split_card_game;
use crate::online_loop::OnlineStatus;

/// À partir de ce nombre de joueurs, la partie en ligne est un groupe : textes de groupe (qui
/// manque, qui est attendu, fin pour tout le groupe) au lieu de ceux du duel (spec 006, tâches 7
/// et 20). À 2 joueurs, même lancé par `--room`, ce sont les textes du duel, forfait compris.
pub const GROUP_MIN_PLAYERS: usize = 3;

/// Ce que la session d'un groupe dit de ses pairs, lu à chaque image par la boucle en ligne
/// (seulement à partir de `GROUP_MIN_PLAYERS` joueurs) : de quoi écrire les textes de groupe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupView {
    /// Joueurs de la partie, le joueur local compris.
    pub players: usize,
    pub sync: SyncProgress,
    pub peers: Vec<PeerView>,
    /// Emplacements dont la partie attend les entrées (`Session::waiting_for`).
    pub waiting_for: Vec<usize>,
    /// Emplacements signalés interrompus (`Session::interrupted`).
    pub interrupted: Vec<usize>,
    /// Emplacements déclarés déconnectés (`Session::disconnected`).
    pub disconnected: Vec<usize>,
}

/// Nom d'un joueur à l'écran : « J1 » à « J8 », l'emplacement plus un.
pub fn slot_name(slot: usize) -> String {
    format!("J{}", slot + 1)
}

/// « J2 », « J2 et J3 », « J2, J3 et J5 ».
pub fn slot_names(slots: &[usize]) -> String {
    match slots {
        [] => String::new(),
        [one] => slot_name(*one),
        [init @ .., last] => {
            let first: Vec<String> = init.iter().map(|&slot| slot_name(slot)).collect();
            format!("{} et {}", first.join(", "), slot_name(*last))
        }
    }
}

/// Au-dessus de ce ping (ms), l'avertissement s'affiche (critère 48, H).
pub const PING_WARNING_MS: u32 = 150;

/// Texte du ping : « — » tant qu'il n'est pas connu (`None` : synchronisation, première seconde,
/// état final). `Some(0)` s'affiche « < 1 ms » : GGRS mesure en millisecondes entières, donc sur
/// la boucle locale l'aller-retour vaut vraiment 0, et `sb_net` ne rend `Some` qu'à partir de la
/// première seconde de jeu (un 0 d'avant la première mesure y reste possible, ADR 0010).
pub fn ping_text(ping_ms: Option<u32>) -> String {
    match ping_ms {
        None => "Ping : —".to_owned(),
        Some(0) => "Ping : < 1 ms".to_owned(),
        Some(ms) => format!("Ping : {ms} ms"),
    }
}

/// L'avertissement de ping est-il affiché ? Seulement avec une mesure au-dessus du seuil.
pub fn ping_warning(ping_ms: Option<u32>) -> bool {
    ping_ms.is_some_and(|ms| ms > PING_WARNING_MS)
}

/// Texte de l'avertissement de ping.
pub fn ping_warning_text() -> String {
    format!("Ping élevé : au-dessus de {PING_WARNING_MS} ms, le duel risque de saccader.")
}

/// Tout ce que le duel écrit en plus du jeu, pour un état et un ping donnés (lu par
/// `SimDisplay.online_hud`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hud {
    pub ping: String,
    /// L'avertissement de ping, seulement quand il y a une mesure au-dessus du seuil.
    pub warning: Option<String>,
    pub banner: Banner,
    /// Une ligne par pair (« J2 : 12 ms »), vide au duel.
    pub peers: Vec<String>,
}

#[allow(dead_code)] // le duel passe par `hud_for` ; gardé : ses tests fixent les textes du duel
pub fn hud(status: &OnlineStatus, local_slot: Option<usize>, ping_ms: Option<u32>) -> Hud {
    hud_for(status, local_slot, ping_ms, None)
}

/// Comme `hud`, avec la lecture d'un groupe quand il y en a une : ping par pair et maximum,
/// textes de groupe. Sans `group`, ce sont exactement ceux du duel.
pub fn hud_for(
    status: &OnlineStatus,
    local_slot: Option<usize>,
    ping_ms: Option<u32>,
    group: Option<&GroupView>,
) -> Hud {
    let Some(group) = group else {
        return Hud {
            ping: ping_text(ping_ms),
            warning: ping_warning(ping_ms).then(ping_warning_text),
            banner: banner(status, local_slot),
            peers: Vec::new(),
        };
    };
    let worst = group_ping_max(&group.peers);
    Hud {
        ping: group_ping_text(worst),
        warning: ping_warning(worst).then(group_ping_warning_text),
        banner: group_banner(status, group),
        peers: group_ping_lines(&group.peers),
    }
}

/// Le plus grand ping des pairs mesurés, `None` sans aucune mesure.
pub fn group_ping_max(peers: &[PeerView]) -> Option<u32> {
    peers.iter().filter_map(|peer| peer.ping_ms).max()
}

/// Texte du ping maximal d'un groupe, avec les conventions du duel (« — », « < 1 ms »).
pub fn group_ping_text(worst: Option<u32>) -> String {
    match worst {
        None => "Ping max : —".to_owned(),
        Some(0) => "Ping max : < 1 ms".to_owned(),
        Some(ms) => format!("Ping max : {ms} ms"),
    }
}

/// Avertissement de ping d'un groupe (même seuil que le duel).
pub fn group_ping_warning_text() -> String {
    format!("Ping élevé : au-dessus de {PING_WARNING_MS} ms, la partie risque de saccader.")
}

/// Le ping de chaque pair, un texte par pair, par emplacement croissant : « J2 : 12 ms »,
/// « J3 : — » sans mesure, « J4 : < 1 ms » pour 0, « J5 : déconnecté ».
pub fn group_ping_lines(peers: &[PeerView]) -> Vec<String> {
    peers
        .iter()
        .map(|peer| {
            let name = slot_name(peer.slot);
            match (peer.link, peer.ping_ms) {
                (PeerLink::Disconnected, _) => format!("{name} : déconnecté"),
                (_, None) => format!("{name} : —"),
                (_, Some(0)) => format!("{name} : < 1 ms"),
                (_, Some(ms)) => format!("{name} : {ms} ms"),
            }
        })
        .collect()
}

/// Le texte d'état d'un groupe : synchronisation (combien sont prêts, qui manque), attente (qui
/// est attendu), pause avant la fin, fin par déconnexion. Jamais de forfait ni de « la partie
/// continue » : une déconnexion finit la partie de tout le groupe (décision de Tom, 19 décembre
/// 2026, `docs/decisions-jour.md`).
pub fn group_banner(status: &OnlineStatus, group: &GroupView) -> Banner {
    let text = match status {
        OnlineStatus::Synchronizing => {
            let sync = &group.sync;
            let mut text = format!(
                "Synchronisation : {} sur {} prêts.",
                sync.synchronized, sync.total
            );
            match sync.missing.as_slice() {
                [] => {}
                [one] => text.push_str(&format!("\nManque : {}.", slot_name(*one))),
                many => text.push_str(&format!("\nManquent : {}.", slot_names(many))),
            }
            text
        }
        OnlineStatus::Interrupted { slot, remaining } => {
            let who = if group.interrupted.is_empty() {
                vec![*slot]
            } else {
                group.interrupted.clone()
            };
            format!(
                "Connexion interrompue : la partie est en pause.\n\
                 On attend {}. Fin de la partie pour tout le groupe dans {} s si la connexion \
                 ne revient pas.",
                slot_names(&who),
                seconds_left(*remaining)
            )
        }
        OnlineStatus::Disconnected { slot } => {
            let who = if group.disconnected.is_empty() {
                vec![*slot]
            } else {
                group.disconnected.clone()
            };
            let verb = if who.len() == 1 {
                "est déconnecté"
            } else {
                "sont déconnectés"
            };
            format!(
                "{} {verb} : la partie est terminée pour tout le groupe.",
                slot_names(&who)
            )
        }
        OnlineStatus::Running if !group.waiting_for.is_empty() => {
            format!("En attente de {}.", slot_names(&group.waiting_for))
        }
        OnlineStatus::Running | OnlineStatus::Desynchronized { .. } | OnlineStatus::Failed(_) => {
            String::new()
        }
    };
    // Seule l'attente est teintée, de la couleur du joueur attendu (le premier s'il y en a
    // plusieurs, critère 35) ; les fins et la synchronisation restent en texte d'interface.
    let slot = match status {
        OnlineStatus::Running => group.waiting_for.first().copied(),
        _ => None,
    };
    Banner { text, slot }
}

/// « J2 ne répond plus », « J2 et J4 sont partis » ; `None` si personne ne manque.
fn departure(status: &OnlineStatus, group: Option<&GroupView>) -> Option<String> {
    let (slot, known, verb) = match status {
        OnlineStatus::Interrupted { slot, .. } => (
            *slot,
            group.map(|g| &g.interrupted),
            ["ne répond plus", "ne répondent plus"],
        ),
        OnlineStatus::Disconnected { slot } => (
            *slot,
            group.map(|g| &g.disconnected),
            ["est parti", "sont partis"],
        ),
        _ => return None,
    };
    let who = known
        .filter(|slots| !slots.is_empty())
        .map_or_else(|| vec![slot], Vec::clone);
    Some(format!(
        "{} {}",
        slot_names(&who),
        verb[usize::from(who.len() > 1)]
    ))
}

/// Un joueur part, ou ne répond plus, alors que la manche est finie et ses pas confirmés : le
/// classement affiché ne changera pas. Ni forfait ni fin de partie à annoncer, à 2 joueurs comme
/// à plus. `None` : rien à dire, l'état a son texte ordinaire.
/// `sabre` : un match de Sabre, sinon une manche.
pub fn after_round_banner(
    status: &OnlineStatus,
    group: Option<&GroupView>,
    sabre: bool,
) -> Option<Banner> {
    let end = if sabre {
        "Le match est fini, le résultat reste."
    } else {
        "La manche est finie, le classement reste."
    };
    Some(Banner {
        text: format!("{}. {end}", departure(status, group)?),
        slot: None,
    })
}

/// La même chose quand la fin affichée n'est encore que prédite : le perdant ne doit pas lire qu'il a
/// gagné par forfait un match dont il voit la défaite, et rien ne dit que cette fin restait vraie.
pub fn unconfirmed_end_banner(status: &OnlineStatus, group: Option<&GroupView>) -> Option<Banner> {
    let gone = departure(status, group)?;
    Some(Banner {
        text: if status.is_final() {
            format!("{gone} avant la confirmation du résultat.")
        } else {
            format!("{gone}. Le résultat n'est pas encore confirmé.")
        },
        slot: None,
    })
}

/// La même chose pendant qu'une revanche s'ouvre : personne ne gagne un match qui n'a pas commencé.
/// `gone` : ceux dont le silence est sûr. L'état de la session nomme aussi ceux que le jeu attend,
/// qui sont peut-être là : sans certitude, aucun nom.
pub fn rematch_opening_banner(status: &OnlineStatus, gone: &[usize]) -> Option<Banner> {
    if !matches!(status, OnlineStatus::Interrupted { .. }) {
        return None;
    }
    let who = match gone {
        [] => "Un joueur ne répond plus".to_owned(),
        [one] => format!("{} ne répond plus", slot_name(*one)),
        many => format!("{} ne répondent plus", slot_names(many)),
    };
    Some(Banner {
        text: format!("{who}. La revanche attend."),
        slot: None,
    })
}

/// La revanche s'est arrêtée avant que tous y jouent, `gone` comme ci-dessus.
pub fn rematch_left_banner(gone: &[usize]) -> Banner {
    let text = match gone {
        [] => "La revanche n'a pas pu s'ouvrir.".to_owned(),
        [one] => format!("{} est parti : pas de revanche.", slot_name(*one)),
        many => format!("{} sont partis : pas de revanche.", slot_names(many)),
    };
    Banner { text, slot: None }
}

/// Ce qu'il faut écrire au milieu de l'écran.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Banner {
    /// Vide quand rien ne s'annonce (partie en cours).
    pub text: String,
    /// Joueur dont la couleur teinte le texte (la victoire par forfait est celle du joueur
    /// resté), `None` : texte d'interface.
    pub slot: Option<usize>,
}

/// Le texte d'état de la partie en ligne : synchronisation, pause avant forfait, victoire par
/// forfait. Les erreurs (désynchronisation, erreur de session) ont leur écran : `error_text`.
pub fn banner(status: &OnlineStatus, local_slot: Option<usize>) -> Banner {
    match status {
        OnlineStatus::Synchronizing => Banner {
            text: "Synchronisation avec l'adversaire…".to_owned(),
            slot: None,
        },
        OnlineStatus::Interrupted { remaining, .. } => Banner {
            text: format!(
                "Connexion interrompue : la partie est en pause.\n\
                 Forfait dans {} s si l'adversaire ne revient pas.",
                seconds_left(*remaining)
            ),
            slot: None,
        },
        OnlineStatus::Disconnected { .. } => Banner {
            text: "Victoire par forfait : l'adversaire s'est déconnecté.".to_owned(),
            slot: local_slot,
        },
        OnlineStatus::Running | OnlineStatus::Desynchronized { .. } | OnlineStatus::Failed(_) => {
            Banner::default()
        }
    }
}

/// Secondes restantes, arrondies au-dessus, 1 au minimum : « Forfait dans 0 s » ne s'affiche
/// jamais (à zéro, le forfait est déclaré et l'état n'est plus « interrompu »).
fn seconds_left(remaining: Duration) -> u64 {
    (remaining.as_secs() + u64::from(remaining.subsec_nanos() > 0)).max(1)
}

/// Texte français d'une erreur de session ou de rollback, par cas : les messages de `NetError`
/// sont en anglais et ne s'affichent pas tels quels.
#[allow(dead_code)] // idem : le duel passe par `net_error_text_for`
pub fn net_error_text(error: &NetError) -> String {
    net_error_text_for(error, 2)
}

/// `net_error_text` pour une partie de `players` joueurs : à partir de `GROUP_MIN_PLAYERS`, la
/// désynchronisation parle du groupe et l'échéance de synchronisation nomme les joueurs qui
/// manquent.
pub fn net_error_text_for(error: &NetError, players: usize) -> String {
    let group = players >= GROUP_MIN_PLAYERS;
    match error {
        NetError::Desync { step } if group => group_desync_text(*step),
        NetError::SyncTimeout { missing } => sync_timeout_text(missing),
        NetError::Desync { step } => desync_text(*step),
        NetError::Setup(_) => "la connexion n'a pas pu se faire. Relance la partie.".to_owned(),
        // Arrive aussi en pleine partie (`session.rs`, `advance_frame`).
        NetError::Session(_) => "la connexion a été perdue. Relance la partie.".to_owned(),
        NetError::Rollback(_) => "le rollback ne colle plus au jeu (erreur interne)".to_owned(),
        NetError::ConfirmedStepReplayed { step, .. } => {
            format!("un pas déjà confirmé a été rejoué (pas {step})")
        }
        NetError::StepSkipped { step, .. } => format!("un pas manque avant le pas {step}"),
        NetError::UnreadDisconnection => {
            "une déconnexion n'a pas été lue avant un pas confirmé".to_owned()
        }
        NetError::OtherMatch { others } => other_match_text(others),
    }
}

/// Nom d'un jeu à l'écran, d'après son numéro d'en-tête.
pub fn game_title(game: u8) -> String {
    match game {
        sb_replay::SANDBOX_GAME_ID => "Bac à sable".to_owned(),
        sb_replay::SABRE_GAME_ID => "Sabre".to_owned(),
        sb_replay::LAST_STAND_GAME_ID => "Last Stand".to_owned(),
        other => format!("Jeu n° {other}"),
    }
}

/// Le même nom dans une phrase : « au bac à sable », « à Last Stand ».
fn playing(game: u8) -> String {
    match game {
        sb_replay::SANDBOX_GAME_ID => "au bac à sable".to_owned(),
        sb_replay::SABRE_GAME_ID => "au Sabre".to_owned(),
        other => format!("à {}", game_title(other)),
    }
}

/// Nom d'une arène dans une phrase, après « sur ». `game` et `arena` : les numéros de
/// `duel::split_card_game`. Une arène que ce jeu ne connaît pas n'a pas de nom.
fn arena_name(game: u8, arena: u8) -> &'static str {
    const FLAT: &str = "l'arène plate";
    const UNKNOWN: &str = "une arène inconnue";
    match game {
        sb_replay::SABRE_GAME_ID => match SabreArenaId::from_u8(arena) {
            Some(SabreArenaId::Flat) => FLAT,
            Some(SabreArenaId::Ledges) => "Les Corniches",
            None => UNKNOWN,
        },
        sb_replay::LAST_STAND_GAME_ID => match LastStandArenaId::from_u8(arena) {
            Some(LastStandArenaId::Flat) => FLAT,
            Some(LastStandArenaId::HangingRoof) => "Le Toit suspendu",
            None => UNKNOWN,
        },
        _ => UNKNOWN,
    }
}

/// Refus, avant d'ouvrir Steam, d'un numéro d'arène que le jeu `game` n'a pas.
pub fn unknown_arena_text(game: u8) -> String {
    format!(
        "cette arène n'existe pas {}. Choisis une autre arène, puis relance la partie.",
        playing(game)
    )
}

/// Ce qui diffère entre deux cartes, l'octet du jeu séparé en jeu et arène (`split_card_game`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mismatch {
    Version(Option<(u32, u32)>),
    Game { here: u8, there: u8 },
    Arena { game: u8, here: u8, there: u8 },
    Players { here: u8, there: u8 },
    Seed,
}

impl From<MatchDifference> for Mismatch {
    fn from(difference: MatchDifference) -> Self {
        match difference {
            MatchDifference::Version(versions) => Mismatch::Version(versions),
            MatchDifference::Game { here, there } => {
                let ((game, here), (other, there)) =
                    (split_card_game(here), split_card_game(there));
                if game == other {
                    Mismatch::Arena { game, here, there }
                } else {
                    Mismatch::Game {
                        here: game,
                        there: other,
                    }
                }
            }
            MatchDifference::Players { here, there } => Mismatch::Players { here, there },
            MatchDifference::Seed => Mismatch::Seed,
        }
    }
}

/// Des machines ne jouent pas à la même partie : la première chose à corriger (version, puis jeu,
/// puis arène, puis nombre de joueurs, puis liste), les joueurs qui diffèrent, et quoi faire.
fn other_match_text(others: &[(usize, MatchDifference)]) -> String {
    let others: Vec<(usize, Mismatch)> = others
        .iter()
        .map(|&(slot, difference)| (slot, difference.into()))
        .collect();
    let rank = |difference: &Mismatch| match difference {
        Mismatch::Version(_) => 0,
        Mismatch::Game { .. } => 1,
        Mismatch::Arena { .. } => 2,
        Mismatch::Players { .. } => 3,
        Mismatch::Seed => 4,
    };
    let Some((_, first)) = others.iter().min_by_key(|(_, difference)| rank(difference)) else {
        return "les PC ne jouent pas à la même partie. Choisis le même jeu dans le menu, puis \
                relance la partie."
            .to_owned();
    };
    let slots: Vec<usize> = others
        .iter()
        .filter(|(_, difference)| difference == first)
        .map(|&(slot, _)| slot)
        .collect();
    let who = slot_names(&slots);
    let (has, plays, waits) = if slots.len() == 1 {
        ("n'a", "joue", "attend")
    } else {
        ("n'ont", "jouent", "attendent")
    };
    match *first {
        Mismatch::Version(versions) => {
            let detail = match versions {
                Some((here, there)) => format!(" (règles {there}, ici {here})"),
                None => String::new(),
            };
            format!(
                "{who} {has} pas la même version du jeu{detail}. Installe la même version sur \
                 tous les PC, puis relance la partie."
            )
        }
        Mismatch::Game { here, there } => format!(
            "{who} {plays} {}, tu joues {}. Choisis le même jeu dans le menu sur tous les PC, \
             puis relance la partie.",
            playing(there),
            playing(here)
        ),
        Mismatch::Arena { game, here, there } => format!(
            "{who} {plays} sur {}, tu joues sur {}. Choisis la même arène sur tous les PC, puis \
             relance la partie.",
            arena_name(game, there),
            arena_name(game, here)
        ),
        Mismatch::Players { here, there } => format!(
            "{who} {waits} une partie à {there} joueurs, toi à {here} joueurs. Entre la même \
             liste de joueurs sur tous les PC, puis relance la partie."
        ),
        Mismatch::Seed => format!(
            "{who} {has} pas la même liste de joueurs que toi. Entre la même liste sur tous les \
             PC, puis relance la partie."
        ),
    }
}

/// Le même refus dans un duel lancé par `--duel` (spec 003, critère 58) : une seule machine en
/// face, « ton adversaire ». Un groupe de 2 joueurs (`--room`) garde `other_match_text`, dont les
/// noms (J1, J2) sont les siens.
pub fn duel_other_match_text(others: &[(usize, MatchDifference)]) -> String {
    let Some(&(_, difference)) = others.first() else {
        return "les deux PC ne jouent pas à la même partie. Choisis le même jeu dans le menu \
                sur les deux PC."
            .to_owned();
    };
    match Mismatch::from(difference) {
        Mismatch::Version(versions) => {
            let detail = match versions {
                Some((here, there)) => {
                    format!("ton adversaire a les règles {there}, toi les {here}")
                }
                None => "ton adversaire n'a pas la même version du jeu que toi".to_owned(),
            };
            format!("{detail}. Mets le jeu à jour sur les deux PC, puis relance le duel.")
        }
        Mismatch::Game { here, there } => format!(
            "ton adversaire joue {}, tu joues {}. Choisis le même jeu dans le menu sur les \
             deux PC.",
            playing(there),
            playing(here)
        ),
        Mismatch::Arena { game, here, there } => format!(
            "ton adversaire joue sur {}, tu joues sur {}. Choisis la même arène sur les deux PC, \
             puis relance le duel.",
            arena_name(game, there),
            arena_name(game, here)
        ),
        Mismatch::Players { here, there } => format!(
            "ton adversaire attend une partie à {there} joueurs, toi à {here} joueurs. \
             Choisis « SABRE, duel à 2 » dans « JOUER EN LIGNE » sur les deux PC."
        ),
        Mismatch::Seed => {
            "ton adversaire n'attend pas le même duel que toi. Il est peut-être encore dans la \
             partie d'avant : qu'il revienne au menu. Sinon, vérifie l'identifiant de l'adversaire \
             sur les deux PC. Puis relance le duel."
                .to_owned()
        }
    }
}

/// Désynchronisation d'un groupe : sans « adversaire ». Un autre jeu, une autre version des règles
/// ou une autre liste sont refusés avant le départ (`other_match_text`) : ce n'est donc plus la
/// cause à chercher ici.
fn group_desync_text(step: u32) -> String {
    format!(
        "Désynchronisation : les machines du groupe ne calculent plus la même partie (contrôle \
         du pas {step})."
    )
}

/// Échéance de synchronisation d'un groupe : les joueurs qui n'ont pas répondu.
fn sync_timeout_text(missing: &[usize]) -> String {
    let limit = GROUP_SYNC_TIMEOUT.as_secs();
    let who = match missing {
        [] => format!("tous les joueurs n'ont pas répondu en {limit} s"),
        [one] => format!("{} n'a pas répondu en {limit} s", slot_name(*one)),
        many => format!("{} n'ont pas répondu en {limit} s", slot_names(many)),
    };
    format!("{who}. Vérifie que chaque joueur a lancé la partie, puis relance-la.")
}

fn desync_text(step: u32) -> String {
    format!(
        "Désynchronisation : les deux machines ne calculent plus la même partie \
         (contrôle du pas {step})."
    )
}

/// Les textes de `PairingError` (`sb_net`) au tutoiement (spec 008, réponse 60).
pub fn pairing_text(error: &PairingError) -> String {
    match error {
        PairingError::TooFew { count } => format!(
            "liste de joueurs trop courte : {count} identifiant(s), il en faut au moins 2 (le tien \
             compris)"
        ),
        PairingError::TooMany { count } => format!(
            "liste de joueurs trop longue : {count} identifiants, {PAIRING_MAX} au plus (le tien \
             compris)"
        ),
        PairingError::Duplicate(id) => format!(
            "l'identifiant {} figure deux fois dans la liste de joueurs",
            id.0
        ),
        PairingError::LocalMissing(id) => format!(
            "ton identifiant Steam ({}) n'est pas dans la liste de joueurs : entre la même liste \
             sur tous les PC, chaque joueur compris",
            id.0
        ),
        PairingError::Unreadable { line, text } => {
            let line = line.map_or(String::new(), |line| format!("ligne {line} : "));
            if text.is_empty() {
                format!("{line}identifiant vide dans la liste de joueurs")
            } else {
                format!(
                    "{line}« {text} » n'est pas un identifiant Steam 64 bits (un nombre de 17 \
                     chiffres en général)"
                )
            }
        }
    }
}

/// Le début d'un refus, d'après le jeu et non le nombre de joueurs (spec 003, critère 59) : `duel`
/// pour le duel au Sabre, sinon la partie de groupe, même à 2.
pub fn refusal_text(duel: bool, reason: &str) -> String {
    let start = if duel {
        "Duel refusé"
    } else {
        "Partie en ligne refusée"
    };
    format!("{start} : {reason}")
}

/// Panique avant le premier pas, vue par le joueur ; le message de la panique va à la console.
pub fn sync_panic_text(duel: bool) -> String {
    refusal_text(
        duel,
        "le jeu a rencontré une erreur. Ferme-le, puis relance-le.",
    )
}

/// Texte de l'écran d'une partie en ligne arrêtée sur une désynchronisation ou une erreur de
/// session ou de rollback ; `None` pour les autres états. `started` faux : la partie est refusée
/// (`refusal_text`) ; vrai : c'est une erreur en cours de partie. `players` choisit les mots d'une
/// désynchronisation de groupe.
pub fn error_text_for(
    status: &OnlineStatus,
    players: usize,
    duel: bool,
    started: bool,
) -> Option<String> {
    let group = players >= GROUP_MIN_PLAYERS;
    match status {
        OnlineStatus::Desynchronized { step } if group => Some(group_desync_text(*step)),
        OnlineStatus::Desynchronized { step } => Some(desync_text(*step)),
        OnlineStatus::Failed(message) if !started => Some(refusal_text(duel, message)),
        OnlineStatus::Failed(message) if duel => {
            Some(format!("Erreur du duel en ligne : {message}"))
        }
        OnlineStatus::Failed(message) => Some(format!("Erreur de la partie en ligne : {message}")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ping_is_a_dash_until_it_is_known() {
        assert_eq!(ping_text(None), "Ping : —");
        assert_eq!(
            ping_text(Some(0)),
            "Ping : < 1 ms",
            "a real 0 on the loopback"
        );
        assert_eq!(ping_text(Some(42)), "Ping : 42 ms");
    }

    #[test]
    fn the_warning_needs_a_measure_above_150_ms() {
        assert!(!ping_warning(None));
        assert!(!ping_warning(Some(0)));
        assert!(!ping_warning(Some(150)));
        assert!(ping_warning(Some(151)));
        assert!(ping_warning_text().contains("150"));
    }

    #[test]
    fn each_state_has_its_text() {
        let b = banner(&OnlineStatus::Synchronizing, Some(0));
        assert!(b.text.contains("Synchronisation") && b.slot.is_none());
        assert_eq!(banner(&OnlineStatus::Running, Some(0)), Banner::default());

        let interrupted = OnlineStatus::Interrupted {
            slot: 1,
            remaining: Duration::from_millis(41_200),
        };
        let text = banner(&interrupted, Some(0)).text;
        assert!(text.contains("pause") && text.contains("42 s"), "{text}");
        let exact = OnlineStatus::Interrupted {
            slot: 1,
            remaining: Duration::from_secs(5),
        };
        assert!(banner(&exact, Some(0)).text.contains("5 s"));
        // À zéro : jamais « 0 s ».
        let zero = OnlineStatus::Interrupted {
            slot: 1,
            remaining: Duration::ZERO,
        };
        let text = banner(&zero, Some(0)).text;
        assert!(text.contains("1 s") && !text.contains("0 s"), "{text}");
        let tiny = OnlineStatus::Interrupted {
            slot: 1,
            remaining: Duration::from_millis(1),
        };
        assert!(banner(&tiny, Some(0)).text.contains("1 s"));

        let forfeit = banner(&OnlineStatus::Disconnected { slot: 1 }, Some(0));
        assert!(forfeit.text.contains("Victoire par forfait"));
        assert_eq!(
            forfeit.slot,
            Some(0),
            "tinted with the staying player's color"
        );
        let forfeit = banner(&OnlineStatus::Disconnected { slot: 0 }, Some(1));
        assert_eq!(forfeit.slot, Some(1));
    }

    #[test]
    fn every_net_error_has_a_french_text() {
        use sb_net::NetError;
        let errors = [
            NetError::Setup("bad".into()),
            NetError::Session("bad".into()),
            NetError::ConfirmedStepReplayed {
                step: 7,
                confirmed: 9,
            },
            NetError::StepSkipped {
                step: 8,
                expected: 5,
            },
            NetError::Desync { step: 120 },
            NetError::UnreadDisconnection,
            NetError::SyncTimeout { missing: vec![2] },
        ];
        for error in &errors {
            let text = net_error_text(error);
            assert!(!text.is_empty() && !text.contains("bad"), "{text}");
            assert!(!text.contains("step "), "no English left: {text}");
        }
        assert!(net_error_text(&NetError::Desync { step: 120 }).contains("120"));
        assert!(net_error_text(&errors[2]).contains('7'));
        assert!(net_error_text(&errors[3]).contains('8'));
    }

    /// `error_text_for` d'un duel commencé.
    fn error_text(status: &OnlineStatus) -> Option<String> {
        error_text_for(status, 2, true, true)
    }

    // Aucun texte de refus lu par un joueur ne cite un argument de lancement, un chemin, une
    // commande ou un ancien nom de menu.
    #[test]
    fn no_refusal_text_holds_an_argument_a_path_or_a_command() {
        use sb_net::transport::pairing::PairingError;

        use crate::duel::UdpArgs;
        use crate::duel_steam::SteamRequest;
        use crate::room::{RoomRequest, RoomUdpArgs, room_game};

        let mut texts = Vec::new();
        for difference in [
            MatchDifference::Version(Some((10, 9))),
            MatchDifference::Version(None),
            MatchDifference::Game { here: 2, there: 0 },
            MatchDifference::Game { here: 1, there: 17 },
            MatchDifference::Game {
                here: 18,
                there: 242,
            },
            MatchDifference::Players { here: 2, there: 3 },
            MatchDifference::Seed,
        ] {
            texts.push(duel_other_match_text(&[(1, difference)]));
            texts.push(other_match_text(&[(1, difference)]));
        }
        texts.push(duel_other_match_text(&[]));
        texts.push(other_match_text(&[]));
        for missing in [vec![], vec![1], vec![1, 2]] {
            texts.push(net_error_text_for(&NetError::SyncTimeout { missing }, 2));
        }
        texts.push(net_error_text_for(&NetError::Setup("x".into()), 2));
        texts.push(sync_panic_text(true));
        let (a, b) = ("127.0.0.1:47100", "127.0.0.1:47101");
        let both = format!("{a},{b}");
        for (slot, local, peer) in [
            ("", a, b),
            ("2", a, b),
            ("0", "", b),
            ("0", "x", b),
            ("0", "127.0.0.1:0", b),
            ("0", "10.0.0.1:5", b),
            ("0", a, ""),
            ("0", a, "[::1]:5"),
            ("0", a, a),
        ] {
            texts.push(UdpArgs::parse(slot, local, peer).unwrap_err());
        }
        for (slot, local, peers) in [
            ("", a, both.as_str()),
            ("9", a, both.as_str()),
            ("1", a, both.as_str()),
            ("0", "", both.as_str()),
            ("0", a, ""),
            ("0", a, a),
            ("0", a, "127.0.0.1:1,10.0.0.1:5"),
            ("0", a, "127.0.0.1:1,[::1]:5"),
            ("0", a, "127.0.0.1:1,127.0.0.1:1"),
        ] {
            texts.push(RoomUdpArgs::parse(slot, local, peers).unwrap_err());
        }
        texts.push(room_game("chess").unwrap_err());
        for game in 0..=3 {
            texts.push(unknown_arena_text(game));
        }
        for peer in ["abc", "42"] {
            texts.push(SteamRequest::parse(peer).unwrap_err());
        }
        for (ids, file) in [("abc", ""), ("42,43", ""), ("1", "f"), ("", "no-such-file")] {
            texts.push(RoomRequest::read(ids, file).unwrap_err());
        }
        texts.push(net_error_text_for(&NetError::Session("x".into()), 2));
        #[cfg(not(feature = "steam"))]
        texts.push(crate::duel_steam::NO_STEAM_BUILD.to_owned());
        texts.push(crate::duel_steam::STEAM_NOT_RUNNING.to_owned());
        texts.push(crate::duel_steam::STEAM_OUTDATED.to_owned());
        texts.push(crate::duel_steam::STEAM_INIT_FAILED.to_owned());
        texts.push(crate::duel_steam::own_id_refusal());
        texts.push(crate::host::internal_refusal("x"));
        for error in [
            PairingError::TooFew { count: 1 },
            PairingError::TooMany { count: 9 },
            PairingError::Duplicate(sb_net::PeerId(7)),
            PairingError::LocalMissing(sb_net::PeerId(7)),
            PairingError::Unreadable {
                line: Some(2),
                text: "abc".to_owned(),
            },
            PairingError::Unreadable {
                line: None,
                text: String::new(),
            },
        ] {
            texts.push(pairing_text(&error));
        }
        for text in texts {
            for forbidden in [
                "--",
                "cargo",
                ".ps1",
                ".md",
                ".rs",
                "scripts/",
                "Duel Steam",
                "Groupe Steam",
                "Spacewar",
            ] {
                assert!(!text.contains(forbidden), "{forbidden}: {text}");
            }
            // Spec 008, réponse 60 : le jeu tutoie.
            let lower = text.to_lowercase();
            for word in lower.split(|c: char| !c.is_alphabetic()) {
                let formal = ["vous", "votre", "vos", "vôtre"].contains(&word)
                    || (word.ends_with("ez") && !["chez", "assez", "nez"].contains(&word));
                assert!(!formal, "{word}: {text}");
            }
        }
    }

    #[test]
    fn a_refusal_is_named_after_the_game_not_the_number_of_players() {
        let failed = OnlineStatus::Failed("x".to_owned());
        for players in [2, 8] {
            assert_eq!(
                error_text_for(&failed, players, false, false).unwrap(),
                "Partie en ligne refusée : x"
            );
            assert_eq!(
                error_text_for(&failed, players, false, true).unwrap(),
                "Erreur de la partie en ligne : x"
            );
        }
        assert_eq!(
            error_text_for(&failed, 2, true, false).unwrap(),
            "Duel refusé : x"
        );
        assert_eq!(
            error_text_for(&failed, 2, true, true).unwrap(),
            "Erreur du duel en ligne : x"
        );
    }

    #[test]
    fn only_a_desynchronization_or_a_failure_is_an_error_screen() {
        let desync = error_text(&OnlineStatus::Desynchronized { step: 120 }).unwrap();
        assert!(desync.contains("Désynchronisation") && desync.contains("120"));
        let failed = error_text(&OnlineStatus::Failed("boom".to_owned())).unwrap();
        assert!(failed.contains("boom"));
        for status in [
            OnlineStatus::Synchronizing,
            OnlineStatus::Running,
            OnlineStatus::Disconnected { slot: 1 },
        ] {
            assert_eq!(error_text(&status), None);
            assert!(banner(&status, None).text.len() < 200);
        }
        assert_eq!(
            banner(&OnlineStatus::Failed("x".into()), None),
            Banner::default()
        );
    }

    // Textes de groupe (spec 006, tâche 20). Wording provisoire.

    fn peer(slot: usize, link: PeerLink, ping_ms: Option<u32>) -> PeerView {
        PeerView {
            slot,
            link,
            ping_ms,
            frames_behind: None,
        }
    }

    fn view(players: usize, missing: &[usize]) -> GroupView {
        GroupView {
            players,
            sync: SyncProgress {
                synchronized: players - 1 - missing.len(),
                total: players - 1,
                missing: missing.to_vec(),
            },
            peers: Vec::new(),
            waiting_for: Vec::new(),
            interrupted: Vec::new(),
            disconnected: Vec::new(),
        }
    }

    #[test]
    fn players_are_named_j1_to_j8() {
        assert_eq!(slot_name(0), "J1");
        assert_eq!(slot_name(7), "J8");
        assert_eq!(slot_names(&[]), "");
        assert_eq!(slot_names(&[1]), "J2");
        assert_eq!(slot_names(&[1, 2]), "J2 et J3");
        assert_eq!(slot_names(&[1, 2, 4]), "J2, J3 et J5");
    }

    #[test]
    fn a_group_synchronization_says_who_is_missing() {
        let text = group_banner(&OnlineStatus::Synchronizing, &view(3, &[2])).text;
        assert_eq!(text, "Synchronisation : 1 sur 2 prêts.\nManque : J3.");
        let text = group_banner(&OnlineStatus::Synchronizing, &view(8, &[1, 4, 6])).text;
        assert_eq!(
            text,
            "Synchronisation : 4 sur 7 prêts.\nManquent : J2, J5 et J7."
        );
        let text = group_banner(&OnlineStatus::Synchronizing, &view(8, &[])).text;
        assert_eq!(text, "Synchronisation : 7 sur 7 prêts.");
    }

    #[test]
    fn a_group_waits_for_the_right_players() {
        let mut group = view(8, &[]);
        assert_eq!(
            group_banner(&OnlineStatus::Running, &group),
            Banner::default()
        );
        group.waiting_for = vec![2, 5];
        assert_eq!(
            group_banner(&OnlineStatus::Running, &group).text,
            "En attente de J3 et J6."
        );
        assert_eq!(
            group_banner(&OnlineStatus::Running, &group).slot,
            Some(2),
            "tinted with the color of the first player awaited"
        );
        group.interrupted = vec![2];
        let status = OnlineStatus::Interrupted {
            slot: 2,
            remaining: Duration::from_millis(41_200),
        };
        let text = group_banner(&status, &group).text;
        assert!(
            text.contains("pause") && text.contains("On attend J3."),
            "{text}"
        );
        assert!(text.contains("tout le groupe dans 42 s"), "{text}");
        assert!(!text.contains("orfait"), "{text}");
    }

    #[test]
    fn a_group_disconnection_ends_the_game_for_everyone() {
        let mut group = view(3, &[]);
        group.disconnected = vec![1];
        let banner = group_banner(&OnlineStatus::Disconnected { slot: 1 }, &group);
        assert_eq!(
            banner.text,
            "J2 est déconnecté : la partie est terminée pour tout le groupe."
        );
        assert_eq!(banner.slot, None, "no winner tint: nobody wins by forfeit");
        group.disconnected = vec![1, 2];
        let text = group_banner(&OnlineStatus::Disconnected { slot: 1 }, &group).text;
        assert!(text.starts_with("J2 et J3 sont déconnectés"), "{text}");
        for text in [text, banner.text] {
            assert!(
                !text.contains("orfait") && !text.contains("continue"),
                "{text}"
            );
        }
        // Sans liste (lecture manquée), l'emplacement de l'état est nommé.
        let text = group_banner(&OnlineStatus::Disconnected { slot: 4 }, &view(8, &[])).text;
        assert!(text.starts_with("J5 est déconnecté"), "{text}");
    }

    #[test]
    fn the_ping_of_each_peer_and_the_largest() {
        let peers = [
            peer(0, PeerLink::Running, Some(12)),
            peer(2, PeerLink::Running, None),
            peer(3, PeerLink::Running, Some(0)),
            peer(4, PeerLink::Disconnected, None),
        ];
        assert_eq!(
            group_ping_lines(&peers),
            ["J1 : 12 ms", "J3 : —", "J4 : < 1 ms", "J5 : déconnecté"]
        );
        assert_eq!(group_ping_max(&peers), Some(12));
        assert_eq!(group_ping_text(Some(12)), "Ping max : 12 ms");
        assert_eq!(group_ping_text(Some(0)), "Ping max : < 1 ms");
        assert_eq!(
            group_ping_text(group_ping_max(&peers[1..2])),
            "Ping max : —"
        );
        let mut group = view(5, &[]);
        group.peers = peers.to_vec();
        let hud = hud_for(&OnlineStatus::Running, Some(1), Some(99), Some(&group));
        assert_eq!(
            hud.ping, "Ping max : 12 ms",
            "the group's own measures, not the duel's"
        );
        assert_eq!(hud.peers.len(), 4);
        assert_eq!(hud.warning, None);
        group.peers[0].ping_ms = Some(200);
        let hud = hud_for(&OnlineStatus::Running, Some(1), None, Some(&group));
        assert!(
            hud.warning
                .is_some_and(|w| w.contains("150") && !w.contains("duel"))
        );
    }

    #[test]
    fn the_duel_texts_do_not_change() {
        let same = hud_for(&OnlineStatus::Synchronizing, Some(0), None, None);
        assert_eq!(same, hud(&OnlineStatus::Synchronizing, Some(0), None));
        assert!(same.peers.is_empty());
    }

    #[test]
    fn group_errors_do_not_speak_of_an_opponent() {
        let desync = net_error_text_for(&NetError::Desync { step: 120 }, 8);
        // Une liste différente est refusée avant le départ : ce n'est plus la cause à donner ici.
        assert!(
            desync.contains("120") && !desync.contains("liste"),
            "{desync}"
        );
        let screen =
            error_text_for(&OnlineStatus::Desynchronized { step: 120 }, 3, false, true).unwrap();
        assert_eq!(screen, desync);
        for text in [&desync, &screen] {
            assert!(
                !text.contains("adversaire") && !text.contains("deux machines"),
                "{text}"
            );
        }
        let failed = error_text_for(&OnlineStatus::Failed("boom".into()), 4, false, true).unwrap();
        assert_eq!(failed, "Erreur de la partie en ligne : boom");
        let timeout = net_error_text_for(
            &NetError::SyncTimeout {
                missing: vec![2, 5],
            },
            8,
        );
        assert_eq!(
            timeout,
            "J3 et J6 n'ont pas répondu en 30 s. Vérifie que chaque joueur a lancé la partie, \
             puis relance-la."
        );
        let one = net_error_text_for(&NetError::SyncTimeout { missing: vec![1] }, 3);
        assert!(one.starts_with("J2 n'a pas répondu en 30 s."), "{one}");
    }

    // Tâche 20 : la poignée de main refuse une autre partie, et le texte dit qui, en quoi et quoi
    // faire, en commençant par la version. Le texte d'un groupe (`--room`) est le même à 2 joueurs et à
    // 8 ; celui du duel (`--duel`) est dans le test suivant.
    #[test]
    fn another_match_is_refused_with_who_what_and_what_to_do() {
        let text = |others: Vec<(usize, MatchDifference)>| {
            let error = NetError::OtherMatch { others };
            let text = net_error_text_for(&error, 2);
            assert_eq!(text, net_error_text_for(&error, 8));
            text
        };
        let game = MatchDifference::Game { here: 2, there: 0 };
        assert_eq!(
            text(vec![(2, game)]),
            "J3 joue au bac à sable, tu joues à Last Stand. Choisis le même jeu dans le menu \
             sur tous les PC, puis relance la partie."
        );
        assert_eq!(
            text(vec![(1, game), (4, MatchDifference::Version(Some((9, 8))))]),
            "J5 n'a pas la même version du jeu (règles 8, ici 9). Installe la même version sur \
             tous les PC, puis relance la partie."
        );
        let two = text(vec![
            (1, MatchDifference::Version(None)),
            (4, MatchDifference::Version(None)),
        ]);
        assert!(
            two.starts_with("J2 et J5 n'ont pas la même version du jeu. "),
            "{two}"
        );
        let players = text(vec![(0, MatchDifference::Players { here: 8, there: 3 })]);
        assert!(
            players.starts_with("J1 attend une partie à 3 joueurs, toi à 8 joueurs."),
            "{players}"
        );
        let list = text(vec![(6, MatchDifference::Seed)]);
        assert!(
            list.starts_with("J7 n'a pas la même liste de joueurs que toi."),
            "{list}"
        );
    }

    // Spec 003, critère 58 : les mêmes refus dans un duel.
    #[test]
    fn a_duel_refusal_speaks_of_the_opponent() {
        let cases = [
            (
                MatchDifference::Version(Some((10, 9))),
                "ton adversaire a les règles 9, toi les 10. Mets le jeu à jour sur les \
                 deux PC, puis relance le duel.",
            ),
            (
                MatchDifference::Version(None),
                "ton adversaire n'a pas la même version du jeu que toi. Mets le jeu à jour sur \
                 les deux PC, puis relance le duel.",
            ),
            (
                MatchDifference::Game { here: 1, there: 2 },
                "ton adversaire joue à Last Stand, tu joues au Sabre. Choisis le même jeu \
                 dans le menu sur les deux PC.",
            ),
            (
                MatchDifference::Players { here: 2, there: 3 },
                "ton adversaire attend une partie à 3 joueurs, toi à 2 joueurs. Choisis \
                 « SABRE, duel à 2 » dans « JOUER EN LIGNE » sur les deux PC.",
            ),
            (
                MatchDifference::Seed,
                "ton adversaire n'attend pas le même duel que toi. Il est peut-être encore dans la \
                 partie d'avant : qu'il revienne au menu. Sinon, vérifie l'identifiant de \
                 l'adversaire sur les deux PC. Puis relance le duel.",
            ),
        ];
        for (difference, expected) in cases {
            for slot in [0, 1] {
                assert_eq!(duel_other_match_text(&[(slot, difference)]), expected);
            }
        }
    }

    // Spec 016, critère 18 : même jeu, deux arènes. L'octet du jeu est `jeu + 16 × arène`.
    #[test]
    fn two_arenas_are_refused_with_both_names() {
        let arena = |here, there| MatchDifference::Game { here, there };
        assert_eq!(
            duel_other_match_text(&[(1, arena(1, 17))]),
            "ton adversaire joue sur Les Corniches, tu joues sur l'arène plate. Choisis la même \
             arène sur les deux PC, puis relance le duel."
        );
        assert_eq!(
            duel_other_match_text(&[(0, arena(17, 1))]),
            "ton adversaire joue sur l'arène plate, tu joues sur Les Corniches. Choisis la même \
             arène sur les deux PC, puis relance le duel."
        );
        let roof = arena(2, 18);
        assert_eq!(
            other_match_text(&[(1, roof)]),
            "J2 joue sur Le Toit suspendu, tu joues sur l'arène plate. Choisis la même arène sur \
             tous les PC, puis relance la partie."
        );
        assert_eq!(
            other_match_text(&[(0, arena(18, 2)), (1, arena(18, 2))]),
            "J1 et J2 jouent sur l'arène plate, tu joues sur Le Toit suspendu. Choisis la même \
             arène sur tous les PC, puis relance la partie."
        );
        // Une arène inconnue ici (dont 15, « Au hasard ») se dit sans numéro.
        for there in [2 + 16 * 2, 2 + 16 * 15] {
            assert!(
                other_match_text(&[(1, arena(2, there))])
                    .starts_with("J2 joue sur une arène inconnue, tu joues sur l'arène plate."),
            );
        }
    }

    // L'écart d'arène passe après le jeu et avant le nombre de joueurs ; deux jeux se nomment sans
    // leur arène, et tous les joueurs du même autre jeu sont nommés ensemble.
    #[test]
    fn an_arena_comes_after_the_game_and_before_the_number_of_players() {
        let roof = (1, MatchDifference::Game { here: 2, there: 18 });
        let players = (2, MatchDifference::Players { here: 8, there: 3 });
        let text = other_match_text(&[players, roof]);
        assert!(text.starts_with("J2 joue sur Le Toit suspendu"), "{text}");
        let sabre = |slot, there| (slot, MatchDifference::Game { here: 18, there });
        let text = other_match_text(&[
            (1, MatchDifference::Game { here: 18, there: 2 }),
            sabre(2, 1),
            sabre(3, 17),
        ]);
        assert_eq!(
            text,
            "J3 et J4 jouent au Sabre, tu joues à Last Stand. Choisis le même jeu dans le menu \
             sur tous les PC, puis relance la partie."
        );
        // Aucun octet reçu ne fait paniquer, ni n'affiche un numéro d'arène comme un jeu.
        for there in 0..=u8::MAX {
            for here in [0, 1, 2, 17, 18] {
                let difference = MatchDifference::Game { here, there };
                for text in [
                    duel_other_match_text(&[(1, difference)]),
                    other_match_text(&[(1, difference)]),
                ] {
                    let numbered = there % 16 > 2;
                    let game = format!("Jeu n° {},", there % 16);
                    assert_eq!(text.contains("Jeu n°"), numbered, "{there}: {text}");
                    assert_eq!(text.contains(&game), numbered, "{there}: {text}");
                }
            }
        }
    }

    // Une fois la manche finie et confirmée, un départ n'annonce ni forfait ni fin de partie, à 2
    // joueurs comme à plus. La désynchronisation garde son écran.
    #[test]
    fn after_the_round_a_departure_keeps_the_ranking() {
        let gone = OnlineStatus::Disconnected { slot: 1 };
        let banner = after_round_banner(&gone, None, false).unwrap();
        assert_eq!(
            banner.text,
            "J2 est parti. La manche est finie, le classement reste."
        );
        assert_eq!(banner.slot, None);
        let mut group = view(5, &[]);
        group.disconnected = vec![1, 3];
        let text = after_round_banner(&gone, Some(&group), false).unwrap().text;
        assert!(text.starts_with("J2 et J4 sont partis."), "{text}");
        let silent = OnlineStatus::Interrupted {
            slot: 2,
            remaining: Duration::from_secs(40),
        };
        let text = after_round_banner(&silent, None, false).unwrap().text;
        assert!(text.starts_with("J3 ne répond plus."), "{text}");
        assert!(after_round_banner(&OnlineStatus::Running, Some(&group), false).is_none());
        let desync = OnlineStatus::Desynchronized { step: 10 };
        assert!(after_round_banner(&desync, None, false).is_none());
    }
}

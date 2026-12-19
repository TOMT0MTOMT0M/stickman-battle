//! Textes affichés pendant un duel en ligne (spec 003, critères 48 et 49, tâche 13) : ping,
//! avertissement de ping, synchronisation, pause, forfait, erreur. Fonctions pures, testées sans
//! Godot : elles lisent l'état de la boucle en ligne (`OnlineStatus`, ping) et ne décident
//! d'aucune règle de jeu. Le forfait est annoncé par le pont, pas par `ranking()` (décision du
//! jour, `docs/decisions-jour.md`).

use std::time::Duration;

use sb_net::NetError;

use crate::online_loop::OnlineStatus;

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
}

pub fn hud(status: &OnlineStatus, local_slot: Option<usize>, ping_ms: Option<u32>) -> Hud {
    Hud {
        ping: ping_text(ping_ms),
        warning: ping_warning(ping_ms).then(ping_warning_text),
        banner: banner(status, local_slot),
    }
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
pub fn net_error_text(error: &NetError) -> String {
    match error {
        NetError::Desync { step } => desync_text(*step),
        NetError::Setup(_) => "réglages de la session refusés".to_owned(),
        NetError::Session(_) => "la session réseau a refusé un appel".to_owned(),
        NetError::Rollback(_) => "le rollback ne colle plus au jeu (erreur interne)".to_owned(),
        NetError::ConfirmedStepReplayed { step, .. } => {
            format!("un pas déjà confirmé a été rejoué (pas {step})")
        }
        NetError::StepSkipped { step, .. } => format!("un pas manque avant le pas {step}"),
        NetError::UnreadDisconnection => {
            "une déconnexion n'a pas été lue avant un pas confirmé".to_owned()
        }
        NetError::SyncTimeout { .. } => "la synchronisation n'a pas abouti à temps".to_owned(),
    }
}

fn desync_text(step: u32) -> String {
    format!(
        "Désynchronisation : les deux machines ne calculent plus la même partie \
         (contrôle du pas {step})."
    )
}

/// Texte de l'écran d'erreur d'un duel arrêté sur une désynchronisation ou une erreur de
/// session ou de rollback ; `None` pour les autres états.
pub fn error_text(status: &OnlineStatus) -> Option<String> {
    match status {
        OnlineStatus::Desynchronized { step } => Some(desync_text(*step)),
        OnlineStatus::Failed(message) => Some(format!("Erreur du duel en ligne : {message}")),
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
}

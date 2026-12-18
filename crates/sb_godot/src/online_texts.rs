//! Textes affichés pendant un duel en ligne (spec 003, critères 48 et 49, tâche 13) : ping,
//! avertissement de ping, synchronisation, pause, forfait, erreur. Fonctions pures, testées sans
//! Godot : elles lisent l'état de la boucle en ligne (`OnlineStatus`, ping) et ne décident
//! d'aucune règle de jeu. Le forfait est annoncé par le pont, pas par `ranking()` (décision du
//! jour, `docs/decisions-jour.md`).

use std::time::Duration;

use crate::online_loop::OnlineStatus;

/// Au-dessus de ce ping (ms), l'avertissement s'affiche (critère 48, H).
pub const PING_WARNING_MS: u32 = 150;

/// Texte du ping : « — » tant qu'il n'est pas connu. GGRS rend 0 tant qu'il n'a rien mesuré, et
/// rien ne distingue ce 0 d'une vraie mesure (ADR 0010) : 0 est donc affiché comme « — ».
pub fn ping_text(ping_ms: Option<u32>) -> String {
    match ping_ms {
        Some(ms) if ms > 0 => format!("Ping : {ms} ms"),
        _ => "Ping : —".to_owned(),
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

/// Secondes restantes, arrondies au-dessus : « 0 s » ne s'affiche jamais avant le forfait.
fn seconds_left(remaining: Duration) -> u64 {
    remaining.as_secs() + u64::from(remaining.subsec_nanos() > 0)
}

/// Texte de l'écran d'erreur d'un duel arrêté sur une désynchronisation ou une erreur de
/// session ou de rollback ; `None` pour les autres états.
pub fn error_text(status: &OnlineStatus) -> Option<String> {
    match status {
        OnlineStatus::Desynchronized { step } => Some(format!(
            "Désynchronisation : les deux machines ne calculent plus la même partie \
             (contrôle du pas {step})."
        )),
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
        assert_eq!(ping_text(Some(0)), "Ping : —", "GGRS's 0 is not a measure");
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

//! Qui est le joueur de cet écran à la fin d'un match en ligne (spec 008, critère 31) ? Le HUD
//! dit « JOUEUR 2 GAGNE » et liste J1 à J8 : le repère « toi » montre lequel est le joueur local.
//! Lecture seule de l'hôte ; Godot ne fait que dessiner le repère (`you_mark.gd`).

use sb_sim::MatchPhase;

use crate::host::Host;

/// Emplacement du joueur local, seulement en ligne et une fois le match entier (Sabre) ou la
/// manche (Last Stand) fini, en même temps que le texte du gagnant ; il reste si un joueur part
/// ensuite. `None` pendant le match, en local, en relecture et au bac à sable.
pub fn slot_at_end(host: &Host) -> Option<usize> {
    if host.is_replaying() {
        return None;
    }
    let slot = host.online()?.local_slot()?;
    let over = match (host.sabre(), host.last_stand()) {
        (Some(sabre), _) => sabre.match_view().phase == MatchPhase::Over,
        (None, Some(last_stand)) => last_stand.round_view().over_at != 0,
        (None, None) => false,
    };
    over.then_some(slot)
}

#[cfg(test)]
mod tests {
    use std::net::UdpSocket;
    use std::time::Duration;

    use sb_sim::{Direction, Horizontal, StepInput, Vertical};

    use super::*;
    use crate::online_loop::OnlineStatus;
    use crate::recording::save;
    use crate::room;

    const STEP: f64 = 1.0 / 60.0;

    /// Tout le monde marche à gauche : les joueurs tombent un par un, il en reste un.
    fn step(host: &mut Host) {
        host.update(STEP, || StepInput {
            direction: Direction {
                horizontal: Horizontal::Left,
                vertical: Vertical::None,
            },
            ..StepInput::default()
        })
        .unwrap();
    }

    fn over(host: &Host) -> bool {
        host.last_stand()
            .is_some_and(|last_stand| last_stand.round_view().over_at != 0)
    }

    /// `players` hôtes d'un Last Stand en UDP sur 127.0.0.1. Un port sondé peut être repris par
    /// un autre programme avant le lancement : au plus 5 essais, avec de nouveaux ports.
    fn room_of(players: usize) -> Vec<Host> {
        let mut refusal = String::new();
        for _ in 0..5 {
            let sockets: Vec<_> = (0..players)
                .map(|_| UdpSocket::bind("127.0.0.1:0").unwrap())
                .collect();
            let addrs: Vec<_> = sockets
                .iter()
                .map(|socket| socket.local_addr().unwrap().to_string())
                .collect();
            drop(sockets);
            let launched: Result<Vec<_>, String> = (0..players)
                .map(|slot| {
                    let mut host = Host::default();
                    room::start_udp(
                        &mut host,
                        &slot.to_string(),
                        &addrs[slot],
                        &addrs.join(","),
                        "",
                    )
                    .map(|_| host)
                })
                .collect();
            match launched {
                Ok(hosts) => return hosts,
                Err(message) => refusal = message,
            }
        }
        panic!("the room did not launch: {refusal}");
    }

    #[test]
    fn online_each_host_knows_its_own_slot_once_the_round_is_over_and_not_before() {
        let mut hosts = room_of(3);
        let mut seen_running = false;
        for _ in 0..20_000 {
            let running = hosts
                .iter()
                .all(|host| host.online_status() == Some(OnlineStatus::Running));
            if !running {
                std::thread::sleep(Duration::from_millis(1));
            }
            for (slot, host) in hosts.iter_mut().enumerate() {
                step(host);
                assert_eq!(slot_at_end(host), over(host).then_some(slot));
                seen_running |= running && !over(host);
            }
            if hosts.iter().all(over) {
                break;
            }
        }
        assert!(seen_running, "the round was played");
        assert!(hosts.iter().all(over), "the round ended on every host");
        for (slot, host) in hosts.iter().enumerate() {
            assert_eq!(slot_at_end(host), Some(slot));
        }
    }

    #[test]
    fn nobody_is_marked_in_a_local_match_nor_in_its_playback() {
        let dir =
            std::env::temp_dir().join(format!("sb_godot-local_player-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut host = Host::default();
        assert_eq!(slot_at_end(&host), None);
        host.toggle_last_stand(2).unwrap();
        for _ in 0..3_000 {
            step(&mut host);
            assert_eq!(slot_at_end(&host), None);
            if over(&host) {
                break;
            }
        }
        assert!(over(&host), "player 1 walked off the stage");
        // Quelques pas de plus : la relecture montre la fin avant de s'arrêter d'elle-même.
        for _ in 0..60 {
            step(&mut host);
        }
        save(host.recording().unwrap(), &dir, 1000).unwrap();
        host.begin_playback(&dir).unwrap();
        let mut end_shown = false;
        for _ in 0..4_000 {
            if !host.is_replaying() {
                break;
            }
            end_shown |= over(&host);
            assert_eq!(slot_at_end(&host), None);
            step(&mut host);
        }
        assert!(end_shown, "the playback reached the end of the round");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

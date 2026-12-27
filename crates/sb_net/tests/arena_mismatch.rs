//! Deux sessions sur deux arènes différentes, sans carte de partie (spec 016, critère 3) : l'arène
//! est dans la somme de contrôle, et les deux bouts s'arrêtent sur `NetError::Desync` au premier
//! pas comparé, le 10e (ADR 0010). Le refus par la carte, avant le premier pas, est dans le lot en
//! ligne.

use std::time::{Duration, Instant};

use sb_net::transport::memory::{LinkSettings, MemoryLink};
use sb_net::{DuelSession, DuelSettings, NetError, PeerId, SessionStatus};
use sb_sim::{LastStand, LastStandArenaId, MiniGame, Sabre, SabreArenaId, StepInput};

const SEED: u64 = 16;
const LINK_SEED: u64 = 0x0016_0003;
const DEADLINE: Duration = Duration::from_secs(30);

/// Plays `games[slot]` on each side until both stop, and checks what stopped them.
fn assert_desync_at_step_10<G: MiniGame + 'static>(games: [G; 2]) {
    let (link, socket_0, socket_1) =
        MemoryLink::new([PeerId(0), PeerId(1)], LinkSettings::default(), LINK_SEED);
    let [game_0, game_1] = games;
    let new = |slot: usize, game, socket| {
        let peer = (1 - slot, PeerId(1 - slot as u64));
        DuelSession::new(game, 2, slot, &[peer], socket, DuelSettings::default()).unwrap()
    };
    let mut sessions = [new(0, game_0, socket_0), new(1, game_1, socket_1)];
    let mut errors: [Option<NetError>; 2] = [None, None];
    let start = Instant::now();
    while errors.iter().any(Option::is_none) {
        for (slot, session) in sessions.iter_mut().enumerate() {
            if errors[slot].is_none() {
                errors[slot] = session.advance(StepInput::default()).err();
            } else {
                session.poll();
            }
        }
        link.next_tour();
        assert!(start.elapsed() < DEADLINE, "no desync: {errors:?}");
    }
    let expected = Some(NetError::Desync { step: 10 });
    assert_eq!(errors, [expected.clone(), expected]);
    for session in &sessions {
        assert_eq!(session.status(), SessionStatus::Desynchronized);
    }
}

#[test]
fn two_sabre_arenas_desynchronize_at_the_first_checked_step() {
    assert_desync_at_step_10(
        [SabreArenaId::Flat, SabreArenaId::Ledges]
            .map(|arena| Sabre::in_arena(Sabre::PLAYERS, SEED, arena)),
    );
}

#[test]
fn two_last_stand_arenas_desynchronize_at_the_first_checked_step() {
    assert_desync_at_step_10(
        [LastStandArenaId::Flat, LastStandArenaId::HangingRoof]
            .map(|arena| LastStand::in_arena(2, SEED, arena)),
    );
}

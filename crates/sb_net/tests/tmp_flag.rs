mod common;
use common::group::GROUP_IDS;
use common::drawn_inputs;
use sb_net::transport::{memory::LinkSettings, mesh::MemoryMesh};
use sb_net::*;
use sb_sim::*;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};
#[test]
fn flag() {
    for delay_cb in [1u32, 4] { for rank in 0..6 {
        let ids = &GROUP_IDS[..3];
        let link = LinkSettings { delay_tours: 1, jitter_tours: 0, loss_percent: 0 };
        let (mesh, sockets) = MemoryMesh::new(ids, link, 5).unwrap();
        // A is slot 0, B 1, C 2; B reaches A later than C.
        mesh.set_link_settings(ids[1], ids[0], Some(LinkSettings { delay_tours: delay_cb, ..link })).unwrap();
        let settings = SessionSettings { disconnect_timeout: Duration::from_millis(1000), disconnect_notify_delay: Duration::from_millis(500), ..SessionSettings::default() };
        let mut s: Vec<Session<Sandbox>> = sockets.into_iter().enumerate().map(|(slot, k)| {
            let peers: Vec<_> = ids.iter().copied().enumerate().filter(|p| p.0 != slot).collect();
            Session::new(Sandbox::new(3, 5, ArenaId::TestArena), 3, slot, &peers, k, settings).unwrap()
        }).collect();
        let inputs = drawn_inputs(7, 3, 2000);
        let mut cut: Option<Instant> = None;
        let mut ends: Vec<Option<String>> = vec![None; 3];
        while ends.iter().any(Option::is_none) {
            if cut.is_none() && s[0].game().step() >= 100 { mesh.set_pair_cut(ids[0], ids[1], true).unwrap(); cut = Some(Instant::now()); }
            for slot in 0..3 {
                if ends[slot].is_some() { continue; }
                if slot == 0 && cut.is_some_and(|c| c.elapsed() < Duration::from_millis(1010 + 25 * rank)) { continue; }
                let input = inputs[s[slot].game().step() as usize][slot];
                let r = catch_unwind(AssertUnwindSafe(|| { let r = s[slot].advance(input).map(|_| ()); s[slot].take_confirmed(); (r, s[slot].status()) }));
                let at = cut.map(|c| c.elapsed().as_millis()).unwrap_or(0);
                match r { Err(p) => ends[slot] = Some(format!("{at} ms PANIC {:?}", p.downcast_ref::<String>())),
                    Ok((Err(e), _)) => ends[slot] = Some(format!("{at} ms {e:?}")),
                    Ok((_, SessionStatus::Disconnected { slot: d })) => ends[slot] = Some(format!("{at} ms Disconnected {d} {:?}", s[slot].disconnected())),
                    _ => {} }
            }
            mesh.next_tour();
            std::thread::sleep(Duration::from_millis(5));
        }
        let c = s[2].counters().to_string();
        println!("FLAG delay {delay_cb} rank {rank}: {ends:?} rewritten at C {:?}", c.lines().filter(|l| l.contains("rewritten")).collect::<Vec<_>>());
    } }
}

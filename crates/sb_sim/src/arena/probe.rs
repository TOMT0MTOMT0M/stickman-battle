extern crate std;
use alloc::vec::Vec;
use super::test_support::*;
use crate::arena::px_rect;
use crate::geom::Rect;
use crate::input::*;
use crate::movement::KitTuning;

fn input(h: Horizontal, pressed: bool, held: bool) -> StepInput {
    StepInput { direction: Direction { horizontal: h, vertical: Vertical::None },
        jump: Button { pressed, held }, ..StepInput::default() }
}
fn opp(h: Horizontal) -> Horizontal { match h { Horizontal::Left => Horizontal::Right, Horizontal::Right => Horizontal::Left, x => x } }

/// (successes, tried)
fn count(solids: &[Rect], kit: KitTuning, from: &Rect, to: &Rect, presses: usize) -> (u32, u32) {
    let (mut ok, mut all) = (0, 0);
    let mut x = from.min.x - 12 * PX;
    while x <= from.max.x + 12 * PX {
        let start = standing(solids, x, from.min.y);
        x += 8 * PX;
        if !stands_on(&start, from) || !free(solids, &start.body_box()) { continue; }
        for side in [Horizontal::Left, Horizontal::Right] {
            for jump_at in [0u32, 8, 20] { for delay in [0u32, 8, 16, 24] { for turn in [6u32, 12, 20, 32, 200] {
                let s2: &[u32] = if presses > 1 { &[12, 18, 24, 30, 36] } else { &[999] };
                let s3: &[u32] = if presses > 2 { &[10, 18, 26] } else { &[999] };
                for &b in s2 { for &c in s3 {
                    let mut p = start.clone();
                    let mut hit = false;
                    for step in 1..=150u32 {
                        let t = step - 1;
                        let h = if t < delay { Horizontal::None } else if t < delay + turn { side } else { opp(side) };
                        // stop steering once landed on the target
                        if stands_on(&p, to) { hit = true; break; }
                        let press = t == jump_at || t == jump_at + b || t == jump_at + b + c;
                        advance(&mut p, &input(h, press, t >= jump_at), step, solids, kit);
                    }
                    all += 1; ok += u32::from(hit);
                }}
            }}}
        }
    }
    (ok, all)
}

fn margins(name: &str, solids: &[Rect], kit: KitTuning, from: usize, to: usize, presses: usize) {
    let base = count(solids, kit, &solids[from], &solids[to], presses);
    let mut up = -1; let mut side = -1;
    if base.0 > 0 {
        for k in [0, 4, 8, 12, 16, 20, 24, 32, 40, 60, 80] {
            let mut v: Vec<Rect> = solids.to_vec();
            v[to].min.y -= k * PX; v[to].max.y -= k * PX;
            if count(&v, kit, &v[from], &v[to], presses).0 > 0 { up = k } else { break }
        }
        let away = if solids[to].min.x + solids[to].max.x >= solids[from].min.x + solids[from].max.x { 1 } else { -1 };
        for k in [0, 10, 20, 40, 60, 80, 120, 160, 200, 300] {
            let mut v: Vec<Rect> = solids.to_vec();
            v[to].min.x += away * k * PX; v[to].max.x += away * k * PX;
            if count(&v, kit, &v[from], &v[to], presses).0 > 0 { side = k } else { break }
        }
    }
    std::println!("{name}: presses {presses}: {}/{} up +{up} side +{side}", base.0, base.1);
}

#[test]
fn probe_dojo_well() {
    let sides = [px_rect(0,0,16,632), px_rect(1296,0,1312,632), px_rect(0,0,1312,16), px_rect(0,616,1312,632)];
    let mut d = sides.to_vec();
    d.extend([px_rect(556,432,756,448), px_rect(16,272,256,288), px_rect(1056,272,1296,288)]);
    for n in 1..=3 {
        margins("dojo floor->beam", &d, SABRE_KIT, 3, 4, n);
        margins("dojo beam->gallery L", &d, SABRE_KIT, 4, 5, n);
        margins("dojo beam->gallery R", &d, SABRE_KIT, 4, 6, n);
        margins("dojo floor->gallery R", &d, SABRE_KIT, 3, 6, n);
    }
    let mut l = sides.to_vec();
    l.extend([px_rect(16,440,216,456), px_rect(1096,440,1296,456), px_rect(556,280,756,296)]);
    for n in 1..=2 {
        margins("REF ledges floor->ledge", &l, SABRE_KIT, 3, 5, n);
        margins("REF ledges ledge->beam", &l, SABRE_KIT, 4, 6, n);
        margins("REF ledges floor->beam", &l, SABRE_KIT, 3, 6, n);
    }
    for (what, off) in [("open", 0), ("closed", 200)] {
        let w = [px_rect(0,0,16+off,632), px_rect(816-off,0,832,632), px_rect(0,0,832,16), px_rect(0,616,832,632),
            px_rect(316,432,516,448), px_rect(316,248,516,264)];
        std::println!("well {what}");
        for n in 1..=3 {
            margins("well floor->low beam", &w, SABRE_KIT, 3, 4, n);
            margins("well low->high beam", &w, SABRE_KIT, 4, 5, n);
            margins("well floor->high beam", &w, SABRE_KIT, 3, 5, n);
        }
    }
}

#[test]
fn probe_bleachers_stairs() {
    let k = LAST_STAND_KIT;
    let b = [
        [px_rect(138,560,1538,576), px_rect(278,400,578,416), px_rect(1098,400,1398,416)],
        [px_rect(243,560,1433,576), px_rect(383,400,578,416), px_rect(1098,400,1293,416)],
        [px_rect(348,560,1328,576), px_rect(488,400,578,416), px_rect(1098,400,1188,416)],
    ];
    for (i, s) in b.iter().enumerate() {
        margins(&std::format!("bleachers stage {i} floor->L"), s, k, 0, 1, 1);
        margins(&std::format!("bleachers stage {i} L->R"), s, k, 1, 2, 2);
    }
    let p = px_rect(558,460,1118,476);
    let hr = [px_rect(558,476,574,576), px_rect(1102,476,1118,576)];
    let lr = [px_rect(348,576,364,676), px_rect(1312,576,1328,676)];
    let m = [px_rect(348,560,558,576), px_rect(1118,560,1328,576)];
    let mh = [px_rect(453,560,558,576), px_rect(1118,560,1223,576)];
    let l = [px_rect(138,660,348,676), px_rect(1328,660,1538,676)];
    let lh = [px_rect(243,660,348,676), px_rect(1328,660,1433,676)];
    let stages: [Vec<Rect>; 4] = [
        [&[p][..], &m, &hr, &l, &lr].concat(),
        [&[p][..], &m, &hr, &lh, &lr].concat(),
        [&[p][..], &m, &hr].concat(),
        [&[p][..], &mh, &hr].concat(),
    ];
    for (i, s) in stages.iter().enumerate() {
        for n in 1..=2 {
            margins(&std::format!("stairs stage {i} mid->plateau"), s, k, 1, 0, n);
            if i < 2 {
                margins(&std::format!("stairs stage {i} low->mid"), s, k, 5, 1, n);
                margins(&std::format!("stairs stage {i} low->plateau"), s, k, 5, 0, n);
            }
        }
    }
}

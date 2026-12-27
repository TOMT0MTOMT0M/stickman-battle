//! Des matchs entiers joués aux Corniches par un pilote : ils finissent sur une corniche ou sur la
//! poutre, par les vraies règles. Avec la variable `SB_KEEP_SABRE_ENDS=<dossier>`, chaque match y
//! est aussi écrit en replay, pour les images (`capture_match_end.gd --replay=`).

use sb_sim::{MiniGame, SabreArenaId};

use super::*;
use crate::duel::sabre_header;
use crate::recording::{Recording, save};

const PRESS: Button = Button {
    pressed: true,
    held: true,
};
const HOLD: Button = Button {
    pressed: false,
    held: true,
};

/// Où le perdant attend, et d'où le gagnant frappe.
struct Scene {
    name: &'static str,
    /// Bords gauche et droit, et dessus de la plateforme.
    platform: (f64, f64, f64),
    loser_x: f64,
    /// Distance du gagnant, signée : négative, il est à gauche du perdant.
    winner_dx: f64,
}

fn toward(from: f64, to: f64, near: f64) -> Horizontal {
    match to - from {
        d if d.abs() <= near => Horizontal::None,
        d if d > 0.0 => Horizontal::Right,
        _ => Horizontal::Left,
    }
}

/// Un pas vers (`x`, dessus de la plateforme) : monter par le côté libre, avec le double saut.
fn climb(v: &PlayerView, doubled: &mut bool, scene: &Scene, x: f64) -> StepInput {
    let (left, right, top) = scene.platform;
    let at = view::interpolated_pos(v, 1.0);
    let launch = if left > 100.0 {
        left - 24.0
    } else {
        right + 24.0
    };
    let mut jump = HOLD;
    let horizontal = if at.y <= top + 0.5 {
        toward(at.x, x, 4.0)
    } else if !airborne(v.pose) {
        *doubled = false;
        if (at.x - launch).abs() < 8.0 {
            jump = PRESS;
        } else {
            jump = Button::default();
        }
        toward(at.x, launch, 6.0)
    } else {
        if !*doubled && v.vel.y >= 0 {
            *doubled = true;
            jump = PRESS;
        }
        toward(at.x, launch, 6.0)
    };
    StepInput {
        direction: Direction {
            horizontal,
            ..Direction::default()
        },
        jump,
        ..StepInput::default()
    }
}

/// Le match joué jusqu'au bout, puis 90 pas sans entrée. J1 gagne.
fn play(scene: &Scene) -> Sabre {
    let (seed, arena) = (7, SabreArenaId::Ledges);
    let mut game = Sabre::in_arena(2, seed, arena);
    let mut recording = Recording::new(sabre_header(seed, arena)).unwrap();
    let mut doubled = [false; 2];
    let mut after = 0;
    let top = scene.platform.2;
    for i in 0..20_000_u32 {
        let v = [0, 1].map(|slot| game.player_view(slot));
        let at = v.map(|v| view::interpolated_pos(&v, 1.0));
        let up = [0, 1].map(|slot| !airborne(v[slot].pose) && (at[slot].y - top).abs() < 1.0);
        let waits = up[1] && (at[1].x - scene.loser_x).abs() < 8.0;
        let reach = (at[0].x - at[1].x - scene.winner_dx).abs() < 8.0;
        let mut inputs = [StepInput::default(); 2];
        if game.match_view().phase == MatchPhase::Over {
            after += 1;
            if after > 90 {
                keep(scene, &recording);
                return game;
            }
        } else {
            let goal = at[1].x + scene.winner_dx;
            inputs[0] = climb(&v[0], &mut doubled[0], scene, goal);
            inputs[1] = climb(&v[1], &mut doubled[1], scene, scene.loser_x);
            // Il attend que l'autre soit monté.
            if up[0] && !waits {
                inputs[0] = StepInput::default();
            }
            if up[0] && waits && reach {
                inputs[0].direction.horizontal = toward(at[0].x, at[1].x, 0.0);
                if i.is_multiple_of(30) {
                    inputs[0].action = PRESS;
                }
            }
        }
        game.advance(&inputs);
        recording.record(game.step(), &inputs, game.checksum());
    }
    panic!("{}: the match did not end", scene.name);
}

fn keep(scene: &Scene, recording: &Recording) {
    if let Some(dir) = std::env::var_os("SB_KEEP_SABRE_ENDS") {
        let dir = std::path::Path::new(&dir).join(scene.name);
        save(recording, &dir, 0).unwrap();
    }
}

const LEFT_LEDGE: (f64, f64, f64) = (16.0, 216.0, 440.0);
const BEAM: (f64, f64, f64) = (556.0, 756.0, 280.0);

const SCENES: [Scene; 6] = [
    Scene {
        name: "corniche",
        platform: LEFT_LEDGE,
        loser_x: 110.0,
        winner_dx: 45.0,
    },
    Scene {
        name: "corniche-mur",
        platform: LEFT_LEDGE,
        loser_x: 32.0,
        winner_dx: 45.0,
    },
    Scene {
        name: "corniche-mur-colle",
        platform: LEFT_LEDGE,
        loser_x: 32.0,
        winner_dx: 12.0,
    },
    Scene {
        name: "corniche-mur-serre",
        platform: LEFT_LEDGE,
        loser_x: 32.0,
        winner_dx: 24.0,
    },
    Scene {
        name: "poutre",
        platform: BEAM,
        loser_x: 640.0,
        winner_dx: -45.0,
    },
    Scene {
        name: "poutre-bord",
        platform: BEAM,
        loser_x: 700.0,
        winner_dx: -45.0,
    },
];

#[test]
fn a_match_won_on_a_ledge_or_on_the_beam_ends_there() {
    for scene in &SCENES {
        let game = play(scene);
        let solids = view::sabre_shown_solids(&game, 1.0);
        let (left, right, top) = scene.platform;
        let feet = [0, 1].map(|slot| view::interpolated_pos(&game.player_view(slot), 1.0));
        println!("{}: {feet:?} {:?}", scene.name, of(&game, 1, u32::MAX, 1.0));
        for (slot, at) in feet.into_iter().enumerate() {
            let end = of(&game, slot, u32::MAX, 1.0).unwrap();
            assert!(end.landed.is_some());
            assert_eq!(at.y + end.drop, top, "{}, slot {slot}", scene.name);
            assert_eq!(end.fall.is_some(), slot == 1);
            let x = at.x + end.shift;
            assert!(x > left && x < right, "{}, slot {slot} at {x}", scene.name);
        }
        let facing = game.player_view(1).facing == Facing::Right;
        let ground = p(feet[1].x, top);
        assert_sound(ground, p(feet[0].x, top), facing, &solids);
    }
}

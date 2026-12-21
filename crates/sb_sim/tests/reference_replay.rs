//! Replay de référence du kit de mouvement (spec 001, tâche 12, critère 26 ; ADR 0002).
//!
//! Deux suites d'entrées enregistrées au format compact (`StepInput::to_bits`, ADR 0006), une
//! dans l'arène de test et une sur la piste, rejouées pas à pas avec leurs sommes de contrôle
//! figées. Les mêmes sommes sont attendues sous Windows et Linux, en debug et en release : la
//! CI lance ce test dans les quatre cas.
//!
//! Le test vérifie aussi, en rejouant, que tout le kit y passe (voir `Coverage`) : un replay
//! réenregistré après un réglage ne peut pas perdre un morceau du kit sans le dire.
//!
//! **Réenregistrer** après un changement voulu d'une règle ou d'une valeur (tâche 13 comprise) :
//!
//! ```text
//! SB_SIM_RECORD_REPLAY=1 cargo test -p sb_sim --test reference_replay
//! ```
//!
//! Ce n'est pas un test désactivé : avec la variable, le même test fait d'abord rejouer le
//! parcours au pilote (`reference_replay/pilot.rs`, qui vise des positions et s'adapte aux
//! nouvelles valeurs), réécrit les fichiers `reference_replay/*.txt` avec les nouvelles sommes,
//! puis fait toutes les vérifications habituelles sur ces fichiers. Seule la valeur `1` enregistre,
//! et jamais quand la variable `CI` est définie. Monter `sb_sim::SIM_VERSION` avant (ADR 0002),
//! recopier aussi les valeurs figées du test long (`FROZEN_LONG_RUN`, `determinism.rs`), et
//! relire le diff : les entrées changent peu, les sommes changent toutes. Puis régénérer les
//! replays figés de `sb_replay`, tirés de ces fichiers (`SB_REPLAY_RECORD=1 cargo test -p
//! sb_replay --test frozen_replays`).
//!
//! `sb_replay` lit aussi ces fichiers (`TextReplay`, spec 002 tâche 6) : changer leur format
//! demande de changer sa lecture.
//!
//! Format d'un fichier, ligne par ligne (`#` : commentaire) :
//!
//! - `sim_version <n>`, `arena <TestArena|TestTrack>`, `players <n>`, `seed <n>` ;
//! - `<k> <bits>…` : les mêmes entrées pendant `k` pas, un `to_bits` en hexadécimal par joueur ;
//! - `sum <pas> <somme> <empreinte>`, tous les `CHECKPOINT_EVERY` pas et après le dernier, en
//!   hexadécimal : la somme de contrôle de l'état après ce pas, et l'empreinte (FNV-1a 64 bits)
//!   des sommes de chacun des pas depuis la ligne précédente, ce pas compris.
//!
//! Grâce à l'empreinte, chaque pas compte, même quand l'écart disparaît avant le point suivant
//! (un compteur différent pendant deux pas, par exemple) : un écart est localisé à
//! `CHECKPOINT_EVERY` pas près. Le message donne le dernier point juste, le premier faux, et
//! l'état du joueur à chaque pas entre les deux.

#[path = "reference_replay/pilot.rs"]
mod pilot;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;

use sb_sim::{
    ArenaId, BODY_HEIGHT, Direction, MiniGame, PlayerView, Pose, Rect, SIM_VERSION, SLIDE_HEIGHT,
    Sandbox, StepInput, UNITS_PER_PIXEL, Vec2,
};

/// Environment variable that records the replay again before checking it.
const RECORD_VAR: &str = "SB_SIM_RECORD_REPLAY";

/// A checkpoint every 10 steps (H): with the digest of the checksums of every step, a
/// divergence is found within 10 steps, and a file stays small enough to read.
const CHECKPOINT_EVERY: u32 = 10;

/// (H) Seed of both sessions. The movement kit draws nothing, but the seed goes into the
/// checksum through the draw state.
const SEED: u64 = 12;

/// The sessions of the replay, one player each (H).
const SESSIONS: [(ArenaId, &str); 2] = [
    (ArenaId::TestArena, "arena.txt"),
    (ArenaId::TestTrack, "track.txt"),
];

// Values of the spec that the coverage check recognises in the state (spec 001). If task 13
// changes one of them, change it here too.
const PX: i32 = UNITS_PER_PIXEL;
/// Reduced gravity at the apex, 1 600 px/s² per step (criterion 8, ADR 0002 rounding).
const APEX_GRAVITY_STEP: i32 = (1600 * PX + 30) / 60;
/// Wall slide fall limit, 260 px/s (criterion 21).
const WALL_SLIDE_SPEED: i32 = 260 * PX;
/// Running speed, 540 px/s: a dash that ends without a jump comes back to it (criteria 1, 13).
const RUN_SPEED: i32 = 540 * PX;
/// Bunnyhop cap, 864 px/s (criterion 16).
const BUNNYHOP_CAP: i32 = 864 * PX;
/// Bunnyhop window, 5 images after the landing (criterion 16).
const BUNNYHOP_STEPS: u32 = 5;
/// Images of hanging shared by all hangs until the next refill (criterion 23).
const HANG_STEPS: u32 = 60;

fn replay_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/reference_replay")
}

fn arena_name(arena: ArenaId) -> &'static str {
    match arena {
        ArenaId::TestArena => "TestArena",
        ArenaId::TestTrack => "TestTrack",
        ArenaId::Sabre => "Sabre",
        ArenaId::LastStand => "LastStand",
    }
}

/// Frozen values at a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Checkpoint {
    step: u32,
    /// Checksum of the state after `step`.
    state: u64,
    /// FNV-1a 64 of the checksums (little-endian bytes) of each step since the previous
    /// checkpoint, `step` included.
    digest: u64,
}

/// Checkpoints of a run, from the checksum after each step (`sums[step - 1]`): every
/// `CHECKPOINT_EVERY` steps and after the last one.
fn checkpoints(sums: &[u64]) -> Vec<Checkpoint> {
    let mut out = Vec::new();
    let mut digest = FNV_OFFSET;
    for (index, &sum) in sums.iter().enumerate() {
        for byte in sum.to_le_bytes() {
            digest = (digest ^ u64::from(byte)).wrapping_mul(FNV_PRIME);
        }
        let step = u32::try_from(index + 1).unwrap();
        if step.is_multiple_of(CHECKPOINT_EVERY) || index + 1 == sums.len() {
            out.push(Checkpoint {
                step,
                state: sum,
                digest,
            });
            digest = FNV_OFFSET;
        }
    }
    out
}

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// A replay file, read.
struct Replay {
    sim_version: u32,
    arena: ArenaId,
    players: usize,
    seed: u64,
    /// `inputs[step - 1][slot]`.
    inputs: Vec<Vec<StepInput>>,
    checkpoints: Vec<Checkpoint>,
}

fn parse(name: &str, text: &str) -> Replay {
    let mut sim_version = None;
    let mut arena = None;
    let mut players = None;
    let mut seed = None;
    let mut inputs = Vec::new();
    let mut frozen = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let at = || format!("{name}, line {}: {line:?}", index + 1);
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let number = |word: &str| word.parse::<u64>().unwrap_or_else(|_| panic!("{}", at()));
        let hex = |word: &str| u64::from_str_radix(word, 16).unwrap_or_else(|_| panic!("{}", at()));
        match words[0] {
            "sim_version" => sim_version = Some(u32::try_from(number(words[1])).unwrap()),
            "arena" => {
                arena = Some(match words[1] {
                    "TestArena" => ArenaId::TestArena,
                    "TestTrack" => ArenaId::TestTrack,
                    _ => panic!("unknown arena: {}", at()),
                })
            }
            "players" => players = Some(usize::try_from(number(words[1])).unwrap()),
            "seed" => seed = Some(number(words[1])),
            "sum" => {
                assert_eq!(words.len(), 4, "{}", at());
                frozen.push(Checkpoint {
                    step: u32::try_from(number(words[1])).unwrap(),
                    state: hex(words[2]),
                    digest: hex(words[3]),
                });
            }
            count => {
                let players = players.unwrap_or_else(|| panic!("inputs before players: {}", at()));
                assert_eq!(words.len(), 1 + players, "one input per player: {}", at());
                let count = count.parse::<u32>().unwrap_or_else(|_| panic!("{}", at()));
                let step: Vec<StepInput> = words[1..]
                    .iter()
                    .map(|word| {
                        let bits = u16::try_from(hex(word)).unwrap_or_else(|_| panic!("{}", at()));
                        StepInput::from_bits(bits)
                            .unwrap_or_else(|| panic!("invalid input bits: {}", at()))
                    })
                    .collect();
                for _ in 0..count {
                    inputs.push(step.clone());
                }
            }
        }
    }
    let replay = Replay {
        sim_version: sim_version.unwrap_or_else(|| panic!("{name}: no sim_version")),
        arena: arena.unwrap_or_else(|| panic!("{name}: no arena")),
        players: players.unwrap_or_else(|| panic!("{name}: no players")),
        seed: seed.unwrap_or_else(|| panic!("{name}: no seed")),
        inputs,
        checkpoints: frozen,
    };
    // A checkpoint every `CHECKPOINT_EVERY` steps and one after the last step, no more.
    let steps: Vec<u32> = replay.checkpoints.iter().map(|c| c.step).collect();
    let expected: Vec<u32> = checkpoints(&vec![0; replay.inputs.len()])
        .iter()
        .map(|c| c.step)
        .collect();
    assert_eq!(steps, expected, "{name}: checkpoints");
    replay
}

/// Plays the recorded inputs; returns the checksum after each step.
fn checksums(arena: ArenaId, players: usize, seed: u64, inputs: &[Vec<StepInput>]) -> Vec<u64> {
    let mut game = Sandbox::new(players, seed, arena);
    inputs
        .iter()
        .map(|step| {
            game.advance(step);
            game.checksum()
        })
        .collect()
}

/// Text of a replay file for what the pilot played.
fn format_replay(arena: ArenaId, recording: &pilot::Recording) -> String {
    let inputs: Vec<Vec<StepInput>> = recording.inputs.iter().map(|&i| vec![i]).collect();
    let sums = checksums(arena, 1, SEED, &inputs);
    let mut text = String::new();
    let out = &mut text;
    writeln!(
        out,
        "# Reference replay of the movement kit (spec 001, task 12)."
    )
    .unwrap();
    writeln!(
        out,
        "# Recorded by crates/sb_sim/tests/reference_replay/pilot.rs, do not edit by hand:"
    )
    .unwrap();
    writeln!(
        out,
        "# {RECORD_VAR}=1 cargo test -p sb_sim --test reference_replay"
    )
    .unwrap();
    writeln!(
        out,
        "# Inputs: \"<steps> <bits>\", the same StepInput::to_bits (hex) for <steps> steps."
    )
    .unwrap();
    writeln!(
        out,
        "#   bits: 1 left, 2 right, 4 up, 8 down, 10 jump pressed, 20 jump held, 40 action pressed,"
    )
    .unwrap();
    writeln!(
        out,
        "#   80 action held, 100 dash (defense) pressed, 200 dash held (ADR 0006)."
    )
    .unwrap();
    writeln!(
        out,
        "# Checkpoints: \"sum <step> <state> <digest>\", every {CHECKPOINT_EVERY} steps and after the last one:"
    )
    .unwrap();
    writeln!(
        out,
        "#   checksum of the state after <step>, FNV-1a 64 of the checksums of each step since the"
    )
    .unwrap();
    writeln!(
        out,
        "#   previous line (little-endian bytes), <step> included."
    )
    .unwrap();
    writeln!(out, "sim_version {SIM_VERSION}").unwrap();
    writeln!(out, "arena {}", arena_name(arena)).unwrap();
    writeln!(out, "players 1").unwrap();
    writeln!(out, "seed {SEED}").unwrap();
    writeln!(out, "# {} steps", inputs.len()).unwrap();
    let mut notes = recording.notes.iter().peekable();
    let mut index = 0;
    while index < recording.inputs.len() {
        while let Some((_, note)) = notes.next_if(|&&(at, _)| at <= index) {
            writeln!(out, "# step {}: {note}", index + 1).unwrap();
        }
        let next_note = notes.peek().map_or(usize::MAX, |&&(at, _)| at);
        let bits = recording.inputs[index].to_bits();
        let mut count = 1;
        while index + count < recording.inputs.len()
            && index + count < next_note
            && recording.inputs[index + count].to_bits() == bits
        {
            count += 1;
        }
        writeln!(out, "{count} {bits:03x}").unwrap();
        index += count;
    }
    for c in checkpoints(&sums) {
        writeln!(out, "sum {} {:016x} {:016x}", c.step, c.state, c.digest).unwrap();
    }
    text
}

/// Replays `replay`, checks every frozen checksum, and returns the view of each player after
/// each step (`views[step - 1][slot]`) for the coverage check.
fn replay_and_check(name: &str, replay: &Replay) -> Vec<Vec<PlayerView>> {
    let mut game = Sandbox::new(replay.players, replay.seed, replay.arena);
    let mut views = Vec::new();
    let mut sums = Vec::new();
    for step in &replay.inputs {
        game.advance(step);
        sums.push(game.checksum());
        views.push((0..replay.players).map(|slot| game.view(slot)).collect());
    }
    let mut last_good = 0;
    for (&frozen, actual) in replay.checkpoints.iter().zip(checkpoints(&sums)) {
        let step = frozen.step;
        if actual != frozen {
            let mut detail = String::new();
            for s in last_good + 1..=step {
                writeln!(
                    detail,
                    "  step {s}: inputs {:?}\n    {:?}",
                    replay.inputs[s as usize - 1]
                        .iter()
                        .map(|i| format!("{:03x}", i.to_bits()))
                        .collect::<Vec<_>>(),
                    views[s as usize - 1]
                )
                .unwrap();
            }
            panic!(
                "{name}: the replay diverges between step {} and step {step} (at step {step}: \
                 state {:016x}, digest {:016x}; frozen: {:016x}, {:016x}). If the simulation \
                 changed on \
                 purpose, bump SIM_VERSION and record again: {RECORD_VAR}=1 cargo test -p \
                 sb_sim --test reference_replay\nPlayer state after each step of the window:\n\
                 {detail}",
                last_good + 1,
                actual.state,
                actual.digest,
                frozen.state,
                frozen.digest,
            );
        }
        last_good = step;
    }
    views
}

/// What the replay must contain, counted from the public state and the inputs only.
/// A place in the replay: file and step.
type At = (&'static str, u32);

#[derive(Default)]
struct Coverage {
    /// Number of steps where it happens, and the first of them (file, step).
    counts: BTreeMap<&'static str, (u32, Option<At>)>,
    dash_directions: Vec<u16>,
    /// File and step being counted.
    at: At,
}

fn standing_box(view: &PlayerView) -> Rect {
    let half = view.body_size.x / 2;
    Rect {
        min: Vec2 {
            x: view.pos.x - half,
            y: view.pos.y - BODY_HEIGHT,
        },
        max: Vec2 {
            x: view.pos.x + half,
            y: view.pos.y,
        },
    }
}

fn overlaps(a: &Rect, b: &Rect) -> bool {
    a.min.x < b.max.x && b.min.x < a.max.x && a.min.y < b.max.y && b.min.y < a.max.y
}

/// In the air at the end of `step`: a pose of the air, or the slide pose kept after a slide
/// jump, Down held (asked by Tom on 18 December 2026). The kept pose comes with the standing
/// box; on the ground, that pair is only shown at the landing step, when the ground slide
/// starts again at the next step, and `landed_at` names that step (read from the contacts, not
/// from the speed: a move that ends exactly in contact keeps its speed one step, ADR 0002).
/// Limit: a slide jump whose rise is blocked at once by a ceiling touching the head would stay
/// on the ground with this pair, without landing; no arena has such a spot.
fn airborne(v: &PlayerView, step: u32) -> bool {
    matches!(
        v.pose,
        Pose::Jump | Pose::DoubleJump | Pose::Fall | Pose::WallJump
    ) || (v.pose == Pose::Slide && v.body_size.y == BODY_HEIGHT && v.landed_at != step)
}

impl Coverage {
    fn add(&mut self, what: &'static str, happened: bool) {
        let (count, first) = self.counts.entry(what).or_default();
        if happened {
            *count += 1;
            first.get_or_insert(self.at);
        }
    }

    /// Counts what happens to slot 0 in one session.
    fn session(&mut self, file: &'static str, replay: &Replay, views: &[Vec<PlayerView>]) {
        let arena = replay.arena.data();
        let start = Sandbox::new(replay.players, replay.seed, replay.arena).view(0);
        // Hangs since the last refill (ground or wall): number and steps.
        let (mut hangs, mut hang_steps) = (0, 0);
        for (index, step_views) in views.iter().enumerate() {
            let step = u32::try_from(index + 1).unwrap();
            self.at = (file, step);
            let input = replay.inputs[index][0];
            let v = &step_views[0];
            let prev = if index == 0 {
                &start
            } else {
                &views[index - 1][0]
            };
            let started = v.pose_since == step;
            let jump_started = started && matches!(v.pose, Pose::Jump | Pose::DoubleJump);

            for pose in [
                Pose::Idle,
                Pose::Run,
                Pose::Jump,
                Pose::DoubleJump,
                Pose::Fall,
                Pose::Land,
                Pose::Dash,
                Pose::Slide,
                Pose::WallSlide,
                Pose::WallJump,
                Pose::Ceiling,
            ] {
                self.add(pose_name(pose), v.pose == pose);
            }
            // Coyote time: a ground jump that leaves from the air (falling at the end of the
            // previous step).
            self.add(
                "coyote time jump",
                started && v.pose == Pose::Jump && prev.pose == Pose::Fall,
            );
            // Buffer: a ground jump at a step where jump was not pressed.
            self.add(
                "buffered jump",
                started && v.pose == Pose::Jump && !input.jump.pressed,
            );
            self.add(
                "reduced gravity at the apex",
                airborne(v, step) && prev.vel.y >= 0 && v.vel.y - prev.vel.y == APEX_GRAVITY_STEP,
            );
            self.add(
                "double jump",
                started && v.pose == Pose::DoubleJump && prev.pose != Pose::Dash,
            );
            if started && v.pose == Pose::Dash {
                let bits = StepInput {
                    direction: v.dash_dir,
                    ..StepInput::default()
                }
                .to_bits();
                if !self.dash_directions.contains(&bits) {
                    self.dash_directions.push(bits);
                }
            }
            // A dash-jump keeps the speed of the dash: above 540 px/s, which rules out a plain
            // jump at the step after the last image of a dash (the pose is still `Dash` there,
            // but the end of the dash has brought the speed back to 540 px/s).
            let dash_jump = jump_started
                && prev.pose == Pose::Dash
                && input.jump.pressed
                && v.vel.x.abs() > RUN_SPEED;
            self.add("dash-jump on the ground", dash_jump && v.pose == Pose::Jump);
            self.add(
                "dash-jump in the air",
                dash_jump && v.pose == Pose::DoubleJump,
            );
            let bunnyhop = started
                && v.pose == Pose::Jump
                && v.landed_at != 0
                && step - v.landed_at <= BUNNYHOP_STEPS
                && v.vel.x.abs() > prev.vel.x.abs();
            self.add("bunnyhop jump", bunnyhop);
            self.add(
                "bunnyhop jump leaving at 864 px/s on the track",
                bunnyhop && replay.arena == ArenaId::TestTrack && v.vel.x.abs() == BUNNYHOP_CAP,
            );
            // A ground slide starts where the box goes from standing to low: only a slide
            // lowers it. Not read from the age of the pose, which a slide jump with Down held
            // restarts without a new slide, and which a ground slide after a landing with the
            // kept slide pose does not restart.
            self.add(
                "slide started",
                prev.body_size.y == BODY_HEIGHT && v.body_size.y == SLIDE_HEIGHT,
            );
            // A slide jump leaves a ground slide (low box at the end of the previous step) with
            // jump pressed. Down held, it keeps the pose `Slide`, with the standing box, and
            // restarts its age (asked by Tom on 18 December 2026).
            self.add(
                "slide jump",
                started
                    && input.jump.pressed
                    && prev.pose == Pose::Slide
                    && prev.body_size.y == SLIDE_HEIGHT
                    && v.pose == Pose::Slide
                    && v.body_size.y == BODY_HEIGHT
                    && v.vel.y < 0,
            );
            self.add(
                "low passage (standing box would not fit)",
                v.body_size.y == SLIDE_HEIGHT
                    && arena.solids.iter().any(|r| overlaps(&standing_box(v), r)),
            );
            self.add("dash refused for lack of room", v.dash_refused_at == step);
            self.add("dash pressed during the cooldown", v.dash_early_at == step);
            self.add(
                "wall slide at 260 px/s",
                v.pose == Pose::WallSlide && v.vel.y == WALL_SLIDE_SPEED,
            );
            self.add("wall jump", started && v.pose == Pose::WallJump);
            self.add(
                "hang started",
                v.pose == Pose::Ceiling && prev.pose != Pose::Ceiling,
            );
            // Corner correction: moved sideways with no horizontal speed before or after.
            self.add(
                "corner correction",
                prev.vel.x == 0 && v.vel.x == 0 && v.vel.y < 0 && v.pos.x != v.prev_pos.x,
            );
            self.add(
                "out of the bounds and respawn",
                v.pos == arena.spawn && v.prev_pos == v.pos && prev.pos != v.pos,
            );

            // Hang worn out: the 60 images shared by at least two hangs, without touching
            // the ground or a wall in between, and the last one ends while jump is held.
            let refill = !airborne(v, step) && v.pose != Pose::Ceiling;
            if refill || v.pose == Pose::WallJump {
                (hangs, hang_steps) = (0, 0);
            }
            if v.pose == Pose::Ceiling {
                hangs += u32::from(prev.pose != Pose::Ceiling);
                hang_steps += 1;
            }
            self.add(
                "hang worn out, 60 images shared by two hangs",
                prev.pose == Pose::Ceiling
                    && v.pose != Pose::Ceiling
                    && input.jump.held
                    && hangs >= 2
                    && hang_steps == HANG_STEPS,
            );
        }
        self.add(
            match replay.arena {
                ArenaId::TestArena => "session in the arena",
                ArenaId::TestTrack => "session on the track",
                ArenaId::Sabre | ArenaId::LastStand => {
                    unreachable!("no reference session in the arena of a game")
                }
            },
            true,
        );
    }

    fn check(&self) {
        let mut report = String::new();
        for (what, (n, first)) in &self.counts {
            match first {
                Some((file, step)) => {
                    writeln!(report, "  {what}: {n}, first in {file} at step {step}")
                }
                None => writeln!(report, "  {what}: none"),
            }
            .unwrap();
        }
        let directions: Vec<Direction> = self
            .dash_directions
            .iter()
            .map(|&bits| StepInput::from_bits(bits).unwrap().direction)
            .collect();
        writeln!(report, "  dash directions: {directions:?}").unwrap();
        println!("Reference replay coverage:\n{report}");
        let missing: Vec<&str> = self
            .counts
            .iter()
            .filter(|&(_, &(n, _))| n == 0)
            .map(|(&what, _)| what)
            .collect();
        assert!(
            missing.is_empty(),
            "missing from the replay: {missing:?}\n{report}"
        );
        assert_eq!(
            self.dash_directions.len(),
            8,
            "dashes in the 8 directions\n{report}"
        );
        for session in ["session in the arena", "session on the track"] {
            assert_eq!(self.counts.get(session).map(|c| c.0), Some(1), "{session}");
        }
    }
}

fn pose_name(pose: Pose) -> &'static str {
    match pose {
        Pose::Idle => "pose Idle",
        Pose::Run => "pose Run",
        Pose::Jump => "pose Jump",
        Pose::DoubleJump => "pose DoubleJump",
        Pose::Fall => "pose Fall",
        Pose::Land => "pose Land",
        Pose::Dash => "pose Dash",
        Pose::Slide => "pose Slide",
        Pose::WallSlide => "pose WallSlide",
        Pose::WallJump => "pose WallJump",
        Pose::Ceiling => "pose Ceiling",
    }
}

#[test]
fn reference_replay_matches_its_frozen_checksums() {
    // Records only for the exact value 1, and never in CI: there, the frozen values would be
    // rewritten, then compared with themselves.
    let record = std::env::var(RECORD_VAR).is_ok_and(|value| value == "1");
    assert!(
        !(record && std::env::var_os("CI").is_some()),
        "{RECORD_VAR}=1 rewrites the frozen checksums: it is refused when CI is set"
    );
    let mut coverage = Coverage::default();
    for (arena, file) in SESSIONS {
        let path = replay_dir().join(file);
        if record {
            let recording = pilot::record(arena, SEED);
            std::fs::write(&path, format_replay(arena, &recording)).unwrap();
            println!("recorded {}", path.display());
        }
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let replay = parse(file, &text);
        assert_eq!(
            replay.sim_version, SIM_VERSION,
            "{file} was recorded for another version of the simulation: record it again \
             ({RECORD_VAR}=1 cargo test -p sb_sim --test reference_replay)"
        );
        assert_eq!(replay.arena, arena, "{file}");
        assert!(!replay.inputs.is_empty(), "{file}");
        let views = replay_and_check(file, &replay);
        coverage.session(file, &replay, &views);
    }
    coverage.check();
}

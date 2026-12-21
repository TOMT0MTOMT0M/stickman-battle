//! Conduite de N `Session` (2 à 8) reliées par le maillage en mémoire (`MemoryMesh`) ou par
//! d'autres sockets (`Group::from_sockets`, l'UDP du critère 29), sur n'importe quel `MiniGame`
//! (spec 006, critère 23). Le pendant à N de `common/duel.rs`, dont
//! elle reprend les bouts (`Side`), le journal (`Logged`), les entrées pièges et les contrôles
//! de chaque appel (`Side::play`, critères 33 et 34 de la spec 003).
//!
//! - **Identifiants** : `GROUP_IDS`, triés ; l'emplacement d'une machine est le rang de son
//!   identifiant dans la liste triée (ADR 0014, point 6). Le bout `i` du maillage joue
//!   l'emplacement `i` et connaît les N − 1 autres comme `(rang, identifiant)`.
//! - Un **tour** est un appel de chaque session, de l'emplacement 0 au dernier, puis
//!   `MemoryMesh::next_tour`. Chaque bout reçoit l'entrée tirée de son emplacement, n'avance
//!   dans les entrées tirées que si `advance` la dit prise, et donne un piège sur une image
//!   déjà servie (`common/duel.rs`).
//! - À la demande, un bout suit le conseil d'attente de GGRS comme la boucle du jeu
//!   (`follow_advice`), et un bout part après les autres (`start_late`).
//! - À la fin, `assert_confirmed_steps` compare, sur chaque bout, ce que le jeu a reçu et calculé à
//!   la partie jouée d'une traite, les pas de `take_confirmed` entre eux et à cette partie, et
//!   les replays enregistrés par `sb_replay` : N fichiers égaux octet pour octet, qui se
//!   rejouent à l'identique. `assert_confirmed` y ajoute la contre-preuve : le premier passage
//!   de chaque bout ne se rejoue pas à l'identique, il y a eu de vraies prédictions fausses.

use std::time::{Duration, Instant};

use ggrs::NonBlockingSocket;
use sb_net::transport::memory::LinkSettings;
use sb_net::transport::mesh::{MemoryMesh, MeshLinkStats};
use sb_net::{INPUT_DELAY, MAX_PREDICTION, PeerId, Session, SessionSettings};
use sb_replay::{GameSetup, Replay, Verdict, play_back};
use sb_sim::{MiniGame, StepInput};

use super::duel::{Logged, Network, Side, SideStats, in_game, record_players};

/// One frame of the game, 1/60 s.
pub const FRAME: Duration = Duration::from_nanos(16_666_667);

/// Identifiers of the machines of a group of 8, sorted: slot `i` is `GROUP_IDS[i]`. Spread like
/// Steam identifiers, not consecutive.
pub const GROUP_IDS: [PeerId; 8] = [
    PeerId(76_561_197_960_265_731),
    PeerId(76_561_197_960_287_930),
    PeerId(76_561_198_000_000_007),
    PeerId(76_561_198_012_345_678),
    PeerId(76_561_198_040_000_001),
    PeerId(76_561_198_100_000_000),
    PeerId(76_561_198_123_456_789),
    PeerId(76_561_199_000_000_042),
];

impl Network for MemoryMesh {
    fn next_tour(&self) {
        MemoryMesh::next_tour(self);
    }

    fn in_flight(&self) -> usize {
        MemoryMesh::in_flight(self)
    }
}

/// N sessions of the same game, slot `i` on end `i` of a memory mesh unless `N` says otherwise.
pub struct Group<G: MiniGame + 'static, N: Network = MemoryMesh> {
    /// What links the N sessions: the memory mesh, or any `Network`.
    pub mesh: N,
    pub sides: Vec<Side<G>>,
    /// `inputs[i][slot]`: drawn input number `i` of `slot`, as `drawn_inputs` gives them.
    pub inputs: Vec<Vec<StepInput>>,
    /// Longest lead of one side over another, in steps, after a call.
    pub max_lead: u32,
    /// Whether the sides follow the wait advice of GGRS (`Session::skip_frames`) as the loop of the
    /// game does (`online_loop.rs` of `sb_godot`): that many frames with a `poll` and no
    /// `advance`. False by default: the advice is then never read.
    pub follow_advice: bool,
    /// What each side waited, by slot.
    pub waits: Vec<Waits>,
}

/// The frames a side spent without a new step, once in game.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Waits {
    /// Frames skipped on the advice of GGRS, and those of the last advice still to skip.
    pub skipped: u64,
    skip_left: u32,
    /// Longest run of frames without a new step, skipped or blocked, and the current one.
    pub longest: u64,
    current: u64,
    /// Tours left before the side starts to play (`Group::start_late`).
    late_left: u32,
}

impl Waits {
    /// Counts a frame in game.
    fn frame(&mut self, new_step: bool) {
        self.current = if new_step { 0 } else { self.current + 1 };
        self.longest = self.longest.max(self.current);
    }
}

impl<G: MiniGame + 'static> Group<G, MemoryMesh> {
    /// `players` sessions over copies of `game` (never advanced, `players` players), with the
    /// settings of ADR 0010 (2 frames of input delay, 8 of prediction), on a mesh of `link`
    /// drawn from `seed`.
    pub fn new(
        game: G,
        players: usize,
        inputs: Vec<Vec<StepInput>>,
        link: LinkSettings,
        seed: u64,
    ) -> Self {
        Self::with_settings(
            game,
            players,
            inputs,
            link,
            seed,
            SessionSettings::default(),
        )
    }

    /// `new` with other session settings, the same on every side.
    pub fn with_settings(
        game: G,
        players: usize,
        inputs: Vec<Vec<StepInput>>,
        link: LinkSettings,
        seed: u64,
        settings: SessionSettings,
    ) -> Self {
        let mut ids = GROUP_IDS[..players].to_vec();
        ids.sort_unstable();
        assert_eq!(
            ids,
            GROUP_IDS[..players],
            "the identifiers are given sorted"
        );
        let (mesh, sockets) = MemoryMesh::new(&ids, link, seed).expect("a valid mesh");
        for (slot, socket) in sockets.iter().enumerate() {
            assert_eq!(socket.id(), ids[slot]);
        }
        Self::from_sockets_with_settings(game, inputs, mesh, sockets, settings)
    }

    /// Sum of the counters of every directed link of the mesh.
    pub fn link_totals(&self) -> MeshLinkStats {
        self.mesh.total_stats()
    }
}

impl<G: MiniGame + 'static, N: Network> Group<G, N> {
    /// `sockets.len()` sessions over copies of `game` (never advanced, as many players), with
    /// the settings of ADR 0010, side `i` on `sockets[i]`, which reaches slot `j` as
    /// `GROUP_IDS[j]`.
    pub fn from_sockets<S: NonBlockingSocket<PeerId> + 'static>(
        game: G,
        inputs: Vec<Vec<StepInput>>,
        mesh: N,
        sockets: Vec<S>,
    ) -> Self {
        Self::from_sockets_with_settings(game, inputs, mesh, sockets, SessionSettings::default())
    }

    /// `from_sockets` with other session settings, the same on every side.
    pub fn from_sockets_with_settings<S: NonBlockingSocket<PeerId> + 'static>(
        game: G,
        inputs: Vec<Vec<StepInput>>,
        mesh: N,
        sockets: Vec<S>,
        settings: SessionSettings,
    ) -> Self {
        let players = sockets.len();
        let ids = &GROUP_IDS[..players];
        let sides = sockets
            .into_iter()
            .enumerate()
            .map(|(slot, socket)| {
                let peers: Vec<(usize, PeerId)> = ids
                    .iter()
                    .copied()
                    .enumerate()
                    .filter(|&(rank, _)| rank != slot)
                    .collect();
                let (logged, log) = Logged::new(game.clone());
                let session = Session::new(logged, players, slot, &peers, socket, settings)
                    .expect("valid session");
                Side {
                    session,
                    log,
                    cursor: 0,
                    taken: Vec::new(),
                    served: None,
                    traps: 0,
                    confirmed: Vec::new(),
                    stats: SideStats::default(),
                }
            })
            .collect();
        Group {
            mesh,
            sides,
            inputs,
            max_lead: 0,
            follow_advice: false,
            waits: vec![Waits::default(); players],
        }
    }

    pub fn players(&self) -> usize {
        self.sides.len()
    }

    /// Side `slot` only polls during the next `tours` tours: a machine that starts playing after
    /// the others. Not counted in its waits.
    pub fn start_late(&mut self, slot: usize, tours: u32) {
        self.waits[slot].late_left = tours;
    }

    /// Whether side `slot` lets this tour pass without calling `advance`: it starts late, or
    /// follows the advice of GGRS, read after a `poll` as the loop of the game does.
    fn lets_pass(&mut self, slot: usize) -> bool {
        let (side, waits) = (&mut self.sides[slot], &mut self.waits[slot]);
        if waits.late_left > 0 {
            waits.late_left -= 1;
            side.session.poll();
            return true;
        }
        if !self.follow_advice || !in_game(side.session.status()) {
            return false;
        }
        side.session.poll();
        waits.skip_left = waits.skip_left.max(side.session.skip_frames());
        if waits.skip_left == 0 {
            return false;
        }
        waits.skip_left -= 1;
        waits.skipped += 1;
        waits.frame(false);
        true
    }

    /// One tour: every side below `target` plays, the others poll. Returns whether a side
    /// simulated a new step.
    pub fn tour(&mut self, target: u32) -> bool {
        let mut progress = false;
        for slot in 0..self.players() {
            if self.sides[slot].step() >= target {
                let side = &mut self.sides[slot];
                side.session.poll();
                assert_eq!(
                    side.take_confirmed(slot),
                    0,
                    "side {slot}: steps confirmed by a poll"
                );
                continue;
            }
            if self.lets_pass(slot) {
                continue;
            }
            let side = &mut self.sides[slot];
            let running = in_game(side.session.status());
            let next =
                self.inputs.get(side.cursor).unwrap_or_else(|| {
                    panic!("side {slot} has used all {} inputs", self.inputs.len())
                })[slot];
            let new_step = side.play(slot, next).new_step;
            progress |= new_step;
            if running {
                let waits = &mut self.waits[slot];
                waits.frame(new_step);
                if self.follow_advice {
                    let advice = self.sides[slot].session.skip_frames();
                    waits.skip_left = waits.skip_left.max(advice);
                }
            }
            let steps = self.sides.iter().map(Side::step);
            let (low, high) = steps.fold((u32::MAX, 0), |(low, high), step| {
                (low.min(step), high.max(step))
            });
            self.max_lead = self.max_lead.max(high - low);
        }
        self.mesh.next_tour();
        progress
    }

    /// Tours with every side playing until all are synchronized. Returns the number of tours.
    pub fn synchronize(&mut self, max_tours: usize) -> usize {
        for tours in 0..max_tours {
            if self.sides.iter().all(|side| in_game(side.session.status())) {
                return tours;
            }
            self.tour(u32::MAX);
        }
        panic!("not synchronized after {max_tours} tours");
    }

    /// Tours until every side has simulated `target` steps. When a tour simulates nothing and
    /// nothing is on its way, GGRS waits for its resend timer (200 ms of real time): the loop
    /// then sleeps one frame per tour, so that this wait lasts as many calls as in the game (a
    /// dozen), where a shorter sleep would count it as up to 200 blocked calls. Panics after `deadline` of real time.
    pub fn play_until(&mut self, target: u32, deadline: Duration) {
        let start = Instant::now();
        let mut tour = 0;
        while self.sides.iter().any(|side| side.step() < target) {
            let progress = self.tour(target);
            if !progress && self.mesh.in_flight() == 0 {
                std::thread::sleep(FRAME);
            }
            assert!(
                start.elapsed() < deadline,
                "steps {:?} after {tour} tours and {:?}",
                self.sides.iter().map(Side::step).collect::<Vec<_>>(),
                start.elapsed()
            );
            tour += 1;
        }
    }

    /// Steps of side `slot` whose checksum at the first pass differs from `truth`.
    pub fn divergent_steps(&self, slot: usize, truth: &[u64]) -> usize {
        let log = self.sides[slot].log.borrow();
        log.first
            .iter()
            .zip(truth)
            .filter(|((_, first), truth)| first != *truth)
            .count()
    }

    /// Critère 23, after a game played with the game `setup` and the seed `seed`, `truth` being
    /// the inputs and checksums of a game played straight through over every step a side
    /// simulated:
    ///
    /// - every side received the drawn inputs of every slot, delayed by `INPUT_DELAY`, and
    ///   computed the checksums of the game played straight through, on its first `checked`
    ///   steps at least (confirmed, since each side simulated `MAX_PREDICTION` more);
    /// - each side was told taken exactly the drawn inputs of its slot, never a trap, and the
    ///   game received exactly those: no press lost or doubled;
    /// - the steps `take_confirmed` gave each side are its log as last simulated, the steps of
    ///   the game played straight through, the same on the N sides, at least `checked` in
    ///   common;
    /// - recorded by `sb_replay` up to the same step, they give N files equal byte for byte,
    ///   which play back identically; the first pass of each side, recorded the same way, does
    ///   not (real mispredictions).
    pub fn assert_confirmed(
        &self,
        setup: GameSetup,
        seed: u64,
        truth: (&[Vec<StepInput>], &[u64]),
        checked: usize,
        context: &str,
    ) {
        let common = self.assert_confirmed_steps(setup, seed, truth, checked, context);
        let (expected, _) = truth;
        let players = u8::try_from(self.players()).unwrap();

        // Contre-preuve : le premier passage de chaque bout, enregistré jusqu'au même pas, ne
        // se rejoue pas à l'identique (entrées prédites, sommes d'états prédits).
        for (slot, side) in self.sides.iter().enumerate() {
            let log = side.log.borrow();
            let first = &log.first[..common];
            assert!(
                first
                    .iter()
                    .zip(expected)
                    .any(|((inputs, _), want)| inputs != want),
                "{context}: side {slot} predicted every input right"
            );
            let replay = record_players(
                setup,
                players,
                seed,
                first.iter().map(|(inputs, sum)| (inputs.as_slice(), *sum)),
            );
            let replay = Replay::from_bytes(&replay.to_bytes()).unwrap();
            assert!(
                matches!(play_back(&replay), Ok(Verdict::Diverged(_))),
                "{context}: side {slot}, the first pass plays back {:?}",
                play_back(&replay)
            );
        }
    }

    /// `assert_confirmed` without the counter-proof: the network may have mispredicted nothing
    /// (UDP on the loopback). Returns the number of confirmed steps the N sides have in common.
    pub fn assert_confirmed_steps(
        &self,
        setup: GameSetup,
        seed: u64,
        truth: (&[Vec<StepInput>], &[u64]),
        checked: usize,
        context: &str,
    ) -> usize {
        let (expected, sums) = truth;
        let players = u8::try_from(self.players()).unwrap();
        for (slot, side) in self.sides.iter().enumerate() {
            let log = side.log.borrow();
            let step = side.step() as usize;
            let confirmed = (step + 1).saturating_sub(MAX_PREDICTION);
            assert!(
                confirmed >= checked,
                "{context}: side {slot} has {confirmed} confirmed steps, {checked} checked"
            );
            for (index, (got, want)) in log.last[..confirmed]
                .iter()
                .zip(expected.iter().zip(sums))
                .enumerate()
            {
                assert_eq!(
                    (&got.0, got.1),
                    (want.0, *want.1),
                    "{context}: side {slot}, step {} against the game played straight through",
                    index + 1
                );
            }
            let taken = side.taken.len();
            assert!(
                side.taken[..]
                    .iter()
                    .eq(self.inputs[..taken].iter().map(|inputs| &inputs[slot])),
                "{context}: side {slot} was told a trap was taken"
            );
            let received = log.last.iter().skip(INPUT_DELAY).map(|(i, _)| &i[slot]);
            let compared = taken.min(log.last.len() - INPUT_DELAY);
            assert!(
                received.take(compared).eq(side.taken[..compared].iter()),
                "{context}: side {slot}, the game did not receive the inputs said taken"
            );
            assert_eq!(
                log.last[step - 1].1,
                side.session.game().checksum(),
                "{context}: side {slot}, the log follows the game"
            );
            assert!(
                side.confirmed.len() >= confirmed,
                "{context}: side {slot}, {} steps taken, {confirmed} confirmed",
                side.confirmed.len()
            );
            for (index, step) in side.confirmed.iter().enumerate() {
                assert_eq!(step.step as usize, index + 1, "{context}: side {slot}");
                assert_eq!(
                    (&step.inputs, step.checksum),
                    (&log.last[index].0, log.last[index].1),
                    "{context}: side {slot}, step {} taken against its log",
                    step.step
                );
                assert_eq!(
                    (&step.inputs, step.checksum),
                    (&expected[index], sums[index]),
                    "{context}: side {slot}, step {} taken against the game played straight \
                     through",
                    step.step
                );
            }
        }
        let common = self
            .sides
            .iter()
            .map(|side| side.confirmed.len())
            .min()
            .unwrap();
        assert!(common >= checked, "{context}: {common} steps in common");
        for (slot, side) in self.sides.iter().enumerate().skip(1) {
            assert_eq!(
                side.confirmed[..common],
                self.sides[0].confirmed[..common],
                "{context}: confirmed steps of sides 0 and {slot}"
            );
        }

        // Enregistrés jusqu'au même pas : N fichiers égaux, qui se rejouent à l'identique.
        let files: Vec<Vec<u8>> = self
            .sides
            .iter()
            .map(|side| {
                record_players(
                    setup,
                    players,
                    seed,
                    side.confirmed[..common]
                        .iter()
                        .map(|step| (step.inputs.as_slice(), step.checksum)),
                )
                .to_bytes()
            })
            .collect();
        for (slot, file) in files.iter().enumerate().skip(1) {
            assert!(
                *file == files[0],
                "{context}: the files of sides 0 and {slot} differ"
            );
        }
        let replay = Replay::from_bytes(&files[0]).unwrap();
        assert_eq!(replay.step_count() as usize, common, "{context}");
        assert_eq!(play_back(&replay), Ok(Verdict::Identical), "{context}");
        common
    }
}

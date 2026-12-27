//! Conduite de deux `DuelSession` reliées par le transport en mémoire (spec 003, critères 30 à
//! 34), ou par tout autre transport (`Network` ; l'UDP du critère 39), sur n'importe quel
//! `MiniGame`.
//!
//! - Un **tour** est un appel de chaque session, le bout 0 puis le bout 1, puis
//!   `Network::next_tour` (`MemoryLink::next_tour` ; rien pour un transport réel, dont les
//!   messages arrivent d'eux-mêmes).
//! - Chaque bout joue un emplacement : le bout 0 l'emplacement 0, le bout 1 l'emplacement 1. Il
//!   n'avance son rang `cursor` dans les entrées tirées que si `advance` dit l'entrée prise
//!   (`Advance::input_taken`), et note chaque entrée dite prise (`Side::taken`) : c'est ce que
//!   fait un appelant qui garde ses appuis tant qu'ils ne sont pas pris.
//! - Entrée **piège** (critère 33) : quand l'image courante a déjà été servie (un appel en jeu a
//!   déjà eu lieu à ce même pas, ce que le conducteur voit au pas du jeu, sans lire
//!   `input_taken`), le bout donne une entrée qui n'est pas la suivante : tous les appuis et
//!   d'autres directions. GGRS doit l'ignorer et `advance` doit la dire refusée. Si GGRS en
//!   prenait une, le jeu la recevrait et le contrôle du critère 32 échouerait ; si `advance` en
//!   disait une prise, elle entrerait dans `Side::taken`, qui doit rester égale aux entrées
//!   tirées et à ce que le jeu a reçu.
//! - Le jeu est enveloppé dans `Logged`, qui note, à chaque pas simulé, les entrées reçues et la
//!   somme, au premier passage et au dernier. Le journal est partagé par tous les clones du jeu,
//!   y compris ceux que GGRS garde dans ses cellules : un rejeu après un chargement réécrit les
//!   pas rejoués. C'est la vérité de chaque bout, indépendante de `take_confirmed`. Il note aussi
//!   chaque passage dans l'ordre (`StepLog::passes`), avec ce qu'une sonde facultative lit dans le
//!   jeu juste après (`StepLog::probe`) : `StepLog::rollbacks` en tire chaque rollback, la plage
//!   des pas rejoués et ce que la sonde y a lu (spec 005, critère 20). `Logged` sert aussi sous
//!   une `SyncTestSession` (`common/sync.rs`), dont il note de même les rejeux.
//! - Après chaque `advance`, le bout prend ses pas confirmés (`take_confirmed`) et vérifie qu'ils
//!   suivent les précédents, sans trou ni double (critère 34). Après un `poll`, il n'y en a
//!   jamais de nouveau : l'image confirmée n'est retenue qu'à un `advance` (ADR 0010).
//!
//! - À la fin d'une combinaison, `assert_confirmed_replays` compare les pas confirmés des deux
//!   bouts entre eux et à la partie jouée d'une traite, et les enregistre par `sb_replay`
//!   (critère 34), pour n'importe quel jeu de `sb_replay::GameSetup`.
//!
//! - « En jeu » (`in_game`) : `Running` ou `Interrupted` (spec 003, critère 35) ; GGRS est
//!   synchronisé dans les deux cas, les contrôles d'un appel en jeu valent pour les deux.
//!
//! Pas confirmés : lu dans `ggrs` 0.13.0, une session n'avance de l'image `F - 1` à `F` que si
//! la dernière image confirmée est au moins `F - max_prediction`, et elle a alors vérifié les
//! entrées reçues jusqu'à cette image, rechargé et rejoué si l'une démentait une prédiction.
//! Arrivé au pas `F`, le journal d'un bout est donc définitif jusqu'au pas
//! `F - max_prediction + 1` au moins.
//!
//! Décalage d'un pas (ADR 0010) : avec l'image confirmée `c`, les pas 1 à `c + 1` sont
//! confirmés. Après chaque appel en jeu, l'image courante `F` a au plus `max_prediction` images
//! d'avance sur `c`, exactement `max_prediction` quand la fenêtre est pleine (appel sans nouveau
//! pas). Les pas pris par `take_confirmed` vont donc au moins jusqu'à `F - max_prediction + 1`,
//! et exactement jusque-là à chaque appel bloqué : c'est ce que `play` vérifie, et ce qui
//! distingue `c + 1` de `c` ou de `c + 2`. Seule exception, tant qu'aucune entrée distante
//! n'est arrivée (`c` = -1, GGRS compte alors l'avance depuis l'image 0) : aucun pas pris, au
//! pas `max_prediction` au plus.

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ggrs::NonBlockingSocket;
use sb_net::transport::memory::{LinkSettings, MemoryLink};
use sb_net::{
    Advance, ConfirmedStep, DuelSession, DuelSettings, INPUT_DELAY, MAX_PREDICTION, PeerId,
    SessionStatus,
};
use sb_replay::{
    DEFAULT_CHECKPOINT_INTERVAL, GameSetup, Header, Recorder, Replay, Verdict, play_back,
};
use sb_sim::{Button, Direction, Horizontal, MiniGame, StepInput, Vertical};

/// The session is synchronized and the game goes on: running, or interrupted and waiting for
/// messages (prediction window full at worst).
pub fn in_game(status: SessionStatus) -> bool {
    matches!(
        status,
        SessionStatus::Running | SessionStatus::Interrupted { .. }
    )
}

/// What a probe reads in a game right after a step, one bit per flag: the test that sets the
/// probe gives them their meaning. Wide enough for an event per player of a group of 8
/// (`common/last_stand.rs`).
pub type Flags = u128;

/// What a game under a session computed, step by step.
#[derive(Clone, Debug, Default)]
pub struct StepLog {
    /// `first[i]`: inputs and checksum of step `i + 1` the first time it was simulated.
    pub first: Vec<(Vec<StepInput>, u64)>,
    /// `last[i]`: inputs and checksum of step `i + 1` the last time it was simulated.
    pub last: Vec<(Vec<StepInput>, u64)>,
    /// Steps simulated, first passes and replays.
    pub simulated: usize,
    /// Reads flags in the game after each simulated step (`Pass::flags`), when set. The game is
    /// given as `&dyn Any`: the test that sets it knows its type (the sabre for spec 005).
    pub probe: Option<fn(&dyn Any) -> Flags>,
    /// Every simulated step in order, first passes and replays: what `rollbacks` reads.
    pub passes: Vec<Pass>,
}

/// One simulated step: its number, and what the probe read in the game right after it (0
/// without a probe).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pass {
    pub step: u32,
    pub flags: Flags,
}

/// A rollback as the log saw it: after the first pass of a later step, the steps `from` to
/// `to` simulated again, in order. `flags[i]` is what the probe read after step `from + i` in
/// this replay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replayed {
    pub from: u32,
    pub to: u32,
    pub flags: Vec<Flags>,
}

impl Replayed {
    /// Whether this rollback starts inside a window of the confirmed game (`truth[i]` after step
    /// `i + 1`) and replays its outcome: the state it loads has the bit `open`, set at every step
    /// of the window; the steps it replays go on with the window up to a step with the bit
    /// `outcome`, and it sees this outcome there too. One bit each, for one player.
    ///
    /// `open` is read in the confirmed game, not in the state the rollback really loaded: with 3
    /// players or more, that state may still hold a wrong prediction of another player, so the
    /// count may be slightly too high.
    pub fn resumes_window(&self, truth: &[Flags], open: Flags, outcome: Flags) -> bool {
        let from = self.from as usize;
        let loaded = from.checked_sub(2).and_then(|index| truth.get(index));
        if loaded.is_none_or(|loaded| loaded & open == 0) {
            return false;
        }
        for (truth, seen) in truth[from - 1..].iter().zip(&self.flags) {
            if truth & outcome != 0 {
                return seen & outcome != 0;
            }
            if truth & open == 0 {
                return false;
            }
        }
        false
    }
}

impl StepLog {
    /// The rollbacks of this log, in order, read from `passes` alone: a pass of a step already
    /// simulated is a replay; replays of consecutive steps make one rollback, and a replay that
    /// does not follow the step before starts another one (a new load).
    pub fn rollbacks(&self) -> Vec<Replayed> {
        let mut rollbacks: Vec<Replayed> = Vec::new();
        let mut highest = 0;
        let mut previous: Option<u32> = None;
        for pass in &self.passes {
            if pass.step <= highest {
                match rollbacks.last_mut() {
                    Some(run) if previous == Some(run.to) && pass.step == run.to + 1 => {
                        run.to = pass.step;
                        run.flags.push(pass.flags);
                    }
                    _ => rollbacks.push(Replayed {
                        from: pass.step,
                        to: pass.step,
                        flags: vec![pass.flags],
                    }),
                }
            }
            highest = highest.max(pass.step);
            previous = Some(pass.step);
        }
        rollbacks
    }

    /// What the probe read after the last pass of each step: `last_flags()[i]` for step `i + 1`.
    pub fn last_flags(&self) -> Vec<Flags> {
        let mut flags = vec![0; self.last.len()];
        for pass in &self.passes {
            flags[pass.step as usize - 1] = pass.flags;
        }
        flags
    }
}

/// A mini-game that writes every step it simulates into a log shared by all its clones.
#[derive(Clone, Debug)]
pub struct Logged<G> {
    pub game: G,
    log: Rc<RefCell<StepLog>>,
}

impl<G: MiniGame> Logged<G> {
    pub fn new(game: G) -> (Self, Rc<RefCell<StepLog>>) {
        let log = Rc::new(RefCell::new(StepLog::default()));
        let logged = Logged {
            game,
            log: Rc::clone(&log),
        };
        (logged, log)
    }

    /// The log shared by this game and its clones.
    pub fn log(&self) -> std::cell::Ref<'_, StepLog> {
        self.log.borrow()
    }
}

// Every method of the contract is forwarded: a forgotten one with a default value would answer
// that default without an error.
#[deny(clippy::missing_trait_methods)]
impl<G: MiniGame + 'static> MiniGame for Logged<G> {
    fn advance(&mut self, inputs: &[StepInput]) {
        self.game.advance(inputs);
        let index = self.game.step() as usize - 1;
        let sum = self.game.checksum();
        let mut log = self.log.borrow_mut();
        log.simulated += 1;
        let flags = log.probe.map_or(0, |probe| probe(&self.game));
        log.passes.push(Pass {
            step: self.game.step(),
            flags,
        });
        assert!(
            index <= log.last.len(),
            "step {} simulated before the one before",
            index + 1
        );
        if index == log.last.len() {
            log.first.push((inputs.to_vec(), sum));
            log.last.push((inputs.to_vec(), sum));
        } else {
            log.last[index] = (inputs.to_vec(), sum);
        }
    }

    fn step(&self) -> u32 {
        self.game.step()
    }

    fn checksum(&self) -> u64 {
        self.game.checksum()
    }

    fn ranking(&self) -> Vec<u8> {
        self.game.ranking()
    }

    fn bot_input(&self, slot: usize) -> StepInput {
        self.game.bot_input(slot)
    }

    fn is_active(&self, slot: usize) -> bool {
        self.game.is_active(slot)
    }
}

/// What a side lived, counted from the `Advance` of its calls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SideStats {
    /// Calls to `advance`.
    pub calls: usize,
    /// Calls that simulated a new step.
    pub new_steps: usize,
    /// Calls that loaded a saved state and replayed steps: the rollbacks.
    pub rollbacks: usize,
    /// Steps replayed, over every call.
    pub replayed: usize,
    /// Rollbacks without a new step. With 2 players, GGRS 0.13.0 practically never does one:
    /// a remote input received in order moves the confirmed frame by one, which reopens a full
    /// window in the same call (`advance_rollback_frame`). Counted, never required.
    pub replays_without_new_step: usize,
    /// Calls while synchronized that took no local input: the frame was blocked and its input
    /// already taken.
    pub inputs_refused: usize,
    /// Calls while synchronized without a new step: the prediction window was full.
    pub blocked: usize,
}

/// What a side does during a tour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Behaviour {
    /// `advance` with its next input.
    Play,
    /// `poll` only: the machine answers the network but its game waits.
    Poll,
    /// Nothing at all: the machine is frozen.
    Idle,
}

pub struct Side<G: MiniGame + 'static> {
    pub session: DuelSession<Logged<G>>,
    pub log: Rc<RefCell<StepLog>>,
    /// Drawn inputs `advance` said taken so far.
    pub cursor: usize,
    /// Inputs `advance` said taken, in order: traps included, if it ever said one taken.
    pub taken: Vec<StepInput>,
    /// Step at which a call already ran while synchronized: its frame has been served.
    pub served: Option<u32>,
    /// Traps given: calls on a frame already served.
    pub traps: usize,
    /// Every step `take_confirmed` gave, in order: `confirmed[i]` is step `i + 1`.
    pub confirmed: Vec<ConfirmedStep>,
    pub stats: SideStats,
}

/// An input that is never the next drawn one: every button pressed and held, other directions.
pub fn trap(input: StepInput) -> StepInput {
    let pressed = Button {
        pressed: true,
        held: true,
    };
    let horizontal = match input.direction.horizontal {
        Horizontal::Left => Horizontal::Right,
        Horizontal::None | Horizontal::Right => Horizontal::Left,
    };
    let vertical = match input.direction.vertical {
        Vertical::Up => Vertical::Down,
        Vertical::None | Vertical::Down => Vertical::Up,
    };
    StepInput {
        direction: Direction {
            horizontal,
            vertical,
        },
        jump: pressed,
        action: pressed,
        defense: pressed,
        parry: pressed,
    }
}

impl<G: MiniGame + 'static> Side<G> {
    pub fn step(&self) -> u32 {
        self.session.game().step()
    }

    /// Takes the confirmed steps and checks they follow the ones taken before. Returns how many
    /// came.
    pub fn take_confirmed(&mut self, slot: usize) -> usize {
        let steps = self.session.take_confirmed();
        for step in &steps {
            assert_eq!(
                step.step as usize,
                self.confirmed.len() + 1,
                "side {slot}: confirmed steps out of order"
            );
            self.confirmed.push(step.clone());
        }
        steps.len()
    }

    /// One call to `advance` of the side of `slot`, whose next drawn input is `next` (a trap
    /// when its frame was already served), with the checks of criteria 33 and 34 (module doc).
    /// Shared by the duel and by the group (`common/group.rs`).
    pub fn play(&mut self, slot: usize, next: StepInput) -> Advance {
        let side = self;
        let running = in_game(side.session.status());
        let step = side.step();
        let served = side.served == Some(step);
        let input = if served { trap(next) } else { next };
        side.traps += usize::from(served);
        let advance = side
            .session
            .advance(input)
            .unwrap_or_else(|error| panic!("side {slot}, step {step}: {error}"));
        let stats = &mut side.stats;
        stats.calls += 1;
        stats.new_steps += usize::from(advance.new_step);
        stats.replayed += advance.replayed;
        if advance.replayed > 0 {
            stats.rollbacks += 1;
            stats.replays_without_new_step += usize::from(!advance.new_step);
        }
        if in_game(side.session.status()) {
            // GGRS has registered an input for the frame of `step` during this call.
            side.served = Some(step);
            if running {
                stats.inputs_refused += usize::from(!advance.input_taken);
                stats.blocked += usize::from(!advance.new_step);
            }
        }
        if advance.input_taken {
            side.taken.push(input);
            side.cursor += 1;
        }
        // Critère 34 : les pas confirmés suivent les précédents, et l'image confirmée retenue
        // est celle de GGRS décalée d'un pas (doc du module).
        side.take_confirmed(slot);
        let step = side.step() as usize;
        let confirmed = side.confirmed.len();
        assert!(
            confirmed <= step,
            "side {slot}: {confirmed} steps confirmed of {step}"
        );
        if running && in_game(side.session.status()) {
            let before_any_input = confirmed == 0 && step <= MAX_PREDICTION;
            assert!(
                confirmed + MAX_PREDICTION > step || before_any_input,
                "side {slot}: {confirmed} steps confirmed at step {step}"
            );
            if !advance.new_step {
                assert!(
                    confirmed + MAX_PREDICTION == step + 1
                        || (before_any_input && step == MAX_PREDICTION),
                    "side {slot}, window full: {confirmed} steps confirmed at step {step}"
                );
            }
        }
        // Critère 33 : une entrée prise par image, la première ; l'image courante a pris la
        // sienne ou non, d'où au plus une entrée d'avance sur les pas simulés.
        let step = side.step() as usize;
        assert!(
            side.cursor == step || side.cursor == step + 1,
            "side {slot}: {} inputs taken for {step} steps",
            side.cursor
        );
        advance
    }
}

/// What links the two sessions, as the driver sees it.
pub trait Network {
    /// Ends a tour.
    fn next_tour(&self);
    /// Messages known to be on their way; 0 when the transport cannot tell.
    fn in_flight(&self) -> usize;
}

impl Network for MemoryLink {
    fn next_tour(&self) {
        MemoryLink::next_tour(self);
    }

    fn in_flight(&self) -> usize {
        MemoryLink::in_flight(self)
    }
}

/// The replay of `steps`, `(inputs, checksum)` of steps 1, 2… in order, for the game `setup`
/// with 2 players and the seed `seed`.
pub fn record<'a>(
    setup: GameSetup,
    seed: u64,
    steps: impl IntoIterator<Item = (&'a [StepInput], u64)>,
) -> Replay {
    record_players(setup, 2, seed, steps)
}

/// `record` for `players` players.
pub fn record_players<'a>(
    setup: GameSetup,
    players: u8,
    seed: u64,
    steps: impl IntoIterator<Item = (&'a [StepInput], u64)>,
) -> Replay {
    let header = Header {
        game: setup,
        players,
        seed,
        checkpoint_interval: DEFAULT_CHECKPOINT_INTERVAL,
    };
    let mut recorder = Recorder::new(header).unwrap();
    for (index, (inputs, sum)) in steps.into_iter().enumerate() {
        let step = u32::try_from(index + 1).unwrap();
        recorder.record(step, inputs, sum).unwrap();
    }
    recorder.finish()
}

/// Two sessions of the same game, slot 0 and slot 1, linked in memory unless `N` says
/// otherwise.
pub struct Duel<G: MiniGame + 'static, N: Network = MemoryLink> {
    pub link: N,
    pub sides: [Side<G>; 2],
    /// `inputs[i][slot]`: drawn input number `i` of `slot`, as `drawn_inputs` gives them.
    pub inputs: Vec<Vec<StepInput>>,
    /// Longest lead of one side over the other, in steps, after a call.
    pub max_lead: u32,
}

impl<G: MiniGame + 'static> Duel<G, MemoryLink> {
    /// Two sessions over two copies of `game` (2 players, never advanced), with the settings of
    /// ADR 0010, linked by a memory link of `settings` drawn from `seed`.
    pub fn new(game: G, inputs: Vec<Vec<StepInput>>, settings: LinkSettings, seed: u64) -> Self {
        Self::with_settings(game, inputs, settings, seed, DuelSettings::default())
    }

    /// `new`, with the session settings `duel`: short delays for the tests of interruption and
    /// disconnection.
    pub fn with_settings(
        game: G,
        inputs: Vec<Vec<StepInput>>,
        settings: LinkSettings,
        seed: u64,
        duel: DuelSettings,
    ) -> Self {
        let (link, socket_0, socket_1) = MemoryLink::new(IDS, settings, seed);
        Self::from_sockets(game, inputs, link, [socket_0, socket_1], duel)
    }
}

/// Identifiers of the two machines: side `i` is `IDS[i]`, and its socket sends to the other.
pub const IDS: [PeerId; 2] = [PeerId(0), PeerId(1)];

impl<G: MiniGame + 'static, N: Network> Duel<G, N> {
    /// Two sessions over two copies of `game` (2 players, never advanced), with the session
    /// settings `duel`, side `i` on `sockets[i]`, which reaches the other side as `IDS[1 - i]`.
    pub fn from_sockets<S: NonBlockingSocket<PeerId> + 'static>(
        game: G,
        inputs: Vec<Vec<StepInput>>,
        link: N,
        sockets: [S; 2],
        duel: DuelSettings,
    ) -> Self {
        let ids = IDS;
        let side = |slot: usize, socket| {
            let (logged, log) = Logged::new(game.clone());
            let session =
                DuelSession::new(logged, 2, slot, &[(1 - slot, ids[1 - slot])], socket, duel)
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
        };
        let [socket_0, socket_1] = sockets;
        let sides = [side(0, socket_0), side(1, socket_1)];
        Duel {
            link,
            sides,
            inputs,
            max_lead: 0,
        }
    }

    /// One tour. Returns whether a side simulated a new step.
    pub fn tour(&mut self, behaviours: [Behaviour; 2]) -> bool {
        let mut progress = false;
        for slot in 0..2 {
            match behaviours[slot] {
                Behaviour::Idle => {}
                Behaviour::Poll => {
                    let side = &mut self.sides[slot];
                    side.session.poll();
                    assert_eq!(
                        side.take_confirmed(slot),
                        0,
                        "side {slot}: steps confirmed by a poll"
                    );
                }
                Behaviour::Play => {
                    let advance = self.play(slot);
                    progress |= advance.new_step;
                }
            }
        }
        self.link.next_tour();
        progress
    }

    fn play(&mut self, slot: usize) -> Advance {
        let side = &mut self.sides[slot];
        let next = self
            .inputs
            .get(side.cursor)
            .unwrap_or_else(|| panic!("side {slot} has used all {} inputs", self.inputs.len()))
            [slot];
        let advance = side.play(slot, next);
        let steps = [self.sides[0].step(), self.sides[1].step()];
        self.max_lead = self.max_lead.max(steps[0].abs_diff(steps[1]));
        advance
    }

    /// Tours with both sides playing until both are synchronized. Returns the number of tours.
    pub fn synchronize(&mut self, max_tours: usize) -> usize {
        for tours in 0..max_tours {
            if self.sides.iter().all(|side| in_game(side.session.status())) {
                return tours;
            }
            self.tour([Behaviour::Play; 2]);
        }
        panic!("not synchronized after {max_tours} tours");
    }

    /// Tours until both sides have simulated `target` steps. `behaviours(tour)` says what each
    /// side does at tour `tour` (counted from this call); a side that reached `target` only
    /// polls. When a tour simulates nothing and nothing is on its way, GGRS waits for its
    /// resend timer (200 ms of real time): the loop then sleeps 1 ms per tour. Panics after
    /// `deadline` of real time.
    pub fn play_until(
        &mut self,
        target: u32,
        deadline: Duration,
        mut behaviours: impl FnMut(usize) -> [Behaviour; 2],
    ) {
        let start = Instant::now();
        let mut tour = 0;
        while self.sides.iter().any(|side| side.step() < target) {
            let mut wanted = behaviours(tour);
            for (slot, behaviour) in wanted.iter_mut().enumerate() {
                if self.sides[slot].step() >= target && *behaviour == Behaviour::Play {
                    *behaviour = Behaviour::Poll;
                }
            }
            let progress = self.tour(wanted);
            if !progress && self.link.in_flight() == 0 {
                std::thread::sleep(Duration::from_millis(1));
            }
            assert!(
                start.elapsed() < deadline,
                "steps {} and {} after {tour} tours and {:?}",
                self.sides[0].step(),
                self.sides[1].step(),
                start.elapsed()
            );
            tour += 1;
        }
    }

    /// Steps whose checksum at the first pass differs from `truth` (the checksum at the
    /// confirmed pass), among the first `truth.len()` steps of side `slot`.
    pub fn divergent_steps(&self, slot: usize, truth: &[u64]) -> usize {
        let log = self.sides[slot].log.borrow();
        log.first
            .iter()
            .zip(truth)
            .filter(|((_, first), truth)| first != *truth)
            .count()
    }

    /// Critère 32 : on the first `expected.len()` steps, both sides received `expected` and
    /// have the checksums `sums` of a game played straight through with them. Each side must
    /// have simulated enough steps beyond for those to be confirmed (module doc).
    ///
    /// Critère 34 : the steps `take_confirmed` gave each side cover those steps at least, and
    /// are, inputs and checksum, the steps of its log as last simulated.
    pub fn assert_confirmed_steps(&self, expected: &[Vec<StepInput>], sums: &[u64], context: &str) {
        assert_eq!(expected.len(), sums.len());
        for (slot, side) in self.sides.iter().enumerate() {
            let log = side.log.borrow();
            let confirmed = (side.step() as usize + 1).saturating_sub(sb_net::MAX_PREDICTION);
            assert!(
                confirmed >= expected.len(),
                "{context}: side {slot} has {confirmed} confirmed steps, {} checked",
                expected.len()
            );
            for (index, ((inputs, sum), (want_inputs, want_sum))) in
                log.last.iter().zip(expected.iter().zip(sums)).enumerate()
            {
                assert_eq!(
                    inputs,
                    want_inputs,
                    "{context}: side {slot}, inputs of step {}",
                    index + 1
                );
                assert_eq!(
                    sum,
                    want_sum,
                    "{context}: side {slot}, sum of step {}",
                    index + 1
                );
            }
            // Ce que `advance` a dit pris : les entrées tirées, jamais un piège, et exactement ce
            // que le jeu a reçu pour l'emplacement de ce bout.
            let taken = side.taken.len();
            assert!(
                side.taken[..]
                    .iter()
                    .eq(self.inputs[..taken].iter().map(|inputs| &inputs[slot])),
                "{context}: side {slot} was told a trap was taken"
            );
            let received = log.last.iter().skip(INPUT_DELAY).map(|(i, _)| &i[slot]);
            let checked = taken.min(log.last.len() - INPUT_DELAY);
            assert!(
                received.take(checked).eq(side.taken[..checked].iter()),
                "{context}: side {slot}, the game did not receive the inputs said taken"
            );
            let step = side.step() as usize;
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
            for (taken, (inputs, sum)) in side.confirmed.iter().zip(log.last.iter()) {
                assert_eq!(
                    (&taken.inputs, taken.checksum),
                    (inputs, *sum),
                    "{context}: side {slot}, step {} taken",
                    taken.step
                );
            }
        }
        let logs = [self.sides[0].log.borrow(), self.sides[1].log.borrow()];
        assert_eq!(
            logs[0].last[..expected.len()],
            logs[1].last[..expected.len()],
            "{context}: both sides"
        );
    }

    /// Critère 34, after a combination played with the game `setup` and the seed `seed`: the
    /// steps `take_confirmed` gave both sides, at least `checked` in common, against each other
    /// and against `truth`, the inputs and checksums of a game played straight through, over
    /// every step a side simulated. Recorded by `sb_replay` up to the same step, they give two
    /// equal files, which play back identically. If `mispredicted`, the first pass of each side,
    /// recorded up to the same step, does not play back identically.
    pub fn assert_confirmed_replays(
        &self,
        setup: GameSetup,
        seed: u64,
        truth: (&[Vec<StepInput>], &[u64]),
        checked: usize,
        mispredicted: bool,
        context: &str,
    ) {
        let (expected, sums) = truth;
        let confirmed = [&self.sides[0].confirmed, &self.sides[1].confirmed];
        let common = confirmed[0].len().min(confirmed[1].len());
        assert!(common >= checked, "{context}: {common} steps in common");
        for (slot, steps) in confirmed.iter().enumerate() {
            for (index, step) in steps.iter().enumerate() {
                assert_eq!(step.step as usize, index + 1, "{context}: side {slot}");
                assert_eq!(
                    (&step.inputs, step.checksum),
                    (&expected[index], sums[index]),
                    "{context}: side {slot}, step {} against the game played straight through",
                    step.step
                );
            }
        }
        assert_eq!(confirmed[0][..common], confirmed[1][..common], "{context}");

        // Recorded up to the same step: two equal files, which play back identically.
        let files = confirmed.map(|steps| {
            record(
                setup,
                seed,
                steps[..common]
                    .iter()
                    .map(|step| (step.inputs.as_slice(), step.checksum)),
            )
            .to_bytes()
        });
        assert!(files[0] == files[1], "{context}: the two files differ");
        let replay = Replay::from_bytes(&files[0]).unwrap();
        assert_eq!(replay.step_count() as usize, common, "{context}");
        assert_eq!(play_back(&replay), Ok(Verdict::Identical), "{context}");

        // Contre-preuve : le premier passage du même match, enregistré jusqu'au même pas, ne se
        // rejoue pas à l'identique. Ses entrées sont en partie des prédictions, et ses sommes
        // celles des états prédits du moment.
        if mispredicted {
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
                let replay = record(
                    setup,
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
    }
}

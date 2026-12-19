//! Expérience de la tâche 6 de la spec 006 (ADR 0014, « À prouver à la tâche 6 ») : quand un
//! joueur sur 8 (ou sur 3) est coupé en pleine partie de bac à sable, les autres restent-ils
//! d'accord ? Résultat et conclusion : `docs/specs/006-experience-deconnexion.md`.
//!
//! **Expérimental.** `Session` finit sur la première déconnexion (ADR 0010) : pour voir ce que
//! font les survivants ensuite, ce fichier conduit directement les sessions P2P de GGRS 0.13.0,
//! avec les réglages de `Session` (2 images de délai, 8 de prédiction, sommes comparées toutes
//! les 10 images) et ses requêtes (`apply_requests_observed`), sans rien arrêter : ni
//! déconnexion, ni désynchronisation, ni pas confirmé rejoué. `session.rs` ne change pas. Ce que
//! `Session` aurait fait est relevé à part (`Machine::replayed_confirmed`, `Machine::unread`).
//!
//! Conduite : comme `common/group.rs`, un tour appelle chaque machine dans l'ordre des
//! emplacements, puis `MemoryMesh::next_tour`. L'entrée donnée à l'image `f` est l'entrée tirée
//! `f` de l'emplacement : GGRS ne prend que la première par image. Un tour sans pas nouveau dort
//! 1 ms, pour que l'horloge réelle de GGRS (délai de déconnexion) avance. Chaque machine, même
//! coupée, continue d'être appelée : c'est le point de vue du joueur coupé (scénario e).
//!
//! Ce qui suit l'horloge réelle : le moment où GGRS déclare la déconnexion (silence de
//! `DISCONNECT_TIMEOUT`), donc le nombre de tours et quel survivant la lit par l'événement ou par
//! un pair. Ce qui n'en dépend pas, sans perte ni gigue : le dernier pas reçu du joueur coupé par
//! chaque survivant, fixé au tour de la coupure, et donc l'accord ou le désaccord des survivants.
//! Les tests n'affirment que cela ; les mesures de temps sont imprimées
//! (`cargo test -p sb_net --test disconnect_experiment -- --nocapture`).

mod common;

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use common::drawn_inputs;
use common::group::GROUP_IDS;
use ggrs::{
    DesyncDetection, GgrsError, GgrsEvent, GgrsRequest, InputStatus, P2PSession, PlayerType,
    SessionBuilder,
};
use sb_net::transport::memory::LinkSettings;
use sb_net::transport::mesh::MemoryMesh;
use sb_net::{
    DESYNC_INTERVAL, FPS, INPUT_DELAY, MAX_PREDICTION, NetInput, PeerId, SbConfig, Session,
    SessionSettings, SessionStatus, apply_requests_observed,
};
use sb_sim::{ArenaId, MiniGame, Sandbox, StepInput};

const GAME_SEED: u64 = 0x5eed_0006;
const INPUT_SEED: u64 = 0x0006_0006;

/// Silence after which GGRS declares a peer disconnected. Short, so that the experiment lasts a
/// few seconds, and well above the 200 ms of the keep-alive messages of a blocked game.
const DISCONNECT_TIMEOUT: Duration = Duration::from_millis(1000);
const NOTIFY_DELAY: Duration = Duration::from_millis(500);

/// Step of the reference machine at which the first cut happens.
const CUT_STEP: u32 = 240;
/// Steps every machine simulates in all.
const TARGET_STEP: u32 = 900;
/// Real time after which an experiment is declared stuck.
const DEADLINE: Duration = Duration::from_secs(60);

/// One step as last simulated by a machine.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Record {
    inputs: Vec<StepInput>,
    statuses: Vec<InputStatus>,
    checksum: u64,
}

/// When a machine learnt that a slot was disconnected, counted from the first cut.
#[derive(Clone, Copy, Debug)]
struct Known {
    tours: u64,
    elapsed: Duration,
    /// By the `Disconnected` event of GGRS (`true`), or only by the empty input of a request
    /// (`false`: the disconnection came from a peer, `update_player_disconnects`).
    by_event: bool,
}

struct Machine {
    slot: usize,
    session: P2PSession<SbConfig<Sandbox>>,
    game: Sandbox,
    /// `history[s - 1]`: step `s`, as last simulated.
    history: Vec<Record>,
    /// Last confirmed step, as `Session` reads it: confirmed frame + 1 right after the requests.
    confirmed: u32,
    /// Steps simulated again although already confirmed: `Session` would have stopped on
    /// `ConfirmedStepReplayed` at the first one.
    replayed_confirmed: Vec<u32>,
    /// A request gave the empty input of a slot before its `Disconnected` event was read:
    /// `Session` would have stopped on `UnreadDisconnection`.
    unread: bool,
    known: Vec<Option<Known>>,
    /// Frames of the `DesyncDetected` events, with the slot of the peer that disagrees.
    desyncs: Vec<(i32, usize)>,
    /// Slots signalled interrupted by GGRS.
    interrupted: Vec<usize>,
    /// GGRS panicked in this machine (message): it is no longer called.
    crashed: Option<String>,
}

/// How a cut is made.
#[derive(Clone, Copy, Debug)]
enum Cut {
    /// The whole end of this slot: nothing leaves it, nothing reaches it.
    End(usize),
    /// Both links between two slots only; the others still see both.
    Pair(usize, usize),
}

#[derive(Clone, Debug)]
struct Scenario {
    name: &'static str,
    players: usize,
    /// Links of the mesh.
    link: LinkSettings,
    /// Fixed delay of the link from `from` to `to`, when the links differ: `delays(from, to)`.
    delays: Option<fn(usize, usize) -> u32>,
    /// Loss on every send of the cut ends during the `tours` tours before their cut.
    loss_before: Option<(u8, u32)>,
    /// Cuts, each at a step of the reference machine (slot 0).
    cuts: Vec<(u32, Cut)>,
    mesh_seed: u64,
}

impl Scenario {
    fn cut_slots(&self) -> Vec<usize> {
        let mut slots: Vec<usize> = self
            .cuts
            .iter()
            .filter_map(|&(_, cut)| match cut {
                Cut::End(slot) => Some(slot),
                Cut::Pair(..) => None,
            })
            .collect();
        slots.sort_unstable();
        slots
    }

    fn survivors(&self) -> Vec<usize> {
        let cut = self.cut_slots();
        (0..self.players).filter(|s| !cut.contains(s)).collect()
    }
}

/// `(cut slot, first step played with its empty input)`.
type EmptyFrom = (usize, Option<u32>);

/// What a scenario gave.
#[derive(Debug)]
struct Outcome {
    /// For each survivor, for each cut slot: first step played with its empty input
    /// (`InputStatus::Disconnected`), in the final history. `None`: never.
    empty_from: Vec<(usize, Vec<EmptyFrom>)>,
    /// For each machine not cut, crashed or not, for each cut slot (in order): last step
    /// played with its received input (`InputStatus::Confirmed`), i.e. one past the last frame
    /// of its inputs this machine received.
    last_received: Vec<(usize, Vec<u32>)>,
    /// Survivors grouped by identical histories over the steps all of them confirmed.
    classes: Vec<Vec<usize>>,
    /// Steps confirmed by every survivor.
    common: u32,
    /// First step at which two survivors differ, over `common`.
    first_divergence: Option<u32>,
    /// Survivors that got a `DesyncDetected` event, with the first frame.
    desynced: Vec<(usize, i32)>,
    /// Survivors on which `Session` would have stopped on `ConfirmedStepReplayed`.
    replayed_confirmed: Vec<usize>,
    /// Survivors on which `Session` would have stopped on `UnreadDisconnection`.
    // Affiché seulement (`Debug`) : sa valeur dépend de l'horloge réelle, voir `assert_agreement`.
    #[allow(dead_code)]
    unread: Vec<usize>,
    /// Machines in which GGRS panicked, with its message: neither survivors nor compared.
    crashed: Vec<(usize, String)>,
    /// For each machine, the slots it considers disconnected at the end.
    disconnected: Vec<Vec<usize>>,
}

struct Experiment {
    scenario: Scenario,
    mesh: MemoryMesh,
    machines: Vec<Machine>,
    inputs: Vec<Vec<StepInput>>,
    /// Tours since the first cut, and its instant.
    cut_tours: u64,
    cut_at: Option<Instant>,
}

fn new_machine(
    slot: usize,
    players: usize,
    socket: sb_net::transport::mesh::MeshSocket,
) -> Machine {
    let mut builder = SessionBuilder::<SbConfig<Sandbox>>::new()
        .with_num_players(players)
        .unwrap()
        .with_input_delay(INPUT_DELAY)
        .with_max_prediction_window(MAX_PREDICTION)
        .with_disconnect_timeout(DISCONNECT_TIMEOUT)
        .with_disconnect_notify_delay(NOTIFY_DELAY)
        .with_desync_detection_mode(DesyncDetection::On {
            interval: DESYNC_INTERVAL,
        })
        .with_fps(FPS)
        .unwrap()
        .add_player(PlayerType::Local, slot)
        .unwrap();
    for (other, &id) in GROUP_IDS[..players].iter().enumerate() {
        if other != slot {
            builder = builder.add_player(PlayerType::Remote(id), other).unwrap();
        }
    }
    Machine {
        slot,
        session: builder.start_p2p_session(socket).unwrap(),
        game: Sandbox::new(players, GAME_SEED, ArenaId::TestArena),
        history: Vec::new(),
        confirmed: 0,
        replayed_confirmed: Vec::new(),
        unread: false,
        known: vec![None; players],
        desyncs: Vec::new(),
        interrupted: Vec::new(),
        crashed: None,
    }
}

fn panic_message(panic: &Box<dyn Any + Send>) -> String {
    panic
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| panic.downcast_ref::<&str>().map(|text| (*text).to_owned()))
        .unwrap_or_default()
}

fn slot_of(id: PeerId) -> usize {
    GROUP_IDS.iter().position(|&known| known == id).unwrap()
}

impl Experiment {
    fn new(scenario: Scenario) -> Self {
        let players = scenario.players;
        let ids = &GROUP_IDS[..players];
        let (mesh, sockets) = MemoryMesh::new(ids, scenario.link, scenario.mesh_seed).unwrap();
        if let Some(delays) = scenario.delays {
            for from in 0..players {
                for to in (0..players).filter(|&to| to != from) {
                    let settings = LinkSettings {
                        delay_tours: delays(from, to),
                        ..scenario.link
                    };
                    mesh.set_link_settings(ids[from], ids[to], Some(settings))
                        .unwrap();
                }
            }
        }
        let machines = sockets
            .into_iter()
            .enumerate()
            .map(|(slot, socket)| new_machine(slot, players, socket))
            .collect();
        Experiment {
            inputs: drawn_inputs(INPUT_SEED, players, TARGET_STEP as usize + 64),
            scenario,
            mesh,
            machines,
            cut_tours: 0,
            cut_at: None,
        }
    }

    /// Reads the events of machine `index` after a passage through the network.
    fn read_events(&mut self, index: usize) {
        let (cut_tours, elapsed) = (
            self.cut_tours,
            self.cut_at.map_or(Duration::ZERO, |at| at.elapsed()),
        );
        let machine = &mut self.machines[index];
        let events: Vec<_> = machine.session.events().collect();
        for event in events {
            match event {
                GgrsEvent::Disconnected { addr } => {
                    machine.known[slot_of(addr)].get_or_insert(Known {
                        tours: cut_tours,
                        elapsed,
                        by_event: true,
                    });
                }
                GgrsEvent::DesyncDetected { frame, addr, .. } => {
                    machine.desyncs.push((frame, slot_of(addr)));
                }
                GgrsEvent::NetworkInterrupted { addr, .. } => {
                    machine.interrupted.push(slot_of(addr));
                }
                _ => {}
            }
        }
    }

    /// One call of machine `index`: `advance` below the target, `poll` beyond. Returns whether a
    /// new step was simulated.
    fn call(&mut self, index: usize) -> bool {
        let machine = &mut self.machines[index];
        if machine.crashed.is_some() {
            return false;
        }
        if machine.game.step() >= TARGET_STEP {
            let polled = catch_unwind(AssertUnwindSafe(|| machine.session.poll_remote_clients()));
            if let Err(panic) = polled {
                machine.crashed = Some(panic_message(&panic));
                return false;
            }
            self.read_events(index);
            return false;
        }
        let frame = machine.session.current_frame();
        let input = self.inputs[usize::try_from(frame).unwrap()][machine.slot];
        machine
            .session
            .add_local_input(machine.slot, NetInput::from(input))
            .unwrap();
        let result = match catch_unwind(AssertUnwindSafe(|| machine.session.advance_frame())) {
            Ok(result) => result,
            Err(panic) => {
                machine.crashed = Some(panic_message(&panic));
                return false;
            }
        };
        self.read_events(index);
        let (cut_tours, elapsed) = (
            self.cut_tours,
            self.cut_at.map_or(Duration::ZERO, |at| at.elapsed()),
        );
        let machine = &mut self.machines[index];
        let requests = match result {
            Ok(requests) => requests,
            Err(GgrsError::NotSynchronized) => return false,
            Err(error) => panic!("slot {}: {error}", machine.slot),
        };
        let statuses: Vec<Vec<InputStatus>> = requests
            .iter()
            .filter_map(|request| match request {
                GgrsRequest::AdvanceFrame { inputs } => {
                    Some(inputs.iter().map(|&(_, status)| status).collect())
                }
                _ => None,
            })
            .collect();
        for status in &statuses {
            for (slot, &status) in status.iter().enumerate() {
                if status == InputStatus::Disconnected {
                    if machine.known[slot].is_none() {
                        machine.unread = true;
                    }
                    machine.known[slot].get_or_insert(Known {
                        tours: cut_tours,
                        elapsed,
                        by_event: false,
                    });
                }
            }
        }
        let players = self.scenario.players;
        let before = machine.game.step();
        let confirmed = machine.confirmed;
        let mut steps = Vec::new();
        apply_requests_observed(
            &mut machine.game,
            players,
            requests,
            |step, inputs, checksum| steps.push((step, inputs.to_vec(), checksum)),
        )
        .unwrap();
        for ((step, inputs, checksum), statuses) in steps.into_iter().zip(statuses) {
            if step <= confirmed {
                machine.replayed_confirmed.push(step);
            }
            machine.history.truncate(step as usize - 1);
            machine.history.push(Record {
                inputs,
                statuses,
                checksum,
            });
        }
        let through = u32::try_from(machine.session.confirmed_frame() + 1).unwrap_or(0);
        machine.confirmed = machine.confirmed.max(through.min(machine.game.step()));
        machine.game.step() > before
    }

    fn tour(&mut self) -> bool {
        let mut progress = false;
        for index in 0..self.machines.len() {
            progress |= self.call(index);
        }
        self.mesh.next_tour();
        if self.cut_at.is_some() {
            self.cut_tours += 1;
        }
        progress
    }

    fn reference_step(&self) -> u32 {
        self.machines[0].game.step()
    }

    fn apply(&mut self, cut: Cut) {
        let ids = &GROUP_IDS[..self.scenario.players];
        match cut {
            Cut::End(slot) => self.mesh.set_end_cut(ids[slot], true).unwrap(),
            Cut::Pair(a, b) => self.mesh.set_pair_cut(ids[a], ids[b], true).unwrap(),
        }
        self.cut_at.get_or_insert_with(Instant::now);
    }

    /// Synchronizes, plays to the cuts, makes them, and plays on until every machine has
    /// simulated `TARGET_STEP` steps.
    fn run(mut self) -> (Outcome, Vec<Machine>) {
        let started = Instant::now();
        let ids = GROUP_IDS[..self.scenario.players].to_vec();
        let mut cuts = self.scenario.cuts.clone();
        cuts.sort_by_key(|&(step, _)| step);
        let mut loss_set = false;
        while self
            .machines
            .iter()
            .any(|machine| machine.crashed.is_none() && machine.game.step() < TARGET_STEP)
        {
            let step = self.reference_step();
            if let (Some((loss, tours)), false) = (self.scenario.loss_before, loss_set) {
                let first = cuts[0].0;
                if step + tours >= first {
                    loss_set = true;
                    for slot in self.scenario.cut_slots() {
                        for to in (0..ids.len()).filter(|&to| to != slot) {
                            let settings = self.mesh.link_settings(ids[slot], ids[to]).unwrap();
                            let lossy = LinkSettings {
                                loss_percent: loss,
                                ..settings
                            };
                            self.mesh
                                .set_link_settings(ids[slot], ids[to], Some(lossy))
                                .unwrap();
                        }
                    }
                }
            }
            while let Some(&(at, cut)) = cuts.first() {
                if step < at {
                    break;
                }
                cuts.remove(0);
                self.apply(cut);
            }
            let progress = self.tour();
            if !progress {
                std::thread::sleep(Duration::from_millis(1));
            }
            assert!(
                started.elapsed() < DEADLINE,
                "{}: steps {:?} after {:?}",
                self.scenario.name,
                self.machines
                    .iter()
                    .map(|m| m.game.step())
                    .collect::<Vec<_>>(),
                started.elapsed()
            );
        }
        let outcome = self.outcome();
        (outcome, self.machines)
    }

    fn outcome(&self) -> Outcome {
        let cut = self.scenario.cut_slots();
        let crashed: Vec<(usize, String)> = self
            .machines
            .iter()
            .filter_map(|m| Some((m.slot, m.crashed.clone()?)))
            .collect();
        let survivors: Vec<usize> = self
            .scenario
            .survivors()
            .into_iter()
            .filter(|&s| self.machines[s].crashed.is_none())
            .collect();
        let empty_from = survivors
            .iter()
            .map(|&s| {
                let history = &self.machines[s].history;
                let firsts = cut
                    .iter()
                    .map(|&c| {
                        let first = history
                            .iter()
                            .position(|record| record.statuses[c] == InputStatus::Disconnected);
                        (c, first.map(|index| index as u32 + 1))
                    })
                    .collect();
                (s, firsts)
            })
            .collect();
        let common = survivors
            .iter()
            .map(|&s| self.machines[s].confirmed)
            .min()
            .unwrap_or(0);
        let span = common as usize;
        // Ce que le jeu a reçu et calculé : les statuts des entrées (prédite, confirmée)
        // dépendent de la machine, pas le jeu.
        let played = |s: usize| -> Vec<(&[StepInput], u64)> {
            self.machines[s].history[..span]
                .iter()
                .map(|record| (record.inputs.as_slice(), record.checksum))
                .collect()
        };
        let mut classes: Vec<Vec<usize>> = Vec::new();
        for &s in &survivors {
            match classes
                .iter_mut()
                .find(|class| played(class[0]) == played(s))
            {
                Some(class) => class.push(s),
                None => classes.push(vec![s]),
            }
        }
        let first_divergence = survivors.first().and_then(|&first| {
            let reference = played(first);
            (0..span)
                .find(|&index| {
                    survivors
                        .iter()
                        .any(|&s| played(s)[index] != reference[index])
                })
                .map(|index| index as u32 + 1)
        });
        let pick = |f: &dyn Fn(&Machine) -> bool| -> Vec<usize> {
            survivors
                .iter()
                .copied()
                .filter(|&s| f(&self.machines[s]))
                .collect()
        };
        let last_received = self
            .scenario
            .survivors()
            .into_iter()
            .map(|s| {
                let history = &self.machines[s].history;
                let lasts = cut
                    .iter()
                    .map(|&c| {
                        history
                            .iter()
                            .rposition(|record| record.statuses[c] == InputStatus::Confirmed)
                            .map_or(0, |index| index as u32 + 1)
                    })
                    .collect();
                (s, lasts)
            })
            .collect();
        Outcome {
            empty_from,
            last_received,
            classes,
            common,
            first_divergence,
            desynced: survivors
                .iter()
                .filter_map(|&s| {
                    let first = self.machines[s].desyncs.iter().map(|&(f, _)| f).min()?;
                    Some((s, first))
                })
                .collect(),
            replayed_confirmed: pick(&|m| !m.replayed_confirmed.is_empty()),
            unread: pick(&|m| m.unread),
            crashed,
            disconnected: self
                .machines
                .iter()
                .map(|m| {
                    (0..self.scenario.players)
                        .filter(|&s| m.known[s].is_some())
                        .collect()
                })
                .collect(),
        }
    }
}

/// Runs `scenario`, prints what each machine saw, and gives the outcome.
fn run(scenario: Scenario) -> Outcome {
    let name = scenario.name;
    let started = Instant::now();
    let (outcome, machines) = Experiment::new(scenario).run();
    println!("== {name} ({:?})", started.elapsed());
    for machine in &machines {
        let known: Vec<String> = machine
            .known
            .iter()
            .enumerate()
            .filter_map(|(slot, known)| {
                let known = known.as_ref()?;
                Some(format!(
                    "{slot}: {} tours, {} ms, {}",
                    known.tours,
                    known.elapsed.as_millis(),
                    if known.by_event { "event" } else { "peer" }
                ))
            })
            .collect();
        println!(
            "  slot {}: step {}, confirmed {}, disconnected [{}], desyncs {:?}, confirmed \
             replayed {:?}, unread {}, crashed {:?}",
            machine.slot,
            machine.game.step(),
            machine.confirmed,
            known.join("; "),
            machine.desyncs.iter().take(3).collect::<Vec<_>>(),
            machine
                .replayed_confirmed
                .iter()
                .take(3)
                .collect::<Vec<_>>(),
            machine.unread,
            machine.crashed,
        );
    }
    println!("  {outcome:?}");
    outcome
}

/// Links of the mesh: 2 tours of delay, no jitter, no loss.
const STEADY: LinkSettings = LinkSettings {
    delay_tours: 2,
    jitter_tours: 0,
    loss_percent: 0,
};

/// Different fixed delays from one directed link to another, 0 to 4 tours, as between real
/// machines.
fn uneven(from: usize, to: usize) -> u32 {
    u32::try_from((from * 3 + to * 7) % 5).unwrap()
}

/// The panic of GGRS 0.13.0 (`SyncLayer::load_frame`, an `assert!`, kept in release builds)
/// when a disconnection reported by a peer asks to replay from a frame older than the
/// prediction window.
const LOAD_PANIC: &str = "cannot load frame outside of prediction window";

fn scenario(name: &'static str, players: usize, cuts: Vec<(u32, Cut)>) -> Scenario {
    Scenario {
        name,
        players,
        link: STEADY,
        delays: None,
        loss_before: None,
        cuts,
        mesh_seed: 1,
    }
}

impl Outcome {
    fn crashed_slots(&self) -> Vec<usize> {
        self.crashed.iter().map(|&(slot, _)| slot).collect()
    }

    /// `(machine, last step received)` of the `index`-th cut slot, for every machine not cut.
    fn lasts(&self, index: usize) -> Vec<(usize, u32)> {
        self.last_received
            .iter()
            .map(|(slot, lasts)| (*slot, lasts[index]))
            .collect()
    }

    /// The survivors agree, without any incident.
    fn assert_agreement(&self, context: &str) {
        assert_eq!(self.crashed, Vec::new(), "{context}: no panic");
        assert_eq!(self.classes.len(), 1, "{context}: {:?}", self.classes);
        assert_eq!(self.first_divergence, None, "{context}");
        assert_eq!(self.desynced, Vec::new(), "{context}: no desync");
        assert_eq!(self.replayed_confirmed, Vec::new(), "{context}");
        // `unread` n'est pas affirmé : qui lit la déconnexion par l'événement et qui l'apprend
        // d'un pair dépend de l'horloge réelle (délai de GGRS atteint à quelques millisecondes
        // d'écart). Vu sur la CI Windows le 19 décembre 2026 : un survivant sur 7 l'a apprise
        // d'un pair, les 7 restant d'accord. La valeur reste affichée par `print`.
        assert!(
            self.common >= TARGET_STEP - MAX_PREDICTION as u32,
            "{context}: {}",
            self.common
        );
    }

    /// The rule seen in every run, for a single cut slot. `low` being the fewest steps of it any
    /// machine not cut received: if all received as many, they agree (`assert_agreement`);
    /// otherwise every machine that received 2 steps or more beyond `low` panics in GGRS when
    /// the disconnection reported by the one at `low` reaches it. One step beyond: it panics or
    /// computes another game, depending on the clock (whether it had already passed the cut by
    /// itself when the report came).
    fn assert_rule(&self, context: &str) {
        let lasts = self.lasts(0);
        let low = lasts.iter().map(|&(_, last)| last).min().unwrap();
        if lasts.iter().all(|&(_, last)| last == low) {
            self.assert_agreement(context);
            return;
        }
        let crashed = self.crashed_slots();
        for &(slot, last) in &lasts {
            if last >= low + 2 {
                assert!(
                    crashed.contains(&slot),
                    "{context}: slot {slot} received {last} steps, {low} for another, and did \
                     not panic"
                );
            }
        }
        // Un écart d'un seul pas panique ou non selon l'horloge : la panique n'est exigée que
        // s'il existe un écart d'au moins 2 pas (sinon le test serait intermittent).
        if lasts.iter().any(|&(_, last)| last >= low + 2) {
            assert!(!crashed.is_empty(), "{context}: {lasts:?}, no panic");
        }
        for (slot, message) in &self.crashed {
            assert!(
                message.contains(LOAD_PANIC),
                "{context}: slot {slot}: {message}"
            );
        }
        // Les survivants restants ne s'accordent pas toujours non plus : chacun voit ensuite les
        // machines arrêtées se taire, après un nombre d'entrées qui dépend du lien.
    }
}

// (a) et (e). Liens égaux, coupure nette d'un joueur : chaque survivant a reçu exactement
// autant d'entrées du joueur coupé (les messages en route sont perdus à la coupure, tous
// partis au même tour). Les 7 restants le déclarent déconnecté par l'événement de GGRS, au
// délai près, et calculent la même partie : entrée vide au même pas, mêmes sommes à chaque pas
// confirmé, aucune désynchronisation. Le joueur coupé, de son côté, voit les 7 autres se taire,
// les déclare tous déconnectés et finit la partie seul (rien ne s'y oppose dans GGRS).
#[test]
fn a_clean_cut_with_even_links_keeps_the_survivors_in_agreement() {
    for (players, cut) in [(8, 5), (3, 1)] {
        let context = format!("{players} players, even links, slot {cut} cut");
        let outcome = run(scenario(
            "a, even",
            players,
            vec![(CUT_STEP, Cut::End(cut))],
        ));
        outcome.assert_agreement(&context);
        let lasts = outcome.lasts(0);
        assert!(
            lasts.iter().all(|&(_, last)| last == lasts[0].1),
            "{context}"
        );
        for (slot, empty) in &outcome.empty_from {
            assert_eq!(
                empty,
                &vec![(cut, Some(lasts[0].1 + 1))],
                "{context}: slot {slot}"
            );
        }
        let others: Vec<usize> = (0..players).filter(|&s| s != cut).collect();
        for (slot, disconnected) in outcome.disconnected.iter().enumerate() {
            let expected = if slot == cut {
                others.clone()
            } else {
                vec![cut]
            };
            assert_eq!(disconnected, &expected, "{context}: slot {slot}");
        }
    }
}

// (d) Deux joueurs coupés à 3 pas d'écart, liens égaux. Écart connu, voir
// docs/specs/006-experience-deconnexion.md : en local les survivants s'accordent (5 lancements
// sur 5), mais la CI Windows les a vus se séparer en deux groupes sans panique ([0, 1, 6, 7] et
// [3, 4]). Le résultat dépend de l'horloge réelle de GGRS (l'instant où chaque machine déclare
// chaque déconnexion) : le test est donc ignoré plutôt qu'intermittent.
// À lancer à la main : cargo test -p sb_net --test disconnect_experiment -- --ignored
#[test]
#[ignore = "depends on the real clock of GGRS: agreement locally, two groups seen on Windows CI"]
fn two_clean_cuts_with_even_links_keep_the_survivors_in_agreement() {
    let outcome = run(scenario(
        "d, even",
        8,
        vec![(CUT_STEP, Cut::End(5)), (CUT_STEP + 3, Cut::End(2))],
    ));
    outcome.assert_agreement("two cuts");
    for index in 0..2 {
        let lasts = outcome.lasts(index);
        assert!(
            lasts.iter().all(|&(_, last)| last == lasts[0].1),
            "{lasts:?}"
        );
    }
}

// (a) Écart connu, voir docs/specs/006-experience-deconnexion.md. Liens de retards différents
// (0 à 4 tours, sans perte ni gigue), coupure nette : les survivants n'ont pas reçu autant
// d'entrées du joueur coupé. Celui qui en a reçu le moins le déclare déconnecté à son dernier
// pas reçu et le dit aux autres ; chez un survivant qui en a reçu 2 ou plus de plus, GGRS veut
// rejouer depuis ce pas, hors de la fenêtre de prédiction, et panique (`assert!` de
// `SyncLayer::load_frame`, aussi en release). Sans `catch_unwind`, c'est le processus du jeu
// qui s'arrête. Déterministe : le dernier pas reçu par chacun ne dépend que des retards.
#[test]
fn a_clean_cut_with_uneven_links_makes_ggrs_panic_in_survivors() {
    for (players, cut) in [(8, 5), (3, 1)] {
        let context = format!("{players} players, uneven links, slot {cut} cut");
        let outcome = run(Scenario {
            delays: Some(uneven),
            ..scenario("a, uneven", players, vec![(CUT_STEP, Cut::End(cut))])
        });
        let lasts = outcome.lasts(0);
        assert!(
            lasts.iter().any(|&(_, last)| last != lasts[0].1),
            "{context}: {lasts:?}"
        );
        outcome.assert_rule(&context);
    }
}

// (b) Pertes de 5 % puis 20 % sur les envois du joueur coupé pendant les 30 tours avant la
// coupure, liens égaux par ailleurs, plusieurs graines. Les pertes d'un lien dépendent de la
// suite de ses envois, dont une partie (maintien, rapports de qualité, relances) suit
// l'horloge réelle : les derniers pas reçus par chaque survivant ne sont pas les mêmes d'une
// exécution à l'autre. Le test n'affirme que la règle (`Outcome::assert_rule`), vraie dans tous
// les cas, et imprime combien d'essais ont fini en désaccord.
// Contredit une fois sur la CI Windows (perte 5 %, graine 2) : un survivant qui avait reçu
// 3 pas de plus que le moins servi n'a pas paniqué. La règle « écart d'au moins 2 pas : panique »
// n'est donc pas vraie dans tous les cas quand les pertes suivent l'horloge réelle. Test ignoré
// plutôt qu'intermittent. À la main : cargo test -p sb_net --test disconnect_experiment -- --ignored
#[test]
#[ignore = "depends on the real clock of GGRS: the rule was contradicted once on Windows CI"]
fn losses_before_a_cut_follow_the_same_rule() {
    for loss in [5, 20] {
        let mut uneven_runs = 0;
        for mesh_seed in 1..=3 {
            let context = format!("loss {loss} %, mesh seed {mesh_seed}");
            let outcome = run(Scenario {
                loss_before: Some((loss, 30)),
                mesh_seed,
                ..scenario("b, loss", 8, vec![(CUT_STEP, Cut::End(5))])
            });
            outcome.assert_rule(&context);
            let lasts = outcome.lasts(0);
            uneven_runs += usize::from(lasts.iter().any(|&(_, last)| last != lasts[0].1));
        }
        println!("loss {loss} %: {uneven_runs} of 3 runs with uneven last steps");
    }
}

// (c) Écart connu, voir docs/specs/006-experience-deconnexion.md. Un seul lien coupé, entre A
// et B ; les autres voient les deux. A et B se déclarent mutuellement déconnectés au délai, et
// le disent aux autres, qui ont continué de jouer (rien ne les bloquait) : GGRS veut leur faire
// rejouer depuis le pas de coupure, bien plus loin que la fenêtre de prédiction, et panique
// chez tous les autres. A et B restent seuls, chacun avec l'autre en entrée vide, et ne calculent
// pas la même partie.
#[test]
fn a_single_cut_link_makes_ggrs_panic_in_every_other_machine() {
    for (players, a, b) in [(8, 2, 5), (3, 0, 1)] {
        let context = format!("{players} players, link {a}-{b} cut");
        let outcome = run(scenario(
            "c, pair",
            players,
            vec![(CUT_STEP, Cut::Pair(a, b))],
        ));
        let others: Vec<usize> = (0..players).filter(|&s| s != a && s != b).collect();
        assert_eq!(outcome.crashed_slots(), others, "{context}");
        for (slot, message) in &outcome.crashed {
            assert!(
                message.contains(LOAD_PANIC),
                "{context}: slot {slot}: {message}"
            );
        }
        assert!(outcome.disconnected[a].contains(&b), "{context}");
        assert!(outcome.disconnected[b].contains(&a), "{context}");
        assert_eq!(outcome.classes, vec![vec![a], vec![b]], "{context}");
    }
}

/// End of a `Session` of today (ADR 0010 and 0014, task 5: the first disconnection ends it).
#[derive(Debug, PartialEq, Eq)]
enum SessionEnd {
    Status(SessionStatus),
    Panic(String),
}

/// `players` `Session` of today, unchanged, over the same mesh and cut as `scenario`, with the
/// short delays of this file. Each is called until it is over (disconnection, failure) or
/// has simulated `TARGET_STEP` steps. Returns how each one ended.
fn run_sessions(scenario: Scenario) -> Vec<SessionEnd> {
    let started = Instant::now();
    let players = scenario.players;
    let ids = &GROUP_IDS[..players];
    let (mesh, sockets) = MemoryMesh::new(ids, scenario.link, scenario.mesh_seed).unwrap();
    if let Some(delays) = scenario.delays {
        for from in 0..players {
            for to in (0..players).filter(|&to| to != from) {
                let settings = LinkSettings {
                    delay_tours: delays(from, to),
                    ..scenario.link
                };
                mesh.set_link_settings(ids[from], ids[to], Some(settings))
                    .unwrap();
            }
        }
    }
    let settings = SessionSettings {
        disconnect_timeout: DISCONNECT_TIMEOUT,
        disconnect_notify_delay: NOTIFY_DELAY,
        ..SessionSettings::default()
    };
    let mut sessions: Vec<Session<Sandbox>> = sockets
        .into_iter()
        .enumerate()
        .map(|(slot, socket)| {
            let peers: Vec<(usize, PeerId)> = ids
                .iter()
                .copied()
                .enumerate()
                .filter(|&(other, _)| other != slot)
                .collect();
            let game = Sandbox::new(players, GAME_SEED, ArenaId::TestArena);
            Session::new(game, players, slot, &peers, socket, settings).unwrap()
        })
        .collect();
    let inputs = drawn_inputs(INPUT_SEED, players, TARGET_STEP as usize + 64);
    let mut panics: Vec<Option<String>> = vec![None; players];
    let mut cuts = scenario.cuts.clone();
    cuts.sort_by_key(|&(step, _)| step);
    let over = |session: &Session<Sandbox>| {
        !matches!(
            session.status(),
            SessionStatus::Synchronizing
                | SessionStatus::Running
                | SessionStatus::Interrupted { .. }
        )
    };
    loop {
        let live: Vec<usize> = (0..players)
            .filter(|&s| panics[s].is_none() && !over(&sessions[s]))
            .collect();
        if live
            .iter()
            .all(|&s| sessions[s].game().step() >= TARGET_STEP)
        {
            break;
        }
        let step = sessions[0].game().step();
        while let Some(&(at, cut)) = cuts.first() {
            if step < at {
                break;
            }
            cuts.remove(0);
            match cut {
                Cut::End(slot) => mesh.set_end_cut(ids[slot], true).unwrap(),
                Cut::Pair(a, b) => mesh.set_pair_cut(ids[a], ids[b], true).unwrap(),
            }
        }
        let mut progress = false;
        for slot in live {
            let session = &mut sessions[slot];
            let before = session.game().step();
            if before >= TARGET_STEP {
                session.poll();
                continue;
            }
            let input = inputs[before as usize][slot];
            match catch_unwind(AssertUnwindSafe(|| session.advance(input))) {
                Ok(_) => {
                    let _ = session.take_confirmed();
                }
                Err(panic) => panics[slot] = Some(panic_message(&panic)),
            }
            progress |= sessions[slot].game().step() > before;
        }
        mesh.next_tour();
        if !progress {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(started.elapsed() < DEADLINE, "{}: stuck", scenario.name);
    }
    let ends: Vec<SessionEnd> = sessions
        .iter()
        .zip(panics)
        .map(|(session, panic)| match panic {
            Some(message) => SessionEnd::Panic(message),
            None => SessionEnd::Status(session.status()),
        })
        .collect();
    println!(
        "== Session, {} ({:?}): {ends:?}",
        scenario.name,
        started.elapsed()
    );
    ends
}

// Pour comparer : la `Session` d'aujourd'hui (la première déconnexion lue la finit, ADR 0010),
// sur les deux cas où GGRS panique plus haut. Elle n'appelle plus GGRS après l'événement
// `Disconnected` : le survivant qui déclare la coupure le premier ne renvoie aucune entrée,
// donc aucun signalement de coupure ne part vers les autres (GGRS ne le porte que dans les
// messages d'entrées, et l'appel qui lit l'événement ne fait pas partir d'entrée nouvelle :
// l'image était déjà bloquée). Chacun finit seul, par son propre délai, sans panique.
#[test]
fn today_s_session_ends_on_the_first_disconnection_without_panic() {
    let uneven_cut = run_sessions(Scenario {
        delays: Some(uneven),
        ..scenario("a, uneven", 8, vec![(CUT_STEP, Cut::End(5))])
    });
    // Le joueur déclaré est celui de GGRS (événement) ou celui que `Session` attend après un
    // blocage (`waiting_for`, depuis la tâche 7 ; avant, le premier pair) : les deux délais
    // tombent à quelques millisecondes l'un de l'autre, seul l'arrêt est affirmé ici. Le joueur
    // nommé est vérifié sans horloge réelle dans `group_disconnect.rs`.
    for (slot, end) in uneven_cut.iter().enumerate() {
        assert!(
            matches!(end, SessionEnd::Status(SessionStatus::Disconnected { .. })),
            "uneven links, slot {slot}: {end:?}"
        );
    }
    let pair_cut = run_sessions(scenario("c, pair", 8, vec![(CUT_STEP, Cut::Pair(2, 5))]));
    for (slot, end) in pair_cut.iter().enumerate() {
        assert!(
            matches!(end, SessionEnd::Status(SessionStatus::Disconnected { .. })),
            "link cut, slot {slot}: {end:?}"
        );
    }
}

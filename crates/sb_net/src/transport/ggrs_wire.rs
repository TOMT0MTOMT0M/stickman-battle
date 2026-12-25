//! Décodeur borné des messages d'entrées de GGRS 0.13.0 venus du réseau (spec 013, tâche 3a ;
//! ADR 0021).
//!
//! Le décodage de GGRS (`network/compression.rs`, puis `bitfield-rle` 0.2.1) réserve la longueur
//! annoncée par le paquet et panique sur un varint coupé (ADR 0012, risque noté). Ce module lit
//! le même format avec des bornes : **ni panique, ni mémoire sur le tas**, quel que soit le
//! paquet. Tout tient dans des tableaux de taille fixe.
//!
//! - **Entrée** : un paquet, la forme `bincode` d'un `ggrs::Message` (`transport::wire`).
//! - **Deux temps** : `InputMessage::parse` lit l'enveloppe (images, accusé, états de
//!   connexion, demande de déconnexion) ; `InputMessage::decode` lit les entrées, par rapport à
//!   l'entrée de l'image `start_frame - 1` de la même machine, que seul l'appelant connaît.
//! - **Sur un message sain** que GGRS décode, le résultat est celui de GGRS. Des messages que
//!   GGRS accepterait sont refusés (`DecodeError`) : aucun encodeur de GGRS ne les produit.
//! - **Un refus de `decode` ne dépend pas des valeurs de la référence**, seulement de son
//!   nombre de joueurs : des zéros suffisent pour juger la forme d'un message dont la référence
//!   manque. Ce message n'est pas pour autant reçu : la référence vide ne vaut que si GGRS n'a
//!   encore rien reçu de ce pair. Jusqu'au premier accusé, l'émetteur renvoie des messages qui
//!   commencent à `INPUT_DELAY` : après le premier reçu, GGRS ignore les suivants
//!   (`protocol.rs:713-720`), alors que `decode` avec des zéros réussit.
//! - **Valeurs rendues** : seul `+ 1` est garanti sans débordement, sur les numéros d'image et
//!   l'accusé. Comparer deux images par soustraction (`a - b`, toutes deux à -1 ou plus), pas
//!   en ajoutant une marge.
//!
//! **Pas encore appelé par le jeu.** La tâche 3b l'appellera dans l'enveloppe du socket, et y
//! **comptera** les messages refusés : ici, rien n'est compté. Un message refusé ne doit pas
//! être donné à GGRS.
//!
//! **Ce module juge un message seul : « accepté » ne veut pas dire « sans danger pour
//! GGRS ».** La suite des images d'un pair reste à vérifier par l'enveloppe. Trois familles de
//! messages acceptés ici font paniquer GGRS 0.13.0 (lu dans son code, non exécuté) :
//!
//! - **trop d'images non libérées**, même avec un `start_frame` juste : 128 images à partir de
//!   `INPUT_DELAY`, ou plusieurs messages lus dans le même `poll`. La file d'un joueur dépasse
//!   128 entrées (`input_queue.rs:221`) ;
//! - **un état `disconnected` dont la dernière image est à -1 ou ancienne** : GGRS recharge une
//!   image trop vieille, ou l'image courante, et `load_frame` panique (`p2p_session.rs:766`,
//!   `:1021-1037` ; `sync_layer.rs:232-245`). Pour un joueur, GGRS retient la plus grande
//!   dernière image que le pair a annoncée ;
//! - **un premier `start_frame` lointain** : GGRS accepte là n'importe quelle image de départ,
//!   et panique dès que la dernière image dépasse 127. De 3 à 127, il comble le trou
//!   d'entrées vides sans le dire.
//!
//! Les images du délai d'entrée ne sont jamais envoyées : le premier message d'un pair commence
//! à `INPUT_DELAY`, et GGRS le décode contre l'entrée vide.

use ggrs::Frame;
use sb_sim::MAX_PLAYERS;

use super::wire::MAX_PACKET;
use crate::NetInput;

/// Most frames in one message: the pending output queue of GGRS (`PENDING_OUTPUT_SIZE`).
/// GGRS sends a 129th one only as it declares the peer disconnected: that message is refused.
pub const MAX_FRAMES: usize = 128;

/// Bytes of one input in GGRS: `bincode` of `NetInput`.
const INPUT_BYTES: usize = 2;
/// Bytes of the length GGRS writes before the inputs of each frame.
const LENGTH_BYTES: usize = 2;
/// Longest decompressed stream: `MAX_FRAMES` frames of `MAX_PLAYERS` players.
const MAX_RAW: usize = MAX_FRAMES * (LENGTH_BYTES + INPUT_BYTES * MAX_PLAYERS);
/// Longest varint read, in bytes. Two hold 16 383; the longest healthy run of `MAX_RAW` bytes
/// needs `(MAX_RAW << 2) | 3` = 9 219 at most.
const MAX_VARINT: usize = 2;
/// Variant number of `MessageBody::Input`.
const INPUT_KIND: u32 = 2;

/// Why a packet is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// Longer than `MAX_PACKET`: the length of the packet.
    PacketTooLong(usize),
    /// The packet ends before the message does.
    Truncated,
    /// A GGRS message of another kind: its variant number.
    NotInput(u32),
    /// More connection statuses announced than `MAX_PLAYERS`.
    TooManyStatuses(u64),
    /// A boolean that is neither 0 nor 1.
    BadBool(u8),
    /// First frame negative, or so high that the number of the last frame, or of the one after
    /// it, does not fit in a `Frame`.
    StartFrame(Frame),
    /// Acknowledged frame below -1 (`NULL_FRAME`), or `Frame::MAX`.
    AckFrame(Frame),
    /// Last frame of a connection status below -1, or `Frame::MAX`.
    StatusFrame(Frame),
    /// Announced length of the compressed inputs longer than what is left of the packet.
    BytesLength(u64),
    /// Bytes left after the message: their number.
    TrailingBytes(usize),
    /// Reference of 0 or of more than `MAX_PLAYERS` players: its length. An error of the
    /// caller, not of the packet.
    BadReference(usize),
    /// The compressed inputs end inside a varint.
    TruncatedVarint,
    /// A varint of more than `MAX_VARINT` bytes.
    VarintTooLong,
    /// A run of raw bytes longer than what is left of the compressed inputs.
    TruncatedRun,
    /// More than `MAX_FRAMES` frames once decompressed, for the players of the reference.
    TooManyFrames,
    /// No frame at all.
    NoFrames,
    /// The decompressed bytes are not a whole number of frames: their number.
    PartialFrame(usize),
    /// A frame whose announced length is not 2 bytes per player of the reference.
    InputLength(u16),
}

/// What the sender knows of one player (`ggrs` `ConnectionStatus`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PeerStatus {
    pub disconnected: bool,
    /// -1 to `Frame::MAX - 1`.
    pub last_frame: Frame,
}

/// An input message, its inputs still compressed. Borrows the packet, owns nothing on the heap.
#[derive(Clone, Copy, Debug)]
pub struct InputMessage<'a> {
    magic: u16,
    statuses: [PeerStatus; MAX_PLAYERS],
    status_count: usize,
    disconnect_requested: bool,
    start_frame: Frame,
    ack_frame: Frame,
    compressed: &'a [u8],
}

impl<'a> InputMessage<'a> {
    /// Reads the input message that `packet` is, whole. The inputs are not read: `decode`.
    pub fn parse(packet: &'a [u8]) -> Result<Self, DecodeError> {
        if packet.len() > MAX_PACKET {
            return Err(DecodeError::PacketTooLong(packet.len()));
        }
        let mut reader = Reader(packet);
        let magic = u16::from_le_bytes(reader.array()?);
        let kind = u32::from_le_bytes(reader.array()?);
        if kind != INPUT_KIND {
            return Err(DecodeError::NotInput(kind));
        }
        let announced = u64::from_le_bytes(reader.array()?);
        let status_count = usize::try_from(announced)
            .ok()
            .filter(|&count| count <= MAX_PLAYERS)
            .ok_or(DecodeError::TooManyStatuses(announced))?;
        let mut statuses = [PeerStatus {
            disconnected: false,
            last_frame: -1,
        }; MAX_PLAYERS];
        for status in &mut statuses[..status_count] {
            status.disconnected = reader.boolean()?;
            status.last_frame = reader.frame()?;
            if !is_frame_or_null(status.last_frame) {
                return Err(DecodeError::StatusFrame(status.last_frame));
            }
        }
        let disconnect_requested = reader.boolean()?;
        let start_frame = reader.frame()?;
        if !(0..Frame::MAX).contains(&start_frame) {
            return Err(DecodeError::StartFrame(start_frame));
        }
        let ack_frame = reader.frame()?;
        if !is_frame_or_null(ack_frame) {
            return Err(DecodeError::AckFrame(ack_frame));
        }
        let length = u64::from_le_bytes(reader.array()?);
        let compressed = usize::try_from(length)
            .ok()
            .and_then(|length| reader.take(length).ok())
            .ok_or(DecodeError::BytesLength(length))?;
        if !reader.0.is_empty() {
            return Err(DecodeError::TrailingBytes(reader.0.len()));
        }
        Ok(InputMessage {
            magic,
            statuses,
            status_count,
            disconnect_requested,
            start_frame,
            ack_frame,
            compressed,
        })
    }

    /// Number of the connection, in the header of every message.
    pub fn magic(&self) -> u16 {
        self.magic
    }

    /// One status per player of the game in a healthy message; here, 0 to `MAX_PLAYERS`.
    pub fn statuses(&self) -> &[PeerStatus] {
        &self.statuses[..self.status_count]
    }

    pub fn disconnect_requested(&self) -> bool {
        self.disconnect_requested
    }

    /// Frame of the first inputs: 0 to `Frame::MAX - 1`.
    pub fn start_frame(&self) -> Frame {
        self.start_frame
    }

    /// Last frame the sender received from us: -1 to `Frame::MAX - 1`.
    pub fn ack_frame(&self) -> Frame {
        self.ack_frame
    }

    /// The inputs as sent: difference with the frame before, then `bitfield-rle`.
    pub fn compressed(&self) -> &'a [u8] {
        self.compressed
    }

    /// The inputs of every frame of the message. `reference` holds the inputs of the frame
    /// `start_frame - 1`, one per player of the sending machine, in handle order; all empty
    /// only if GGRS has received nothing from that machine yet. A success does not say that GGRS
    /// takes the message: without that frame, it ignores it (see the module).
    pub fn decode(&self, reference: &[NetInput]) -> Result<DecodedInputs, DecodeError> {
        let players = reference.len();
        if !(1..=MAX_PLAYERS).contains(&players) {
            return Err(DecodeError::BadReference(players));
        }
        let record = LENGTH_BYTES + INPUT_BYTES * players;

        // First the size, without writing anything: it decides everything that follows.
        let size = decompressed_size(self.compressed, MAX_FRAMES * record)?;
        if size == 0 {
            return Err(DecodeError::NoFrames);
        }
        if !size.is_multiple_of(record) {
            return Err(DecodeError::PartialFrame(size));
        }
        let frames = size / record;
        // `frames` is 128 at most: the cast keeps it. The frame after the last one must exist.
        if self.start_frame.checked_add(frames as Frame).is_none() {
            return Err(DecodeError::StartFrame(self.start_frame));
        }

        let mut raw = [0u8; MAX_RAW];
        decompress(self.compressed, &mut raw[..size])?;

        let mut decoded = DecodedInputs {
            start_frame: self.start_frame,
            players,
            frames,
            inputs: [NetInput(0); MAX_FRAMES * MAX_PLAYERS],
        };
        let mut base = [NetInput(0); MAX_PLAYERS];
        base[..players].copy_from_slice(reference);
        for (bytes, inputs) in raw[..size]
            .chunks_exact(record)
            .zip(decoded.inputs.chunks_exact_mut(players))
        {
            let announced = u16::from_le_bytes([bytes[0], bytes[1]]);
            if usize::from(announced) != INPUT_BYTES * players {
                return Err(DecodeError::InputLength(announced));
            }
            let (xors, _) = bytes[LENGTH_BYTES..].as_chunks::<INPUT_BYTES>();
            for ((input, base), &xor) in inputs.iter_mut().zip(&mut base).zip(xors) {
                base.0 ^= u16::from_le_bytes(xor);
                *input = *base;
            }
        }
        Ok(decoded)
    }
}

/// The inputs of 1 to `MAX_FRAMES` consecutive frames, in a fixed array of 2 KiB.
#[derive(Clone, Copy, Debug)]
pub struct DecodedInputs {
    start_frame: Frame,
    players: usize,
    frames: usize,
    inputs: [NetInput; MAX_FRAMES * MAX_PLAYERS],
}

impl DecodedInputs {
    pub fn start_frame(&self) -> Frame {
        self.start_frame
    }

    /// Frame of the last inputs. `last_frame() + 1` fits in a `Frame`.
    pub fn last_frame(&self) -> Frame {
        // 1 to 128 frames, checked against `start_frame` by `decode`.
        self.start_frame + (self.frames as Frame - 1)
    }

    /// Number of frames, 1 to `MAX_FRAMES`.
    pub fn frames(&self) -> usize {
        self.frames
    }

    /// Players of the sending machine: inputs per frame.
    pub fn players(&self) -> usize {
        self.players
    }

    /// The inputs of `frame`, in handle order; `None` out of the message.
    pub fn get(&self, frame: Frame) -> Option<&[NetInput]> {
        let rank = usize::try_from(frame.checked_sub(self.start_frame)?).ok()?;
        (rank < self.frames).then(|| &self.inputs[rank * self.players..][..self.players])
    }

    /// Every frame of the message with its inputs, oldest first.
    pub fn iter(&self) -> impl Iterator<Item = (Frame, &[NetInput])> {
        (self.start_frame..=self.last_frame())
            .zip(self.inputs.chunks_exact(self.players).take(self.frames))
    }
}

/// -1 (`NULL_FRAME`) or a frame whose successor fits.
fn is_frame_or_null(frame: Frame) -> bool {
    (-1..Frame::MAX).contains(&frame)
}

/// What is left to read of a packet or of the compressed inputs.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], DecodeError> {
        let (taken, left) = self
            .0
            .split_at_checked(length)
            .ok_or(DecodeError::Truncated)?;
        self.0 = left;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
        let (taken, left) = self.0.split_first_chunk().ok_or(DecodeError::Truncated)?;
        self.0 = left;
        Ok(*taken)
    }

    fn boolean(&mut self) -> Result<bool, DecodeError> {
        match self.array()? {
            [0] => Ok(false),
            [1] => Ok(true),
            [other] => Err(DecodeError::BadBool(other)),
        }
    }

    fn frame(&mut self) -> Result<Frame, DecodeError> {
        Ok(Frame::from_le_bytes(self.array()?))
    }

    /// Little-endian base 128, as `varinteger`, of `MAX_VARINT` bytes at most.
    fn varint(&mut self) -> Result<usize, DecodeError> {
        let mut value = 0;
        for rank in 0..MAX_VARINT {
            let [byte] = self.array().map_err(|_| DecodeError::TruncatedVarint)?;
            value |= usize::from(byte & 0x7f) << (7 * rank);
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(DecodeError::VarintTooLong)
    }

    /// The next run of `bitfield-rle`: its length once decompressed, and its bytes.
    fn run(&mut self) -> Result<(usize, Run<'a>), DecodeError> {
        let head = self.varint()?;
        if head & 1 == 1 {
            let byte = if head & 2 == 2 { 0xff } else { 0 };
            Ok((head >> 2, Run::Repeat(byte)))
        } else {
            let length = head >> 1;
            let bytes = self.take(length).map_err(|_| DecodeError::TruncatedRun)?;
            Ok((length, Run::Raw(bytes)))
        }
    }
}

enum Run<'a> {
    Repeat(u8),
    Raw(&'a [u8]),
}

/// Size of the decompressed inputs, refused above `limit`. Writes nothing.
fn decompressed_size(compressed: &[u8], limit: usize) -> Result<usize, DecodeError> {
    let mut reader = Reader(compressed);
    let mut size = 0;
    while !reader.0.is_empty() {
        let (length, _) = reader.run()?;
        // `size <= limit` and `length < 2^14`: no overflow.
        size += length;
        if size > limit {
            return Err(DecodeError::TooManyFrames);
        }
    }
    Ok(size)
}

/// Writes the decompressed inputs into `out`, of the size `decompressed_size` gave, all zeros.
fn decompress(compressed: &[u8], out: &mut [u8]) -> Result<(), DecodeError> {
    let mut reader = Reader(compressed);
    let mut left = out;
    while !reader.0.is_empty() {
        let (length, run) = reader.run()?;
        let (target, rest) = std::mem::take(&mut left)
            .split_at_mut_checked(length)
            .ok_or(DecodeError::TooManyFrames)?;
        match run {
            Run::Repeat(byte) => target.fill(byte),
            Run::Raw(bytes) => target.copy_from_slice(bytes),
        }
        left = rest;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use ggrs::{Message, NonBlockingSocket, P2PSession, PlayerType, SessionBuilder, SessionState};
    use sb_sim::{ArenaId, Sandbox, StepInput};

    use super::super::memory::{Draw, LinkSettings, MemoryLink, MemorySocket};
    use super::*;
    use crate::{PeerId, SbConfig, apply_requests_observed};

    // ----------------------------------------------------------------------------------------
    // Messages of real GGRS sessions.
    // ----------------------------------------------------------------------------------------

    /// Records the packets a session sends.
    struct Recorder {
        inner: MemorySocket,
        sent: Rc<RefCell<Vec<Vec<u8>>>>,
    }

    impl NonBlockingSocket<PeerId> for Recorder {
        fn send_to(&mut self, message: &Message, to: &PeerId) {
            let packet = bincode::serialize(message).expect("a GGRS message serializes");
            self.sent.borrow_mut().push(packet);
            self.inner.send_to(message, to);
        }

        fn receive_all_messages(&mut self) -> Vec<(PeerId, Message)> {
            self.inner.receive_all_messages()
        }
    }

    struct Machine {
        session: P2PSession<SbConfig<Sandbox>>,
        game: Sandbox,
        handles: Vec<usize>,
        sent: Rc<RefCell<Vec<Vec<u8>>>>,
        /// Inputs GGRS gave to the game, by step, the last pass of each step kept.
        applied: BTreeMap<u32, Vec<StepInput>>,
        /// Inputs given to GGRS, by handle, then by frame, the input delay applied.
        given: [BTreeMap<Frame, u16>; MAX_PLAYERS],
    }

    const IDS: [PeerId; 2] = [PeerId(1), PeerId(2)];

    fn machine(rank: usize, per_machine: usize, socket: MemorySocket) -> Machine {
        let players = 2 * per_machine;
        let sent = Rc::new(RefCell::new(Vec::new()));
        let mut builder = SessionBuilder::<SbConfig<Sandbox>>::new()
            .with_num_players(players)
            .unwrap()
            .with_input_delay(crate::INPUT_DELAY)
            // Far above the default 2 s: a frozen CI machine must not end the session.
            .with_disconnect_timeout(Duration::from_secs(60));
        let mut handles = Vec::new();
        for handle in 0..players {
            let kind = if handle / per_machine == rank {
                handles.push(handle);
                PlayerType::Local
            } else {
                PlayerType::Remote(IDS[1 - rank])
            };
            builder = builder.add_player(kind, handle).unwrap();
        }
        let socket = Recorder {
            inner: socket,
            sent: Rc::clone(&sent),
        };
        Machine {
            session: builder.start_p2p_session(socket).unwrap(),
            game: Sandbox::new(players, 7, ArenaId::TestArena),
            handles,
            sent,
            applied: BTreeMap::new(),
            given: Default::default(),
        }
    }

    /// Inputs that exercise the compression: repeated, empty, full of ones, and arbitrary.
    fn varied(draw: &mut Draw, last: u16) -> u16 {
        match draw.below(8) {
            0 => 0,
            1 => 0xffff,
            2 => 0x00ff,
            3 => draw.next_u64() as u16,
            // Mostly valid for the game, so that what GGRS applies is told apart.
            4 => draw.next_u64() as u16 & 0x0555,
            _ => last,
        }
    }

    /// Two machines of `per_machine` players over a slow link with losses, 600 frames each.
    fn play(per_machine: usize, settings: LinkSettings, seed: u64) -> [Machine; 2] {
        let (link, a, b) = MemoryLink::new(IDS, settings, seed);
        let mut machines = [machine(0, per_machine, a), machine(1, per_machine, b)];
        let mut draw = Draw(seed);
        let mut last = [0u16; 2 * MAX_PLAYERS];
        // GGRS sends again on the real clock (every 200 ms): a blocked session needs time.
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(60) {
            let before = machines.each_ref().map(|m| m.session.current_frame());
            for machine in &mut machines {
                machine.session.poll_remote_clients();
                if machine.session.current_state() != SessionState::Running
                    || machine.session.current_frame() >= 600
                {
                    continue;
                }
                let frame = machine.session.current_frame() + crate::INPUT_DELAY as Frame;
                for &handle in &machine.handles {
                    last[handle] = varied(&mut draw, last[handle]);
                    // Given again while waiting: GGRS keeps the first one of a frame.
                    machine.given[handle].entry(frame).or_insert(last[handle]);
                    machine
                        .session
                        .add_local_input(handle, NetInput(last[handle]))
                        .unwrap();
                }
                // Waiting for the other machine is an empty list of requests or an error.
                let Ok(requests) = machine.session.advance_frame() else {
                    continue;
                };
                let applied = &mut machine.applied;
                apply_requests_observed(
                    &mut machine.game,
                    2 * per_machine,
                    requests,
                    |step, inputs, _| {
                        applied.insert(step, inputs.to_vec());
                    },
                )
                .unwrap();
            }
            link.next_tour();
            if before == machines.each_ref().map(|m| m.session.current_frame()) {
                std::thread::sleep(Duration::from_millis(1));
            }
            if machines.iter().all(|m| m.session.current_frame() >= 600) {
                return machines;
            }
        }
        panic!("the sessions never reached 600 frames");
    }

    /// Every input message `from` sent is decoded, not only those its receiver keeps: GGRS
    /// ignores some (see the module). Returns the decoded inputs by frame, and the largest number of frames in one message.
    fn read_all(from: &Machine, players: usize) -> (BTreeMap<Frame, Vec<u16>>, usize) {
        let per_machine = from.handles.len();
        let mut known: BTreeMap<Frame, Vec<u16>> = BTreeMap::new();
        let mut most = 0;
        for packet in from.sent.borrow().iter() {
            let message = match InputMessage::parse(packet) {
                Ok(message) => message,
                Err(DecodeError::NotInput(_)) => continue,
                Err(error) => panic!("healthy message refused: {error:?} {packet:?}"),
            };
            assert_eq!(message.statuses().len(), players);
            assert!(message.statuses().iter().all(|status| !status.disconnected));
            assert!(!message.disconnect_requested());
            // The same fields as `bincode` reads.
            let bytes = bincode::serialize(&(
                message.magic(),
                INPUT_KIND,
                message
                    .statuses()
                    .iter()
                    .map(|status| (status.disconnected, status.last_frame))
                    .collect::<Vec<_>>(),
                message.disconnect_requested(),
                message.start_frame(),
                message.ack_frame(),
                message.compressed(),
            ))
            .unwrap();
            assert_eq!(&bytes, packet);

            let start = message.start_frame();
            // The frames of the input delay are never sent: the first message starts after
            // them, and is coded against the empty input, as every one until an ack.
            let reference: Vec<NetInput> = match known.get(&(start - 1)) {
                Some(inputs) => inputs.iter().map(|&bits| NetInput(bits)).collect(),
                None => {
                    assert_eq!(start, crate::INPUT_DELAY as Frame);
                    vec![NetInput(0); per_machine]
                }
            };
            let decoded = message.decode(&reference).unwrap();
            assert_eq!(decoded.players(), per_machine);
            assert_eq!(decoded.start_frame(), start);
            assert_eq!(decoded.iter().count(), decoded.frames());
            most = most.max(decoded.frames());
            for (frame, inputs) in decoded.iter() {
                assert_eq!(decoded.get(frame), Some(inputs));
                let bits: Vec<u16> = inputs.iter().map(|input| input.0).collect();
                // A frame sent again must read the same.
                if let Some(before) = known.insert(frame, bits.clone()) {
                    assert_eq!(before, bits, "frame {frame}");
                }
            }
            assert_eq!(decoded.get(start - 1), None);
            assert_eq!(decoded.get(decoded.last_frame() + 1), None);
            // The essay decoder of task 1 (one player per machine) reads the same.
            if per_machine == 1 {
                assert_eq!(
                    experiment_decode(reference[0].0, message.compressed()),
                    decoded.iter().map(|(_, i)| i[0].0).collect::<Vec<_>>()
                );
            }
        }
        (known, most)
    }

    /// Last frame compared, well before the 600 each session plays.
    const COMPARED: Frame = 550;

    /// The decoder reads in the messages the inputs given to GGRS, bit for bit, and what GGRS
    /// gave to the game of the receiver.
    #[test]
    fn real_messages_decode_to_what_ggrs_applies() {
        let settings = |delay_tours, loss_percent| LinkSettings {
            delay_tours,
            jitter_tours: delay_tours.min(2),
            loss_percent,
        };
        for (per_machine, link, several) in [
            (1, settings(0, 0), false),
            (1, settings(4, 25), true),
            (2, settings(3, 10), true),
            (4, settings(5, 20), true),
        ] {
            let machines = play(per_machine, link, 0x3a + per_machine as u64);
            let mut most = 0;
            for (from, to) in [(0, 1), (1, 0)] {
                let (known, frames) = read_all(&machines[from], 2 * per_machine);
                most = most.max(frames);
                let receiver = &machines[to];
                // Steps far behind the last one, so played with the real inputs: the last
                // `advance_frame` of a session rolls nothing back after it. Step `s` plays the
                // inputs of frame `s - 1`.
                let confirmed = receiver.session.confirmed_frame();
                assert!(confirmed > COMPARED, "{confirmed}");
                for frame in 0..=COMPARED {
                    let applied = &receiver.applied[&(frame as u32 + 1)];
                    for (rank, &handle) in machines[from].handles.iter().enumerate() {
                        // The frames of the input delay are not sent: empty.
                        let read = known.get(&frame).map_or(0, |inputs| inputs[rank]);
                        assert_eq!(known.contains_key(&frame), frame >= 2, "frame {frame}");
                        let given = machines[from].given[handle].get(&frame).copied();
                        assert_eq!(read, given.unwrap_or(0), "frame {frame}, {per_machine}");
                        assert_eq!(
                            StepInput::from(NetInput(read)),
                            applied[handle],
                            "frame {frame}, {per_machine}"
                        );
                    }
                }
            }
            if several {
                assert!(most > 3, "{most} frames in the widest message");
            } else {
                assert!(most >= 1);
            }
        }
    }

    // ----------------------------------------------------------------------------------------
    // Against the decoder of the experiment of task 1 (`tests/injection_experiment.rs`), which
    // cannot be imported from a unit test: copied as it is.
    // ----------------------------------------------------------------------------------------

    fn experiment_read_varint(bytes: &[u8], at: &mut usize) -> usize {
        let (mut value, mut shift) = (0usize, 0);
        loop {
            let byte = bytes[*at];
            *at += 1;
            value |= usize::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return value;
            }
            shift += 7;
        }
    }

    fn experiment_rle_decode(bytes: &[u8]) -> Vec<u8> {
        let (mut out, mut at) = (Vec::new(), 0);
        while at < bytes.len() {
            let head = experiment_read_varint(bytes, &mut at);
            if head & 1 == 1 {
                let byte = if head & 2 == 2 { 255 } else { 0 };
                out.resize(out.len() + (head >> 2), byte);
            } else {
                let len = head >> 1;
                out.extend_from_slice(&bytes[at..at + len]);
                at += len;
            }
        }
        out
    }

    fn experiment_decode(reference: u16, bytes: &[u8]) -> Vec<u16> {
        let mut base = reference;
        experiment_rle_decode(bytes)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|chunk| {
                assert_eq!(chunk[..2], [2, 0], "one player per machine, 2 bytes");
                base ^= u16::from_le_bytes([chunk[2], chunk[3]]);
                base
            })
            .collect()
    }

    // ----------------------------------------------------------------------------------------
    // Forged packets.
    // ----------------------------------------------------------------------------------------

    fn varint(mut value: usize, out: &mut Vec<u8>) {
        while value >= 0x80 {
            out.push((value & 0x7f) as u8 | 0x80);
            value >>= 7;
        }
        out.push(value as u8);
    }

    /// One raw run, as `rle_encode` of the experiment.
    fn raw_run(raw: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        varint(raw.len() << 1, &mut out);
        out.extend_from_slice(raw);
        out
    }

    fn repeat_run(length: usize, ones: bool) -> Vec<u8> {
        let mut out = Vec::new();
        varint(length << 2 | usize::from(ones) << 1 | 1, &mut out);
        out
    }

    /// The decompressed stream of `inputs`, one frame per item.
    fn delta(reference: &[u16], inputs: &[Vec<u16>]) -> Vec<u8> {
        let (mut raw, mut base) = (Vec::new(), reference.to_vec());
        for frame in inputs {
            raw.extend_from_slice(&(2 * frame.len() as u16).to_le_bytes());
            for (input, base) in frame.iter().zip(&base) {
                raw.extend_from_slice(&(input ^ base).to_le_bytes());
            }
            base.clone_from(frame);
        }
        raw
    }

    fn packet(start: Frame, ack: Frame, compressed: &[u8]) -> Vec<u8> {
        let statuses = vec![(false, 10i32), (true, -1)];
        bincode::serialize(&(7u16, INPUT_KIND, statuses, false, start, ack, compressed)).unwrap()
    }

    /// Offsets in `packet`: header 6, count 8, two statuses of 5, then these.
    const REQUESTED_AT: usize = 24;
    const BYTES_LENGTH_AT: usize = 33;

    fn frames(count: usize, players: usize) -> Vec<Vec<u16>> {
        (0..count)
            .map(|f| (0..players).map(|p| (f * 31 + p) as u16).collect())
            .collect()
    }

    fn read(packet: &[u8], players: usize) -> Result<DecodedInputs, DecodeError> {
        InputMessage::parse(packet)?.decode(&vec![NetInput(0); players])
    }

    fn refusal(packet: &[u8], players: usize) -> DecodeError {
        read(packet, players).expect_err("refused")
    }

    #[test]
    fn forged_cases_read_as_the_experiment_reads_them() {
        let cases: [(u16, &[u16]); 6] = [
            (0, &[0]),
            (0, &[0, 0, 0, 0, 0]),
            (0xffff, &[0, 0xffff, 0, 0xffff]),
            (0x1234, &[0x1234, 0x1235, 1 << 12, 1 << 13]),
            (5, &[0x00ff, 0xff00, 0x8000, 1]),
            (0, &[0x0020; 128]),
        ];
        for (reference, inputs) in cases {
            let per_frame: Vec<Vec<u16>> = inputs.iter().map(|&i| vec![i]).collect();
            let compressed = raw_run(&delta(&[reference], &per_frame));
            let decoded = InputMessage::parse(&packet(3, -1, &compressed))
                .unwrap()
                .decode(&[NetInput(reference)])
                .unwrap();
            let read: Vec<u16> = decoded.iter().map(|(_, i)| i[0].0).collect();
            assert_eq!(read, inputs);
            assert_eq!(read, experiment_decode(reference, &compressed));
        }
    }

    // Runs of 0 and of 255 mixed with raw runs, as the encoder of GGRS writes them.
    #[test]
    fn repeated_runs_read_like_raw_bytes() {
        // Frame 1: 0xffff against 0. Frame 2: 0xffff again, a difference of 0.
        let mut compressed = raw_run(&[2, 0]);
        compressed.extend(repeat_run(2, true));
        compressed.extend(raw_run(&[2]));
        compressed.extend(repeat_run(3, false));
        let decoded = read(&packet(0, -1, &compressed), 1).unwrap();
        assert_eq!(decoded.get(0), Some(&[NetInput(0xffff)][..]));
        assert_eq!(decoded.get(1), Some(&[NetInput(0xffff)][..]));
        assert_eq!(experiment_decode(0, &compressed), [0xffff, 0xffff]);
    }

    #[test]
    fn the_largest_healthy_message_is_read() {
        let inputs = frames(MAX_FRAMES, MAX_PLAYERS);
        let compressed = raw_run(&delta(&[0; MAX_PLAYERS], &inputs));
        let start = Frame::MAX - MAX_FRAMES as Frame;
        let decoded = read(&packet(start, Frame::MAX - 1, &compressed), MAX_PLAYERS).unwrap();
        assert_eq!(decoded.frames(), MAX_FRAMES);
        assert_eq!(decoded.last_frame(), Frame::MAX - 1);
        for ((_, read), sent) in decoded.iter().zip(&inputs) {
            assert!(read.iter().map(|i| i.0).eq(sent.iter().copied()));
        }
        assert_eq!(decoded.get(Frame::MIN), None);
        assert_eq!(decoded.get(Frame::MAX), None);
    }

    #[test]
    fn a_packet_truncated_at_any_byte_is_refused() {
        let compressed = raw_run(&delta(&[0, 0], &frames(3, 2)));
        let whole = packet(0, -1, &compressed);
        assert!(read(&whole, 2).is_ok());
        for length in 0..whole.len() {
            let error = refusal(&whole[..length], 2);
            let expected = if length < BYTES_LENGTH_AT + 8 {
                DecodeError::Truncated
            } else {
                DecodeError::BytesLength(compressed.len() as u64)
            };
            assert_eq!(error, expected, "cut at {length}");
        }
        // The compressed inputs cut inside their own packet.
        for length in 0..compressed.len() {
            let error = refusal(&packet(0, -1, &compressed[..length]), 2);
            assert!(
                matches!(error, DecodeError::NoFrames | DecodeError::TruncatedRun),
                "cut at {length}: {error:?}"
            );
        }
    }

    #[test]
    fn each_hostile_message_gets_its_error() {
        let one = raw_run(&delta(&[0], &frames(1, 1)));
        let good = packet(0, -1, &one);
        assert!(read(&good, 1).is_ok());
        let patched = |at: usize, bytes: &[u8]| {
            let mut out = good.clone();
            out[at..at + bytes.len()].copy_from_slice(bytes);
            out
        };
        let with = |compressed: &[u8]| packet(0, -1, compressed);
        use DecodeError::*;

        let mut too_long = good.clone();
        too_long.resize(MAX_PACKET + 1, 0);
        assert_eq!(refusal(&too_long, 1), PacketTooLong(MAX_PACKET + 1));
        assert_eq!(refusal(&[], 1), Truncated);
        assert_eq!(refusal(&patched(2, &7u32.to_le_bytes()), 1), NotInput(7));
        for count in [9, 1 << 40, u64::MAX] {
            let claimed = patched(6, &count.to_le_bytes());
            assert_eq!(refusal(&claimed, 1), TooManyStatuses(count));
        }
        assert_eq!(refusal(&patched(14, &[2]), 1), BadBool(2));
        assert_eq!(refusal(&patched(REQUESTED_AT, &[255]), 1), BadBool(255));
        for last in [-2, Frame::MIN, Frame::MAX] {
            let claimed = patched(15, &last.to_le_bytes());
            assert_eq!(refusal(&claimed, 1), StatusFrame(last));
        }
        for start in [-1, Frame::MIN, Frame::MAX] {
            assert_eq!(refusal(&packet(start, -1, &one), 1), StartFrame(start));
        }
        // Two frames from `MAX - 1`: the frame after the last one does not exist.
        let two = raw_run(&delta(&[0], &frames(2, 1)));
        assert_eq!(
            refusal(&packet(Frame::MAX - 1, -1, &two), 1),
            StartFrame(Frame::MAX - 1)
        );
        assert!(read(&packet(Frame::MAX - 2, -1, &two), 1).is_ok());
        for ack in [-2, Frame::MIN, Frame::MAX] {
            assert_eq!(refusal(&packet(0, ack, &one), 1), AckFrame(ack));
        }
        for length in [one.len() as u64 + 1, 1 << 40, u64::MAX] {
            let claimed = patched(BYTES_LENGTH_AT, &length.to_le_bytes());
            assert_eq!(refusal(&claimed, 1), BytesLength(length));
        }
        let shorter = patched(BYTES_LENGTH_AT, &(one.len() as u64 - 1).to_le_bytes());
        assert_eq!(refusal(&shorter, 1), TrailingBytes(1));
        let mut trailing = good.clone();
        trailing.push(0);
        assert_eq!(refusal(&trailing, 1), TrailingBytes(1));
        assert_eq!(refusal(&good, 0), BadReference(0));
        assert_eq!(refusal(&good, 9), BadReference(9));

        // Compressed inputs.
        assert_eq!(refusal(&with(&[0x80]), 1), TruncatedVarint);
        assert_eq!(refusal(&with(&[0x80, 0x80, 0x00]), 1), VarintTooLong);
        assert_eq!(refusal(&with(&[0xff; 64]), 1), VarintTooLong);
        // The varint of 10 bytes that overflows the addition of `varinteger`.
        let overflow = [0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f];
        assert_eq!(refusal(&with(&overflow), 1), VarintTooLong);
        // Giant repetitions: the longest a varint of 2 bytes holds, and a thousand of them.
        assert_eq!(refusal(&with(&repeat_run(4095, true)), 1), TooManyFrames);
        let many: Vec<u8> = repeat_run(4095, false).repeat(1000);
        assert_eq!(refusal(&with(&many), 8), TooManyFrames);
        // Runs of one byte until the limit is passed: 4 000 bytes of packet.
        assert_eq!(
            refusal(&with(&repeat_run(1, false).repeat(4000)), 1),
            TooManyFrames
        );
        for players in [1, MAX_PLAYERS] {
            let inputs = frames(MAX_FRAMES + 1, players);
            let compressed = raw_run(&delta(&vec![0; players], &inputs));
            assert_eq!(refusal(&with(&compressed), players), TooManyFrames);
        }
        assert_eq!(refusal(&with(&[0x10, 1, 2]), 1), TruncatedRun);
        assert_eq!(refusal(&with(&[]), 1), NoFrames);
        // Empty runs only.
        assert_eq!(refusal(&with(&[0, 1, 3]), 1), NoFrames);
        assert_eq!(refusal(&with(&raw_run(&[2, 0, 1])), 1), PartialFrame(3));
        assert_eq!(refusal(&with(&raw_run(&[4, 0, 1, 1])), 1), InputLength(4));
        assert_eq!(refusal(&with(&raw_run(&[0xff; 4])), 1), InputLength(0xffff));
        // A good frame, then a bad one: nothing is given.
        let second = [2, 0, 1, 0, 9, 0, 1, 0];
        assert_eq!(refusal(&with(&raw_run(&second)), 1), InputLength(9));
        // One player announced, two in the reference.
        assert_eq!(refusal(&good, 2), PartialFrame(4));
    }

    // Au moins 100 000 paquets au hasard, graine fixe : des octets quelconques, des entrées
    // compressées quelconques sous une enveloppe valide, et des messages sains abîmés.
    #[test]
    fn random_packets_never_panic_and_stay_within_bounds() {
        const ROUNDS: usize = 100_000;
        let mut draw = Draw(0x0013_003a);
        let mut packet_of = [0u8; MAX_PACKET + 8];
        let (mut read_ok, mut refused_inputs) = (0, 0);
        for round in 0..3 * ROUNDS {
            let players = 1 + draw.below(MAX_PLAYERS as u32) as usize;
            // Mostly short, sometimes up to past the packet limit.
            let longest = if round % 100 < 3 { MAX_PACKET + 8 } else { 80 };
            let length = draw.below(longest as u32 + 1) as usize;
            for byte in &mut packet_of[..length] {
                *byte = draw.next_u64() as u8;
            }
            let noise = &packet_of[..length];
            let packet = match round % 3 {
                0 => noise.to_vec(),
                1 => {
                    let start = draw.next_u64() as Frame;
                    let start = if draw.below(2) == 0 {
                        start
                    } else {
                        Frame::MAX - 2
                    };
                    let noise = &noise[..length.min(MAX_PACKET - 64)];
                    packet(start, -1, noise)
                }
                _ => {
                    let count = 1 + draw.below(140) as usize;
                    let compressed = raw_run(&delta(&vec![0; players], &frames(count, players)));
                    let mut healthy = packet(draw.below(1000) as Frame, -1, &compressed);
                    for _ in 0..draw.below(4) {
                        let at = draw.below(healthy.len() as u32) as usize;
                        healthy[at] ^= 1 << draw.below(8);
                    }
                    healthy
                }
            };
            let Ok(message) = InputMessage::parse(&packet) else {
                continue;
            };
            assert!(message.statuses().len() <= MAX_PLAYERS);
            assert!(message.compressed().len() <= packet.len());
            match message.decode(&vec![NetInput(0x5a5a); players]) {
                Ok(decoded) => {
                    read_ok += 1;
                    assert!((1..=MAX_FRAMES).contains(&decoded.frames()));
                    assert_eq!(decoded.players(), players);
                    assert!(decoded.last_frame().checked_add(1).is_some());
                    assert_eq!(decoded.iter().count(), decoded.frames());
                }
                Err(_) => refused_inputs += 1,
            }
        }
        // The draw reaches both sides of `decode`.
        assert!(read_ok > 10_000, "{read_ok}");
        assert!(refused_inputs > 10_000, "{refused_inputs}");
    }

    // Mémoire : le décodeur ne réserve rien sur le tas. Ce qu'il rend est `Copy`, donc sans
    // bloc possédé (vérifié à la compilation) ; et son code ne nomme aucun type qui en réserve.
    // `unsafe_code = "forbid"` interdit ici un allocateur compteur.
    #[test]
    fn the_decoder_owns_nothing_on_the_heap() {
        fn copy<T: Copy>() {}
        copy::<InputMessage<'_>>();
        copy::<DecodedInputs>();
        copy::<DecodeError>();
        let source = include_str!("ggrs_wire.rs");
        let (code, _) = source.split_once("#[cfg(test)]").unwrap();
        let forbidden = [
            "Vec",
            "vec!",
            "Box",
            "String",
            "format!",
            "collect",
            "to_owned",
            "to_vec",
            "Rc<",
            "Map",
            "Set<",
            "alloc",
            "bincode::",
        ];
        for line in code
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
        {
            for word in forbidden {
                assert!(!line.contains(word), "{word} in: {line}");
            }
        }
    }
}

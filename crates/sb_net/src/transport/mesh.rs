//! Transport en mémoire à N bouts (spec 006, critère 22) : de 2 à 8 bouts d'un même processus,
//! chacun relié aux autres par deux liens dirigés (un par sens), soit 56 liens à 8. C'est le
//! pendant à N de `memory::MemoryLink`, laissé tel quel pour les tests de la spec 003.
//!
//! - **Tours** : comme `MemoryLink`, le temps est compté en tours avancés à la main
//!   (`MemoryMesh::next_tour`), jamais lu sur l'horloge. Un message envoyé pendant le tour `t`
//!   arrive au tour `t + 1 + retard`, plus un décalage tiré entre 0 et `jitter_tours` ; il est
//!   perdu avec la probabilité `loss_percent` (`memory::LinkSettings`).
//! - **Réglages** : un réglage par défaut pour tous les liens, remplaçable lien dirigé par lien
//!   dirigé. Un changement vaut pour les messages envoyés ensuite ; ceux en route gardent leur
//!   tour d'arrivée.
//! - **Tirage** : chaque lien dirigé a son propre tirage, dérivé de la graine et du rang de ses
//!   deux bouts dans la liste donnée à `MemoryMesh::new`. Les pertes et décalages d'un lien ne
//!   dépendent que de la suite des envois sur ce lien : le trafic des autres liens, une coupure
//!   ou un message refusé ne les déplacent pas.
//! - **Ordre de livraison** : un bout reçoit les messages arrivés, de tous ses pairs, rangés par
//!   tour d'arrivée puis par ordre d'envoi dans tout le maillage.
//! - **Coupures** : d'un lien dirigé, des deux sens entre deux bouts, ou d'un bout entier (plus
//!   rien n'entre ni ne sort). Un lien est coupé si lui-même ou l'un de ses deux bouts l'est ; les
//!   coupures de lien et de bout sont indépendantes (rétablir un bout laisse ses liens coupés à
//!   part). Couper jette aussitôt les messages en route sur les liens qui deviennent coupés (le
//!   fil est coupé, ce qu'il portait est perdu) ; un message envoyé sur un lien coupé est jeté
//!   sans tirage. Rétablir rouvre le lien pour les messages envoyés ensuite.
//! - **Compteurs** par lien dirigé, en messages et en octets sérialisés au format de `wire`
//!   (ce que l'UDP ou Steam enverraient) : envoyés, perdus, coupés, livrés. Pour chaque lien,
//!   envoyés = perdus + coupés + livrés + en route. Par bout : messages mal adressés (hors du
//!   maillage, ou à soi-même) et trop gros (plus de `wire::MAX_PACKET` octets), jetés avant tout
//!   lien et tout tirage.
//!
//! Les messages de GGRS sont portés clonés ; la sérialisation ne sert qu'à mesurer et à refuser
//! les trop gros. Le maillage ne connaît pas la session : il ne fait que porter des messages
//! entre identifiants. Un seul fil (ADR 0010) : partage par `Rc<RefCell<_>>`.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use ggrs::{Message, NonBlockingSocket};

use super::memory::{Draw, LinkSettings};
use super::wire;
use crate::PeerId;

/// Fewest ends of a mesh.
pub const MIN_ENDS: usize = 2;
/// Most ends of a mesh: a group of 8 players.
pub const MAX_ENDS: usize = 8;

/// Why a mesh or one of its settings is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshError {
    /// A mesh has `MIN_ENDS` to `MAX_ENDS` ends: this many were given.
    EndCount(usize),
    /// This identifier is given twice.
    DuplicateId(PeerId),
    /// This identifier is not an end of the mesh.
    UnknownId(PeerId),
    /// A link joins two distinct ends: this one was given as both.
    SelfLink(PeerId),
    /// A loss above 100 %.
    Loss(u8),
}

impl fmt::Display for MeshError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MeshError::EndCount(count) => write!(
                f,
                "a memory mesh has {MIN_ENDS} to {MAX_ENDS} ends, not {count}"
            ),
            MeshError::DuplicateId(id) => write!(f, "{id:?} is given twice"),
            MeshError::UnknownId(id) => write!(f, "{id:?} is not an end of this mesh"),
            MeshError::SelfLink(id) => write!(f, "a link joins two distinct ends, not {id:?}"),
            MeshError::Loss(loss) => write!(f, "loss of {loss} %, expected 0 to 100"),
        }
    }
}

impl std::error::Error for MeshError {}

/// What one directed link carried since the mesh was created. Bytes are those of the messages
/// serialized as `wire` would send them. For every link, `sent = lost + cut + delivered +` the
/// messages still on their way (`MemoryMesh::link_in_flight`), in messages and in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MeshLinkStats {
    /// Messages handed to this link by its sender, whatever became of them.
    pub sent: u64,
    pub sent_bytes: u64,
    /// Messages lost by the draw.
    pub lost: u64,
    pub lost_bytes: u64,
    /// Messages dropped by a cut: sent while the link was cut, or on their way when it was cut.
    pub cut: u64,
    pub cut_bytes: u64,
    /// Messages handed to the receiving end.
    pub delivered: u64,
    pub delivered_bytes: u64,
}

impl MeshLinkStats {
    fn add(&mut self, other: &MeshLinkStats) {
        self.sent += other.sent;
        self.sent_bytes += other.sent_bytes;
        self.lost += other.lost;
        self.lost_bytes += other.lost_bytes;
        self.cut += other.cut;
        self.cut_bytes += other.cut_bytes;
        self.delivered += other.delivered;
        self.delivered_bytes += other.delivered_bytes;
    }
}

/// Messages an end sent that no link took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MeshEndStats {
    /// Messages to an identifier outside the mesh, or to the sender itself: dropped.
    pub misaddressed: u64,
    /// Messages longer than `wire::MAX_PACKET` once serialized: dropped, as UDP and Steam do.
    pub too_large: u64,
}

/// The mesh and its queues. The test keeps it to count tours, change settings, cut and restore,
/// and read the counters.
pub struct MemoryMesh {
    shared: Rc<RefCell<Mesh>>,
}

/// One end of a memory mesh, given to a session.
pub struct MeshSocket {
    shared: Rc<RefCell<Mesh>>,
    end: usize,
}

struct Mesh {
    ids: Vec<PeerId>,
    defaults: LinkSettings,
    /// `links[from * n + to]`; the diagonal is never used.
    links: Vec<Link>,
    end_cut: Vec<bool>,
    end_stats: Vec<MeshEndStats>,
    tour: u64,
    /// Order of sending in the whole mesh, to keep it among messages due at the same tour.
    next_sequence: u64,
    /// `in_flight[end]`: messages on their way to `end`.
    in_flight: Vec<Vec<InFlight>>,
    /// Reused serialization buffer.
    out: Vec<u8>,
}

struct Link {
    /// `None`: the mesh defaults.
    settings: Option<LinkSettings>,
    cut: bool,
    draw: Draw,
    stats: MeshLinkStats,
}

struct InFlight {
    due: u64,
    sequence: u64,
    from: usize,
    bytes: u64,
    message: Message,
}

impl MemoryMesh {
    /// A mesh between `ids`, in this order, and one socket per end, in the same order. `seed`
    /// drives loss and jitter of every link. Refused: fewer than `MIN_ENDS` or more than
    /// `MAX_ENDS` ends, an identifier given twice, a loss above 100 %.
    pub fn new(
        ids: &[PeerId],
        defaults: LinkSettings,
        seed: u64,
    ) -> Result<(Self, Vec<MeshSocket>), MeshError> {
        let n = ids.len();
        if !(MIN_ENDS..=MAX_ENDS).contains(&n) {
            return Err(MeshError::EndCount(n));
        }
        for (rank, id) in ids.iter().enumerate() {
            if ids[..rank].contains(id) {
                return Err(MeshError::DuplicateId(*id));
            }
        }
        check(defaults)?;
        let links = (0..n * n)
            .map(|index| Link {
                settings: None,
                cut: false,
                draw: link_draw(seed, index / n, index % n),
                stats: MeshLinkStats::default(),
            })
            .collect();
        let shared = Rc::new(RefCell::new(Mesh {
            ids: ids.to_vec(),
            defaults,
            links,
            end_cut: vec![false; n],
            end_stats: vec![MeshEndStats::default(); n],
            tour: 0,
            next_sequence: 0,
            in_flight: (0..n).map(|_| Vec::new()).collect(),
            out: Vec::with_capacity(wire::MAX_PACKET),
        }));
        let sockets = (0..n)
            .map(|end| MeshSocket {
                shared: Rc::clone(&shared),
                end,
            })
            .collect();
        Ok((MemoryMesh { shared }, sockets))
    }

    /// The ends, in the order given at creation.
    pub fn ids(&self) -> Vec<PeerId> {
        self.shared.borrow().ids.clone()
    }

    /// Ends the current tour: messages due at the next one become receivable.
    pub fn next_tour(&self) {
        self.shared.borrow_mut().tour += 1;
    }

    /// The current tour, 0 at creation.
    pub fn tour(&self) -> u64 {
        self.shared.borrow().tour
    }

    /// Changes the settings of every link that has none of its own, for the messages sent
    /// from now on.
    pub fn set_defaults(&self, settings: LinkSettings) -> Result<(), MeshError> {
        check(settings)?;
        self.shared.borrow_mut().defaults = settings;
        Ok(())
    }

    pub fn defaults(&self) -> LinkSettings {
        self.shared.borrow().defaults
    }

    /// Gives the link from `from` to `to` its own settings (`Some`), or back the defaults
    /// (`None`), for the messages sent from now on. The other way keeps its own.
    pub fn set_link_settings(
        &self,
        from: PeerId,
        to: PeerId,
        settings: Option<LinkSettings>,
    ) -> Result<(), MeshError> {
        if let Some(settings) = settings {
            check(settings)?;
        }
        let mut mesh = self.shared.borrow_mut();
        let link = mesh.link(from, to)?;
        mesh.links[link].settings = settings;
        Ok(())
    }

    /// The settings the link from `from` to `to` applies: its own, or the defaults.
    pub fn link_settings(&self, from: PeerId, to: PeerId) -> Result<LinkSettings, MeshError> {
        let mesh = self.shared.borrow();
        let link = mesh.link(from, to)?;
        Ok(mesh.links[link].settings.unwrap_or(mesh.defaults))
    }

    /// Cuts (`true`) or restores (`false`) the link from `from` to `to` alone; the other way
    /// is left as it is. Cutting drops the messages on their way on this link.
    pub fn set_link_cut(&self, from: PeerId, to: PeerId, cut: bool) -> Result<(), MeshError> {
        let mut mesh = self.shared.borrow_mut();
        let link = mesh.link(from, to)?;
        mesh.links[link].cut = cut;
        mesh.drop_cut_in_flight();
        Ok(())
    }

    /// Cuts or restores both links between `a` and `b`.
    pub fn set_pair_cut(&self, a: PeerId, b: PeerId, cut: bool) -> Result<(), MeshError> {
        let mut mesh = self.shared.borrow_mut();
        let there = mesh.link(a, b)?;
        let back = mesh.link(b, a)?;
        mesh.links[there].cut = cut;
        mesh.links[back].cut = cut;
        mesh.drop_cut_in_flight();
        Ok(())
    }

    /// Cuts or restores a whole end: cut, nothing leaves it and nothing reaches it, and the
    /// messages on their way from or to it are dropped. Restoring it leaves the links cut on
    /// their own cut.
    pub fn set_end_cut(&self, id: PeerId, cut: bool) -> Result<(), MeshError> {
        let mut mesh = self.shared.borrow_mut();
        let end = mesh.end(id)?;
        mesh.end_cut[end] = cut;
        mesh.drop_cut_in_flight();
        Ok(())
    }

    /// Whether the end `id` is cut as a whole.
    pub fn end_cut(&self, id: PeerId) -> Result<bool, MeshError> {
        let mesh = self.shared.borrow();
        Ok(mesh.end_cut[mesh.end(id)?])
    }

    /// Whether the link from `from` to `to` drops what is sent on it: cut on its own, or one of
    /// its ends is.
    pub fn link_cut(&self, from: PeerId, to: PeerId) -> Result<bool, MeshError> {
        let mesh = self.shared.borrow();
        let link = mesh.link(from, to)?;
        Ok(mesh.is_cut(link))
    }

    /// Counters of the link from `from` to `to`.
    pub fn link_stats(&self, from: PeerId, to: PeerId) -> Result<MeshLinkStats, MeshError> {
        let mesh = self.shared.borrow();
        let link = mesh.link(from, to)?;
        Ok(mesh.links[link].stats)
    }

    /// Counters of every link, added up.
    pub fn total_stats(&self) -> MeshLinkStats {
        let mut total = MeshLinkStats::default();
        for link in &self.shared.borrow().links {
            total.add(&link.stats);
        }
        total
    }

    /// Messages the end `id` sent that no link took.
    pub fn end_stats(&self, id: PeerId) -> Result<MeshEndStats, MeshError> {
        let mesh = self.shared.borrow();
        Ok(mesh.end_stats[mesh.end(id)?])
    }

    /// Messages on their way on the link from `from` to `to`.
    pub fn link_in_flight(&self, from: PeerId, to: PeerId) -> Result<usize, MeshError> {
        let mesh = self.shared.borrow();
        let (sender, receiver) = (mesh.end(from)?, mesh.end(to)?);
        mesh.link(from, to)?;
        Ok(mesh.in_flight[receiver]
            .iter()
            .filter(|message| message.from == sender)
            .count())
    }

    /// Messages on their way in the whole mesh.
    pub fn in_flight(&self) -> usize {
        self.shared.borrow().in_flight.iter().map(Vec::len).sum()
    }
}

impl MeshSocket {
    /// Identifier of this end.
    pub fn id(&self) -> PeerId {
        self.shared.borrow().ids[self.end]
    }

    /// Identifiers of the other ends, in the order of the mesh: the addresses this socket
    /// sends to.
    pub fn peers(&self) -> Vec<PeerId> {
        let mesh = self.shared.borrow();
        let own = mesh.ids[self.end];
        mesh.ids.iter().copied().filter(|id| *id != own).collect()
    }
}

impl NonBlockingSocket<PeerId> for MeshSocket {
    fn send_to(&mut self, msg: &Message, addr: &PeerId) {
        let mut mesh = self.shared.borrow_mut();
        let mesh = &mut *mesh;
        let from = self.end;
        let to = match mesh.ids.iter().position(|id| id == addr) {
            Some(to) if to != from => to,
            _ => {
                mesh.end_stats[from].misaddressed += 1;
                return;
            }
        };
        if !wire::encode(msg, &mut mesh.out) {
            mesh.end_stats[from].too_large += 1;
            return;
        }
        let bytes = mesh.out.len() as u64;
        let index = from * mesh.ids.len() + to;
        let cut = mesh.is_cut(index);
        let settings = mesh.links[index].settings.unwrap_or(mesh.defaults);
        let link = &mut mesh.links[index];
        link.stats.sent += 1;
        link.stats.sent_bytes += bytes;
        if cut {
            link.stats.cut += 1;
            link.stats.cut_bytes += bytes;
            return;
        }
        if link.draw.below(100) < u32::from(settings.loss_percent) {
            link.stats.lost += 1;
            link.stats.lost_bytes += bytes;
            return;
        }
        let jitter = match settings.jitter_tours {
            0 => 0,
            max => link.draw.below(max.saturating_add(1)),
        };
        let due = mesh.tour + 1 + u64::from(settings.delay_tours) + u64::from(jitter);
        let sequence = mesh.next_sequence;
        mesh.next_sequence += 1;
        mesh.in_flight[to].push(InFlight {
            due,
            sequence,
            from,
            bytes,
            message: msg.clone(),
        });
    }

    fn receive_all_messages(&mut self) -> Vec<(PeerId, Message)> {
        let mut mesh = self.shared.borrow_mut();
        let mesh = &mut *mesh;
        let tour = mesh.tour;
        let n = mesh.ids.len();
        let (mut arrived, waiting): (Vec<InFlight>, Vec<InFlight>) =
            std::mem::take(&mut mesh.in_flight[self.end])
                .into_iter()
                .partition(|message| message.due <= tour);
        mesh.in_flight[self.end] = waiting;
        arrived.sort_by_key(|message| (message.due, message.sequence));
        arrived
            .into_iter()
            .map(|message| {
                let stats = &mut mesh.links[message.from * n + self.end].stats;
                stats.delivered += 1;
                stats.delivered_bytes += message.bytes;
                (mesh.ids[message.from], message.message)
            })
            .collect()
    }
}

impl Mesh {
    fn end(&self, id: PeerId) -> Result<usize, MeshError> {
        self.ids
            .iter()
            .position(|end| *end == id)
            .ok_or(MeshError::UnknownId(id))
    }

    /// Index in `links` of the link from `from` to `to`.
    fn link(&self, from: PeerId, to: PeerId) -> Result<usize, MeshError> {
        let (sender, receiver) = (self.end(from)?, self.end(to)?);
        if sender == receiver {
            return Err(MeshError::SelfLink(from));
        }
        Ok(sender * self.ids.len() + receiver)
    }

    fn is_cut(&self, link: usize) -> bool {
        let n = self.ids.len();
        self.links[link].cut || self.end_cut[link / n] || self.end_cut[link % n]
    }

    /// Drops, and counts, the messages on their way on links that are now cut.
    fn drop_cut_in_flight(&mut self) {
        let n = self.ids.len();
        for to in 0..n {
            let queue = std::mem::take(&mut self.in_flight[to]);
            let (dropped, kept): (Vec<InFlight>, Vec<InFlight>) = queue
                .into_iter()
                .partition(|message| self.is_cut(message.from * n + to));
            for message in dropped {
                let stats = &mut self.links[message.from * n + to].stats;
                stats.cut += 1;
                stats.cut_bytes += message.bytes;
            }
            self.in_flight[to] = kept;
        }
    }
}

fn check(settings: LinkSettings) -> Result<(), MeshError> {
    if settings.loss_percent > 100 {
        return Err(MeshError::Loss(settings.loss_percent));
    }
    Ok(())
}

/// The draw of the link from rank `from` to rank `to`: one SplitMix64 step over the seed mixed
/// with the link, so that every link has its own sequence.
fn link_draw(seed: u64, from: usize, to: usize) -> Draw {
    let link = (from * MAX_ENDS + to) as u64 + 1;
    let mut mix = Draw(seed ^ link.wrapping_mul(0xd6e8_feb8_6659_fd93));
    Draw(mix.next_u64())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::wire::tests::input_bytes;

    fn ids(n: usize) -> Vec<PeerId> {
        (0..n as u64).map(|rank| PeerId(100 + rank)).collect()
    }

    /// A GGRS message told apart by its header, as in the tests of `memory`: a `KeepAlive`
    /// (variant 7) read from its `bincode` form, 6 bytes once serialized.
    fn message(tag: u16) -> Message {
        let [low, high] = tag.to_le_bytes();
        bincode::deserialize(&[low, high, 7, 0, 0, 0]).expect("a KeepAlive message")
    }

    const MESSAGE_BYTES: u64 = 6;

    fn tag(got: &Message) -> u16 {
        let bytes = bincode::serialize(got).expect("a GGRS message serializes");
        assert_eq!(bytes[2..], [7, 0, 0, 0], "a message built by `message`");
        u16::from_le_bytes([bytes[0], bytes[1]])
    }

    /// Received messages as `(sender, tag)`.
    fn received(socket: &mut MeshSocket) -> Vec<(PeerId, u16)> {
        socket
            .receive_all_messages()
            .into_iter()
            .map(|(from, got)| (from, tag(&got)))
            .collect()
    }

    fn mesh(n: usize, settings: LinkSettings, seed: u64) -> (MemoryMesh, Vec<MeshSocket>) {
        MemoryMesh::new(&ids(n), settings, seed).expect("a valid mesh")
    }

    /// Every end sends one message to every other end, tagged `100 * tour + 10 * from + to`
    /// (ranks), in the order of the ends then of the addresses.
    fn send_all_to_all(sockets: &mut [MeshSocket], tour: u16) {
        let all: Vec<PeerId> = sockets.iter().map(MeshSocket::id).collect();
        for (from, socket) in sockets.iter_mut().enumerate() {
            for (to, addr) in all.iter().enumerate() {
                if to != from {
                    socket.send_to(&message(100 * tour + 10 * from as u16 + to as u16), addr);
                }
            }
        }
    }

    fn assert_balanced(mesh: &MemoryMesh) {
        let all = mesh.ids();
        for from in &all {
            for to in all.iter().filter(|to| *to != from) {
                let stats = mesh.link_stats(*from, *to).unwrap();
                let on_the_way = mesh.link_in_flight(*from, *to).unwrap() as u64;
                assert_eq!(
                    stats.sent,
                    stats.lost + stats.cut + stats.delivered + on_the_way,
                    "{from:?} to {to:?}: {stats:?}, {on_the_way} on the way"
                );
                assert_eq!(stats.sent_bytes, stats.sent * MESSAGE_BYTES);
                assert_eq!(stats.lost_bytes, stats.lost * MESSAGE_BYTES);
                assert_eq!(stats.cut_bytes, stats.cut * MESSAGE_BYTES);
                assert_eq!(stats.delivered_bytes, stats.delivered * MESSAGE_BYTES);
            }
        }
    }

    // Bornes : de 2 à 8 bouts, identifiants distincts, perte de 0 à 100 %, liens entre deux
    // bouts distincts du maillage. Tout refus est une erreur lisible, sans panique.
    #[test]
    fn a_mesh_has_2_to_8_distinct_ends_and_refuses_the_rest() {
        for n in [0, 1, 9, 16] {
            let refused = MemoryMesh::new(&ids(n), LinkSettings::default(), 1).err();
            assert_eq!(refused, Some(MeshError::EndCount(n)), "{n} ends");
        }
        assert_eq!(
            MeshError::EndCount(9).to_string(),
            "a memory mesh has 2 to 8 ends, not 9"
        );
        for n in MIN_ENDS..=MAX_ENDS {
            let (mesh, sockets) = mesh(n, LinkSettings::default(), 1);
            assert_eq!(mesh.ids(), ids(n));
            assert_eq!(sockets.len(), n);
            for (rank, socket) in sockets.iter().enumerate() {
                assert_eq!(socket.id(), ids(n)[rank]);
                assert_eq!(socket.peers().len(), n - 1);
                assert!(!socket.peers().contains(&socket.id()));
            }
        }
        let twice = [PeerId(1), PeerId(2), PeerId(1)];
        assert_eq!(
            MemoryMesh::new(&twice, LinkSettings::default(), 1).err(),
            Some(MeshError::DuplicateId(PeerId(1)))
        );
        let lossy = LinkSettings {
            loss_percent: 101,
            ..LinkSettings::default()
        };
        assert_eq!(
            MemoryMesh::new(&ids(3), lossy, 1).err(),
            Some(MeshError::Loss(101))
        );

        let (mesh, _) = mesh(3, LinkSettings::default(), 1);
        let (a, b) = (ids(3)[0], ids(3)[1]);
        let stranger = PeerId(99);
        assert_eq!(mesh.set_defaults(lossy), Err(MeshError::Loss(101)));
        assert_eq!(
            mesh.set_link_settings(a, b, Some(lossy)),
            Err(MeshError::Loss(101))
        );
        assert_eq!(
            mesh.set_link_cut(a, stranger, true),
            Err(MeshError::UnknownId(stranger))
        );
        assert_eq!(mesh.set_pair_cut(a, a, true), Err(MeshError::SelfLink(a)));
        assert_eq!(
            mesh.set_end_cut(stranger, true),
            Err(MeshError::UnknownId(stranger))
        );
        assert_eq!(mesh.link_stats(b, b), Err(MeshError::SelfLink(b)));
        assert_eq!(
            mesh.end_stats(stranger),
            Err(MeshError::UnknownId(stranger))
        );
        assert_eq!(mesh.defaults(), LinkSettings::default(), "nothing changed");
        assert!(!mesh.link_cut(a, b).unwrap());
    }

    // Critère 22 : sans retard ni perte, entre 8 bouts, tout arrive au tour suivant, de chaque
    // pair, dans l'ordre des envois.
    #[test]
    fn eight_ends_exchange_everything_at_the_next_tour_in_sending_order() {
        let (mesh, mut sockets) = mesh(8, LinkSettings::default(), 1);
        let all = ids(8);
        send_all_to_all(&mut sockets, 0);
        for socket in &mut sockets {
            assert!(received(socket).is_empty(), "same tour: nothing yet");
        }
        assert_eq!(mesh.in_flight(), 56);
        mesh.next_tour();
        for (to, socket) in sockets.iter_mut().enumerate() {
            let expected: Vec<(PeerId, u16)> = (0..8)
                .filter(|from| *from != to)
                .map(|from| (all[from], 10 * from as u16 + to as u16))
                .collect();
            assert_eq!(received(socket), expected, "end {to}");
            assert!(received(socket).is_empty(), "each message once");
        }
        assert_eq!(mesh.in_flight(), 0);
        let total = mesh.total_stats();
        assert_eq!((total.sent, total.delivered), (56, 56));
        assert_eq!(total.delivered_bytes, 56 * MESSAGE_BYTES);
        assert_balanced(&mesh);
    }

    // Critère 22 : retard par lien. Les 7 autres envoient au bout 0 au même tour, avec un
    // retard qui décroît avec leur rang : il reçoit un message par tour, du rang 7 au rang 1.
    #[test]
    fn per_link_delays_set_the_arrival_order() {
        let (mesh, mut sockets) = mesh(8, LinkSettings::default(), 1);
        let all = ids(8);
        for from in 1..8 {
            let settings = LinkSettings {
                delay_tours: 7 - from as u32,
                ..LinkSettings::default()
            };
            mesh.set_link_settings(all[from], all[0], Some(settings))
                .unwrap();
            assert_eq!(mesh.link_settings(all[from], all[0]).unwrap(), settings);
            assert_eq!(
                mesh.link_settings(all[0], all[from]).unwrap(),
                LinkSettings::default(),
                "the other way keeps the defaults"
            );
        }
        for (from, socket) in sockets.iter_mut().enumerate().skip(1) {
            socket.send_to(&message(from as u16), &all[0]);
        }
        let mut arrivals = Vec::new();
        for _ in 0..7 {
            mesh.next_tour();
            let got = received(&mut sockets[0]);
            assert_eq!(got.len(), 1, "one message per tour: {got:?}");
            arrivals.push(got[0]);
        }
        let expected: Vec<(PeerId, u16)> =
            (1..8).rev().map(|from| (all[from], from as u16)).collect();
        assert_eq!(arrivals, expected);

        // Retour au réglage par défaut : au tour suivant.
        mesh.set_link_settings(all[1], all[0], None).unwrap();
        assert_eq!(
            mesh.link_settings(all[1], all[0]).unwrap(),
            LinkSettings::default()
        );
        sockets[1].send_to(&message(42), &all[0]);
        mesh.next_tour();
        assert_eq!(received(&mut sockets[0]), vec![(all[1], 42)]);
    }

    // Critère 22 : gigue par lien, dans ses bornes, avec désordre ; à arrivée égale, l'ordre
    // d'envoi tient.
    #[test]
    fn jitter_keeps_each_message_within_its_bounds_and_reorders() {
        let settings = LinkSettings {
            delay_tours: 2,
            jitter_tours: 3,
            loss_percent: 0,
        };
        let (mesh, mut sockets) = mesh(8, settings, 11);
        let mut arrivals: Vec<Vec<u16>> = vec![Vec::new(); 8];
        for tour in 0..40u16 {
            send_all_to_all(&mut sockets, tour);
            for (to, socket) in sockets.iter_mut().enumerate() {
                for (_, got) in received(socket) {
                    let late = tour - got / 100;
                    assert!((3..=6).contains(&late), "{got} arrived {late} tours late");
                    arrivals[to].push(got);
                }
            }
            mesh.next_tour();
        }
        assert!(
            arrivals
                .iter()
                .any(|got| got.windows(2).any(|pair| pair[0] / 100 > pair[1] / 100)),
            "jitter never reordered"
        );
        assert_balanced(&mesh);
    }

    /// 60 tours of all-to-all traffic on 8 ends with loss and jitter: every reception, tour by
    /// tour, and the counters of every link.
    fn lossy_run(seed: u64) -> (Vec<Vec<(PeerId, u16)>>, Vec<MeshLinkStats>) {
        let settings = LinkSettings {
            delay_tours: 1,
            jitter_tours: 3,
            loss_percent: 20,
        };
        let (mesh, mut sockets) = mesh(8, settings, seed);
        let mut log = Vec::new();
        for tour in 0..60u16 {
            send_all_to_all(&mut sockets, tour);
            for socket in &mut sockets {
                log.push(received(socket));
            }
            mesh.next_tour();
        }
        assert_balanced(&mesh);
        let all = ids(8);
        let mut stats = Vec::new();
        for from in &all {
            for to in all.iter().filter(|to| *to != from) {
                stats.push(mesh.link_stats(*from, *to).unwrap());
            }
        }
        (log, stats)
    }

    // Critère 22 : perte et gigue tirées d'une graine. Deux exécutions identiques à graine égale,
    // autres pertes à une autre graine ; la perte tirée reste proche de 20 % sur chaque lien.
    #[test]
    fn loss_and_jitter_follow_the_seed() {
        let first = lossy_run(7);
        assert_eq!(lossy_run(7), first, "same seed, same run");
        assert_ne!(lossy_run(8).0, first.0, "another seed, another run");
        for stats in &first.1 {
            assert_eq!(stats.sent, 60);
            assert!((3..=24).contains(&stats.lost), "{} lost of 60", stats.lost);
        }
        let lost: u64 = first.1.iter().map(|stats| stats.lost).sum();
        assert!((560..=1120).contains(&lost), "{lost} lost of 3360");
    }

    // Chaque lien a son tirage : ce qu'un lien perd ne dépend pas du trafic des autres liens.
    #[test]
    fn a_link_draws_alone() {
        let settings = LinkSettings {
            delay_tours: 0,
            jitter_tours: 2,
            loss_percent: 40,
        };
        let all = ids(4);
        let run = |crowded: bool| {
            let (mesh, mut sockets) = mesh(4, settings, 3);
            let mut got = Vec::new();
            for tour in 0..50u16 {
                if crowded {
                    send_all_to_all(&mut sockets, tour);
                    mesh.set_end_cut(all[3], tour % 2 == 0).unwrap();
                } else {
                    sockets[0].send_to(&message(100 * tour + 1), &all[1]);
                }
                got.extend(
                    received(&mut sockets[1])
                        .into_iter()
                        .filter(|(from, _)| *from == all[0]),
                );
                mesh.next_tour();
            }
            (got, mesh.link_stats(all[0], all[1]).unwrap())
        };
        assert_eq!(run(true), run(false));
    }

    // Le lien dont on suit le tirage, coupé puis rétabli : ses messages refusés pendant la
    // coupure ne consomment aucun tirage. Après la coupure, il perd et décale exactement comme un
    // lien sur lequel rien n'a été envoyé pendant ce temps.
    #[test]
    fn cutting_and_restoring_a_link_does_not_move_its_own_draw() {
        let settings = LinkSettings {
            delay_tours: 0,
            jitter_tours: 2,
            loss_percent: 40,
        };
        let all = ids(3);
        let (quiet, cut) = (10..15u16, 15..25u16);
        let run = |with_cut: bool| {
            let (mesh, mut sockets) = mesh(3, settings, 5);
            let mut got = Vec::new();
            for tour in 0..50u16 {
                if with_cut && tour == cut.start {
                    mesh.set_link_cut(all[0], all[1], true).unwrap();
                }
                if with_cut && tour == cut.end {
                    mesh.set_link_cut(all[0], all[1], false).unwrap();
                }
                // Rien en route au début de la coupure (5 tours de silence avant, gigue de 2) ;
                // sans coupure, rien n'est envoyé pendant ces tours-là.
                let silent = quiet.contains(&tour) || (!with_cut && cut.contains(&tour));
                if !silent {
                    sockets[0].send_to(&message(100 * tour + 1), &all[1]);
                }
                got.extend(received(&mut sockets[1]));
                mesh.next_tour();
            }
            for _ in 0..3 {
                got.extend(received(&mut sockets[1]));
                mesh.next_tour();
            }
            (got, mesh.link_stats(all[0], all[1]).unwrap())
        };
        let (with_cut, cut_stats) = run(true);
        let (without, plain_stats) = run(false);
        assert_eq!(with_cut, without, "same losses and arrivals after the cut");
        assert_eq!(cut_stats.cut, 10, "{cut_stats:?}");
        assert_eq!(cut_stats.sent, plain_stats.sent + 10);
        assert_eq!(
            (cut_stats.lost, cut_stats.delivered),
            (plain_stats.lost, plain_stats.delivered)
        );
        assert!(
            plain_stats.lost > 0 && plain_stats.delivered > 0,
            "{plain_stats:?}"
        );
        assert!(with_cut.iter().all(|(_, tag)| !(1501..2500).contains(tag)));
    }

    // Critère 22 : coupure d'un bout entier. Plus rien n'entre ni ne sort, ce qui était en route
    // vers lui ou depuis lui est jeté ; les 7 autres échangent comme avant. Rétabli, il échange
    // de nouveau.
    #[test]
    fn a_cut_end_neither_sends_nor_receives_while_the_seven_others_go_on() {
        let settings = LinkSettings {
            delay_tours: 2,
            ..LinkSettings::default()
        };
        let (mesh, mut sockets) = mesh(8, settings, 1);
        let all = ids(8);
        let cut = all[3];
        send_all_to_all(&mut sockets, 0);
        mesh.next_tour();
        mesh.set_end_cut(cut, true).unwrap();
        assert!(mesh.end_cut(cut).unwrap());
        assert!(mesh.link_cut(cut, all[0]).unwrap() && mesh.link_cut(all[0], cut).unwrap());
        assert!(!mesh.link_cut(all[0], all[1]).unwrap());
        assert_eq!(
            mesh.in_flight(),
            42,
            "the 14 messages to and from it dropped"
        );
        for tour in 1..10u16 {
            send_all_to_all(&mut sockets, tour);
            for (rank, socket) in sockets.iter_mut().enumerate() {
                let got = received(socket);
                if rank == 3 {
                    assert!(got.is_empty(), "tour {tour}: the cut end received {got:?}");
                    continue;
                }
                if tour >= 3 {
                    assert_eq!(got.len(), 6, "tour {tour}, end {rank}: {got:?}");
                }
                assert!(got.iter().all(|(from, _)| *from != cut));
            }
            mesh.next_tour();
        }
        for other in all.iter().filter(|id| **id != cut) {
            let out = mesh.link_stats(cut, *other).unwrap();
            let into = mesh.link_stats(*other, cut).unwrap();
            assert_eq!((out.sent, out.cut, out.delivered), (10, 10, 0));
            assert_eq!((into.sent, into.cut, into.delivered), (10, 10, 0));
        }
        assert_balanced(&mesh);

        mesh.set_end_cut(cut, false).unwrap();
        assert!(!mesh.end_cut(cut).unwrap());
        send_all_to_all(&mut sockets, 10);
        for _ in 0..3 {
            mesh.next_tour();
        }
        assert_eq!(received(&mut sockets[3]).len(), 7, "restored: it receives");
        assert!(
            received(&mut sockets[0]).contains(&(cut, 1030)),
            "restored: it sends"
        );
        assert_balanced(&mesh);
    }

    // Critère 22 : coupure d'un seul lien dirigé, puis des deux sens, puis réparation. Les
    // autres liens ne bougent pas ; coupures de lien et de bout sont indépendantes.
    #[test]
    fn a_single_link_can_be_cut_one_way_or_both_and_restored() {
        let (mesh, mut sockets) = mesh(8, LinkSettings::default(), 1);
        let all = ids(8);
        let (a, b) = (all[2], all[5]);
        let exchange = |sockets: &mut Vec<MeshSocket>, tour: u16| {
            send_all_to_all(sockets, tour);
            mesh.next_tour();
            sockets.iter_mut().map(received).collect::<Vec<_>>()
        };

        mesh.set_link_cut(a, b, true).unwrap();
        assert!(mesh.link_cut(a, b).unwrap());
        assert!(!mesh.link_cut(b, a).unwrap());
        let got = exchange(&mut sockets, 0);
        assert!(!got[5].iter().any(|(from, _)| *from == a), "a to b is cut");
        assert_eq!(got[5].len(), 6);
        assert!(got[2].contains(&(b, 52)), "b to a is open");
        for (rank, received) in got.iter().enumerate() {
            if rank != 5 {
                assert_eq!(received.len(), 7, "end {rank}");
            }
        }

        mesh.set_pair_cut(a, b, true).unwrap();
        let got = exchange(&mut sockets, 1);
        assert!(!got[5].iter().any(|(from, _)| *from == a));
        assert!(!got[2].iter().any(|(from, _)| *from == b));
        assert_eq!((got[2].len(), got[5].len(), got[0].len()), (6, 6, 7));

        // Le bout coupé puis rétabli laisse son lien coupé à part.
        mesh.set_pair_cut(a, b, false).unwrap();
        mesh.set_link_cut(a, b, true).unwrap();
        mesh.set_end_cut(a, true).unwrap();
        mesh.set_end_cut(a, false).unwrap();
        assert!(mesh.link_cut(a, b).unwrap());
        assert!(!mesh.link_cut(b, a).unwrap());
        assert!(!mesh.link_cut(a, all[0]).unwrap());

        mesh.set_link_cut(a, b, false).unwrap();
        let got = exchange(&mut sockets, 2);
        assert!(got.iter().all(|received| received.len() == 7), "{got:?}");
        let stats = mesh.link_stats(a, b).unwrap();
        assert_eq!((stats.sent, stats.cut, stats.delivered), (3, 2, 1));
        let stats = mesh.link_stats(b, a).unwrap();
        assert_eq!((stats.sent, stats.cut, stats.delivered), (3, 1, 2));
        assert_balanced(&mesh);
    }

    // Une coupure jette ce qui est en route sur le lien, pas ce qui est en route ailleurs.
    #[test]
    fn cutting_a_link_drops_what_is_on_its_way_on_it_only() {
        let settings = LinkSettings {
            delay_tours: 3,
            ..LinkSettings::default()
        };
        let (mesh, mut sockets) = mesh(3, settings, 1);
        let all = ids(3);
        sockets[0].send_to(&message(1), &all[1]);
        sockets[0].send_to(&message(2), &all[2]);
        sockets[1].send_to(&message(3), &all[0]);
        mesh.set_link_cut(all[0], all[1], true).unwrap();
        mesh.set_link_cut(all[0], all[1], false).unwrap();
        for _ in 0..4 {
            mesh.next_tour();
        }
        assert!(received(&mut sockets[1]).is_empty());
        assert_eq!(received(&mut sockets[2]), vec![(all[0], 2)]);
        assert_eq!(received(&mut sockets[0]), vec![(all[1], 3)]);
        let stats = mesh.link_stats(all[0], all[1]).unwrap();
        assert_eq!(
            stats,
            MeshLinkStats {
                sent: 1,
                sent_bytes: MESSAGE_BYTES,
                cut: 1,
                cut_bytes: MESSAGE_BYTES,
                ..MeshLinkStats::default()
            }
        );
    }

    // Critère 22 : compteurs exacts, en messages et en octets, et messages refusés avant tout
    // lien : hors du maillage, à soi-même, trop gros pour `wire`. Les refus ne tirent rien.
    #[test]
    fn the_counters_are_exact() {
        let (mesh, mut sockets) = mesh(3, LinkSettings::default(), 9);
        let all = ids(3);
        let lossy = LinkSettings {
            loss_percent: 100,
            ..LinkSettings::default()
        };
        mesh.set_link_settings(all[0], all[2], Some(lossy)).unwrap();
        for tag in 0..5 {
            sockets[0].send_to(&message(tag), &all[1]);
            sockets[0].send_to(&message(tag), &all[2]);
        }
        sockets[0].send_to(&message(9), &all[0]);
        sockets[0].send_to(&message(9), &PeerId(99));
        let huge: Message = bincode::deserialize(&input_bytes(2, &[3; wire::MAX_PACKET])).unwrap();
        sockets[0].send_to(&huge, &all[1]);
        sockets[0].send_to(&huge, &PeerId(99));
        mesh.set_link_cut(all[1], all[0], true).unwrap();
        sockets[1].send_to(&message(7), &all[0]);
        sockets[1].send_to(&message(8), &all[2]);
        mesh.next_tour();
        assert_eq!(received(&mut sockets[1]).len(), 5);
        assert_eq!(received(&mut sockets[2]), vec![(all[1], 8)]);
        assert!(received(&mut sockets[0]).is_empty());

        let bytes = |count: u64| count * MESSAGE_BYTES;
        assert_eq!(
            mesh.link_stats(all[0], all[1]).unwrap(),
            MeshLinkStats {
                sent: 5,
                sent_bytes: bytes(5),
                delivered: 5,
                delivered_bytes: bytes(5),
                ..MeshLinkStats::default()
            }
        );
        assert_eq!(
            mesh.link_stats(all[0], all[2]).unwrap(),
            MeshLinkStats {
                sent: 5,
                sent_bytes: bytes(5),
                lost: 5,
                lost_bytes: bytes(5),
                ..MeshLinkStats::default()
            }
        );
        assert_eq!(
            mesh.link_stats(all[1], all[0]).unwrap(),
            MeshLinkStats {
                sent: 1,
                sent_bytes: bytes(1),
                cut: 1,
                cut_bytes: bytes(1),
                ..MeshLinkStats::default()
            }
        );
        assert_eq!(
            mesh.link_stats(all[2], all[0]).unwrap(),
            MeshLinkStats::default()
        );
        assert_eq!(
            mesh.end_stats(all[0]).unwrap(),
            MeshEndStats {
                misaddressed: 3,
                too_large: 1,
            }
        );
        assert_eq!(mesh.end_stats(all[1]).unwrap(), MeshEndStats::default());
        let total = mesh.total_stats();
        assert_eq!(
            (total.sent, total.lost, total.cut, total.delivered),
            (12, 5, 1, 6)
        );
        assert_eq!(total.sent_bytes, bytes(12));
        assert_balanced(&mesh);
    }

    // Un message d'exactement `MAX_PACKET` octets passe, un octet de plus non (limite de `wire`).
    #[test]
    fn the_size_limit_is_the_one_of_wire() {
        let (mesh, mut sockets) = mesh(2, LinkSettings::default(), 1);
        let all = ids(2);
        let fits = |extra: usize| -> Message {
            let header = input_bytes(2, &[]).len();
            bincode::deserialize(&input_bytes(2, &vec![1; wire::MAX_PACKET - header + extra]))
                .unwrap()
        };
        sockets[0].send_to(&fits(0), &all[1]);
        sockets[0].send_to(&fits(1), &all[1]);
        mesh.next_tour();
        assert_eq!(sockets[1].receive_all_messages().len(), 1);
        let stats = mesh.link_stats(all[0], all[1]).unwrap();
        assert_eq!((stats.sent, stats.sent_bytes), (1, wire::MAX_PACKET as u64));
        assert_eq!(mesh.end_stats(all[0]).unwrap().too_large, 1);
    }

    // Réglages par défaut changés en cours de route : valent pour les messages envoyés ensuite,
    // sur les liens sans réglage propre seulement.
    #[test]
    fn new_defaults_apply_to_later_messages_on_links_without_their_own() {
        let (mesh, mut sockets) = mesh(3, LinkSettings::default(), 1);
        let all = ids(3);
        let own = LinkSettings::default();
        mesh.set_link_settings(all[0], all[2], Some(own)).unwrap();
        sockets[0].send_to(&message(1), &all[1]);
        let slow = LinkSettings {
            delay_tours: 4,
            ..LinkSettings::default()
        };
        mesh.set_defaults(slow).unwrap();
        assert_eq!(mesh.defaults(), slow);
        assert_eq!(mesh.link_settings(all[0], all[1]).unwrap(), slow);
        assert_eq!(mesh.link_settings(all[0], all[2]).unwrap(), own);
        sockets[0].send_to(&message(2), &all[1]);
        sockets[0].send_to(&message(3), &all[2]);
        mesh.next_tour();
        assert_eq!(received(&mut sockets[1]), vec![(all[0], 1)]);
        assert_eq!(received(&mut sockets[2]), vec![(all[0], 3)]);
        for _ in 0..4 {
            mesh.next_tour();
        }
        assert_eq!(received(&mut sockets[1]), vec![(all[0], 2)]);
    }
}

//! Transport UDP (spec 003, critère 39 ; ADR 0010, point 4) : un `std::net::UdpSocket` non
//! bloquant, lié à une adresse locale, et une table `PeerId` → adresse. Sert au duel sur la
//! boucle locale (deux fenêtres sur un PC) et aux tests. Jamais présenté comme utilisable hors
//! d'un réseau de confiance : ni chiffrement, ni contrôle de l'expéditeur au-delà de son
//! adresse ; sous Windows, un autre programme de la même machine peut même se lier au port d'un
//! pair et l'usurper (pas de `SO_EXCLUSIVEADDRUSE`).
//!
//! « Sans panique » vaut pour ce transport, jusqu'au `Message` de GGRS rendu à la session. Pas
//! au-delà : un message `Input` bien formé pour `bincode`, venu de l'adresse du pair avec le bon
//! numéro magique, peut faire paniquer GGRS 0.13.0 quand il décode les entrées (`bitfield-rle`
//! 0.2.1 alloue la longueur de série annoncée, sans borne). Pour l'UDP, c'est le risque accepté
//! de l'ADR 0010 (boucle locale, réseau de confiance) ; pour Steam, voir l'ADR 0012.
//!
//! Le `UdpNonBlockingSocket` de GGRS n'est pas repris : son adresse est une `SocketAddr`, alors
//! que `DuelSession` prend un `NonBlockingSocket<PeerId>` pour tous ses transports (ADR 0010).
//!
//! La table se remplit par `add_peer`, avant de donner le socket à la session. Une adresse de
//! pair doit être de la famille de l'adresse locale (IPv4 ou IPv6) : un socket lié à `[::]`
//! verrait un pair IPv4 sous une adresse IPv6 mappée et ne le reconnaîtrait jamais. Les
//! adresses se comparent par adresse IP et port seulement (ni `flowinfo` ni `scope_id`).
//!
//! - **Format, limites et compteurs** : ceux du module `wire`, communs avec le transport Steam.
//!   Chaque message de GGRS est un paquet ; un message de plus de `MAX_PACKET` octets n'est pas
//!   envoyé (compté).
//! - **Envoi** : vers l'adresse du pair ; un identifiant absent de la table est jeté (compté).
//!   Une erreur d'envoi est comptée et ignorée, comme un paquet perdu : GGRS relance.
//! - **Réception** : tous les paquets en attente, au plus `MAX_PACKETS_PER_RECEIVE` par appel
//!   (les suivants attendent l'appel d'après), dans un tampon fixe de `MAX_PACKET + 1` octets.
//!   Un paquet d'une adresse absente de la table, plus long que `MAX_PACKET` ou illisible est
//!   jeté et compté, sans panique ni erreur. Une erreur de réception autre que « rien en
//!   attente » est comptée et la lecture continue : sous Windows, un pair pas encore lancé ou
//!   parti renvoie une erreur de connexion refusée à la réception qui suit un envoi vers lui, et
//!   un datagramme plus long que le tampon rend une erreur (il est jeté par le système, compté
//!   dans `receive_failed`) là où Linux le tronque (compté dans `unreadable`).
//! - **Mémoire** : le tampon est fixe et le nombre de paquets lus par appel borné ; la lecture
//!   d'un paquet suit le module `wire`.

use std::io;
use std::net::{SocketAddr, UdpSocket};

use ggrs::{Message, NonBlockingSocket};

use super::card::{CardGate, CardSocket, FAREWELLS, Incoming, MatchCard, MatchCheck};
use super::wire::TransportStats;
pub use super::wire::{MAX_PACKET, MAX_PACKETS_PER_RECEIVE};
use crate::PeerId;

/// What a UDP socket did since it was created: the counters shared by every transport.
pub type UdpStats = TransportStats;

/// A non-blocking UDP socket whose addresses are `PeerId`s, given to a `DuelSession`.
pub struct UdpPeerSocket {
    socket: UdpSocket,
    /// `(peer, address)` of every peer, in the order given.
    peers: Vec<(PeerId, SocketAddr)>,
    /// One byte more than `MAX_PACKET`, to tell a packet too long from one of exactly
    /// `MAX_PACKET` bytes. Longer datagrams: truncated to it (Linux) or a receive error
    /// (Windows).
    buffer: Box<[u8]>,
    /// Reused serialization buffer.
    out: Vec<u8>,
    stats: UdpStats,
    /// The match this socket plays, if it was given one.
    gate: CardGate,
}

impl UdpPeerSocket {
    /// Binds a non-blocking UDP socket to `local` (port 0: a free port chosen by the system,
    /// read back by `local_addr`), without any peer yet: it sends to and receives from the
    /// peers `add_peer` gives only. Errors: the address cannot be bound (port already taken,
    /// address not on this machine), or the socket cannot be made non-blocking.
    pub fn bind(local: SocketAddr) -> io::Result<Self> {
        let socket = UdpSocket::bind(local)?;
        socket.set_nonblocking(true)?;
        Ok(UdpPeerSocket {
            socket,
            peers: Vec::new(),
            buffer: vec![0; MAX_PACKET + 1].into_boxed_slice(),
            out: Vec::with_capacity(MAX_PACKET),
            stats: UdpStats::default(),
            gate: CardGate::default(),
        })
    }

    /// Plays only with peers of the match `card` (`transport::card`): a handshake message with
    /// another card, or none, never reaches the session. Give what it returns to
    /// `Session::watch_match`.
    pub fn require_card(&mut self, card: MatchCard) -> MatchCheck {
        self.gate.require(card)
    }

    /// Adds `peer`, reached at `address`, to the table. Errors (`InvalidInput`): `address` is
    /// not of the family of the local address (IPv4 or IPv6), or the table already has this
    /// identifier or this address (IP and port).
    pub fn add_peer(&mut self, peer: PeerId, address: SocketAddr) -> io::Result<()> {
        let local = self.socket.local_addr()?;
        if local.is_ipv4() != address.is_ipv4() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{peer:?} at {address}: not of the family of the local address {local}"),
            ));
        }
        if let Some(&(other, _)) = self
            .peers
            .iter()
            .find(|&&(known, known_address)| known == peer || same_endpoint(known_address, address))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{peer:?} at {address}: {other:?} has this identifier or address"),
            ));
        }
        self.peers.push((peer, address));
        Ok(())
    }

    /// Address the socket is bound to, with the port the system chose for port 0.
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    pub fn stats(&self) -> UdpStats {
        self.stats
    }

    fn address_of(&self, peer: PeerId) -> Option<SocketAddr> {
        self.peers
            .iter()
            .find(|&&(known, _)| known == peer)
            .map(|&(_, address)| address)
    }

    fn peer_at(&self, address: SocketAddr) -> Option<PeerId> {
        self.peers
            .iter()
            .find(|&&(_, known)| same_endpoint(known, address))
            .map(|&(peer, _)| peer)
    }
}

/// Same IP address and port: `flowinfo` and `scope_id` of IPv6 addresses do not count.
fn same_endpoint(a: SocketAddr, b: SocketAddr) -> bool {
    (a.ip(), a.port()) == (b.ip(), b.port())
}

impl CardSocket for UdpPeerSocket {
    fn require_card(&mut self, card: MatchCard) -> MatchCheck {
        UdpPeerSocket::require_card(self, card)
    }
}

impl NonBlockingSocket<PeerId> for UdpPeerSocket {
    fn send_to(&mut self, msg: &Message, addr: &PeerId) {
        let Some(address) = self.address_of(*addr) else {
            self.stats.unknown_peer += 1;
            return;
        };
        if !self.gate.encode(*addr, msg, &mut self.out) {
            self.stats.too_large += 1;
            return;
        }
        match self.socket.send_to(&self.out, address) {
            Ok(_) => self.stats.sent += 1,
            Err(_) => self.stats.send_failed += 1,
        }
    }

    fn receive_all_messages(&mut self) -> Vec<(PeerId, Message)> {
        let mut received = Vec::new();
        for _ in 0..MAX_PACKETS_PER_RECEIVE {
            let (length, source) = match self.socket.recv_from(&mut self.buffer) {
                Ok(packet) => packet,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(_) => {
                    self.stats.receive_failed += 1;
                    continue;
                }
            };
            let Some(peer) = self.peer_at(source) else {
                self.stats.unknown_source += 1;
                continue;
            };
            // Longer than `MAX_PACKET`, up to the buffer: unreadable. On Linux, longer datagrams
            // are truncated to the buffer and land here too (on Windows, a receive error above).
            let read = self
                .buffer
                .get(..length)
                .map_or(Incoming::Unreadable, |packet| self.gate.read(peer, packet));
            match read {
                Incoming::Message(message) => {
                    self.stats.received += 1;
                    received.push((peer, message));
                }
                Incoming::Unreadable => self.stats.unreadable += 1,
                Incoming::SameMatch => {}
                Incoming::Refused => self.stats.other_match += 1,
                Incoming::RefusedNow => {
                    self.stats.other_match += 1;
                    let farewell = self.gate.farewell();
                    for _ in 0..FAREWELLS {
                        // Une erreur vaut un paquet perdu (module `card`).
                        let _ = self.socket.send_to(&farewell, source);
                    }
                }
            }
        }
        received
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::wire::decode;
    use crate::transport::wire::tests::{bad_packets, input_bytes, message};
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddrV6};
    use std::time::{Duration, Instant};

    const A: PeerId = PeerId(10);
    const B: PeerId = PeerId(20);
    const C: PeerId = PeerId(30);

    /// Generous: loopback packets arrive in microseconds, a loaded CI machine may take longer.
    const DEADLINE: Duration = Duration::from_secs(10);

    fn loopback(port: u16) -> SocketAddr {
        SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port)
    }

    fn tag(message: &Message) -> u16 {
        let bytes = bincode::serialize(message).expect("a GGRS message serializes");
        u16::from_le_bytes([bytes[0], bytes[1]])
    }

    /// A plain socket on the loopback, to play a peer or a stranger byte by byte.
    fn raw() -> UdpSocket {
        UdpSocket::bind(loopback(0)).expect("a free loopback port")
    }

    /// Receives on `socket` until `done(messages so far, stats)` or the deadline.
    fn receive_until(
        socket: &mut UdpPeerSocket,
        mut done: impl FnMut(&[(PeerId, Message)], UdpStats) -> bool,
    ) -> Vec<(PeerId, Message)> {
        let start = Instant::now();
        let mut all = Vec::new();
        loop {
            all.extend(socket.receive_all_messages());
            if done(&all, socket.stats()) {
                return all;
            }
            assert!(
                start.elapsed() < DEADLINE,
                "after {:?}: {} messages, {:?}",
                start.elapsed(),
                all.len(),
                socket.stats()
            );
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// A socket on a free loopback port that knows `peers`.
    fn socket(peers: &[(PeerId, SocketAddr)]) -> UdpPeerSocket {
        let mut socket = UdpPeerSocket::bind(loopback(0)).expect("a free loopback port");
        for &(peer, address) in peers {
            socket.add_peer(peer, address).unwrap();
        }
        socket
    }

    /// Two sockets on the loopback that know each other: `A` and `B`.
    fn pair() -> (UdpPeerSocket, UdpPeerSocket) {
        let mut a = socket(&[]);
        let b = socket(&[(A, a.local_addr().unwrap())]);
        a.add_peer(B, b.local_addr().unwrap()).unwrap();
        (a, b)
    }

    #[test]
    fn port_0_gets_a_real_port() {
        let address = socket(&[]).local_addr().unwrap();
        assert_eq!(address.ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert_ne!(address.port(), 0);
    }

    // Critère 39 : un message va et revient, avec l'identifiant de son expéditeur.
    #[test]
    fn a_message_goes_and_comes_back() {
        let (mut a, mut b) = pair();
        for sent in [1, 2, 3] {
            a.send_to(&message(sent), &B);
        }
        let got = receive_until(&mut b, |got, _| got.len() >= 3);
        let mut tags: Vec<u16> = got
            .iter()
            .map(|(from, message)| {
                assert_eq!(*from, A);
                tag(message)
            })
            .collect();
        tags.sort_unstable();
        assert_eq!(tags, [1, 2, 3]);

        b.send_to(&message(9), &A);
        let back = receive_until(&mut a, |got, _| !got.is_empty());
        assert_eq!(back, vec![(B, message(9))]);
        assert_eq!(a.stats().sent, 3);
        assert_eq!(a.stats().received, 1);
        assert_eq!(b.stats().received, 3);
        assert!(b.receive_all_messages().is_empty(), "each message once");
    }

    // Un message GGRS réel (non construit à la main) garde tout son contenu : on relit les
    // octets du `bincode` de GGRS, une entrée avec des vecteurs.
    #[test]
    fn an_input_message_keeps_its_content() {
        let (mut a, mut b) = pair();
        let input: Message = bincode::deserialize(&input_bytes(2, &[5, 6, 7])).unwrap();
        a.send_to(&input, &B);
        let got = receive_until(&mut b, |got, _| !got.is_empty());
        assert_eq!(got, vec![(A, input)]);
    }

    // Critère 39 : un paquet d'une adresse absente de la table est jeté, sans panique ; ceux du
    // pair passent toujours.
    #[test]
    fn a_packet_from_an_unknown_source_is_dropped() {
        let stranger = raw();
        let peer = raw();
        let mut a = socket(&[(B, peer.local_addr().unwrap())]);
        let to_a = a.local_addr().unwrap();
        let valid = bincode::serialize(&message(4)).unwrap();
        stranger.send_to(&valid, to_a).unwrap();
        stranger.send_to(b"garbage", to_a).unwrap();
        peer.send_to(&valid, to_a).unwrap();
        let got = receive_until(&mut a, |got, stats| {
            !got.is_empty() && stats.unknown_source >= 2
        });
        assert_eq!(got, vec![(B, message(4))]);
        // Au moins : un autre test qui tourne en même temps peut envoyer vers un port relâché
        // que le système vient de redonner à celui-ci.
        assert!(a.stats().unknown_source >= 2, "{:?}", a.stats());
        assert_eq!(a.stats().unreadable, 0);
    }

    // Critère 39 : un paquet du pair illisible (octets quelconques, message tronqué, octets en
    // trop, variante inconnue, vide, plus long que la limite, longueur de vecteur mensongère)
    // est jeté, sans panique ; le message lisible qui suit passe.
    #[test]
    fn a_corrupt_or_truncated_packet_is_dropped() {
        let peer = raw();
        let mut a = socket(&[(B, peer.local_addr().unwrap())]);
        let to_a = a.local_addr().unwrap();
        let valid = bincode::serialize(&message(6)).unwrap();
        let bad = bad_packets();
        for packet in &bad {
            peer.send_to(packet, to_a).unwrap();
        }
        peer.send_to(&valid, to_a).unwrap();
        let got = receive_until(&mut a, |got, stats| {
            !got.is_empty() && stats.unreadable >= bad.len() as u64
        });
        assert_eq!(got, vec![(B, message(6))]);
        assert_eq!(a.stats().unreadable, bad.len() as u64);
        assert_eq!(a.stats().received, 1);
    }

    // Un message adressé à un identifiant absent de la table n'est pas envoyé.
    #[test]
    fn a_message_to_an_unknown_peer_is_dropped() {
        let (mut a, mut b) = pair();
        a.send_to(&message(1), &C);
        a.send_to(&message(2), &A);
        a.send_to(&message(3), &B);
        let got = receive_until(&mut b, |got, _| !got.is_empty());
        assert_eq!(got, vec![(A, message(3))]);
        assert_eq!(a.stats().unknown_peer, 2);
        assert_eq!(a.stats().sent, 1);
    }

    // Critère 39 : un port déjà pris rend une erreur à la création, sans panique.
    #[test]
    fn a_port_already_taken_is_an_error() {
        let first = socket(&[]);
        let taken = first.local_addr().unwrap();
        let error = UdpPeerSocket::bind(taken)
            .err()
            .expect("binding a taken port fails");
        assert_eq!(error.kind(), io::ErrorKind::AddrInUse, "{error}");
    }

    // Datagramme plus long que le tampon : Linux le tronque (illisible), Windows rend une
    // erreur de réception (WSAEMSGSIZE). Dans les deux cas il est jeté et la lecture continue.
    #[test]
    fn a_datagram_longer_than_the_buffer_is_dropped() {
        let peer = raw();
        let mut a = socket(&[(B, peer.local_addr().unwrap())]);
        let to_a = a.local_addr().unwrap();
        peer.send_to(&vec![7; 3 * MAX_PACKET], to_a).unwrap();
        peer.send_to(&bincode::serialize(&message(5)).unwrap(), to_a)
            .unwrap();
        let got = receive_until(&mut a, |got, _| !got.is_empty());
        assert_eq!(got, vec![(B, message(5))]);
        let stats = a.stats();
        assert_eq!(stats.unreadable + stats.receive_failed, 1, "{stats:?}");
    }

    // Un message de plus de `MAX_PACKET` octets une fois sérialisé n'est pas envoyé. GGRS n'en
    // produit pas dans un duel : on en lit un, sans limite, depuis sa forme `bincode`.
    #[test]
    fn a_message_too_large_is_not_sent() {
        let (mut a, mut b) = pair();
        let huge: Message = bincode::deserialize(&input_bytes(2, &[3; MAX_PACKET])).unwrap();
        a.send_to(&huge, &B);
        a.send_to(&message(2), &B);
        let got = receive_until(&mut b, |got, _| !got.is_empty());
        assert_eq!(got, vec![(A, message(2))]);
        assert_eq!((a.stats().too_large, a.stats().sent), (1, 1));
    }

    // Une adresse de pair d'une autre famille que l'adresse locale est refusée : un socket lié
    // en IPv6 ne reconnaîtrait jamais un pair IPv4 (adresse mappée), et inversement.
    #[test]
    fn a_peer_of_another_family_is_an_error() {
        let mut a = socket(&[]);
        let v6 = SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), 40_001);
        let error = a.add_peer(B, v6).expect_err("refused");
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{error}");
        assert!(a.peers.is_empty());
    }

    // Les adresses se comparent par adresse IP et port : `flowinfo` et `scope_id` d'une
    // adresse IPv6 ne comptent pas.
    #[test]
    fn addresses_compare_by_ip_and_port() {
        let plain = SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::LOCALHOST, 5000, 0, 0));
        let decorated = SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::LOCALHOST, 5000, 7, 3));
        assert!(same_endpoint(plain, decorated));
        let other_port = SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::LOCALHOST, 5001, 0, 0));
        assert!(!same_endpoint(plain, other_port));
        assert!(!same_endpoint(loopback(5000), plain));
    }

    #[test]
    fn two_peers_with_the_same_identifier_or_address_are_an_error() {
        let one = loopback(40_001);
        let two = loopback(40_002);
        let mut a = socket(&[(B, one)]);
        for (peer, address) in [(B, two), (C, one)] {
            let error = a.add_peer(peer, address).expect_err("refused");
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{error}");
        }
        a.add_peer(C, two).unwrap();
        assert_eq!(a.peers, [(B, one), (C, two)]);
    }

    // Un pair parti (port fermé) ne casse ni l'envoi ni la réception : sous Windows, l'envoi
    // vers lui fait échouer la réception suivante, qui continue. Le port relâché peut être
    // redonné à un autre test qui tourne en même temps : les autres tests ne comptent donc les
    // paquets d'adresses inconnues qu'en « au moins ».
    #[test]
    fn a_peer_that_is_gone_does_not_stop_the_others() {
        let gone = raw().local_addr().unwrap();
        let alive = raw();
        let mut a = socket(&[(B, gone), (C, alive.local_addr().unwrap())]);
        for sent in 0..3 {
            a.send_to(&message(sent), &B);
            std::thread::sleep(Duration::from_millis(5));
            assert!(a.receive_all_messages().is_empty());
        }
        alive
            .send_to(
                &bincode::serialize(&message(8)).unwrap(),
                a.local_addr().unwrap(),
            )
            .unwrap();
        let got = receive_until(&mut a, |got, _| !got.is_empty());
        assert_eq!(got, vec![(C, message(8))]);
    }

    // Réception bornée : au plus `MAX_PACKETS_PER_RECEIVE` paquets traités par appel, jetés
    // compris ; le reste attend l'appel suivant. Envoi par lots de 12, chacun suivi d'une
    // petite pause, sans lecture : 84 paquets de 6 octets tiennent largement dans la file du
    // système, mais le test tolère quelques pertes. Il demande seulement plus que la borne en
    // file : le premier appel en traite exactement la borne, les suivants le reste.
    #[test]
    fn one_reception_reads_a_bounded_number_of_packets() {
        let peer = raw();
        let mut a = socket(&[(B, peer.local_addr().unwrap())]);
        let to_a = a.local_addr().unwrap();
        let count = MAX_PACKETS_PER_RECEIVE + 20;
        for batch in (0..count).collect::<Vec<_>>().chunks(12) {
            for &sent in batch {
                let packet = if sent < 10 {
                    b"garbage".to_vec()
                } else {
                    bincode::serialize(&message(u16::try_from(sent).unwrap())).unwrap()
                };
                peer.send_to(&packet, to_a).unwrap();
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        std::thread::sleep(Duration::from_millis(100));
        let handled = |stats: UdpStats| {
            stats.received + stats.unreadable + stats.unknown_source + stats.receive_failed
        };
        let first = a.receive_all_messages();
        assert_eq!(
            handled(a.stats()),
            MAX_PACKETS_PER_RECEIVE as u64,
            "the first call handles exactly the bound: {:?}",
            a.stats()
        );
        assert!(first.len() <= MAX_PACKETS_PER_RECEIVE);
        let start = Instant::now();
        while handled(a.stats()) <= MAX_PACKETS_PER_RECEIVE as u64 {
            std::thread::sleep(Duration::from_millis(1));
            let before = handled(a.stats());
            a.receive_all_messages();
            assert!(handled(a.stats()) - before <= MAX_PACKETS_PER_RECEIVE as u64);
            assert!(start.elapsed() < DEADLINE, "{:?}", a.stats());
        }
        assert!(a.stats().unreadable <= 10);
        assert!(a.stats().received >= 1);
    }

    /// 7 plain sockets playing the peers of one machine of a group of 8, with their identifiers.
    fn seven_peers() -> Vec<(PeerId, UdpSocket)> {
        (1..=7).map(|rank| (PeerId(100 + rank), raw())).collect()
    }

    // À N (spec 006, critère 29) : un socket qui connaît 7 pairs reçoit chacun sous son
    // identifiant ; un paquet d'une adresse hors de la table est jeté, qu'il soit lisible ou
    // non ; un paquet illisible ou trop gros de n'importe lequel des 7 aussi. Chaque cas est
    // compté, comme à 2.
    #[test]
    fn with_seven_peers_only_whole_messages_from_the_table_pass() {
        let peers = seven_peers();
        let table: Vec<_> = peers
            .iter()
            .map(|(peer, socket)| (*peer, socket.local_addr().unwrap()))
            .collect();
        let mut a = socket(&table);
        let to_a = a.local_addr().unwrap();
        let stranger = raw();
        let valid = bincode::serialize(&message(4)).unwrap();
        stranger.send_to(&valid, to_a).unwrap();
        stranger.send_to(b"garbage", to_a).unwrap();
        let bad = bad_packets();
        for (index, packet) in bad.iter().enumerate() {
            peers[index % peers.len()].1.send_to(packet, to_a).unwrap();
        }
        // Plus long que le tampon : tronqué (Linux, illisible) ou erreur de réception (Windows).
        peers[6].1.send_to(&vec![7; 3 * MAX_PACKET], to_a).unwrap();
        for (rank, (_, socket)) in peers.iter().enumerate() {
            let tag = u16::try_from(rank).unwrap();
            socket
                .send_to(&bincode::serialize(&message(tag)).unwrap(), to_a)
                .unwrap();
        }
        let mut got = receive_until(&mut a, |got, stats| {
            got.len() >= peers.len()
                && stats.unknown_source >= 2
                && stats.unreadable + stats.receive_failed > bad.len() as u64
        });
        got.sort_unstable_by_key(|(peer, _)| *peer);
        let want: Vec<_> = peers
            .iter()
            .enumerate()
            .map(|(rank, (peer, _))| (*peer, message(u16::try_from(rank).unwrap())))
            .collect();
        assert_eq!(got, want);
        let stats = a.stats();
        assert_eq!(stats.received, peers.len() as u64, "{stats:?}");
        // Au moins : voir `a_packet_from_an_unknown_source_is_dropped`.
        assert!(stats.unknown_source >= 2, "{stats:?}");
        assert_eq!(
            stats.unreadable + stats.receive_failed,
            bad.len() as u64 + 1,
            "{stats:?}"
        );
    }

    // À N : un message part vers l'adresse de son pair, et seulement elle ; un identifiant hors
    // de la table et un message trop gros ne partent pas, et sont comptés.
    #[test]
    fn with_seven_peers_each_message_goes_to_its_peer() {
        let mut peers = seven_peers();
        let table: Vec<_> = peers
            .iter()
            .map(|(peer, socket)| (*peer, socket.local_addr().unwrap()))
            .collect();
        let mut a = socket(&table);
        let from_a = a.local_addr().unwrap();
        for (rank, (peer, _)) in peers.iter().enumerate() {
            a.send_to(&message(u16::try_from(rank).unwrap()), peer);
        }
        a.send_to(&message(99), &C);
        let huge: Message = bincode::deserialize(&input_bytes(2, &[3; MAX_PACKET])).unwrap();
        a.send_to(&huge, &peers[0].0);
        assert_eq!(
            a.stats(),
            UdpStats {
                sent: peers.len() as u64,
                unknown_peer: 1,
                too_large: 1,
                ..UdpStats::default()
            }
        );
        let mut buffer = [0; MAX_PACKET + 1];
        for (rank, (_, socket)) in peers.iter_mut().enumerate() {
            socket.set_read_timeout(Some(DEADLINE)).unwrap();
            let (length, source) = socket.recv_from(&mut buffer).expect("its message");
            assert_eq!(source, from_a);
            assert_eq!(
                decode(&buffer[..length]),
                Some(message(u16::try_from(rank).unwrap()))
            );
            socket.set_nonblocking(true).unwrap();
            assert_eq!(
                socket
                    .recv_from(&mut buffer)
                    .map_err(|error| error.kind())
                    .err(),
                Some(io::ErrorKind::WouldBlock),
                "peer {rank}: one message only"
            );
        }
    }
}

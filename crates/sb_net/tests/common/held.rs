//! Un socket UDP que le test garde ouvert, et donc son port, pendant que des sessions s'en
//! servent l'une après l'autre. Rendre un port puis le reprendre laisserait un autre test ou
//! programme le prendre entre les deux.

use std::cell::RefCell;
use std::net::SocketAddr;
use std::rc::Rc;
use std::time::Duration;

use ggrs::{Message, NonBlockingSocket};
use sb_net::PeerId;
use sb_net::transport::card::{MatchCard, MatchCheck};
use sb_net::transport::udp::UdpPeerSocket;

/// The socket of one side, shared by the test and the session that uses it.
#[derive(Clone)]
pub struct Held(Rc<RefCell<UdpPeerSocket>>);

impl Held {
    /// The socket of side `slot` of a pair, which reaches the other at `other`.
    pub fn connect(slot: usize, mut socket: UdpPeerSocket, other: SocketAddr) -> Self {
        socket
            .add_peer(PeerId(u64::from(slot == 0)), other)
            .unwrap();
        Held(Rc::new(RefCell::new(socket)))
    }

    /// A socket that reaches every machine of `peers`.
    pub fn among(mut socket: UdpPeerSocket, peers: &[(PeerId, SocketAddr)]) -> Self {
        for &(peer, address) in peers {
            socket.add_peer(peer, address).unwrap();
        }
        Held(Rc::new(RefCell::new(socket)))
    }

    /// Starts the socket over with `card`: it forgets the sessions of the match before.
    pub fn require_card(&self, card: MatchCard) -> MatchCheck {
        self.0.borrow_mut().require_card(card)
    }

    /// `drain` on this socket.
    pub fn drain(&self) {
        drain(&mut self.0.borrow_mut());
    }
}

impl NonBlockingSocket<PeerId> for Held {
    fn send_to(&mut self, msg: &Message, addr: &PeerId) {
        self.0.borrow_mut().send_to(msg, addr);
    }

    fn receive_all_messages(&mut self) -> Vec<(PeerId, Message)> {
        self.0.borrow_mut().receive_all_messages()
    }
}

/// Throws away what waits on a socket that no session reads, as a closed port would have.
/// Nobody must be sending to it any more.
pub fn drain(socket: &mut UdpPeerSocket) {
    // Le temps que les derniers paquets envoyés soient dans la file.
    std::thread::sleep(Duration::from_millis(20));
    loop {
        let before = socket.stats();
        socket.receive_all_messages();
        if socket.stats() == before {
            break;
        }
    }
}

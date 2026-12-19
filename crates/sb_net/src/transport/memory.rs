//! Transport en mémoire (spec 003, critère 29 ; ADR 0010, point 4) : deux bouts d'un même
//! processus, reliés par une file. Le temps du transport est compté en **tours**, avancés à la
//! main par le test (`MemoryLink::next_tour`), jamais lu sur l'horloge : un retard en tours
//! produit de vraies prédictions fausses, au même endroit à chaque exécution.
//!
//! Un message envoyé pendant le tour `t` arrive au tour `t + 1 + retard`, plus un décalage tiré
//! entre 0 et `jitter_tours` (le désordre). Il est perdu avec la probabilité `loss_percent`. Perte
//! et décalage sont tirés d'une graine, message après message, dans l'ordre des envois : la même
//! suite d'envois donne les mêmes pertes. GGRS relance certains messages d'après l'horloge réelle
//! (toutes les 200 ms), donc la suite d'envois d'une session peut changer d'une exécution à
//! l'autre ; un test ne doit pas dépendre du détail des pertes.
//!
//! Les messages de GGRS sont portés tels quels, clonés, sans sérialisation. Un message adressé à
//! un autre identifiant que celui de l'autre bout est jeté et compté.
//!
//! Coupure (spec 003, critères 35 et 36) : `MemoryLink::set_cut` coupe un sens ou les deux, puis
//! rétablit le lien. Un message envoyé vers un bout coupé est jeté et compté, sans tirage : la
//! suite des pertes tirées ne bouge pas. Les messages déjà en route arrivent quand même.
//!
//! La session vit dans un seul fil (feature `sync-send` de GGRS coupée, ADR 0010) : le lien est
//! partagé par `Rc<RefCell<_>>`.

use std::cell::RefCell;
use std::rc::Rc;

use ggrs::{Message, NonBlockingSocket};

use crate::PeerId;

/// Behaviour of a memory link, for the messages sent from the moment it is set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LinkSettings {
    /// Fixed delay of every message, in tours, on top of the one tour every message takes.
    pub delay_tours: u32,
    /// Extra delay drawn for each message between 0 and this value, in tours: messages can
    /// arrive out of order.
    pub jitter_tours: u32,
    /// Chance that a message is lost, in percent, 0 to 100.
    pub loss_percent: u8,
}

/// Ways of a memory link that drop every message sent from the moment it is set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cut {
    /// Both ways carry messages.
    #[default]
    None,
    /// Messages sent to this end are dropped: it stops receiving, the other end does not.
    Toward(PeerId),
    /// Messages are dropped both ways.
    Both,
}

/// What a memory link did since it was created.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LinkStats {
    /// Messages sent to the other end, lost ones included.
    pub sent: u64,
    /// Messages lost by the draw.
    pub lost: u64,
    /// Messages handed to the receiving end.
    pub delivered: u64,
    /// Messages sent to an address that is not the other end: dropped.
    pub misaddressed: u64,
    /// Messages sent while their way was cut: dropped, not counted in `sent`.
    pub cut: u64,
}

/// The two ends of a memory link and their shared queue. The test keeps it to count tours,
/// change the settings and read the statistics.
pub struct MemoryLink {
    shared: Rc<RefCell<Link>>,
}

/// One end of a memory link, given to a session.
pub struct MemorySocket {
    shared: Rc<RefCell<Link>>,
    end: usize,
}

struct Link {
    ends: [PeerId; 2],
    settings: LinkSettings,
    cut: Cut,
    draw: Draw,
    tour: u64,
    /// Order of sending, to keep it among messages due at the same tour.
    next_sequence: u64,
    /// `in_flight[end]`: messages on their way to `end`.
    in_flight: [Vec<InFlight>; 2],
    stats: LinkStats,
}

struct InFlight {
    due: u64,
    sequence: u64,
    from: PeerId,
    message: Message,
}

impl MemoryLink {
    /// A link between `ends[0]` and `ends[1]`, with its two sockets in the same order: the
    /// socket of `ends[0]` sends to `ends[1]`, and the other way round. `seed` drives loss and
    /// jitter. Panics if both ends have the same identifier or if `loss_percent` is above 100.
    pub fn new(
        ends: [PeerId; 2],
        settings: LinkSettings,
        seed: u64,
    ) -> (Self, MemorySocket, MemorySocket) {
        assert_ne!(ends[0], ends[1], "the two ends need distinct identifiers");
        check(settings);
        let shared = Rc::new(RefCell::new(Link {
            ends,
            settings,
            cut: Cut::None,
            draw: Draw(seed),
            tour: 0,
            next_sequence: 0,
            in_flight: [Vec::new(), Vec::new()],
            stats: LinkStats::default(),
        }));
        let socket = |end| MemorySocket {
            shared: Rc::clone(&shared),
            end,
        };
        let sockets = (socket(0), socket(1));
        (MemoryLink { shared }, sockets.0, sockets.1)
    }

    /// Ends the current tour: messages due at the next one become receivable.
    pub fn next_tour(&self) {
        self.shared.borrow_mut().tour += 1;
    }

    /// The current tour, 0 at creation.
    pub fn tour(&self) -> u64 {
        self.shared.borrow().tour
    }

    /// Changes the settings for the messages sent from now on; messages already on their way
    /// keep their arrival tour. Panics if `loss_percent` is above 100.
    pub fn set_settings(&self, settings: LinkSettings) {
        check(settings);
        self.shared.borrow_mut().settings = settings;
    }

    pub fn settings(&self) -> LinkSettings {
        self.shared.borrow().settings
    }

    /// Cuts the ways `cut` names, and restores the others, for the messages sent from now on.
    /// Panics if `cut` names an identifier that is neither end.
    pub fn set_cut(&self, cut: Cut) {
        let mut link = self.shared.borrow_mut();
        if let Cut::Toward(end) = cut {
            assert!(
                link.ends.contains(&end),
                "{end:?} is not an end of this link"
            );
        }
        link.cut = cut;
    }

    pub fn cut(&self) -> Cut {
        self.shared.borrow().cut
    }

    pub fn stats(&self) -> LinkStats {
        self.shared.borrow().stats
    }

    /// Messages sent and neither lost nor received yet, both ways.
    pub fn in_flight(&self) -> usize {
        self.shared.borrow().in_flight.iter().map(Vec::len).sum()
    }
}

impl MemorySocket {
    /// Identifier of this end.
    pub fn id(&self) -> PeerId {
        self.shared.borrow().ends[self.end]
    }

    /// Identifier of the other end, the only address this socket sends to.
    pub fn peer(&self) -> PeerId {
        self.shared.borrow().ends[1 - self.end]
    }
}

impl NonBlockingSocket<PeerId> for MemorySocket {
    fn send_to(&mut self, msg: &Message, addr: &PeerId) {
        let mut link = self.shared.borrow_mut();
        let link = &mut *link;
        let to = 1 - self.end;
        if *addr != link.ends[to] {
            link.stats.misaddressed += 1;
            return;
        }
        if match link.cut {
            Cut::None => false,
            Cut::Toward(end) => end == *addr,
            Cut::Both => true,
        } {
            link.stats.cut += 1;
            return;
        }
        link.stats.sent += 1;
        if link.draw.below(100) < u32::from(link.settings.loss_percent) {
            link.stats.lost += 1;
            return;
        }
        let jitter = match link.settings.jitter_tours {
            0 => 0,
            max => link.draw.below(max.saturating_add(1)),
        };
        let due = link.tour + 1 + u64::from(link.settings.delay_tours) + u64::from(jitter);
        let sequence = link.next_sequence;
        link.next_sequence += 1;
        link.in_flight[to].push(InFlight {
            due,
            sequence,
            from: link.ends[self.end],
            message: msg.clone(),
        });
    }

    fn receive_all_messages(&mut self) -> Vec<(PeerId, Message)> {
        let mut link = self.shared.borrow_mut();
        let link = &mut *link;
        let tour = link.tour;
        let (mut arrived, waiting): (Vec<InFlight>, Vec<InFlight>) =
            std::mem::take(&mut link.in_flight[self.end])
                .into_iter()
                .partition(|message| message.due <= tour);
        link.in_flight[self.end] = waiting;
        arrived.sort_by_key(|message| (message.due, message.sequence));
        link.stats.delivered += arrived.len() as u64;
        arrived
            .into_iter()
            .map(|message| (message.from, message.message))
            .collect()
    }
}

fn check(settings: LinkSettings) {
    assert!(
        settings.loss_percent <= 100,
        "loss of {} %, expected 0 to 100",
        settings.loss_percent
    );
}

/// SplitMix64, as in the tests of `sb_sim`: loss and jitter only, never the game.
pub(super) struct Draw(pub(super) u64);

impl Draw {
    pub(super) fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Integer in `[0, n[`, from the high 32 bits of one draw.
    pub(super) fn below(&mut self, n: u32) -> u32 {
        u32::try_from(((self.next_u64() >> 32) * u64::from(n)) >> 32).expect("below n fits in u32")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: PeerId = PeerId(10);
    const B: PeerId = PeerId(20);

    /// A GGRS message told apart by its header: `Message` has no public constructor, so it is
    /// read from its `bincode` form (`u16` header, then the `KeepAlive` variant, number 7).
    fn message(tag: u16) -> Message {
        let [low, high] = tag.to_le_bytes();
        bincode::deserialize(&[low, high, 7, 0, 0, 0]).expect("a KeepAlive message")
    }

    fn link(settings: LinkSettings, seed: u64) -> (MemoryLink, MemorySocket, MemorySocket) {
        MemoryLink::new([A, B], settings, seed)
    }

    /// Received messages, as the tags of `message`, read back from the `bincode` form.
    fn tags(received: Vec<(PeerId, Message)>, from: PeerId) -> Vec<u16> {
        received
            .into_iter()
            .map(|(sender, got)| {
                assert_eq!(sender, from);
                let bytes = bincode::serialize(&got).expect("a GGRS message serializes");
                assert_eq!(bytes[2..], [7, 0, 0, 0], "a message built by `message`");
                u16::from_le_bytes([bytes[0], bytes[1]])
            })
            .collect()
    }

    #[test]
    fn the_message_helper_gives_distinct_messages() {
        assert_eq!(message(3), message(3));
        assert_ne!(message(3), message(4));
    }

    // Critère 29 : sans retard ni perte, tout message envoyé arrive au tour suivant, dans
    // l'ordre, des deux côtés.
    #[test]
    fn without_delay_nor_loss_every_message_arrives_at_the_next_tour() {
        let (link, mut a, mut b) = link(LinkSettings::default(), 1);
        assert_eq!((a.id(), a.peer(), b.id(), b.peer()), (A, B, B, A));
        for tag in [1, 2, 3] {
            a.send_to(&message(tag), &B);
        }
        b.send_to(&message(9), &A);
        assert!(
            b.receive_all_messages().is_empty(),
            "same tour: nothing yet"
        );
        assert!(a.receive_all_messages().is_empty());
        link.next_tour();
        assert_eq!(tags(b.receive_all_messages(), A), vec![1, 2, 3]);
        assert_eq!(tags(a.receive_all_messages(), B), vec![9]);
        assert!(b.receive_all_messages().is_empty(), "each message once");
        assert_eq!(
            link.stats(),
            LinkStats {
                sent: 4,
                lost: 0,
                delivered: 4,
                misaddressed: 0,
                cut: 0,
            }
        );
        assert_eq!(link.in_flight(), 0);
    }

    // Critère 29 : retard compté en tours.
    #[test]
    fn a_delay_of_d_tours_holds_messages_for_d_more_tours() {
        for delay in [1, 3, 6] {
            let settings = LinkSettings {
                delay_tours: delay,
                ..LinkSettings::default()
            };
            let (link, mut a, mut b) = link(settings, 1);
            a.send_to(&message(5), &B);
            for _ in 0..delay {
                link.next_tour();
                assert!(b.receive_all_messages().is_empty(), "delay {delay}");
            }
            link.next_tour();
            assert_eq!(tags(b.receive_all_messages(), A), vec![5], "delay {delay}");
            assert_eq!(link.tour(), u64::from(delay) + 1);
        }
    }

    // A message not taken at its tour stays until the next reception.
    #[test]
    fn a_late_reception_gets_every_message_due() {
        let (link, mut a, mut b) = link(LinkSettings::default(), 1);
        a.send_to(&message(1), &B);
        link.next_tour();
        a.send_to(&message(2), &B);
        link.next_tour();
        link.next_tour();
        assert_eq!(tags(b.receive_all_messages(), A), vec![1, 2]);
    }

    // Critère 29 : perte tirée d'une graine, même suite pour la même graine.
    #[test]
    fn loss_follows_the_seed() {
        let settings = LinkSettings {
            loss_percent: 10,
            ..LinkSettings::default()
        };
        let run = |seed| {
            let (link, mut a, mut b) = link(settings, seed);
            for tag in 0..1000 {
                a.send_to(&message(tag), &B);
            }
            link.next_tour();
            (tags(b.receive_all_messages(), A), link.stats())
        };
        let (first, stats) = run(7);
        assert_eq!(run(7).0, first, "same seed, same losses");
        assert_ne!(run(8).0, first, "another seed, other losses");
        assert_eq!(stats.sent, 1000);
        assert_eq!(stats.lost + stats.delivered, 1000);
        assert!((60..=140).contains(&stats.lost), "{} lost", stats.lost);
        assert!(first.windows(2).all(|pair| pair[0] < pair[1]), "order kept");
    }

    #[test]
    fn full_loss_loses_everything_and_no_loss_loses_nothing() {
        for (loss, delivered) in [(100, 0), (0, 50)] {
            let settings = LinkSettings {
                loss_percent: loss,
                ..LinkSettings::default()
            };
            let (link, mut a, mut b) = link(settings, 3);
            for tag in 0..50 {
                a.send_to(&message(tag), &B);
            }
            link.next_tour();
            assert_eq!(b.receive_all_messages().len(), delivered, "loss {loss}");
        }
    }

    // Critère 29 : désordre tiré d'une graine. Chaque message arrive entre son retard fixe et
    // son retard fixe plus le décalage maximal, et au moins deux messages se croisent.
    #[test]
    fn jitter_reorders_messages_within_its_bounds() {
        let settings = LinkSettings {
            delay_tours: 2,
            jitter_tours: 4,
            loss_percent: 0,
        };
        let (link, mut a, mut b) = link(settings, 11);
        let mut arrivals = Vec::new();
        for tour in 0..40u16 {
            a.send_to(&message(tour), &B);
            for tag in tags(b.receive_all_messages(), A) {
                let late = u64::from(tour) - u64::from(tag);
                assert!(
                    (3..=7).contains(&late),
                    "message {tag} arrived {late} tours late"
                );
                arrivals.push(tag);
            }
            link.next_tour();
        }
        assert!(
            arrivals.windows(2).any(|pair| pair[0] > pair[1]),
            "jitter never reordered: {arrivals:?}"
        );
    }

    // Critère 29 : désordre reproductible. Même graine, même ordre d'arrivée, tour pour tour ;
    // autre graine, autre ordre.
    #[test]
    fn jitter_follows_the_seed() {
        let settings = LinkSettings {
            delay_tours: 1,
            jitter_tours: 5,
            loss_percent: 0,
        };
        let run = |seed| {
            let (link, mut a, mut b) = link(settings, seed);
            let mut arrivals = Vec::new();
            for tour in 0..60u16 {
                for tag in [2 * tour, 2 * tour + 1] {
                    a.send_to(&message(tag), &B);
                }
                arrivals.push(tags(b.receive_all_messages(), A));
                link.next_tour();
            }
            arrivals
        };
        let first = run(21);
        assert_eq!(run(21), first, "same seed, same arrivals");
        assert_ne!(run(22), first, "another seed, other arrivals");
        let order: Vec<u16> = first.concat();
        assert!(
            order.windows(2).any(|pair| pair[0] > pair[1]),
            "jitter never reordered"
        );
    }

    #[test]
    fn a_message_to_another_address_is_dropped() {
        let (link, mut a, mut b) = link(LinkSettings::default(), 1);
        a.send_to(&message(1), &A);
        a.send_to(&message(2), &PeerId(99));
        link.next_tour();
        assert!(b.receive_all_messages().is_empty());
        assert!(a.receive_all_messages().is_empty());
        assert_eq!(link.stats().misaddressed, 2);
        assert_eq!(link.stats().sent, 0);
    }

    // Les réglages changés valent pour les messages envoyés ensuite ; ceux en route gardent
    // leur tour d'arrivée.
    #[test]
    fn new_settings_apply_to_later_messages() {
        let slow = LinkSettings {
            delay_tours: 5,
            ..LinkSettings::default()
        };
        let (link, mut a, mut b) = link(slow, 1);
        a.send_to(&message(1), &B);
        link.set_settings(LinkSettings::default());
        assert_eq!(link.settings(), LinkSettings::default());
        a.send_to(&message(2), &B);
        link.next_tour();
        assert_eq!(tags(b.receive_all_messages(), A), vec![2]);
        assert_eq!(link.in_flight(), 1);
        for _ in 0..5 {
            link.next_tour();
        }
        assert_eq!(tags(b.receive_all_messages(), A), vec![1]);
    }

    // Critères 35 et 36 : une coupure d'un sens jette ce qui part vers ce bout, sans tirage ni
    // toucher à l'autre sens ; les messages déjà en route arrivent ; le lien rétabli porte de
    // nouveau tout.
    #[test]
    fn a_cut_drops_the_messages_sent_its_way_until_restored() {
        let (link, mut a, mut b) = link(LinkSettings::default(), 1);
        a.send_to(&message(1), &B);
        link.set_cut(Cut::Toward(B));
        assert_eq!(link.cut(), Cut::Toward(B));
        a.send_to(&message(2), &B);
        b.send_to(&message(3), &A);
        link.next_tour();
        assert_eq!(
            tags(b.receive_all_messages(), A),
            vec![1],
            "sent before the cut"
        );
        assert_eq!(
            tags(a.receive_all_messages(), B),
            vec![3],
            "the other way is open"
        );

        link.set_cut(Cut::Both);
        a.send_to(&message(4), &B);
        b.send_to(&message(5), &A);
        link.next_tour();
        assert!(b.receive_all_messages().is_empty());
        assert!(a.receive_all_messages().is_empty());

        link.set_cut(Cut::None);
        a.send_to(&message(6), &B);
        b.send_to(&message(7), &A);
        link.next_tour();
        assert_eq!(tags(b.receive_all_messages(), A), vec![6]);
        assert_eq!(tags(a.receive_all_messages(), B), vec![7]);
        let stats = link.stats();
        assert_eq!((stats.sent, stats.cut, stats.lost), (4, 3, 0));
    }

    // Une coupure ne tire rien : la même graine perd les mêmes messages, qu'une coupure ait jeté
    // des messages entre-temps ou non.
    #[test]
    fn a_cut_leaves_the_draw_of_losses_alone() {
        let settings = LinkSettings {
            loss_percent: 30,
            ..LinkSettings::default()
        };
        let run = |cut_first: bool| {
            let (link, mut a, mut b) = link(settings, 5);
            if cut_first {
                link.set_cut(Cut::Both);
                for tag in 0..50 {
                    a.send_to(&message(tag), &B);
                }
                link.set_cut(Cut::None);
            }
            for tag in 100..300 {
                a.send_to(&message(tag), &B);
            }
            link.next_tour();
            tags(b.receive_all_messages(), A)
        };
        assert_eq!(run(true), run(false));
    }

    #[test]
    #[should_panic(expected = "is not an end of this link")]
    fn a_cut_toward_an_unknown_end_panics() {
        let (link, _, _) = link(LinkSettings::default(), 1);
        link.set_cut(Cut::Toward(PeerId(99)));
    }

    #[test]
    #[should_panic(expected = "loss of 101 %")]
    fn a_loss_above_100_percent_panics() {
        let settings = LinkSettings {
            loss_percent: 101,
            ..LinkSettings::default()
        };
        let _ = link(settings, 1);
    }

    #[test]
    #[should_panic(expected = "distinct identifiers")]
    fn two_ends_with_the_same_identifier_panic() {
        let _ = MemoryLink::new([A, A], LinkSettings::default(), 1);
    }
}

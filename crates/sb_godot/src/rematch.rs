//! Revanche en ligne (spec 008, critère 31 bis ; ADR 0011, « Revanche en ligne ») : le vote et la
//! graine, en fonctions pures, sans session ni Godot. Ce que l'hôte en fait est dans
//! `host/rematch.rs`.
//!
//! **Le vote passe par les entrées.** Une fois la fin du match confirmée, la simulation est figée
//! mais la session avance toujours. Le pont n'envoie alors plus les touches du joueur : il envoie
//! l'entrée vide, puis l'entrée convenue de son choix (`Vote::input`), répétée à chaque pas. Chacun
//! lit les votes dans les pas **confirmés** : tous comptent donc la même chose au même pas, sans
//! message de plus et sans rien changer à `sb_net`.
//!
//! **Les trois délais viennent d'une seule borne**, `KNOWN_AFTER`. Une machine qui a confirmé le pas
//! `c` a simulé au plus `MAX_PREDICTION` images de plus que son image confirmée, et date son entrée
//! de `INPUT_DELAY` images plus tard : l'entrée qu'elle donne alors est celle du pas
//! `c + MAX_PREDICTION + INPUT_DELAY` au plus. D'où, dans les deux sens :
//!
//! - ce qu'un joueur a tapé avant de savoir le match fini tombe avant `fin + KNOWN_AFTER` : les
//!   votes ne sont lus qu'à partir de là, un martèlement de touches ne peut pas voter ;
//! - qui a confirmé le pas `s + KNOWN_AFTER` a reçu de chacun une entrée donnée **après** avoir
//!   confirmé le pas `s` : il sait que tous ont lu ce pas. C'est ce qui permet de fermer sa session
//!   sans laisser personne ignorer la décision, même si ses derniers paquets se perdent.
//!
//! **Décision.** Un joueur qui part l'emporte toujours. L'accord de tous, au pas `a`, ne devient une
//! décision qu'au pas `a + SETTLE_AFTER` : un « Retour au menu » choisi avant d'avoir lu l'accord
//! est alors forcément arrivé, et compte chez tout le monde.

use sb_net::{ConfirmedStep, INPUT_DELAY, MAX_PREDICTION};
use sb_sim::{Button, Direction, Horizontal, StepInput, Vertical};

/// Voir la documentation du module.
pub const KNOWN_AFTER: u32 = (MAX_PREDICTION + INPUT_DELAY + 1) as u32;

/// Pas confirmés de suite qu'une même entrée convenue doit tenir pour compter : 6, soit 0,1 s
/// (choix technique). La fenêtre ci-dessus suffit entre deux jeux à jour ; cette durée écarte en
/// plus une combinaison passagère venue d'un jeu qui ne connaîtrait pas le vote.
pub const VOTE_STEPS: u32 = 6;

/// Pas entre l'accord de tous et la décision (voir le module).
pub const SETTLE_AFTER: u32 = KNOWN_AFTER + VOTE_STEPS;

/// Le choix d'un joueur sur l'écran de résultat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vote {
    Rematch,
    Leave,
}

impl Vote {
    /// L'entrée convenue : les quatre boutons tenus, sans appui, plus une direction pour partir.
    /// Sans appui, la prédiction de l'autre bout tombe toujours juste : aucun pas rejoué.
    pub fn input(self) -> StepInput {
        let held = Button {
            pressed: false,
            held: true,
        };
        StepInput {
            direction: Direction {
                horizontal: Horizontal::None,
                vertical: match self {
                    Vote::Rematch => Vertical::Up,
                    Vote::Leave => Vertical::Down,
                },
            },
            jump: held,
            action: held,
            defense: held,
            parry: held,
        }
    }

    /// Le vote que porte exactement cette entrée.
    pub fn read(input: &StepInput) -> Option<Self> {
        [Vote::Rematch, Vote::Leave]
            .into_iter()
            .find(|vote| vote.input() == *input)
    }
}

/// Ce que les votes ont décidé, au pas confirmé `step`, le même chez tous.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Rematch { step: u32 },
    Left { step: u32 },
}

/// Le dépouillement : il ne dépend que des pas confirmés, donc il est le même sur chaque machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ballot {
    /// Pas où le match s'est terminé.
    end: u32,
    /// Ce que chaque joueur envoie, et depuis combien de pas de suite.
    runs: Vec<(Option<Vote>, u32)>,
    accepted: Vec<bool>,
    left: Vec<usize>,
    /// Pas où tous avaient accepté.
    agreed: Option<u32>,
    verdict: Option<Verdict>,
}

impl Ballot {
    pub fn new(end: u32, players: usize) -> Self {
        Self {
            end,
            runs: vec![(None, 0); players],
            accepted: vec![false; players],
            left: Vec::new(),
            agreed: None,
            verdict: None,
        }
    }

    /// Lit un pas confirmé, dans l'ordre. Plus rien ne change après la décision.
    pub fn read(&mut self, step: &ConfirmedStep) {
        if step.step < self.end.saturating_add(KNOWN_AFTER) || self.verdict.is_some() {
            return;
        }
        for (slot, (run, input)) in self.runs.iter_mut().zip(&step.inputs).enumerate() {
            let vote = Vote::read(input);
            *run = if run.0 == vote {
                (vote, run.1.saturating_add(1))
            } else {
                (vote, 1)
            };
            if run.1 < VOTE_STEPS {
                continue;
            }
            match vote {
                Some(Vote::Rematch) => self.accepted[slot] = true,
                Some(Vote::Leave) => self.left.push(slot),
                None => {}
            }
        }
        if !self.left.is_empty() {
            self.verdict = Some(Verdict::Left { step: step.step });
        } else if let Some(at) = self.agreed {
            if step.step >= at + SETTLE_AFTER {
                self.verdict = Some(Verdict::Rematch { step: step.step });
            }
        } else if self.accepted.iter().all(|&yes| yes) {
            self.agreed = Some(step.step);
        }
    }

    pub fn verdict(&self) -> Option<Verdict> {
        self.verdict
    }

    /// Tous ont accepté : trop tard pour envoyer un « Retour au menu ».
    pub fn agreed(&self) -> bool {
        self.agreed.is_some()
    }

    /// Emplacements qui ont accepté la revanche.
    pub fn accepted(&self) -> Vec<usize> {
        self.slots(true)
    }

    /// Emplacements qui n'ont pas encore accepté.
    pub fn undecided(&self) -> Vec<usize> {
        self.slots(false)
    }

    fn slots(&self, accepted: bool) -> Vec<usize> {
        (0..self.accepted.len())
            .filter(|&slot| self.accepted[slot] == accepted)
            .collect()
    }

    /// Emplacements qui ont choisi de partir, au pas de la décision.
    pub fn left(&self) -> &[usize] {
        &self.left
    }
}

/// Graine de la revanche numéro `number` (1 pour la première), d'après celle du match d'avant.
/// SplitMix64, en entiers : les machines la calculent chacune de leur côté, et la carte de `sb_net`
/// compare le résultat. Jamais la graine d'avant. Changer cette fonction sépare deux versions du
/// jeu à la première revanche.
pub fn rematch_seed(previous: u64, number: u32) -> u64 {
    let mut z = previous.wrapping_add(0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(u64::from(number)));
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    if z == previous { z ^ 1 } else { z }
}

#[cfg(test)]
mod tests {
    use super::*;

    const END: u32 = 100;
    const OPEN: u32 = END + KNOWN_AFTER;

    fn step(step: u32, votes: &[Option<Vote>]) -> ConfirmedStep {
        ConfirmedStep {
            step,
            inputs: votes
                .iter()
                .map(|vote| vote.map_or(StepInput::default(), Vote::input))
                .collect(),
            checksum: 0,
        }
    }

    /// Lit `count` pas identiques à partir de `from` ; rend le pas suivant.
    fn feed(ballot: &mut Ballot, from: u32, count: u32, votes: &[Option<Vote>]) -> u32 {
        for at in from..from + count {
            ballot.read(&step(at, votes));
        }
        from + count
    }

    const YES: Option<Vote> = Some(Vote::Rematch);
    const NO: Option<Vote> = Some(Vote::Leave);

    #[test]
    fn a_vote_survives_the_network_format_and_nothing_else_is_a_vote() {
        for vote in [Vote::Rematch, Vote::Leave] {
            let net = sb_net::NetInput::from(vote.input());
            assert_eq!(Vote::read(&net.into()), Some(vote));
        }
        assert_eq!(Vote::read(&StepInput::default()), None);
        let mut pressed = Vote::Rematch.input();
        pressed.jump.pressed = true;
        assert_eq!(Vote::read(&pressed), None);
    }

    #[test]
    fn everyone_accepting_gives_a_rematch_once_settled() {
        let mut ballot = Ballot::new(END, 3);
        let at = feed(&mut ballot, OPEN, VOTE_STEPS, &[YES, YES, None]);
        assert_eq!(ballot.accepted(), [0, 1]);
        assert_eq!(ballot.undecided(), [2]);
        let at = feed(&mut ballot, at, VOTE_STEPS, &[YES; 3]);
        assert!(ballot.agreed() && ballot.verdict().is_none());
        let agreed = at - 1;
        feed(&mut ballot, at, 40, &[YES; 3]);
        assert_eq!(
            ballot.verdict(),
            Some(Verdict::Rematch {
                step: agreed + SETTLE_AFTER
            })
        );
    }

    #[test]
    fn what_is_played_before_the_window_never_votes() {
        let mut ballot = Ballot::new(END, 2);
        feed(&mut ballot, 1, OPEN - 1, &[YES, NO]);
        assert_eq!(ballot, Ballot::new(END, 2));
    }

    #[test]
    fn a_vote_needs_steps_in_a_row() {
        let mut ballot = Ballot::new(END, 2);
        let mut at = OPEN;
        for _ in 0..10 {
            at = feed(&mut ballot, at, VOTE_STEPS - 1, &[YES, NO]);
            at = feed(&mut ballot, at, 1, &[None, None]);
        }
        assert!(ballot.accepted().is_empty() && ballot.verdict().is_none());
    }

    #[test]
    fn a_departure_wins_even_after_the_agreement_until_it_is_settled() {
        let mut ballot = Ballot::new(END, 2);
        let at = feed(&mut ballot, OPEN, VOTE_STEPS, &[YES, YES]);
        assert!(ballot.agreed());
        // Le plus tard possible : son premier pas est à `KNOWN_AFTER` de l'accord.
        let at = feed(&mut ballot, at, KNOWN_AFTER - 1, &[YES, YES]);
        feed(&mut ballot, at, VOTE_STEPS, &[YES, NO]);
        assert!(matches!(ballot.verdict(), Some(Verdict::Left { .. })));
        assert_eq!(ballot.left(), [1]);
    }

    #[test]
    fn two_players_can_leave_at_the_same_step() {
        let mut ballot = Ballot::new(END, 3);
        feed(&mut ballot, OPEN, 30, &[NO, YES, NO]);
        assert_eq!(ballot.left(), [0, 2]);
        assert_eq!(
            ballot.verdict(),
            Some(Verdict::Left {
                step: OPEN + VOTE_STEPS - 1
            })
        );
    }

    #[test]
    fn the_seed_of_a_rematch_is_common_new_and_frozen() {
        // Premier nombre de SplitMix64 depuis 0 : valeur de référence publiée.
        assert_eq!(rematch_seed(0, 1), 0xe220_a839_7b1d_cdaf);
        let mut seen = vec![crate::duel::DUEL_SEED];
        for number in 1..=1_000 {
            let next = rematch_seed(*seen.last().unwrap(), number);
            assert!(!seen.contains(&next), "seed {number} was already played");
            seen.push(next);
        }
        assert_ne!(rematch_seed(7, 1), rematch_seed(7, 2));
        assert_ne!(rematch_seed(7, 1), rematch_seed(8, 1));
    }
}

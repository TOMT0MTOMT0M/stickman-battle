//! Duel au sabre (spec 003, ADR 0009), 2 joueurs exactement.
//!
//! Tâche 1b : deux combattants qui bougent avec le kit complet (recharge du dash de 60 pas),
//! les entrées filtrées avant le kit, le temps mort du dash, le début du match, l'état et les vues
//! complets, la somme de contrôle. Tâche 2 : l'attaque, la zone de coup, la touche, l'arrêt sur
//! image et le replacement. Tâche 3 : la parade, le désarmement, la parade ratée, le choc et
//! l'ordre de résolution « parade, choc, touche ».
//! Tâche 4 : les manches, le chrono, la mort subite, la manche nulle, la fin du match et le
//! classement (critères 25 à 27).
//!
//! Spec 005, tâche 3 (critères 5 à 8, 11 et 13) : la parade a son propre bouton (`parry`, ADR
//! 0013) et s'ouvre sur son appui seulement, avec ou sans direction, au sol comme en l'air, en état
//! neutre, hors d'un dash et de son temps mort. Défense est toujours le dash du kit, avec ou sans
//! direction ; une parade qui s'ouvre au pas où Défense est pressée l'emporte : le dash ne part
//! pas. La parade ne pare jamais de dos. L'attaquant paré est étourdi 30 pas (`Stunned`) : ni
//! attaque, ni parade, ni dash.
//!
//! Spec 009, tâche 1 (réponses de Hugo du 20 décembre, critères 1 à 4) :
//! - Réponse 89 : l'étourdi est figé, le contre est garanti. À la parade, sa vitesse horizontale
//!   passe à 0, un dash en cours s'arrête net, le saut gardé en mémoire et le saut mural en cours
//!   sont perdus ; pendant ses 30 pas, le kit reçoit l'entrée vide : il ne se déplace pas, ne
//!   saute pas et ne se retourne pas, quoi qu'il tienne. (P, question 3 pour Hugo) En l'air, il
//!   tombe tout droit sans contrôle : la gravité continue.
//! - Réponse 90 : attaquer met fin à l'invincibilité, au pas où l'attaque part (l'appui
//!   d'Action accepté, début de la préparation) : un coup qui porte à ce pas touche déjà. Se
//!   déplacer et parer la gardent.
//! - Réponses 86 et 101 : au choc, chacun glisse de 150 px vers l'arrière, à l'opposé de son
//!   regard au moment du choc, sur les 10 pas de combat suivants : (P) 15 px par pas, soit
//!   900 px/s (pas 101 à 110 pour un choc au pas 100), sans contrôle (entrée vide pour le kit,
//!   qui ne fait plus que la gravité). Un mur arrête la glissade pour de bon, le reste est perdu.
//!   Le joueur est en récupération pendant la glissade, comme avant (pas 101 à 115).
//!
//! Spec 009, tâche 6 (Hugo, 20/12, série 2, n° 7, critère 11) : la parade ratée est immobile,
//! comme à Last Stand. Au premier de ses 18 pas, avant le kit, `freeze` (vitesse horizontale à 0,
//! dash arrêté net, saut gardé en mémoire et saut mural perdus) ; pendant les 18 pas, le kit reçoit
//! l'entrée vide : ni course, ni saut, ni dash, ni retournement ; attaque et parade restent
//! refusées. (P, question 6 pour Hugo) En l'air, il tombe tout droit sans contrôle, comme
//! l'étourdi. Au pas qui suit (132 pour une parade pressée au pas 100), il est neutre.
//!
//! Spec 009, tâche 2 (Hugo, 20/12, série 2, n° 1 et 2, critère 5) : les murs se rapprochent.
//! `quiet_steps` compte les pas de combat sans touche depuis la dernière touche ou le début de la
//! manche (1 800 au plus). Quand il vaut 1 800 (30 s, premier départ) au début d'un pas de combat, les deux murs
//! avancent d'un pas vers le centre de l'arène, symétriquement (P) ; après 600 pas d'avance (10 s),
//! leurs faces intérieures sont à 400 px l'une de l'autre (P : 400 px entre les murs, question 5),
//! et ils ne bougent plus. La position se calcule à partir du nombre de pas d'avance
//! (`wall_steps`), sans dérive : chaque mur est à `440 px × wall_steps / 600` de sa place de
//! départ, arrondi vers le bas en unités, donc exactement à 440 px au 600e pas et jamais au-delà
//! (200 px au lieu de 440 dans Le Puits, plus étroit : spec 016, choix 5).
//! Une touche remet `quiet_steps` à 0 : les murs restent où ils sont, puis repartent après 600 pas
//! (10 s) de combat sans nouvelle touche (Hugo, 21/12, question 8) : dès qu'une touche a eu lieu
//! dans la manche (`touched_in_round`), le seuil est 600 au lieu de 1 800, même si les murs n'ont
//! jamais bougé ; ils ne reculent jamais, et la mort subite suit la même règle. Une nouvelle manche les remet à leur place de départ. Sans touche
//! depuis le début du combat au pas 25 : 1 800 pas sans touche à la fin du pas 1 824, les murs
//! avancent aux pas 1 825 à 2 424 ; le chrono (45 s) finit la manche à la fin du pas 2 724. Un
//! mur qui rejoint un joueur le pousse (P, question 5 bis) : à chaque pas de combat, après les
//! déplacements, un joueur dont la boîte chevauche un mur en est sorti vers le centre, à travers
//! les solides (ADR 0002). Personne n'est jamais coincé entre deux murs : il reste au moins 400 px
//! pour une boîte de 28 px ; un joueur contre un mur qui avance est poussé avec lui, garde le
//! contrôle (course, saut, saut mural) et finit, si les murs vont au bout, les pieds à 14 px de la
//! face du mur, sa place de départ décalée de 14 px vers le centre.
//!
//! Spec 005, tâche 4 (critères 4 et 4 bis) : une seule garde. La garde basse, le niveau d'une
//! attaque et la feinte disparaissent : la direction verticale ne fait plus rien dans les règles du
//! Sabre (le kit, lui, s'en sert toujours). La zone de coup est la moitié haute de la boîte
//! (réponse 85 de Hugo). Le bloc automatique disparaît, avec son recul : un coup qui donne un
//! contact hors d'une parade touche.
//!
//! Spec 005, tâche 5 (critères 14 à 16 et 18) : après une touche qui ne finit pas la manche,
//! plus de replacement ni de neutre. L'arrêt sur image de 4 pas reste (réponse 90), puis le combat
//! reprend aussitôt, positions, vitesses et sens gardés ; le joueur touché est invincible 30 pas :
//! il se déplace et pare, et perd son invincibilité s'il attaque (réponse 90, ci-dessus). Un coup
//! sur un invincible ne donne aucun contact : ni touche, ni parade, ni choc de ce coup-là ;
//! l'attaque continue jusqu'à sa récupération. Le début d'une manche garde le replacement et le
//! neutre de 24 pas, sans invincibilité.
//!
//! Ordre d'un pas (ADR 0009 point 5) : `step += 1` ; changements de phase dus à ce pas (fin de
//! l'arrêt sur image, avec la fin de manche ou de match qu'il annonce et le replacement qui suit,
//! ou la reprise du combat ; fin de manche au chrono ; fin du neutre) ; hors
//! de `Fighting`, le kit ne tourne pas et chaque joueur reçoit `prev_pos = pos` ; en combat, pour
//! chaque combattant dans l'ordre des emplacements, entrées filtrées puis kit, puis temps mort du
//! dash, puis glissade du choc, puis retour à la place de départ s'il a quitté les limites, contre
//! les murs du pas précédent ; puis l'avance des murs (spec 009, tâche 2) et la poussée de chaque
//! joueur qui chevauche un mur ; puis, les deux déplacés, les actions du Sabre de chacun (fin des actions minutées, attaque,
//! parade) ; puis la résolution des coups pour les deux en même temps : les contacts et leur issue
//! sont tous lus avant le moindre effet, donc le résultat ne dépend pas de l'ordre des
//! emplacements ; puis l'invincibilité de chacun baisse de 1 ; puis le chrono de la manche ;
//! puis, après une touche qui ne finit pas la manche, l'invincibilité du joueur touché ; enfin le
//! compte des pas sans touche (remis à 0 par une touche à ce pas).
//!
//! Touche au pas 100 qui ne finit pas la manche : arrêt sur image aux pas 101 à 104, combat dès
//! le pas 105, sans replacement ; le joueur touché est invincible aux pas 105 à 134 et un coup le
//! touche de nouveau au pas 135. `invincible_left` vaut 30 à la fin du pas de la touche et baisse
//! de 1 à la fin de chaque pas de combat : 30 après les pas 100 à 104, 1 après le pas 133, 0 après
//! le pas 134 ; un combattant est invincible à un pas de combat s'il ne vaut pas 0 au début de ce
//! pas et s'il n'attaque pas à ce pas (une attaque pressée le remet à 0 avant la résolution des
//! coups). Un arrêt sur image ne le fait pas baisser. Un invincible ne peut plus toucher : il
//! aurait d'abord attaqué.
//!
//! Manches (convention de la spec 003). Une touche au pas 100 qui finit la manche (touches à 0,
//! ou toute touche en mort subite) : arrêt sur image aux pas 101 à 104 ; au pas 105, la manche est
//! comptée, les touches reviennent à 3, le chrono à 2 700, `round` augmente, les joueurs sont
//! replacés ; neutre aux pas 105 à 128, combat au pas 129. Si la manche finit le match, la phase
//! passe à `Over` au pas 105 et `ranking()` se remplit. Le chrono baisse de 1 à la fin de chaque
//! pas de combat ; s'il passe à 0 à la fin du pas 100 (après la résolution des coups), celui qui a
//! le plus de touches gagne la manche, sans arrêt sur image : au pas 101, la manche est comptée et
//! les joueurs replacés, neutre aux pas 101 à 124, combat au pas 125 (ou `Over` au pas 101). À
//! égalité, mort subite. Une touche au dernier pas du chrono compte d'abord ; le chrono est jugé
//! à la fin de son arrêt sur image (pas 105). Manche nulle (deux touches au même pas qui mettent
//! les deux à 0, ou deux touches au même pas en mort subite) : comme une manche finie, mais
//! personne ne marque, `round` n'augmente pas et `last_round_winner` vaut 255.
//!
//! Aucun champ n'est ajouté pour les manches : une manche finie se lit dans l'état (touches à 0,
//! mort subite, chrono à 0 hors de la mort subite), et le classement dans `rounds_won`.
//!
//! Compter les images (convention de la spec 003) : dash déclenché au pas 100, dash aux pas 100
//! à 108, temps mort aux pas 109 à 114 ; un dash-saut qui met fin au dash au pas 104 donne un
//! temps mort aux pas 105 à 110. `dash_rest_left` vaut 6 à la fin du dernier pas de dash, et
//! baisse de 1 à la fin de chaque pas de temps mort. Début du match : neutre aux pas 1 à 24,
//! combat à partir du pas 25. Attaque pressée au pas 100 : préparation aux pas 100 à 108, coup
//! actif aux pas 109 à 111, récupération aux pas 112 à 126, neutre au pas 127. Touche au pas 100
//! (hors fin de manche) : arrêt sur image aux pas 101 à 104, combat au pas 105. Parade pressée au
//! pas 100 : fenêtre aux pas 100 à 113 ; ratée, vulnérable et immobile aux pas 114 à 131, neutre
//! au pas 132 ; réussie au pas 103, défenseur neutre au pas 104, attaquant étourdi aux pas 104 à
//! 133, neutre au pas 134, figé aux pas 104 à 133. Choc au pas 100 : les deux en récupération aux pas 101 à
//! 115, neutres au pas 116, en glissade aux pas 101 à 110 (15 px de plus à la fin de chacun).
//!
//! (H) Une parade réussie ou un choc au pas 100 écrit les actions suivantes dès la résolution du
//! pas 100, avec `action_since` = 101, leur premier pas (comme `phase_since` pour l'arrêt sur
//! image) : `action_since` peut donc dépasser le pas affiché d'une unité.

use crate::arena::{Arena, SABRE_FLOOR_TOP_PX, SabreArenaId};
use crate::checksum::Checksum;
use crate::collision::{Obstacles, detect_surfaces, push_x};
use crate::geom::{Rect, Vec2};
use crate::input::{Button, StepInput};
use crate::movement::{KitTuning, SHEET_TUNING};
use crate::player::{BODY_HEIGHT, Facing, PlayerState, PlayerView};
use crate::rng::Rng;
use crate::sandbox::move_player;
use crate::{MiniGame, UNITS_PER_PIXEL};
use alloc::vec::Vec;
use core::cmp::Ordering;

/// Kit values of the sabre duel: a dash cooldown of 60 images, 1 s (ADR 0009 point 3,
/// criterion 6); the rest as in the sheets (full running speed, bunnyhop, ceiling hang).
const SABRE_TUNING: KitTuning = KitTuning {
    dash_cooldown: 60,
    ..SHEET_TUNING
};

/// Rest after a dash, in images (criterion 8).
const DASH_REST_STEPS: u8 = 6;

/// (H) Images of the neutral phase at the start of the match: steps 1 to 24, fighting from
/// step 25 (convention of spec 003).
const NEUTRAL_STEPS: u32 = 24;

/// Steps of a round on the clock, 45 s (criterion 26).
const ROUND_STEPS: u16 = 2700;

/// Touches of each fighter at the start of a round (criterion 19).
const TOUCHES: u8 = 3;

/// Attack (criterion 12, convention): 9 images of preparation, 3 of active hit, 15 of recovery.
const PREPARATION_STEPS: u32 = 9;
const ACTIVE_STEPS: u32 = 3;
const RECOVERY_STEPS: u32 = 15;

/// (H) Width of the hit zone, from the middle of the body towards the facing (criterion 15).
const HIT_REACH: i32 = 110 * UNITS_PER_PIXEL;

/// Parry window (spec 003 criterion 20, spec 005 criterion 5): steps 100 to 113 for a parry
/// pressed at step 100. 14 steps, not the 7 of the sheets: decision of Tom, 25/12/2026, (P) until
/// Hugo confirms it; the alternative is 9.
const PARRY_STEPS: u32 = 14;

/// Missed parry (criterion 22, convention): vulnerable at steps 114 to 131.
const PARRY_MISSED_STEPS: u32 = 18;

/// Stunned after a parried hit (spec 005 criterion 8, 0.5 s): steps 104 to 133 for a parry at
/// step 103.
const STUN_STEPS: u32 = 30;

/// Recoil of each fighter in a clash, opposite to its own facing, in total (criterion 23 of
/// spec 003, answers 86 and 101 of Hugo: a fast slide backwards).
const CLASH_PUSH: i32 = 150 * UNITS_PER_PIXEL;

/// (P, spec 009 criterion 4) Distance of the clash slide at each step: 15 px, so 900 px/s, for
/// 10 steps (steps 101 to 110 for a clash at step 100, inside the recovery of steps 101 to 115).
/// 10 × 15 px = 150 px = `CLASH_PUSH`, a whole number of units at each step (ADR 0002).
const CLASH_SLIDE_STEP: i32 = 15 * UNITS_PER_PIXEL;

/// Hit stop after a touch: steps 101 to 104 for a touch at step 100 (criterion 19, convention).
const HIT_STOP_STEPS: u32 = 4;

/// Invincibility of a touched fighter when the fight resumes (spec 005 criterion 16, 0.5 s):
/// steps 105 to 134 for a touch at step 100.
const INVINCIBLE_STEPS: u8 = 30;

/// Rounds won that win the match (criterion 25).
const ROUNDS_TO_WIN: u8 = 3;

/// `last_round_winner` before the first round won, or after a drawn round.
const NO_SLOT: u8 = 255;

/// (H) Facing of each slot at the start: player 0 looks right, player 1 looks left
/// (criterion 5).
const START_FACING: [Facing; 2] = [Facing::Right, Facing::Left];

/// Fighting steps without a touch before the walls move for the first time in a round, while no
/// touch has happened yet (Hugo, 20/12, series 2, no. 1 and 2, spec 009 criterion 5): 30 s.
const WALLS_FIRST_QUIET_STEPS: u16 = 1800;

/// Fighting steps without a touch before the walls move again once a touch has happened in the
/// round (Hugo, 21/12, question 8): 10 s, instead of the 30 s of the first start.
const WALLS_RESUME_QUIET_STEPS: u16 = 600;

/// Steps of advance of the walls from their start to their closest place: 10 s at a constant
/// speed (spec 009 criterion 5).
const WALLS_ADVANCE_STEPS: u16 = 600;

/// (P, spec 009 question 5) Inner width of the arena when the walls are closest: 400 px between
/// their inner faces, the gap of the starts.
const WALLS_MIN_WIDTH: i32 = 400 * UNITS_PER_PIXEL;

/// Index of the left and the right wall in the solids of the sabre arena (`Sabre::solids`).
const LEFT_WALL: usize = 0;
const RIGHT_WALL: usize = 1;

/// Most solids of an arena of the duel, the four sides included.
const MAX_SOLIDS: usize = 8;

/// What a fighter does, besides moving. The rest after a dash is not one of them: it runs
/// beside (`dash_rest_left`). Numbers never change.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FighterAction {
    Neutral = 0,
    Preparation = 1,
    Active = 2,
    Recovery = 3,
    Parry = 4,
    ParryMissed = 5,
    /// Stunned after a parried hit (spec 005 criterion 8); called disarmed before spec 005, same
    /// number.
    Stunned = 6,
}

/// Phase of the match. Outside `Fighting`, the kit does not run and the inputs are ignored.
/// Numbers never change.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchPhase {
    Fighting = 0,
    HitStop = 1,
    Neutral = 2,
    Over = 3,
}

/// Everything Godot may read about a fighter, besides its `PlayerView` (ADR 0009).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FighterView {
    pub action: FighterAction,
    /// Step at which the action started.
    pub action_since: u32,
    /// 3 at the start of a round.
    pub touches_left: u8,
    pub rounds_won: u8,
    /// Step of the last touch received, 0 = never.
    pub hit_at: u32,
    /// Step of the last successful parry made, 0 = never.
    pub parried_at: u32,
    /// Step of the last clash, 0 = never.
    pub clashed_at: u32,
    /// Steps left of the rest after a dash, 0 = none; runs beside `action`.
    pub dash_rest_left: u8,
    /// 60 in the sabre duel: Godot fills the dash bar with it.
    pub dash_cooldown_max: u8,
    /// Fighting steps of invincibility to come (spec 005 criterion 16), 0 = none: no hit
    /// touches the fighter at the next fighting step while it is not 0. 30 at the end of the
    /// step of a touch received that does not end the round (steps 105 to 134 for a touch at step
    /// 100), lowered by 1 at the end of each fighting step, kept during a hit stop. Back to 0 at
    /// the step the fighter launches an attack (answer 90, spec 009 criterion 3): a hit that
    /// lands at this step touches it. Godot makes the fighter blink while it is not 0
    /// (criterion 17).
    pub invincible_left: u8,
}

/// Everything Godot may read about the match (ADR 0009).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchView {
    pub phase: MatchPhase,
    /// Step at which the phase started.
    pub phase_since: u32,
    /// 1 for the first round.
    pub round: u8,
    /// 2 700 at the start of a round.
    pub round_steps_left: u16,
    pub sudden_death: bool,
    /// Slot, 255 = none yet or drawn round. (H) In the `Over` phase, the winner of the last
    /// round, so the winner of the match (a drawn round never ends it).
    pub last_round_winner: u8,
}

/// The walls of the sabre duel (spec 009 criterion 5), read by Godot at each step: they move, so
/// the solids of `Arena` no longer say where they are. Units, like `PlayerView`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WallsView {
    /// x of the inner face of the left wall at the end of the previous step: Godot interpolates
    /// as for `prev_pos`. Equal to `left` when the walls did not move at this step (a new round
    /// brings them back at once, like a replacement).
    pub prev_left: i32,
    /// x of the inner face of the right wall at the end of the previous step.
    pub prev_right: i32,
    /// x of the inner face of the left wall: 16 px at the start, 456 px at most (216 px in the
    /// Well).
    pub left: i32,
    /// x of the inner face of the right wall: 1 296 px at the start, 856 px at least (816 and
    /// 616 px in the Well).
    pub right: i32,
    /// Fighting steps without a touch since the last touch or the start of the round, 1 800 at
    /// most: the walls move at each fighting step that starts with 1 800.
    pub quiet_steps: u16,
    /// Steps of advance of this round, 0 to 600 (600: the walls are 400 px apart and stop).
    pub advance_steps: u16,
}

/// One fighter: its movement state (the kit's), then what the sabre adds. The checksum writes
/// the fields in declaration order.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Fighter {
    body: PlayerState,
    action: FighterAction,
    action_since: u32,
    /// Last step of the current timed action (`Preparation`, `Active`, `Recovery`, `Parry`,
    /// `ParryMissed`, `Stunned`): the next step starts the following one. 0 in `Neutral`.
    action_end: u32,
    /// The current attack already gave its contact: its remaining active steps do nothing
    /// (criterion 16). Back to false at each new attack.
    attack_landed: bool,
    touches_left: u8,
    rounds_won: u8,
    hit_at: u32,
    parried_at: u32,
    clashed_at: u32,
    /// Rest after a dash (criterion 8): 6 at the end of the last step of a dash, lowered by 1 at
    /// the end of each step of rest; the kit gets the empty input while it is not 0.
    dash_rest_left: u8,
    /// Invincibility after a touch received (spec 005 criterion 16), as in `FighterView`.
    invincible_left: u8,
    /// Units of the clash slide still to cover (spec 009 criterion 4), signed: below 0 towards
    /// the left, above 0 towards the right, 0 = no slide. ±150 px at the clash, at most 15 px
    /// covered at each fighting step that follows; back to 0 at the end of the slide or against
    /// a wall.
    recoil_left: i32,
}

/// What a contact does, in the order of criterion 24: parry, clash, touch (the block is gone,
/// spec 005 criterion 4 bis).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Parry,
    Clash,
    Touch,
}

/// The sabre duel. Its state is a few hundred bytes, no heap (criterion 9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sabre {
    step: u32,
    rng: Rng,
    fighters: [Fighter; 2],
    phase: MatchPhase,
    phase_since: u32,
    round: u8,
    round_steps_left: u16,
    sudden_death: bool,
    last_round_winner: u8,
    /// Fighting steps without a touch since the last touch or the start of the round, capped at
    /// `WALLS_FIRST_QUIET_STEPS` (spec 009 criterion 5).
    quiet_steps: u16,
    /// Steps of advance of the walls in this round, 0 to `WALLS_ADVANCE_STEPS`: their place is
    /// computed from it (`wall_faces`).
    wall_steps: u16,
    /// Step of the last advance of the walls, 0 = never: `walls_view` gives the place before it.
    walls_moved_at: u32,
    /// A touch happened in this round: the walls then start (again) after
    /// `WALLS_RESUME_QUIET_STEPS` without a touch, not `WALLS_FIRST_QUIET_STEPS`.
    touched_in_round: bool,
    /// Number of the arena, fixed at creation. The geometry stays out of the state (ADR 0025).
    arena: SabreArenaId,
}

impl Sabre {
    pub const PLAYERS: usize = 2;

    /// Panics unless `players` is 2 (ADR 0006 convention of creation, criterion 4).
    pub fn new(players: usize, seed: u64) -> Self {
        Self::in_arena(players, seed, SabreArenaId::Flat)
    }

    /// Same as [`Sabre::new`], in `arena` (spec 016). Panics unless `players` is 2.
    pub fn in_arena(players: usize, seed: u64, arena: SabreArenaId) -> Self {
        assert!(
            players == Self::PLAYERS,
            "the sabre duel takes {} players, got {players}",
            Self::PLAYERS
        );
        Self {
            step: 0,
            rng: Rng::from_seed(seed),
            fighters: [Fighter::new(0, 0, arena), Fighter::new(1, 0, arena)],
            phase: MatchPhase::Neutral,
            // The neutral phase covers steps 1 to 24 (convention of spec 003).
            phase_since: 1,
            round: 1,
            round_steps_left: ROUND_STEPS,
            sudden_death: false,
            last_round_winner: NO_SLOT,
            quiet_steps: 0,
            wall_steps: 0,
            walls_moved_at: 0,
            touched_in_round: false,
            arena,
        }
    }

    /// Frame, death limits and the four sides at the start: those of `ArenaId::Sabre`, but in the
    /// Well, which has its own narrower frame.
    pub fn arena(&self) -> &'static Arena {
        self.arena.data().arena
    }

    pub fn arena_id(&self) -> SabreArenaId {
        self.arena
    }

    /// The solids inside the four sides (spec 016): ledges and beams, which never move. A wall
    /// that closes in covers those against it. None in the flat arena.
    pub fn inner_solids(&self) -> &'static [Rect] {
        self.arena.data().inner
    }

    /// Panics unless `slot` is 0 or 1.
    pub fn player_view(&self, slot: usize) -> PlayerView {
        self.fighters[slot].body.view()
    }

    /// Panics unless `slot` is 0 or 1.
    pub fn fighter_view(&self, slot: usize) -> FighterView {
        let Fighter {
            body: _,
            action,
            action_since,
            action_end: _,
            attack_landed: _,
            touches_left,
            rounds_won,
            hit_at,
            parried_at,
            clashed_at,
            dash_rest_left,
            invincible_left,
            recoil_left: _,
        } = self.fighters[slot];
        FighterView {
            action,
            action_since,
            touches_left,
            rounds_won,
            hit_at,
            parried_at,
            clashed_at,
            dash_rest_left,
            dash_cooldown_max: SABRE_TUNING.dash_cooldown,
            invincible_left,
        }
    }

    /// The walls at the end of the last step (spec 009 criterion 5).
    pub fn walls_view(&self) -> WallsView {
        let prev_steps = if self.walls_moved_at == self.step {
            self.wall_steps.saturating_sub(1)
        } else {
            self.wall_steps
        };
        let (prev_left, prev_right) = wall_faces(self.arena, prev_steps);
        let (left, right) = wall_faces(self.arena, self.wall_steps);
        WallsView {
            prev_left,
            prev_right,
            left,
            right,
            quiet_steps: self.quiet_steps,
            advance_steps: self.wall_steps,
        }
    }

    /// The four sides of the duel at the end of the last step, without `inner_solids`: those of
    /// the arena (left wall, right
    /// wall, ceiling, floor, in this order), each wall reaching from the side of the arena to its
    /// inner face of `walls_view`.
    pub fn solids(&self) -> [Rect; 4] {
        let base = self.arena.data().arena.solids;
        let mut solids = [base[0], base[1], base[2], base[3]];
        let (left, right) = wall_faces(self.arena, self.wall_steps);
        solids[LEFT_WALL].max.x = left;
        solids[RIGHT_WALL].min.x = right;
        solids
    }

    /// Everything solid at the end of the last step: the four sides, then the inner solids.
    fn collision_solids(&self) -> Solids {
        Solids::of(&self.solids(), self.inner_solids())
    }

    /// The walls advance by one step at the start of a fighting step that follows 30 s of combat
    /// without a touch, until they are 400 px apart (spec 009 criterion 5).
    fn advance_walls(&mut self, step: u32) {
        let needed = if self.touched_in_round {
            WALLS_RESUME_QUIET_STEPS
        } else {
            WALLS_FIRST_QUIET_STEPS
        };
        if self.quiet_steps >= needed && self.wall_steps < WALLS_ADVANCE_STEPS {
            self.wall_steps += 1;
            self.walls_moved_at = step;
        }
    }

    pub fn match_view(&self) -> MatchView {
        MatchView {
            phase: self.phase,
            phase_since: self.phase_since,
            round: self.round,
            round_steps_left: self.round_steps_left,
            sudden_death: self.sudden_death,
            last_round_winner: self.last_round_winner,
        }
    }

    /// ADR 0002 order: step, draw, players by increasing slot (each one its body, then the
    /// fields of the sabre), then the rest of the game.
    pub(crate) fn write_to(&self, sum: &mut Checksum) {
        let Sabre {
            step,
            rng,
            fighters,
            phase,
            phase_since,
            round,
            round_steps_left,
            sudden_death,
            last_round_winner,
            quiet_steps,
            wall_steps,
            walls_moved_at,
            touched_in_round,
            arena,
        } = self;
        sum.write_u32(*step);
        rng.write_to(sum);
        for fighter in fighters {
            fighter.write_to(sum);
        }
        phase.write_to(sum);
        sum.write_u32(*phase_since);
        sum.write_u8(*round);
        sum.write_u16(*round_steps_left);
        sum.write_bool(*sudden_death);
        sum.write_u8(*last_round_winner);
        sum.write_u16(*quiet_steps);
        sum.write_u16(*wall_steps);
        sum.write_u32(*walls_moved_at);
        sum.write_bool(*touched_in_round);
        // Last, and only outside the flat arena: the sums of the flat arena stay byte for byte
        // those of the versions without arenas (spec 016 criterion 1), while two machines on two
        // arenas differ from the first step compared (criterion 3). The destructuring above has
        // no `..`, so that a new field cannot be forgotten here.
        if *arena != SabreArenaId::Flat {
            sum.write_u8(*arena as u8);
        }
    }

    /// Resolution of the hits of a fighting step, for both fighters at once (ADR 0009 point 5):
    /// every contact and its outcome are read from the state left by both moves and both
    /// actions, before any effect, so the result does not depend on the slot order. `resting`:
    /// each fighter rests after a dash during this step.
    ///
    /// Each contact is resolved in the order of criterion 24: parry, clash, touch (no block
    /// since spec 005, criterion 4 bis: a contact out of a parry touches). A parrying fighter has
    /// no hit, so a parry and a clash never meet. Two live hits, one of them giving a contact, are
    /// one clash for both (criterion 23; a single level since spec 005, criterion 4).
    fn resolve_hits(&mut self, resting: [bool; 2], step: u32) {
        let outcomes: [Option<Outcome>; 2] = core::array::from_fn(|attacker| {
            let defender = 1 - attacker;
            let (a, d) = (&self.fighters[attacker], &self.fighters[defender]);
            if !a.gives_contact(d) {
                return None;
            }
            Some(
                if d.action == FighterAction::Parry && !resting[defender] && d.faces(a) {
                    // (H) The window does not parry during a rest after a dash (criterion 8: no
                    // parry in the rest), even when opened before, nor from behind (spec 005
                    // criterion 6): the contact is then a touch.
                    Outcome::Parry
                } else if d.hit_is_live() {
                    Outcome::Clash
                } else {
                    Outcome::Touch
                },
            )
        });

        // A clash seen from one side is a clash for both: the other side gives no contact or
        // sees the same clash.
        if outcomes.contains(&Some(Outcome::Clash)) {
            for fighter in &mut self.fighters {
                fighter.clash(step);
            }
            return;
        }

        let mut touched = false;
        for (attacker, outcome) in outcomes.into_iter().enumerate() {
            let Some(outcome) = outcome else { continue };
            let defender = 1 - attacker;
            // One contact per attack (criterion 16).
            self.fighters[attacker].attack_landed = true;
            match outcome {
                Outcome::Parry => {
                    // The attacker is stunned for the 30 next steps (spec 005 criterion 8); the
                    // defender is neutral from the next step (criteria 20 and 21, convention).
                    self.fighters[attacker].stun(step);
                    let d = &mut self.fighters[defender];
                    d.parried_at = step;
                    d.set_neutral(step + 1);
                    // (H) The rest after a dash of the defender goes back to 0, so that the
                    // counter pressed at the next step always starts (criterion 21).
                    d.dash_rest_left = 0;
                }
                Outcome::Clash => unreachable!("a clash is resolved for both at once"),
                Outcome::Touch => {
                    let d = &mut self.fighters[defender];
                    // A touch that brings `touches_left` to 0 ends the round, at the end of the
                    // hit stop (`end_hit_stop`). A fighter always has a touch left while fighting.
                    d.touches_left = d.touches_left.saturating_sub(1);
                    d.hit_at = step;
                    touched = true;
                }
            }
        }

        if touched {
            // The attacks in progress are cancelled (criterion 19); the hit stop covers the 4
            // next steps. (H) `phase_since` is the first step of the phase, as at the start of
            // the match.
            for fighter in &mut self.fighters {
                fighter.set_neutral(step);
            }
            self.phase = MatchPhase::HitStop;
            self.phase_since = step + 1;
        }
    }

    /// The slot with more touches left, `None` on a tie.
    fn leader(&self) -> Option<usize> {
        match self.fighters[0]
            .touches_left
            .cmp(&self.fighters[1].touches_left)
        {
            Ordering::Greater => Some(0),
            Ordering::Less => Some(1),
            Ordering::Equal => None,
        }
    }

    /// End of the hit stop, at `step` (105 for a touch at step 100). A touch that brings a
    /// fighter to 0, or any touch in sudden death, ends the round (criteria 25 and 26): the
    /// fighter with more touches left wins it, and a tie is a drawn round (criterion 27, H: two
    /// touches at the same step that bring both to 0, or two touches at the same step in sudden
    /// death). Otherwise, after a touch at the last step of the clock, the clock is judged now
    /// (edge case "the touch counts, then the clock is judged"): the leader wins the round, a tie
    /// starts the sudden death. A round counted brings both back to their starts and starts the
    /// neutral phase, unless the match is over. Otherwise (spec 005 criteria 14 and 15), nobody
    /// moves: the fight resumes at once.
    fn end_hit_stop(&mut self, step: u32) {
        if self.hit_stop_ends_round() {
            if !self.count_round(self.leader(), step) {
                self.restart(step);
            }
            return;
        }
        if self.round_steps_left == 0 {
            // A tie on the clock (a leader would have won the round). (H) The sudden death
            // starts when the fight resumes, with no pause of its own.
            self.sudden_death = true;
        }
        self.phase = MatchPhase::Fighting;
        self.phase_since = step;
    }

    /// The hit stop in progress ends the round (`end_hit_stop`): a touch that brought a fighter
    /// to 0, a touch in sudden death, or a clock at 0 with a leader. Nothing changes during a hit
    /// stop, so the answer is the same at the step of the touch, once the clock has run, and at
    /// the end of the hit stop.
    fn hit_stop_ends_round(&self) -> bool {
        self.sudden_death
            || self.fighters.iter().any(|f| f.touches_left == 0)
            || (self.round_steps_left == 0 && self.leader().is_some())
    }

    /// At the end of a fighting step, after the clock: each fighter touched at `step` is
    /// invincible for the 30 fighting steps after the hit stop (spec 005 criterion 16; two
    /// touches at the same step: both), unless the touch ends the round (edge case of spec 005:
    /// no invincibility).
    fn protect_touched(&mut self, step: u32) {
        if self.phase != MatchPhase::HitStop
            || self.phase_since != step + 1
            || self.hit_stop_ends_round()
        {
            return;
        }
        for fighter in &mut self.fighters {
            if fighter.hit_at == step {
                fighter.invincible_left = INVINCIBLE_STEPS;
            }
        }
    }

    /// End of the round on the clock, at `step` (101 when the clock reached 0 at the end of step
    /// 100), with no hit stop (convention). A tie never gets here: it started the sudden death
    /// when the clock reached 0. (H) The actions in progress are cancelled, as by a touch.
    fn end_on_clock(&mut self, step: u32) {
        for fighter in &mut self.fighters {
            fighter.set_neutral(step);
        }
        if !self.count_round(self.leader(), step) {
            self.restart(step);
        }
    }

    /// Counts a round at `step`: won by `winner`, or drawn (`None`). Returns true when it ends
    /// the match: the phase is then `Over` from `step` and `ranking()` is filled (criterion 25).
    /// (H) In `Over`, everything else stays as at the end of the round: the touches, `round`,
    /// the clock and `sudden_death` are not reset, nobody is replaced, and `last_round_winner`
    /// is the winner of the match. Otherwise the next round (or the drawn round, replayed)
    /// starts: 3 touches each, the clock at 2 700, no sudden death, and `round` goes up unless
    /// the round was drawn (criterion 27, convention). In both cases, nobody is invincible any
    /// more (spec 005 criterion 18 and edge case "last touch of a round").
    fn count_round(&mut self, winner: Option<usize>, step: u32) -> bool {
        for fighter in &mut self.fighters {
            fighter.invincible_left = 0;
        }
        match winner {
            Some(slot) => {
                let fighter = &mut self.fighters[slot];
                fighter.rounds_won += 1;
                self.last_round_winner = if slot == 0 { 0 } else { 1 };
                if fighter.rounds_won >= ROUNDS_TO_WIN {
                    self.phase = MatchPhase::Over;
                    self.phase_since = step;
                    return true;
                }
                self.round += 1;
            }
            None => self.last_round_winner = NO_SLOT,
        }
        for fighter in &mut self.fighters {
            fighter.touches_left = TOUCHES;
        }
        self.round_steps_left = ROUND_STEPS;
        self.sudden_death = false;
        false
    }

    /// Both fighters back at their starts at `step` for a new round (spec 005 criterion 18; H:
    /// the sheet says "pushed 400 px apart"), and the neutral phase of 24 images begins. The
    /// walls go back to their starts and the count of 30 s starts again (spec 009 criterion 5).
    fn restart(&mut self, step: u32) {
        for (slot, fighter) in self.fighters.iter_mut().enumerate() {
            fighter.replace(slot, step, self.arena);
        }
        self.quiet_steps = 0;
        self.wall_steps = 0;
        self.touched_in_round = false;
        self.phase = MatchPhase::Neutral;
        self.phase_since = step;
    }

    /// The clock of the round, at the end of a fighting step, after the hits (criterion 26):
    /// it goes down by 1, and stops in sudden death. When it reaches 0 with the fighters tied,
    /// the sudden death starts at once, with no pause (H); with a leader, the round is counted
    /// at the next step (`end_on_clock`). After a touch at this step, the clock is judged at the
    /// end of the hit stop instead (`end_hit_stop`).
    fn tick_clock(&mut self) {
        if self.sudden_death || self.round_steps_left == 0 {
            return;
        }
        self.round_steps_left -= 1;
        if self.round_steps_left == 0
            && self.phase == MatchPhase::Fighting
            && self.leader().is_none()
        {
            self.sudden_death = true;
        }
    }
}

/// x of the inner faces of the left and the right wall of `arena` after `wall_steps` steps of
/// advance, in units: each wall at travel × `wall_steps` / 600 from its start, rounded down, so
/// that the place never drifts, the speed is constant to one unit, and the walls are exactly 400 px
/// apart at the 600th step, never closer.
///
/// (P, spec 009 question 5 bis) Both walls travel the same way towards the middle: half of what the
/// inside of the arena has above 400 px, (1 280 - 400) / 2 = 440 px, but (800 - 400) / 2 = 200 px in
/// the narrower Well (P, spec 016 choice 5: slower there, the same 10 s everywhere).
fn wall_faces(arena: SabreArenaId, wall_steps: u16) -> (i32, i32) {
    debug_assert!(
        wall_steps <= WALLS_ADVANCE_STEPS,
        "{wall_steps} steps of advance"
    );
    let sides = arena.data().arena.solids;
    let (left, right) = (sides[LEFT_WALL].max.x, sides[RIGHT_WALL].min.x);
    let travel = (right - left - WALLS_MIN_WIDTH) / 2;
    let offset = travel * i32::from(wall_steps) / i32::from(WALLS_ADVANCE_STEPS);
    (left + offset, right - offset)
}

/// Steps from `since` to `step`, 0 when `since` is after `step` (`phase_since` and
/// `action_since` may be the step after the one shown).
fn elapsed(step: u32, since: u32) -> u32 {
    step.saturating_sub(since)
}

#[cfg(test)]
impl Sabre {
    pub(crate) fn player_mut(&mut self, slot: usize) -> &mut PlayerState {
        &mut self.fighters[slot].body
    }

    /// Puts the fighter of `slot` at `pos`, still, remainders at 0, its contacts detected:
    /// standing on the floor, or at rest in the air as at the apex of a jump. The facing is
    /// kept.
    pub(crate) fn place(&mut self, slot: usize, pos: Vec2) {
        let solids = self.collision_solids();
        let p = &mut self.fighters[slot].body;
        (p.pos, p.prev_pos, p.vel) = (pos, pos, Vec2::default());
        (p.rem_x, p.rem_y) = (0, 0);
        detect_surfaces(
            p,
            &Obstacles {
                solids: solids.as_slice(),
            },
        );
    }
}

impl MiniGame for Sabre {
    fn advance(&mut self, inputs: &[StepInput]) {
        assert_eq!(
            inputs.len(),
            Self::PLAYERS,
            "one input per player is required"
        );
        self.step += 1;
        let step = self.step;

        // Phase changes due at this step. The hit stop lasts 4 images; at its end, the round or
        // the match may end, and a new round brings both fighters back to their starts for a
        // neutral phase of 24 images; otherwise the fight resumes at once (spec 005 criterion
        // 15). A clock that reached 0 at the end of the last step, with a leader, ends the round
        // now, with no hit stop.
        if self.phase == MatchPhase::HitStop && elapsed(step, self.phase_since) >= HIT_STOP_STEPS {
            self.end_hit_stop(step);
        } else if self.phase == MatchPhase::Fighting
            && self.round_steps_left == 0
            && !self.sudden_death
        {
            self.end_on_clock(step);
        }
        if self.phase == MatchPhase::Neutral && elapsed(step, self.phase_since) >= NEUTRAL_STEPS {
            self.phase = MatchPhase::Fighting;
            self.phase_since = step;
        }

        if self.phase != MatchPhase::Fighting {
            // The kit does not run, the inputs are ignored, nothing to interpolate. After the
            // end of the match (`Over`), only the step goes on (H).
            for fighter in &mut self.fighters {
                fighter.body.prev_pos = fighter.body.pos;
            }
            return;
        }

        // Each fighter moves, in slot order (ADR 0002), against the walls of the last step.
        let mut moved = [Moved::default(); 2];
        let arena = self.arena;
        let solids = self.collision_solids();
        let obstacles = Obstacles {
            solids: solids.as_slice(),
        };
        for (slot, (fighter, input)) in self.fighters.iter_mut().zip(inputs).enumerate() {
            moved[slot] = fighter.step(slot, input, step, &obstacles, arena);
        }
        // Then the walls (spec 009 criterion 5): they advance, and push out a fighter they
        // reach; their order does not matter, each push only reads its own fighter.
        self.advance_walls(step);
        let solids = self.collision_solids();
        for fighter in &mut self.fighters {
            fighter.leave_walls(solids.as_slice());
        }
        let resting = moved.map(|m| m.resting);
        // Then the actions of the sabre, once both have moved; their order does not matter, each
        // one only reads its own fighter.
        for ((fighter, input), moved) in self.fighters.iter_mut().zip(inputs).zip(moved) {
            fighter.act(input, moved, step);
        }
        // The hits, resolved for both at once.
        self.resolve_hits(resting, step);
        // The invincibility goes down at the end of each fighting step (spec 005 criterion 16),
        // after the hits that it kept away, never during a hit stop.
        for fighter in &mut self.fighters {
            fighter.invincible_left = fighter.invincible_left.saturating_sub(1);
        }
        // Then the clock of the round, after the hits of this step; then the invincibility of
        // the fighters touched at this step, which needs the clock to know if the round ends.
        self.tick_clock();
        self.protect_touched(step);
        // The count of 30 s without a touch (spec 009 criterion 5): a touch at this step brings
        // it back to 0, and the walls stay where they are.
        let touched = self.phase == MatchPhase::HitStop && self.phase_since == step + 1;
        self.quiet_steps = if touched {
            0
        } else {
            (self.quiet_steps + 1).min(WALLS_FIRST_QUIET_STEPS)
        };
        self.touched_in_round |= touched;
    }

    fn step(&self) -> u32 {
        self.step
    }

    fn checksum(&self) -> u64 {
        let mut sum = Checksum::new();
        self.write_to(&mut sum);
        sum.finish()
    }

    /// Empty until the end of the match, then `[1, 2]` or `[2, 1]` (criterion 25, ADR 0009
    /// point 10): read from `rounds_won`, the winner of the match has more rounds.
    fn ranking(&self) -> Vec<u8> {
        if self.phase != MatchPhase::Over {
            return Vec::new();
        }
        let won = [self.fighters[0].rounds_won, self.fighters[1].rounds_won];
        (0..Self::PLAYERS)
            .map(|slot| 1 + u8::from(won[1 - slot] > won[slot]))
            .collect()
    }
}

impl Fighter {
    /// The fighter of `slot` at its start, at creation (`step` = 0).
    fn new(slot: usize, step: u32, arena: SabreArenaId) -> Self {
        Self {
            body: start_body(slot, step, arena),
            action: FighterAction::Neutral,
            action_since: 0,
            action_end: 0,
            attack_landed: false,
            touches_left: TOUCHES,
            rounds_won: 0,
            hit_at: 0,
            parried_at: 0,
            clashed_at: 0,
            dash_rest_left: 0,
            invincible_left: 0,
            recoil_left: 0,
        }
    }

    /// One fighting step of the fighter of `slot`: inputs filtered, kit, rest after a dash,
    /// bounds. The whole kit applies (criterion 6), the ground slide included (H); the kit only
    /// knows the solids of the arena, so the two stickmen run through each other (H). Decides
    /// here, before the kit, whether a parry opens at this step, since an opening parry keeps
    /// the dash from starting (spec 005 criterion 13).
    fn step(
        &mut self,
        slot: usize,
        input: &StepInput,
        step: u32,
        obstacles: &Obstacles,
        arena: SabreArenaId,
    ) -> Moved {
        let resting = self.dash_rest_left > 0;
        // The stun ends in `act`, after the moves: at its last step + 1 the fighter dashes again
        // (neutral at step 134 for a parry at step 103).
        let stunned = self.action == FighterAction::Stunned && step <= self.action_end;
        // Parry (spec 005 criterion 11): on the press of its own button only, never on the
        // button held alone (ADR 0013), whatever the direction, on the ground or in the air,
        // in the neutral state (the one `act` reaches at this step), out of the rest and out of
        // a dash in progress (edge case of spec 005). Action pressed at the same step attacks
        // instead (H, as before spec 005).
        let parries = input.parry.pressed
            && !input.action.pressed
            && !resting
            && self.body.dash_left == 0
            && self.neutral_at(step);
        // Clash slide in progress (spec 009 criterion 4).
        let recoiling = self.recoil_left != 0;
        // Missed parry (Hugo, 20/12, series 2, no. 7, spec 009 criterion 11): immobile, as in
        // Last Stand, for its 18 steps (114 to 131 for a parry pressed at step 100). `act` starts
        // it after the moves, at the step after the window: the first one is read here, and
        // `freeze` stops at once what the kit would still do by itself (a dash in progress stops
        // dead, with no rest after it).
        let missed = match self.action {
            FighterAction::Parry => step > self.action_end,
            FighterAction::ParryMissed => step <= self.action_end,
            _ => false,
        };
        if self.action == FighterAction::Parry && step > self.action_end {
            self.freeze();
        }
        // During the rest (criterion 8), the kit gets the empty input. Stunned, the fighter is
        // frozen (answer 89, spec 009 criterion 1): the empty input too, so it neither moves nor
        // jumps, and only falls if it was in the air (its horizontal speed went to 0 at the
        // parry, `freeze`). The missed parry is the same (spec 009 criterion 11; P, question 6
        // for Hugo: in the air, it falls straight with no control, like the stunned fighter).
        // (P) During the clash slide, no control either: the slide alone moves it on x, so that
        // it covers its 150 px. Opening a parry (criterion 13: the parry wins), the kit gets the
        // input without Defense: no dash. (H) In the parry window, the moves stay free, dash
        // included (ADR 0009 point 4).
        let kit_input = if resting || stunned || recoiling || missed {
            StepInput::default()
        } else if parries {
            StepInput {
                defense: Button::default(),
                ..*input
            }
        } else {
            *input
        };

        // Read before the kit: a dash in progress, or one that may start at this step.
        let dash_left_before = self.body.dash_left;
        let cooldown_before = self.body.dash_cooldown;
        move_player(&mut self.body, &kit_input, step, obstacles, SABRE_TUNING);

        if resting {
            self.dash_rest_left -= 1;
        }
        // This step was a step of dash: one already running, or one started here (the cooldown
        // goes from 0 to 59, which nothing else does). If it is its last one (9th move, or a
        // dash-jump), the rest covers the 6 next steps.
        let dashed = dash_left_before > 0 || (cooldown_before == 0 && self.body.dash_cooldown > 0);
        if dashed && self.body.dash_left == 0 {
            self.dash_rest_left = DASH_REST_STEPS;
        }

        // Clash slide (spec 009 criterion 4): after the kit, which only moved the fighter on y,
        // 15 px backwards at most, imposed through the solids; a wall stops the slide for good,
        // the rest is lost.
        if recoiling {
            let d = self.recoil_left.clamp(-CLASH_SLIDE_STEP, CLASH_SLIDE_STEP);
            let blocked = push_x(&mut self.body, obstacles, d);
            self.recoil_left = if blocked { 0 } else { self.recoil_left - d };
        }

        // Edge case "out of the bounds": impossible in the closed arena; if it happens, back to
        // the start of the slot, from a fresh body. (H) The rest after a dash and the clash slide
        // go back to 0 with the other cooldowns; the rest of the sabre state is kept. A wall that
        // covers the start pushes it out just after (`leave_walls`).
        if arena.data().arena.is_out(&self.body.body_box()) {
            self.body = start_body(slot, step, arena);
            self.dash_rest_left = 0;
            self.recoil_left = 0;
        }
        Moved { resting, parries }
    }

    /// A wall that overlaps the box of the fighter pushes it out, towards the middle, through
    /// the solids (spec 009 criterion 5, P question 5 bis: the wall pushes, like the side of the
    /// arena that it is). The speed is kept; the kit stops it against the wall at the next step
    /// if it goes on towards it. When no wall overlaps it (the kit never enters a solid), only
    /// its contacts are read again: a wall that just came exactly against it touches it, so that
    /// a jump at the next step is a wall jump. (Not `push_x` with 0: it would reset `rem_x`.)
    /// `solids`: the four sides first, then the inner solids.
    fn leave_walls(&mut self, solids: &[Rect]) {
        let obstacles = Obstacles { solids };
        let b = self.body.body_box();
        let (left, right) = (solids[LEFT_WALL].max.x, solids[RIGHT_WALL].min.x);
        let d = if b.min.x < left {
            left - b.min.x
        } else if b.max.x > right {
            right - b.max.x
        } else {
            detect_surfaces(&mut self.body, &obstacles);
            return;
        };
        push_x(&mut self.body, &obstacles, d);
    }

    /// The fighter is neutral at `step` once its timed action that ends before `step` has
    /// ended: the state `act` reaches at this step before a new attack or parry.
    fn neutral_at(&self, step: u32) -> bool {
        match self.action {
            FighterAction::Neutral => true,
            FighterAction::Recovery | FighterAction::ParryMissed | FighterAction::Stunned => {
                step > self.action_end
            }
            FighterAction::Preparation | FighterAction::Active | FighterAction::Parry => false,
        }
    }

    /// The actions of the sabre in a fighting step, once both fighters have moved: end of a
    /// timed action, new attack, new parry (ADR 0009 point 5). `moved`: what the move of this step
    /// decided (a step of rest after a dash, a parry that opens). The vertical direction plays no
    /// part (spec 005 criterion 4: a single guard, no feint).
    fn act(&mut self, input: &StepInput, moved: Moved, step: u32) {
        let Moved { resting, parries } = moved;
        // The step after the last one of a timed action starts the next one (convention).
        if step > self.action_end {
            match self.action {
                FighterAction::Preparation => self.begin(FighterAction::Active, step, ACTIVE_STEPS),
                FighterAction::Active => self.begin(FighterAction::Recovery, step, RECOVERY_STEPS),
                FighterAction::Recovery | FighterAction::ParryMissed | FighterAction::Stunned => {
                    self.set_neutral(step)
                }
                // The window closed without parrying: vulnerable for 18 images (criterion 22).
                FighterAction::Parry => {
                    self.begin(FighterAction::ParryMissed, step, PARRY_MISSED_STEPS);
                }
                FighterAction::Neutral => {}
            }
        }

        // Attack (criterion 12): Action pressed in the neutral state, out of the rest, on the
        // ground or in the air; the moves stay free (H). Pressed in any other state, it is
        // ignored, with no memory (H).
        if self.action == FighterAction::Neutral && !resting && input.action.pressed {
            self.begin(FighterAction::Preparation, step, PREPARATION_STEPS);
            self.attack_landed = false;
            // Attacking ends the invincibility, from this step on (answer 90, spec 009
            // criterion 3): a hit that lands at this step already touches. Moving and parrying
            // keep it.
            self.invincible_left = 0;
        }
        // Parry (spec 005 criterion 11), decided in `step` before the kit: the neutral state is
        // the one reached here, and Action pressed at the same step attacked above (H).
        if parries {
            debug_assert_eq!(
                self.action,
                FighterAction::Neutral,
                "decided by `neutral_at`"
            );
            self.begin(FighterAction::Parry, step, PARRY_STEPS);
        }
    }

    /// Stunned by a parry at `step` (spec 005 criterion 8), from the next step for 30 images,
    /// frozen (answer 89, spec 009 criterion 1): `freeze` now, then the kit gets the empty input
    /// until the end of the stun (`step`). The kit's values do not change.
    fn stun(&mut self, step: u32) {
        self.begin(FighterAction::Stunned, step + 1, STUN_STEPS);
        self.freeze();
    }

    /// What the kit would still do by itself with the empty input is stopped, at a parry
    /// received, at the start of a missed parry or at a clash: (H) a dash in progress stops dead (its count and its speed back to
    /// 0), with no rest after it (the stun and the recovery last longer); the horizontal speed
    /// goes to 0 (P, question 3 for Hugo: in the air, the fighter falls with no control); a jump
    /// kept in the buffer and the 8 images of a wall jump are dropped, since they would jump or
    /// keep a speed with no input. The vertical speed is kept: gravity goes on.
    fn freeze(&mut self) {
        let body = &mut self.body;
        if body.dash_left > 0 {
            body.dash_left = 0;
            body.vel = Vec2::default();
        }
        body.vel.x = 0;
        body.buffer_left = 0;
        body.wall_jump_left = 0;
    }

    /// Clash at `step` (criterion 23, answers 86 and 101): a fast slide of 150 px opposite to its
    /// own facing at the clash, over the 10 next fighting steps (`CLASH_SLIDE_STEP`), stopped by
    /// a wall, with no control (`freeze` now, the empty input during the slide); (H) in recovery
    /// from the next step, as after a hit (steps 101 to 115 for a clash at step 100), the slide
    /// included. Its hit gives no other contact.
    fn clash(&mut self, step: u32) {
        self.freeze();
        self.recoil_left = match self.body.facing {
            Facing::Right => -CLASH_PUSH,
            Facing::Left => CLASH_PUSH,
        };
        self.clashed_at = step;
        self.attack_landed = true;
        self.begin(FighterAction::Recovery, step + 1, RECOVERY_STEPS);
    }

    /// Starts `action` at `step`, for `steps` images.
    fn begin(&mut self, action: FighterAction, step: u32, steps: u32) {
        self.action = action;
        self.action_since = step;
        self.action_end = step + steps - 1;
    }

    /// Back to the neutral state at `step`. (H) A clash slide still in progress stops: it lives
    /// inside the recovery (only the end of a round on the clock can cut it short).
    fn set_neutral(&mut self, step: u32) {
        self.action = FighterAction::Neutral;
        self.action_since = step;
        self.action_end = 0;
        self.recoil_left = 0;
    }

    /// Replacement at `step`, for a new round: a fresh body at the start of `slot`. (H) The rest
    /// after a dash and the clash slide go back to 0 with the other cooldowns; the score and the
    /// signals are kept, and the action is already neutral since the touch or the end of the
    /// round on the clock.
    fn replace(&mut self, slot: usize, step: u32, arena: SabreArenaId) {
        self.body = start_body(slot, step, arena);
        self.dash_rest_left = 0;
        self.recoil_left = 0;
    }

    /// Hit zone of the attack of this fighter (criterion 15, H): 110 px wide from the middle of
    /// the body, on the side of the facing of the kit; the upper half of the standing box,
    /// measured from the feet of the attacker, that of the old high guard (spec 005 criterion 4,
    /// answer 85 of Hugo). It passes over a sliding defender standing at the same height (box of
    /// 28 × 48).
    fn hit_zone(&self) -> Rect {
        let Vec2 { x, y } = self.body.pos;
        let (x0, x1) = match self.body.facing {
            Facing::Right => (x, x + HIT_REACH),
            Facing::Left => (x - HIT_REACH, x),
        };
        Rect {
            min: Vec2 {
                x: x0,
                y: y - BODY_HEIGHT,
            },
            max: Vec2 {
                x: x1,
                y: y - BODY_HEIGHT / 2,
            },
        }
    }

    /// The attack of this fighter touches the body of `defender` at this step (criteria 15
    /// and 16): an active hit that has not given its contact yet, whose zone overlaps the box
    /// of the defender (28 × 96, or 28 × 48 in a slide). An invincible defender gets no contact
    /// at all (spec 005 criterion 16 and edge case: no touch, no push; H: no parry either): the
    /// hit stays live, the attack goes on to its recovery.
    fn gives_contact(&self, defender: &Fighter) -> bool {
        self.hit_is_live()
            && defender.invincible_left == 0
            && self.hit_zone().overlaps(&defender.body.body_box())
    }

    /// An active hit that has not given its contact yet (criterion 16): only such a hit can
    /// clash (criterion 23).
    fn hit_is_live(&self) -> bool {
        self.action == FighterAction::Active && !self.attack_landed
    }

    /// This fighter faces `attacker` (spec 005 criterion 6 and edge case "back to back"): it
    /// looks the other way from the attacker, and towards it (or both at the same x). Only such a
    /// fighter parries.
    fn faces(&self, attacker: &Fighter) -> bool {
        let (me, them) = (self.body.pos.x, attacker.body.pos.x);
        self.body.facing != attacker.body.facing
            && match self.body.facing {
                Facing::Right => them >= me,
                Facing::Left => them <= me,
            }
    }

    fn write_to(&self, sum: &mut Checksum) {
        let Fighter {
            body,
            action,
            action_since,
            action_end,
            attack_landed,
            touches_left,
            rounds_won,
            hit_at,
            parried_at,
            clashed_at,
            dash_rest_left,
            invincible_left,
            recoil_left,
        } = self;
        body.write_to(sum);
        action.write_to(sum);
        sum.write_u32(*action_since);
        sum.write_u32(*action_end);
        sum.write_bool(*attack_landed);
        sum.write_u8(*touches_left);
        sum.write_u8(*rounds_won);
        sum.write_u32(*hit_at);
        sum.write_u32(*parried_at);
        sum.write_u32(*clashed_at);
        sum.write_u8(*dash_rest_left);
        sum.write_u8(*invincible_left);
        sum.write_i32(*recoil_left);
    }
}

impl FighterAction {
    fn write_to(&self, sum: &mut Checksum) {
        sum.write_u8(*self as u8);
    }
}

impl MatchPhase {
    fn write_to(&self, sum: &mut Checksum) {
        sum.write_u8(*self as u8);
    }
}

/// The solids of one step, on the stack: no allocation.
struct Solids {
    rects: [Rect; MAX_SOLIDS],
    len: usize,
}

impl Solids {
    fn of(sides: &[Rect], inner: &[Rect]) -> Self {
        let len = sides.len() + inner.len();
        let mut rects = [sides[0]; MAX_SOLIDS];
        rects[..sides.len()].copy_from_slice(sides);
        rects[sides.len()..len].copy_from_slice(inner);
        Self { rects, len }
    }

    fn as_slice(&self) -> &[Rect] {
        &self.rects[..self.len]
    }
}

/// Feet of `slot` at its start, in units.
fn start_pos(slot: usize, arena: SabreArenaId) -> Vec2 {
    Vec2 {
        x: arena.data().start_x[slot],
        y: SABRE_FLOOR_TOP_PX * UNITS_PER_PIXEL,
    }
}

/// A fresh body at the start of `slot`: standing still, cooldowns at 0, `prev_pos` = `pos`,
/// facing of the slot, contacts detected. `pose_since` = `step`.
fn start_body(slot: usize, step: u32, arena: SabreArenaId) -> PlayerState {
    let mut body = PlayerState::spawned(start_pos(slot, arena), step);
    body.facing = START_FACING[slot];
    let data = arena.data();
    let solids = Solids::of(data.arena.solids, data.inner);
    detect_surfaces(
        &mut body,
        &Obstacles {
            solids: solids.as_slice(),
        },
    );
    body
}

/// What the move of a fighting step decided for the actions of the sabre.
#[derive(Clone, Copy, Debug, Default)]
struct Moved {
    /// A step of rest after a dash.
    resting: bool,
    /// A parry opens at this step.
    parries: bool,
}

#[cfg(test)]
mod tests;

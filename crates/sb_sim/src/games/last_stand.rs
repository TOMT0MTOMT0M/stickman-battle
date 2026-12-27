//! Last Stand (ex-« Roi de la plateforme »), de 2 à 8 joueurs (spec 006, ADR 0015 partie A ;
//! noms décidés par Tom le 21/12/2026).
//!
//! Tâche 11, le squelette (critères 1 à 9 et 20) : création de 2 à 8 joueurs, départs tirés au
//! sort, kit sans dash ni bunnyhop ni accroche au plafond, plateforme qui rétrécit par paliers
//! avec son annonce, élimination sous le bas du cadre, classement sans égalité, mort subite (son
//! multiplicateur seulement : il ne s'appliquera qu'avec les coups, tâche 12), somme et vues.
//!
//! Tâche 12, les coups (critères 10 à 12, 17 et 19, et l'application du multiplicateur du
//! critère 7) :
//! - Action pressée en état neutre, au sol ou en l'air, hors de la perte de contrôle : coup
//!   pressé au pas 100, préparation aux pas 100 à 105, actif aux pas 106 à 109, récupération aux
//!   pas 110 à 121, neutre au pas 122. Pressée dans un autre état : ignorée, sans mémoire. Le
//!   déplacement reste libre pendant le coup.
//! - La direction est lue au pas de l'appui : Haut donne le coup vers le haut ; Bas, si
//!   l'attaquant est en l'air à la fin du déplacement de ce pas (H), le coup vers le bas ; sinon
//!   le coup normal (Bas au sol compris). Zone : 90 px du milieu du corps vers le regard du pas
//!   du contact ; toute la hauteur de la boîte pour le coup normal ; une bande de 48 px juste
//!   au-dessus de la tête pour le coup haut, juste sous les pieds pour le coup bas (P : elles ne
//!   touchent pas un corps à leur propre hauteur). Rectangles semi-ouverts : une boîte qui
//!   affleure la zone n'est pas touchée.
//! - Un coup touche chaque cible au plus une fois, plusieurs cibles possibles. Au pas du
//!   contact, la vitesse de la cible est remplacée par la projection, dans le sens où regarde
//!   l'attaquant, multipliée par la mort subite (entier de 64 bits, arrondi à l'unité la plus
//!   proche) ; son action est annulée ; elle perd le contrôle pendant les 18 pas suivants (101 à
//!   118 pour un contact au pas 100) : le kit reçoit l'entrée vide (ni course, ni saut, ni
//!   double saut, ni retournement), aucun coup ne part, et (H) le contrôle en l'air du kit est
//!   coupé : la vitesse horizontale est gardée en l'air au lieu d'être freinée (sans quoi une
//!   projection de 900 px/s s'arrêterait en 7 pas, comme avec la direction opposée tenue). La
//!   gravité continue ; au sol, le kit freine comme d'habitude. Au pas 119, elle rejoue. (H)
//!   Une projection vers le haut décolle tout de suite une cible posée sur la plateforme : son
//!   contact au sol est effacé et la sortie de la plateforme comptée au pas de la touche, sans
//!   quoi le kit freinerait la projection de 180 px/s au sol au pas suivant.
//! - Résolution (ADR 0015 point 9) : tous les contacts du pas sont lus avant le moindre effet,
//!   sur l'état d'après les déplacements et les actions ; deux joueurs qui se frappent au même
//!   pas sont touchés tous les deux, sans choc. Plusieurs attaquants sur une même cible : la
//!   dernière projection écrite, dans l'ordre des emplacements (celle du plus grand), l'emporte
//!   (P) ; tous sont retenus comme derniers touchants.
//! - Dernier touché : chaque joueur retient le pas du dernier coup reçu et ses auteurs. Éliminé
//!   au plus 180 pas après ce coup (contact au pas 100, éliminé à la fin du pas 280 au plus
//!   tard), il rapporte une poussée à chacun d'eux, même éliminé depuis. (H) Les poussées d'un
//!   pas d'élimination sont comptées avant le départage de ce pas.
//! - Les corps se traversent : se poser sur un joueur n'a aucun effet. Aucun arrêt sur image
//!   (P), aucune invincibilité.
//!
//! Tâche 13, la parade (critères 15 et 16, et sa part des critères 7 et 17) :
//! - Parade pressée (`parry.pressed`, jamais `held` seul) en état neutre, au sol ou en l'air,
//!   immobile ou en mouvement, hors de la perte de contrôle : fenêtre aux pas 100 à 113 pour un
//!   appui au pas 100, déplacement libre. Action et parade pressées au même pas : la parade part.
//!   Défense ne fait toujours rien. Pressée dans un autre état : ignorée, sans mémoire.
//! - Parade ratée (fenêtre finie sans rien parer) : pas 114 à 131, sans pouvoir bouger : le kit
//!   reçoit l'entrée vide et la vitesse horizontale passe à 0 au pas 114 ; en l'air, le joueur
//!   tombe tout droit, comme au Sabre. Neutre au pas 132. Un coup reçu l'annule, comme toute
//!   action.
//! - Parade réussie : un contact donné pendant la fenêtre à un parant qui regarde l'attaquant
//!   (le milieu de l'attaquant du côté de son regard, ou (H) à la même abscisse) est paré, tous
//!   ceux d'un même pas. Le parant n'est pas touché ; il est neutre au pas suivant et retient le
//!   pas de ce renvoi. L'attaquant reçoit la projection qu'aurait reçue sa victime, l'horizontale
//!   inversée (H : la verticale gardée), mort subite comprise, sans étourdissement ; son coup
//!   continue jusqu'au bout de sa récupération. (H) Il perd aussi le contrôle pendant 18 pas,
//!   comme une cible touchée (critère 12) : ce n'est pas un étourdissement au sens du Sabre
//!   (critère 19), et sans elle le kit freinerait la projection renvoyée tout de suite en l'air.
//! - Un coup paré n'est pas une touche : le parant garde son dernier touché. Le parant devient
//!   le dernier touchant de l'attaquant paré, fenêtre de 180 pas comprise (critère 17).
//! - (H) Plusieurs auteurs d'une projection au même pas (attaquants et parants mêlés) : le plus
//!   grand emplacement donne la vitesse, comme entre attaquants (P) ; seule une vraie touche
//!   annule l'action. Un parant touché de dos au même pas pare quand même ceux qu'il regarde.
//! - Un joueur éliminé pendant sa parade : tout s'arrête avec lui (action figée, ni parade
//!   ratée, ni renvoi).
//!
//! Tâche 14, l'accroche au rebord (critère 18 ; Hugo, 20/12, réponse 8, valeurs à ajuster en
//! test) :
//! - Accroche automatique, lue à la fin du déplacement de chaque pas : joueur en l'air, vitesse
//!   verticale nulle ou vers le bas, bord de la boîte tourné vers la plateforme à 24 px au plus
//!   du flanc, côté extérieur (donc jamais sous la plateforme), haut de la boîte entre 16 px
//!   au-dessus et 48 px sous le dessus de la plateforme, bornes comprises.
//! - Accroché au pas 100 : collé au flanc à ce pas, à sa hauteur du moment (H), regard vers la
//!   plateforme, immobile et sans gravité à la fin des pas 100 à 159 ; il lâche au pas 160, où il
//!   tombe et rejoue. Il ne remonte jamais tout seul.
//! - Saut pressé (pas 101 à 159) : il remonte avec le premier saut du kit (1 131 px/s, environ
//!   200 px : depuis le bas de la zone, les pieds passent 56 px au-dessus de la plateforme) ;
//!   direction lue à ce pas, comme pour tout saut, (H) sauf si la tête est encore sous le dessous
//!   de la plateforme : elle est ignorée jusqu'à ce que la tête touche le flanc (deux pas au
//!   plus), sans quoi la tenir vers la plateforme ferait passer dessous ; si un palier retire le
//!   flanc entre-temps, elle agit dès le pas du palier. Le double saut reste disponible : (H)
//!   l'accroche le recharge à toute hauteur, comme tout contact avec un mur dans le kit.
//! - (H) Rien d'autre n'agit pendant l'accroche : Action, parade et direction sont ignorées, sans
//!   mémoire. Un coup déjà parti, un coup dont Action est relâchée ou une parade commencés avant
//!   l'accroche vont à leur terme (leur déplacement est libre, critères 10 et 15) ; un coup dont
//!   Action est tenue est perdu (tâche 15) ; pendant une parade ratée, Saut est ignoré aussi.
//! - Pas d'accroche pendant les 30 pas qui suivent un coup reçu (101 à 130 pour un coup au pas
//!   100), (H) ni après un coup renvoyé par une parade.
//! - Tout coup reçu décroche (P), projection normale ; (H) une projection renvoyée par une parade
//!   aussi. Un rétrécissement décroche (P) dès son pas, avant tout déplacement. (H) Ce pas est
//!   un pas ordinaire du kit, avec les contacts de la fin du pas d'avant, comme pour le sol qui
//!   disparaît : Saut pressé à ce pas n'est pas une remontée, mais un saut contre le flanc si le
//!   haut de la boîte était à moins de 16 px sous le dessus, un double saut sinon.
//! - (H) Une seule accroche par passage en l'air, sans quoi un joueur qui lâche se raccrocherait
//!   aussitôt : elle se recharge en se posant sur la plateforme et à chaque coup reçu.
//! - Un joueur accroché n'est pas sur la plateforme : sa dernière sortie ne change pas.
//!
//! Tâche 15, le coup chargé (critères 13 et 14, et sa part des critères 7 et 16) :
//! - Action pressée au pas 100 et encore tenue (`held`) à la fin de la préparation : le coup
//!   attend. Relâchée au pas 120 (20 pas tenus) : préparation aux pas 100 à 105, charge aux pas
//!   106 à 119, actif aux pas 120 à 123, récupération aux pas 124 à 135. Il ne part jamais tout
//!   seul : il est actif au pas où Action n'est plus tenue, aussi tard soit-il.
//! - Multiplicateur de la projection : 1 000 + 800 × (pas tenus − 6) / 30 millièmes, à l'entier
//!   inférieur, 1 000 jusqu'à 6 pas tenus, 1 800 à partir de 36. Il se multiplie avec celui de la
//!   mort subite (P), projection renvoyée par une parade comprise.
//! - Tenue sans interruption depuis l'appui : `pressed` sans `held` donne un coup non chargé ; (H)
//!   relâchée puis pressée de nouveau pendant la préparation aussi, le relâchement compte. (H) Un
//!   nouvel appui dit qu'elle a été relâchée, même entre deux pas (ADR 0006 section 2) : pendant
//!   la charge, le coup part à ce pas, avec les pas tenus jusque-là. Le nouvel appui lui-même est
//!   ignoré, sans mémoire.
//! - Pendant la charge (pas 106 à 119, ni la préparation, ni le pas du relâchement), le joueur
//!   avance à 270 px/s au plus, au sol comme en l'air. Au sol, le kit freine (4 000 px/s²,
//!   direction tenue) ; en l'air, 135 px/s par pas, (H) dès le pas d'un saut mural compris, dont
//!   les 8 images ignorent toujours les directions. Les sauts gardent leur hauteur. Aucune
//!   glissade ne commence, et (H) celle qui est en cours finit au premier pas de la charge.
//! - Coup reçu, élimination : la charge s'arrête, sans coup. (H) Une parade pressée pendant la
//!   charge est ignorée, sans mémoire.
//! - (H) Accroche au rebord : à la fin de la préparation comme pendant la charge, un joueur
//!   accroché dont Action est toujours tenue perd son coup et redevient neutre : le coup ne part
//!   jamais tant qu'elle est tenue. Le relâchement compte, accroché ou non : pendant la
//!   préparation, le coup part au pas 106 sans charge ; au pas même de l'accroche, il part à ce
//!   pas. Accroché pendant sa préparation mais plus à sa fin (remontée, palier), le joueur charge
//!   comme d'habitude, tous ses pas tenus comptés.
//! - (H) La direction du coup reste celle de l'appui : un coup vers le bas chargé en l'air reste
//!   un coup vers le bas s'il est relâché au sol.
//!
//! Cadre (Tom, 21/12, T7) : 1 676 × 943 px de simulation. Plateforme de départ de 1 400 px de
//! large et 16 px d'épaisseur, centrée en x, dessus à 560 px (Hugo, 20/12, réponse 18). Rien
//! d'autre n'est solide. Un joueur dont la boîte est entièrement sous 943 px est éliminé ; aucune
//! limite sur les côtés ni en haut (P, critère 8).
//!
//! Rétrécissement (Hugo, 20/12, réponse 3) : 105 px de chaque côté, d'un coup, aux pas 600,
//! 1 200, 1 800 et 2 400 (1 190, 980, 770 puis 560 px de large), puis 300 px au pas 3 000. Le
//! palier du pas 600 est le premier pas simulé avec la nouvelle largeur ; il est annoncé dans la
//! vue à la fin des pas 540 à 599, et ainsi de suite, le pas 3 000 compris. La plateforme ne
//! dépend que du numéro du pas : elle se calcule depuis lui, sans champ dans l'état (H), comme le
//! multiplicateur de la mort subite (critère 7).
//!
//! Ordre d'un pas (ADR 0015 point 9) : `step += 1` ; manche finie : seul le pas avance, chaque
//! corps reçoit `prev_pos = pos` ; sinon, la plateforme de ce pas (le palier dû à ce pas, avant
//! tout déplacement) ; chaque joueur en jeu, dans l'ordre des emplacements, entrée filtrée
//! (Défense retirée : pas de dash ; entrée vide pendant la perte de contrôle et la parade ratée)
//! et réglage du kit (contrôle en l'air coupé, demi-vitesse), calculés depuis l'état sauvegardé et
//! l'entrée du pas, puis kit contre la seule plateforme, la sortie de la plateforme s'il l'a
//! quittée à ce pas, et
//! l'accroche au rebord ; un accroché lâche d'abord s'il le doit, sinon il ne bouge pas ; un éliminé garde son corps figé ; puis les actions de chaque joueur en jeu (fin des actions
//! minutées, nouvelle parade ou nouveau coup) ; puis les coups et les parades, résolus pour tous
//! à la fois ; puis les éliminations de ce pas, toutes à la fois, avec leurs poussées ; puis la
//! fin de la manche. Aucun résultat ne dépend de l'ordre des emplacements, sauf la vitesse d'un
//! joueur projeté par plusieurs auteurs au même pas (P ci-dessus) : le déplacement et les
//! actions ne lisent que le joueur et la plateforme, les contacts sont tous lus avant leurs
//! effets.
//!
//! Sol qui disparaît (Hugo, 20/12, réponse 20 ; série 2, n° 25) : le jeu ne relit pas les
//! contacts après un palier (H). Comme pour le kit partout ailleurs, le contact détecté à la fin
//! du pas 599 sert au pas 600 : un joueur dont le sol disparaît au pas 600 saute encore du sol à
//! ce pas, perd le sol à la fin du pas 600 et a son délai de grâce (coyote) de 5 pas, aux pas 601
//! à 605, exactement comme s'il avait marché hors du bord au pas 600.
//!
//! Élimination au pas 100 : le joueur est éliminé à la fin du pas 100 (`eliminated_at` = 100),
//! son corps ne bouge plus à partir du pas 101, ses entrées sont ignorées. Les éliminés d'un même
//! pas prennent les dernières places libres, départagés par la dernière sortie de la plateforme
//! la plus tardive, puis par le plus de poussées, puis par le tirage de la partie (critère 9).
//! La manche finit à la fin du pas où il reste au plus un joueur en jeu ; le dernier en jeu est
//! premier.

use crate::arena::{
    Arena, LAST_STAND_HEIGHT_PX, LAST_STAND_PLATFORM_TOP_PX, LAST_STAND_WIDTH_PX, LastStandArenaId,
};
use crate::checksum::Checksum;
use crate::collision::{Obstacles, detect_surfaces};
use crate::geom::{Rect, Vec2};
use crate::input::{Button, StepInput, Vertical};
use crate::movement::{KitTuning, SHEET_TUNING, WALL_JUMP_STEPS};
use crate::player::{BODY_WIDTH, Facing, PlayerState, PlayerView, Pose};
use crate::rng::Rng;
use crate::sandbox::move_player;
use crate::{MAX_PLAYERS, MiniGame, UNITS_PER_PIXEL};
use alloc::vec::Vec;

mod bot;

const PX: i32 = UNITS_PER_PIXEL;

/// Kit values of Last Stand (spec 006 criterion 3, T1 decided by Tom on 21/12): no bunnyhop,
/// no hang under the platform; the full running speed. The dash is cut by filtering Defense, not
/// here; the coyote time stays at 5 steps.
const LAST_STAND_TUNING: KitTuning = KitTuning {
    bunnyhop: false,
    ceiling_hang: false,
    ..SHEET_TUNING
};

/// Kit values during a charge (criterion 14): half of the running speed, 270 px/s, on the ground
/// as in the air, where a greater speed is braked down to it; no ground slide.
const CHARGING_TUNING: KitTuning = KitTuning {
    run_speed_percent: 50,
    air_excess_kept: false,
    ground_slide: false,
    ..LAST_STAND_TUNING
};

/// x of the middle of the frame, where the platform is centred: 838 px.
const MIDDLE_X: i32 = LAST_STAND_WIDTH_PX * PX / 2;

/// Width of the platform at the start, 1 400 px (criterion 4).
const START_WIDTH: i32 = 1400 * PX;

/// Thickness of the platform, 16 px (Hugo, 20/12, answer 18).
const THICKNESS: i32 = 16 * PX;

/// Top of the platform, 560 px under the top of the frame (answer 18).
const PLATFORM_TOP: i32 = LAST_STAND_PLATFORM_TOP_PX * PX;

/// A player whose box is entirely under this line is eliminated: the bottom of the frame,
/// 943 px (criterion 8, Hugo, 20/12, series 2, no. 20 b).
const ELIMINATION_LINE: i32 = LAST_STAND_HEIGHT_PX * PX;

/// Each of the first four steps of the shrinking takes 105 px off each side, at once (answer 3).
const SHRINK_PER_SIDE: i32 = 105 * PX;

/// Width of the platform after its last step, 300 px (criterion 5).
const MIN_WIDTH: i32 = 300 * PX;

/// Steps at which the width changes (criterion 5): every 10 s from step 600, then the minimal
/// width at step 3 000 (50 s). Each one is the first step simulated with the new width.
const CHANGE_STEPS: [u32; 5] = [600, 1200, 1800, 2400, 3000];

/// The band about to disappear is announced during the 60 steps before each change (criterion
/// 6): at the end of steps 540 to 599 for the change of step 600.
const ANNOUNCE_STEPS: u32 = 60;

/// Step from which the round goes on in sudden death, 70 s (criterion 7).
const SUDDEN_DEATH_STEP: u32 = 4200;

/// Knockback multiplier, in thousandths, outside the sudden death.
const PLAIN_PERMILLE: u32 = 1000;

/// Knockback multiplier at step 4 200, in thousandths: × 1.5 (criterion 7)...
const SUDDEN_DEATH_PERMILLE: u32 = 1500;

/// ...then + 0.25 every 300 steps (5 s)...
const SUDDEN_DEATH_RAISE_PERMILLE: u32 = 250;
const SUDDEN_DEATH_RAISE_STEPS: u32 = 300;

/// ...up to × 10, reached at step 14 400 (P, Tom, 21/12/2026, spec 006 criterion 7 and open
/// point 1). Without a cap, after 45 to 80 min of sudden death, a hit would send a player
/// beyond an `i32` in position (no bound on the sides, no cap on the speed upwards), and every
/// peer would panic. With the charge (× 1.8 at most), a knockback is × 18 at most:
/// - strike up: 18 000 px/s upwards, 4 608 000 units/s, far under the 2^30 units/s that
///   `integrate_axis` holds; under the gravity of 3 200 px/s², its apex is 18 000² / 6 400 ≈
///   50 625 px above the hit, about 13 million units, against 2^31 ≈ 2 147 million;
/// - normal strike: 16 200 px/s outwards (5 400 px/s up, apex about 4 600 px above): even kept
///   for the 40 s of the longest flight (the strike up: about 6 s up, 34 s down at 1 500 px/s
///   at most), 648 000 px, about 166 million units;
/// - strike down: 14 400 px/s, braked at once to the fall cap of 1 500 px/s by the kit.
///
/// A knockback replaces the speed and never adds to it, sent back by a parry or not (same
/// magnitude): only a chain of more than 160 knockbacks of the strike up at × 18, each received
/// near the apex of the previous one, could lift a body out of an `i32`. Each one needs another
/// player within reach at that height: under the target of a strike up, or above the attacker
/// whose strike up is parried.
const SUDDEN_DEATH_MAX_PERMILLE: u32 = 10_000;

/// A strike (criterion 10): 6 steps of preparation, 4 active steps, 12 steps of recovery.
pub const PREPARATION_STEPS: u32 = 6;
const ACTIVE_STEPS: u32 = 4;
const RECOVERY_STEPS: u32 = 12;

/// Reach of a strike, from the middle of the body towards the facing, 90 px (criterion 10).
const STRIKE_REACH: i32 = 90 * PX;

/// Thickness of the bands of the strikes up and down, 48 px (criterion 11, Hugo, 20/12, series
/// 2, no. 21; P: bands of 90 × 48 px, just above the head and just under the feet).
const BAND: i32 = 48 * PX;

/// Knockback of the normal strike: 900 px/s outwards and 300 px/s upwards (criterion 12).
const NORMAL_OUT: i32 = 900 * PX;
const NORMAL_UP: i32 = 300 * PX;
/// Knockback of the strike up: 1 000 px/s upwards and 200 px/s outwards.
const UP_UP: i32 = 1000 * PX;
const UP_OUT: i32 = 200 * PX;
/// Knockback of the strike down: 800 px/s downwards, no horizontal speed.
const DOWN_DOWN: i32 = 800 * PX;

/// Multiplier of a strike that is not charged, in thousandths. The charge (criterion 13) adds up
/// to 800 to it over the 30 steps that follow the preparation, up to 36 steps held (0.6 s); it
/// multiplies with the sudden death (P, criterion 7).
const UNCHARGED_PERMILLE: u32 = 1000;
const CHARGE_BONUS_PERMILLE: u32 = 800;
pub const CHARGE_STEPS: u32 = 30;

/// Guard against an overflow of the kit (`integrate_axis` holds up to 2^30 units per second):
/// each component of a knockback is capped at 2^29 units per second, 2 097 152 px/s. Not a
/// rule, and never reached in a game: with the cap of the sudden death (× 10) and the charge
/// (× 1.8), a knockback is 18 000 px/s at most (`SUDDEN_DEATH_MAX_PERMILLE`). It only keeps
/// `scaled` safe for any argument.
const KNOCKBACK_GUARD: u64 = 1 << 29;

/// Steps of loss of control after a hit, 18 (0.3 s, criterion 12).
const KNOCKED_STEPS: u8 = 18;

/// Parry window (criterion 15, convention): steps 100 to 113 for a parry pressed at step 100. 14
/// steps, not the 7 of the sheets: decision of Tom, 25/12/2026, (P) until Hugo confirms it; the
/// alternative is 9.
const PARRY_STEPS: u32 = 14;

/// Missed parry (criterion 15, convention): vulnerable and immobile at steps 114 to 131.
const PARRY_MISSED_STEPS: u32 = 18;

/// Ledge grab (criterion 18, Hugo, 20/12, answer 8, values to tune in tests): the side of the
/// box turned to the platform is at most 24 px outside its flank...
const LEDGE_REACH: i32 = 24 * PX;
/// ...and the top of the box is from 16 px above to 48 px under the top of the platform, both
/// included. The zone is 64 px high: a fall, 25 px per step at most, cannot skip it.
const LEDGE_ABOVE: i32 = 16 * PX;
const LEDGE_UNDER: i32 = 48 * PX;

/// A player hangs from the ledge 60 steps (1 s) at most (criterion 18, convention): steps 100 to
/// 159 for a grab at step 100, then it lets go at step 160.
const LEDGE_STEPS: u32 = 60;

/// No grab during the 30 steps (0.5 s) that follow a hit received (criterion 18, convention):
/// steps 101 to 130 for a hit at step 100.
const LEDGE_BAN_STEPS: u32 = 30;

/// A player eliminated at most 180 steps (3 s) after the last hit it received gives a push to
/// the authors of that hit (criterion 17).
const BONUS_STEPS: u32 = 180;

/// What a player of Last Stand does, besides moving (criteria 10 and 15). Numbers never change.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContenderAction {
    Neutral = 0,
    Preparation = 1,
    Active = 2,
    Recovery = 3,
    /// Parry window, 14 steps (criterion 15): 100 to 113 for a parry pressed at step 100.
    Parry = 4,
    /// Missed parry, 18 steps without moving (criterion 15): 114 to 131.
    ParryMissed = 5,
    /// Charge, between `Preparation` and `Active`, as long as Action is held (criterion 13):
    /// 106 to 119 for a strike pressed at step 100 and released at step 120.
    Charging = 6,
}

/// The three strikes, by the vertical direction held at the press (criterion 11). Numbers never
/// change.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strike {
    /// No vertical direction, or Down on the ground: the whole height of the body.
    Normal = 0,
    /// Up: the band above the head.
    Up = 1,
    /// Down in the air: the band under the feet.
    Down = 2,
}

/// Side of the platform from which a player hangs (criterion 18). Numbers never change.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LedgeSide {
    /// Not hanging.
    None = 0,
    /// Left flank of the platform: the player is on its left and faces right.
    Left = 1,
    /// Right flank: the player is on its right and faces left.
    Right = 2,
}

/// The platform at the end of the last step, read by Godot at each image (ADR 0015 point 5).
/// Units, y downwards, like `PlayerView`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlatformView {
    /// Left edge at the end of the previous step: Godot interpolates as for `prev_pos`. The
    /// platform shrinks at once, so it is always `left` (nothing to interpolate, ADR 0015 point 5).
    pub prev_left: i32,
    /// Right edge at the end of the previous step, always `right`.
    pub prev_right: i32,
    /// Left edge, included: 138 px at the start.
    pub left: i32,
    /// Right edge, excluded: 1 538 px at the start.
    pub right: i32,
    /// Top of the platform, 560 px.
    pub top: i32,
    /// Underside of the platform, 576 px.
    pub bottom: i32,
    /// Edges after the announced change: the bands `[left, next_left[` and
    /// `[next_right, right[` are about to disappear. Equal to `left` and `right` when no change
    /// is announced.
    pub next_left: i32,
    pub next_right: i32,
    /// Step at which the announced change takes effect, 0 = none announced.
    pub change_at: u32,
}

/// Everything Godot may read about a player of Last Stand, besides its `PlayerView`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContenderView {
    /// Step at the end of which the player was eliminated, 0 = in play.
    pub eliminated_at: u32,
    /// Step at the end of which the player last left the platform, 0 = never (criterion 9).
    pub left_platform_at: u32,
    /// Hits that made someone fall (criteria 9 and 17): a player eliminated at most 180 steps
    /// after the last hit it received gives one to each author of that hit.
    pub pushes: u8,
    /// Place in the round, 1 is first; 0 while it is not known yet.
    pub place: u8,
    /// What the player does (criterion 10).
    pub action: ContenderAction,
    /// Step at which the action started (the press for `Preparation`). After a successful parry,
    /// it is the first step of `Neutral`, the step after the parry: at the end of the step of
    /// the parry, it is one more than the current step, as in the Sabre. The display must guard
    /// `step - action_since` (saturating subtraction).
    pub action_since: u32,
    /// The strike in progress, or the last one: kept until the next press (criterion 11).
    pub strike: Strike,
    /// Steps during which Action was held without a break since the press of that strike, the
    /// step of the press included (criterion 13): 20 for a press at step 100 released at step
    /// 120, 0 for a press released before its step. It goes on after 36, the full charge; kept
    /// until the next strike. The charge is in progress when `action` is `Charging`.
    pub held_steps: u32,
    /// Steps of loss of control to come (criterion 12): 18 at the end of the step of a hit
    /// received, lowered by 1 at the end of each step that follows; the player does nothing at a
    /// step that starts with it above 0 (101 to 118 for a hit at step 100).
    pub knocked_left: u8,
    /// Step of the last hit received, 0 = never (criterion 17).
    pub hit_at: u32,
    /// Authors of the last hit received, one bit per slot (bit 0: slot 0): several when they hit
    /// at the same step. 0 = never hit. A player whose strike was parried counts the players
    /// who parried it among them (criterion 17).
    pub hit_by: u8,
    /// Step of the last successful parry made (the last strike sent back), 0 = never
    /// (criterion 16).
    pub parried_at: u32,
    /// Side of the platform from which the player hangs at the end of this step, `None` when it
    /// does not hang (criterion 18).
    pub ledge_side: LedgeSide,
    /// Step at which the player grabbed the ledge, 0 = not hanging. It lets go by itself at the
    /// step `ledge_since` + 60.
    pub ledge_since: u32,
}

/// Everything Godot may read about the round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoundView {
    /// Steps left until the sudden death, 4 200 at the start (70 s), 0 from step 4 200 on.
    /// Frozen at the end of the round.
    pub steps_left: u16,
    /// Players still in play.
    pub in_play: u8,
    /// Step at the end of which the round ended, 0 = in progress.
    pub over_at: u32,
    /// The round goes on after 70 s with several players in play (criterion 7).
    pub sudden_death: bool,
    /// Multiplier of the knockbacks of this step, in thousandths: 1 000, then 1 500 from step
    /// 4 200, + 250 every 300 steps, 10 000 at most from step 14 400 (criterion 7). Frozen at
    /// the end of the round.
    pub knockback_permille: u32,
}

/// One player: its movement state (the kit's), then what Last Stand adds. The checksum writes
/// the fields in declaration order.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Contender {
    body: PlayerState,
    /// As in `ContenderView`.
    eliminated_at: u32,
    left_platform_at: u32,
    pushes: u8,
    place: u8,
    action: ContenderAction,
    action_since: u32,
    /// Last step of the current timed action (`Preparation`, `Active`, `Recovery`): the next
    /// step starts the following one. 0 in `Neutral` and in `Charging`, which have none.
    action_end: u32,
    strike: Strike,
    /// As in `ContenderView`.
    held_steps: u32,
    /// Targets already touched by the current strike, one bit per slot: a strike touches each
    /// one once (criterion 10). Back to 0 at each press.
    struck: u8,
    knocked_left: u8,
    hit_at: u32,
    hit_by: u8,
    parried_at: u32,
    /// As in `ContenderView`. The side is not in the state: a hanging player faces the platform
    /// (`ledge_side`).
    ledge_since: u32,
    /// (H) The only grab of this passage in the air is used: set at a grab, cleared by standing
    /// on the platform and by a hit received.
    ledge_used: bool,
}

/// Last Stand. Its state is a few hundred bytes for 8 players, the `Vec` included (criterion 20).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LastStand {
    step: u32,
    /// The draw of the game: the starts, the facing of a player in the middle, the last tie
    /// break of the ranking.
    rng: Rng,
    /// 2 to 8, in slot order, never shortened: an eliminated player keeps its slot.
    players: Vec<Contender>,
    /// Step at the end of which the round ended, 0 = in progress.
    over_at: u32,
    /// Number of the arena, fixed at creation. The floors stay out of the state (ADR 0025).
    arena: LastStandArenaId,
}

impl LastStand {
    pub const MIN_PLAYERS: usize = 2;
    pub const MAX_PLAYERS: usize = MAX_PLAYERS;

    /// Panics unless `players` is 2 to 8 (criterion 1).
    ///
    /// Starts (criterion 2): the starting platform is cut into N + 1 equal parts, the N players
    /// stand at the N borders between them, the k-th from the left at k × 1 400 px / (N + 1) of
    /// the left edge (integer division in units). Which player stands where is drawn
    /// (Fisher-Yates, from the right). Everyone faces the middle; a player exactly in the middle
    /// (N odd) faces a side drawn after the places.
    pub fn new(players: usize, seed: u64) -> Self {
        Self::in_arena(players, seed, LastStandArenaId::Flat)
    }

    /// Same as [`LastStand::new`], in `arena` (spec 016): same places from left to right, the floors
    /// above the main platform change nothing to the starts. In the Stairs, each one stands on the
    /// step under its place (`start_top`).
    pub fn in_arena(players: usize, seed: u64, arena: LastStandArenaId) -> Self {
        assert!(
            (Self::MIN_PLAYERS..=Self::MAX_PLAYERS).contains(&players),
            "Last Stand takes {} to {} players, got {players}",
            Self::MIN_PLAYERS,
            Self::MAX_PLAYERS
        );
        let mut rng = Rng::from_seed(seed);
        // `order[k]`: slot of the k-th place from the left.
        let mut order = [0usize; MAX_PLAYERS];
        for (k, slot) in order.iter_mut().enumerate() {
            *slot = k;
        }
        shuffle(&mut rng, &mut order[..players]);
        let parts = i32::try_from(players + 1).expect("at most 9 parts");
        let platform = platform_at(0);
        let mut slots_x = [0i32; MAX_PLAYERS];
        for (k, &slot) in order[..players].iter().enumerate() {
            let border = i32::try_from(k + 1).expect("at most 8 borders");
            slots_x[slot] = platform.min.x + border * START_WIDTH / parts;
        }
        let mut contenders = Vec::with_capacity(players);
        for &x in &slots_x[..players] {
            let facing = match x.cmp(&MIDDLE_X) {
                core::cmp::Ordering::Less => Facing::Right,
                core::cmp::Ordering::Greater => Facing::Left,
                // (H) 0 faces left, 1 faces right.
                core::cmp::Ordering::Equal => {
                    if rng.below(2) == 0 {
                        Facing::Left
                    } else {
                        Facing::Right
                    }
                }
            };
            let mut body = PlayerState::spawned(
                Vec2 {
                    x,
                    y: start_top(arena, x),
                },
                0,
            );
            body.facing = facing;
            detect_surfaces(
                &mut body,
                &Obstacles {
                    solids: arena.data().floors[0],
                },
            );
            contenders.push(Contender {
                body,
                eliminated_at: 0,
                left_platform_at: 0,
                pushes: 0,
                place: 0,
                action: ContenderAction::Neutral,
                action_since: 0,
                action_end: 0,
                strike: Strike::Normal,
                held_steps: 0,
                struck: 0,
                knocked_left: 0,
                hit_at: 0,
                hit_by: 0,
                parried_at: 0,
                ledge_since: 0,
                ledge_used: false,
            });
        }
        Self {
            step: 0,
            rng,
            players: contenders,
            over_at: 0,
            arena,
        }
    }

    pub fn player_count(&self) -> usize {
        self.players.len()
    }

    /// The frame of Last Stand (`ArenaId::LastStand`), without a solid: the platform is in
    /// `platform_view`, the floors above it in `upper_floor_view`.
    pub fn arena(&self) -> &'static Arena {
        self.arena.data().arena
    }

    pub fn arena_id(&self) -> LastStandArenaId {
        self.arena
    }

    /// Panics if `slot` is not below the player count.
    pub fn player_view(&self, slot: usize) -> PlayerView {
        self.players[slot].body.view()
    }

    /// Panics if `slot` is not below the player count.
    pub fn contender_view(&self, slot: usize) -> ContenderView {
        let Contender {
            body: _,
            eliminated_at,
            left_platform_at,
            pushes,
            place,
            action,
            action_since,
            action_end: _,
            strike,
            held_steps,
            struck: _,
            knocked_left,
            hit_at,
            hit_by,
            parried_at,
            ledge_since,
            ledge_used: _,
        } = self.players[slot];
        ContenderView {
            eliminated_at,
            left_platform_at,
            pushes,
            place,
            action,
            action_since,
            strike,
            held_steps,
            knocked_left,
            hit_at,
            hit_by,
            parried_at,
            ledge_side: self.players[slot].ledge_side(),
            ledge_since,
        }
    }

    /// The main platform at the end of the last step, and the band announced (criteria 5 and 6).
    /// After the end of the round, the platform stays as it was and nothing is announced.
    pub fn platform_view(&self) -> PlatformView {
        self.floor_view(0)
            .expect("the main platform is there at every stage")
    }

    /// The floor number `1 + index` of the current stage (spec 016), with its announced change,
    /// like `platform_view`; `None` when the stage has no such floor. In the Stairs, these floors
    /// are under the main platform, and some are vertical risers. A floor that is gone at the
    /// announced change has `next_left` == `next_right` == its middle: the two bands cover it whole.
    pub fn upper_floor_view(&self, index: usize) -> Option<PlatformView> {
        self.floor_view(index.checked_add(1)?)
    }

    fn floor_view(&self, number: usize) -> Option<PlatformView> {
        let floors = &self.arena.data().floors;
        let now = *floors[stage_at(self.clock_step())].get(number)?;
        let change = self.announced_change().map(|at| {
            let next = floors[stage_at(at)].get(number);
            let middle = now.min.x + (now.max.x - now.min.x) / 2;
            (at, next.map_or((middle, middle), |r| (r.min.x, r.max.x)))
        });
        Some(platform_view(&now, change))
    }

    /// The outline of all the floors, like `platform_view`: the ends above the void (criterion 14 of
    /// spec 016), with the top and the underside of the floors that end there, the same on both
    /// sides. It is the main platform, but in the Stairs while a step is left.
    fn outline_view(&self) -> PlatformView {
        let ends_at = |step| end_floors(self.arena.data().floors[stage_at(step)]);
        let [left, right] = ends_at(self.clock_step());
        let now = Rect {
            min: left.min,
            max: Vec2 {
                x: right.max.x,
                y: left.max.y,
            },
        };
        let change = self.announced_change().map(|at| {
            let [left, right] = ends_at(at);
            (at, (left.min.x, right.max.x))
        });
        platform_view(&now, change)
    }

    /// Step of the change announced at the end of the last step, if any (criterion 6): none
    /// after the end of the round.
    fn announced_change(&self) -> Option<u32> {
        if self.over_at != 0 {
            return None;
        }
        CHANGE_STEPS
            .iter()
            .copied()
            .find(|&at| self.step < at && at - self.step <= ANNOUNCE_STEPS)
    }

    pub fn round_view(&self) -> RoundView {
        let clock = self.clock_step();
        let in_play = self.players.iter().filter(|c| c.eliminated_at == 0).count();
        RoundView {
            steps_left: u16::try_from(SUDDEN_DEATH_STEP.saturating_sub(clock))
                .expect("4 200 at most"),
            in_play: u8::try_from(in_play).expect("8 players at most"),
            over_at: self.over_at,
            sudden_death: clock >= SUDDEN_DEATH_STEP,
            knockback_permille: knockback_permille(clock),
        }
    }

    /// The step that the clock, the platform and the sudden death read: the current one, or
    /// the last step of the round once it is over (only the step goes on after it).
    fn clock_step(&self) -> u32 {
        if self.over_at == 0 {
            self.step
        } else {
            self.over_at
        }
    }

    /// The players whose box is entirely under the bottom of the frame at the end of this step
    /// are eliminated, all at once (criteria 8 and 9). They take the last free places: those
    /// still in play before them are ranked ahead. Among them, the one who left the platform
    /// last is ahead, then the one with more pushes, then the draw of the game decides, the same
    /// on every machine. The round ends when at most one player is left in play; that one is
    /// first.
    fn eliminate(&mut self, step: u32) {
        let mut fallen = [0usize; MAX_PLAYERS];
        let mut count = 0;
        let mut in_play = 0;
        for (slot, c) in self.players.iter().enumerate() {
            if c.eliminated_at != 0 {
                continue;
            }
            in_play += 1;
            if c.body.body_box().min.y >= ELIMINATION_LINE {
                fallen[count] = slot;
                count += 1;
            }
        }
        if count == 0 {
            return;
        }
        let fallen = &mut fallen[..count];
        // The pushes of this step first (criterion 17): each fallen player hit at most 180 steps
        // ago gives one to each author of that hit, eliminated or not. (H) They count in the tie
        // break of this very step.
        for &slot in fallen.iter() {
            let Contender { hit_at, hit_by, .. } = self.players[slot];
            if hit_at != 0 && step - hit_at <= BONUS_STEPS {
                for (author, c) in self.players.iter_mut().enumerate() {
                    if hit_by & bit(author) != 0 {
                        c.pushes = c.pushes.saturating_add(1);
                    }
                }
            }
        }
        // Best first: left the platform later, then more pushes; the slot only makes the order
        // total before the draw shuffles each group still tied.
        let key = |c: &Contender| {
            (
                core::cmp::Reverse(c.left_platform_at),
                core::cmp::Reverse(c.pushes),
            )
        };
        fallen.sort_unstable_by_key(|&slot| (key(&self.players[slot]), slot));
        let mut start = 0;
        while start < count {
            let tie = key(&self.players[fallen[start]]);
            let end = start
                + fallen[start..]
                    .iter()
                    .take_while(|&&slot| key(&self.players[slot]) == tie)
                    .count();
            shuffle(&mut self.rng, &mut fallen[start..end]);
            start = end;
        }
        let left = in_play - count;
        for (rank, &slot) in fallen.iter().enumerate() {
            let c = &mut self.players[slot];
            c.eliminated_at = step;
            c.place = u8::try_from(left + 1 + rank).expect("8 places at most");
        }
        if left <= 1 {
            self.over_at = step;
            for c in &mut self.players {
                if c.eliminated_at == 0 {
                    c.place = 1;
                }
            }
        }
    }

    /// The strikes of this step, resolved for all at once (criteria 10 to 12, 16 and 17, ADR
    /// 0015 point 9). Every contact is read first, on the state after the moves and the actions;
    /// then the effects. An active strike of a player in play gives a contact to each player in
    /// play whose box overlaps its zone, once per strike.
    ///
    /// A contact on a player in its parry window that faces the attacker is parried (criterion
    /// 16), every one of them when several strikes reach it at the same step: the parrying
    /// player is not touched, its parry ends (neutral from the next step) and it keeps this step
    /// as its last parry; the attacker gets the knockback its target would have got, the other
    /// way, and goes on to the end of its recovery. Any other contact touches: the target gets
    /// the knockback of its attacker and loses its action.
    ///
    /// Either way, the player knocked back loses its control for 18 steps and keeps this step
    /// and the authors of its knockback (its attackers, or the players who parried it) as its
    /// last hit (criterion 17). (H) When several of them knock a player back at the same step,
    /// the one of the greatest slot gives the speed (P: the last one written in slot order
    /// wins), whether it struck or parried; the action is lost only if a strike touched it. Two
    /// players hitting each other are both touched.
    fn resolve_strikes(&mut self, step: u32) {
        // Read: who touches whom, who parries whom, and the knockback each attacker gives.
        let mut touched_by = [0u8; MAX_PLAYERS];
        let mut parried_by = [0u8; MAX_PLAYERS];
        let mut contacts = [0u8; MAX_PLAYERS];
        let mut knockbacks = [Vec2::default(); MAX_PLAYERS];
        let permille = knockback_permille(step);
        for (a, attacker) in self.players.iter().enumerate() {
            if attacker.eliminated_at != 0 || attacker.action != ContenderAction::Active {
                continue;
            }
            let zone = attacker.strike_zone();
            for (t, target) in self.players.iter().enumerate() {
                if t != a
                    && target.eliminated_at == 0
                    && attacker.struck & bit(t) == 0
                    && zone.overlaps(&target.body.body_box())
                {
                    contacts[a] |= bit(t);
                    if target.parries(attacker) {
                        parried_by[a] |= bit(t);
                    } else {
                        touched_by[t] |= bit(a);
                    }
                }
            }
            knockbacks[a] = knockback(
                attacker.strike,
                attacker.body.facing,
                permille,
                charge_permille(attacker.held_steps),
            );
        }
        // Write. A parried contact is the contact of the strike with that target too: it never
        // touches it afterwards.
        let parrying = parried_by.iter().fold(0u8, |all, &by| all | by);
        for (p, c) in self.players.iter_mut().enumerate() {
            c.struck |= contacts[p];
            if parrying & bit(p) != 0 {
                c.parried_at = step;
                // The parry ends: neutral from the next step (convention). (H) A strike from
                // behind that touches it at this step cancels it at this step instead (`knock`
                // below), as any action; the strikes it faces are parried all the same.
                if touched_by[p] == 0 {
                    c.set_neutral(step + 1);
                }
            }
            let by = touched_by[p] | parried_by[p];
            if by == 0 {
                continue;
            }
            // The greatest slot among the authors gives the speed: an attacker its knockback,
            // a player who parried the strike of `p` that knockback the other way.
            let last = usize::try_from(7 - by.leading_zeros()).expect("a slot");
            let velocity = if touched_by[p] & bit(last) != 0 {
                knockbacks[last]
            } else {
                sent_back(knockbacks[p])
            };
            c.knock(velocity, by, step, touched_by[p] != 0);
        }
    }

    /// ADR 0002 order: step, draw, players by increasing slot (the length of the `Vec`, then
    /// each one: its body, then the fields of Last Stand), then the rest of the game.
    pub(crate) fn write_to(&self, sum: &mut Checksum) {
        let LastStand {
            step,
            rng,
            players,
            over_at,
            arena,
        } = self;
        sum.write_u32(*step);
        rng.write_to(sum);
        sum.write_u32(u32::try_from(players.len()).expect("at most 8 players"));
        for c in players {
            c.write_to(sum);
        }
        sum.write_u32(*over_at);
        // Last, and only outside the flat arena: the sums of the flat arena stay byte for byte
        // those of the versions without arenas (spec 016 criterion 1), while two machines on two
        // arenas differ from the first step compared (criterion 3). The destructuring above has
        // no `..`, so that a new field cannot be forgotten here.
        if *arena != LastStandArenaId::Flat {
            sum.write_u8(*arena as u8);
        }
    }
}

#[cfg(test)]
impl LastStand {
    /// Puts the player of `slot` at `pos` (its feet), still, remainders at 0, its contacts
    /// detected against the floors of the last step. The facing is kept. A hanging player
    /// lets go of the ledge.
    pub(crate) fn place(&mut self, slot: usize, pos: Vec2) {
        let floors = self.arena.data().floors[stage_at(self.step)];
        self.players[slot].ledge_since = 0;
        let p = &mut self.players[slot].body;
        (p.pos, p.prev_pos, p.vel) = (pos, pos, Vec2::default());
        (p.rem_x, p.rem_y) = (0, 0);
        detect_surfaces(p, &Obstacles { solids: floors });
    }
}

impl MiniGame for LastStand {
    fn advance(&mut self, inputs: &[StepInput]) {
        assert_eq!(
            inputs.len(),
            self.players.len(),
            "one input per player is required"
        );
        self.step += 1;
        let step = self.step;

        if self.over_at != 0 {
            // After the end of the round, only the step goes on (ADR 0015 point 9).
            for c in &mut self.players {
                c.body.prev_pos = c.body.pos;
            }
            return;
        }

        // The floors of this step, the main platform first: a change due at this step comes
        // before any move.
        let solids = self.arena.data().floors[stage_at(step)];
        let ends = end_floors(solids);
        let shrinks = CHANGE_STEPS.contains(&step);
        let obstacles = Obstacles { solids };
        let mut knocked = [false; MAX_PLAYERS];
        for ((c, input), knocked) in self.players.iter_mut().zip(inputs).zip(&mut knocked) {
            if c.eliminated_at != 0 {
                // Frozen, inputs ignored (criterion 8).
                c.body.prev_pos = c.body.pos;
                continue;
            }
            // Loss of control after a hit (criterion 12): the empty input, and (H) no air
            // control, so that the knockback carries the player in the air.
            *knocked = c.knocked_left > 0;
            // Missed parry (criterion 15, Hugo, 20/12, answer 21 a): immobile for its 18 steps
            // (114 to 131 for a parry pressed at step 100). `act` starts it after the moves, at
            // the step after the window: its first step is read here, and `freeze` stops at once
            // what the kit would still do by itself. The kit gets the empty input: on the
            // ground, the player does not move; in the air, it falls straight, as in the Sabre.
            let missed = match c.action {
                ContenderAction::Parry => step > c.action_end,
                ContenderAction::ParryMissed => step <= c.action_end,
                _ => false,
            };
            if c.action == ContenderAction::Parry && step > c.action_end {
                c.freeze();
            }
            let (kit_input, tuning) = if *knocked {
                (
                    StepInput::default(),
                    KitTuning {
                        air_control: false,
                        ..LAST_STAND_TUNING
                    },
                )
            } else if missed {
                (StepInput::default(), LAST_STAND_TUNING)
            } else {
                // Defense does nothing (criterion 3): the kit never starts a dash. Half speed at
                // the steps of a charge (criterion 14), read here from the state and the input of
                // this step: neither the preparation nor the step of the release.
                let tuning = if c.charges(input.action, step) {
                    CHARGING_TUNING
                } else {
                    LAST_STAND_TUNING
                };
                (
                    StepInput {
                        defense: Button::default(),
                        ..*input
                    },
                    tuning,
                )
            };
            if shrinks {
                c.end_straight_climb();
            }
            // Hanging from the ledge (criterion 18): after its 60 steps, or when the platform
            // shrinks at this step (P), the player lets go and this step is an ordinary one, (H)
            // read by the kit with the contacts of the end of the previous step: a jump pressed
            // now is a wall jump off the flank it touched, else the double jump. Else
            // only Jump acts: it climbs with the first jump of the kit; without it, the body does
            // not move and the kit does not run.
            if c.ledge_since != 0 {
                if shrinks || step - c.ledge_since >= LEDGE_STEPS {
                    c.ledge_since = 0;
                } else if kit_input.jump.pressed {
                    c.climb();
                } else {
                    c.hold_ledge();
                    continue;
                }
            }
            let was_on_platform = c.body.on_ground;
            move_player(&mut c.body, &kit_input, step, &obstacles, tuning);
            // A ground lost is the platform left (criterion 9, the last exit counts). (H) Any other
            // floor (spec 016) counts as the platform here, as it does to recharge the ledge grab
            // below.
            if was_on_platform && !c.body.on_ground {
                c.left_platform_at = step;
            }
            c.knocked_left = c.knocked_left.saturating_sub(1);
            if c.body.on_ground {
                c.ledge_used = false;
            } else if let Some(side) = c.ledge_in_reach(&ends, step) {
                c.grab_ledge(side, &obstacles, step);
            }
        }
        // The actions, once everyone has moved; each one only reads its own player.
        for ((c, input), &knocked) in self.players.iter_mut().zip(inputs).zip(&knocked) {
            if c.eliminated_at == 0 {
                c.act(input, knocked, step);
            }
        }
        self.resolve_strikes(step);
        self.eliminate(step);
    }

    fn step(&self) -> u32 {
        self.step
    }

    fn checksum(&self) -> u64 {
        let mut sum = Checksum::new();
        self.write_to(&mut sum);
        sum.finish()
    }

    /// Empty until the end of the round, then the place of each slot, 1 to N, no tie
    /// (criterion 9).
    fn ranking(&self) -> Vec<u8> {
        if self.over_at == 0 {
            return Vec::new();
        }
        self.players.iter().map(|c| c.place).collect()
    }

    /// False from the end of the step of the elimination, and for everyone, the winner too, from
    /// the end of the round: `advance` reads no input any more (spec 013, choice 1). True for a
    /// player knocked, hanging or in a missed parry, whose inputs will count again. Panics if
    /// `slot` is not below the player count, even after the end.
    fn is_active(&self, slot: usize) -> bool {
        // The slot first: `over_at` alone would hide a wrong one.
        self.players[slot].eliminated_at == 0 && self.over_at == 0
    }

    /// The bot that takes over the player of `slot` (spec 013, choice 4): it survives, then
    /// strikes, never charged, and never parries. Panics if `slot` is not below the player count.
    fn bot_input(&self, slot: usize) -> StepInput {
        bot::input(self, slot)
    }
}

impl Contender {
    /// The actions of a step, once everyone has moved: end of a timed action, new strike
    /// (criteria 10 and 11), charge (criterion 13). `knocked`: the step started in the loss of
    /// control (criterion 12).
    fn act(&mut self, input: &StepInput, knocked: bool, step: u32) {
        let held = self.still_holds(input.action, step);
        if held {
            self.held_steps += 1;
        }
        // The step after the last one of a timed action starts the next one.
        if step > self.action_end {
            match self.action {
                // Action still held: the strike waits, however long (criterion 13). It is active
                // at the step where Action is no longer held. (H) A player hanging from the ledge
                // cannot charge: the strike is lost.
                ContenderAction::Preparation | ContenderAction::Charging
                    if held && self.ledge_since != 0 =>
                {
                    self.set_neutral(step);
                }
                ContenderAction::Preparation if held => {
                    self.action = ContenderAction::Charging;
                    self.action_since = step;
                    self.action_end = 0;
                }
                ContenderAction::Charging if held => {}
                ContenderAction::Preparation | ContenderAction::Charging => {
                    self.begin(ContenderAction::Active, step, ACTIVE_STEPS);
                }
                ContenderAction::Active => {
                    self.begin(ContenderAction::Recovery, step, RECOVERY_STEPS);
                }
                ContenderAction::Recovery | ContenderAction::ParryMissed => self.set_neutral(step),
                // The window closed without parrying: 18 steps without moving (criterion 15).
                ContenderAction::Parry => {
                    self.begin(ContenderAction::ParryMissed, step, PARRY_MISSED_STEPS);
                }
                ContenderAction::Neutral => {}
            }
        }
        if self.action != ContenderAction::Neutral || knocked || self.ledge_since != 0 {
            // Action or parry pressed in another state, during the loss of control or (H) while
            // hanging from the ledge, the step of the grab included: ignored, with no memory
            // (criteria 10, 12, 15 and 18).
            return;
        }
        // Parry (criterion 15): on the press of its button only, never on the button held alone
        // (ADR 0013), in the neutral state, on the ground or in the air, still or moving. Action
        // pressed at the same step: the parry wins (Hugo, 20/12, answer 21 b). The moves stay
        // free in the window, as in the Sabre.
        if input.parry.pressed {
            self.begin(ContenderAction::Parry, step, PARRY_STEPS);
            return;
        }
        // Strike: Action pressed in the neutral state, on the ground or in the air, out of the
        // loss of control. The direction is read at the press; Down only in the air (H: at the
        // end of the move of this step), Down on the ground gives the normal strike.
        if input.action.pressed {
            self.strike = match input.direction.vertical {
                Vertical::Up => Strike::Up,
                Vertical::Down if !self.body.on_ground => Strike::Down,
                Vertical::Down | Vertical::None => Strike::Normal,
            };
            self.held_steps = u32::from(input.action.held);
            self.struck = 0;
            self.begin(ContenderAction::Preparation, step, PREPARATION_STEPS);
        }
    }

    /// Action, read as `action` at `step`, is held without a break since the press of the strike
    /// in preparation or in charge (criterion 13), hanging from the ledge or not. (H) A new press
    /// means that it was let go, even between two steps (ADR 0006 section 2).
    fn still_holds(&self, action: Button, step: u32) -> bool {
        action.held
            && !action.pressed
            && match self.action {
                ContenderAction::Preparation => self.held_steps == step - self.action_since,
                ContenderAction::Charging => true,
                _ => false,
            }
    }

    /// `step` is a step of a charge (criterion 14): the 6 steps of preparation are over and
    /// Action is still held. Read before the moves; `act` says the same after them, unless the
    /// player then hangs from the ledge.
    fn charges(&self, action: Button, step: u32) -> bool {
        step > self.action_end && self.still_holds(action, step)
    }

    /// In its parry window and facing `attacker` (criterion 16: no parry from behind): the
    /// middle of the attacker is on the side the player faces, or (H) at the same x, right
    /// above or under it. The window is read after the actions of the step: a parry pressed at
    /// this step already parries, a window closed at the previous step no longer does.
    fn parries(&self, attacker: &Contender) -> bool {
        let (me, them) = (self.body.pos.x, attacker.body.pos.x);
        self.action == ContenderAction::Parry
            && match self.body.facing {
                Facing::Right => them >= me,
                Facing::Left => them <= me,
            }
    }

    /// At the start of a missed parry (criterion 15), what the kit would still do by itself with
    /// the empty input is stopped, as in the Sabre: the horizontal speed goes to 0 (in the air,
    /// the player falls straight); a jump kept in the buffer and the 8 images of a wall jump are
    /// dropped, since they would jump or keep a speed with no input. The vertical speed is kept:
    /// gravity goes on. (No dash in Last Stand.)
    fn freeze(&mut self) {
        let body = &mut self.body;
        body.vel.x = 0;
        body.buffer_left = 0;
        body.wall_jump_left = 0;
    }

    /// The side of the floors that the player grabs at the end of its move of `step`, if any
    /// (criterion 18): in the air, not rising, the box beside the flank and at most 24 px away,
    /// its top within the zone, both bounds included; no hit received in the last 30 steps, and
    /// (H) no other grab since the last time it stood on the platform or was hit. A box that
    /// passes the flank, under the platform, is never beside it: no grab there (criterion 3).
    /// `ends`: the floors whose outer ends are above the void (`end_floors`), the platform twice in
    /// a flat arena.
    fn ledge_in_reach(&self, ends: &[Rect; 2], step: u32) -> Option<LedgeSide> {
        let banned = self.hit_at != 0 && step - self.hit_at <= LEDGE_BAN_STEPS;
        if self.body.on_ground || self.body.vel.y < 0 || banned || self.ledge_used {
            return None;
        }
        let b = self.body.body_box();
        let [left, right] = ends;
        let in_zone = |floor: &Rect| {
            (floor.min.y - LEDGE_ABOVE..=floor.min.y + LEDGE_UNDER).contains(&b.min.y)
        };
        let reach = 0..=LEDGE_REACH;
        if in_zone(left) && reach.contains(&(left.min.x - b.max.x)) {
            Some(LedgeSide::Left)
        } else if in_zone(right) && reach.contains(&(b.min.x - right.max.x)) {
            Some(LedgeSide::Right)
        } else {
            None
        }
    }

    /// Grabs the ledge on `side` at `step` (criterion 18): the body goes against the flank at
    /// once, (H) at the height where it is, still, facing the platform. (H) What the kit keeps
    /// from before is dropped: a jump in the buffer, a coyote time, the reduced gravity, the 8
    /// images of a wall jump. The double jump is recharged, as by any wall contact of the kit,
    /// whatever the height (the kit only sees a contact along the 16 px of the flank). The kit
    /// has no pose for it: `Fall`; Godot draws the hang from the view. (H) The action in progress
    /// goes on: `act` says what becomes of a strike whose Action is held.
    fn grab_ledge(&mut self, side: LedgeSide, obstacles: &Obstacles, step: u32) {
        let [left, right] = end_floors(obstacles.solids);
        let body = &mut self.body;
        let half = body.body_size().x / 2;
        let (x, facing) = match side {
            LedgeSide::Left => (left.min.x - half, Facing::Right),
            LedgeSide::Right => (right.max.x + half, Facing::Left),
            LedgeSide::None => unreachable!("a grab always has a side"),
        };
        body.place_x(x);
        body.place_y(body.pos.y);
        body.vel = Vec2::default();
        body.facing = facing;
        body.buffer_left = 0;
        body.coyote_left = 0;
        body.apex_left = 0;
        body.wall_jump_left = 0;
        body.double_jump_ready = true;
        if body.pose != Pose::Fall {
            body.pose = Pose::Fall;
            body.pose_since = step;
        }
        detect_surfaces(body, obstacles);
        self.ledge_since = step;
        self.ledge_used = true;
    }

    /// One more step hanging: no move, no gravity. Only the slide cooldown goes on, the one
    /// counter of the kit that may still run (no dash, and no hit in the last 30 steps).
    fn hold_ledge(&mut self) {
        let body = &mut self.body;
        body.prev_pos = body.pos;
        body.slide_cooldown = body.slide_cooldown.saturating_sub(1);
    }

    /// Jump pressed while hanging: the player lets go and climbs with the first jump of the kit
    /// (criterion 18), its double jump still available. An open coyote time makes the kit read
    /// this press as a jump from the ground, before the wall jump that the flank would give.
    ///
    /// (H) With its head under the underside of the platform (top of the box more than 16 px
    /// under its top), a direction held towards it would carry the player under the platform,
    /// against its underside. The images without direction of a wall jump, here with no
    /// horizontal speed, keep it straight up; the kit ends them as soon as the box touches the
    /// flank it faces, after two steps at most. If the platform shrinks before that contact,
    /// `end_straight_climb` ends them.
    fn climb(&mut self) {
        self.ledge_since = 0;
        let body = &mut self.body;
        body.coyote_left = 1;
        if !body.wall_left && !body.wall_right {
            body.wall_jump_left = WALL_JUMP_STEPS;
        }
    }

    /// At the step where the platform shrinks, before the move: a climb still straight up under
    /// the underside (`climb`) has lost the flank whose contact would give the direction back,
    /// so it gets it back at this very step. (H) No field tells such a climb from a real wall
    /// jump, but their speed does: no horizontal speed for the climb; for the wall jump, 600 px/s
    /// kept during all its images, or braked down to 270 px/s, never less, during a charge, until
    /// a collision, which ends it in the kit at the step that stops it. The wall jump goes on.
    fn end_straight_climb(&mut self) {
        if self.body.vel.x == 0 {
            self.body.wall_jump_left = 0;
        }
    }

    /// The side from which the player hangs: it faces the platform from the grab to the end of
    /// the hang.
    fn ledge_side(&self) -> LedgeSide {
        match (self.ledge_since, self.body.facing) {
            (0, _) => LedgeSide::None,
            (_, Facing::Right) => LedgeSide::Left,
            (_, Facing::Left) => LedgeSide::Right,
        }
    }

    /// Starts `action` at `step`, for `steps` steps.
    fn begin(&mut self, action: ContenderAction, step: u32, steps: u32) {
        self.action = action;
        self.action_since = step;
        self.action_end = step + steps - 1;
    }

    /// Back to the neutral state at `step`.
    fn set_neutral(&mut self, step: u32) {
        self.action = ContenderAction::Neutral;
        self.action_since = step;
        self.action_end = 0;
    }

    /// Zone of the strike (criteria 10 and 11): 90 px from the middle of the body towards the
    /// facing; the height of the box for the normal strike, the 48 px just above the head for
    /// the strike up, the 48 px just under the feet for the strike down. Half-open, like every
    /// `Rect`.
    fn strike_zone(&self) -> Rect {
        let b = self.body.body_box();
        let x = self.body.pos.x;
        let (x0, x1) = match self.body.facing {
            Facing::Right => (x, x + STRIKE_REACH),
            Facing::Left => (x - STRIKE_REACH, x),
        };
        let (y0, y1) = match self.strike {
            Strike::Normal => (b.min.y, b.max.y),
            Strike::Up => (b.min.y - BAND, b.min.y),
            Strike::Down => (b.max.y, b.max.y + BAND),
        };
        Rect {
            min: Vec2 { x: x0, y: y0 },
            max: Vec2 { x: x1, y: y1 },
        }
    }

    /// Knocked back at `step` by the players of `by` (criteria 12, 16 and 17): the speed is
    /// replaced by `velocity`, 18 steps of loss of control follow. `touched`: a strike touched
    /// the player, whose action is cancelled; otherwise its strike was parried, and it goes on
    /// to the end of its recovery (criterion 16; H: the 18 steps of loss of control apply to
    /// it too, without them the knockback sent back would be braked at once by the kit). (H) A jump kept
    /// in the buffer and the 8 images of a wall jump are dropped, like the frozen fighter of the
    /// Sabre: the first would jump without an input, the second would keep the old speed and
    /// facing. (H) A knockback upwards lifts a target standing on the platform off it at this
    /// step: its ground contact is dropped and the platform counts as left at this step
    /// (criterion 9). Otherwise the kit would read the contact of this step at the next one and
    /// brake the knockback by 180 px/s on the ground before the body leaves it. A player hanging
    /// from the ledge lets go (P, criterion 18), and (H) may grab it again once the 30 steps of
    /// the ban are over; a strike sent back by a parry counts as a hit received there too.
    fn knock(&mut self, velocity: Vec2, by: u8, step: u32, touched: bool) {
        self.body.vel = velocity;
        self.body.buffer_left = 0;
        self.body.wall_jump_left = 0;
        if self.body.on_ground && velocity.y < 0 {
            self.body.on_ground = false;
            self.left_platform_at = step;
        }
        if touched && self.action != ContenderAction::Neutral {
            self.set_neutral(step);
        }
        self.ledge_since = 0;
        self.ledge_used = false;
        self.knocked_left = KNOCKED_STEPS;
        self.hit_at = step;
        self.hit_by = by;
    }

    fn write_to(&self, sum: &mut Checksum) {
        let Contender {
            body,
            eliminated_at,
            left_platform_at,
            pushes,
            place,
            action,
            action_since,
            action_end,
            strike,
            held_steps,
            struck,
            knocked_left,
            hit_at,
            hit_by,
            parried_at,
            ledge_since,
            ledge_used,
        } = self;
        body.write_to(sum);
        sum.write_u32(*eliminated_at);
        sum.write_u32(*left_platform_at);
        sum.write_u8(*pushes);
        sum.write_u8(*place);
        sum.write_u8(*action as u8);
        sum.write_u32(*action_since);
        sum.write_u32(*action_end);
        sum.write_u8(*strike as u8);
        sum.write_u32(*held_steps);
        sum.write_u8(*struck);
        sum.write_u8(*knocked_left);
        sum.write_u32(*hit_at);
        sum.write_u8(*hit_by);
        sum.write_u32(*parried_at);
        sum.write_u32(*ledge_since);
        sum.write_bool(*ledge_used);
    }
}

/// Bit of `slot` in a set of slots.
fn bit(slot: usize) -> u8 {
    1 << slot
}

/// Multiplier of the knockback of a strike whose Action was held `held_steps` steps (criterion
/// 13), in thousandths: 1 000 up to 6 steps, then 1 000 + 800 × (steps held − 6) / 30, rounded
/// down, 1 800 from 36 steps on.
fn charge_permille(held_steps: u32) -> u32 {
    let charged = held_steps
        .saturating_sub(PREPARATION_STEPS)
        .min(CHARGE_STEPS);
    UNCHARGED_PERMILLE + CHARGE_BONUS_PERMILLE * charged / CHARGE_STEPS
}

/// Knockback of `strike` given by an attacker facing `facing` (criterion 12), multiplied by
/// the sudden death and the charge (criteria 7 and 13), in units per second, y downwards:
/// normal 900 outwards and 300 up, up 200 outwards and 1 000 up, down 800 down, in px/s.
/// "Outwards" is where the attacker faces.
pub(crate) fn knockback(
    strike: Strike,
    facing: Facing,
    sudden_permille: u32,
    charge_permille: u32,
) -> Vec2 {
    let (out, vertical) = match strike {
        Strike::Normal => (NORMAL_OUT, -NORMAL_UP),
        Strike::Up => (UP_OUT, -UP_UP),
        Strike::Down => (0, DOWN_DOWN),
    };
    let scale = |v: i32| scaled(v, sudden_permille, charge_permille);
    let x = scale(out);
    Vec2 {
        x: match facing {
            Facing::Right => x,
            Facing::Left => -x,
        },
        y: scale(vertical),
    }
}

/// The knockback `v` that a target would have got, sent back to its attacker by a parry
/// (criterion 16): the other way, towards the back of the attacker; the vertical component,
/// up or down whatever the facing, is kept (H). The sudden death and the charge are in `v`.
fn sent_back(v: Vec2) -> Vec2 {
    Vec2 { x: -v.x, y: v.y }
}

/// `v` × `a` / 1 000 × `b` / 1 000, rounded to the nearest unit, the halves away from 0
/// (criteria 7 and 13): the result is the same to the left and to the right. Capped by
/// `KNOCKBACK_GUARD`. The product goes through a 64-bit integer, saturated: a real knockback
/// stays far under 2^63, and a saturated product is above the guard anyway.
fn scaled(v: i32, a: u32, b: u32) -> i32 {
    let product = u64::from(v.unsigned_abs())
        .saturating_mul(u64::from(a))
        .saturating_mul(u64::from(b));
    let magnitude = (product.saturating_add(500_000) / 1_000_000).min(KNOCKBACK_GUARD);
    let magnitude = i32::try_from(magnitude).expect("capped at 2^29");
    if v < 0 { -magnitude } else { magnitude }
}

/// Multiplier of the knockbacks at `step`, in thousandths (criterion 7): 1 000 before step
/// 4 200, then 1 500, + 250 every 300 steps: 1 750 at step 4 500, 2 000 at step 4 800, up to
/// 10 000 (× 10) from step 14 400 on (P, Tom, 21/12). Computed from the step, with no field in
/// the state. The hits multiply it with the one of the charge.
pub(crate) fn knockback_permille(step: u32) -> u32 {
    match step.checked_sub(SUDDEN_DEATH_STEP) {
        None => PLAIN_PERMILLE,
        Some(since) => {
            // The raises are counted before the multiplication: no overflow, whatever the step.
            let raises = (since / SUDDEN_DEATH_RAISE_STEPS).min(
                (SUDDEN_DEATH_MAX_PERMILLE - SUDDEN_DEATH_PERMILLE) / SUDDEN_DEATH_RAISE_PERMILLE,
            );
            SUDDEN_DEATH_PERMILLE + SUDDEN_DEATH_RAISE_PERMILLE * raises
        }
    }
}

/// The view of the floor `now`: `change`, when one is announced, is its step and the ends left then.
fn platform_view(now: &Rect, change: Option<(u32, (i32, i32))>) -> PlatformView {
    let (change_at, (next_left, next_right)) = change.unwrap_or((0, (now.min.x, now.max.x)));
    PlatformView {
        prev_left: now.min.x,
        prev_right: now.max.x,
        left: now.min.x,
        right: now.max.x,
        top: now.min.y,
        bottom: now.max.y,
        next_left,
        next_right,
        change_at,
    }
}

/// The floors that go the furthest to the left and to the right: their outer ends are the two that
/// one grabs (spec 016, choice 4). The main platform for both, but in the Stairs while a step is
/// left.
fn end_floors(floors: &[Rect]) -> [Rect; 2] {
    let mut ends = [floors[0]; 2];
    for floor in &floors[1..] {
        if floor.min.x < ends[0].min.x {
            ends[0] = *floor;
        }
        if floor.max.x > ends[1].max.x {
            ends[1] = *floor;
        }
    }
    ends
}

/// Top of the floor on which a player starts at `x` in `arena`: the highest of its starting floors
/// under the body (P, spec 016 choice 14).
fn start_top(arena: LastStandArenaId, x: i32) -> i32 {
    let data = arena.data();
    data.floors[0][..data.start_floors]
        .iter()
        .filter(|floor| x - BODY_WIDTH / 2 < floor.max.x && floor.min.x < x + BODY_WIDTH / 2)
        .map(|floor| floor.min.y)
        .min()
        .expect("a floor under each start")
}

/// Stage of the shrinking simulated at `step`: 0 at the start, one more at each change.
fn stage_at(step: u32) -> usize {
    CHANGE_STEPS.iter().filter(|&&at| at <= step).count()
}

/// The flat platform simulated at `step` (criteria 4 and 5), whose ends are those of the floors in
/// every arena (spec 016 criterion 11): 1 400 px wide at the start, centred in
/// the frame, 105 px less on each side at each of steps 600 to 2 400, 300 px from step 3 000.
fn platform_at(step: u32) -> Rect {
    let changes = stage_at(step);
    let half = if changes == CHANGE_STEPS.len() {
        MIN_WIDTH / 2
    } else {
        START_WIDTH / 2 - SHRINK_PER_SIDE * i32::try_from(changes).expect("4 at most")
    };
    Rect {
        min: Vec2 {
            x: MIDDLE_X - half,
            y: PLATFORM_TOP,
        },
        max: Vec2 {
            x: MIDDLE_X + half,
            y: PLATFORM_TOP + THICKNESS,
        },
    }
}

/// Fisher-Yates from the right, with exactly one draw per position but the first: the order of
/// `items` drawn with the draw of the game.
fn shuffle(rng: &mut Rng, items: &mut [usize]) {
    for i in (1..items.len()).rev() {
        let bound = u32::try_from(i + 1).expect("8 items at most");
        let j = rng.below(bound) as usize;
        items.swap(i, j);
    }
}

#[cfg(test)]
mod tests;

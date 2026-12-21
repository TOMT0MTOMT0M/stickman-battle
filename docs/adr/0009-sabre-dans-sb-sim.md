# 0009 — Le Sabre dans `sb_sim` : état, vues et réglage du kit

- Statut : Proposé (écrit en autonomie le 18 décembre 2026, à valider par Tom)
- Date : 2026-12-18
- Décideurs : Tom (tech lead), Hugo pour les règles marquées (H) dans la spec 003

## Contexte

Le jalon 3 demande le premier mini-jeu à règles : le Duel au sabre (fiche du prototype, pages 4 à 6). L'ADR 0006 fixe le contrat `MiniGame`, `StepInput` et `PlayerView`, et demande l'accord de Tom pour les changer. Le Sabre réutilise le kit de mouvement avec une valeur ajustée (recharge du dash de 1 s au lieu de 1,5 s) et une touche détournée (Défense sans direction horizontale pare au lieu de dasher). `sim-dev` et `godot-dev` doivent pouvoir avancer en parallèle : il faut fixer ce que le Sabre expose avant le code.

## Décision

1. **Module** `crates/sb_sim/src/games/sabre.rs` (dossier `games/`, comme le prévoit le skill `new-minigame`). Le bac à sable ne bouge pas de place.
2. **Ni `StepInput`, ni `PlayerView`, ni `Pose`, ni le trait `MiniGame` ne changent.** Tout ce qui est propre au Sabre passe par deux vues à côté de `PlayerView` :

```rust
pub struct Sabre { /* privé : step, rng, deux combattants, manche, chronos */ }

impl Sabre {
    pub const PLAYERS: usize = 2;
    pub fn new(players: usize, seed: u64) -> Self;   // panics unless players == 2
    pub fn arena(&self) -> &'static Arena;            // ArenaId::Sabre = 2
    pub fn player_view(&self, slot: usize) -> PlayerView;
    pub fn fighter_view(&self, slot: usize) -> FighterView;
    pub fn match_view(&self) -> MatchView;
}

#[repr(u8)] pub enum Guard { High = 0, Low = 1 }
#[repr(u8)] pub enum FighterAction {
    Neutral = 0, Preparation = 1, Active = 2, Recovery = 3,
    Parry = 4, ParryMissed = 5, Disarmed = 6,
}
#[repr(u8)] pub enum MatchPhase { Fighting = 0, HitStop = 1, Neutral = 2, Over = 3 }

pub struct FighterView {
    pub guard: Guard,
    pub action: FighterAction,
    pub action_since: u32,   // step at which the action started (restarts on a feint)
    pub attack_level: Guard, // level of the current attack, meaningful from Preparation to Recovery
    pub touches_left: u8,    // 3 at the start of a round
    pub rounds_won: u8,
    pub hit_at: u32,         // step of the last touch received, 0 = never
    pub blocked_at: u32,     // step of the last block made, 0 = never
    pub parried_at: u32,     // step of the last successful parry made, 0 = never
    pub clashed_at: u32,     // step of the last clash, 0 = never
    pub dash_rest_left: u8,  // steps left of the rest after a dash, 0 = none; runs beside `action`
    pub dash_cooldown_max: u8, // 60 in the Sabre: Godot fills the dash bar with it
}

pub struct MatchView {
    pub phase: MatchPhase,
    pub phase_since: u32,
    pub round: u8,              // 1 for the first round
    pub round_steps_left: u16,  // 2 700 at the start of a round
    pub sudden_death: bool,
    pub last_round_winner: u8,  // slot, 255 = none yet or drawn round
}
```

   Les signaux ponctuels restent des **numéros de pas** (ADR 0006) : une resimulation retombe sur le même numéro. Les numéros d'énumération ne changent plus une fois écrits.
3. **Réglage du kit par jeu** : `movement::step` reçoit un `KitTuning` (pour l'instant un seul champ, la recharge du dash en pas). Le bac à sable passe la valeur des fiches (90) : ses sommes ne bougent pas, `SIM_VERSION` reste à 2, et les replays figés le prouvent. Le Sabre passe 60. Aucune constante du kit ne change.
4. **Entrées filtrées avant le kit** : en phase de combat, le Sabre retire Défense de l'entrée donnée au kit quand aucune direction horizontale n'est tenue (c'est une parade), et donne l'entrée vide au kit pendant le temps mort du dash et le désarmement. Le temps mort est un compteur à part (`dash_rest_left`), car il peut courir pendant une attaque. Le kit ne sait rien du Sabre.
5. **Ordre d'un pas** : `step += 1` ; si la phase n'est pas `Fighting`, le kit ne tourne pas, seul le chrono de la phase avance et chaque joueur reçoit `prev_pos = pos` (rien à interpoler, ADR 0006) ; sinon, pour chaque combattant dans l'ordre des emplacements, entrées filtrées puis kit (ordre de l'ADR 0002) ; puis, une fois les deux déplacés, les actions du Sabre (garde, attaque, parade), la résolution des coups pour les deux en même temps, puis le chrono de la manche. La résolution lit les positions d'après le déplacement et ne dépend pas de l'ordre des emplacements. Un replacement (après une touche, entre deux manches) repart d'un `PlayerState` neuf à la place de départ de l'emplacement, avec `prev_pos = pos`. Un recul imposé (bloc, choc) passe par les collisions, remet à 0 le reste de l'axe déplacé et relit les contacts (ADR 0002).
6. **Somme de contrôle** : mêmes règles que l'ADR 0002 (tout l'état, déstructuré sans `..`). État de 4 Ko au plus, vérifié par un test.
7. **Arène** : `ArenaId::Sabre = 2`. `Arena` ne change pas ; son `spawn` unique vaut le milieu du sol, et les deux places de départ sont des constantes du module du Sabre.
8. **Replays** (ADR 0008) : numéro de jeu 1, options vides (longueur 0), 2 joueurs exactement, avec une erreur de contenu nouvelle pour un nombre de joueurs qui n'est pas celui du jeu. La version du format ne change pas.
9. **`SIM_VERSION`** : elle reste à 2 tant que le Sabre n'a pas de replay figé (spec 003, tâches 1b à 4) : c'est une exception écrite à la règle de l'ADR 0002, qui ne vaut que pour un jeu en cours d'écriture. Dès le replay figé (tâche 5), toute règle du Sabre qui change une somme monte la version et suit la procédure de l'ADR 0002, avec `sabre.sbr` dans la liste.
10. **Classement** : `ranking()` est vide jusqu'à la fin du match, puis `[1, 2]` ou `[2, 1]`.

## Alternatives écartées

- **Ajouter les poses du Sabre à `Pose` et ses champs à `PlayerView`** : on perd une seule vue à lire. Écartée, car `PlayerView` grossirait à chaque jeu, et les changer demande l'accord de Tom (ADR 0006).
- **Recopier le kit dans le Sabre pour changer la recharge** : on perd l'indépendance des deux. Écartée, car toute correction du kit serait à faire deux fois.
- **Rabaisser la recharge après coup dans le Sabre, sans paramètre** : on perd zéro ligne touchée dans le kit. Écartée, car le Sabre écrirait dans un champ dont le kit est propriétaire.
- **Un trait `MiniGame` qui expose les vues** : on perd un pont générique. Écartée, car chaque jeu a ses propres vues ; le pont connaît déjà la liste des jeux (`sb_replay::Game`).

## Conséquences

- Facile : `godot-dev` dessine le Sabre à partir de trois vues fixées dès la première tâche, pendant que `sim-dev` écrit les règles. Le prochain jeu ajoute ses vues sans toucher aux autres.
- Difficile : la signature de `movement::step` change (un paramètre), donc tous ses appels et tests. Le pont doit distinguer les jeux pour lire leurs vues.
- Risque accepté : les règles que la fiche ne tranche pas sont codées au plus simple et marquées (H) (spec 003, « Questions pour Hugo »). Les changer modifiera les sommes du Sabre : il faudra monter `SIM_VERSION` et réenregistrer tous les fichiers figés, ceux du bac à sable compris (leurs sommes ne bougent pas, mais ils portent la version). Une version par jeu éviterait ce coût ; c'est une question posée à Tom dans la spec 003.

## Note du 19 décembre 2026 (spec 005, tâche 3)

- Point 2 : `FighterAction::Disarmed` devient `FighterAction::Stunned`, même numéro (6). L'attaquant paré est étourdi 30 pas (spec 005, critère 8) ; les vues ne changent pas autrement.
- Point 4 : la parade a son propre bouton (`parry`, ADR 0013) et s'ouvre sur son appui seulement. Le Sabre ne retire plus Défense de l'entrée du kit quand aucune direction n'est tenue : Défense est toujours le dash du kit. Il la retire au pas où une parade s'ouvre (la parade l'emporte, spec 005 critère 13) et pendant l'étourdissement, où le kit reçoit le reste de l'entrée (l'étourdi se déplace et saute). Le temps mort du dash donne toujours l'entrée vide.
- Point 5 : l'ouverture d'une parade est décidée avant le kit, d'après l'état neutre que le pas atteindra ; elle prend effet avec les autres actions du Sabre, après les deux déplacements. L'ordre du pas ne change pas.
- Point 9 : `SIM_VERSION` passe à 3 (procédure de l'ADR 0002).

## Note du 19 décembre 2026 (spec 005, tâche 4)

- Point 2 : une seule garde, plus de bloc automatique (spec 005, critères 4 et 4 bis). L'énumération `Guard` disparaît, ainsi que les champs `guard`, `attack_level` et `blocked_at` de `FighterView` (et de l'état). Les numéros de `FighterAction` et de `MatchPhase` ne changent pas. La zone de coup est la moitié haute de la boîte, celle de l'ancienne garde haute (choix (P) de la spec 005, question 1 pour Hugo).
- Point 5 : les actions du Sabre ne lisent plus la direction verticale (ni garde, ni niveau, ni feinte) ; le kit, lui, la lit toujours. L'ordre de résolution devient « parade, choc, touche » ; deux coups vivants dont l'un donne un contact font toujours un choc. Le seul recul imposé qui reste est celui du choc.
- Point 9 : `SIM_VERSION` reste à 3 (spec 005, critère 19) ; la partie longue figée (`FROZEN_SABRE_RUN`) et `sabre.sbr` sont réenregistrés.

## Note du 19 décembre 2026 (spec 005, tâche 5)

- Point 2 : `FighterView` gagne `invincible_left: u8`, les pas de combat d'invincibilité à venir après une touche reçue, 0 = aucun (spec 005, critère 16). Il vaut 30 à la fin du pas d'une touche qui ne finit pas la manche, ne bouge pas pendant l'arrêt sur image et baisse de 1 à la fin de chaque pas de combat : pour une touche au pas 100, le joueur touché est invincible aux pas 105 à 134. Godot fait clignoter le joueur tant qu'il ne vaut pas 0 (critère 17). L'état du combattant gagne le même champ, écrit en dernier dans la somme de contrôle du combattant. `MatchPhase::Neutral` reste, pour le début du match et de chaque manche.
- Point 5 : après une touche qui ne finit pas la manche, plus de replacement ni de neutre de 24 pas : à la fin de l'arrêt sur image, le combat reprend aussitôt, corps gardés tels quels (positions, vitesses, sens, recharges, temps mort du dash). Un coup sur un invincible ne donne aucun contact (ni touche, ni parade, ni recul) ; son attaque continue jusqu'à sa récupération. Ordre d'un pas de combat : après la résolution des coups, l'invincibilité de chacun baisse de 1, puis le chrono, puis l'invincibilité des joueurs touchés à ce pas (elle a besoin du chrono pour savoir si la manche finit). Une manche comptée (nouvelle manche ou fin du match) efface toute invincibilité.
- Point 9 : `SIM_VERSION` reste à 3 (spec 005, critère 19) ; la partie longue figée (`FROZEN_SABRE_RUN`, nouvelle graine de tirage 2050) et `sabre.sbr` sont réenregistrés ; les fichiers du bac à sable et `sabre-sim2.sbr` ne changent pas.

## Note du 20 décembre 2026 (spec 009, tâche 1)

Réponses de Hugo 89, 90, 86 et 101. Cette note corrige celle de la spec 005, tâche 3 (point 4) : l'étourdi ne se déplace plus et ne saute plus.

- Point 2 : attaquer remet `invincible_left` à 0, au pas où l'attaque part (appui d'Action accepté, entrée en `Preparation`), avant la résolution des coups : un coup qui porte à ce pas touche déjà (réponse 90). Se déplacer et parer ne le changent pas. Les vues ne gagnent aucun champ.
- Point 4 : pendant l'étourdissement et pendant la glissade du choc, le kit reçoit l'entrée vide, comme pendant le temps mort du dash. À la parade et au choc, le Sabre arrête ce que le kit ferait encore seul : vitesse horizontale à 0, dash en cours arrêté net, saut gardé en mémoire et saut mural en cours annulés ; la vitesse verticale est gardée (en l'air, l'étourdi tombe tout droit, choix provisoire de la spec 009, question 3).
- Point 5 : la glissade du choc remplace le recul d'un coup. Elle arrive dans l'ordre du pas de chaque combattant après le kit et le temps mort du dash, et avant le retour à la place de départ hors des limites : 15 px au plus par pas de combat, dans le sens opposé au regard du moment du choc, imposés par les collisions (ADR 0002) ; un mur l'arrête pour de bon. 10 pas de 15 px, soit 150 px (choix provisoire de la spec 009, critère 4).
- Point 6 : l'état du combattant gagne `recoil_left: i32`, les unités de glissade qui restent, signées (négatives vers la gauche), 0 = aucune ; écrit en dernier dans la somme de contrôle de chaque combattant. Il revient à 0 au retour à l'état neutre, au replacement et au retour hors des limites.
- Point 9 : `SIM_VERSION` passe à 4 (procédure de l'ADR 0002) ; replay de référence, parties longues figées (nouvelle graine de tirage 2020 pour celle du Sabre) et replays figés de `sb_replay` réenregistrés ; `sabre-sim2.sbr` ne change pas.

## Note du 21 décembre 2026 (spec 009, tâche 6)

Réponse de Hugo du 20 décembre (2e série, n° 7) : on est immobile pendant une parade ratée, comme à Last Stand.

- Point 4 : pendant les 18 pas d'une parade ratée, le kit reçoit l'entrée vide, comme pendant l'étourdissement. Au premier de ces pas, avant le kit, le Sabre arrête ce que le kit ferait encore seul, comme à la parade reçue : vitesse horizontale à 0, dash en cours arrêté net (sans temps mort après lui), saut gardé en mémoire et saut mural en cours annulés ; la vitesse verticale est gardée (en l'air, le joueur tombe tout droit, choix provisoire de la spec 009, question 6). La fenêtre de parade elle-même garde le déplacement libre, dash compris.
- Point 5 : la parade ratée commence toujours dans les actions du Sabre, après les déplacements ; son premier pas est lu avant le kit (fenêtre finie avant ce pas). L'ordre du pas ne change pas.
- Point 9 : `SIM_VERSION` passe à 6 (procédure de l'ADR 0002) ; replay de référence (en-tête seulement, le bac à sable ne change pas), partie longue figée du Sabre (nouvelle graine de tirage 2003) et replays figés de `sb_replay` réenregistrés ; `FROZEN_LONG_RUN` et `sabre-sim2.sbr` ne changent pas.

## Note du 21 décembre 2026 (spec 009, tâche 2)

Réponses de Hugo du 20 décembre (2e série, n° 1 et 2) : après 30 s sans touche, les murs avancent à vitesse constante pendant 10 s jusqu'à 400 px de large ; une touche les arrête, le compte des 30 s repart, et des murs arrêtés repartent après 30 s sans nouvelle touche. Réponse de Hugo du 21 décembre (question 8) : la reprise se fait après 10 s (600 pas de combat) sans touche ; les 30 s ne valent que pour le premier départ des murs dans la manche ; les 400 px se mesurent entre les faces des murs. `SIM_VERSION` 8.

- Point 2 : nouvelle vue `WallsView` (`Sabre::walls_view()`), lue par Godot à chaque pas comme `PlatformView` au Roi de la plateforme (ADR 0015) : faces intérieures des deux murs à la fin du pas précédent (`prev_left`, `prev_right`, pour l'interpolation) et à la fin du pas (`left`, `right`), en unités, plus `quiet_steps` (pas de combat sans touche, 1 800 au plus) et `advance_steps` (pas d'avance de la manche, 0 à 600). `Sabre::solids()` donne les solides du dernier pas (mur de gauche, mur de droite, plafond, sol), chaque mur allant du bord de l'arène à sa face. `sb_godot` dessine ces solides, faces interpolées avec l'alpha du dessin ; Godot les relit à chaque image. Aucune règle côté Godot.
- Point 5 : dans un pas de combat, les combattants se déplacent contre les murs du pas précédent ; puis les murs avancent d'un pas si 1 800 pas de combat sans touche viennent de passer (600 si une touche a déjà eu lieu dans la manche), et chaque combattant dont la boîte chevauche un mur en est sorti vers le centre, à travers les solides (poussée, choix provisoire de la spec 009, question 5 bis) ; puis les actions du Sabre et la suite, comme avant. À la toute fin du pas, le compte des pas sans touche augmente de 1, ou revient à 0 après une touche à ce pas. Une nouvelle manche remet les murs à leur place de départ et le compte à 0.
- Point 6 : l'état du Sabre gagne `quiet_steps: u16`, `wall_steps: u16`, `walls_moved_at: u32` (pas de la dernière avance, 0 = jamais) et `touched_in_round: bool` (une touche a eu lieu dans la manche : seuil de 600 pas au lieu de 1 800), écrits dans cet ordre après `last_round_winner`. La place des murs se calcule à partir de `wall_steps` (440 px × `wall_steps` / 600, arrondi vers le bas en unités) : pas de dérive, et exactement 400 px de large au bout, jamais moins.
- Point 7 : `Arena` ne change pas ; ses solides restent ceux du départ. Les murs du moment ne se lisent que dans `Sabre::solids()` et `WallsView`.
- Point 9 : `SIM_VERSION` passe à 7 (procédure de l'ADR 0002) ; replay de référence (en-tête seulement), partie longue figée du Sabre (nouvelle graine de tirage 2029, qui traverse aussi l'avance des murs) et replays figés de `sb_replay` réenregistrés ; `FROZEN_LONG_RUN` et `sabre-sim2.sbr` ne changent pas.

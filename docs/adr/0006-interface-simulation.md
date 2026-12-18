# 0006 — Interface de la simulation

- Statut : Accepté (Tom, 2026-12-17)
- Date : 2026-12-17
- Décideurs : Tom (tech lead)

## Contexte

Les tâches 3 à 12 de la spec 001 dépendent toutes de ce que `sb_sim` reçoit et expose. `sim-dev` et `godot-dev` doivent pouvoir avancer en parallèle après la tâche 2. L'ADR 0002 fixe déjà les unités, les restes, le tirage, l'ordre de la somme de contrôle et le plafond de 4 Ko ; cet ADR fixe les types et les signatures.

Vocabulaire, ici : **px** = pixel de simulation (stickman de 96 px), **unité** = 1/256 px, comme dans l'ADR 0002.

## Décision

L'état complet reste privé à `sb_sim`. Godot ne lit qu'une copie réduite, `PlayerView`. Les signaux ponctuels sont des **numéros de pas** gardés dans l'état, pas des booléens ni une file d'événements.

### 1. Contrat des mini-jeux (`lib.rs`)

```rust
pub const MAX_PLAYERS: usize = 8;
/// Version of the simulation rules (ADR 0002), added at task 12.
pub const SIM_VERSION: u32 = 2;

pub trait MiniGame: Clone {
    /// One simulation step. `inputs[slot]` ; panics if the length is not the player count.
    fn advance(&mut self, inputs: &[StepInput]);
    /// Number of steps already simulated. 0 before the first one.
    fn step(&self) -> u32;
    fn checksum(&self) -> u64;
    /// `ranking()[slot]` = place, 1 is first, ties share a place. Empty until the game is over.
    fn ranking(&self) -> Vec<u8>;
}
```

Création, hors du trait : `new(players: usize, seed: u64, …options du jeu)`. Seul du code qui connaît déjà le jeu le crée ; le rollback et les tests ne font qu'avancer, cloner et comparer. Chaque jeu vérifie son nombre de joueurs et panique s'il est faux.

Le jeu du jalon 1 est le bac à sable (`sandbox.rs`), de **1** à 8 joueurs :

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sandbox {
    step: u32,
    rng: Rng,
    players: Vec<PlayerState>,
    arena: ArenaId,
}

impl Sandbox {
    pub fn new(players: usize, seed: u64, arena: ArenaId) -> Self;
    pub fn player_count(&self) -> usize;
    pub fn arena(&self) -> &'static Arena;
    pub fn view(&self, slot: usize) -> PlayerView;
}
impl MiniGame for Sandbox { /* ranking() renvoie toujours un Vec vide */ }
```

`advance` commence par `step += 1` : le n-ième pas porte le numéro n, comme dans la convention de la spec. `Rng` (`rng.rs`, mêmes `derive` que `Sandbox`, comme `PlayerState`) contient un `u64` privé, avec `pub fn from_seed(seed: u64) -> Self`.

### 2. Entrées d'un pas (`input.rs`)

```rust
#[repr(u8)] #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Horizontal { #[default] None = 0, Left = 1, Right = 2 }

#[repr(u8)] #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Vertical { #[default] None = 0, Up = 1, Down = 2 }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Direction { pub horizontal: Horizontal, pub vertical: Vertical }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Button {
    /// At least one press since the previous step.
    pub pressed: bool,
    /// Down when the step reads the inputs.
    pub held: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StepInput {
    pub direction: Direction,
    pub jump: Button,
    pub action: Button,
    pub defense: Button,
}
```

8 octets. `StepInput::default()` = rien n'est touché.

| Depuis le pas précédent | `pressed` | `held` |
|---|---|---|
| Rien, ou touche relâchée | non | non |
| Touche gardée enfoncée | non | oui |
| Nouvel appui, toujours enfoncée | oui | oui |
| Appui puis relâchement | oui | non |
| Relâchement puis nouvel appui | oui | oui |

- Un saut, un dash ou une action part sur `pressed`. La gravité au sommet et l'accroche au plafond lisent `held`. `pressed` implique que la touche avait été lâchée : la gravité au sommet s'arrête donc aussi dans la dernière ligne du tableau.
- `sb_godot` accumule `pressed` entre deux pas et le remet à faux une fois le pas simulé. Si plusieurs pas sont rattrapés dans une image, seul le premier reçoit `pressed`, tous reçoivent `held`. Perte du focus ou manette débranchée : tout repasse à faux, appui en attente compris.
- Une direction pressée puis relâchée entre deux pas est gardée de la même façon : `direction` la contient pour le pas suivant, puis l'état réel des touches reprend. La dernière pressée gagne toujours.

**Format compact**, pour le replay de référence, les fantômes et le réseau. Fixé ici, écrit à la tâche 12 (`input.rs`, tests dans `crates/sb_sim/tests/compact_input.rs`) :

```rust
impl StepInput {
    pub fn to_bits(self) -> u16;
    pub fn from_bits(bits: u16) -> Option<Self>; // None si un axe vaut 3 ou si un bit 10 à 15 est à 1
}
```

Bits 0-1 : horizontal ; 2-3 : vertical ; 4 : `jump.pressed` ; 5 : `jump.held` ; 6-7 : `action` ; 8-9 : `defense`, dans le même ordre.

**GGRS 0.13.0** (lu dans sa doc le 17/12) : `Config::Input` demande `Copy + Clone + PartialEq + Default + Serialize + DeserializeOwned`, plus `Send + Sync` avec la feature `sync-send`. `Default` y représente un joueur sans entrée, y compris déconnecté. `StepInput` remplit tout sauf `serde`. Au jalon 2, `sb_net` enveloppera le `u16` dans son propre type sérialisable : `sb_sim` reste sans dépendance. `sb_net` écrira aussi son `InputPredictor`, qui répète la dernière entrée avec `pressed` à faux. Le `PredictRepeatLast` fourni inventerait un appui à chaque pas prédit.

### 3. État complet et état exposé (`player.rs`)

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Vec2 { pub x: i32, pub y: i32 }        // geom.rs

/// min included, max excluded. y grows downwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect { pub min: Vec2, pub max: Vec2 }  // geom.rs

#[repr(u8)] #[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facing { Left = 0, Right = 1 }

#[repr(u8)] #[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Idle = 0, Run = 1, Jump = 2, DoubleJump = 3, Fall = 4, Land = 5,
    Dash = 6, Slide = 7, WallSlide = 8, WallJump = 9, Ceiling = 10,
}

pub const BODY_WIDTH: i32 = 28 * UNITS_PER_PIXEL;
pub const BODY_HEIGHT: i32 = 96 * UNITS_PER_PIXEL;
pub const SLIDE_HEIGHT: i32 = 48 * UNITS_PER_PIXEL;
pub const DASH_COOLDOWN_STEPS: u8 = 90;

/// Everything Godot may read about a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerView {
    pub prev_pos: Vec2,       // units, position at the end of the previous step
    pub pos: Vec2,            // units, middle of the feet
    pub vel: Vec2,            // units per second
    pub body_size: Vec2,      // units, width and height
    pub facing: Facing,
    pub pose: Pose,
    pub pose_since: u32,      // step at which the pose started
    pub landed_at: u32,       // step of the last landing, 0 = never
    pub dash_dir: Direction,  // direction of the last dash
    pub dash_cooldown: u8,    // steps left, 0 = ready
    pub dash_refused_at: u32, // step of the last dash refused for lack of room, 0 = never
    pub dash_early_at: u32,   // step of the last dash pressed during the cooldown, 0 = never
}
```

`PlayerState` est `pub` mais ses champs sont `pub(crate)`. Les tâches 3 à 7b y ajoutent des champs sans toucher à `PlayerView`, donc sans gêner `godot-dev`.

- **Position** : milieu des pieds. La boîte va de `x - w/2` à `x + w/2` et de `y - h` à `y`. Passer de 96 à 48 px ne change pas la position.
- **Interpolation** : Godot affiche `prev_pos + (pos - prev_pos) × alpha`, `alpha` entre 0 et 1. Au début de chaque pas, la simulation copie `pos` dans `prev_pos`. À une réapparition, elle met les deux au point de départ : il n'y a rien à interpoler, et Godot n'a aucun cas particulier à traiter. Après un rollback, les deux positions sont justes sans travail du pont.
- **Recharge** : mise à 90 au déclenchement, baissée de 1 à la fin de chaque pas, ce pas compris. Dash au pas 300 : 1 à la fin du pas 388 (refusé au 389), 0 à la fin du pas 389 (accepté au 390). Remplissage du trait : `(90 - dash_cooldown) / 90`.
- **Poses** : choisies par la simulation à la fin du pas, après la détection des surfaces, donc visibles dès le pas de l'appui. `pose_since` repart aussi quand la même pose recommence (deux sauts muraux de suite). L'âge d'une pose est `step - pose_since`, soit 0 au premier pas où on la voit, sauf deux cas liés à la pose de glissade gardée en l'air (depuis le 18 décembre 2026) : le `Jump` qui revient quand Bas est relâché en montée garde l'âge du saut de glissade (son étirement n'est pas redessiné), et la glissade au sol qui suit un atterrissage à pose gardée garde l'âge du dernier saut, car la pose `Slide` ne change pas entre le vol et le sol.
- **Atterrissage** : `Land` seulement sans direction tenue. Avec une direction, la pose passe tout de suite à `Run` et Godot dessine l'écrasement par-dessus, d'après `landed_at` (J20).
- **Double saut** : `DoubleJump` dure jusqu'au sommet, puis `Fall`. Un dash-saut en l'air, qui utilise le double saut, prend aussi `DoubleJump` (J21).
- **Glissade au sol** : pour la pose `Slide`, Godot dessine dans le sens de `vel.x`, ou de `facing` si `vel.x` vaut 0. `facing` garde la règle du regard, qui sert au dash sans direction (J22).
- **Étirement et écrasement** : dessinés par Godot, d'après l'âge de la pose pour le saut et `step - landed_at` pour l'atterrissage. Leur durée (4 à 6 images) est une constante d'affichage.
- **À la création et à la réapparition** : à l'arrêt au départ, pose `Idle`, regard à droite, recharge à 0, `dash_dir` sans direction, `pose_since` au pas courant (0 à la création), `landed_at`, `dash_refused_at` et `dash_early_at` à 0. Toujours tester 0 avant de calculer un âge, sinon une fenêtre de bunnyhop s'ouvre aux pas 1 à 5.

**Signaux ponctuels.** `dash_refused_at` : la boîte debout ne passe pas, le trait clignote et un son court part. `dash_early_at` : dash pressé pendant la recharge, le trait clignote sans son (J19). Deux champs, car un seul ne dirait pas à Godot s'il doit jouer le son. Godot lit la vue une fois par image, après tous les pas :

- Son : si `dash_refused_at` est supérieur au dernier numéro joué, jouer le son et retenir ce numéro. Remettre ce repère à 0 au lancement d'une partie.
- Clignotement : pour chacun des deux champs, tant qu'il n'est pas 0 et que `step` moins ce numéro est sous la durée choisie.

Plusieurs pas dans une image : le numéro reste. Plusieurs images pour un pas : le numéro ne change pas, le son ne repart pas. Resimulation : le même refus retombe sur le même numéro. Deux refus dans la même image ne donnent qu'un son.

**Contenu prévu de l'état d'un joueur :**

| Tâche | Champs de `PlayerState` | Octets |
|---|---|---|
| 2 | `prev_pos`, `pos`, `vel`, `pose_since`, `landed_at`, `dash_refused_at`, `dash_early_at`, `facing`, `pose`, `dash_dir`, `dash_cooldown` | 45 |
| 3 | `rem_x`, `rem_y` (`u8`) | 2 |
| 4 | `on_ground`, `wall_left`, `wall_right`, `on_ceiling` | 4 |
| 5 | `coyote_left`, `buffer_left`, `apex_left`, `double_jump_ready` | 4 |
| 6 | `dash_left` (la fenêtre de bunnyhop se lit dans `landed_at`) | 1 |
| 7a | `sliding`, `low_box`, `slide_left`, `slide_cooldown` | 4 |
| 7b | `wall_jump_left`, `hanging`, `hang_left` | 3 |

Total : 63 octets, 64 avec l'alignement. À 8 joueurs : 512, plus 40 pour `Sandbox` sur 64 bits, soit **environ 550 octets** sur les 4 096 permis. Les noms des tâches 3 à 7b sont indicatifs ; ceux de la tâche 2 sont fixés.

### 4. Arènes (`arena.rs`)

```rust
#[repr(u8)] #[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArenaId { TestArena = 0, TestTrack = 1 }

#[derive(Debug)]
pub struct Arena {
    pub frame: Rect,               // zone the camera may show
    pub solids: &'static [Rect],   // solid on every side
    pub spawn: Vec2,               // middle of the feet, shared by all players
    pub bounds: Rect,              // death limits, added by task 4
}

impl ArenaId {
    pub fn data(self) -> &'static Arena;
}
```

Les arènes sont des constantes Rust ; l'état n'en garde que le numéro. Godot lit `frame` et `solids` une seule fois, au lancement et à F2, puis les dessine. Il n'en recopie aucune valeur dans une scène. La tâche 4 a ajouté `bounds: Rect`, les limites de mort : un joueur dont la boîte ne chevauche plus `bounds` retourne à `spawn`. Un seul point de départ suffit au jalon 1 : les stickmen se traversent.

### 5. Somme de contrôle (`checksum.rs`)

```rust
pub(crate) struct Checksum(u64);

impl Checksum {
    pub(crate) fn new() -> Self;               // 0xcbf29ce484222325
    pub(crate) fn write_u8(&mut self, v: u8);  // xor, puis wrapping_mul(0x100000001b3)
    pub(crate) fn write_bool(&mut self, v: bool);
    pub(crate) fn write_u32(&mut self, v: u32);
    pub(crate) fn write_i32(&mut self, v: i32);
    pub(crate) fn write_u64(&mut self, v: u64);
    pub(crate) fn finish(self) -> u64;
}
```

Chaque type de l'état a une méthode `pub(crate) fn write_to(&self, sum: &mut Checksum)` qui le déstructure sans `..` et écrit ses champs dans l'ordre de déclaration. Pour `Sandbox` : `step`, `rng`, longueur de `players` en `u32`, les joueurs, `arena`. Les énumérations s'écrivent avec les numéros ci-dessus. Ces numéros ne changent plus : une nouvelle pose prend le numéro suivant. GGRS attend un `Option<u128>` : `sb_net` élargira le `u64`.

La somme change à chaque tâche qui ajoute un champ. C'est sans conséquence jusqu'au replay de référence (tâche 12).

### 6. État factice : tâche 2, remplacé aux tâches 4 à 7b

**Entre dans la tâche 2** : tous les types et signatures ci-dessus, sauf `to_bits`/`from_bits` (tâche 12) et `bounds` (tâche 4) ; la somme de contrôle complète ; `Rng::from_seed`, qui garde la graine. SplitMix64 et ses fonctions de tirage attendent la tâche 3.

**Arènes**, coin haut gauche en (0, 0) : `TestArena` de 1 417 × 797 px, `TestTrack` de 4 000 × 797 px. À la tâche 2, elles étaient factices : un sol de 40 px et une plateforme. Depuis la tâche 4, ce sont les vraies arènes des critères 31 et 32, écrites dans `arena.rs`, qui fait foi pour leur géométrie. Sols, murs et plateformes font 16 px d'épaisseur. Départ pieds sur le sol, à x = 300 px dans l'arène et x = 200 px sur la piste. `bounds` est égal à `frame` dans les deux. Cette géométrie et ces limites sont provisoires (H). Sortie par le haut : Tom a demandé de garder le comportement (retour au départ) et de le rendre réglable. Depuis la tâche 6, la constante `TOP_EXIT_RESPAWNS` de `arena.rs` en décide pour les deux arènes ; à faux, les limites n'ont plus de haut et l'on ne meurt que par les côtés et le bas. `Arena` ne change pas.

**Pas factice**, pour chaque joueur. Aucune gravité. Les points sont ceux de la tâche 2 ; depuis la tâche 4, le pas heurte les solides et suit l'ordre du critère 24 (voir plus bas) :

1. `prev_pos = pos`.
2. Direction : vitesse de ±138 240 sur chaque axe tenu, 0 sinon, donc 2 304 unités par pas. `facing` suit la dernière direction horizontale. La boîte reste dans `frame`.
3. Action pressée : pose suivante dans l'ordre des numéros, puis retour à `Idle` ; `pose_since` prend le pas courant, et `landed_at` aussi si la pose est `Land`. `body_size` vaut 28 × 48 px pour `Slide`, 28 × 96 sinon.
4. Défense pressée : avec Bas, `dash_refused_at` prend le pas courant. Sinon, si la recharge est à 0, elle passe à 90 et `dash_dir` prend la direction, ou le regard sans direction. Sinon, `dash_early_at` prend le pas courant. Le stickman ne dashe pas.
5. La recharge baisse de 1 si elle n'est pas à 0.
6. Saut pressé : réapparition au départ, pour tester l'affichage sans interpolation.

**Depuis la tâche 4**, le déplacement du point 2 passe par les collisions de l'ADR 0002, et les points s'exécutent dans cet ordre : 1, regard du point 2, 4, déplacement du point 2, détection des surfaces, 3, 5, 6.

- Contre un solide, le stickman s'arrête au contact : sur l'axe bloqué, vitesse et reste à 0.
- Jusqu'à la tâche 5, les bords de `frame` agissaient comme des murs, et la sortie de `bounds` n'était donc pas atteignable en jeu.

**Depuis la tâche 5**, le vrai mouvement remplace les points 2, 3 et 6 (`movement.rs`) : course, contrôle en l'air, gravité, saut, double saut, coyote time, buffer et sa prévision, gravité réduite au sommet.

- Les poses `Idle`, `Run`, `Jump`, `DoubleJump`, `Fall` et `Land` sont choisies par la simulation. Action n'a plus d'effet.
- Les murs aux bords de `frame` ont disparu : on tombe dans le vide, et la sortie de `bounds` renvoie au départ. Ce contrôle se fait en dernier dans le pas : après une réapparition, l'état est exactement celui du premier pas, quelles que soient les entrées.
- Au bout de la piste, le sol s'arrête avec `bounds` : la boîte en sort par le côté, sans chute.
- Ordre d'un pas : `prev_pos`, regard, point 4, sauts, gravité et vitesse, collisions, détection des surfaces, pose, point 5, limites.
- Restaient factices jusqu'à la tâche 6 : le point 4 (dash sans déplacement) et le point 5 (recharge).
- `PlayerState` fait 56 octets, soit 488 octets d'état à 8 joueurs.

**Depuis la tâche 6**, le vrai dash remplace le point 4, au début du pas de `movement.rs` : dash dans les 8 directions à 1 600 px/s pendant 9 images, gravité coupée, fin du dash à 540 px/s au plus, dash-saut, recharge de 90 images à partir du déclenchement, `dash_early_at` pour un appui pendant la recharge. S'y ajoutent les vitesses au-dessus de 540 px/s et le bunnyhop, dont la fenêtre se lit dans `landed_at`. La pose `Dash` est choisie par la simulation pendant les 9 images ; `dash_dir` est la direction tenue, ou le regard sans direction.

- Le point 5 est devenu la vraie recharge : elle baisse de 1 à la fin de chaque pas, celui du dash compris.
- Champ ajouté : `dash_left` (`u8`, comme prévu au tableau). `PlayerState` fait toujours 56 octets (l'alignement absorbe l'octet), soit 488 octets à 8 joueurs.
- Ordre d'un pas : `prev_pos`, regard, dash, sauts, gravité et vitesse, collisions horizontales puis verticales suivies de la détection des surfaces, fin du dash, effets des nouveaux contacts (coyote time, double saut, atterrissage), pose, recharge, limites.
- Restait factice jusqu'à la tâche 7a : le refus faute de place. Un dash vers le bas au sol est bloqué par le sol : le stickman ne bouge pas, montre la pose `Dash` 9 images et consomme la recharge ; en l'air, il descend de 240 px ou jusqu'au sol, puis finit sa durée sur place. En diagonale vers le bas au sol, seule la composante horizontale reste. La tâche 7a garde ce comportement (cas limite « dash contre une surface ») : ce n'est pas un refus.

**Depuis la tâche 7a**, la glissade au sol, le passage bas et le vrai refus du dash faute de place s'ajoutent, entre le dash et les sauts (critère 24) :

- Glissade : Bas tenu au sol à 378 px/s ou plus, hors dash, recharge finie. Boîte de 28 × 48, vitesse gardée 30 images puis freinée de 2 000 px/s², direction sans effet. Fin quand on relâche Bas, à l'arrêt complet, au saut, au dash ou en quittant le sol. Sauf en quittant le sol, la fin exige la place de la boîte debout ; sans place, la boîte reste basse ; recharge de 24 images à partir de la fin. Saut de glissade à + 15 %, plafonné à 864 px/s sans perte, sans cumul avec le bunnyhop.
- Passage bas : la boîte ne redevient debout qu'après une vérification exacte de la place (la boîte debout ne chevauche aucun solide), car le balayage ignore un solide déjà chevauché. Sous un obstacle bas, la glissade garde au moins 378 px/s, la direction opposée l'inverse d'un coup, et elle repart à 378 px/s contre un mur dès qu'on presse la direction libre.
- `dash_refused_at` : un dash pressé là où la boîte debout ne passe pas est refusé, sans consommer la recharge. La recharge est vérifiée avant la place : pendant la recharge, c'est `dash_early_at`.
- Pose `Slide` tant que la boîte est basse, en l'air compris : `body_size` vaut 28 × 48 exactement quand la boîte est basse (`low_box`), et la pose est alors `Slide`. `body_size` se lit désormais dans l'état (`low_box`), plus dans la pose. **Depuis le 18 décembre 2026** (demande de Tom après essai, spec 001, cas limites) : après un saut de glissade, Bas tenu, la pose reste `Slide` en l'air avec la boîte debout. `body_size` vaut toujours 28 × 48 quand la boîte est basse (la pose est alors `Slide`), mais `Slide` n'implique plus la boîte basse : Godot lit la taille dans `body_size`, jamais dans la pose.
- Champs ajoutés, comme prévu au tableau : `sliding`, `low_box`, `slide_left`, `slide_cooldown` (4 octets). `PlayerState` fait 60 octets, soit 520 octets d'état à 8 joueurs.
- Ordre d'un pas : `prev_pos`, regard, dash, glissade, sauts, gravité et vitesse, collisions horizontales puis verticales suivies de la détection des surfaces, fin du dash, effets des nouveaux contacts, pose, recharges du dash et de la glissade, limites.

**Depuis la tâche 7b**, la glissade murale, le saut mural et l'accroche au plafond s'ajoutent. **Plus rien n'est factice dans le mouvement** : les onze poses sont choisies par la simulation, et chaque champ de `PlayerView` vient du vrai kit.

- Glissade murale : en l'air, boîte debout, en poussant vers un mur touché (écart de 0), la chute est limitée à 260 px/s, d'un coup (H). Pose `WallSlide` quand le stickman pousse contre un mur détecté à la fin du pas, en l'air, hors de la montée d'un saut : `facing` est alors tourné vers le mur.
- Saut mural : appui en l'air contre un mur touché, sans pousser. 600 px/s vers l'extérieur, 1 050 px/s vers le haut, double saut rechargé, gravité réduite au sommet comme les autres sauts. Priorité : sol ou coyote time, puis mur, puis buffer, puis double saut ; pendant un dash, un appui est toujours un dash-saut (critère 14), jamais un saut mural. Pendant 8 images (`wall_jump_left`, 8 au pas du saut, baissé à la fin de chaque pas), les directions horizontales sont ignorées, la vitesse vers l'extérieur reste à 600 px/s et `facing`, tourné vers l'extérieur, ne bouge pas. Une collision horizontale (axe x bloqué pendant le pas, ce que rend `move_and_collide`, ou contact détecté du côté extérieur à la fin du pas), une accroche, un dash ou un autre saut mural y mettent fin ; un double saut, non. La pose `WallJump` dure jusqu'au sommet, comme `Jump` et `DoubleJump` (H, réponse provisoire à la question restée ouverte plus bas), puis `Fall` ou `WallSlide`.
- Accroche : saut tenu (`held`) contre un plafond, en l'air, boîte debout, hors dash. Gravité coupée, vitesse ramenée à 380 px/s au plus, course à 380 px/s avec les accélérations de l'air, pas de gravité réduite ensuite. 60 images partagées entre toutes les accroches (`hang_left`), rechargées par tout contact de sol ou de mur (H). Pose `Ceiling` exactement pendant une accroche (`hanging`). En lâchant, la vitesse horizontale est gardée, puis les règles de l'air s'appliquent (H). Correction de coin d'abord : une tête pile au contact d'un coin corrigeable n'accroche pas si le déplacement vertical du pas monterait réellement (H) ; le coin la décale.
- Boîte qui se relève au début d'un pas (fin de glissade, dash) : les contacts sont relus pour la boîte debout avant les sauts, pour que le saut mural, l'accroche et la glissade murale ne se fient jamais à ceux de la boîte basse.
- Champs ajoutés, comme prévu au tableau : `wall_jump_left`, `hanging`, `hang_left` (3 octets). `PlayerState` fait 64 octets avec l'alignement, soit 552 octets d'état à 8 joueurs avec `Sandbox`.
- Ordre d'un pas : `prev_pos`, regard (figé pendant les 8 images du saut mural), dash, glissade, relecture des contacts si la boîte s'est relevée, sauts (saut mural compris), accroche, gravité et vitesse, collisions horizontales puis verticales suivies de la détection des surfaces, fin des 8 images sur une collision, fin du dash, effets des nouveaux contacts (coyote time, double saut et accroche rechargés, atterrissage), pose, recharges du dash et de la glissade, baisse de `wall_jump_left`, limites.
- À la création et à la réapparition : accroche rechargée (60), aucune des 8 images en cours, pas d'accroche.

Les choix faits faute de source sont marqués (H) dans le code et listés dans `docs/decisions-nuit.md`.

Chaque bouton avait ainsi un effet visible pour les tâches 8 à 10. Ce comportement était un échafaudage : la tâche 4 a remplacé les arènes factices, la 5 a retiré les points 2, 3 et 6 ainsi que les murs aux bords de `frame`, la 6 le point 4, la 7a a apporté le vrai refus faute de place, et la 7b les murs et le plafond. Il n'en reste rien dans le mouvement. Pour les captures de poses, `godot-dev` peut aussi construire un `PlayerView` à la main, tous ses champs sont publics.

**Tests attendus à la tâche 2 :**

1. Deux parties à 8 joueurs, même graine et mêmes entrées : même somme à chaque pas sur 600 pas.
2. Clone au pas 300, suite de la partie, reprise depuis le clone : mêmes sommes et même état. Le clone ne bouge pas quand l'original avance.
3. Taille à 8 joueurs, contenu du `Vec` compris : 4 096 octets au plus.
4. FNV-1a : vide → `0xcbf29ce484222325`, `a` → `0xaf63dc4c8601ec8c`, `foobar` → `0x85944171f73967e8`.
5. Somme d'un petit état égale à celle de ses octets écrits à la main dans l'ordre de l'ADR 0002.
6. Changer un seul champ, pour chacun des champs de `Sandbox` et de `PlayerState`, change la somme.
7. Numéros de `Pose`, `Facing`, `Horizontal`, `Vertical` et `ArenaId` vérifiés un par un.
8. 1 et 8 joueurs acceptés ; 0 et 9 joueurs, ou un nombre d'entrées faux, paniquent.
9. `ranking()` est vide ; `step()` vaut 0 puis 1 après un pas.
10. À vitesse constante, `pos - prev_pos` = 2 304 et `prev_pos` = `pos` du pas précédent. À la réapparition, `prev_pos == pos`.
11. Recharge : dash au pas 300, refusé au 389 (`dash_early_at` = 389, `dash_refused_at` inchangé), accepté au 390.
12. Refus : pour les deux champs, le numéro du pas reste aux pas suivants, et une resimulation depuis un clone redonne le même.
13. Dimensions des deux arènes, boîte de départ entière dans `frame`.

Les tests 10 et 13 ont été adaptés aux vraies arènes à la tâche 4.

### Partage du travail côté pont

| Tâche | Fichier de `sb_godot` | Contenu |
|---|---|---|
| 8 | `src/view.rs` | Conversion en px et interpolation, en fonctions pures testables sans Godot |
| 10 | `src/input.rs` | Accumulateur d'entrées. Il rend un `StepInput` par pas et remet `pressed` à faux |
| 11 | `src/game_loop.rs`, `src/display.rs` | Boucle. Le pont sort la partie de son `Option`, l'avance, puis la remet : après une panique il n'a plus de partie, donc jamais d'état à moitié calculé |

Les noms des méthodes exposées à GDScript appartiennent à `godot-dev`.

## Alternatives écartées

- **Entrée réduite à `held`, appui déduit du pas précédent** : on perd une entrée plus petite et le `PredictRepeatLast` fourni par GGRS. Écartée, car un relâchement suivi d'un appui entre deux pas disparaît, et un appui très court aussi.
- **Compteur d'appuis (parité) par bouton** : on perd une prédiction GGRS sans code. Écartée, car l'entrée par défaut d'un joueur déconnecté pourrait passer pour un appui, et l'état devrait garder la parité précédente.
- **File d'événements vidée par Godot** : on perd une forme plus générale, pratique quand il y aura beaucoup de sons. Écartée, car une resimulation réémet les événements et il faudrait les dédoublonner.
- **Le pont garde les deux dernières vues, sans `prev_pos` dans l'état** : on perd 64 octets d'état et une séparation plus nette entre jeu et affichage. Écartée, car il faudrait un signal de réapparition en plus, et un pont qui suit chaque resimulation.
- **Joueurs en tableau fixe `[PlayerState; 8]`** : on perd une sauvegarde sans allocation. Écartée, car il faudrait gérer des places vides partout, y compris dans la somme. À reprendre si une mesure le justifie.
- **Pas de trait avant le deuxième mini-jeu** : on perd un peu de simplicité, le trait n'ayant qu'un seul jeu pour l'instant. Écartée, car le critère 28 demande le contrat, et le rollback du jalon 2 s'appuiera dessus.
- **Arènes en fichiers de texte** : on perd la modification sans recompiler, que les fiches demandent pour les parcours. Écartée pour le jalon 1 seulement, car il n'y a que deux arènes.

## Conséquences

- Facile : `godot-dev` ne dépend que de `StepInput`, `PlayerView` et `Arena`. `sim-dev` change l'intérieur de l'état librement. GGRS se branche sans modifier `sb_sim`.
- Difficile : un `InputPredictor` à écrire et tester au jalon 2, contrairement à ce que dit `docs/recherches-2026-12.md`. La pose et `prev_pos` font partie de l'état : une erreur de pose compte comme une désynchronisation.
- Risque accepté : si une correction de rollback déplace un refus de dash d'un pas, le son peut se jouer deux fois. À revoir au jalon 2, avec le lissage des corrections, qui devra aussi reconnaître une réapparition.
- Changer `StepInput`, `PlayerView`, `Arena` ou un numéro d'énumération après la tâche 2 demande l'accord de Tom, car les deux agents en dépendent.

## Écarts tranchés (Tom, 2026-12-17)

- **Taille d'arène** : 1 417 × 797 px au plus. L'ADR 0003 est corrigé dans une PR de docs à part.
- **Mot « unité »** : 1/256 px partout. Les autres documents sont corrigés dans la même PR.
- **Ordre d'un pas** : l'ADR 0002 dit « dash et sauts », la spec « dash puis glissade puis sauts ». Compatible, la spec est plus précise.

## Questions de design

Les réponses J19 à J22 sont provisoires : données par Tom, à valider par Hugo (`docs/questions/2026-12-17-contradictions.md`).

Reste ouvert, avant la tâche 7b : jusqu'à quand dure la pose du saut mural, le sommet ou le contact suivant ?

# 0023 : Parkour chrono (« Flow ») dans `sb_sim`

- Statut : Proposé (spec 007, tâche 7 ; à relire par Tom, puis par Hugo à son retour)
- Date : 2026-12-25
- Décideurs : Tom (tech lead) ; Hugo pour les points (P) listés en bas

## Contexte

Le jalon 5 demande le jeu numéro 3, en solo (spec 007, critères 20 à 25 et 28). `sim-dev` doit pouvoir coder les tâches 10 et 11 (`sb_sim`) et la tâche 12 (`sb_replay`) sans deviner. Cet ADR suit l'ADR 0022 (parcours en fichiers texte, PR 148 pas encore fusionnée) : il reprend ses types `Course`, `CourseId` et `Gate` tels qu'ils y sont proposés et ne rouvre aucune de ses décisions.

Déjà tranché, recopié et non rouvert : kit complet `SHEET_TUNING` (critère 20) ; compte à rebours de 180 pas, stickman figé, départ au « Go » si une touche est tenue (critère 21, réponse 37) ; arrivée en ligne verticale, toute traversée compte (critère 22, réponses 36 et n° 30) ; arrondi du temps vers le bas (T4) ; mort au pas même, contact de la boîte du corps (critère 23) ; relance 18 pas après une mort ou un Recommencer, chrono au premier mouvement, Recommencer hors de `StepInput` et sans effet pendant le premier compte à rebours (critère 24) ; arrivée et danger au même pas : réussi ; essai de 18 000 pas au plus (critère 25) ; jeu numéro 3 (T10) ; le temps reste une lecture propre au jeu, le contrat `MiniGame` ne change pas (T6) ; options de replay de 9 octets (ADR 0022, point 4). Le versus (2 à 8) est hors du jalon 5 (réponse 49). Fiche (p. 3 et 4), relue dans le PDF : « le chrono part au premier pas de simulation après le Go », « fraction d'image exacte », « pas de checkpoint » en solo, mort au contact ou hors de l'écran. Un seul écart, déjà décidé : « hors de l'écran » veut dire hors des limites de mort du parcours (Tom, 17/12 ; ADR 0022).

Lu dans le code le 25 décembre, **sans rien compiler ni exécuter** ; les calculs sont refaits à la main :

- Contrat : `advance`, `step`, `checksum`, `ranking`, création hors du trait (`crates/sb_sim/src/lib.rs:72-80`). `SIM_VERSION` vaut 9 (`lib.rs:68`).
- Modèle : le bac à sable. État `step`, `rng`, joueurs, numéro d'arène (`sandbox.rs:22-27`), création par `spawned` puis `detect_surfaces` (`sandbox.rs:142-146`), un pas du kit par `move_player`, qui copie `pos` dans `prev_pos` avant de bouger (`sandbox.rs:167-175`), sortie des limites par `Arena::is_out`, haut compris (`arena.rs:40-46`).
- Le kit ne saute et ne dashe que sur un bouton **appuyé** (`movement.rs:639` et `432`) ; une direction tenue suffit pour courir. Au départ, le regard est à droite (`player.rs:172`).
- Déplacement le plus grand en un pas, sur x : dash à 1 600 px/s (`movement.rs:84`), soit (409 600 + 409 600 + 119) / 120 = 6 827 unités (`math.rs:40-45`), plus une correction de coin de 1 024 unités au plus (`collision.rs:17` et `137`) : **7 851 unités (30,7 px)**. C'est plus que la largeur du corps, 7 168 unités (`player.rs:33`). L'ADR 0022 (point 5) comptait 26,7 px, sans la correction de coin. Sur y : 1 600 px/s au plus, 26,7 px, moins que la boîte la plus basse (48 px).
- `sb_replay` : numéros de jeu 0 à 2 (`game.rs:20-26`), options et contrôles de contenu (`game.rs:92-128`), erreurs (`error.rs:76-119`), `verify_replay` qui rend `VerifiedRun` sans le jeu (`verify.rs:24-44`), `Refusal` et `Limits` (`refusal.rs:20-49`).

## Décision

### 1. Un essai = un jeu ; le chrono est le numéro du pas

- `Parkour` (contrat `MiniGame`) est **un seul essai**, du premier pas chronométré à l'arrivée, à la mort ou aux 18 000 pas. Son pas 1 est « le premier pas de simulation après le Go » de la fiche. Le chrono en cours vaut donc `step`.
- Le compte à rebours, le délai de 18 pas, l'attente du premier mouvement et Recommencer vivent dans un second type de `sb_sim`, `ParkourSolo` (point 7). Il n'est pas un `MiniGame` : ni somme, ni rollback, ni replay. Il crée un `Parkour` neuf à chaque essai.
- Conséquences voulues : un replay ne contient que les pas chronométrés ; le temps ne dépend que du parcours et des entrées ; le pas `k` d'un fantôme est le pas `k` de l'essai en cours, sans décalage ; les options restent à 9 octets.
- Module `crates/sb_sim/src/games/parkour.rs`, tests dans `games/parkour/tests.rs`. Le code dit « parkour », l'écran dit « Flow » (spec 007, en-tête).

```rust
pub const MAX_RUN_STEPS: u32 = 18_000;   // 5 minutes (réponse 41)
pub const MAX_GATES: usize = 5;          // ADR 0022
#[repr(u8)] pub enum RunStatus { Running = 0, Finished = 1, Spiked = 2, OutOfBounds = 3, TimedOut = 4 }
impl Parkour {
    pub const PLAYERS: usize = 1;
    pub fn new(players: usize, seed: u64, course: CourseId) -> Self;   // panique si players != 1
    pub fn course(&self) -> &'static Course;
    pub fn player_view(&self) -> PlayerView;
    pub fn run_view(&self) -> RunView;
}
pub struct RunView { pub status: RunStatus, pub elapsed_ms: i32, pub gates_passed: u8, pub gate_ms: [i32; MAX_GATES] }
```

### 2. L'état et la somme

| Champ, dans cet ordre | Type | Sens |
|---|---|---|
| `step` | `u32` | Pas joués |
| `rng` | `Rng` | Tirage de la graine. Aucune règle ne tire ; `ParkourSolo` passe la graine 0 |
| `runner` | `PlayerState` | Le stickman, créé comme au bac à sable : debout au départ, contacts lus, regard à droite |
| `course` | `CourseId` | Un octet. Tout le parcours reste hors de l'état (ADR 0022) |
| `status` | `RunStatus` | Un octet |
| `time_ms` | `i32` | 0 tant que l'essai court ; le temps à l'arrivée ; le chrono du dernier pas pour une mort ou les 5 minutes |
| `gates_passed` | `u8` | Points de passage franchis, dans l'ordre |
| `gate_ms` | `[i32; 5]` | Temps de passage ; seuls les `gates_passed` premiers ont un sens |

- Aucune allocation : le clone est une copie. Test de taille : 256 octets au plus (H).
- La somme écrit les champs dans cet ordre, entiers en petit-boutiste, comme `Sandbox::write_to` (`sandbox.rs:59-74`) ; `course` s'écrit comme un numéro d'arène. L'empreinte du parcours n'y entre pas : elle est contrôlée avant tout pas par les options (point 8). `RunView::elapsed_ms` : `step × 50 / 3` tant que l'essai court, `time_ms` ensuite. Godot ne calcule aucun temps (critère 34).

### 3. L'ordre d'un pas

`advance` exige une seule entrée, puis `step += 1`. Si `status` n'est plus `Running`, rien d'autre ne change : l'état est figé, seul `step` compte encore. Sinon, dans cet ordre :

1. **Kit** : `move_player` avec les `solids` du parcours et `SHEET_TUNING`, comme le bac à sable.
2. **Points de passage** : tant que le point numéro `gates_passed` est traversé à ce pas (point 4), son temps est écrit et l'on passe au suivant. Un temps de passage n'est jamais plus petit que le précédent : on garde le plus grand des deux.
3. **Arrivée** : si elle est traversée, `status = Finished`, `time_ms` = le temps du point 5, et le pas s'arrête là. **Arrivée et pique au même pas : réussi** (réponse 39), sans comparer les instants à l'intérieur du pas.
4. **Piques** : la boîte de fin de pas chevauche une zone (`Rect::overlaps`, `geom.rs:43-48` ; bord à bord ne tue pas) : `Spiked`.
5. **Limites** : `Arena::is_out` sur la boîte de fin de pas : `OutOfBounds`.
6. **Durée** : si l'essai court encore et que `step` vaut 18 000 : `TimedOut`. Une arrivée au pas 18 000 compte.

Pour 4 à 6, `time_ms = step × 50 / 3`. Les piques et les limites se contrôlent **en fin de pas seulement** : un coin de zone frôlé en diagonale au milieu d'un pas ne tue pas (accepté, réponse à l'ADR 0022, point 5). Une zone large de moins de 684 unités (2,7 px) pourrait être sautée en un pas (7 851 − 7 168 = 683). Un test de contenu exige donc, pour chaque parcours du dépôt, des zones d'au moins 4 px de large et de haut (H). L'analyseur de l'ADR 0022 ne change pas.

### 4. Ce qu'est une traversée (arrivée et points de passage, même règle)

Pendant un pas, le corps est supposé aller en ligne droite de `prev_pos` à `pos` (spec 007, « Le temps, sans flottant »). Seul x sert à la fraction. Notations en unités : `a = prev_pos.x`, `b = pos.x`, `H = BODY_WIDTH / 2 = 3 584`, ligne en `X` de `top` à `bottom`.

- **Condition de hauteur** : la boîte de fin de pas a au moins une unité de hauteur en commun avec le segment (`box.min.y < bottom` et `top < box.max.y`). Sinon, pas de traversée à ce pas.
- **Venue de la gauche** (`a + H < X`) : traversée si `b + H >= X`. `g = X − (a + H)`, `d = b − a`.
- **Venue de la droite** (`a − H > X`) : traversée si `b − H <= X`. `g = (a − H) − X`, `d = a − b`.
- **Déjà à cheval sur `X` au début du pas** (ni l'un ni l'autre) : traversée si la boîte touche encore la ligne en fin de pas (`b − H <= X <= b + H`). Elle compte en fin de pas : `g = d = 1`.

Le point du corps est donc **le bord de la boîte tourné vers la ligne**, quel que soit le regard : c'est « l'avant du corps » de la question H3 (spec 007, « Questions pour Hugo », n° 3), étendu à la marche arrière par le n° 30. Dans les deux premiers cas, `1 <= g <= d` : la fraction `g / d` est dans ]0, 1]. Une boîte qui passe toute la ligne en un pas (possible, 30,7 px contre 28) est comptée, car on regarde le trajet et non la seule position finale. Le troisième cas n'arrive que pour un segment plus court que les limites, quand on y entre par le haut ou par le bas, ou pour un point de passage qui devient le suivant alors qu'on le touche déjà. Avec les lignes de haut en bas de l'ADR 0022, la condition de hauteur est toujours vraie pour un stickman vivant. Le refus 23 de l'ADR 0022 garantit qu'au pas 0 la boîte ne touche aucune ligne.

### 5. Le temps, en entiers

```
k = numéro du pas de la traversée (1 = premier pas joué) ; g, d du point 4
temps_ms = ((k − 1) × d + g) × 50 / (3 × d)     // i64, une seule division, vers le bas (T4)
```

- C'est `(k − 1 + g/d)` pas de 1 000/60 ms, arrondi une seule fois, vers le bas. Aucun flottant.
- **Débordement** : `k <= 18 000` et `d < 2^32` (différence de deux `i32`, calculée en `i64`). Le numérateur reste sous 18 000 × 2^32 × 50, environ 3,9 × 10^15, loin de 9,2 × 10^18. Avec le vrai maximum (`d <= 7 851`), il atteint 18 000 × 7 851 × 50 = 7 065 900 000 : un `i32` ne suffit pas, le `i64` est obligatoire.
- **Bornes** : de 0 à 300 000 ms (18 000 × 50 / 3). Le résultat tient dans un `i32`, le type d'un score Steam ; la conversion est contrôlée (`try_from`), jamais tronquée.
- **Monotone** : le temps exact croît avec `k`, puis avec `g / d` ; l'arrondi vers le bas garde l'ordre. Franchir plus tôt ne donne jamais un temps plus grand (critère 22).
- **Valeurs à figer dans les tests**, calculées à la main, écrites (`k`, `g / d`) puis le temps. Pile en fin de pas (`g = d`) : `k = 1`, 50 / 3 = 16,67, soit 16 ms ; `k = 3`, 50 ms ; `k = 60`, 1 000 ms ; `k = 18 000`, 300 000 ms. (1, 3 / 6) : 150 / 18 = 8,33, soit 8 ms. (61, 1 / 2) : 6 050 / 6 = 1 008,33, soit 1 008 ms. (1, 1 / 6 827) : 50 / 20 481, soit 0 ms.

### 6. Fin de partie et classement

- `ranking()` rend `[1]` quand `status == Finished`, et reste **vide** sinon, mort et 5 minutes compris. Un classement non vide veut donc dire « arrivée atteinte », pour tout outil qui ne connaît que le contrat. Le temps et les temps de passage se lisent par `run_view()` (T6). Deux essais à la même milliseconde sont à égalité (fiche, p. 4) : rien à coder ici.

### 7. Compte à rebours, mort et Recommencer : `ParkourSolo`

Dans `sb_sim`, même module, sans dépendance à Godot : aucune règle ne passe côté Godot. Un appel à `tick` par pas de l'horloge du jeu (60 par seconde).

```rust
pub const COUNTDOWN_STEPS: u16 = 180;   pub const RESTART_STEPS: u8 = 18;
pub enum SoloPhase { Countdown { left: u16 }, Running, Finished, Restarting { left: u8 }, Ready }
pub struct SoloTick { pub played: Option<StepInput>, pub new_attempt: bool }
impl ParkourSolo {
    pub fn new(course: CourseId) -> Self;                             // Countdown { left: 180 }
    pub fn tick(&mut self, input: &StepInput, restart: bool) -> SoloTick;
    pub fn phase(&self) -> SoloPhase;   pub fn game(&self) -> &Parkour;
}
```

| Phase | Ce que fait `tick` |
|---|---|
| `Countdown` | 180 appels sans aucun pas de `Parkour` : le stickman est figé, l'entrée et Recommencer sont ignorés (n° 29). Le 181e appel joue le pas 1. À ce seul pas, un bouton tenu compte comme appuyé (`pressed` devient vrai si `held` l'est) : une direction ou un saut tenus partent au « Go » (réponse 37 et question H4) |
| `Running` | Recommencer : `Restarting { 18 }`, l'essai est abandonné. Sinon un pas de `Parkour` avec l'entrée. Arrivée : `Finished`. Mort ou 5 minutes : `Restarting { 18 }` |
| `Finished` | Attend Recommencer (réponse 40), puis `Restarting { 18 }` |
| `Restarting` | 18 appels, tout est ignoré, l'ancien essai reste lisible. Au 18e : un `Parkour` neuf, `new_attempt = true`, phase `Ready` |
| `Ready` | L'entrée est essayée sur une copie du jeu neuf. Si ce pas déplace le stickman (`pos != prev_pos`), la copie devient l'essai : c'était son pas 1, phase `Running`. Sinon la copie est jetée et le jeu reste au pas 0, sans trace. Recommencer ne fait rien |

- `played` rend l'entrée réellement jouée (celle du « Go » peut différer de l'entrée reçue) : l'hôte la donne à l'enregistreur. À `new_attempt`, l'hôte ferme l'enregistrement, en ouvre un autre et remet le fantôme au pas 0. La relance tient en 18 pas, sous les 60 du critère 24. Le « pas » du compte à rebours est un appel de `tick`, pas un pas de `Parkour` : c'est la lecture de la fiche, où le chrono part au premier pas simulé.

### 8. Replays (`sb_replay`, tâche 12)

- `PARKOUR_GAME_ID = 3`, `GameSetup::Parkour { course: CourseId }`, `Game::Parkour(Parkour)`, `Game::as_parkour()`. Un joueur exactement : le refus existant `GamePlayerCount { game: 3, expected: 1, got }` (`error.rs:114`).
- **Les 9 octets d'options** : octet 0, le numéro du parcours (`u8`) ; octets 1 à 8, l'empreinte `Course::print` (`u64`, petit-boutiste). À l'écriture, l'empreinte est celle du binaire. La version du format reste 1.
- **Contrôles de contenu**, dans l'ordre, avant tout pas (`GameSetup::decode`, `game.rs:101`) : longueur autre que 9, refus existant `UnexpectedOptionsLength { game: 3, length }` ; numéro inconnu, nouveau `ReplayError::UnknownCourse(u8)`, « parcours N inconnu » ; empreinte différente, nouveau `ReplayError::CoursePrint { course: u8, recorded: u64, expected: u64 }`, « parcours N modifié depuis l'enregistrement (empreinte …, ce build a …) », les deux empreintes en 16 chiffres hexadécimaux (critère 28). `Replay::peek` lit toujours l'en-tête sans ces contrôles.
- **Temps vérifié** : `verify_replay` et `VerifiedRun` ne changent pas (une partie non finie y réussit, cas limite de la spec). Une fonction nouvelle rejoue et lit le temps dans le jeu final :

```rust
pub struct VerifiedRecord { pub run: VerifiedRun, pub course: CourseId, pub time_ms: i32,
                            pub gates_passed: u8, pub gate_ms: [i32; MAX_GATES] }
pub enum RecordRefusal { Replay(Refusal), NotARecordGame { game: u8 }, NoFinish { status: RunStatus, steps: u32 } }
pub fn verify_record(bytes: &[u8], limits: Limits) -> Result<VerifiedRecord, RecordRefusal>;
```

- `verify_record` plafonne `max_steps` à `MAX_RUN_STEPS` : un fichier plus long est refusé avant tout pas (`Refusal::TooLong`). `NoFinish` est le refus « n'atteint pas l'arrivée », avec un texte français par statut. Des pas en trop après l'arrivée sont acceptés : l'état est figé, le temps ne bouge pas.
- `record-verify` : pour le jeu 3, il appelle `verify_record`, affiche le temps et sort avec un code non nul si l'essai n'arrive pas. Pour les autres jeux, rien ne change. Les temps de passage du record viennent de `VerifiedRecord` (critère 32).

### 9. `SIM_VERSION`, empreintes figées, replays figés

- **Une seule montée pour le jeu : 9 vers 10, dans la PR de la tâche 11**, comme le Last Stand (9, décision de Tom du 21/12). La tâche 10 ne monte rien : aucun replay du jeu 3 ne peut exister avant la tâche 12. Aucune somme du bac à sable, du Sabre ni du Last Stand ne change ; leurs fichiers figés portent seulement la nouvelle version. Ensuite, la version monte pour toute règle des points 2 à 5 (ordre du pas, traversée, formule, arrondi, somme) et pour les cas de l'ADR 0022, point 4. Elle ne monte pas pour `ParkourSolo` (hors replay), ni pour `sb_replay`.
- **Ce qui s'ajoute à la procédure** de l'ADR 0002, écrit dans la documentation de la constante (`lib.rs:45-67`) par la tâche 11 puis la tâche 14 :
  1. `FROZEN_PARKOUR_RUN`, `crates/sb_sim/tests/parkour.rs` : essai long sur le parcours de test, joué par un pilote (`crates/sb_sim/tests/parkour/pilot.rs`), sommes et temps figés.
  2. `FROZEN_COURSE_PRINTS` (ADR 0022) : à recopier seulement si un parcours a changé.
  3. Replays figés, réenregistrés par la commande existante `SB_REPLAY_RECORD=1 cargo test -p sb_replay --test frozen_replays` : `parkour-test.sbr` (tâche 12), puis `parkour-N-safe.sbr` et `parkour-N-fast.sbr` par parcours (tâche 14). Leurs temps vérifiés sont figés dans `FROZEN_PARKOUR_TIMES`, que le message d'échec affiche.
  4. La table des temps du créateur (ADR 0022, point 6) : ses lignes ne valent plus après une montée, sans bloquer la CI.

### 10. Ce que Godot lit

- **Une fois, au lancement** : `Parkour::course()`, soit le nom, `arena` (cadre, blocs, départ, limites), les piques avec leur côté, les points de passage et l'arrivée.
- **À chaque pas** : `ParkourSolo::phase()` (compte à rebours, relance, attente), `player_view()` et `run_view()` (statut, chrono, temps de passage). L'écart au record est une soustraction de deux `gate_ms`, faite dans `sb_godot`.

### 11. Ce qui reste ouvert pour le versus

`Parkour` reste à un joueur. La fiche (p. 4) fait simuler à chaque joueur son propre parcours : un `Parkour` par machine reste possible. Rien n'est décidé pour : les checkpoints et le retour au checkpoint (mot nouveau du format, mort qui ne finit pas l'essai, donc un mode ou un octet d'option de plus), les 15 s après la première arrivée, la mesure de la « distance parcourue », le compte à rebours commun, la classe A. Tout cela revient à la spec du versus.

### 12. Tests attendus

| Critère | Tâche | Tests |
|---|---|---|
| 20 | 10 | Création sur le parcours de test ; panique à 0 et 2 joueurs ; un dash-saut, un bunnyhop et une accroche donnent les positions du kit seul (`move_player`) ; taille de l'état ; somme égale à des octets écrits à la main ; chaque champ change la somme (modèles : `sandbox.rs:246` et `328`) ; sommes figées existantes inchangées |
| 21 | 10 | 180 appels sans pas ni mouvement, quelles que soient les entrées ; pas 1 au 181e ; direction tenue : il court ; saut tenu : il saute ; Recommencer ignoré |
| 23 | 10 | Une unité de chevauchement avec des piques tue au pas même, bord à bord non ; la glissade passe sous des piques ; les quatre limites à une unité près |
| 24 | 10 | Mort puis 18 appels puis `Ready` ; le jeu neuf est égal (`==`) à `Parkour::new` ; une entrée sans effet ne lance rien et ne laisse aucune trace ; la première entrée qui déplace est le pas 1 ; Recommencer volontaire identique |
| 22 | 11 | Table du point 5 ; ordre gardé sur des `(k, g, d)` tirés à graine fixe ; arrivée à reculons, par le haut d'un segment court, en plein dash, ligne passée en entier en un pas ; résultat en `i32` |
| 25 | 11 | Arrivée et pique au même pas ; état figé après l'arrivée ; 18 000 pas ; arrivée au pas 18 000 ; `ranking()` |
| 28 | 12 | Aller-retour des 9 octets ; chaque refus du point 8 et son texte ; anciens fichiers relus sans changement ; temps de `verify_record` égal à une simulation directe ; essai mort refusé ; code de sortie de `record-verify` |
| Déterminisme | 11, 14 | `FROZEN_PARKOUR_RUN` ; mêmes valeurs sous Windows et Linux, en debug et en release ; `SyncTestSession` sur `Parkour` |

## Alternatives écartées

- **Compte à rebours et relance dans l'état du jeu, un jeu pour toute la séance** : on perd un seul type à lire. Écartée : Recommencer n'entre pas dans `StepInput`, donc un replay ne saurait pas le rejouer ; il faudrait un dixième octet d'option pour distinguer premier essai et relance (cela rouvre l'ADR 0022) ; un fantôme enregistré après 180 pas d'attente ne s'alignerait pas avec un essai relancé après 18. **Compte à rebours dans Godot** : on perd un type de moins à écrire en Rust ; écartée, c'est une règle, et aucune règle ne vit côté Godot.
- **Joueurs dans un `Vec`, prêts pour 8** : on perd une allocation par clone pour rien ; le versus de la fiche ne met pas les joueurs dans le même état.
- **Traversée par le milieu du corps** : on perd 14 px d'avance sur le dessin, et la lecture de H3. **Traversée dès que la boîte de fin de pas touche la ligne, sans fraction** : on perd la milliseconde de la fiche (un pas vaut 16,7 ms).
- **Fraction exacte sur le trajet réel** (moyenne de deux vitesses, x puis y) : on perd une formule d'une ligne ; la spec demande l'interpolation. **Temps en microsecondes ou en fraction de pas gardée dans l'état** : on perd le score Steam direct en `i32` de millisecondes.
- **Piques et limites contrôlées sur tout le trajet du pas** : on perd un contrôle d'une ligne ; le gain est invisible à 60 pas par seconde, et le trajet réel n'est pas une droite.
- **Points de passage comptés dans n'importe quel ordre** : on perd le bon écart sur un parcours qui repasse au même x (ligne de haut en bas).
- **Arrivée valable seulement après tous les points de passage** : on perd la règle de la fiche (« de la ligne de départ au drapeau », points « invisibles » qui « affichent l'écart »). Ce serait une règle nouvelle.
- **`ranking()` à `[1]` pour tout essai terminé** : on perd « classement non vide = arrivée ».
- **« Premier mouvement » = première entrée non neutre** : on perd une règle plus courte. Écartée : Bas ou Saut restés tenus après la mort lanceraient le chrono sur un stickman immobile.
- **Temps ajouté à `VerifiedRun`, ou refus ajouté à `Refusal`** : on perd un seul type de résultat. Écartée : cela change des types de l'ADR 0017 et les littéraux de ses tests ; le fantôme recevrait un refus qu'il ne rend jamais.
- **Module et types nommés `flow`** : on perd le nom de Hugo dans le code. Écartée : la spec, ses fichiers et ses tâches disent « parkour ».
- **Ne pas monter `SIM_VERSION`** (aucune somme existante ne change) : on perd un réenregistrement de moins. Écartée : précédent du Last Stand, et le critère 28 le demande.

## Conséquences

- Facile : un replay est un essai et rien d'autre ; le fantôme s'aligne tout seul ; changer le compte à rebours ou la relance ne touche ni un replay ni un record.
- Difficile : deux types à comprendre (`Parkour`, `ParkourSolo`). Après le premier record, toute retouche des points 3 à 5 remet les records à zéro.
- La tâche 10 porte le jeu et `ParkourSolo`. Si elle dépasse la demi-journée : deux PR, 10a (`Parkour`, critères 20 et 23) puis 10b (`ParkourSolo`, critères 21 et 24). Les tâches 11 et 12 ne dépendent que de 10a.
- Écart avec la lettre du critère 28 : le temps vérifié passe par `verify_record`, pas par `verify_replay`, pour garder le cas limite « une partie non finie réussit ». Cet ADR dépend des types de l'ADR 0022 tels que proposés ; s'ils changent à la fusion de la PR 148, les points 1, 8 et 10 suivent.

## Questions

**Pour Tom** (difficile à défaire, ou change ce que vit le joueur)
1. Un essai = un jeu, et le compte à rebours, les 18 pas et l'attente hors de l'état et du replay (`ParkourSolo`) : d'accord ? Recommandation : oui. Après les premiers records, revenir en arrière change le contenu de tous les replays.
2. La définition du temps (bord de la boîte tourné vers la ligne, interpolation sur x seul, formule du point 5) fixe chaque temps du classement : d'accord ? Recommandation : oui. La changer plus tard monte `SIM_VERSION` et remet les records à zéro.

**Pris, réversible** (Tom peut les changer sans rien casser)
- Noms : module `games::parkour`, types `Parkour`, `ParkourSolo`, `RunStatus`, `RunView`. Tâche 10 en deux PR (10a, 10b) si elle dépasse la demi-journée.
- `SIM_VERSION` 10 dans la PR de la tâche 11, une seule montée pour le jeu.
- `verify_replay` inchangé ; temps par `verify_record` ; `RecordRefusal` enveloppe `Refusal`.
- La graine reste dans l'état et dans la somme, l'hôte passe 0 ; l'empreinte du parcours n'entre pas dans la somme de l'état.
- Limites (H) : état de 256 octets au plus ; zones de piques d'au moins 4 px, en test de contenu. Entrée par le haut ou le bas d'un segment court : comptée en fin de pas, sans fraction.

**Pris en provisoire (P), à corriger par Hugo** (détails à régler en jouant ; à reporter dans `docs/decisions-jour.md`)
- Après une relance, le « premier mouvement » est la première entrée qui déplace le stickman. Une direction restée tenue pendant la mort le fait donc repartir seul au bout de 0,3 s (lecture des réponses 37 et 38). Autre choix : il faut relâcher puis appuyer de nouveau.
- Au « Go », tout bouton tenu compte comme appuyé au premier pas : saut (réponse 37), et par extension dash et Action. Autre choix : seuls la direction et le saut.
- Regard au départ : à droite, comme partout. Autre choix : vers le premier point de passage, ou écrit dans le fichier du parcours (format numéro 2).
- Points de passage comptés dans l'ordre : un point manqué n'affiche plus d'écart pour les suivants. Autre choix : chaque point compte seul.
- Piques contrôlées en fin de pas : frôler un coin en diagonale ne tue pas. Autre choix : contrôle sur tout le trajet.
- Arrivée et sortie des limites au même pas : réussi, comme arrivée et pique (réponse 39). Autre choix : la sortie l'emporte.
- Pendant les 18 pas, le stickman reste là où il est mort ; au bout des 5 minutes, relance comme après une mort. Autre choix : retour immédiat au départ.

**Pour Hugo** (change les règles ou le ressenti)
- Aucune question ouverte par cet ADR. Répondu par les sources, donc pas une question : un raccourci qui évite des points de passage compte (fiche, p. 3 : seuls le départ et le drapeau font la course) ; l'avant du corps franchit la ligne (question H3) ; la mort par le haut suit les limites du parcours (Tom, 17/12). Rien n'est attendu de Hugo avant son retour, début janvier 2027 ; ses 3 descriptions de parcours ne sont plus sûres pour le 31/12 et ne bloquent aucune des tâches 10 à 12, qui tournent sur le parcours de test.

# 0023 : Parkour chrono (« Flow ») dans `sb_sim`

- Statut : Accepté par le producteur à la place de Tom (25/12/2026), sur une délégation de Tom que le producteur rapporte ; points (P) à confirmer par Hugo à son retour (spec 007, tâche 7)
- Date : 2026-12-25 (corrigé le même jour après relecture)
- Décideurs : le producteur à la place de Tom (tech lead) ; Hugo pour tous les points (P)

## Contexte

Le jalon 5 demande le jeu numéro 3, en solo (spec 007, critères 20 à 25 et 28). `sim-dev` doit pouvoir coder les tâches 10 et 11 (`sb_sim`) sans deviner. La tâche 12 (`sb_replay`) est confiée à `sim-dev`, comme le dit la spec 007 (corrigé à la tâche 12 : ce texte disait `net-dev`). Cet ADR suit l'ADR 0022 (parcours en fichiers texte) : il reprend ses types `Course`, `CourseId` et `Gate` et ne rouvre aucune de ses décisions.

Déjà tranché, recopié et non rouvert : kit complet `SHEET_TUNING` (critère 20) ; compte à rebours de 180 pas, stickman figé, départ au « Go » si une touche est tenue (critère 21, réponse 37) ; arrivée en ligne verticale, toute traversée compte (critère 22, réponses 36 et n° 30) ; arrondi du temps vers le bas (T4) ; mort au pas même, contact de la boîte du corps (critère 23) ; relance 18 pas après une mort ou un Recommencer, chrono au premier mouvement, Recommencer hors de `StepInput` et sans effet pendant le premier compte à rebours (critère 24) ; arrivée et danger au même pas : réussi ; essai de 18 000 pas au plus (critère 25) ; jeu numéro 3 (T10) ; le temps reste une lecture propre au jeu, le contrat `MiniGame` ne change pas (T6) ; options de replay de 9 octets (ADR 0022, point 4). Le versus (2 à 8) est hors du jalon 5 (réponse 49). Fiche (p. 3 et 4), relue dans le PDF : « le chrono part au premier pas de simulation après le Go », « fraction d'image exacte », « pas de checkpoint » en solo, mort au contact ou hors de l'écran. Un seul écart, déjà décidé : « hors de l'écran » veut dire hors des limites de mort du parcours (Tom, 17/12 ; ADR 0022).

Lu dans le code le 25 décembre, **sans rien compiler ni exécuter** ; les calculs sont refaits à la main :

- Contrat : `advance`, `step`, `checksum`, `ranking`, création hors du trait (`crates/sb_sim/src/lib.rs:72-80`). `SIM_VERSION` vaut 9 (`lib.rs:68`).
- Modèle : le bac à sable. État `step`, `rng`, joueurs, numéro d'arène (`sandbox.rs:22-27`), création par `spawned` puis `detect_surfaces` (`sandbox.rs:142-146`), un pas du kit par `move_player`, qui copie `pos` dans `prev_pos` avant de bouger (`sandbox.rs:167-175`), sortie des limites par `Arena::is_out`, haut compris (`arena.rs:40-46`).
- Le kit ne saute et ne dashe que sur un bouton **appuyé** (`movement.rs:639` et `432`) ; une direction tenue suffit pour courir. Au départ, le regard est à droite (`player.rs:172`).
- Godot dessine chaque image entre `prev_pos` et `pos` (`sb_godot/src/view.rs:61-69`). Un jeu figé doit donc avoir `prev_pos = pos`, sinon le stickman vibre : le Sabre et le Last Stand le font (`sabre.rs:850`, `last_stand.rs:901`).
- Déplacement le plus grand en un pas, sur x. Dash à plat : (409 600 + 409 600 + 119) / 120 = 6 827 unités (`movement.rs:84`, `math.rs:40-45`), sans correction de coin, qui demande de monter (`collision.rs:132-137`). Maximum : **7 851 unités (30,7 px)**, soit 6 827 + 1 024 de correction de coin (`collision.rs:17`), atteint par un dash-saut sans direction dans la fenêtre de bunnyhop, qui garde sa vitesse (`movement.rs:884`). Direction tenue : (409 600 + 404 480 + 119) / 120 = 6 784 unités (`movement.rs:300-312` et `879-880`), plus 1 024, soit 7 808 (30,5 px). Les deux dépassent la largeur du corps, 7 168 unités (`player.rs:33`). Sur y : 26,7 px au plus, moins que la boîte la plus basse (48 px).
- `sb_replay` : numéros de jeu 0 à 2 (`game.rs:20-26`), options et contrôles de contenu (`game.rs:92-128`), erreurs (`error.rs:76-119`), `verify_replay` qui rend `VerifiedRun` sans le jeu (`verify.rs:24-44`), `Refusal` et `Limits` (`refusal.rs:20-49`), codes de sortie de `record-verify` (`verify_tool.rs:39-46`).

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

`advance` exige une seule entrée, puis `step += 1`. Si `status` n'est plus `Running` : `runner.prev_pos = runner.pos`, et rien d'autre ne change que `step` (comme `sabre.rs:850`) : la somme change donc encore à chaque pas, le statut et les temps non. Un essai fini qu'on avance encore ne vibre donc pas. Sinon, dans cet ordre :

1. **Kit** : `move_player` avec les `solids` du parcours et `SHEET_TUNING`, comme le bac à sable.
2. **Limites** : `Arena::is_out` sur la boîte de fin de pas : `OutOfBounds`, et le pas s'arrête là. Un stickman hors des limites en fin de pas est mort, quoi qu'il ait traversé pendant ce pas, par le côté, le haut ou le bas (P). C'est la seule règle cohérente avec la condition de hauteur du point 4, qui se lit sur la boîte de fin de pas.
3. **Points de passage** : tant que le point numéro `gates_passed` est traversé à ce pas (point 4), son temps est écrit et l'on passe au suivant. Un temps de passage n'est jamais plus petit que le précédent : on garde le plus grand des deux. Un point posé juste après l'arrivée et franchi au même pas peut avoir un temps plus grand que le temps final : le record reste juste, et un test de contenu l'interdit (point 12).
4. **Arrivée** : si elle est traversée, `status = Finished`, `time_ms` = le temps du point 5, et le pas s'arrête là. **Arrivée et pique au même pas : réussi** (réponse 39), sans comparer les instants à l'intérieur du pas.
5. **Piques**, dans une fonction à part, `spikes_hit` : la boîte de fin de pas chevauche une zone (`Rect::overlaps`, `geom.rs:43-48` ; bord à bord ne tue pas) : `Spiked`. **Seule la fin de pas compte** (pris par le producteur, (P)) : un coin de zone frôlé en diagonale au milieu d'un pas ne tue pas. Cela peut se voir sur un écran rapide : Godot dessine le trajet droit entre deux pas, et le dessin peut passer dans le coin d'une pique sans mort, sur un pas au plus. C'est une exception à « toucher un danger tue » (critère 23).
6. **Durée** : si l'essai court encore et que `step` vaut 18 000 : `TimedOut`. Une arrivée au pas 18 000 compte.

Au pas même de la fin, `prev_pos` reste celui du kit : ce pas s'affiche comme les autres. Pour 2, 5 et 6, `time_ms = step × 50 / 3`. Une zone de piques large de moins de 2,7 px pourrait être sautée en un pas (7 851 − 7 168 = 683 unités) : un test de contenu exige, pour chaque parcours du dépôt, des zones d'au moins 4 px de large et de haut (H). L'analyseur de l'ADR 0022 ne change pas.

### 4. Ce qu'est une traversée (arrivée et points de passage, même règle)

Pendant un pas, le corps est supposé aller en ligne droite de `prev_pos` à `pos` (spec 007, « Le temps, sans flottant »). Seul x sert à la fraction. Notations en unités : `a = prev_pos.x`, `b = pos.x`, `H = BODY_WIDTH / 2 = 3 584`, ligne en `X` de `top` à `bottom`.

- **Condition de hauteur** : la boîte de fin de pas a au moins une unité de hauteur en commun avec le segment (`box.min.y < bottom` et `top < box.max.y`). Sinon, pas de traversée à ce pas. Conséquence sur un segment court : un corps qui passe en diagonale par-dessus un bout de la ligne en cours de pas, et la dépasse, n'est pas compté, au pas suivant non plus (P). Une ligne de haut en bas n'est pas concernée. L'analyseur refuse une arrivée courte dont un bout n'est pas fermé (ADR 0022, refus 24).
- **Venue de la gauche** (`a + H < X`) : traversée si `b + H >= X`. `g = X − (a + H)`, `d = b − a`.
- **Venue de la droite** (`a − H > X`) : traversée si `b − H <= X`. `g = (a − H) − X`, `d = a − b`.
- **Déjà à cheval sur `X` au début du pas** (ni l'un ni l'autre) : traversée si la boîte touche encore la ligne en fin de pas (`b − H <= X <= b + H`). Elle compte en fin de pas : `g = d = 1`.

Le point du corps est donc **le bord de la boîte tourné vers la ligne**, quel que soit le regard : c'est « l'avant du corps » de la question H3 (spec 007, « Questions pour Hugo », n° 3), étendu à la marche arrière par le n° 30. Dans les deux premiers cas, `1 <= g <= d` : la fraction `g / d` est dans ]0, 1]. Une boîte qui passe toute la ligne en un pas (30,7 px contre 28) est comptée, car on regarde le trajet et non la seule position finale. Le troisième cas n'arrive que pour un segment plus court que les limites, quand on y entre par le haut ou par le bas, ou pour un point de passage qui devient le suivant alors qu'on le touche déjà. Le refus 23 de l'ADR 0022 garantit qu'au pas 0 la boîte ne touche aucune ligne.

- **Parcours qui repasse au même x** : une ligne de haut en bas est traversée dès le premier passage. Un point de passage est protégé par l'ordre ; l'arrivée, non : elle finirait l'essai à l'aller. Sur un tel parcours, l'arrivée doit être un **segment court** (`finish x y0 y1`), posé sur le seul passage voulu.
- **Mur juste après la ligne** : si un bloc arrête le corps pendant le pas de la traversée, `d` est le déplacement raccourci et le temps calculé est en retard sur le trajet réel : de `g / (g + w) − g / D` pas pour un mur à `w` après la ligne et un déplacement libre `D`, soit près d'un pas (16,7 ms) pour un mur collé à la ligne. « Franchir plus tôt ne donne jamais un temps plus grand » vaut pour le trajet interpolé. Test de contenu : aucun bord gauche ou droit de bloc à moins de 31 px de l'arrivée, à la hauteur du segment (H ; 31 px dépasse le maximum de 30,7).

### 5. Le temps, en entiers

```
k = numéro du pas de la traversée (1 = premier pas joué) ; g, d du point 4
temps_ms = ((k − 1) × d + g) × 50 / (3 × d)     // i64, une seule division, vers le bas (T4)
```

- C'est `(k − 1 + g/d)` pas de 1 000/60 ms, arrondi une seule fois, vers le bas. Aucun flottant.
- **Débordement** : `k <= 18 000` et `d < 2^32` (différence de deux `i32`, calculée en `i64`). Le numérateur reste sous 18 000 × 2^32 × 50, environ 3,9 × 10^15, loin de 9,2 × 10^18. Avec le vrai maximum (`d <= 7 851`), il atteint 18 000 × 7 851 × 50 = 7 065 900 000 : un `i32` ne suffit pas, le `i64` est obligatoire.
- **Bornes** : de 0 à 300 000 ms (18 000 × 50 / 3). Le résultat tient dans un `i32`, le type d'un score Steam ; la conversion est contrôlée (`try_from`), jamais tronquée.
- **Monotone** : le temps exact croît avec `k`, puis avec `g / d` ; l'arrondi vers le bas garde l'ordre (critère 22).
- **Valeurs à figer dans les tests**, calculées à la main, écrites (`k`, `g / d`) puis le temps. Pile en fin de pas (`g = d`) : `k = 1`, 50 / 3 = 16,67, soit 16 ms ; `k = 3`, 50 ms ; `k = 60`, 1 000 ms ; `k = 18 000`, 300 000 ms. (1, 3 / 6) : 150 / 18 = 8,33, soit 8 ms. (61, 1 / 2) : 6 050 / 6 = 1 008,33, soit 1 008 ms. (1, 1 / 6 827) : 50 / 20 481, soit 0 ms.

### 6. Fin de partie et classement

- `ranking()` rend `[1]` quand `status == Finished`, et reste **vide** sinon, mort et 5 minutes compris. Un classement non vide veut donc dire « arrivée atteinte », pour tout outil qui ne connaît que le contrat. C'est un écart avec le commentaire du trait (`lib.rs:78`, « vide tant que la partie n'est pas finie ») : un essai mort est fini et reste sans classement ; la tâche 11 ajoute cette phrase au commentaire. Le temps et les temps de passage se lisent par `run_view()` (T6). Deux essais à la même milliseconde sont à égalité (fiche, p. 4) : rien à coder ici.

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
    pub fn player_view(&self) -> PlayerView;                          // la vue à dessiner, point 10
}
```

| Phase | Ce que fait `tick` |
|---|---|
| `Countdown` | 180 appels sans aucun pas de `Parkour` : le stickman est figé, l'entrée et Recommencer sont ignorés (n° 29). Après le 180e appel, `phase()` rend `Running` et `game().step()` vaut 0 ; le 181e appel joue le pas 1 |
| `Running` | Si `game().step()` vaut 0 (seul cas : le pas du « Go »), un bouton tenu compte comme appuyé : une direction ou un saut tenus partent au « Go » (réponse 37 et question H4). **Le pas est toujours joué d'abord.** S'il arrive : `Finished`, le record est gardé et le Recommencer de cet appel est perdu (spec 007, cas limites : au pas de l'arrivée, le jeu attend Recommencer). Sinon, mort, 5 minutes ou Recommencer : `Restarting { 18 }` |
| `Finished` | Attend Recommencer (réponse 40), puis `Restarting { 18 }` |
| `Restarting` | 18 appels, tout est ignoré, l'ancien essai reste lisible. Au 18e : un `Parkour` neuf, `new_attempt = true`, phase `Ready` |
| `Ready` | L'entrée passe par `ready_input`, puis elle est essayée sur une copie du jeu neuf. Si ce pas déplace le stickman (`pos != prev_pos`), la copie devient l'essai : c'était son pas 1, phase `Running`. Sinon la copie est jetée et le jeu reste au pas 0, sans trace. Recommencer ne fait rien |

- **Direction restée tenue pendant la mort** : elle fait repartir le stickman seul dès le 19e appel, chrono compris (pris par le producteur, (P)). Les réponses 37 et 38 ne le disent pas mot pour mot : la 37 parle du « Go », la 38 du « premier mouvement ». Le choix tient dans une seule fonction privée, `ready_input`, qui rend aujourd'hui l'entrée telle quelle. L'autre choix demande aussi un champ de `ParkourSolo` (direction relâchée depuis la mort), suivi pendant `Restarting` ; il est hors du replay et ne touche aucun record.
- `played` rend l'entrée réellement jouée (celle du « Go » peut différer de l'entrée reçue) : l'hôte la donne à l'enregistreur. À `new_attempt`, l'hôte ferme l'enregistrement, en ouvre un autre et remet le fantôme au pas 0. La relance tient en 18 pas, sous les 60 du critère 24. Le « pas » du compte à rebours est un appel de `tick`, pas un pas de `Parkour` : c'est la lecture de la fiche, où le chrono part au premier pas simulé.

### 8. Replays (`sb_replay`, tâche 12, `sim-dev`)

- `PARKOUR_GAME_ID = 3`, `GameSetup::Parkour { course: CourseId }`, `Game::Parkour(Parkour)`, `Game::as_parkour()`. Un joueur exactement : le refus existant `GamePlayerCount { game: 3, expected: 1, got }` (`error.rs:114`).
- **Les 9 octets d'options** : octet 0, le numéro du parcours (`u8`) ; octets 1 à 8, l'empreinte `Course::print` (`u64`, petit-boutiste). À l'écriture, l'empreinte est celle du binaire. La version du format reste 1.
- **Contrôles de contenu**, dans l'ordre, avant tout pas (`GameSetup::decode`, `game.rs:101`) : longueur autre que 9, refus existant `UnexpectedOptionsLength { game: 3, length }` ; numéro inconnu, nouveau `ReplayError::UnknownCourse(u8)`, « parcours N inconnu » ; empreinte différente, nouveau `ReplayError::CoursePrint { course: u8, recorded: u64, expected: u64 }`, « parcours N modifié depuis l'enregistrement (empreinte …, ce build a …) », les deux empreintes en 16 chiffres hexadécimaux (critère 28). `Replay::peek` lit toujours l'en-tête sans ces contrôles.
- **`match` exhaustifs que la variante casse**, à compléter dans la même PR pour que l'espace de travail compile : dans `sb_replay`, ceux de `game.rs`, `describe_header` (`check.rs:153`) et `describe_info` (`verify_tool.rs:131`) ; dans `sb_godot`, `Shown for Game` (`host.rs:89-107` : 1 joueur, `&course().arena`, `player_view()`) et `game_id` (`host.rs:463`). Dans `sb_godot`, des branches minimales seulement : l'affichage du jeu est la tâche 15.
- **Texte de `replay-check` et de `record-verify`** pour le jeu 3, deux lignes à la place de celles des autres jeux : `Jeu : Flow`, puis `Arène : parcours N (nom)`. Les sorties des autres jeux ne changent pas d'un caractère.
- **Temps vérifié** : `verify_replay` et `VerifiedRun` ne changent pas (une partie non finie y réussit, cas limite de la spec). Une fonction nouvelle rejoue et lit le temps dans le jeu final :

```rust
pub struct VerifiedRecord { pub run: VerifiedRun, pub course: CourseId, pub time_ms: i32,
                            pub gates_passed: u8, pub gate_ms: [i32; MAX_GATES] }
pub enum RecordRefusal { Replay(Refusal), NotARecordGame { game: u8 }, NoFinish { status: RunStatus, steps: u32 } }
pub fn verify_record(bytes: &[u8], limits: Limits) -> Result<VerifiedRecord, RecordRefusal>;
```

- **Ordre des refus de `verify_record`** : fichier trop gros (`TooLarge`, avant toute lecture) ; puis `Replay::peek` : si l'en-tête se lit et que le jeu n'est pas le 3, `NotARecordGame`, **avant** le plafond de pas (sinon un long Sabre rendrait `TooLong`) ; puis la lecture complète avec `max_steps` plafonné à `MAX_RUN_STEPS` : format (autre `SIM_VERSION`, parcours inconnu ou modifié), `TooLong`, relecture ; puis point de contrôle faux ou panique ; enfin `NoFinish`, « l'essai n'atteint pas l'arrivée », avec un texte français par statut. Des pas en trop après l'arrivée sont acceptés : l'état est figé, le temps ne bouge pas.
- **`record-verify`** : il lit le jeu par `peek`. Jeu 3 : `verify_record` ; après `Somme finale`, une ligne `Temps : 12,345 s (12345 ms)`. Essai sans arrivée : `Refusé : l'essai n'atteint pas l'arrivée (…)`, statut `VerifyStatus::Refused`, **code de sortie 2** (`verify_tool.rs:39-46`). Autres jeux : rien ne change. Les temps de passage du record viennent de `VerifiedRecord` (critère 32).

### 9. `SIM_VERSION`, empreintes figées, replays figés

- **Une seule montée pour le jeu : 9 vers 10, dans la PR de la tâche 11**, comme le Last Stand (9, décision de Tom du 21/12). La tâche 10 ne monte rien : aucun replay du jeu 3 ne peut exister avant la tâche 12. Aucune somme du bac à sable, du Sabre ni du Last Stand ne change ; leurs fichiers figés portent seulement la nouvelle version. Ensuite, la version monte pour toute règle des points 2 à 5 (ordre du pas, traversée, formule, arrondi, somme, `spikes_hit`) et pour les cas de l'ADR 0022, point 4. Elle ne monte pas pour `ParkourSolo` (hors replay), ni pour `sb_replay`.
- **Ce qui s'ajoute à la procédure** de l'ADR 0002, écrit dans la documentation de la constante (`lib.rs:45-67`) par la tâche 11 puis la tâche 14 :
  1. `FROZEN_PARKOUR_RUN`, `crates/sb_sim/tests/parkour.rs` : essai long sur le parcours de test, joué par un pilote (`crates/sb_sim/tests/parkour/pilot.rs`), sommes et temps figés.
  2. `FROZEN_COURSE_PRINTS` (ADR 0022) : à recopier seulement si un parcours a changé.
  3. Replays figés, réenregistrés par la commande existante `SB_REPLAY_RECORD=1 cargo test -p sb_replay --test frozen_replays` : `parkour-test.sbr` (tâche 12), puis `parkour-N-safe.sbr` et `parkour-N-fast.sbr` par parcours (tâche 14). Leurs temps vérifiés sont figés dans `FROZEN_PARKOUR_TIMES`, que le message d'échec affiche.
  4. La table des temps du créateur (ADR 0022, point 6) : ses lignes ne valent plus après une montée, sans bloquer la CI.
  5. `FROZEN_ROUTE_SUMS`, `crates/sb_sim/tests/parkour_routes.rs` (tâche 14, ajouté le 27/12) : somme finale et empreinte des sommes de tous les pas, pour les deux routes de chaque parcours, à recopier avec les valeurs du point 1, seulement si elles ont changé. Elles ne dépendent ni de `SIM_VERSION` ni de l'empreinte du parcours. Une retouche d'une route, du pilote (`crates/sb_sim/tests/parkour/route.rs`) ou d'un parcours provisoire les change sans montée.

### 10. Ce que Godot lit, et ce qu'il dessine quand rien n'avance

- **Une fois, au lancement** : `Parkour::course()`, soit le nom, `arena` (cadre, blocs, départ, limites), les piques avec leur côté, les points de passage et l'arrivée.
- **À chaque appel de `tick`** : `phase()`, `ParkourSolo::player_view()` et `run_view()` (statut, chrono, temps de passage). L'écart au record est une soustraction de deux `gate_ms`, faite dans `sb_godot`.
- **Quand rien n'avance** (`played` à `None` : compte à rebours, 18 pas, attente, essai fini) : `ParkourSolo::player_view()` rend la vue du jeu avec `prev_pos = pos`, et `interpolated_pos` rend alors `pos` à chaque image, sans vibration. Quand l'appel a joué un pas, elle rend la vue telle quelle : le pas de l'arrivée ou de la mort s'affiche interpolé comme les autres, puis l'appel suivant le fige.
- **Fantôme** : même règle, dans une fonction pure de `sb_godot` testée sans Godot (tâche 18). Vue telle quelle si le fantôme a avancé à cet appel ; `prev_pos = pos` sinon (fantôme arrivé, `GhostStatus::Finished`, ou en attente au pas 0).

### 11. Ce qui reste ouvert pour le versus

`Parkour` reste à un joueur. La fiche (p. 4) fait simuler à chaque joueur son propre parcours : un `Parkour` par machine reste possible. Rien n'est décidé pour : les checkpoints et le retour au checkpoint (mot nouveau du format, mort qui ne finit pas l'essai, donc un mode ou un octet d'option de plus), les 15 s après la première arrivée, la mesure de la « distance parcourue », le compte à rebours commun, la classe A. Tout cela revient à la spec du versus.

### 12. Tests attendus

| Critère | Tâche | Tests |
|---|---|---|
| 20 | 10 | Création sur le parcours de test ; panique à 0 et 2 joueurs ; un dash-saut, un bunnyhop et une accroche donnent les positions du kit seul (`move_player`) **et** des positions figées dans le test, en unités ; taille de l'état ; somme égale à des octets écrits à la main ; chaque champ change la somme (modèles : `sandbox.rs:246` et `328`) ; sommes figées existantes inchangées |
| 21 | 10 | 180 appels sans pas ni mouvement, quelles que soient les entrées ; `phase()` rend `Countdown` jusqu'au 179e appel, `Running` après le 180e, `step()` à 0 ; pas 1 au 181e ; direction tenue : il court ; saut tenu : il saute ; Recommencer ignoré |
| 23 | 10 | Une unité de chevauchement avec des piques en fin de pas tue au pas même, bord à bord non ; un coin de zone frôlé en diagonale en cours de pas ne tue pas ; la glissade passe sous des piques ; les quatre limites à une unité près |
| 24 | 10 | Mort puis 18 appels puis `Ready` ; le jeu neuf est égal (`==`) à `Parkour::new` ; une entrée sans effet ne lance rien et ne laisse aucune trace ; la première entrée qui déplace est le pas 1 ; direction tenue pendant la mort : pas 1 au 19e appel ; Recommencer volontaire identique ; `player_view()` a `prev_pos = pos` dès qu'aucun pas n'est joué, et la vue du jeu au pas de la mort |
| 22 | 11 | Table du point 5 ; ordre gardé sur des `(k, g, d)` tirés à graine fixe ; arrivée à reculons, par le haut d'un segment court, en plein dash, ligne passée en entier en un pas ; résultat en `i32` |
| 25 | 11 | Arrivée et pique au même pas : réussi ; **arrivée et sortie des limites au même pas, par le côté, le haut et le bas : mort** ; **Recommencer au pas de l'arrivée : `Finished`, temps gardé** ; après la fin, `advance` augmente `step` et met `prev_pos = pos`, rien d'autre ; 18 000 pas ; arrivée au pas 18 000 ; `ranking()` |
| 28 | 12 | Aller-retour des 9 octets ; chaque refus du point 8, son texte et son ordre (un Sabre de plus de 18 000 pas rend `NotARecordGame`) ; anciens fichiers relus sans changement ; temps de `verify_record` égal à une simulation directe ; essai mort : code 2 ; sorties de `replay-check` des autres jeux inchangées |
| Contenu | 13 | Par parcours : zones de piques d'au moins 4 px ; aucun bord de bloc à moins de 31 px de l'arrivée ; aucun point de passage à moins de 31 px au-delà de l'arrivée, et, pour une arrivée courte, d'un côté comme de l'autre (P : une ligne courte peut s'aborder des deux côtés) ; chaque bout d'une arrivée courte est au bord des limites, ou pris dans un bloc (faces comprises) qui s'étend sur 31 px de chaque côté de la ligne (H), sinon l'analyseur refuse le parcours ; 3 à 5 points de passage |
| Déterminisme | 11, 14 | `FROZEN_PARKOUR_RUN` ; mêmes valeurs sous Windows et Linux, en debug et en release ; `SyncTestSession` sur `Parkour` |

## Alternatives écartées

- **Compte à rebours et relance dans l'état du jeu, un jeu pour toute la séance** : on perd un seul type à lire. Écartée : Recommencer n'entre pas dans `StepInput`, donc un replay ne saurait pas le rejouer ; il faudrait un dixième octet d'option pour distinguer premier essai et relance (cela rouvre l'ADR 0022) ; un fantôme enregistré après 180 pas d'attente ne s'alignerait pas avec un essai relancé après 18. **Compte à rebours dans Godot** : on perd un type de moins à écrire en Rust ; écartée, c'est une règle, et aucune règle ne vit côté Godot.
- **Joueurs dans un `Vec`, prêts pour 8** : on perd une allocation par clone pour rien ; le versus de la fiche ne met pas les joueurs dans le même état.
- **Traversée par le milieu du corps** : on perd 14 px d'avance sur le dessin, et la lecture de H3. **Traversée dès que la boîte de fin de pas touche la ligne, sans fraction** : on perd la milliseconde de la fiche (un pas vaut 16,7 ms).
- **Fraction exacte sur le trajet réel** (moyenne de deux vitesses, x puis y, arrêt contre un mur) : on perd une formule d'une ligne ; la spec demande l'interpolation, et le test des 31 px écarte le seul cas qui pèse. **Temps en microsecondes ou en fraction de pas gardée dans l'état** : on perd le score Steam direct en `i32` de millisecondes.
- **Piques contrôlées sur tout le trajet dessiné** : on perd « toucher un danger tue » sans exception, et la fiche (p. 1 : « ce qu'on voit soit ce qui compte »). Coût : environ 25 lignes en entiers dans `spikes_hit` (enveloppe du trajet droit de la boîte contre le rectangle, produits en `i64`), 4 à 6 tests, la taille de boîte à fixer quand elle change dans le pas, et une montée de `SIM_VERSION` et des replays figés à refaire si le choix vient après la tâche 11. C'est l'autre choix du (P) du producteur ; le test des 4 px deviendrait inutile.
- **L'arrivée l'emporte aussi sur la sortie des limites** : on perd une règle unique « hors des limites, mort ». Il faudrait lire la hauteur sur la boîte interpolée à l'instant de la traversée (comparaison de deux fractions).
- **Figer le stickman dans Godot** (ne plus interpoler hors de `Running`) : on perd une règle d'affichage côté script ; écartée, `prev_pos = pos` est déjà la convention des autres jeux et de `view.rs`.
- **Points de passage comptés dans n'importe quel ordre** : on perd le bon écart sur un parcours qui repasse au même x. **Arrivée valable seulement après tous les points de passage** : elle réglerait ce cas pour l'arrivée, mais c'est une règle nouvelle, contre la fiche (« de la ligne de départ au drapeau », points « invisibles » qui « affichent l'écart »).
- **`ranking()` à `[1]` pour tout essai terminé** : on perd « classement non vide = arrivée ». **« Premier mouvement » = première entrée non neutre** : on perd une règle plus courte ; Bas ou Saut restés tenus après la mort lanceraient le chrono sur un stickman immobile.
- **Temps ajouté à `VerifiedRun`, ou refus ajouté à `Refusal`** : on perd un seul type de résultat. Écartée : cela change des types de l'ADR 0017 et les littéraux de ses tests ; le fantôme recevrait un refus qu'il ne rend jamais.
- **Module et types nommés `flow`** : on perd le nom de Hugo dans le code ; la spec, ses fichiers et ses tâches disent « parkour ». **Ne pas monter `SIM_VERSION`** : on perd un réenregistrement de moins ; précédent du Last Stand, et le critère 28 le demande.

## Conséquences

- Facile : un replay est un essai et rien d'autre ; le fantôme s'aligne tout seul ; changer le compte à rebours ou la relance ne touche ni un replay ni un record.
- Difficile : deux types à comprendre (`Parkour`, `ParkourSolo`). Après le premier record, toute retouche des points 3 à 5 remet les records à zéro.
- La tâche 10 porte le jeu et `ParkourSolo`. Si elle dépasse la demi-journée : deux PR, 10a (`Parkour`, critères 20 et 23) puis 10b (`ParkourSolo`, critères 21 et 24). Les tâches 11 et 12 ne dépendent que de 10a.
- Écart avec la lettre du critère 28 : le temps vérifié passe par `verify_record`, pas par `verify_replay`, pour garder le cas limite « une partie non finie réussit ».

## Questions

**Tranché par le producteur à la place de Tom (25/12/2026)** (difficile à défaire, ou change ce que vit le joueur)
1. Un essai = un jeu, et le compte à rebours, les 18 pas et l'attente hors de l'état et du replay (`ParkourSolo`) : **oui**. Après les premiers records, revenir en arrière change le contenu de tous les replays.
2. La définition du temps (bord de la boîte tourné vers la ligne, interpolation sur x seul, formule du point 5) : **oui**. La changer plus tard monte `SIM_VERSION` et remet les records à zéro.

**Pris, réversible** (Tom peut les changer sans rien casser)
- Noms : module `games::parkour`, types `Parkour`, `ParkourSolo`, `RunStatus`, `RunView`. Tâche 10 en deux PR (10a, 10b) si elle dépasse la demi-journée.
- `SIM_VERSION` 10 dans la PR de la tâche 11, une seule montée pour le jeu.
- `verify_replay` inchangé ; temps par `verify_record` ; `RecordRefusal` enveloppe `Refusal`. Lignes `Jeu : Flow` et `Arène : parcours N (nom)` dans les deux outils.
- La graine reste dans l'état et dans la somme, l'hôte passe 0 ; l'empreinte du parcours n'entre pas dans la somme de l'état.
- Limites (H) : état de 256 octets au plus ; zones de piques d'au moins 4 px ; aucun bord de bloc à moins de 31 px de l'arrivée. Entrée par le haut ou le bas d'un segment court : comptée en fin de pas, sans fraction.

**Pris en provisoire (P), à corriger par Hugo** (détails à régler en jouant ; à reporter dans `docs/decisions-jour.md`)
- Après une relance, le « premier mouvement » est la première entrée qui déplace le stickman. Autre choix : la première touche, même sans effet.
- Au « Go », tout bouton tenu compte comme appuyé au premier pas : saut (réponse 37), et par extension dash et Action. Autre choix : seuls la direction et le saut.
- Regard au départ : à droite, comme partout. Autre choix : vers le premier point de passage, ou écrit dans le fichier du parcours (format numéro 2).
- Points de passage comptés dans l'ordre : un point manqué n'affiche plus d'écart pour les suivants. Autre choix : chaque point compte seul.
- Arrivée et sortie des limites au même pas : mort, par les quatre côtés (la réponse 39 ne parle que de la pique). Autre choix : réussi.
- Arrivée courte dépassée en diagonale par-dessus un bout, en cours de pas : pas comptée (point 4). Autre choix : compter tout le trajet, pour suivre à la lettre la réponse n° 30 (« toute traversée compte ») ; il change `crossing`, donc `SIM_VERSION` et les records.
- Pendant les 18 pas, le stickman reste là où il est mort ; au bout des 5 minutes, relance comme après une mort. Autre choix : retour immédiat au départ.

**Pris par le producteur (P), à confirmer par Hugo** (changent les règles ou le ressenti ; l'architecte les avait laissés en questions et recommandait l'autre choix)
- **Direction restée tenue pendant la mort** : le stickman repart seul au bout de 0,3 s, et le chrono avec lui. Les réponses 37 et 38 ne le disent pas mot pour mot. Autre choix : il faut relâcher puis appuyer de nouveau ; on meurt presque toujours une direction tenue, et ce choix laisse décider de son départ. Coût du changement : la fonction `ready_input` et un champ de `ParkourSolo` (direction relâchée depuis la mort), rien dans les replays.
- **Coin de pique frôlé en diagonale au milieu d'un pas** : il ne tue pas, seule la boîte de fin de pas compte. Cela peut se voir sur un écran rapide. Autre choix : tout le trajet dessiné tue (coût dans « Alternatives écartées »). Après la tâche 11, changer ce choix monte `SIM_VERSION` et refait les replays figés ; dès qu'il existe des records (tâche 17), il les efface aussi.

**Pour Hugo** : aucune autre question. Répondu par les sources : un raccourci qui évite des points de passage compte (fiche, p. 3) ; l'avant du corps franchit la ligne (question H3) ; la mort par le haut suit les limites du parcours (Tom, 17/12). Rien n'est attendu de Hugo avant son retour, début janvier 2027 ; ses 3 descriptions de parcours ne sont plus sûres pour le 31/12, et les tâches 10 à 12 tournent sur le parcours de test.

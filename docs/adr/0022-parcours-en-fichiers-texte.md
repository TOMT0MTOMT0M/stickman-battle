# 0022 : Parcours en fichiers texte

- Statut : Accepté par le producteur à la place de Tom (25/12/2026), sur une délégation de Tom que le producteur rapporte ; points (P) à confirmer par Hugo à son retour (spec 007, tâche 8)
- Date : 2026-12-25
- Décideurs : Tom (tech lead), Hugo pour les questions de design listées en bas

## Contexte

Le jalon 5 demande 3 parcours de Flow (spec 007, critères 20 à 28 et 32 à 34). Les 3 descriptions de Hugo, avec des schémas, étaient prévues pour le 31/12/2026. Hugo est absent jusqu'au début de janvier 2027 : cette date n'est plus sûre, elles viendront à son retour, sans nouvelle date promise. La tâche 9 (analyseur) et la tâche 13 (transcription) ont besoin d'un format fixé avant. Déjà tranché, non rouvert ici : 3 fichiers texte dans le dépôt, compilés dans le jeu et couverts par `SIM_VERSION` (Tom, T5) ; blocs et piques immobiles seulement ; arrivée en ligne verticale ; 3 à 5 points de passage ; limites de mort écrites dans le parcours ; un parcours peut dépasser un écran en hauteur ; l'analyseur refuse un fichier faux en donnant la ligne ; jeu numéro 3 ; un classement par `SIM_VERSION` et par état du parcours (T7).

Contraintes lues dans le code : `sb_sim` est `no_std` avec `alloc`, sans flottant ni `HashMap`, et `unsafe_code` y est interdit (`Cargo.toml`). Une arène est une constante `&'static Arena` et l'état n'en garde que le numéro (ADR 0006, section 4). `Rect` a un minimum inclus et un maximum exclu, et deux boîtes bord à bord ne se chevauchent pas (`geom.rs`). Le replay de référence (`crates/sb_sim/tests/reference_replay/arena.txt`) est le précédent pour un format texte : un mot puis des champs, `#` en début de ligne pour un commentaire.

## Décision

### 1. Le format

Fichiers : `crates/sb_sim/courses/test.txt` d'abord (parcours de test, `id 255`), puis `1.txt`, `2.txt`, `3.txt`, un par PR de la tâche 13. Texte UTF-8. Format numéro 1.

- **Unité** : le px de simulation, en entiers (le stickman debout fait 96 px). L'analyseur multiplie par 256 (ADR 0002). La spec dit les limites de mort « en unités » : le fichier les écrit en px, la conversion suffit. Origine libre, x vers la droite, y vers le bas. Les rectangles s'écrivent comme `Rect` : `x0 y0` inclus, `x1 y1` exclu.
- **Lignes** : un élément par ligne, un mot puis ses champs, séparés par des espaces ou des tabulations. Les lignes vides sont ignorées. Une ligne dont le premier caractère utile est `#` est un commentaire. Pas de commentaire en fin de ligne (même règle que le replay de référence). Fins de ligne `\n` ou `\r\n`, au choix.
- **Entiers** : un `-` facultatif, puis 1 à 6 chiffres. Ni `+`, ni point, ni hexadécimal.
- **Ordre** : les trois lignes d'en-tête d'abord, dans l'ordre du tableau. Ensuite, ordre libre. L'analyseur **trie** les `solid` et les `spikes` (par `x0`, `y0`, `x1`, `y1`) : leur ordre dans le fichier n'a aucun effet. L'ordre des `gate` est gardé : c'est l'ordre de passage.

| Ligne | Combien | Sens | Dans l'empreinte |
|---|---|---|---|
| `course 1` | 1, en premier | Numéro du format | non |
| `id N` | 1, en deuxième | Numéro du parcours, 1 à 255 (H). Il va dans les options du replay | non |
| `name texte` | 1, en troisième | Nom affiché, 1 à 40 caractères (H), jusqu'à la fin de la ligne | non |
| `frame x0 y0 x1 y1` | 1 | Zone que la caméra peut montrer (`Arena::frame`) | non |
| `bounds x0 y0 x1 y1` | 1 | Limites de mort, les quatre côtés (`Arena::bounds`) | oui |
| `start x y` | 1 | Milieu des pieds au départ (`Arena::spawn`) | oui |
| `solid x0 y0 x1 y1` | 0 à 1 000 | Bloc plein de tous les côtés | oui |
| `spikes x0 y0 x1 y1 côté` | 0 à 1 000 | Zone mortelle. `côté` = `up`, `down`, `left` ou `right` : le sens des pointes, pour le dessin seulement | le rectangle oui, le côté non |
| `gate x y0 y1` | 0 à 5 | Point de passage : segment vertical en `x`, de `y0` à `y1`, dans `bounds` | oui |
| `finish x y0 y1` | 1 | Arrivée : segment vertical en `x`, de `y0` à `y1`, dans `bounds` | oui |

- **Limites (H, valeurs techniques)** : chaque entier entre −100 000 et 100 000 px, soit 25 600 000 unités. La différence de deux coordonnées vaut au plus 51 200 000, quarante fois sous la limite d'un `i32`. Un parcours de 45 s à 864 px/s fait moins de 39 000 px. 4 096 lignes au plus, 200 octets par ligne.
- **Mort par le haut** : les limites sont un rectangle complet. Un parcours où l'on peut sauter au-dessus de l'écran met le haut de `bounds` plus haut que `frame`. Aucune règle nouvelle : c'est `Arena::is_out`.
- **Arrivée et points de passage** : ils sont bornés par `bounds`, pas par `frame`, car on peut être vivant au-dessus de l'écran. Un segment plus court que `bounds` laisse passer au-dessus ou au-dessous sans compter. Sauf demande de Hugo, la transcription les trace donc du haut au bas de `bounds` (critère 22 : toute traversée compte, par le haut aussi).
- **Points de passage** : l'analyseur en accepte de 0 à 5 (les essais de la tâche 9 n'en ont pas besoin). Un test de contenu exige 3 à 5 pour les parcours de Hugo.
- **Caméra** : le fichier ne donne que `frame`. Le suivi, vertical compris, reste dans Godot (tâche 15).
- **Version du format** : elle monte quand un mot s'ajoute ou change de sens (dangers mobiles, point de passage horizontal).
- **Checkpoints de la course à plusieurs** (fiche, p. 3) : ils ne sont pas dans le format 1, car la spec 007 les renvoie à une spec à part. Un `gate` ne sert qu'à l'écart avec le record.

Exemple complet. **Exemple, pas un parcours de Hugo.** Un sol, une fosse de 160 px avec des piques au fond, une dalle basse à passer en glissade, puis un vide de 140 px sous un plafond où s'accrocher.

```
# Exemple pour l'ADR 0022. Pas un parcours de Hugo.
course 1
id 255
name Exemple
frame 0 0 2400 897
bounds 0 -600 2400 897
start 120 781
solid 0 781 800 797
solid 800 881 960 897
spikes 800 857 960 881 up
solid 960 781 1500 797
solid 1100 693 1260 709
solid 1440 489 1700 505
solid 1640 781 2400 797
gate 700 -600 897
gate 1300 -600 897
gate 1800 -600 897
finish 2300 -600 897
```

### 2. Quand l'analyse a lieu, et le lien avec `Arena`

- **L'analyse a lieu à la compilation, dans un script de build de `sb_sim`** (`build.rs`, le premier de la crate). Il lit une liste fixe de fichiers, les analyse et écrit des constantes Rust dans `OUT_DIR`. `sb_sim` les inclut. Un fichier faux arrête la compilation avec le nom du fichier, la ligne et la règle : il n'existe alors aucun binaire à donner à un joueur.
- **La liste commence avec le seul parcours de test.** Chaque PR de la tâche 13 ajoute un fichier, sa ligne dans la liste et sa variante de `CourseId`. La compilation ne dépend donc jamais d'un parcours qui n'existe pas encore.
- **Un seul analyseur**, `crates/sb_sim/src/course/text.rs`. Il n'utilise que `core` et `alloc` et aucun type du reste de la crate. Le script de build l'inclut par `#[path]`, la crate l'inclut comme module. `Checksum` est `pub(crate)` : le module **recopie** FNV-1a (deux constantes et une boucle) et la taille du corps (28 × 96 px). Un test de la crate contrôle l'égalité avec `Checksum`, `BODY_WIDTH` et `BODY_HEIGHT`.
- **Pas de code mort** : `parse`, `print` et leurs types sont `pub` et exportés par la crate (un outil de contrôle pourra s'en servir). Si le script de build n'utilise pas tout, un `#[allow(dead_code)]` sur sa seule ligne `mod`, avec sa raison. Les garde-fous (`check-no-floats.sh`) lisent tous les `.rs` de `crates/sb_sim` : ils couvrent aussi le script.
- **`Arena` et `ArenaId` ne changent pas** (ADR 0006 reste intact, comme l'ADR 0015 l'a voulu). Un type nouveau vit à côté :

```rust
// crates/sb_sim/src/course/text.rs
pub struct CourseError { pub line: u32, pub kind: CourseErrorKind }   // un cas par refus du point 3
pub fn parse(text: &str, expected_id: u8) -> Result<CourseText, CourseError>;   // valeurs en unités
pub fn print(course: &CourseText) -> u64;                             // empreinte, point 4
// crates/sb_sim/src/course.rs
#[repr(u8)] pub enum CourseId { Test = 255 }   // puis One = 1, Two = 2, Three = 3 (tâche 13)
pub struct Gate { pub x: i32, pub top: i32, pub bottom: i32 }
pub struct Spikes { pub zone: Rect, pub side: Side }
// `arena` porte frame, solids, spawn et bounds : le kit et Godot les lisent déjà.
pub struct Course { pub name: &'static str, pub print: u64, pub arena: Arena,
                    pub spikes: &'static [Spikes], pub gates: &'static [Gate], pub finish: Gate }
impl CourseId { pub fn data(self) -> &'static Course; pub fn from_number(n: u8) -> Option<CourseId>; }
```

- **Hors de l'état cloné à chaque pas** : tout le parcours (blocs, piques, points de passage, arrivée, limites, départ, cadre, nom, empreinte). L'état du jeu ne garde que `CourseId`, un octet, écrit dans la somme comme le numéro d'arène.
- **Ce qui empêche un parcours fautif d'arriver chez un joueur** : la compilation échoue ; la CI rejoue les tests de l'analyseur et les replays figés de chaque parcours (tâche 14) ; le parcours est dans le binaire, le joueur ne peut pas le changer ; un replay d'un autre état du parcours est refusé (point 4).

### 3. Les refus (tâche 9 : un test par refus)

L'analyseur s'arrête au premier refus et donne sa ligne (la première ligne porte le numéro 1). Il lit de haut en bas (refus 1 à 15), puis contrôle les absences (16), puis les règles entre éléments (17 à 24), dans cet ordre. Pour une absence, la ligne est la dernière du fichier (0 si le fichier est vide). Pour une règle entre éléments, c'est la ligne de l'élément fautif.

1. Caractère interdit : marque d'ordre d'octets, ou caractère de contrôle autre que la tabulation.
2. Ligne de plus de 200 octets (H).
3. Plus de 4 096 lignes (H).
4. La première ligne utile n'est pas `course 1` (absente, autre mot, autre numéro de format).
5. La deuxième n'est pas `id N`, avec N de 1 à 255 (H).
6. `id` différent de celui que la liste attend pour ce fichier (ligne de `id`).
7. La troisième n'est pas `name` suivi de 1 à 40 caractères (H).
8. Premier mot inconnu.
9. Mauvais nombre de champs pour ce mot (un commentaire en fin de ligne tombe ici).
10. Champ qui n'est pas un entier écrit comme au point 1.
11. Côté de piques autre que `up`, `down`, `left`, `right`.
12. Entier hors de −100 000 à 100 000 (H).
13. Rectangle vide ou inversé (`x0 >= x1` ou `y0 >= y1`), segment vide ou inversé (`y0 >= y1`).
14. Ligne unique répétée (`frame`, `bounds`, `start`, `finish`), ou mot d'en-tête après l'en-tête.
15. Trop d'éléments (H) : le 1 001e `solid`, le 1 001e `spikes`, le 6e `gate`.
16. Il manque `frame`, `bounds`, `start` ou `finish` (dans cet ordre).
17. Un `solid` ou un `spikes` dépasse de `frame` (H : la règle vient des tests des arènes, pas d'une fiche).
18. Un `gate` ou `finish` dépasse de `bounds`. Pile sur le bord est accepté : `x` de `x0` à `x1` de `bounds` compris, `y0` et `y1` entre les `y0` et `y1` de `bounds` compris.
19. Départ : la boîte debout (28 × 96 px, pieds en `start`) dépasse de `frame` ou de `bounds`.
20. Départ : la boîte chevauche un `solid`.
21. Départ : la boîte chevauche un `spikes`.
22. Départ : pas posé. Aucun `solid` n'a son dessus à la hauteur des pieds en passant sous la boîte.
23. Départ : la boîte touche un `gate` ou `finish`. « Touche » : le `x` du segment est entre les deux bords de la boîte, bords compris, et les hauteurs ont au moins une unité en commun (bout à bout en hauteur ne compte pas).
24. Arrivée : un bout de `finish` n'est pas fermé. Fermé : au bord de `bounds`, ou pris dans un `solid` (faces comprises) qui s'étend sur au moins 31 px de chaque côté de la ligne (H, ADR 0023, points 4 et 12). Un seul bloc doit suffire : deux blocs jointifs ne ferment pas un bout (P).

Hors de l'analyseur, dans le script de build, sans numéro de ligne : fichier illisible ou qui n'est pas en UTF-8.

### 4. L'empreinte du parcours

- **Calcul** : FNV-1a 64 bits, celui de la somme de contrôle (ADR 0002), sur le **contenu analysé** et non sur le texte. Entiers en unités, en petit-boutiste, dans cet ordre : un octet `1` (numéro du calcul), `bounds`, `start`, le nombre de `solid` (`u32`) puis chacun, trié, le nombre de `spikes` puis chaque rectangle, trié, le nombre de `gate` puis chacun (`x`, `y0`, `y1`) dans l'ordre du fichier, `finish`. Aucun flottant.
- **Sans effet sur l'empreinte** : fins de ligne, espaces, lignes vides, commentaires, `name`, `frame`, côté des piques, ordre des lignes `solid` et `spikes`. **Avec effet** : toute valeur qui change la simulation, et l'ordre des `gate`.
- **Pourquoi trier** : lu dans `collision.rs`, l'ordre des blocs ne change aucun résultat (`sweep` garde le plus petit écart, `corner_shift` le plus grand recouvrement, `detect_surfaces` fait un « ou »). Les constantes générées sont triées elles aussi : même empreinte, mêmes constantes, sans s'appuyer sur cette lecture.
- **Où elle va** : le script de build l'écrit dans `Course::print`. Les options du replay du jeu 3 font 9 octets : le numéro du parcours (`u8`), puis l'empreinte (`u64`). À la lecture, un parcours inconnu ou une empreinte différente de celle du binaire est un refus avant tout pas, avec les deux empreintes dans le texte (critère 28). La version du format de l'ADR 0008 reste 1. Les records locaux et le classement prennent la clé (`SIM_VERSION`, numéro, empreinte) (T7).
- **`SIM_VERSION` monte** quand l'empreinte d'un parcours du dépôt change, quand la conversion ou le calcul de l'empreinte change, et quand une règle de contact change (T5 : le parcours est couvert par la version). Un test fige l'empreinte de chaque parcours (`FROZEN_COURSE_PRINTS`) ; son message d'échec dit de monter la version et de suivre la procédure. Comme aujourd'hui, c'est la relecture qui voit la montée.
- **`SIM_VERSION` ne monte pas** pour ce qui est sans effet sur l'empreinte, pour un réglage de médaille (point 6), ni pour un parcours ajouté : aucun replay existant n'est touché.
- **Exception pour les parcours provisoires** (tranchée par le producteur le 26/12/2026, (P) à confirmer par Hugo) : tant que les parcours 1, 2 et 3 sont provisoires (`docs/specs/007-parcours-provisoires.md`), les retoucher ne monte pas `SIM_VERSION`. On recopie seulement leur empreinte dans `FROZEN_COURSE_PRINTS` et, si une route rencontre la retouche, les sommes de cette route dans `FROZEN_ROUTE_SUMS` (`crates/sb_sim/tests/parkour_routes.rs`).
  - Pourquoi c'est sûr : l'empreinte refuse déjà un replay fait sur un ancien tracé, avant tout pas (`GameSetup::decode` rend `ReplayError::CoursePrint`). Les replays des autres jeux et des autres parcours restent lisibles.
  - Fin de l'exception, au premier des trois : les parcours de Hugo arrivent, Flow se joue en ligne, ou un classement en ligne existe. La règle normale reprend alors.
  - Pourquoi le jeu en ligne y met fin : la carte échangée en ligne porte `SIM_VERSION`, pas l'empreinte du parcours. Sans montée, deux joueurs au tracé différent ne seraient pas refusés, et leurs parties divergeraient.
  - Pas concernés : le parcours de test (`id 255`), la conversion, le calcul de l'empreinte et les règles de contact. Ils montent toujours la version.

### 5. Les piques

- La zone mortelle est le **rectangle écrit** dans la ligne `spikes`, aligné sur les axes. Le dessin des pointes (Godot) tient dans ce rectangle.
- Le contact est celui du critère 23 et de l'ADR 0003, point 4 : la **boîte du corps** (28 × 96 px debout, 28 × 48 en glissade) **chevauche** la zone, au sens de `Rect::overlaps`. Bord à bord ne compte pas, comme pour un bloc. Une zone de piques n'est pas solide.
- Le moment du contrôle dans le pas, et l'ordre avec l'arrivée (« arrivée et pique au même pas : réussi »), reviennent à l'ADR 0023. Repère pour lui (corrigé le 25/12 avec l'ADR 0023) : le plus grand déplacement en un pas n'est pas celui du dash à plat (1 600 px/s, 26,7 px) mais celui d'un dash-saut avec correction de coin, 6 827 + 1 024 = 7 851 unités (30,7 px) sans direction tenue, 7 808 (30,5 px) avec : c'est plus que la largeur du corps (28 px), donc, sur x, un contrôle sur la boîte en fin de pas peut sauter une zone de moins de 2,7 px de large, ce que couvre le test de contenu « zones d'au moins 4 px » de l'ADR 0023 (point 3) ; sur y (26,7 px au plus, boîte de 48 px au moins), il n'en saute aucune. En diagonale, il peut manquer le coin d'une zone que la boîte n'a frôlé qu'en cours de pas : l'ADR 0023 (point 3) l'accepte, en choix (P) du producteur.

### 6. Les temps de médaille et le temps du créateur

- **Hors du fichier de géométrie, hors de l'empreinte, hors de `sb_sim`.** Régler une médaille ne change ni une somme, ni une empreinte, ni `SIM_VERSION` : aucun record n'est touché.
- **Une table Rust dans `sb_replay`**, à côté de `verify_replay` : par parcours, le temps du créateur en millisecondes, avec la `SIM_VERSION` et l'empreinte sur lesquelles il a été couru. Les trois médailles se calculent en entiers depuis ce temps (+10 %, +25 %, +50 %, au centième vers le haut : Hugo, réponse 42 et série 2, n° 31).
- Une ligne de la table ne vaut que pour sa version et son empreinte. Après un réglage, le parcours n'a plus de temps du créateur tant que Hugo ou Tom n'a pas recouru. Le jeu ne montre alors aucune médaille (P, pris par le producteur, à confirmer par Hugo). La CI ne bloque pas en attendant. Proposition (P), question ouverte de la spec 007 : ce temps vient d'un replay rangé dans le dépôt, et un test contrôle que la table dit le temps vérifié de ce replay.
- **Codé (27/12/2026)** : `crates/sb_replay/src/creator.rs`. `creator_time_ms(course)` rend le temps en millisecondes (`i32`, comme `verify_record`), ou rien. Une ligne porte aussi le nom de son replay. Le test lit l'en-tête du replay de **chaque** ligne, périmée ou non : version, parcours et empreinte doivent être ceux de la ligne, sinon une ligne neuve mal recopiée passerait pour périmée. Il rejoue ensuite le replay des lignes qui valent encore. Il refuse aussi un autre temps, un replay absent ou refusé, un temps nul ou négatif, et deux lignes valables pour un parcours. Une montée de `SIM_VERSION` ou une retouche ne bloque pas la CI : la ligne et son replay vieillissent ensemble. Le replay d'une ligne périmée reste dans le dépôt : on garde les deux, ou on retire les deux (tranché par le producteur, 27/12/2026).
- **Rangement (P)** : les replays du créateur vont dans `crates/sb_replay/creator_times/`, à part des replays figés de `tests/data/`, qui se réenregistrent par une commande : une course de Hugo ou de Tom ne se refait qu'à la main. Le dossier naîtra avec le premier replay.
- **Reste à faire** : la table livrée est **vide**, donc aucun parcours n'a de temps du créateur. Hugo ou Tom court chaque parcours, puis on ajoute sa ligne (marche à suivre dans le commentaire de la table, depuis le record local du jeu). Conseil : attendre un tracé définitif ; une course sur un tracé provisoire est acceptée, et se périme à la première retouche. Aucun test ne sait qui a couru : c'est à la relecture de le voir. Les médailles se calculent côté écran (spec 007, tâche 16), à brancher sur `creator_time_ms`.

## Alternatives écartées

- **Format, grille de caractères** (un caractère par case) : on perd un fichier qui se lit comme un dessin. Écartée : les blocs font 16 px d'épaisseur dans les arènes, un parcours fait plus de 10 000 px de long, et une grille impose un pas à tous les éléments.
- **Format, RON, TOML ou JSON avec `serde`** : on perd un analyseur déjà écrit. Écartée : dépendances nouvelles dans une crate `no_std` aux versions figées, et le numéro de ligne d'un refus de règle resterait à faire.
- **Analyse au lancement d'un texte embarqué par `include_str!`** : on perd un mécanisme sans script de build. Faisable : `Box::leak` donne un `&'static` sans `unsafe`. Écartée par T5 (des constantes compilées, comme les arènes) et par les ADR 0002 et 0006 : l'état garderait une référence obtenue à l'exécution au lieu d'un numéro, et chaque jeu créé (fantôme, vérification) analyserait et laisserait fuir un parcours. Un binaire compilé sans lancer les tests pourrait aussi partir avec un fichier faux.
- **Analyse en `const fn`** : on perd le script de build. Écartée : un refus à la compilation ne saurait pas donner la ligne simplement, et le même analyseur doit rendre un `Result` aux tests.
- **Fichier Rust généré et commité, gardé à jour par un test** : on perd une source unique. Écartée de peu : deux fichiers à synchroniser par parcours. C'est le repli si Tom ne veut pas de script de build.
- **Parcours ajoutés à `ArenaId`, champs nouveaux dans `Arena`** : on perd le bac à sable lancé sur un parcours. Écartée : cela modifie un ADR accepté et donne aux arènes du Sabre et du Last Stand des champs sans sens pour elles.
- **Empreinte du texte brut** : on perd un calcul d'une ligne, qui voit tout changement. Écartée : Windows et Linux n'ont pas les mêmes fins de ligne dans un dépôt git, et un commentaire corrigé effacerait les records. **SHA-256** au lieu de FNV : on perd la résistance à un faux fabriqué exprès. Écartée : une dépendance ou un algorithme à écrire, alors que le replay lui-même ne protège pas de la triche (ADR 0008).
- **Garder l'ordre des blocs du fichier dans l'empreinte** : on perd une prudence qui ne demande aucun tri. Écartée : ranger les lignes d'un fichier effacerait les records sans rien changer au jeu.
- **Piques en triangles exacts** : on perd un contact qui suit le dessin. Écartée : calcul nouveau à prouver en entiers, alors que le critère 23 demande le contact de la boîte.
- **Médailles dans le fichier du parcours, hors empreinte** : on perd un seul fichier par parcours. Écartée : un diff du fichier ne voudrait plus dire « les records repartent à zéro ».

## Conséquences

- Facile : Hugo et Tom relisent un parcours dans un diff ; un fichier faux ne compile pas ; `Arena`, le kit et le dessin des blocs servent tels quels.
- Difficile : il faut recompiler pour essayer un changement (accepté, T5). `sb_sim` gagne un script de build. Chaque retouche de géométrie monte `SIM_VERSION` (sauf l'exception du point 4 pour les parcours provisoires) : elle remet à zéro les records des 3 parcours et périme les replays de tous les jeux.
- Les tâches 9 à 12 travaillent sur le parcours de test (`id 255`), marqué comme tel, jamais proposé au joueur.
- **Ce dont l'ADR 0023 dépendra** : état réduit à `CourseId` et création du jeu ; moment du contrôle des piques et des limites dans le pas ; définition d'une traversée de `finish` et de `gate` (quel point du corps, formule du temps, ordre des points de passage) ; regard au départ ; noms des erreurs de replay pour les 9 octets d'options ; ajout de `FROZEN_COURSE_PRINTS` et des replays figés des parcours à la procédure de `SIM_VERSION` ; lecture de `Course` par Godot, une fois au lancement ; nom du module.

## Ce que Hugo doit donner pour chaque parcours

Toutes les mesures sont en **px de simulation** : le stickman debout fait 96 px de haut (à l'écran il en fait 130, ADR 0003). Un pas dure 1/60 s. À faire avec Claude et un schéma, pour chacun des 3 parcours :

- [ ] Le numéro (1, 2 ou 3), le nom, et la durée visée (environ 20, 30 et 45 s, fiche p. 4).
- [ ] Un schéma avec une échelle : des cotes en px, ou « 1 carreau = tant de px ».
- [ ] Chaque bloc : où il est, sa largeur, sa hauteur.
- [ ] Chaque zone de piques : son rectangle, et de quel côté sortent les pointes.
- [ ] Le départ : sur quel bloc, à quel endroit.
- [ ] L'arrivée : où est la ligne. Elle va de tout en haut à tout en bas, sauf si Hugo donne un haut et un bas.
- [ ] 3 à 5 points de passage, numérotés dans l'ordre : des lignes verticales, comme l'arrivée.
- [ ] Les limites de mort (jusqu'où on tombe avant de mourir, et si sortir par le haut ou par les côtés tue) et ce que la caméra a le droit de montrer (souvent tout le dessin).
- [ ] Les deux routes tracées sur le schéma : la sûre, et la rapide avec les endroits qui demandent bunnyhop, dash-saut et passage au plafond (fiche p. 4).

Repères utiles. « Calculé » : refait à la main sur les formules de `movement.rs` et de l'ADR 0002, sol plat, retour à la hauteur de départ, **à vérifier en jeu**.

| Repère | Valeur | Source |
|---|---|---|
| Corps | 28 × 96 px debout, 28 × 48 en glissade | ADR 0003, point 4 ; `player.rs` |
| Un écran | un peu moins de 1 418 × 798 px | ADR 0003, point 2 |
| Hauteur d'un saut | marche de 199 px au plus en un saut, 359 px avec le double saut pris au sommet ; viser 190 et 340 | ADR 0002 (sommets à 199,85 et 359,88 px, jamais 200 ni 360) |
| Plafond où s'accrocher | dessous à 295 px du sol au plus (96 + 199) ; viser 276, la valeur de l'arène de test, prouvée par un test. Accroche de 60 pas (1 s) à 380 px/s : 380 px au plus | `arena.rs` ; `movement.rs` |
| Course | 540 px/s, soit 9 px par pas ; 864 px/s au plus en bunnyhop | `movement.rs` |
| Dash | 240 px en 9 pas (0,15 s), recharge de 90 pas (1,5 s) | ADR 0002 ; `movement.rs` |
| Saut en courant, 540 px/s | calculé : bouton tenu, 46 pas (0,77 s) et 414 px ; bouton tapé, 43 pas (0,72 s) et 387 px. Vide franchi : environ 440 px bord à bord au mieux (414 + 28 de corps), sans délai de grâce | gravité 3 200 px/s², réduite à 1 600 pendant 6 pas au sommet si le bouton est tenu |
| Saut à 864 px/s | calculé : 619 px tapé, 662 px tenu, direction tenue | 43 et 46 pas à 14,4 px |
| Dash-saut depuis le sol | calculé : 845 px tapé, 888 px tenu, comptés depuis le saut, direction tenue | départ à 1 600 px/s, freiné de 20 px/s par pas jusqu'à 864 |
| Double saut pris au sommet, 540 px/s | calculé : 621 px tapé (69 pas, 1,15 s), 648 px tenu (72 pas, 1,2 s) | sauts de 1 131 puis 1 012 px/s |
| Saut mural | calculé : 172 px de haut, 80 px d'écart imposé pendant 8 pas (0,13 s) | 1 050 px/s vers le haut, 600 vers l'extérieur |
| Passage bas | entre 48 et 96 px de haut : glissade obligatoire (72 px dans l'arène de test) | `arena.rs` |
| Épaisseur d'un bloc | 16 px dans les arènes ; pris en provisoire (P) quand le schéma ne la dit pas | `arena.rs` |
| Longueur à la course simple | 10 800 px en 20 s, 16 200 en 30 s, 24 300 en 45 s | 540 px/s × durée |
| Série de bunnyhops, saut de glissade, délai de grâce | à mesurer | |

## Questions

**Tranché par le producteur à la place de Tom (25/12/2026)** (difficile à défaire, ou change ce que vit le joueur)
1. Un script de build dans `sb_sim` : **oui**. Repli si besoin : fichier généré commité.
2. `SIM_VERSION` monte à chaque retouche d'un parcours (T5 à la lettre), sauf l'exception du point 4 pour les parcours provisoires. Cela remet à zéro les records des 3 parcours, périme aussi tous les replays du bac à sable, du Sabre et de Last Stand, et demande tout le réenregistrement de l'ADR 0002 (replay de référence, parties longues figées, replays figés de `sb_replay`). **Gardé au prototype**, les retouches regroupées en une montée ; à revoir avant les 8 parcours de la sortie.

**Pris, réversible** (Tom peut les changer sans rien casser)
- Limites (H) : 100 000 px, 1 000 blocs, 1 000 zones de piques, 5 points de passage, 4 096 lignes, 200 octets par ligne, nom de 40 caractères. À resserrer après mesure.
- Table des temps du créateur dans `sb_replay`, remplie depuis un replay rangé dans le dépôt (le point (P) de la spec 007). Codée, encore vide (point 6).
- Le parcours de test (`id 255`) reste dans le binaire après l'arrivée des 3 parcours, absent du choix du joueur : les replays figés des tâches 10 à 12 en dépendent.

**Pris en provisoire (P), à corriger par Hugo** (détails à régler en jouant ; chacun est dans `docs/decisions-jour.md`)
- L'arrivée et les points de passage vont du haut au bas des limites de mort. Autre choix : un haut et un bas donnés par Hugo ; on peut alors passer au-dessus sans arrêter le chrono.
- Un point de passage dans une montée reste une ligne verticale. Autre choix : une ligne horizontale, donc un mot nouveau et le format numéro 2.
- La zone mortelle est tout le rectangle des piques. Autre choix : une zone plus petite que le dessin.
- Un bloc sans épaisseur cotée sur le schéma fait 16 px, comme dans les arènes. Autre choix : la valeur que Hugo donne.

**Pris par le producteur (P), à confirmer par Hugo** (changent les règles ou le ressenti ; la tâche 16 n'attend plus Hugo)
- « Ajustés après les tests » : seul le temps du créateur se règle à la main ; les trois médailles en découlent (+10 %, +25 %, +50 %, réponse 42). Autre choix : régler chaque médaille, ou les pourcentages, parcours par parcours.
- Après un réglage du parcours : aucune médaille tant que le créateur n'a pas recouru. Autre choix : garder les anciennes médailles, marquées comme anciennes.

**Pour Hugo** (prise en (P) par le producteur : Hugo confirme ou change)
1. La durée visée (20, 30, 45 s) est-elle celle de la route sûre ou de la route rapide ? Pris en (P) : la route sûre. Les trois parcours provisoires sont dessinés dessus (`docs/specs/007-parcours-provisoires.md`). Hugo ne l'a pas encore validé ; s'il choisit la route rapide, leur longueur est à revoir (tâche 13).

# 0017 — Fantôme et rejeu de vérification dans `sb_replay`

- Statut : Proposé (écrit en autonomie le 19 décembre 2026, à valider par Tom ; complète l'ADR 0008, lui aussi Proposé, sans le modifier)
- Date : 2026-12-19
- Décideurs : Tom (tech lead). Aucune décision de game design ici : Hugo n'a rien à trancher dans cet ADR.

## Contexte

Le jalon 5 (spec 007, pas encore validée) demande des fantômes et des records vérifiés « par relecture des entrées » (GDD, p. 29). Seule la piste technique de la spec part avant sa validation (tâches 1 à 6, critères 1 à 19) : `sb_replay` apprend à lire un replay **à côté** d'une partie et à le rejouer pour rendre un résultat recalculé ou la raison du refus. L'ADR 0008 a fixé le fichier et laissé deux sujets au jalon 5 : la validation des records et le sort des replays après un changement de `SIM_VERSION`. Cet ADR donne le mécanisme des deux, pas la règle : il fixe les interfaces que les tâches 2 à 6 codent, et il fait foi là où il s'écarte du bloc de signatures de la spec (écarts listés plus bas).

Lu dans le code le 19 décembre 2026 (`crates/sb_replay/src`, `crates/sb_godot/src/replaying.rs`, `Cargo.toml`) :

- `Replay::from_bytes` enchaîne trois étapes : structure (`RawReplay::parse`, privé), empreinte du fichier, contenu (`validate`, où se trouve le refus `ReplayError::SimVersion`). Rien de public ne s'arrête après la deuxième : la version d'un vieux fichier n'est connue que par l'erreur. `same_rules` est publique et n'est appelée que par son test.
- Les textes français des refus sont deux fonctions privées de `check.rs` (`describe_replay_error`, `describe_playback_error`). Le pont les retrouve en découpant la sortie de `check_replay_bytes` sur la ligne qui commence par « Refusé ».
- `Playback<G>` possède le replay et le jeu, avance d'un pas (`advance`), rend `game() -> &G`. Il n'a ni pas cible ni retour au pas 0, et une panique de `MiniGame::advance` le traverse. Plafond `MAX_PLAYBACK_STEPS` : 5 184 000 pas (24 h). `play_back` rend « identique » ou l'écart, aucun résultat.
- Aucun `catch_unwind` dans `sb_replay`. Le pont en a un par boucle (`game_loop.rs`, `online_loop.rs`, `replaying.rs`). Le workspace n'a pas de profil `panic = "abort"`.
- La lecture garde en mémoire jusqu'à 16 fois la taille du fichier avant les contrôles de contenu (une plage d'un fichier qui annonce 0 joueur : 2 octets lus, 32 en mémoire). Lu dans `format.rs`, non mesuré.
- `sb_replay` ne dépend que de `sb_sim`, interdit `unsafe`, et ses binaires sont trouvés dans `src/bin/` sans ligne dans `Cargo.toml`. `SIM_VERSION` vaut 3, `FORMAT_VERSION` 1.

## Décision

Trois ajouts à `sb_replay`, tous par-dessus `Playback` : une lecture de l'en-tête seul, un type de refus unique, et un rejeu gardé contre les paniques dont se servent le lecteur de fantôme et la vérification. Il n'y a qu'**une** implémentation du pas rejoué et de la comparaison des points de contrôle : `Playback::advance`.

### 1. En-tête seul : `Replay::peek`

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayInfo {
    pub format_version: u16, pub sim_version: u32, pub game: u8, pub options: Vec<u8>,
    pub players: u8, pub seed: u64, pub step_count: u32, pub checkpoint_interval: NonZeroU16,
}
impl Replay { pub fn peek(bytes: &[u8]) -> Result<ReplayInfo, ReplayError>; }
```

- `peek` fait exactement les deux premières étapes de `from_bytes` : structure entière (plages et points de contrôle compris), puis empreinte du fichier. Il rend les champs **tels qu'ils sont écrits**, sans aucun contrôle de contenu : version de simulation, jeu, options, nombre de joueurs et bits d'entrée ne sont pas jugés.
- Garantie, à tester sur tout fichier : `peek` et `from_bytes` rendent la même erreur pour un refus de structure ou d'empreinte ; si `peek` réussit et que `from_bytes` refuse, c'est un refus de contenu ; si `from_bytes` réussit, les champs de `peek` sont ceux du `Replay`.
- `format_version` vaut toujours `FORMAT_VERSION` aujourd'hui : une autre version est refusée (`UnknownFormatVersion`), sa structure étant inconnue. Le champ existe pour le jour où deux versions se liront.
- `same_rules(info.sim_version)` devient la question publique « ce build peut-il rejouer ce fichier ? ». `from_bytes` garde son refus `SimVersion { recorded, expected }`, à la même place et avant tout pas. `peek` ne décide rien : ce que devient un record ou un fantôme d'une autre version est décidé par Hugo et Tom (voir « Décisions de Hugo (20/12) » plus bas : le classement repart à zéro, l'ancien temps reste marqué « ancienne version »).
- Coût : le fichier est lu en entier (temps et mémoire proportionnels à sa taille). À l'appelant de borner la taille d'un fichier qui ne vient pas de lui.

### 2. Refus unique : `Refusal`

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits { pub max_bytes: usize, pub max_steps: u32 }
impl Limits { pub const UNLIMITED: Limits; } // usize::MAX octets, MAX_PLAYBACK_STEPS pas

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    TooLarge { bytes: usize, max: usize },
    Format(ReplayError),
    TooLong { steps: u32, max: u32 },
    Playback(PlaybackError),
    Diverged(Divergence),
    Panicked { step: u32, message: String },
}
impl Refusal { pub fn message_fr(&self) -> String; }
impl ReplayError { pub fn message_fr(&self) -> String; }
impl PlaybackError { pub fn message_fr(&self) -> String; }
```

- **Enveloppe, pas conversion à plat.** `ReplayError` et `PlaybackError` ne changent pas (variantes, `Display` anglais, valeurs). `Refusal` les contient, avec `From` pour les deux et pour `Divergence`, `Display` en anglais et `std::error::Error` comme les autres erreurs de la crate.
- **Ordre des contrôles**, le même pour le fantôme et la vérification, et l'ordre des variantes ci-dessus : (1) `bytes.len() > max_bytes` → `TooLarge`, avant de lire un octet ; (2) `Replay::from_bytes` → `Format`, dont l'autre `SIM_VERSION` ; (3) nombre de pas `> max_steps` → `TooLong`, avant tout pas ; (4) création de la relecture → `Playback` ; (5) pendant les pas → `Diverged` ou `Panicked`. Un `max_steps` au-dessus de `MAX_PLAYBACK_STEPS` n'élargit rien : le plafond de 24 h reste, et rend `Playback(TooManySteps)`.
- **`Limits` n'a pas de `Default`** et `sb_replay` ne fixe aucune valeur pour un fichier reçu d'ailleurs : ces valeurs attendent Tom (T12). `UNLIMITED` n'ajoute aucune limite à celle qui existe déjà ; il sert à l'outil et à un fichier que le joueur a écrit lui-même. Les tests donnent leurs propres valeurs.
- **Textes français publics.** Les textes de `check.rs` passent, sans changer d'un caractère, dans `ReplayError::message_fr` et `PlaybackError::message_fr` ; les deux fonctions privées de `check.rs` deviennent des délégations. `Refusal::message_fr` rend le texte de l'erreur contenue, et pour les nouvelles variantes :
  - `TooLarge` : « fichier de {bytes} octets, la limite est de {max} octets » ;
  - `TooLong` : « replay de {steps} pas, la limite est de {max} pas » ;
  - `Diverged` : « écart au point de contrôle {index + 1} (pas {step}) : somme de l'état {obtenue:016x}, attendue {attendue:016x} ; empreinte des pas {obtenue:016x}, attendue {attendue:016x} » ;
  - `Panicked` : « la simulation s'est arrêtée sur une erreur au pas {step} ({message}) ».
  Un texte est une raison sans préfixe ni point final ; l'appelant écrit « Refusé : » devant. Ce sont des textes d'outil : ce que lit un joueur dans un menu n'est pas décidé ici.
- **`replay-check` ne change pas d'un caractère.** `src/bin/replay-check.rs`, `tests/replay_check.rs` et les tests de `check.rs` ont un diff vide ; dans `check.rs`, seul le corps des deux fonctions privées change. Avant de déplacer les textes, la tâche 2 ajoute un test qui fige le texte exact de chacune des 16 variantes du format et des 4 de la relecture, recopié du code actuel et placé hors de `check.rs` (dans `tests/` ou `error.rs`) : les tests existants ne comparent mot pour mot que quelques-uns d'entre eux.

### 3. Lecteur de fantôme : `Ghost`

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GhostStatus { Running, Finished, Diverged(Divergence), Failed { step: u32, message: String } }
impl GhostStatus { pub fn refusal(&self) -> Option<Refusal>; } // Diverged et Failed seulement

impl Ghost<Game> {
    pub fn from_bytes(bytes: &[u8], limits: Limits) -> Result<Self, Refusal>;
    pub fn from_replay(replay: Replay) -> Result<Self, Refusal>; // replay déjà lu : plafond de 24 h seul
}
impl<G: MiniGame> Ghost<G> {
    pub fn new(replay: Replay, game: G) -> Result<Self, Refusal>; // conditions de Playback::new
    pub fn replay(&self) -> &Replay;
    pub fn step(&self) -> u32;
    pub fn total_steps(&self) -> u32;
    pub fn status(&self) -> &GhostStatus;
    pub fn game(&self) -> Option<&G>;
    pub fn advance_to(&mut self, step: u32) -> &GhostStatus;
    pub fn rewind(&mut self);
    pub fn simulated_steps(&self) -> u64; // pas simulés depuis la création, pour les tests
}
```

- **À côté de la partie.** Un `Ghost` est une valeur de l'appelant. Il possède son replay et son propre jeu, ne prend aucune référence à la partie en cours (ni durée de vie, ni pointeur partagé), n'entre dans l'état d'aucun `MiniGame` : le rollback ne le sauvegarde pas, aucune somme ne le contient, `sb_sim` ne le connaît pas. Il n'a pas d'horloge : il ne connaît que des numéros de pas, donnés par l'appelant. Quel numéro lui donner (départ, compte à rebours, relance) est une règle du jeu et n'est pas décidé ici.
- **`advance_to(n)`** vise `min(n, total_steps())`. Si la cible est après `step()`, il joue exactement les pas manquants. Si elle est avant, il équivaut à `rewind()` puis `advance_to(n)`. Il ne plafonne pas le travail d'un appel : c'est l'appelant qui cadence.
- **`rewind()`** remet le fantôme au pas 0 sans relire les octets ni recopier les plages : le fantôme garde un clone du jeu au pas 0 et repart de lui. Les points de contrôle sont recomparés à chaque passage : un écart est détecté au plus tard au point de contrôle suivant, et le fantôme s'arrête alors. Entre deux points, `game()` peut donc montrer jusqu'à `intervalle − 1` pas que le fichier n'atteste pas encore ; l'appelant qui veut une garantie vérifie d'abord le fichier avec `verify_replay` (question 5).
- **Statuts.** `Diverged` et `Failed` sont définitifs : on crée un autre fantôme.

| Statut | `step()` | `game()` | `advance_to` vers l'avant | `rewind()`, ou `advance_to` vers l'arrière |
|---|---|---|---|---|
| `Running` | pas joués | l'état après ces pas | joue | retour au pas 0, puis joue |
| `Finished` | nombre de pas | l'état du dernier pas, tenu | rien | retour au pas 0, `Running` (`Finished` si 0 pas) |
| `Diverged` | pas de l'écart | l'état de ce pas | rien | rien |
| `Failed` | dernier pas entier | `None` | rien | rien |

- **Panique contenue.** Chaque pas rejoué passe par une seule fonction privée qui appelle `Playback::advance` sous `catch_unwind(AssertUnwindSafe(..))`. Après une panique, le jeu à moitié calculé est **détruit**, pas seulement caché (ADR 0002) ; le replay est gardé, `total_steps()` répond encore. Le crochet de panique du processus n'est pas touché : le message s'écrit toujours sur la sortie d'erreur. `Failed` porte le pas qui a paniqué, soit le dernier pas entier plus un (`Playback::advance` n'a pas encore avancé son compteur), et le texte.
- **Ce que le fantôme rend à l'affichage** : le jeu rejoué, rien d'autre. Pour un `Ghost<Game>`, ce sont les lectures existantes (`as_sandbox()` puis `view(slot)`, `as_sabre()` et ses vues), tous les emplacements d'un replay à plusieurs joueurs étant lisibles. Qui est dessiné, avec quelle couleur, quelle opacité, et ce qu'on montre après `Finished`, `Diverged` ou `Failed` appartient à la piste design (décisions de Hugo du 20/12 plus bas : un seul fantôme, couleurs, reste à l'arrivée).
- **Construction.** `Ghost` contient un `Playback<G>`. `Playback` gagne une seule méthode, `into_replay(self) -> Replay`, pour repartir sans copie ; rien d'autre n'y change et ses tests passent tels quels.
- **Coût**, calculé à partir des types, à mesurer au critère 19. Mémoire : le replay décodé (par plage, 32 octets plus 10 par joueur, contre 2 plus 2 par joueur dans le fichier ; 24 octets par point de contrôle) et deux états du jeu, le courant et celui du pas 0, chacun sous le plafond de 4 Ko de l'ADR 0002. Temps : un pas de fantôme coûte un pas de simulation et une somme de l'état ; un `rewind()` coûte un clone ; un retour au pas `n` coûte un clone et `n` pas. L'ADR 0008 donne « quelques millisecondes » pour 3 600 pas ; ce chiffre n'a pas été remesuré.

### 4. Rejeu de vérification : `verify_replay`

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedRun { pub header: Header, pub steps: u32, pub final_state: u64, pub ranking: Vec<u8> }

pub fn verify_replay(bytes: &[u8], limits: Limits) -> Result<VerifiedRun, Refusal>;
pub fn verify_replay_with<G: MiniGame>(replay: Replay, game: G) -> Result<(VerifiedRun, G), Refusal>;
```

- Le fichier est rejoué **en entier**, par le même rejeu gardé que le fantôme. `header` et `steps` sont lus dans le fichier. `final_state` est `checksum()` du jeu après le dernier pas (du jeu au pas 0 pour un replay de 0 pas) et `ranking` est `ranking()` de ce jeu : **aucune valeur de résultat n'est lue dans le fichier**, pas même le dernier point de contrôle. Une partie non finie donne un classement vide, et c'est un succès.
- Refus, sans panique quels que soient les octets, dans l'ordre du point 2 : fichier trop gros ; fichier malformé ou abîmé (l'erreur de `from_bytes`, inchangée) ; autre `SIM_VERSION` (`Format(SimVersion { .. })`, avant tout pas, sans essayer de rejouer avec d'autres règles) ; trop de pas ; point de contrôle faux (`Diverged`, avec son pas, sans résultat partiel) ; panique (`Panicked`). La garde couvre la création du jeu, les pas et les deux lectures finales.
- `verify_replay_with` est la forme générique, comme `play_back_with` : elle sert aux tests (un jeu qui panique au pas `k`) et rend aussi le jeu final. Le temps vérifié d'un Parkour s'ajoutera à la tâche 12 ; sa forme dépend de T6 et n'est pas décidée ici.
- Ce que la vérification prouve : ces entrées, avec ce tirage et ces règles, donnent ce résultat. Elle ne prouve pas qu'un humain les a jouées : un fichier fabriqué mais cohérent est accepté, avec le résultat de ses entrées (limite de l'ADR 0008, admise par le GDD, p. 29).

### 5. Outil `record-verify`

`cargo run -p sb_replay --bin record-verify -- <fichier.sbr>`, un seul argument, limites `Limits::UNLIMITED`. Comme pour `replay-check`, la logique est dans la bibliothèque (`record_verify(args) -> VerifyReport { status, text }`, `VerifyStatus::{Verified, Diverged, Refused, Usage}`) et le binaire ne fait qu'écrire.

| Code | Cas | Sortie |
|---|---|---|
| 0 | vérifié | standard |
| 1 | écart à un point de contrôle | erreur |
| 2 | tout autre refus, fichier illisible compris | erreur |
| 3 | mauvais usage | erreur |

Les codes sont ceux de `replay-check` ; la sortie standard ne porte qu'un résultat vérifié. Texte, une ligne par élément : `Fichier`, puis, si `peek` réussit, `Version de la simulation`, `Jeu`, `Arène`, `Joueurs`, `Pas` ; puis `Résultat : vérifié`, `Classement : 1, 2` (la place de chaque emplacement, dans l'ordre ; `aucun` s'il est vide) et `Somme finale : {:016x}`, ou `Refusé : {message_fr}`. Le jeu et l'arène portent les mots de `replay-check` quand le format accepte le fichier, leur numéro sinon : pour `sabre-sim2.sbr`, l'outil affiche la version 2 et le refus avec les deux versions. `replay-check` n'est pas modifié et garde son rôle (« se rejoue à l'identique ») ; `record-verify` rend ce que la simulation calcule.

### 6. Ce que cette piste ne fait pas

- Pas de « record » : sans Parkour, il n'y a ni arrivée ni temps. Le résultat vérifié se limite au classement et à la somme finale du bac à sable et du Sabre.
- Aucune modification de `sb_sim`, de `sb_godot`, de `sb_net` ni du format : `FORMAT_VERSION` reste à 1, `SIM_VERSION` à 3, les quatre fichiers figés ne sont ni modifiés ni réenregistrés. Le pont garde sa relecture F6, son découpage de la sortie de `replay-check` et sa propre garde ; il migrera dans la piste design.
- Aucune nouvelle valeur figée, aucune étape de plus dans la procédure de `SIM_VERSION`. Aucune dépendance nouvelle, `Cargo.lock` inchangé.
- Aucun test à l'horloge réelle : le fantôme n'a pas d'horloge. La mesure du critère 19 lit une durée pour l'afficher, sans rien affirmer dessus : aucun résultat de test n'en dépend.

### Qui code quoi

| Tâche | Contenu |
|---|---|
| 2 | `ReplayInfo`, `Replay::peek`, `Limits`, `Refusal`, les trois `message_fr`, le test qui fige les textes |
| 3 | `Playback::into_replay`, le rejeu gardé, `GhostStatus`, `Ghost` |
| 4 | `VerifiedRun`, `verify_replay`, `verify_replay_with`, sur le rejeu gardé de la tâche 3 |
| 5 | `record_verify`, `VerifyReport`, `VerifyStatus`, `src/bin/record-verify.rs` |
| 6 | Tests de non-régression et mesure (critères 14, 15, 17 à 19) |

## Décisions de Hugo (20/12/2026)

Hugo a répondu aux questions H11 à H14 et H18 de la spec 007 (réponses 44 à 47 et 51 de `reponses-hugo-104.md`). Elles ne changent ni les interfaces ni le format de cet ADR ; elles fixent ce que la piste design en fait. Hugo appelle le jeu de course « Flow ».

- **Un seul fantôme** à la fois, choisi par le joueur ; par défaut son record (réponse 44) ; sans record perso, le meilleur temps des potes, et aucun fantôme s'il n'y en a pas (2e série, n° 27 ; le record du monde n'existe pas au prototype). `Ghost` reste une valeur de l'appelant : l'appelant en tient un seul.
- **Couleurs** (réponse 45, **remplacée le 20/12 par la 2e série, n° 15**) : son record et celui d'un pote prennent la couleur du joueur à qui ils appartiennent, en transparence ; le record du monde est gris neutre avec une petite couronne ; plus de blanc ni de doré. Pas de fantôme « créateur » (n° 32). Ni `Ghost` ni la simulation ne portent de couleur (voir « Ce que le fantôme rend à l'affichage ») : le choix est côté Godot.
- **Le fantôme reste à l'arrivée** (réponse 46) : c'est le statut `Finished` qui tient « l'état du dernier pas » (tableau des statuts), sans changer de comportement.
- **Après un réglage ou un changement de version** (réponse 47) : le classement repart à zéro et l'ancien temps reste dans le profil, marqué « ancienne version ». Le replay d'une autre `SIM_VERSION` reste refusé avant tout pas (`Format(SimVersion { .. })`) : on ne garde donc que le **temps**, jamais un fantôme rejouable. `peek` sert à lire la version d'un ancien fichier pour la marque « ancienne version » ; il ne rejoue rien. Tant que le profil n'existe pas, ce temps est gardé sans être montré (2e série, n° 28, A).
- **Record non vérifié caché** (réponse 51) : un fichier dont `verify_replay` rend un `Refusal`, ou dont le temps recalculé diffère du score annoncé, n'est jamais affiché ni utilisé comme fantôme. Cela répond à la question 5 plus bas pour le comportement visible, sans imposer le type (le choix d'un `Ghost` créé seulement depuis un `VerifiedRun` reste à Tom).
- **Prototype : seulement le classement des potes** (réponse 48) ; le record du monde, défaut du fantôme sans record perso, n'existe donc pas encore ; sans record perso, on montre le meilleur temps des potes, sinon aucun fantôme (2e série, n° 27 ; trou de la spec 007 réglé).

## Écarts avec le bloc de signatures de la spec 007

- `ReplayInfo` gagne `checkpoint_interval` : l'en-tête est rendu en entier.
- `Refusal::Panicked` et `GhostStatus::Failed` portent le pas et le texte ; `GhostStatus::refusal()` relie les deux types.
- `VerifiedRun` porte `header: Header` au lieu de `setup` et `players` : la graine en fait partie.
- Ajouts sans lesquels les critères 3, 8 et 13 ne se testent pas : `Ghost::new` et `verify_replay_with` (un jeu de test ne se crée pas d'après un en-tête), `simulated_steps()`. Ajouts de confort : `Ghost::from_replay`, `Ghost::replay`, `Limits::UNLIMITED`.
- Critère 6, lu ainsi : après `Diverged`, `rewind()` ne fait rien.

## Alternatives écartées

- **Étendre `Playback` au lieu d'un type `Ghost`** (pas cible, retour au pas 0 et garde dans `Playback`) : on perd un type en moins. Écartée, car contenir une panique oblige `game()` à rendre une `Option`, ce qui casse `game() -> &G` et `into_game()`, dont se servent le pont (`PlaybackSession::game`), les tests figés de `sb_replay` et un test de `sb_net`, que cette piste ne doit pas toucher.
- **Garder des états sauvegardés tous les K pas pour reculer** : on perd le retour rapide à un pas quelconque ; reculer d'un seul pas coûte un rejeu depuis le pas 0. Écartée, car le seul retour demandé est le pas 0 (critère 4), qu'un clone règle, et que des états en plus demandent leurs propres tests. À reprendre sous la même interface si un lecteur doit reculer souvent : un fantôme piloté par un numéro de pas qui recule à chaque rollback en aurait besoin.
- **Recréer le jeu d'après l'en-tête à chaque retour** : on perd un état en mémoire en moins. Écartée, car un jeu de test générique ne se recrée pas d'après un en-tête.
- **Mettre le fantôme dans le pont**, comme la relecture F6 : on perd l'horloge et la garde déjà écrites là-bas. Écartée, car la vérification a besoin du même rejeu gardé dans l'outil et dans `sb_net` (réception d'une entrée de classement), qui ne peuvent pas dépendre de `sb_godot`.
- **Mettre le fantôme dans l'état du jeu** : on perd un fantôme juste par construction sous rollback. Écartée, car le replay serait cloné à chaque pas et compté dans la somme, et qu'un fantôme n'est pas une règle.
- **Un `Refusal` à plat, ou un texte seul** : on perd un seul `match`. Écartée, car il faudrait recopier vingt variantes et les tenir à jour, et qu'un texte ne se teste pas par cas.
- **Lire l'en-tête sans vérifier l'empreinte** (ses 28 octets et les options, sans le reste du fichier) : on perd une lecture en temps constant. Écartée, car un fichier abîmé rendrait une fausse version sans le dire.
- **Ne comparer les points de contrôle qu'au premier passage du fantôme** : on perd une somme par pas en moins. Écartée tant que la mesure ne le demande pas.

## Conséquences

- Facile : le même fichier sert de replay, de fantôme et de preuve ; un refus a un seul type et un seul texte, lisible sans découper une sortie ; un vieux fichier dit sa version ; tout se teste sans Godot, sans Steam et sans horloge.
- Difficile : deux lecteurs pas à pas coexistent (la relecture F6 du pont et `Ghost`), avec deux gardes et deux copies du texte d'une panique, jusqu'à la migration du pont.
- Coût non mesuré : un retour en arrière vers un pas `n` rejoue `n` pas dans un seul appel. Sans conséquence pour un retour au pas 0.
- Risque accepté : la garde ne contient qu'une panique qui déroule la pile. Un profil `panic = "abort"`, un dépassement de pile ou une boucle sans fin dans la simulation ne sont pas contenus. Le pont dépend déjà de la même condition.
- Risque accepté : `Limits::UNLIMITED` laisse vérifier 24 h de pas. Tant que T12 n'est pas tranchée, rien dans la crate ne protège d'un fichier reçu d'ailleurs ; aucun code ne reçoit encore de tel fichier.
- Cet ADR s'appuie sur l'ADR 0008, encore Proposé : un changement du format le rouvrirait.

## Questions ouvertes

Pour Tom :

1. **Limites (T12).** Quelles valeurs de `Limits` pour un fantôme téléchargé et pour un record local, et où sont-elles écrites ? D'ici là : pas de `Default`, `UNLIMITED` pour l'outil.
2. **ADR 0008 (T13).** Il est encore Proposé et tout ceci en dépend : le valides-tu ?
3. **Textes dans `check.rs`.** Les textes français déménagent vers les types d'erreur et `check.rs` délègue (sortie identique, fichier touché). Préfères-tu un `check.rs` intact, dont on ne changerait que la visibilité de deux fonctions ?
4. **Code de sortie d'une panique.** 2 comme les autres refus, ou un code à part, puisque c'est notre bogue et pas celui du fichier ?
5. **Vérifier avant de montrer.** La spec demande qu'un fantôme reçu ne soit montré qu'après `verify_replay` (critère 39). Le type doit-il l'imposer (un `Ghost` ne se crée qu'à partir d'un `VerifiedRun`), ou la règle reste-t-elle chez l'appelant ?

Pour Hugo : rien de nouveau. Il a répondu le 20/12 à H11 à H14 et H18 (spec 007, « Décisions de Hugo (20/12/2026) » ci-dessus), puis aux trous 1 à 7 dans la 2e série (n° 15, 16, 27 à 32) ; ceux qui restent sont dans la spec 007.

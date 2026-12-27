# 007 — Jalon 5 : Parkour et records

> **Nom du jeu (Hugo, 20/12)** : Hugo appelle ce jeu de course **« Flow »**. Les phrases nouvelles de cette spec disent « Flow » ; le titre, le nom du fichier, les identifiants et le nom de module restent « parkour » tant que l'ADR du jeu n'en décide pas autrement (aucun renommage ici).

> **Statut** : écrite en autonomie le 19 décembre 2026 par l'architecte. **Validée par Tom le 19 décembre 2026**. **Hugo a répondu le 20 décembre 2026** aux questions H1 à H18 (réponses 34 à 51 de `reponses-hugo-104.md`) et confirmé le point S2 (réponse 52) : les choix y sont marqués « (Hugo, 20/12) » et les questions plus bas portent sa réponse. Il reste des trous écrits comme questions ouvertes (section « Trous après les réponses de Hugo »). Exception décidée par Tom : le jalon 4 n'est pas « fini » (les règles du Roi attendent Hugo), on prépare quand même le jalon 5. Seule la **piste technique** (tâches 1 à 6, `sb_replay` seulement, aucune décision de game design) peut partir avant la validation. Tout le reste attend la validation de cette spec et les réponses de Hugo. Aucun choix provisoire n'est pris à sa place : un critère qui dépend d'une question ouverte est marqué « attend Hn » ou « attend Tn » et n'est pas codé avant la réponse. Les « attend Hn » de H1 à H18 sont levés par les réponses de Hugo du 20/12. Les trous 1 à 7 sont tranchés par la 2e série (n° 15, 16, 27 à 32, `docs/questions/2026-12-20-reponses-hugo-serie2.md`) : seuls les points restés ouverts, en fin de section « Trous », subsistent.

## But

Le joueur court seul sur 3 parcours, bat son record, court contre le fantôme d'un essai enregistré et compare ses temps à ceux de ses potes dans un classement Steam : c'est le « fini quand » du jalon 5 (« 3 parcours, record solo, fantômes, classement Steam » ; test : « concours de records entre potes », `docs/gdd/Equipe outils et jalons.pdf`, p. 3). Côté dev, `sb_replay` apprend deux choses qui ne dépendent d'aucune règle : lire un replay comme un fantôme, à côté de la partie en cours, et rejouer un replay pour rendre un résultat vérifié ou la raison du refus.

Sources (page entre parenthèses) :

- `docs/gdd/Fiches du prototype.pdf` : « Parkour chrono », p. 3 et 4, **seule source des règles** ; conventions (60 pas, unités, boutons, « Recommencer (record solo) et Pause sont des touches de menu à part »), p. 1.
- `docs/gdd/Equipe outils et jalons.pdf` : jalon 5 et jalon 6, p. 3 ; compte développeur Steam « à créer au moment de la démo, pas avant », p. 1.
- `docs/gdd/Stickman Battle - Game Design Document.pdf` : code couleur, danger rouge-orangé et objectif jaune (p. 2 et 3) ; scrolling permis pour le parkour, chrono en haut (p. 3) ; écran Solo et ses trois classements (p. 4) ; « relance instantanée » en solo (p. 6) ; mode Record solo (p. 7) ; « Records et classements » (p. 8) ; fiche du jeu version GDD, « Flow », choix du fantôme (p. 15) ; classe réseau A (p. 27) ; classements Steam « avec un fichier attaché à chaque entrée », replays et fantômes (p. 28) ; triche : « la vérification des records par relecture des entrées suffit au début » (p. 29) ; contenu du prototype : « pas encore de […] classement mondial » (p. 29).
- `docs/guide-de-style.md` : fantômes semi-transparents, HUD de Flow, maquette 06 (« un seul fantôme à la fois, choisi par le joueur et seulement en solo (Hugo), à 35 % d'opacité »).
- `docs/questions/2026-12-17-contradictions.md` : S1 et S2 (réponses provisoires, Hugo peut les changer) ; points tranchés par Tom : « limites de mort écrites dans l'arène, en unités », « classement Steam : suivre le jalon 5, tester tôt ce que permet l'app 480 ». `docs/recherches-2026-12.md` : les classements de l'app 480 sont « publics et pollués ». `docs/decisions-jour.md` : outils F5 et F6, plafond de 24 h à la relecture.
- ADR 0002, 0003, 0004, 0005, 0006, 0008 (Proposé), 0012 (Proposé) ; specs 002 et 006 (forme et vocabulaire).
- Documentation Steamworks des classements (lue le 19 décembre 2026) et code de `steamworks` 0.13.1 dans le registre local de Cargo (lu le même jour, hors du dépôt) : voir le tableau ci-dessous.

**Nom du jeu.** La fiche dit « Parkour chrono », le GDD (p. 8 et 15) et le guide de style « Flow ». **Hugo, 20/12 : le jeu s'appelle « Flow ».** Cette spec garde le nom de la fiche dans ses fichiers et identifiants ; le nom du module est choisi par l'ADR du jeu.

Vocabulaire : celui des specs 002 et 006 (pas, somme, empreinte, entrées tirées). Un **essai** est une course du départ à l'arrivée ou à la mort. Un **record** est le meilleur temps d'un joueur sur un parcours, avec le replay de cet essai. Un **fantôme** est l'affichage d'un essai enregistré, rejoué à côté de la partie en cours, sans contact. Le **résultat vérifié** est ce que la simulation calcule en rejouant un replay, par opposition au résultat **annoncé** (le score écrit dans un classement). **(H)** sur une limite chiffrée marque une valeur technique de test, à resserrer après mesure ; ce n'est jamais une valeur de jeu.

### Ce que le jeu fait aujourd'hui

| Sujet | Aujourd'hui | Où |
|---|---|---|
| Jeux | Bac à sable (1 à 8 joueurs, sans règles) et Sabre (2 joueurs). Pas de Parkour. Le Roi n'est pas codé (ADR 0015 Proposé, numéro de jeu 2 réservé par la spec 006). | `sandbox.rs`, `games/sabre.rs`, `sb_replay/src/game.rs` |
| Arènes | Trois constantes Rust (`frame`, `solids`, `spawn`, `bounds`). Ni danger, ni ligne de départ, ni arrivée, ni point de passage, ni fichier texte. Une piste de 4 000 px avec une caméra qui suit existe pour les tests. | `arena.rs`, `sb_godot/src/view.rs` |
| Mort | Sortir de `bounds` renvoie au départ au pas même, état du premier pas. Aucun danger. | `sandbox.rs` |
| Temps | Aucun chrono, aucune arrivée. `ranking()` est vide pour le bac à sable. Le contrat `MiniGame` ne rend qu'un classement, pas un temps. | `lib.rs` (ADR 0006) |
| Replays | Format `.sbr`, enregistreur, relecture pas à pas avec points de contrôle (`Playback<G>` : `advance`, `game`, `verdict`). Le fichier ne contient ni temps ni classement. | `sb_replay`, ADR 0008 |
| Autre `SIM_VERSION` | **Déjà refusée** : `Replay::from_bytes` rend `ReplayError::SimVersion { recorded, expected }` avant tout pas (contrôle de contenu, après la structure et l'empreinte). Message français avec les deux versions dans `replay-check` (code 2) et dans la relecture en jeu. Testé sur un vrai fichier de la version 2 (`sabre-sim2.sbr`). | `format.rs`, `check.rs`, `tests/format.rs`, `tests/frozen_replays.rs`, `sb_godot/src/replaying.rs` |
| Ce qui manque à ce refus | Lire l'en-tête seul (la version d'un vieux fichier n'est connue que par l'erreur) ; `same_rules` n'est appelée que par son test ; le texte français du refus est privé à `check.rs`, et la relecture en jeu le retrouve en découpant la sortie de `replay-check` ; rien ne dit ce que deviennent un record ou un fantôme après un changement de version (ADR 0008 : « à décider au jalon 5 »). | `lib.rs`, `check.rs`, `replaying.rs` |
| Relecture en jeu | F5 écrit la partie depuis son pas 0, F6 rejoue le dernier fichier **à la place** de la partie, sur sa propre horloge. | `recording.rs`, `replaying.rs` |
| Fantôme | Rien : aucun lecteur ne tourne à côté d'une partie, aucun retour au pas 0 sans tout recréer. | — |
| Vérification | `replay-check` dit « identique », l'écart ou le refus. Il ne rend aucun résultat. | `check.rs` |
| Steam | Transport seulement, derrière la feature `steam`, app 480. Le client Steam vit dans le socket d'un duel. Aucun classement. | `sb_net/src/transport/steam/`, ADR 0012 |
| `steamworks` 0.13.1 | Enveloppe : trouver ou créer un classement, envoyer un score (`i32`, jusqu'à 64 `i32` de détails), télécharger des entrées (monde, autour du joueur, amis), partager un fichier du Cloud (`SteamFile::share`). **N'enveloppe pas** `AttachLeaderboardUGC`, `UGCDownload` ni `UGCRead` (présents dans les liaisons de `steamworks-sys` 0.13.0), et `LeaderboardEntry` ne rend pas le fichier attaché. | registre local, `user_stats.rs`, `remote_storage.rs` |

### Le temps, sans flottant

La fiche (p. 3) mesure le temps « à la milliseconde » et demande, quand le stickman franchit l'arrivée entre deux images, « la fraction d'image exacte ». Contraintes pour `sb_sim` (ADR 0002) :

- Un pas vaut 1 000/60 ms, qui n'est pas entier : le temps ne se compte pas en « pas × 16,7 ». Il se calcule en entiers, à partir d'un nombre de pas pleins et d'une fraction de pas écrite comme un rapport de deux entiers (des longueurs en unités de 1/256 px), avec un `i64` pour les produits et un seul arrondi.
- Dans un pas, le déplacement n'est pas une ligne droite à vitesse constante (moyenne de deux vitesses, collisions axe par axe). « Fraction exacte » ne peut donc désigner qu'une interpolation entre la position de début et de fin de pas (`prev_pos`, `pos`). L'ADR du jeu l'écrit.
- Le rapport dépend de la forme de l'arrivée (H3), l'arrondi de T4. **Cette spec ne fige pas la formule.**
- Le temps doit tenir dans un `i32` : c'est le type d'un score Steam.

## Hors périmètre

- Jalon 6 : lobby à code, menus, enchaînement des jeux, points, barème, podium, écran des règles. Ici, un lancement et des touches provisoires (ok, Hugo, 20/12, réponse 50 : « Recommencer » = R au clavier, Y à la manette).
- Flow à plusieurs (2 à 8) : checkpoints, mort qui renvoie au checkpoint, touche de retour au checkpoint, 15 s pour finir, classement à la distance, joueur déconnecté, format « 90 s d'essais » en soirée (S2), les autres en direct, et le réseau de classe A (position et pose 20 fois par seconde, 100 ms de retard lissé). **Tranché par Hugo (réponse 49, 20/12) : il viendra à l'étape des menus (jalon 6), pas au jalon 5.** Il a sa propre spec (T9). **Règles confirmées par Hugo (réponse 52, 20/12)**, à reprendre dans cette spec future : en course à plusieurs on voit les autres en direct, avec une transparence légère et sans contact ; en soirée, 90 s d'essais (5 400 pas) ; en course libre, 1 course, puis 15 s (900 pas) pour finir. La valeur chiffrée de la « transparence légère » n'est pas donnée (question ouverte, voir les trous).
- Éditeur de parcours, parcours du jour, objets cachés (fiche, p. 4 : exclus ou « plus tard »). Les 8 parcours de la sortie.
- Défi de la semaine, titres, carte de profil, saisons, classements séparés par périphérique (GDD, p. 6 et 8). Anti-triche au-delà du rejeu des entrées (GDD, p. 29).
- Replays de soirée, mode Entraînement, options (dont l'option « noms sur les fantômes » dans un menu : ici une touche provisoire, ok (Hugo, 20/12, réponse 50)).
- Décor « toits de ville », sons définitifs, voix « Record ! ».
- Toute valeur du kit de mouvement. La zone de coup du Sabre. Toute montée de version de crate ou de Godot. Bevy.
- Un autre identifiant Steam que 480, une page Steam, un compte développeur. Lancer Steam ou écrire dans un classement Steam depuis une tâche automatique : jamais.
- Modifier un ADR accepté. Les ADR de cette spec sont nouveaux, au statut Proposé.

## Critères de réussite

« attend Hn / Tn » : le critère n'est pas codé avant la réponse, et aucune valeur provisoire n'est prise.

### Piste technique (`sb_replay`, faisable aujourd'hui sur le bac à sable et le Sabre)

Interface proposée, noms indicatifs, fixés par l'ADR de la tâche 1 :

```rust
pub struct ReplayInfo { pub format_version: u16, pub sim_version: u32, pub game: u8,
    pub options: Vec<u8>, pub players: u8, pub seed: u64, pub step_count: u32 }
impl Replay { pub fn peek(bytes: &[u8]) -> Result<ReplayInfo, ReplayError>; }

pub struct Limits { pub max_bytes: usize, pub max_steps: u32 }
pub enum Refusal { Format(ReplayError), Playback(PlaybackError), Diverged(Divergence),
    Panicked(String), TooLarge { bytes: usize, max: usize }, TooLong { steps: u32, max: u32 } }
impl Refusal { pub fn message_fr(&self) -> String; }

pub enum GhostStatus { Running, Finished, Diverged(Divergence), Failed }
impl Ghost<Game> { pub fn from_bytes(bytes: &[u8], limits: Limits) -> Result<Self, Refusal>; }
impl<G: MiniGame> Ghost<G> {
    pub fn step(&self) -> u32;
    pub fn total_steps(&self) -> u32;
    pub fn status(&self) -> &GhostStatus;
    pub fn advance_to(&mut self, step: u32) -> &GhostStatus;
    pub fn rewind(&mut self);
    pub fn game(&self) -> Option<&G>; // None après Failed
}

pub struct VerifiedRun { pub setup: GameSetup, pub players: u8, pub steps: u32,
    pub final_state: u64, pub ranking: Vec<u8> }
pub fn verify_replay(bytes: &[u8], limits: Limits) -> Result<VerifiedRun, Refusal>;
```

**Lire un replay comme un fantôme**

1. Un fantôme se crée au pas 0 pour tout replay que la relecture accepte (bac à sable de 1 à 8 joueurs, Sabre). Un fichier refusé donne un `Refusal`, jamais une panique.
2. Après `advance_to(n)`, `step()` vaut le plus petit de `n` et du nombre de pas, et l'état rendu par `game()` est égal (`==`) à celui d'un jeu créé d'après l'en-tête puis avancé d'autant de pas avec les entrées du fichier. Vérifié à chaque pas sur les trois replays figés (`arena.sbr` et `track.sbr` à 8 joueurs, `sabre.sbr`) : vues de chaque joueur et sommes.
3. `advance_to` ne simule que les pas manquants : de `a` à `b ≥ a`, exactement `b − a` pas (compteur de pas simulés lisible par les tests ; aucune mesure de temps).
4. `rewind()` remet le fantôme au pas 0 sans relire ni recopier les octets. `advance_to(n)` avec `n` plus petit que `step()` équivaut à `rewind()` puis `advance_to(n)`. Après 1 000 allers-retours (H), l'état au pas `k` est toujours le même.
5. Fin : au dernier pas, statut `Finished`. Les appels suivants ne changent plus rien ; l'état reste celui du dernier pas. Un replay de 0 pas est `Finished` dès la création.
6. Écart : si un point de contrôle diffère, statut `Diverged` avec le pas et les valeurs. L'état reste celui du pas de l'écart et plus aucun pas n'est joué, même après `rewind()`.
7. Indépendance : le fantôme ne prend ni ne garde aucune référence à la partie en cours et n'appartient à l'état d'aucun `MiniGame` (ni sauvegardé par le rollback, ni dans une somme). Test : une partie de 3 600 pas (H) d'entrées tirées jouée à côté d'un fantôme qui avance, recule et finit a, à chaque pas, la somme de la même partie jouée seule.
8. Panique contenue : si un pas du jeu rejoué panique, le statut passe à `Failed`, `game()` rend `None` (jamais un état à moitié calculé, ADR 0002) et rien ne se propage. Testé avec un jeu de test qui panique à un pas donné.

**Refuser proprement une autre `SIM_VERSION`**

9. Le refus existant ne change pas : `ReplayError::SimVersion { recorded, expected }`, avant tout pas. Les trois nouvelles entrées (`Ghost::from_bytes`, `verify_replay`, l'outil du critère 16) rendent ce même refus, avec les deux versions dans le texte. Testé sur `sabre-sim2.sbr` (version 2) et sur un fichier figé dont la version est remplacée par `SIM_VERSION + 1`, empreinte recalculée.
10. `Replay::peek` lit l'en-tête d'un fichier dont la structure et l'empreinte sont justes, **sans** contrôle de contenu. Sur `sabre-sim2.sbr`, il rend `sim_version == 2` là où `from_bytes` refuse ; `same_rules(info.sim_version)` rend faux. Sur un fichier de jeu inconnu, il rend le numéro du jeu. Un fichier tronqué ou d'empreinte fausse reste refusé.
11. Un seul type de refus pour le fantôme et la vérification, et un texte français par cas rendu par une fonction publique de `sb_replay`. `sb_replay` expose ce texte ; faire migrer `sb_godot/src/replaying.rs`, qui découpe aujourd'hui la sortie de `replay-check`, n'est pas dans la piste technique (le pont n'y est pas modifié). Les sorties de `replay-check` ne changent pas d'un caractère : ses tests passent sans modification.

**Rejouer pour vérifier**

12. `verify_replay` rejoue le fichier entier et rend le jeu, les options, le nombre de joueurs et le nombre de pas lus dans l'en-tête, et ce que la simulation a calculé : somme de l'état final et `ranking()` final. Ces deux résultats ne sont jamais lus dans le fichier. Test : égalité avec un jeu rejoué à part, sur les trois fichiers figés ; le classement du Sabre figé n'est pas vide.
13. Refus, chacun avec sa raison, sans panique : tous ceux du format (ADR 0008), ceux de la relecture, un point de contrôle faux (avec son pas), une panique de la simulation, un fichier de plus de `max_bytes` octets (refusé avant toute lecture), un replay de plus de `max_steps` pas (refusé avant tout pas).
14. « Sans faire confiance » : pour 200 modifications (H) d'une seule entrée chacune (un bouton, à un pas, pour un joueur ; positions tirées à graine fixe ; empreinte du fichier recalculée) d'un replay du bac à sable et du replay du Sabre, `verify_replay` rend soit un refus, soit un résultat égal à celui d'une simulation directe des entrées modifiées.
15. Falsification cohérente (entrées changées, points de contrôle et empreinte recalculés) : acceptée, et le résultat rendu est celui des nouvelles entrées. C'est la limite écrite dans l'ADR 0008 et acceptée par le GDD (p. 29) : la vérification prouve que ces entrées donnent ce résultat, pas qu'un humain les a jouées. Le test l'écrit noir sur blanc.
16. Outil : `cargo run -p sb_replay --bin record-verify -- <fichier.sbr>` affiche le jeu, les joueurs, les pas, puis « vérifié » avec le résultat (classement, somme finale), ou « refusé » avec la raison. Code de sortie 0 seulement si vérifié. `replay-check` n'est pas modifié.

**Non-régression de la piste technique**

17. Aucun test ne dépend de l'horloge réelle. Aucune nouvelle valeur figée : les résultats attendus sont recalculés à partir des fichiers figés existants, et la procédure de `SIM_VERSION` (ADR 0002) ne gagne aucune étape.
18. `sb_sim` n'est pas modifié (diff vide), `SIM_VERSION` reste à 3 (ou à la valeur laissée par la spec 009, si elle passe avant), `Cargo.lock` ne change pas, `sb_replay` ne dépend toujours que de `sb_sim`. `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` et les garde-fous passent, sous Windows et Linux, en debug et en release pour `sb_replay`.
19. Mesure affichée, sans limite affirmée, en release : coût d'un pas de fantôme à 8 joueurs et d'une vérification de 2 700 pas (H ; 45 s, la durée du plus long parcours de la fiche). Chiffres notés dans la PR.

### Le jeu (`sb_sim`) — attend la validation

20. Le jeu se crée en solo sur l'un des 3 parcours et suit le contrat `MiniGame`, avec le kit de mouvement complet des fiches (`SHEET_TUNING`). Les sommes figées du bac à sable et du Sabre ne bougent pas ; les garde-fous passent. (Fiche, p. 3.) Plus d'un joueur : à l'étape des menus (Hugo, 20/12, réponse 49), spec à part.
21. Compte à rebours de 180 pas (3 s) ; le chrono part au premier pas simulé après le « Go » (fiche, p. 3). **Le stickman est figé pendant le compte à rebours ; si une touche est tenue, il part dès le « Go » (Hugo, 20/12, réponse 37).** Sur une relance après une mort : pas de compte à rebours, le chrono démarre au premier mouvement (critère 24).
22. Le temps est un entier de millisecondes, calculé sans flottant selon la section « Le temps, sans flottant ». Testable dès que la formule existe : même temps sous Windows et Linux, en debug et en release ; franchir plus tôt ne donne jamais un temps plus grand ; une arrivée pile en fin de pas donne la valeur attendue par l'arrondi ; le temps tient en `i32`. Forme de l'arrivée : **ligne verticale (Hugo, 20/12, réponse 36)** ; **l'arrivée compte à reculons, par le haut et en plein dash : toute traversée de la ligne compte, quel que soit le regard (Hugo, 20/12, série 2, n° 30)**. Arrondi du temps : vers le bas (Tom, 19/12, T4).
23. Toucher un danger ou sortir des limites de mort tue au pas même (fiche, p. 3). Le contact est celui de la boîte du corps (ADR 0003, point 4) ; les limites sont écrites dans le parcours, en unités (Tom, 17 décembre). Un coin de pique frôlé en cours de pas ne tue pas, seule la fin de pas compte (P, producteur, 25/12, à confirmer par Hugo : ADR 0023, Questions).
24. Solo : aucun checkpoint. Une mort ou Recommencer relance au départ en moins de 60 pas, sans menu (fiche, p. 3 ; GDD, p. 6). Recommencer n'est pas un des boutons de jeu (fiche, p. 1) : il n'entre pas dans `StepInput`. **On peut rejouer 0,3 s (18 pas) après une mort, sans compte à rebours ; le chrono démarre au premier mouvement (Hugo, 20/12, réponse 38).** **Après un Recommencer volontaire (touche R ou Y), on peut rejouer 0,3 s (18 pas) plus tard, comme après une mort ; pendant le premier compte à rebours (les 3 s du départ), Recommencer ne fait rien (Hugo, 20/12, série 2, n° 29).** Une direction restée tenue pendant la mort fait repartir le stickman seul après les 18 pas (P, producteur, 25/12, à confirmer par Hugo : ADR 0023, Questions).
25. **Arrivée et danger touchés au même pas : l'essai est réussi (Hugo, 20/12, réponse 39).** **Après l'arrivée : en solo, le jeu attend « Recommencer » ; en soirée, il relance tout seul (Hugo, 20/12, réponse 40).** **Durée maximale d'un essai solo : 5 minutes (18 000 pas), au bout desquelles l'essai est relancé (Hugo, 20/12, réponse 41).** La mémoire de l'enregistrement est bornée par cette durée.
26. Parcours : 3 fichiers texte dans le dépôt (fiche, p. 4), lus par un analyseur qui refuse un fichier faux en donnant la ligne. Contenu des parcours : **les 3 parcours seront décrits avec Claude dans le projet d'ici le 31/12, Claude faisant les schémas (Hugo, 20/12, réponse 34)** ; **au début seulement des blocs et des piques immobiles, les dangers mobiles viendront ensuite ; un parcours peut dépasser la hauteur d'un écran, avec une caméra qui suit aussi en vertical (Hugo, 20/12, réponse 35)** ; temps de médailles : critère 33 ; points de passage : critère 32. Mécanisme : compilés dans le jeu (Tom, T5). En attendant Hugo : trois parcours provisoires (P), `007-parcours-provisoires.md`.
27. Chaque parcours a une route sûre et une route rapide qui demande bunnyhop, dash-saut et passage au plafond (fiche, p. 4) : deux replays figés par parcours, joués par un pilote comme le replay de référence, finissent tous les deux, le rapide en moins de temps. Attend la description des parcours (Hugo, d'ici le 31/12). Les parcours provisoires (P) ont leurs deux routes, jouées par un test (`007-parcours-provisoires.md`) ; leurs replays figés restent à faire (tâche 14).
28. Replays : le Parkour prend un nouveau numéro de jeu (le 2 reste au Roi, T10) ; ses options disent le parcours et permettent de refuser le replay d'un parcours modifié (T5). `verify_replay` et `record-verify` rendent le temps vérifié et refusent un essai qui n'atteint pas l'arrivée. Les fichiers existants se relisent sans changement. `SIM_VERSION` monte selon la procédure, complétée dans l'ADR du jeu.

### Record solo et fantômes en jeu — attend la validation

29. Chaque essai est enregistré depuis son premier pas (fiche, p. 4). À l'arrivée, si le temps vérifié bat le record local du parcours, le replay est écrit sous `user://`, jamais sans être passé par `verify_replay`. Tout cela marche sans Steam (build par défaut). Un record dont le replay est refusé à la vérification n'est jamais affiché : **record non vérifié caché (Hugo, 20/12, réponse 51)**.
30. Au lancement, un record local d'une autre `SIM_VERSION` ou d'un parcours modifié est refusé avec un message, sans panique. **Après un réglage, le classement repart à zéro ; l'ancien temps reste dans le profil, marqué « ancienne version » (Hugo, 20/12, réponse 47 ; classement par version : Tom, T7).** Son replay ne se rejoue plus (ADR 0008) : seul le temps est gardé, sans fantôme. **Tant que le Profil n'existe pas, l'ancien temps est gardé sans être montré (Hugo, 20/12, série 2, n° 28, choix A)**, dans le même fichier local que les records ; il est montré, marqué « ancienne version », quand le Profil existera.
31. Le fantôme est semi-transparent (35 %, guide de style), ne touche rien et repart du départ avec chaque essai. **Un seul fantôme à la fois, choisi par le joueur ; par défaut son record (Hugo, 20/12, réponse 44) ; sans record perso, le meilleur temps des potes, et aucun fantôme s'il n'y en a pas (Hugo, 20/12, série 2, n° 27 : le record du monde n'existe pas au prototype).** **Couleur (Hugo, 20/12, série 2, n° 15, remplace la réponse 45) : son record et celui d'un pote prennent la couleur du joueur à qui ils appartiennent, en transparence ; le record du monde est gris neutre, avec une petite couronne au-dessus de la tête. On n'utilise plus ni blanc ni doré.** **Le fantôme reste à l'arrivée (Hugo, 20/12, réponse 46).** **Pas de fantôme « créateur » (Hugo, 20/12, série 2, n° 32).** La fiche (p. 3) disait « ne montre que la couleur du joueur » : la série 2 la reprend pour ces cas. **En Flow à plusieurs, les autres joueurs sont à 60 % d'opacité (Hugo, 20/12, série 2, n° 16)**, sans contact ; le fantôme reste à 35 % (guide de style).
32. Aux points de passage, l'écart avec son record s'affiche en direct (« −0,32 s », fiche, p. 3), et **reste affiché 2 s (120 pas)**. **Hugo place 3 à 5 points de passage sur ses dessins par parcours (Hugo, 20/12, réponse 43).** Les temps de passage du record viennent du rejeu de son replay, pas d'un fichier à part.
33. Chaque parcours affiche 4 temps à battre ; le temps du créateur reste caché tant qu'on n'a pas l'or (fiche, p. 3). **Temps du créateur = le meilleur temps de Hugo ou de Tom ; or = +10 %, argent = +25 %, bronze = +50 % de ce temps (Hugo, 20/12, réponse 42).** Ces temps seront ajustés après les tests. **Les temps de médaille sont arrondis au centième de seconde, vers le haut (Hugo, 20/12, série 2, n° 31)** (par exemple 20,001 s donne 20,01 s ; calcul en entiers, ADR 0002). **Il n'y a pas de fantôme du créateur** (série 2, n° 32) : seul son temps compte, celui de la meilleure course de Hugo ou de Tom. **État (27/12/2026)** : la table des temps du créateur est codée dans `sb_replay` (`creator_time_ms`, ADR 0022, point 6) et testée, mais **vide** ; elle attend une course de Hugo ou de Tom sur chaque parcours (une course sur un tracé provisoire est acceptée, et se périme à la première retouche). D'ici là, aucun temps du créateur, donc aucune médaille (P).
34. Affichage : chrono à la milliseconde en haut au centre (guide de style), dangers en rouge-orangé avec une forme reconnaissable (ADR 0005, point 4), arrivée en jaune (GDD, p. 3), caméra qui suit (GDD, p. 3 ; ADR 0003). Aucun script de `godot/` ne calcule un temps ni ne lit un replay. **Caméra verticale : oui, un parcours peut dépasser la hauteur d'un écran (Hugo, 20/12, réponse 35).**
35. Jouable à la manette comme au clavier-souris ; Recommencer est remappable (fiche, p. 1 ; Hugo, 20/12, réponse 68). **Touches provisoires ok ; « Recommencer » = R au clavier, Y à la manette (Hugo, 20/12, réponse 50).**

### Classement Steam — attend la validation

36. Rien de Steam hors de `sb_net`, derrière la feature `steam`, app 480 seulement. Le build par défaut et la CI ne lient pas Steam. Tout test qui demande Steam est marqué `#[ignore]` « à la main » et n'est jamais compté comme vérifié.
37. Partie sans Steam, testée : nom du classement, score égal au temps vérifié en millisecondes (le plus petit gagne), décodage d'une entrée, refus. Attend T2 et T7.
38. Le meilleur essai est envoyé avec son score, et son replay y est attaché pour qu'on puisse l'affronter (fiche, p. 4). Attend T2 et T3.
39. Le fantôme d'une entrée téléchargée n'est montré qu'après `verify_replay`, et seulement si le temps recalculé est égal au score annoncé (fiche, p. 4 : « record suspect »). **Tableaux affichés au prototype : seulement le classement des potes (Hugo, 20/12, réponse 48).** **Entrée refusée : le record non vérifié est caché (Hugo, 20/12, réponse 51).** Chemin du fichier : attend T3.
40. À la main, le concours : deux PC au moins, un compte Steam par PC. A fait un temps, B le voit, télécharge son fantôme et court contre lui. Attend T2 et T11.
41. Aucune version de crate ni de Godot ne monte. Dans `Cargo.lock`, aucune entrée existante ne change.

## Cas limites

| Cas | Comportement attendu |
|---|---|
| `advance_to` au-delà du dernier pas | Joue jusqu'au dernier pas, statut `Finished` |
| `advance_to` vers un pas déjà passé | Retour au pas 0 puis rejeu jusqu'au pas demandé |
| Fantôme plus court ou plus long que l'essai en cours | Le lecteur rend `Finished` et garde le dernier état ; **le fantôme reste à l'arrivée (Hugo, 20/12, réponse 46)** |
| Replay à plusieurs joueurs lu comme fantôme | Tous les emplacements sont lisibles dans `game()` ; l'appelant choisit lesquels dessiner |
| Point de contrôle faux en cours de lecture | `Diverged`, état figé au pas de l'écart, plus aucun pas joué |
| Panique de la simulation pendant un fantôme ou une vérification | Contenue : `Failed` ou `Refusal::Panicked`. La partie en cours n'est pas touchée |
| Replay d'une autre `SIM_VERSION` | Refusé avant tout pas, les deux versions dans le texte ; `peek` rend quand même l'en-tête |
| Fichier tronqué, abîmé, d'un jeu inconnu | Refus du format, inchangé (ADR 0008) |
| Fichier énorme ou qui annonce des millions de pas | Refusé par `max_bytes` avant lecture, par `max_steps` avant tout pas |
| Replay d'une partie non finie (`ranking()` vide) | `verify_replay` réussit avec un classement vide. Pour un record de Parkour, c'est un refus « n'atteint pas l'arrivée » (critère 28) |
| Entrées modifiées, points de contrôle d'origine | Refus `Diverged`, ou accepté si l'état ne change à aucun pas, avec le résultat des entrées du fichier |
| Entrées modifiées, tout recalculé | Accepté : limite connue (critère 15) |
| Deux arrivées à la même milliseconde | Égalité (fiche, p. 4) |
| Arrivée et danger au même pas | **Essai réussi (Hugo, 20/12, réponse 39)** |
| Recommencer pendant le compte à rebours, ou au pas de l'arrivée | Au pas de l'arrivée : en solo le jeu attend Recommencer (réponse 40). Pendant le premier compte à rebours : Recommencer ne fait rien (Hugo, 20/12, série 2, n° 29). Après un Recommencer volontaire : rejouable 0,3 s plus tard |
| Arrivée franchie à reculons, par le haut, ou en plein dash | La fraction se calcule sur le déplacement du pas ; l'arrivée est une ligne verticale (réponse 36) ; toute traversée compte, à reculons, par le haut ou en plein dash (Hugo, 20/12, série 2, n° 30) |
| Essai qui ne finit jamais (joueur parti) | Un essai solo est relancé au bout de 5 minutes (18 000 pas ; Hugo, 20/12, réponse 41) ; la mémoire de l'enregistrement est bornée dans tous les cas |
| Fichier de parcours modifié après un record | Le replay est refusé avec une raison claire, sans rejouer de travers (T5) |
| Steam absent, non lancé, ou build sans la feature | Le solo, le record local et le fantôme de son record marchent ; le classement dit qu'il n'est pas disponible |
| Envoi du score qui échoue | Le record local est gardé ; nouvelle tentative : à écrire dans l'ADR du classement |
| Entrée de classement sans fichier, ou au fichier refusé | Pas de fantôme ; record non vérifié caché (Hugo, 20/12, réponse 51) |
| Classement de l'app 480 déjà rempli par des inconnus | Attend T2 |

## Tests attendus

- **Unitaires**, `crates/sb_replay/src/` (modules du fantôme, du refus et de la vérification) : critères 1, 5, 6, 8, 10, 11, 13, avec un petit jeu de test (compteur, jeu qui panique au pas `k`) en plus du bac à sable et du Sabre.
- **Fantôme**, `crates/sb_replay/tests/ghost.rs` : critères 2, 3, 4 et 7, sur les trois fichiers figés et sur des replays d'entrées tirées.
- **Vérification**, `crates/sb_replay/tests/verify.rs` : critères 9, 12, 14, 15. **Outil**, `crates/sb_replay/tests/record_verify.rs` : critère 16, sur un fichier figé, sur `sabre-sim2.sbr` et sur un fichier abîmé.
- **Replays de référence existants** : `arena.sbr`, `track.sbr`, `sabre.sbr` et `sabre-sim2.sbr` ne sont ni modifiés ni réenregistrés ; `tests/frozen_replays.rs`, `tests/format.rs` et `tests/replay_check.rs` passent sans changement.
- **Déterminisme** : les tests de `sb_sim` ne changent pas pour la piste technique. Pour le Parkour (après validation) : même graine et mêmes entrées donnent le même état et le même temps ; une partie longue à sommes figées dans `crates/sb_sim/tests/` ; temps identiques sous Windows et Linux, en debug et en release.
- **Règles de la 2e série** (après validation) : n° 28, un record d'une ancienne version est gardé sans être montré ; n° 29, rejouable 0,3 s (18 pas) après un Recommencer volontaire, et Recommencer sans effet pendant le premier compte à rebours ; n° 30, une arrivée franchie à reculons, par le haut ou en plein dash compte ; n° 31, temps de médaille arrondis au centième vers le haut (20,001 s donne 20,01 s) ; n° 15 et 16, couleur, transparence du fantôme et du record du monde, opacité de 60 % des autres joueurs, lues par des fonctions pures de `sb_godot`, testées sans Godot.
- **Synchronisation GGRS** (après validation) : le Parkour solo ne passe pas par GGRS, mais le contrat veut un état qui se clone et se restaure. Une `SyncTestSession` sur le Parkour le prouve, dans `crates/sb_net/tests/`.
- **Replays de référence du Parkour** (après validation) : deux fichiers figés par parcours (route sûre, route rapide) dans `crates/sb_replay/tests/data/`, rejoués par la CI ; leur temps vérifié est figé dans le test.
- **Parcours** (après validation) : analyseur testé sur des fichiers justes et faux ; chaque parcours du dépôt se charge, a un départ libre posé sur un solide et une arrivée atteignable (prouvé par ses replays).
- **Godot** (après validation) : logique du record local et du fantôme dans `sb_godot`, testée sans lancer Godot ; un script de `godot-smoke.sh` lance un essai sans affichage.
- **Steam** : partie pure testée sans Steam dans `sb_net` ; compilation et Clippy avec `--features steam` ; le reste à la main, jamais compté.

## Découpage

ADR à écrire par l'architecte, statut Proposé, avant le code de leur tâche (numéros attribués à l'écriture) : « fantôme et rejeu de vérification » (tâche 1, complète l'ADR 0008 sans le modifier), « Parkour chrono dans `sb_sim` » (tâche 7), « parcours en fichiers texte » (tâche 8), « classements Steam et fantômes attachés » (tâche 19). Chacun donne au moins une alternative et ce qu'on perd en la rejetant ; les alternatives déjà connues sont dans les questions T3 à T8.

### Piste technique : peut partir avant la validation

Une PR par tâche. Les tâches 3 et 4 viennent après la tâche 2, l'une après l'autre : elles touchent les mêmes fichiers de `sb_replay`.

| # | Tâche | Agent | Dépend de | Taille (≤ 1/2 journée) | Vérification |
|---|---|---|---|---|---|
| 1 | **(piste technique)** ADR « fantôme et rejeu de vérification dans `sb_replay` » : lecteur, refus unique, résultat vérifié, outil, panique contenue | `architecte` | — | 1/4 j | ADR relu par Tom ; couvre les critères 1 à 16 |
| 2 | **(piste technique)** En-tête seul (`peek`), type `Refusal`, textes français publics. Existe déjà : le refus de version, `same_rules`, les textes privés de `check.rs` | `sim-dev` (`sb_replay` seulement) | 1 | 1/4 j | critères 9 (lecture), 10, 11 |
| 3 | **(piste technique)** Lecteur de fantôme `Ghost`. Existe déjà : `Playback<G>`, qui avance d'un pas et rend l'état ; manquent le pas cible, le retour au pas 0, la fin tenue, la panique contenue | `sim-dev` (`sb_replay` seulement) | 2 | 1/2 j | critères 1 à 8 |
| 4 | **(piste technique)** `verify_replay`, `VerifiedRun`, limites. Existe déjà : `play_back`, qui rend « identique » ou l'écart, sans résultat | `sim-dev` (`sb_replay` seulement) | 2 | 1/2 j | critères 9 (vérification), 12, 13 |
| 5 | **(piste technique)** Outil `record-verify`. Existe déjà : `replay-check`, non modifié | `sim-dev` (`sb_replay` seulement) | 4 | 1/4 j | critère 16 |
| 6 | **(piste technique)** Tests de non-régression : entrée modifiée, falsification cohérente, fichiers figés par les trois entrées, mesure affichée | `sim-dev`, `test-runner` | 3, 4 | 1/2 j | critères 14, 15, 17 à 19, sous Windows et Linux |

Ce que cette piste ne donne pas : un « record ». Sans Parkour, il n'y a ni arrivée ni temps ; le résultat vérifié se limite au classement et à la somme finale des jeux existants. Le temps vérifié, la comparaison au temps annoncé et le refus d'un essai inachevé arrivent à la tâche 12.

### Piste design : attend la validation de la spec et les réponses citées

> Les réponses de Hugo du 20/12 lèvent toutes les dépendances H1 à H18 de ce tableau, avec ces réserves : la tâche 13 attend en plus les 3 descriptions de parcours (d'ici le 31/12) ; les tâches 18 et 23 n'attendent plus le « record du monde » (2e série, n° 27 : sans record perso, le meilleur temps des potes, sinon aucun fantôme ; n° 15 : record du monde gris avec couronne, sans effet au prototype) ; la tâche 17 n'attend plus l'endroit de l'ancien temps (n° 28, A : gardé sans être montré tant que le Profil n'existe pas) ; le versus (2 à 8) n'est dans aucune tâche : spec à part à l'étape des menus.

| # | Tâche | Agent | Dépend de | Taille (≤ 1/2 journée) | Vérification |
|---|---|---|---|---|---|
| 7 | ADR « Parkour chrono dans `sb_sim` » : module, état, essai et relance, compte à rebours, formule du temps, résultat exposé, numéro de jeu, procédure de `SIM_VERSION` | `architecte` | H3 à H8, T4, T6, T10 | 1/2 j | ADR relu par Tom et Hugo |
| 8 | ADR « parcours en fichiers texte » : format, éléments, lien avec `Arena` et `SIM_VERSION`, empreinte | `architecte` | H2, T5 | 1/4 j | ADR relu par Tom |
| 9 | Analyseur de parcours et ses refus | `sim-dev` | 8 | 1/2 j | critère 26 (mécanisme) |
| 10 | Parkour, squelette : création, compte à rebours, chrono, kit complet, dangers, limites de mort, relance, somme, vues | `sim-dev` | 7, 9 | 1/2 j | critères 20, 21, 23, 24 |
| 11 | Parkour, arrivée : temps en millisecondes, fin d'essai, résultat | `sim-dev` | 10 | 1/2 j | critères 22, 25 |
| 12 | `sb_replay` : jeu Parkour, options, temps vérifié dans `verify_replay` et `record-verify`, anciens fichiers relus | `sim-dev` | 4, 5, 11 | 1/2 j | critère 28 |
| 13 | Parcours 1, 2 et 3 transcrits des dessins de Hugo, une PR par parcours | `sim-dev` | 9, H1, H9, H10 | 3 × 1/2 j | critère 26 (contenu) ; relu par Hugo. **Obligatoire avant tout record (producteur, 25/12)** : l'analyseur refuse une arrivée courte dont un bout n'est pas fermé, c'est-à-dire ni au bord des limites, ni pris dans un bloc (faces comprises) qui s'étend sur 31 px de chaque côté de la ligne (H) ; un tel parcours ne se charge pas. Refus à ajouter à l'ADR 0022. En attendant les dessins de Hugo : parcours provisoires (P), `007-parcours-provisoires.md` |
| 14 | Pilotes, replays figés des deux routes de chaque parcours, partie longue figée, test de synchronisation | `sim-dev` | 12, 13 | 1/2 j | critère 27 ; tests de déterminisme. **Fait le 27/12, sur les parcours provisoires (P)** : les six routes enregistrées, relues et vérifiées en mémoire, la rapide en moins de temps (`crates/sb_replay/tests/parkour_routes.rs`) ; options des parcours 1 à 3, et refus, pour chacun, d'une empreinte changée d'un seul bit ; sommes des six routes figées (la finale et celles de tous les pas) et rejeu avec retours en arrière à chaque pas (`crates/sb_sim/tests/parkour_routes.rs`) ; partie longue figée, sur le parcours de test (tâche 11). **Reste, quand les tracés de Hugo sont définitifs** : les six replays figés dans le dépôt et leurs temps vérifiés (`FROZEN_PARKOUR_TIMES`, ADR 0023, point 9). **Reste aussi** : le test de synchronisation sous GGRS (`sb_net`) ne joue que le parcours de test, pas les six routes |
| 15 | Hôte du Parkour solo : lancement, caméra, dessin du parcours, Recommencer, mort | `godot-dev` | 10, H2, H17 | 1/2 j | critères 34, 35 ; `godot-smoke.sh` |
| 16 | HUD : chrono, médailles, écart aux points de passage | `godot-dev` | 11, 15, H9, H10 | 1/2 j | critères 32, 33 |
| 17 | Record local : enregistrement par essai, vérification, écriture, relecture au lancement, refus | `godot-dev` | 12, 15, H14, T7 | 1/2 j | critères 29, 30 ; `cargo test -p sb_godot` |
| 18 | Fantôme à l'écran : suit l'essai, opacité, couleur, fin | `godot-dev` | 3, 17, H11 à H13 | 1/2 j | critère 31 ; captures |
| 19 | ADR « classements Steam et fantômes attachés » : relecture de l'API dans le registre local, app 480, noms, fichier attaché, client Steam hors duel | `architecte` | T2, T3, T7, T8, H15 | 1/2 j | ADR relu par Tom |
| 20 | `sb_net`, sans Steam : noms de classement, score, entrées, vérification à la réception | `net-dev` | 12, 19 | 1/2 j | critères 36, 37 |
| 21 | `sb_net`, feature `steam` : client hors duel, trouver ou créer, envoyer le score et le fichier | `net-dev` | 20 | 1/2 j | critère 38 ; compilation et Clippy ; à la main |
| 22 | `sb_net`, feature `steam` : télécharger les entrées et le fichier d'une entrée | `net-dev` | 21 | 1/2 j | critère 39 ; compilation et Clippy ; à la main |
| 23 | Tableau des temps et choix du fantôme, provisoires | `godot-dev` | 18, 22, H15, H17, H18 | 1/2 j | critères 39 (affichage), 35 |
| 24 | Concours de records, à la main | Tom et les potes (aucun agent) | 23, T2, T11 | une soirée | critère 40 ; notes dans `docs/playtests/` |

**Fait à l'écran (26 et 27/12, tâches 15 à 18, sauf les médailles en jeu ; choix d'affichage provisoires (P), avec leur autre possibilité dans `docs/decisions-jour.md`)** :

- Flow se lance depuis l'écran SOLO du menu principal (spec 008, critère 43), avec une ligne « PARCOURS » : les trois parcours provisoires, le 1 d'abord ; le parcours de test n'y est plus. `--flow` et F9 restent des outils de développement ; F9 ne fait rien dans le jeu exporté.
- Record local : lu et écrit dans `user://records`. Un message dit pourquoi un record n'est ni montré ni enregistré. Une écriture ratée est dite, et retentée.
- Écran d'arrivée (27/12, remplace celui du 26/12), de haut en bas : le temps final en plus grand ; ARRIVÉE ; le record ; l'aide, avec les touches de Recommencer et de Menu dans des pastilles. Le chrono du haut se cache : le temps n'est écrit qu'une fois. Ligne du record :
  - battu : « Nouveau record (avant : m:ss,mmm) », sans parenthèse pour un premier ;
  - pas battu : « Record : m:ss,mmm » ;
  - écriture ratée : « Meilleur temps, mais non enregistré » après une course qui le bat, « Record : m:ss,mmm (non enregistré) » après une course plus lente.
- L'aide ne nomme que les touches du dernier appareil utilisé (clavier-souris ou manette). Lancé par `--flow`, sans menu derrière la partie, elle ne parle pas du menu.
- Écart avec son record à chaque point de passage (critère 32).
- Fantôme de son record (critère 31) : seulement son corps, à 35 % ; il attend au départ avec le joueur, et finit sa course seul quand celle du joueur s'arrête. Un fantôme qui ne peut pas être rejoué est absent ; la raison est dans la console.
- Mort dans les piques : éclatement en traits du Last Stand, resserré sur les 18 pas ; affichage seulement.
- Tous les textes de Flow sont dans les trois catalogues, au tutoiement (spec 008, réponse 60).

Reste :

- Médailles (critère 33) : l'affichage est codé et testé, mais rien n'apparaît en jeu, faute de temps du créateur. Il faut une course de Hugo ou de Tom, puis brancher l'écran sur `creator_time_ms` (`sb_replay`, ADR 0022, point 6). Avant de les montrer : leur panneau coupe la ligne d'arrivée.
- Vus et laissés pour plus tard : un record battu et un record manqué se ressemblent ; ARRIVÉE s'intercale entre le temps et le résultat ; coureur figé en pleine foulée à l'arrivée ; pas de capture en anglais ni en espagnol.
- Rien de tout cela n'a été joué à la main.

## Questions pour Hugo

Hugo a répondu le 20/12 (réponses 34 à 52 de `reponses-hugo-104.md`) ; chaque réponse est sous sa question et reportée dans les critères.

1. **Dessins.** Les 3 parcours (environ 20, 30 et 45 s, route sûre et route rapide) sont « à dessiner d'ici janvier » (fiche, p. 4) : quand seront-ils prêts ?
   **Réponse de Hugo (20/12)** : Les 3 parcours seront décrits avec Claude dans le projet d'ici le 31/12 (Claude fait les schémas). (Réponse 34)
2. **Éléments d'un parcours.** Au prototype, un parcours contient-il seulement des solides et des dangers fixes, ou aussi des dangers mobiles (GDD, p. 15), et dépasse-t-il la hauteur d'un écran (caméra qui suit aussi en vertical) ?
   **Réponse de Hugo (20/12)** : Au début, seulement des blocs et des piques immobiles. Les dangers mobiles viendront ensuite. Un parcours peut être plus haut qu'un écran, avec une caméra qui suit aussi verticalement. (Réponse 35)
3. **Arrivée.** L'arrivée est-elle une ligne verticale que l'avant du corps franchit, ou une zone (le drapeau) que le corps doit toucher ?
   **Réponse de Hugo (20/12)** : L'arrivée est une ligne verticale. (Réponse 36)
4. **Compte à rebours.** Pendant les 3 s, le stickman est-il figé, et une direction ou un saut tenus au « Go » partent-ils au premier pas ?
   **Réponse de Hugo (20/12)** : Le stickman est figé pendant le compte à rebours. Il part dès le « Go » si on tient une touche. (Réponse 37)
5. **Relance en solo.** Après une mort ou Recommencer, combien d'images avant de rejouer, et y a-t-il un nouveau compte à rebours (3 s ne tiennent pas dans « moins d'une seconde ») ?
   **Réponse de Hugo (20/12)** : On peut rejouer 0,3 s après une mort (18 pas), sans compte à rebours. Le chrono démarre au premier mouvement. (Réponse 38)
6. **Arrivée et danger au même pas.** Si le stickman franchit l'arrivée et touche un danger au même pas, l'essai est-il réussi ou mort ?
   **Réponse de Hugo (20/12)** : Arrivée et pique au même instant : l'essai est réussi. (Réponse 39)
7. **Après l'arrivée.** Le jeu attend-il Recommencer, ou relance-t-il seul un nouvel essai ?
   **Réponse de Hugo (20/12)** : En solo, le jeu attend « Recommencer ». En soirée, il relance tout seul. (Réponse 40)
8. **Durée d'un essai.** Un essai solo a-t-il une durée maximale, au-delà de laquelle il est relancé ou ne compte plus ?
   **Réponse de Hugo (20/12)** : Un essai solo est relancé au bout de 5 minutes (18 000 pas). (Réponse 41)
9. **Médailles.** Qui fixe les 4 temps de chaque parcours (bronze, argent, or, créateur), et quand ?
   **Réponse de Hugo (20/12)** : Le temps du créateur est le meilleur temps de Hugo ou de Tom. L'or est à +10 %, l'argent à +25 % et le bronze à +50 %. Ces temps seront ajustés après les tests. (Réponse 42)
10. **Points de passage.** Les places-tu sur tes dessins, et combien de temps l'écart « −0,32 s » reste-t-il à l'écran ?
   **Réponse de Hugo (20/12)** : Hugo place 3 à 5 points de passage sur ses dessins. L'écart reste affiché 2 s (120 pas). (Réponse 43)
11. **Quel fantôme.** Au jalon 5, le joueur choisit-il un seul fantôme parmi son record, celui d'un pote et le record du monde (GDD, p. 15 ; guide de style), et lequel est montré sans rien choisir ?
   **Réponse de Hugo (20/12)** : Un seul fantôme, choisi par le joueur. Par défaut, c'est son record, ou le record du monde s'il n'en a pas. (Réponse 44)
   **Complétée par Hugo (20/12, série 2, n° 27)** : sans record perso, on montre le meilleur temps des potes, et aucun fantôme s'il n'y en a pas.
12. **Couleur du fantôme.** De quelle couleur est le fantôme d'un record (le sien, celui d'un pote), puisqu'en solo personne n'a choisi de couleur ?
   **Réponse de Hugo (20/12)** : Son propre record est blanc, celui d'un pote prend la couleur du pote, et le record du monde est doré. (Réponse 45)
   **Remplacée par Hugo (20/12, série 2, n° 15)** : son record et celui d'un pote prennent la couleur du joueur, en transparence ; le record du monde est gris neutre, avec une petite couronne au-dessus de la tête ; on n'utilise plus ni blanc ni doré.
13. **Fantôme arrivé.** Une fois son parcours fini, le fantôme reste-t-il à l'arrivée ou disparaît-il ?
   **Réponse de Hugo (20/12)** : Le fantôme reste à l'arrivée. (Réponse 46)
14. **Records après un réglage.** Quand une valeur du kit ou un parcours change, les records et fantômes d'avant sont-ils effacés (ils ne peuvent plus être rejoués, ADR 0008) ?
   **Réponse de Hugo (20/12)** : Après un réglage, le classement repart à zéro. L'ancien temps reste dans le profil, marqué « ancienne version ». (Réponse 47)
15. **Tableaux du jalon 5.** Le « classement Steam » montre-t-il les trois tableaux (les siens, les amis, le monde ; GDD, p. 8) ou seulement les amis, le GDD (p. 29) excluant le classement mondial du prototype ?
   **Réponse de Hugo (20/12)** : Prototype : seulement le classement des potes. (Réponse 48)
16. **Versus.** Le versus du Parkour (2 à 8, checkpoints, 15 s pour finir) fait-il partie du jalon 5, ou attend-il le jalon 6 ?
   **Réponse de Hugo (20/12)** : Le Flow à plusieurs viendra à l'étape des menus. (Réponse 49)
17. **Lancement et touches provisoires.** Le choix du parcours, du fantôme et de l'affichage des noms peut-il passer par des touches provisoires en attendant les menus du jalon 6, et sur quelle touche et quel bouton de manette met-on Recommencer ?
   **Réponse de Hugo (20/12)** : Les touches provisoires sont ok. « Recommencer » = R au clavier, Y à la manette. (Réponse 50)
18. **Record refusé.** Une entrée dont le replay manque ou est refusé à la vérification est-elle cachée, ou affichée avec une marque ?
   **Réponse de Hugo (20/12)** : Un record non vérifié est caché. (Réponse 51)

**Point S2 (réponse 52, hors liste H1 à H18).** Course à plusieurs : confirmé.
   **Réponse de Hugo (20/12)** : Confirmé. En course à plusieurs, on voit les autres en direct, **avec une transparence légère (Hugo)** et sans contact. En soirée : 90 s d'essais (5 400 pas). En course libre : 1 course, puis 15 s (900 pas) pour finir. (Réponse 52 ; effet : « Hors périmètre », Flow à plusieurs.)

### Trous après les réponses de Hugo (questions ouvertes)

Rien n'est inventé : ces points ne sont pas dans les réponses. Les sept trous de la première série ont reçu leur réponse le 20/12 (2e série, `docs/questions/2026-12-20-reponses-hugo-serie2.md`) :

1. **Record du monde.** **Réponse de Hugo (n° 27 et 15)** : sans record perso, on montre le meilleur temps des potes, et aucun fantôme s'il n'y en a pas. Le record du monde est gris neutre avec une petite couronne ; plus de doré ni de blanc, ce qui règle aussi la question doré contre jaune (guide de style).
2. **Où garder l'ancien temps.** **Réponse de Hugo (n° 28, A)** : l'ancien temps est gardé sans être montré tant que le Profil n'existe pas.
3. **Recommencer volontaire.** **Réponse de Hugo (n° 29)** : a) après un Recommencer volontaire, on peut rejouer 0,3 s plus tard ; b) pendant le premier compte à rebours, Recommencer ne fait rien.
4. **Franchissement de l'arrivée.** **Réponse de Hugo (n° 30)** : l'arrivée compte à reculons, par le haut et en plein dash.
5. **Arrondi des médailles.** **Réponse de Hugo (n° 31)** : arrondis au centième, vers le haut.
6. **Transparence légère** des autres joueurs en course à plusieurs. **Réponse de Hugo (n° 16)** : 60 % d'opacité.
7. **Temps du créateur.** **Réponse de Hugo (n° 32)** : pas de fantôme « créateur » ; le temps du créateur reste la meilleure course de Hugo ou de Tom.

Restent ouverts après la 2e série (aucun ne bloque la piste technique) :

- **Gris et couronne du record du monde** : valeur du gris neutre (hors de la palette des joueurs, ADR 0005) et taille de la couronne ; sans effet tant qu'il n'y a pas de record du monde (le prototype n'a que le classement des potes).
- **Fantôme de son propre record** : il prend la couleur du joueur, donc la même que son stickman ; seule la transparence (35 %) les distingue. À juger à la main.
- **Enregistrement du temps du créateur** : la meilleure course de Hugo ou de Tom est-elle un replay vérifié rangé avec le parcours dans le dépôt (P) ? Codé ainsi en (P) le 27/12/2026 : le replay va dans `crates/sb_replay/creator_times/`, et un test compare la ligne de la table à son en-tête et à son temps vérifié (ADR 0022, point 6). Aucun replay n'y est encore.
- **Arrondi des médailles** : « au centième, vers le haut » en secondes ; le chrono (millisecondes) et le stockage (entier de ms) restent ceux du critère 22.

## Questions pour Tom

1. **Validation.** Valides-tu cette spec, ou que faut-il corriger avant de lancer la piste design ?
2. **Classements de l'app 480.** Ils sont partagés avec tous les développeurs du monde : nos temps, nos replays et les noms Steam des potes y seraient publics, n'importe qui peut écrire dans un classement du même nom, on ne peut ni régler « écriture de confiance » ni rien effacer. D'accord pour le concours, ou attend-on notre propre identifiant (prévu « au moment de la démo »), ou passe-t-on par un échange de fichiers sans Steam ?
3. **Fichier attaché.** `steamworks` 0.13.1 n'enveloppe ni `AttachLeaderboardUGC` ni le téléchargement du fichier d'une entrée : appelle-t-on `steamworks-sys` 0.13.0 directement depuis `sb_net` (code `unsafe`, dépendance directe de plus, même version verrouillée), fait-on passer le fantôme d'un pote par un autre chemin, ou reporte-t-on « affronter un pote » ? Les 64 `i32` de détails (256 octets) ne suffisent pas à un replay.
4. **Arrondi du temps.** De la fraction de pas à la milliseconde, arrondit-on vers le bas, au plus proche ou vers le haut ?
5. **Parcours en fichiers texte.** Compilés dans le jeu (constantes comme les arènes, couverts par `SIM_VERSION`, il faut recompiler pour essayer un changement) ou chargés au lancement (essai immédiat, mais empreinte du parcours dans chaque replay et une arène qui n'est plus une constante, ADR 0006) ?
6. **Temps dans le contrat.** Le temps d'un jeu « record » s'ajoute-t-il au trait `MiniGame` (ADR 0006 accepté, donc un nouvel ADR) ou reste-t-il une lecture propre au jeu, reliée dans `sb_replay::Game` ?
7. **Classement et versions.** Un classement par `SIM_VERSION` et par état du parcours, donc remis à zéro à chaque réglage : d'accord (lié à H14) ? *Confirmé par Hugo (réponse 47, 20/12) : le classement repart à zéro, l'ancien temps reste marqué « ancienne version ».*
8. **Qui vérifie.** Sans serveur, chaque jeu vérifie un replay téléchargé avant de l'afficher, et `record-verify` sert pour un record suspect ; une entrée refusée reste dans le classement Steam. Suffisant pour le prototype ?
9. **Versus.** Si Hugo met le versus au jalon 5 (H16), l'écris-tu dans une spec à part (réseau de classe A, sans GGRS) ? *Tranché par Hugo (réponse 49, 20/12) : le Flow à plusieurs vient à l'étape des menus, pas au jalon 5 ; sa spec à part reste à écrire.*
10. **Numéro de jeu.** Le 2 reste réservé au Roi (spec 006, tâche 16, pas encore codée) et le Parkour prend le 3 : d'accord ?
11. **Le concours.** Combien de PC et de comptes Steam (un par joueur, build avec la feature `steam`, même source), et quand ?
12. **Limites (H).** Taille maximale d'un fichier de fantôme téléchargé et nombre de pas maximal d'un record : valeurs choisies à la tâche 4 et notées dans `docs/decisions-jour.md`, ou les fixes-tu ?
13. **ADR 0008 et 0012.** Ils sont encore « Proposé » et cette spec s'appuie dessus (format, refus de version, client Steam dans le socket du duel, que le classement oblige à revoir) : les valides-tu ou les corriges-tu ?

## Réponses de Tom (19 décembre 2026)

Tom a accepté toutes les recommandations de Claude.

- **1** : spec validée.
- **11** : le concours est remis à plus tard.
- **13** : relecture des ADR 0008 et 0012 mise de côté.

- **2** : pas de classement dans l'app de test 480 (public, partagé, rien ne s'y efface). Pour le concours entre potes, les records passent par un échange de fichiers de replay, sans Steam. Le classement Steam attend notre propre identifiant d'application.
- **3** : « affronter le fantôme d'un pote » par Steam est reporté ; pas d'appel direct à `steamworks-sys`.
- **4** : le temps est arrondi vers le bas à la milliseconde.
- **5** : les parcours sont compilés dans le jeu, comme les arènes (ADR 0006), et couverts par `SIM_VERSION`.
- **6** : le temps d'un jeu « record » reste une lecture propre au Parkour, reliée dans `sb_replay::Game` ; le contrat `MiniGame` ne change pas.
- **7** : un classement par `SIM_VERSION` et par état du parcours (remis à zéro à chaque réglage).
- **8** : sans serveur, chaque jeu vérifie un replay avant de l'afficher ; suffisant pour le prototype.
- **9** : si Hugo met le versus au jalon 5, il aura sa propre spec.
- **10** : le Parkour prend le numéro de jeu 3 ; le 2 reste réservé au Roi.
- **12** : les limites d'un fantôme téléchargé (taille, nombre de pas) seront fixées avec le téléchargement ; aujourd'hui seule la valeur « sans limite » existe.

# 0002 — Règles de déterminisme de sb_sim et versions figées

- Statut : Accepté (Tom, 2026-12-17)
- Date : 2026-12-17
- Décideurs : Tom (tech lead)

## Contexte

Le rollback, les fantômes et les replays supposent que deux machines, avec le même tirage et les mêmes entrées, calculent exactement le même état. L'ADR 0001 impose une simulation en entiers à 60 pas par seconde. Il reste à fixer les unités, les arrondis et la façon dont l'outillage fait respecter les règles, avant la première ligne de code.

## Décision

### Unités et intégration

- **Positions** en `i32`, 1 px = 256 unités, y vers le bas comme Godot. Pixel = `pos.div_euclid(256)`.
- **Vitesses** en `i32`, en unités **par seconde** : course 138 240, dash 409 600, saut 289 536, double saut 259 072. Les valeurs entières des fiches tombent juste.
- **Accélérations** : variation par pas = `(a_px * 256 + 30).div_euclid(60)`, calculée une fois comme constante positive, le signe étant appliqué ensuite. Gravité : 13 653 ; 4 000 px/s² : 17 067 ; 2 000 px/s² : 8 533. Cet arrondi ne laisse pas de reste dans l'état ; l'erreur est de 0,004 % au plus sur ces valeurs. Une accélération vers une vitesse cible s'arrête exactement dessus.
- **Déplacement d'un axe**, reste `r` (de 0 à 119, en `u8`) gardé dans l'état :

```
n   = v0 + v1 + r          // v0 : après dash et sauts ; v1 : après gravité et accélérations
pos = pos + n.div_euclid(120)
r   = n.rem_euclid(120)
```

Le diviseur 120 = 60 pas × 2 pour la moyenne : une seule division, rien n'est perdu d'un pas à l'autre. **Tient en `i32`** tant que |v| ≤ 2^30 − 60 (environ 4 millions de px/s), car 2 × (2^30 − 60) + 119 = 2^31 − 1. Aucun `i64` ici. Un `i64` intermédiaire est obligatoire pour les produits (projection par un sinus, carré d'une distance).

- **Collision** : sur l'axe bloqué, position au contact, vitesse à 0 et reste à 0. L'autre axe garde sa vitesse et son reste. Toute position imposée (correction de coin, réapparition) remet à 0 le reste de l'axe déplacé, sans toucher aux vitesses pour la correction de coin.

| Vérification (calcul à la main) | Résultat | Attendu |
|---|---|---|
| Saut | 199,85 px au pas 21 | 200 |
| Double saut | 160,03 px au pas 19 | 160 |
| Dash, 9 pas | 61 440 unités = 240 px exactement | 240 |
| Dash en diagonale | 169,70 px par axe, soit 239,99 px | 240 |

Sans la moyenne (vitesse d'après gravité seule), le saut plafonne à 190,5 px.

### Ordre d'un pas

1. Lire les entrées. 2. Dash et sauts. 3. Gravité et vitesse. 4. Collisions horizontales, puis verticales. 5. Détection sol, mur, plafond pour le pas suivant.

Gauche + droite : la dernière pressée gagne. C'est résolu à la lecture des entrées (`sb_godot`), **avant GGRS** : la simulation ne reçoit qu'une direction, et son type d'entrée ne peut pas exprimer les deux.

### Sinus, tirage, somme de contrôle

- **Sinus** : un tour = 4 096 pas d'angle, échelle 16 384 (2^14). Table d'un quart de tour écrite dans le dépôt : 1 025 valeurs `i16`, environ 2 Ko, hors de l'état. Projection : `((v as i64 * s as i64) + 8192).div_euclid(16384)`. Test en entiers : repères (0, 11 585 à 45°, 16 384 à 90°), table croissante, sin² + cos² et formule de l'angle double avec une tolérance écrite.
- **Tirage** : SplitMix64, écrit dans la crate (un `u64` dans l'état, opérations `wrapping_*`). Entier dans [0, n[ : `((x >> 32) * n) >> 32`, avec `n` en `u32` ; toujours un seul tirage consommé. Test : graine 0 donne d'abord `0xE220A8397B1DCDAF`, graine 1234567 donne 6457827717110365317. Le hasard décoratif appartient à Godot et n'utilise jamais ce tirage.
- **Somme de contrôle** : FNV-1a 64 bits (départ `0xcbf29ce484222325`, multiplicateur `0x100000001b3`), octet par octet, entiers en petit-boutiste. Ordre : numéro du pas (`u32`), tirage, joueurs par emplacement croissant, puis le reste du mini-jeu ; dans chaque type, l'ordre de déclaration des champs. Booléen : 1 octet. Énumération : numéro explicite en `u8`. `Option` : 1 octet de présence, puis la valeur. `Vec` et `BTreeMap` : longueur en `u32`, puis les éléments dans l'ordre. Fonction écrite à la main (pas `derive(Hash)`), qui déstructure chaque type sans `..` : un champ oublié ne compile pas. Tout l'état y passe, restes compris.

### État

- `BTreeMap`, `Vec` ou tableaux. Ni flottant, ni horloge, ni hasard système, ni adresse mémoire, ni `usize` dans la somme.
- Clonable, sans pointeur partagé (`Rc`, `Arc`). 4 Ko au plus pour 8 joueurs avec le kit seul, contenu des `Vec` compris, vérifié par un test.

### Contrôle par l'outillage

- `sb_sim` en `#![no_std]` + `alloc` : `HashMap`, `Instant` et les sinus ou racines flottants de `std` sont hors de portée.
- `overflow-checks = true` en release : un dépassement arrête la partie au lieu de la désynchroniser en silence.
- Clippy : `float_arithmetic` en erreur ; `disallowed-types` dans `crates/sb_sim/clippy.toml`. Vérifié à la tâche 1 : ce lint bloque bien `f32` et `f64` écrits en toutes lettres, mais pas un littéral au type déduit (`let x = 1.5;`) ni `core::f64::consts`. Une recherche de texte en CI couvre ces cas (`scripts/ci/check-no-floats.sh`).
- Tests : deux exécutions identiques, sauvegarde puis restauration au milieu, replay de référence à somme figée.
- CI Windows et Linux, en debug et en release : mêmes sommes partout.

### Versions figées

| Outil | Version | Note |
|---|---|---|
| Godot | 4.7.2 | Passage à 4.8 uniquement par un nouvel ADR, quand godot-rust la prendra en charge |
| `godot` | 0.5.6 | Feature `api-4-7` |
| Rust | 1.100.1 dans `rust-toolchain.toml` | `rust-version = "1.94"` dans le workspace, minimum demandé par `godot` |
| `ggrs` | 0.13.0 | Ajoutée au jalon 2 (spec 002, tâche 1), dans `sb_net` seulement, sans feature |
| `steamworks` | 0.13.1 | Ajoutée au jalon 3 |

`Cargo.lock` est versionné.

## Alternatives écartées

- **Crate `fixed`** : on perd des types qui empêchent de mélanger les unités et des multiplications déjà écrites. Écartée, car 1/60 n'y tombe pas juste non plus, et les fiches sont déjà en 1/256 de pixel.
- **Vitesses en unités par pas** : on perd l'intégration la plus simple, sans division par 60. L'erreur serait faible (gravité 227,56 arrondie à 228, soit 0,2 %), mais chaque valeur des fiches devrait être convertie et arrondie, donc plus difficile à relire et à régler avec Hugo.
- **Flottants stricts** : on perd un code plus court et les bibliothèques de vecteurs existantes. Les opérations de base sont reproductibles, mais les sinus varient selon la plateforme, et une seule erreur passe inaperçue jusqu'à la désynchronisation en ligne.

## Conséquences

- Facile : les valeurs des fiches se lisent telles quelles dans le code, et une désynchronisation se repère au pas près.
- Difficile : un reste par axe à gérer à chaque position imposée, et des types d'unités à ne pas confondre (position, vitesse).
- `div_euclid` arrondit toujours vers le bas : deux trajets en miroir peuvent différer d'une unité (1/256 px). Accepté ; les tests de symétrie prévoient cette tolérance.
- Changer un arrondi, l'ordre d'un pas, le tirage ou la somme invalide les replays et les fantômes : il faut une nouvelle version de simulation et régénérer le replay de référence.
  La version de simulation est la constante publique `SIM_VERSION` de `crates/sb_sim/src/lib.rs` (1 depuis la tâche 12, 2 depuis la pose de glissade gardée en l'air du 18 décembre 2026, 3 depuis la spec 005 tâche 3, 4 depuis la spec 009 tâche 1, 5 depuis la spec 009 tâche 3, 6 depuis la spec 009 tâche 6, 7 depuis la spec 009 tâche 2, 8 depuis la reprise des murs à 600 pas (Hugo, 21/12, question 8), 9 depuis les règles du Last Stand (spec 006 tâche 11, décision de Tom du 21/12 : aucune somme du bac à sable ni du Sabre ne change, les fichiers figés ne portent que la nouvelle version), 10 depuis les règles du Parkour (spec 007 tâche 11, ADR 0023 : aucune somme existante ne change non plus), 11 depuis la fenêtre de parade de 14 pas au lieu de 7, au Sabre et au Last Stand (Tom, 25/12/2026, (P) à confirmer par Hugo ; alternative 9 ; spec 005 critère 5, spec 006 critère 15 : aucune somme du bac à sable ni du Parkour ne change), 12 depuis les arènes du Sabre et de Last Stand (spec 016, ADR 0025 : le numéro d'une arène non plate entre dans la somme ; aucune somme des arènes plates, du bac à sable ni du Parkour ne change), 13 pour la troisième arène du Sabre (spec 016 tâche 7, sur sa branche), 14 depuis l'entrée de Hop dans les replays (spec 017 tâche 4, ADR 0026 : aucune somme d'un autre jeu ne change) ; l'historique détaillé est dans la documentation de la constante). On la monte à chaque changement qui modifie une somme pour les mêmes entrées : règle ou valeur du kit, arrondi, ordre d'un pas, tirage, somme, géométrie des arènes. Puis on réenregistre le replay de référence (`SB_SIM_RECORD_REPLAY=1 cargo test -p sb_sim --test reference_replay`, qui écrit la version dans ses fichiers), on recopie les valeurs figées des tests longs (`FROZEN_LONG_RUN`, `crates/sb_sim/tests/determinism.rs`, `FROZEN_SABRE_RUN`, `crates/sb_sim/tests/sabre.rs`, `FROZEN_LAST_STAND_RUN`, `crates/sb_sim/tests/last_stand.rs`, `FROZEN_PARKOUR_RUN`, `crates/sb_sim/tests/parkour.rs`, et `FROZEN_HOP_RUN`, `crates/sb_sim/tests/hop.rs`, que leurs messages d'échec affichent), les sommes des routes de Flow si elles ont changé (`FROZEN_ROUTE_SUMS`, `crates/sb_sim/tests/parkour_routes.rs`, affichées aussi), puis on régénère les replays figés de `sb_replay` (`SB_REPLAY_RECORD=1 cargo test -p sb_replay --test frozen_replays`) : ceux du bac à sable à partir du nouveau replay de référence (spec 002 critère 17), celui du Duel au sabre (`crates/sb_replay/tests/data/sabre.sbr`) à partir du script écrit dans ce test (spec 003 critère 28), celui de Last Stand (`crates/sb_replay/tests/data/last_stand.sbr`) à partir du pilote partagé `crates/sb_sim/tests/last_stand/round.rs` (spec 006 critère 21), ceux de Hop (`hop.sbr`, `hop-solo.sbr`) à partir du pilote `crates/sb_replay/tests/common/hop.rs`, dont on recopie le temps vérifié (`FROZEN_HOP_TIME`, spec 017 critère 11). Depuis ce replay figé du Sabre (spec 003, tâche 5), la règle vaut aussi pour les règles du Sabre (ADR 0009, point 9) ; depuis celui de Last Stand (spec 006, tâche 21, 21 décembre 2026), pour les règles de Last Stand (ADR 0015, point 11). Pour le Parkour : ADR 0023, point 9. Limite : c'est une règle de procédure, pas un contrôle. Réenregistrer sans monter la version passe le test, qui vérifie seulement que les fichiers portent la version courante ; la relecture doit le voir.
- Risque : gdext peut intercepter une panique Rust à la frontière et laisser Godot continuer (**vérifié à la tâche 11** : gdext écrit la panique dans la sortie et Godot continue, voir `godot/tests/panic_test.gd` dans `godot-smoke.sh` ; la partie est arrêtée par `catch_unwind` dans `crates/sb_godot/src/game_loop.rs`, testé par `cargo test -p sb_godot`). `sb_godot` doit alors arrêter la partie, jamais reprendre sur un état à moitié calculé.

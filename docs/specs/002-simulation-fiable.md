# 002 — Jalon 2 : simulation fiable

## But

Prouver par des tests automatiques que le kit de mouvement supporte le rollback et se rejoue à l'identique : le test de synchronisation GGRS passe sur le kit, et un replay enregistré redonne exactement les mêmes sommes de contrôle, pas par pas. Le jalon 3 pourra alors brancher un vrai réseau sans douter de la simulation.

Sources : `docs/gdd/Equipe outils et jalons.pdf` (jalon 2 : « Le test de synchronisation passe sur le kit, les replays se rejouent à l'identique », test automatique, pas de soirée), `docs/recherches-2026-12.md` (réglages de GGRS, coût du rollback), ADR 0002 (déterminisme, somme de contrôle, versions figées), ADR 0006 (contrat `MiniGame`, format compact des entrées, prédicteur annoncé), ADR 0007 (branchement de GGRS) et ADR 0008 (format des replays). Les ADR 0007 et 0008 sont au statut « Proposé » : cette spec les suit, Tom les valide ou les corrige à son retour.

Vocabulaire :

- Un **pas** est un pas de simulation de 1/60 s ; l'**image** `f` de GGRS est l'état après `f` pas.
- La **somme** est la somme de contrôle de l'état (ADR 0002).
- L'**empreinte des pas** est le FNV-1a 64 bits des sommes de chaque pas depuis le point de contrôle précédent, calculée comme dans `crates/sb_sim/tests/reference_replay.rs`.
- L'**empreinte du fichier** est le FNV-1a 64 bits des octets d'un replay, écrite à sa fin (ADR 0008).
- Les **entrées tirées** sont des entrées produites par un générateur à graine fixe, différentes pour chaque joueur, qui tiennent les touches sur plusieurs pas (comme `long_inputs` dans `crates/sb_sim/tests/determinism.rs`). Les fonctions de tirage de `sb_sim::Rng` sont privées : chaque crate de test écrit son petit générateur.
- Les **entrées de référence décalées** : les entrées du replay de référence de la spec 001 (`crates/sb_sim/tests/reference_replay/arena.txt` et `track.txt`), où le joueur d'emplacement `k` (à partir de 0) reçoit l'entrée vide pendant `k` pas, puis les entrées de référence, puis l'entrée vide quand elles sont finies. Elles utilisent tout le kit.

## Hors périmètre

- Steam, la crate `steamworks`, le transport, les lobbies, toute session GGRS entre deux machines ou sur un faux réseau en mémoire (jalon 3).
- Le rollback dans le jeu lancé par Godot : la boucle de `sb_godot` reste sans rollback. Le lissage des corrections et le son du dash refusé joué deux fois attendent le jalon 3 (écart avec l'ADR 0006, voir « Questions pour Tom »).
- Fantômes, records, classements (jalon 5).
- Toute valeur ou règle du kit de mouvement. `SIM_VERSION` ne change pas, le replay de référence de la spec 001 n'est pas réenregistré, le trait `MiniGame` ne change pas.
- Toute montée de version : `ggrs` entre en 0.13.0 exactement (ADR 0002), rien d'autre ne bouge.

## Critères de réussite

### Crates et outillage

1. Le workspace contient `crates/sb_net` et `crates/sb_replay`. `sb_net` dépend de `ggrs = "=0.13.0"` ; `Cargo.lock` contient `ggrs` 0.13.0 et ne contient pas `steamworks`. Le diff de `Cargo.lock` ne contient que des ajouts : aucune entrée déjà verrouillée ne change de version. Si l'ajout l'exigeait, la tâche s'arrête et le note dans `docs/decisions-jour.md`. `sb_sim` n'a toujours aucune dépendance, et `sb_replay` ne dépend que de `sb_sim`.
2. `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` et `cargo test --workspace` passent. La CI lance aussi les tests de `sb_net` et de `sb_replay` en release, sous Windows et Linux. Aucune étape existante de la CI n'est retirée ni affaiblie.
3. Les garde-fous de `sb_sim` (`check-no-floats.sh`, `test-guards.sh`) passent sans changement.

### Entrées et prédiction (`sb_net`, ADR 0007)

4. `NetInput` fait l'aller-retour avec `StepInput` pour les 576 entrées valides (3 × 3 directions, 4 états pour chacun des 3 boutons). `NetInput::default()` donne `StepInput::default()`. Un `NetInput` sérialisé puis désérialisé par `serde` redonne la même valeur.
5. Des bits invalides (un axe à 3, un bit 10 à 15 à 1) donnent l'entrée vide, sans panique.
6. `HeldPredictor` : pour chacune des 576 entrées valides, la prédiction garde les directions et les trois `held`, et met les trois `pressed` à faux. Prédire deux fois de suite donne le même résultat qu'une fois.

### Rollback (`sb_net`, ADR 0007)

7. `apply_requests(game, players, requests)` exécute les requêtes de GGRS sur n'importe quel `MiniGame` : sauvegarde (clone et somme élargie en `u128`), chargement, avance. Le nombre de joueurs est donné par l'appelant, car le trait ne l'expose pas. Après une sauvegarde à l'image `f`, des pas, puis un chargement de `f`, le jeu est égal (`==`) à ce qu'il était.
8. Test de synchronisation GGRS (`SyncTestSession`) sur le bac à sable, sans aucune erreur, pour chaque combinaison : arène de test et piste ; 2 et 8 joueurs ; `check_distance` de 2 et de 7 ; délai d'entrée de 0 et de 2 images. 3 600 pas d'entrées tirées.
9. Le même test passe à 8 joueurs avec les entrées de référence décalées, dans l'arène et sur la piste, avec `check_distance` de 7 et un délai de 2 images.
10. À la fin d'une session de test de synchronisation sans délai d'entrée, la somme du jeu est celle d'une partie jouée d'une traite avec les mêmes entrées, pas par pas.
11. Le test mord : un jeu fautif écrit exprès dans les tests fait échouer la session avec `MismatchedChecksum`. Deux fautes au moins : un compteur gardé hors de l'état sauvegardé (il compte dans la somme mais n'est pas restauré), et un jeu dont le clone oublie un champ.
12. Prédiction fausse, sans GGRS dans la boucle : sur 3 600 pas d'entrées tirées à 8 joueurs, à chaque image on sauvegarde, on avance de 1 à 8 pas avec les entrées prédites par `HeldPredictor` pour les joueurs distants, on recharge, puis on rejoue avec les vraies entrées. Tout passe par `apply_requests`. Les sommes à chaque pas sont celles d'une partie jouée d'une traite. Le test vérifie aussi qu'au moins une prédiction était fausse et qu'elle a changé une somme avant la correction, sinon il ne prouve rien.
13. Coût du rollback, en release : pour 8 joueurs, 1 chargement, 8 sauvegardes et 9 pas, exécutés par `apply_requests` avec de vraies `GameStateCell`, prennent moins de 2 ms (H) en médiane sur 1 000 répétitions, soit un huitième d'une image de 16,7 ms. Le même test mesure aussi une image sans rollback (1 sauvegarde et 1 pas), qui clone le jeu une fois de plus pour pouvoir le remettre en cas d'erreur (ADR 0007) : même limite. Le test affiche les mesures ; elles sont notées dans la PR, sous Windows et Linux. En debug, le test mesure et affiche sans limite.

### Replays (`sb_replay`, ADR 0008)

14. Un replay écrit puis relu est égal à l'original : en-tête, entrées, points de contrôle. Les plages regroupent bien les pas identiques : 600 pas sans toucher à rien, à 8 joueurs, avec l'intervalle par défaut, tiennent en moins de 256 octets.
15. Rejouer un replay enregistré redonne la même somme et la même empreinte des pas à chaque point de contrôle : arène et piste, 1 et 8 joueurs, 3 600 pas d'entrées tirées.
16. Le replay de référence de la spec 001 (les deux fichiers texte) est converti au format de l'ADR 0008 avec un intervalle de 10 pas. Les sommes et les empreintes des pas sont recopiées des lignes `sum` du texte, pas recalculées par la simulation. Le replay obtenu se rejoue à l'identique, à chaque point.
17. Un replay figé dans le dépôt, pour chaque arène (`crates/sb_replay/tests/data/`, 8 joueurs, entrées de référence décalées), est rejoué par la CI sous Windows et Linux, en debug et en release. Sa régénération suit la même procédure que le replay de référence (variable d'environnement, jamais en CI) et est décrite dans l'en-tête du test. Cette étape est ajoutée à la procédure de changement de `SIM_VERSION` : dans l'ADR 0002 et dans le commentaire de la constante (`crates/sb_sim/src/lib.rs`, commentaire seulement).
18. Un écart est localisé : dans un replay valide, on retire un saut pressé au sol (l'empreinte du fichier est recalculée). La relecture rend le premier point de contrôle faux, qui est le premier point à ce pas ou après, avec le pas, les valeurs attendues et obtenues. Un second test change une entrée dont l'effet disparaît avant le point suivant (un saut tapé puis l'atterrissage, avec un intervalle assez long) : la somme du point est juste, l'empreinte des pas est fausse, et l'écart est signalé.
19. Chaque refus de l'ADR 0008 a son erreur et son test, sans panique. Les contrôles se font dans l'ordre de l'ADR : structure, puis empreinte du fichier, puis contenu. Les tests d'un champ au contenu invalide recalculent l'empreinte du fichier. Refus de structure : magie inconnue, version de format inconnue, fichier tronqué à chaque longueur possible, octets en trop, plage de durée 0, plage qui dépasse le nombre de pas, somme des durées différente du nombre de pas, intervalle de 0. Puis empreinte du fichier fausse. Refus de contenu : `SIM_VERSION` différente, jeu inconnu, longueur d'options inattendue pour le jeu, arène inconnue, 0 ou 9 joueurs, bits d'entrée invalides.
20. Rollback et replay ensemble : dans une session de test de synchronisation à 8 joueurs, `check_distance` de 7 et délai de 2 images, une par arène, les entrées reçues par `AdvanceFrame` sont enregistrées au premier passage de chaque image, avec la somme de l'état après ce pas. Le replay obtenu se rejoue à l'identique, et la somme de son dernier pas est celle du jeu de la session.

### Vérification à la main

21. Un outil en ligne de commande vérifie un fichier : `cargo run -p sb_replay --bin replay-check -- <fichier>` affiche le jeu, l'arène, le nombre de joueurs, le nombre de pas et « identique », ou le premier écart, ou le refus. Code de sortie 0 seulement si le replay est identique.
22. Dans le jeu, F5 (H) enregistre la partie en cours depuis son début dans `user://replays/` et affiche le chemin du fichier. Le fichier passe `replay-check`. Après un changement d'arène (F2), l'enregistrement repart de zéro avec la nouvelle partie.
23. Dans le jeu, F6 (H) rejoue le dernier replay enregistré : le stickman refait le parcours, les contrôles sont ignorés pendant la relecture, un texte l'indique, et la relecture s'arrête sur un message si un point de contrôle diffère. À la fin, ou sur F6, le jeu repart sur une partie neuve.
24. Aucune règle de jeu côté Godot (ADR 0001). À la relecture : aucun script de `godot/` ne lit les bits d'une entrée, ne calcule une somme ni n'écrit le contenu d'un replay ; ils appellent `sb_godot`, qui s'appuie sur `sb_replay`.

## Cas limites

| Cas | Comportement attendu |
|---|---|
| Requête de sauvegarde dont l'image n'est pas `game.step()` | Erreur de `apply_requests`, le jeu n'est pas modifié |
| Chargement d'une cellule vide | Erreur, le jeu n'est pas modifié |
| Chargement d'un état dont `step()` n'est pas l'image demandée | Erreur, le jeu n'est pas modifié |
| Avance avec un nombre d'entrées différent de `players` | Erreur, sans appeler `advance` (qui paniquerait) |
| Entrée au statut `Disconnected` | Entrée vide pour ce joueur. Ce que devient le stickman d'un joueur parti est une question de design du jalon 3 |
| Délai d'entrée de 2 images | Les deux premiers pas reçoivent l'entrée vide ; la session reste cohérente |
| Entrée prédite sans entrée précédente | GGRS prend l'entrée vide, le prédicteur n'est pas appelé. Lu dans le code de `ggrs` 0.13.0 ; ici, seul « l'entrée par défaut est l'entrée vide » est testé (critère 4). Le test de bout en bout demande une session P2P, donc le jalon 3 |
| `pressed` vrai et `held` faux (appui court), prédit | `pressed` et `held` à faux : rien n'est inventé |
| Replay de 0 pas | Valide : en-tête, aucune plage, aucun point de contrôle, empreinte du fichier |
| Plage de plus de 65 535 pas identiques | Coupée en plusieurs plages |
| Nombre de pas qui n'est pas un multiple de l'intervalle | Un dernier point de contrôle est ajouté après le dernier pas |
| Enregistreur qui reçoit un pas dans le désordre ou deux fois, ou un nombre d'entrées faux | Erreur de l'enregistreur : sous rollback, seul un pas confirmé est donné |
| Replay d'une autre `SIM_VERSION` | Refusé avant de rejouer, avec les deux versions dans le message |
| F5 pendant une relecture, ou après une panique de la simulation | Rien n'est écrit, un message le dit |
| F6 sans replay enregistré | Message, le jeu continue |
| F6 après une panique de la simulation | Rien ne repart, comme pour F2 : il faut relancer le jeu |
| Dossier `user://replays/` absent ou écriture refusée | Le dossier est créé ; en cas d'échec, message à l'écran, le jeu continue |

## Tests attendus

- **Unitaires**, `crates/sb_net` : critères 4 à 7 et les cas limites de `apply_requests`, avec le bac à sable et avec un petit jeu de test. Les requêtes sont construites à la main (`GameStateCell::default()` est public dans `ggrs` 0.13.0).
- **Synchronisation GGRS**, `crates/sb_net/tests/` : critères 8 à 11, puis 9 et 20 à la tâche 7. C'est le test principal du jalon ; la CI le lance en debug et en release.
- **Prédiction et coût**, `crates/sb_net/tests/` : critères 12 et 13.
- **Déterminisme** : les tests de la spec 001 dans `sb_sim` ne changent pas et passent toujours ; les sommes figées (`FROZEN_LONG_RUN`, replay de référence) ne bougent pas.
- **Replays**, `crates/sb_replay` : critères 14 à 19 et les cas limites du format. Les fichiers figés du critère 17 sont les replays de référence de cette crate.
- **Outil**, `crates/sb_replay` : critère 21, sur un fichier figé et sur un fichier abîmé.
- **Godot** : critères 22 à 24. La logique d'enregistrement et de relecture est dans `sb_godot`, testée sans lancer Godot ; un script de `godot-smoke.sh` enregistre, relit et vérifie un fichier sans affichage.

## Découpage

| # | Tâche | Agent | Dépend de | Taille (≤ 1/2 journée) | Vérification |
|---|---|---|---|---|---|
| 1 | Crates `sb_net` (avec `ggrs` 0.13.0) et `sb_replay`, vides mais compilées et testées ; étape de CI pour leurs tests en release ; commandes dans `CLAUDE.md` | session principale | — | 1/4 j | 1 à 3 |
| 2 | `NetInput`, `HeldPredictor`, `SbConfig`, `apply_requests`, leurs tests, et le générateur d'entrées tirées des tests de `sb_net` (`crates/sb_net/tests/common/`) | `net-dev` | 1 | 1/2 j | 4 à 7, cas limites de `apply_requests` |
| 3 | Test de synchronisation GGRS sur le kit, et preuve qu'il mord | `net-dev` | 2 | 1/2 j | 8, 10, 11 |
| 4 | Test de prédiction fausse et mesure du coût du rollback | `net-dev` | 3 | 1/2 j | 12, 13 |
| 5a | Format des replays : type, écriture, lecture, refus | `sim-dev` (crate `sb_replay` seulement) | 1 | 1/2 j | 14, 19, cas limites du format |
| 5b | Enregistreur, relecture avec localisation de l'écart, création du jeu d'après l'en-tête | `sim-dev` (crate `sb_replay` seulement) | 5a | 1/2 j | 15, 18, cas limites de l'enregistreur |
| 6 | Lecture du format texte de la spec 001 (module public de `sb_replay`), conversion, fichiers figés à 8 joueurs, outil `replay-check`, procédure de `SIM_VERSION` | `sim-dev` (`sb_replay`, plus un commentaire dans `sb_sim` et l'ADR 0002) | 5b | 1/2 j | 16, 17, 21 |
| 7 | Rollback et replay ensemble, entrées de référence dans le test de synchronisation | `net-dev` | 4, 6 | 1/2 j | 9, 20 |
| 8a | Enregistrement dans le jeu (F5) | `godot-dev` | 6 | 1/2 j | 22, 24 |
| 8b | Relecture dans le jeu (F6) | `godot-dev` | 8a | 1/2 j | 23, 24 |

Les tâches 2 à 4 (`sb_net`) et 5a à 6 (`sb_replay`) avancent en parallèle après la tâche 1 : deux files, une par crate, qui ne touchent pas les mêmes fichiers. Dans chaque file, les tâches se suivent. Chaque tâche a sa branche et sa PR, relue par le `reviewer`. Les PR des tâches 2, 3, 4 et 7 touchent au rollback : relecture à 3 relecteurs (`SWARM.md`, moment 2). Les tâches 8a et 8b sont les seules qui touchent au jeu lancé ; le jalon est atteint sans elles (critères 1 à 21).

## Questions pour Hugo

Aucune ne bloque le code. Notées dans `docs/decisions-jour.md` :

- Que devient le stickman d'un joueur déconnecté (immobile, retiré, piloté) ? Ici, il reçoit l'entrée vide. À trancher au jalon 3.
- Touches F5 et F6 et textes affichés : provisoires (H), ce sont des outils de développement.
  **Réponse de Hugo (20/12, n° 96)** : on garde ces touches d'enregistrement jusqu'à l'étape des menus ; elles passent ensuite dans un menu réservé aux développeurs.
- Le stickman d'un joueur déconnecté : **tranché par Hugo le 20/12 (n° 22)** : un bot reprend le stickman tout de suite (détail dans la spec 006).

## Questions pour Tom

- Valider ou corriger les ADR 0007 et 0008, écrits en autonomie et laissés au statut « Proposé ».
- Écart avec un ADR accepté : l'ADR 0006 dit de revoir « au jalon 2 » le son du dash refusé joué deux fois et le lissage des corrections. Cette spec les repousse au jalon 3, car ils ne se voient qu'avec de vraies prédictions fausses dans le jeu lancé, donc avec une session en réseau. D'accord ?
- Limite de 2 ms du critère 13 (H) : assez large pour la CI, assez serrée pour voir une régression ?
- Cette spec n'a pas été validée par Tom avant le découpage : il a demandé le 18 décembre 2026 de l'enchaîner sans attendre, après relecture par le `reviewer` contre les ADR 0002 et 0006. Les points de cette relecture (2 bloquants, 10 à corriger, 11 mineurs) sont intégrés ici et dans les ADR 0007 et 0008.

# Rapport du jour, vendredi 18 décembre 2026

Le jalon 2 de Hugo, « Simulation fiable », est atteint au sens de la spec 002 : le test de synchronisation de GGRS passe sur le kit de mouvement, et les replays se rejouent à l'identique. Les dix tâches de la spec sont fusionnées dans `main`, chacune avec la CI verte sous Windows et Linux.

Trois réserves avant de dire le jalon « fini » :

- **Tu n'as pas validé la spec 002** avant le découpage (tu avais demandé d'enchaîner). Elle a été relue par le `reviewer` contre les ADR 0002 et 0006.
- **Les ADR 0007 et 0008 sont au statut « Proposé »** : c'est toi qui les acceptes ou les corriges.
- **Rien n'a été regardé à l'écran.** F5 et F6 sont testés sans affichage seulement.

Rien ne touche à Steam ni au réseau réel. Aucune version de crate ni de Godot n'a été montée. Une crate est entrée : `ggrs` 0.13.0, avec ses dépendances. `serde` et `bincode`, qu'elle amène, sont déclarées directement aux versions qu'elle avait verrouillées. Aucune valeur du kit n'a changé, `SIM_VERSION` reste à 2.

## PR fusionnées

| PR | Tâche | Contenu | Relecture |
|---|---|---|---|
| 23 | Spec | Spec 002 (24 critères, 10 tâches), ADR 0007 et 0008 | `reviewer` |
| 24 | 1 | Crates `sb_net` et `sb_replay`, `ggrs` 0.13.0, une étape de CI ajoutée (tests en release) | `reviewer` |
| 25 | 2 | `NetInput`, `HeldPredictor`, `SbConfig`, `apply_requests` | 3 relecteurs |
| 26 | 5a | Format des fichiers de replay `.sbr` | `reviewer` |
| 27 | 3 | Test de synchronisation de GGRS sur le kit, 2 et 8 joueurs | 3 relecteurs |
| 28 | 5b | Enregistreur et relecture des replays | `reviewer` |
| 29 | 4 | Prédiction fausse puis correction ; coût du rollback ; une étape de CI qui affiche ce coût | 3 relecteurs |
| 30 | 6 | Lecture du replay de référence de la spec 001, replays figés à 8 joueurs, outil `replay-check` | `reviewer` |
| 31 | 7 | Entrées de référence dans le test de synchronisation ; rollback et replay ensemble | 3 relecteurs |
| 32 | 8a | F5 enregistre la partie dans `user://replays/` | `reviewer` |
| 33 | 8b | F6 rejoue le dernier replay | `reviewer` |

Toutes sont dans `docs/a-relire-hugo.md`.

## PR ouvertes

Aucune. Aucune tâche n'a échoué.

## Ce que prouvent les tests

- **Synchronisation** : avec GGRS qui revient 7 images en arrière à chaque image, la partie donne les mêmes sommes qu'une partie jouée d'une traite. Vérifié avec 3 600 pas d'entrées tirées (2 et 8 joueurs, arène et piste) et avec le replay de référence de la spec 001 joué par 8 joueurs décalés. Chaque joueur y vit exactement la partie de référence, donc coyote time, buffer de saut et bunnyhop passent par le rollback.
- **Prédiction fausse** : sur 25 200 entrées prédites, 10 672 sont fausses ; après chargement et rejeu, les sommes sont celles de la partie jouée d'une traite. Sans la correction, 3 599 pas sur 3 600 sont faux.
- **Coût d'un rollback complet à 8 joueurs** (1 chargement, 8 sauvegardes, 9 pas), médiane sur 1 000, en release :

| Machine | Arène | Piste |
|---|---|---|
| CI Linux | 15,8 µs | 14,7 µs |
| CI Windows | 12,8 µs | 8,6 µs |
| Ton PC | 13,6 µs | 9,0 µs |

  La limite du test est 2 ms. Une image sans rollback coûte moins de 2 µs.
- **Replays** : les deux fichiers figés à 8 joueurs se rejouent à l'identique en debug et en release, sous Windows et Linux. Un replay enregistré pendant une partie sous rollback se rejoue à l'identique.

## Ce qu'on peut vérifier à la main

1. **Les tests du jalon** :

```
cargo test -p sb_net -p sb_replay
```

2. **Le coût du rollback sur ta machine** :

```
cargo test -p sb_net --release --test rollback_cost -- --nocapture
```

3. **L'outil de vérification d'un replay**, qui doit finir par « Résultat : identique » :

```
cargo run -p sb_replay --bin replay-check -- crates/sb_replay/tests/data/arena.sbr
```

4. **Qu'un changement de règle est vu.** Change une valeur du kit dans `crates/sb_sim` sans monter `SIM_VERSION`, lance `cargo test -p sb_replay --test frozen_replays` : le test doit échouer en donnant la procédure. Annule ensuite le changement.
5. **F5 et F6 dans le jeu, jamais vus à l'écran.** Lance le jeu (`cargo build`, puis Godot sur `godot/`), joue quelques secondes, puis :
   - F5 : un message en bas à gauche donne le chemin du fichier. À regarder : place, taille, lisibilité.
   - F6 : le stickman refait le parcours, un texte en haut dit que les contrôles sont ignorés. Appuie sur des touches : rien ne doit changer. À la fin, une partie neuve repart.
   - F6 pendant la relecture : elle s'arrête, partie neuve.
   - F2 puis F5 puis F6 depuis l'autre arène : la relecture doit afficher l'arène du replay.
   - Le fichier écrit par F5 passe `replay-check`.

## Décisions prises

Le détail est dans `docs/decisions-jour.md`. À valider ou corriger :

- **ADR 0007** (GGRS branché dans `sb_net` par `apply_requests`, prédiction « touches tenues, aucun nouvel appui ») et **ADR 0008** (format `.sbr`), au statut « Proposé ».
- **Limite de 2 ms** pour le coût du rollback : elle est 125 fois au-dessus de la pire mesure. Tu peux la serrer.
- **Son du dash refusé joué deux fois et lissage des corrections** : l'ADR 0006 les prévoyait au jalon 2, la spec 002 les repousse au jalon 3, car ils ne se voient qu'avec de vraies prédictions fausses dans le jeu. C'est un écart avec un ADR accepté.
- **F5** : la partie est enregistrée en continu depuis son début, F5 écrit sans rien arrêter. Le nom du fichier est en heure UTC. Une partie de plus de 24 h est écrite, mais la relecture la refuse.
- **F6** : sur un écart, la relecture reste figée jusqu'à F6 ; F2 et F5 sont refusés pendant une relecture ; une panique de la simulation pendant une relecture arrête le jeu.
- **CI** : deux étapes ajoutées (tests de `sb_net` et `sb_replay` en release, affichage du coût du rollback). Aucune étape existante n'a été modifiée.

Question de game design laissée à Hugo, non tranchée : que devient le stickman d'un joueur déconnecté ? Aujourd'hui il reçoit l'entrée vide.

## Limites connues

- **Aucune session P2P.** Tout tourne dans un seul processus. Le test de prédiction fausse imite à la main ce qu'envoie une session P2P ; la preuve avec GGRS dans la boucle attend le jalon 3.
- **Enregistrer en ligne** : au jalon 3, il faudra enregistrer les images confirmées, pas le premier passage, qui sera prédit. Les tests d'aujourd'hui ne couvrent pas ce cas.
- **Le jeu lancé par Godot n'a pas de rollback** : la boucle de `sb_godot` reste celle du jalon 1.
- **Régénérer les replays figés sans monter `SIM_VERSION`** fait repasser le test : c'est la relecture de la PR qui doit le voir, comme pour le replay de référence.
- **Sur la piste**, le replay de référence ne passe que par 7 poses (ni glissade, ni mur, ni plafond). L'arène couvre les 11.
- **F5** : la mémoire de l'enregistrement grandit avec la partie (quelques dizaines de Mo par jour de jeu), et l'écriture se fait sur le fil principal.
- **F6** : le dernier pas d'un replay est joué mais pas affiché. L'ADR 0006 dit que Godot relit l'arène « au lancement et à F2 » ; c'est maintenant aussi au début et à la fin d'une relecture, et l'ADR n'a pas été mis à jour.

## Ménage

- `.claude/worktrees/` ne contient plus que `_nuit`.
- Les branches locales `worktree-agent-*` et les branches distantes des PR fusionnées n'ont pas été supprimées.

---
name: preuve
description: Choisit la preuve la moins chère qui suffit pour un lot de Stickman Battle, et rend PASS, FAIL ou UNVERIFIED avec preuves. Utiliser avant de rendre un lot et avant de dire qu'une tâche est finie.
---

# La preuve d'un lot

Règle : **la preuve la moins chère qui répond à la question.** On monte l'échelle jusqu'au barreau du lot, on s'arrête au premier échec. La preuve d'un lot se fait en local : les tests des crates touchées, le lint, `godot-smoke.sh` si le pont ou Godot sont touchés. La CI GitHub (Windows et Linux) est la preuve du passage quotidien, pas celle de chaque lot (décision de Tom du 25 décembre 2026). Les lancements longs passent par `test-runner`.

| Le lot touche | Preuve en local, dans l'arbre de l'agent |
|---|---|
| Docs, specs, ADR | relecture ; aucun lancement |
| Une règle dans `sb_sim` | `cargo test -p sb_sim`, `bash scripts/ci/check-no-floats.sh` ; un test de déterminisme pour toute logique nouvelle (même graine, mêmes entrées, même somme de contrôle) |
| Le rollback, le réseau, les replays | `cargo test -p sb_net -p sb_replay` ; test de synchronisation GGRS sur 600 pas au moins pour un jeu nouveau |
| Le pont `sb_godot` | `cargo build`, puis `bash scripts/ci/godot-smoke.sh` (demande `GODOT4_BIN`) |
| Un script ou une scène Godot | le test du dossier `godot/tests/` qui couvre l'écran ou le système, sans affichage ; `bash scripts/ci/godot-smoke.sh` |
| Ce qui se voit | une capture regardée : `scripts/dev/capture-menus.sh` pour les menus, l'outil de capture du système sinon ; une seule fenêtre de jeu à la fois sur la machine |
| Ce qui s'entend | l'extrait écouté par Tom ; à défaut, les niveaux mesurés, et « pas entendu » dit avec le lot |
| Le groupe à plusieurs | `scripts/dev/room-local.sh --headless <N> <dossier>` ; « jamais joué à plus d'un PC » reste vrai tant que personne ne l'a fait |
| Steam entre deux PC | personne d'autre que Tom et Hugo : `docs/duel-a-la-main.md`, résultat noté dans `docs/playtests/` |

Avant de rendre le lot, dans tous les cas où du Rust change : `cargo fmt --all` et `cargo clippy --workspace --all-targets -- -D warnings` (le hook de fin de tour les relance de toute façon).

## Ce qu'on ne fait pas pour un lot

- Relancer toute la suite en `--release`, le test long à 8 joueurs ou la mesure du coût de rollback « pour être sûr » : la CI le fait au passage quotidien. En local, `dir-qualite` lance les tests en version optimisée à chaque paquet intégré à la branche du jour (environ deux minutes).
- Rejouer la preuve d'un autre lot.
- Affaiblir un test pour qu'il passe, ou modifier la CI pour faire passer un lot.

## Verdict

- **PASS** : le barreau du lot a tourné et réussi. Dis lequel, avec la ligne utile de la sortie.
- **FAIL** : la commande, le test, le fichier et la ligne.
- **UNVERIFIED** : le barreau n'a pas pu tourner, ou le lot touche ce que seul un essai à la main prouve. Dis lequel et pourquoi. Ce n'est pas un PASS.

Un code de sortie 0 de Godot ne suffit pas : la sortie ne doit contenir ni `SCRIPT ERROR` ni `ERROR:`. Cinq tentatives de correction au plus, puis explique le blocage. N'attends jamais en boucle : au bout de cinq minutes sans réponse, rends UNVERIFIED avec ce qui reste à prouver.

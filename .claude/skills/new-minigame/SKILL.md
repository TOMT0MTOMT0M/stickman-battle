---
name: new-minigame
description: Procédure pour ajouter un mini-jeu de bout en bout (simulation, réseau, affichage, tests). Utiliser quand une spec de mini-jeu est validée. Brouillon à affiner après le premier jeu du prototype.
disable-model-invocation: true
---

# Ajouter un mini-jeu

Prérequis : une spec validée dans `docs/specs/`. Sinon, lance d'abord `/spec`.

1. **Simulation** (`sim-dev`) : un module `crates/sb_sim/src/games/<nom>/` qui suit le contrat commun des mini-jeux (joueurs + tirage + entrées → état + classement). Tests de règles et test de déterminisme.
2. **Réseau** (`net-dev`) : vérifier sa classe réseau dans le GDD (A, B ou C) et l'intégration ; test de synchronisation GGRS sur 600 pas au moins. `dir-reseau` en sommeil : le raccord au chemin en ligne existant est fait par `dir-regles` avec un `net-dev` ponctuel.
3. **Affichage** (`godot-dev`) : une scène `godot/games/<nom>/` qui ne fait que dessiner l'état, avec le thème et les couleurs du GDD.
4. **Replay de référence** : enregistrer une partie courte, l'ajouter aux replays que la CI rejoue sur Windows et Linux.
5. **Relecture** : `reviewer` contre la spec, puis le lot est rendu (`/fin-de-lot`).
6. **Partie test** : le jeu n'est fini qu'après une vraie partie entre potes, dont une en ligne avec un ami. Noter les retours dans la spec.

Les étapes 1 et 3 peuvent tourner en parallèle une fois l'interface d'état fixée.

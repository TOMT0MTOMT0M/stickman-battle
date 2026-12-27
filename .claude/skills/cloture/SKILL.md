---
name: cloture
description: Ferme une session du studio Stickman Battle - plus rien qui tourne, chaque lot rangé, une version à jouer, le rapport. Utiliser au point d'étape, en fin de session, ou dès que Tom veut jouer.
---

# Clôture

But : Tom peut jouer, et une session neuve peut repartir demain sans rien demander à personne.

## Pour une direction

1. Ne lance plus rien. Chaque agent en cours : il finit dans le quart d'heure, ou il s'arrête et dépose ce qu'il a sur sa branche (commit « WIP » local, noté dans le tableau ; le producteur le pousse en sauvegarde).
2. Chaque lot fini passe par `/fin-de-lot`.
3. Aucune commande de fond, aucune attente, aucune fenêtre de jeu ouverte par toi ou tes agents.
4. Copies des lots intégrés : supprimées (`bash scripts/dev/menage.sh`, puis `--faire`).
5. Tableau « Reprise à neuf » à jour, puis une ligne au producteur : `clos : <n> lots pas intégrés, <n> intégrés, reste : <le premier lot de la prochaine session>`.
6. Dis « prêt pour la remise à zéro » : « Reprise à neuf » contient ce que la charte demande (« Remise à zéro des directions »).

## Pour `dir-qualite`, en plus

- Les lots prêts réunis dans la branche du jour (`git merge --no-ff`), le contrôle complet en local une fois par paquet (`sb_godot` en `--release` compris), et les conflits.
- Une fois l'intégration faite : quel commit de la branche du jour est bon à jouer, son nom de version et son export, les contrôles passés sur ce commit et ce qui n'a pas été couvert, et **comment le lancer** (commande ou raccourci, arguments, ce qui demande deux PC).
- La liste de ce qui n'a jamais été joué à la main, à jour.
- Au passage quotidien, sur la branche du jour : les choix de `.studio/choix-p/` reportés dans `docs/decisions-jour.md`, et les lignes manquantes de `docs/a-relire-hugo.md`, une par lot intégré.

## Pour le producteur

1. **Vérifie toi-même, sans demander aux directions** : les sessions n'ont plus de tâche en cours ; sur la machine, plus de processus de jeu ni de compilation lancé par le studio. N'arrête que ce que le studio a lancé.
2. Intégration : fais intégrer les lots relus et prouvés. Les autres sont listés pour Tom. Sauvegarde en ligne : pousse sur `origin` la branche du jour et les branches non réunies, sans PR, jamais vers `main`, jamais en force. Puis le ménage (`bash scripts/dev/menage.sh`, puis `--faire`). Le passage par GitHub, une fois par 24 heures, quand Tom dit qu'il éteint le PC, sinon au point d'étape du soir, rapport compris : PR de la branche du jour vers `main`, CI, fusion si elle est verte sur Windows et Linux (décisions de Tom des 25 et 27 décembre 2026).
3. Le rapport, sur une branche de docs écrite dans un arbre à part, puis intégrée à la branche du jour (l'arbre principal ne change pas de branche) : `docs/rapport-jour.md` sur le modèle des précédents (ce qui est fini, ce qui ne l'est pas, les réserves, les lots intégrés et ceux qui ne le sont pas, les décisions prises, ce qui attend Hugo, ce qui attend Tom). Franc : « rien n'a été joué à la main » s'écrit en tête si c'est le cas.
4. À Tom, court : ce qu'il peut jouer et comment, ce qu'il doit décider, ce que Hugo doit voir.
5. Les directions restent ouvertes si la session reprend dans la journée, après remise à zéro (vider, puis consigne courte). Sinon, propose à Tom de les archiver ; ne le fais que sur son oui.

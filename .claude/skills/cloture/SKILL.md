---
name: cloture
description: Ferme une session du studio Stickman Battle - plus rien qui tourne, chaque lot rangé, une version à jouer, le rapport. Utiliser au point d'étape, en fin de session, ou dès que Tom veut jouer.
---

# Clôture

But : Tom peut jouer, et une session neuve peut repartir demain sans rien demander à personne.

## Pour une direction

1. Ne lance plus rien. Chaque agent en cours : il finit dans le quart d'heure, ou il s'arrête et dépose ce qu'il a sur sa branche (commit « WIP » poussé, noté dans le tableau, pas de PR).
2. Chaque lot fini passe par `/fin-de-lot`.
3. Aucune commande de fond, aucune attente, aucune fenêtre de jeu ouverte par toi ou tes agents.
4. Arbres des PR fusionnées : supprimés.
5. Tableau « Reprise à neuf » à jour, puis une ligne au producteur : `clos : <n> PR ouvertes, <n> fusionnées, reste : <le premier lot de la prochaine session>`.

## Pour `dir-qualite`, en plus

- L'ordre de fusion conseillé des PR vertes et relues, et les conflits prévisibles.
- Une fois les fusions faites : quel commit de `main` est bon à jouer, la CI de ce commit, et **comment le lancer** (commande ou raccourci, arguments, ce qui demande deux PC).
- La liste de ce qui n'a jamais été joué à la main, à jour.
- Les lignes manquantes de `docs/a-relire-hugo.md`.

## Pour le producteur

1. **Vérifie toi-même, sans demander aux directions** : les sessions n'ont plus de tâche en cours ; sur la machine, plus de processus de jeu ni de compilation lancé par le studio. N'arrête que ce que le studio a lancé.
2. Fusions : celles que Tom a autorisées, dans l'ordre de `dir-qualite`. Les autres sont listées pour lui.
3. Le rapport, par une PR de docs écrite dans un arbre à part (l'arbre principal ne change pas de branche) : `docs/rapport-jour.md` sur le modèle des précédents (ce qui est fini, ce qui ne l'est pas, les réserves, les PR fusionnées et ouvertes, les décisions prises, ce qui attend Hugo, ce qui attend Tom). Franc : « rien n'a été joué à la main » s'écrit en tête si c'est le cas.
4. À Tom, court : ce qu'il peut jouer et comment, ce qu'il doit décider, ce que Hugo doit voir.
5. Les directions restent ouvertes si la session reprend dans la journée. Sinon, propose à Tom de les archiver ; ne le fais que sur son oui.

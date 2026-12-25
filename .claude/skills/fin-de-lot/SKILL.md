---
name: fin-de-lot
description: Clore un lot dans le studio Stickman Battle - vérifier qu'il est vraiment fini, commité sur sa branche locale, mettre le tableau à jour, une ligne au producteur. À utiliser par une direction à chaque fin de lot, et avant d'écrire à une autre session.
---

# Fin de lot

Chaque message reçu par une session lui fait relire tout son contexte. La règle : écrire dans les fichiers, parler peu.

## 1. Le lot est-il fini ?

1. **Conforme à sa tâche** : les critères de réussite visés par la tâche sont couverts par un test, les cas limites aussi. La preuve du lot a tourné dans l'arbre de l'agent (`/preuve`), et son verdict est dit avec le lot.
2. **Relu** : `reviewer` contre la spec. Une seule relecture Sonnet par lot ; à trois seulement si le lot change les règles d'un jeu ou le cœur du réseau (session GGRS, rollback, format des paquets). Les points retenus sont corrigés ; ceux qu'on écarte sont dits avec le lot, avec la raison.
3. **Branché dans le jeu** : on y arrive par le menu ou par un argument de lancement dit avec le lot. Si le branchement est chez une autre direction : écris-lui le point exact (fichier, fonction) dans son tableau, et marque le lot « pas branché » dans le tien.
4. **Vu ou entendu**, pour ce qui se voit ou s'entend : capture regardée par toi, `juge` passé si c'est un gros lot visible.
5. **Documenté sur la même branche** : spec mise à jour si le lot s'en écarte, fiche si une règle a bougé (jamais `docs/gdd/`), `.studio/choix-p/<branche>.md` (hors de git) pour tout choix pris sans source, avec son alternative, `SIM_VERSION` et replay de référence si une règle change.
6. **Ce qui manque est dit** : pas joué à la main, pas essayé à deux PC, pas entendu.

## 2. La branche

- Une branche locale par tâche (`feat/<spec>-<sujet>`, `fix/…`, `docs/…`), dans un arbre fourni par l'application, partie du bout de la branche du jour. Un message de commit en anglais. Le lot dit : spec et tâche, ce qui change pour le joueur, la preuve, comment lancer pour voir, ce qui n'a pas été essayé.
- L'agent a commité sur sa branche, dans son arbre. Rien n'est poussé, aucune PR, aucune attente de la CI GitHub (décision de Tom du 25 décembre 2026). La branche de `T:\stick` ne bouge pas.
- Jamais de commit sur `main`, jamais de force-push. Si la branche du jour a bougé : la fusionner dans la branche du lot, pas de réécriture.
- Tu n'intègres pas. Le producteur fait intégrer le lot à la branche du jour par `dir-qualite` et répond « intégré » ; un lot qui en dépend part à ce moment-là.
- Intégration retirée sur un contrôle rouge, ou CI rouge au passage quotidien : c'est ton lot suivant, avant tout autre.

## 3. Le tableau

`.studio/<direction>.md`, section « Reprise à neuf » : le lot passe dans « Lots pas encore intégrés », la place d'agent libérée reçoit le lot suivant.

## 4. Une ligne au producteur

`Lot <quoi> : branche <b>, commit <sha>, spec <n> tâche <n>, prouvé en local : <commandes>, pas lancé : <quoi>, relu : <qui>, branché : <oui/non>, joué : <oui/non>`

Rien d'autre. Pas d'accusé de réception, pas de récit. Blocage : une ligne qui dit ce qui bloque et ce que tu proposes.

## 5. Après l'intégration

Supprime l'arbre de l'agent (`git worktree remove <chemin>`, `--force` seulement après avoir vérifié qu'il ne reste rien d'utile dedans). Au passage quotidien, `dir-qualite` ajoute la ligne dans `docs/a-relire-hugo.md` si Hugo n'a pas relu.

## Contexte à 70 %, ou fin de chantier

Plus rien qui tourne, tableau à jour, correctifs hors branche rangés et notés dans le tableau, puis « prêt pour la remise à zéro » au producteur. Même chose après un changement de méthode et à chaque point d'étape (charte, « Méthode depuis le 25 décembre 2026 au soir »). Tu repartiras de « Reprise à neuf », mémoire vide.

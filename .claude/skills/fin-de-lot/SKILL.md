---
name: fin-de-lot
description: Clore un lot dans le studio Stickman Battle - vérifier qu'il est vraiment fini, commité sur sa branche locale, mettre le tableau à jour, une ligne au producteur. À utiliser par une direction à chaque fin de lot, et avant d'écrire à une autre session.
---

# Fin de lot

Chaque message reçu par une session lui fait relire tout son contexte. La règle : écrire dans les fichiers, parler peu.

## 1. Le lot est-il fini ?

Les six points de la charte (« Méthode depuis le 27 décembre 2026 »), plus la relecture. Le sixième, la copie supprimée, se fait après l'intégration (partie 5).

1. **Commité et conforme à sa tâche**, preuve écrite : les critères de réussite visés par la tâche sont couverts par un test, les cas limites aussi. La preuve du lot a tourné dans l'arbre de l'agent (`/preuve`), et son verdict est dit avec le lot.
2. **Relu** : `reviewer` contre la spec. Un seul relecteur, en Opus ; trois de front si le lot touche les règles d'un jeu, le rollback, le réseau, les sauvegardes ou les replays. Les points retenus sont corrigés ; ceux qu'on écarte sont dits avec le lot, avec la raison.
3. **Branché dans le jeu** : on y arrive par le menu ou par un argument de lancement dit avec le lot. Si le branchement est chez une autre direction : écris-lui le point exact (fichier, fonction) dans son tableau, et marque le lot « pas branché » dans le tien.
4. **Vu ou entendu**, pour ce qui se voit ou s'entend : capture regardée par toi, ou extrait écouté (à défaut, « pas entendu » est dit). Le `juge` passe après le commit, sans retenir le lot suivant ; deux passages au plus.
5. **Documenté sur la même branche** : spec mise à jour si le lot s'en écarte, fiche si une règle a bougé (jamais `docs/gdd/`), `.studio/choix-p/<branche>.md` (hors de git) pour tout choix pris sans source, avec son alternative, `SIM_VERSION` et replay de référence si une règle change.
6. **Ce qui manque est dit** : pas joué à la main, pas essayé à deux PC, pas entendu.

## 2. La branche

- Une branche locale par tâche (`feat/<spec>-<sujet>`, `fix/…`, `docs/…`), dans un arbre fourni par l'application, partie du bout de la branche du jour. Un message de commit en anglais. Le lot dit : spec et tâche, ce qui change pour le joueur, la preuve, comment lancer pour voir, ce qui n'a pas été essayé.
- L'agent a commité sur sa branche, dans son arbre. Aucune PR, aucune attente de la CI GitHub. Tu ne pousses pas : le producteur pousse la sauvegarde en ligne au point d'étape. La branche de `T:\stick` ne bouge pas.
- Jamais de commit sur `main`, jamais de force-push. Si la branche du jour a bougé : la fusionner dans la branche du lot, pas de réécriture.
- Tu réunis les lots de tes agents en un paquet et tu le rends en une fois. Un lot Rust n'y entre qu'avec `cargo clippy --all-targets -- -D warnings` passé sur ses crates. Tu n'intègres pas à la branche du jour : le producteur le fait faire par `dir-qualite` et répond « intégré » ; un lot qui en dépend part à ce moment-là.
- Intégration retirée sur un contrôle rouge, ou CI rouge au passage quotidien : c'est ton lot suivant, avant tout autre.

## 3. Le tableau

`.studio/<direction>.md`, section « Reprise à neuf » : le lot passe dans « Lots pas encore intégrés », la place d'agent libérée reçoit le lot suivant.

## 4. Une ligne au producteur

`Lot <quoi> : branche <b>, commit <sha>, spec <n> tâche <n>, prouvé en local : <commandes>, pas lancé : <quoi>, relu : <qui>, branché : <oui/non>, joué : <oui/non>`

Rien d'autre. Pas d'accusé de réception, pas de récit. Blocage : une ligne qui dit ce qui bloque et ce que tu proposes.

## 5. Après l'intégration

Supprime la copie de travail : `bash scripts/dev/menage.sh` liste, `--faire` supprime. Jamais `git worktree remove --force`. Le lot n'est fini qu'à ce moment-là. Au passage quotidien, `dir-qualite` ajoute la ligne dans `docs/a-relire-hugo.md` si Hugo n'a pas relu.

## Contexte à 70 %, ou fin de chantier

Plus rien qui tourne, tableau à jour, correctifs hors branche rangés et notés dans le tableau, puis « prêt pour la remise à zéro » au producteur. Même chose après un changement de méthode et à chaque point d'étape (charte, « Remise à zéro des directions »). Tu repartiras de « Reprise à neuf », mémoire vide.

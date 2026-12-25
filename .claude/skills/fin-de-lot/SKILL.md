---
name: fin-de-lot
description: Clore un lot dans le studio Stickman Battle - vérifier qu'il est vraiment fini, ouvrir la PR, mettre le tableau à jour, une ligne au producteur. À utiliser par une direction à chaque fin de lot, et avant d'écrire à une autre session.
---

# Fin de lot

Chaque message reçu par une session lui fait relire tout son contexte. La règle : écrire dans les fichiers, parler peu.

## 1. Le lot est-il fini ?

1. **Conforme à sa tâche** : les critères de réussite visés par la tâche sont couverts par un test, les cas limites aussi. La preuve du lot a tourné dans l'arbre de l'agent (`/preuve`), et son verdict est écrit dans la PR.
2. **Relu** : `reviewer` contre la spec. Règles d'un jeu, rollback ou réseau : relecture à trois, ou relecture unique Sonnet si la session est en mode économe. Les points retenus sont corrigés ; ceux qu'on écarte sont dits dans la PR, avec la raison.
3. **Branché dans le jeu** : on y arrive par le menu ou par un argument de lancement écrit dans la PR. Si le branchement est chez une autre direction : écris-lui le point exact (fichier, fonction) dans son tableau, et marque le lot « pas branché » dans le tien.
4. **Vu ou entendu**, pour ce qui se voit ou s'entend : capture regardée par toi, `juge` passé si c'est un gros lot visible.
5. **Documenté dans la même PR** : spec mise à jour si le lot s'en écarte, fiche si une règle a bougé (jamais `docs/gdd/`), `docs/decisions-jour.md` pour tout choix pris sans source, `SIM_VERSION` et replay de référence si une règle change.
6. **Ce qui manque est dit** : pas joué à la main, pas essayé à deux PC, pas entendu.

## 2. La PR

- Une branche par tâche (`feat/<spec>-<sujet>`, `fix/…`, `docs/…`), un titre en anglais, un corps qui dit : spec et tâche, ce qui change pour le joueur, la preuve, comment lancer pour voir, ce qui n'a pas été essayé.
- L'agent a commité sur sa branche, dans son arbre. Tu pousses cette branche et tu ouvres la PR depuis cet arbre (`git -C <arbre> push -u origin <branche>`, puis `gh pr create`), sans toucher à la branche de `T:\stick`.
- Jamais de commit sur `main`, jamais de force-push. Si `main` a bougé : fusionner `main` dans la branche, pas de réécriture.
- Tu ne fusionnes pas. Tom fusionne, ou le producteur si Tom l'a dit pour la session.
- CI rouge : c'est ton lot suivant, avant tout autre.

## 3. Le tableau

`.studio/<direction>.md`, section « Reprise à neuf » : la PR passe dans « PR ouvertes », la place d'agent libérée reçoit le lot suivant.

## 4. Une ligne au producteur

`PR <n> : <quoi>, spec <n> tâche <n>, CI : <verte/rouge/en cours>, relue : <oui/non>, branchée : <oui/non>, jouée : <oui/non>`

Rien d'autre. Pas d'accusé de réception, pas de récit. Blocage : une ligne qui dit ce qui bloque et ce que tu proposes.

## 5. Après la fusion

Supprime l'arbre de l'agent (`git worktree remove <chemin>`, `--force` seulement après avoir vérifié qu'il ne reste rien d'utile dedans). `dir-qualite` ajoute la ligne dans `docs/a-relire-hugo.md` si Hugo n'a pas relu.

## Contexte à 70 %, ou fin de chantier

Plus rien qui tourne, tableau à jour, correctifs hors branche rangés et notés dans le tableau, puis une ligne « à vider » au producteur. Tu repartiras du tableau, mémoire vide.

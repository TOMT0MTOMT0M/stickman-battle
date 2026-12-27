---
name: retours-de-jeu
description: Transforme les retours de jeu de Tom ou de Hugo (à chaud, en vrac, dictés) en lots rangés - bugs, réglages, règles à faire valider - sans rien inventer. Utiliser dès que Tom dit ce qu'il a vu en jouant, et après chaque partie test.
---

# Retours de jeu

Les retours de quelqu'un qui a joué passent devant tout le reste du plan. Tom joue et parle ; le studio trie et corrige pendant qu'il continue de jouer.

## 1. Noter, mot pour mot

Dans `docs/playtests/<date>-<sujet>.md` : la version jouée (commit), qui jouait, avec quoi (clavier, manette, un ou deux PC), puis chaque retour dans les mots du joueur. Un retour flou se note flou ; on ne le reformule pas en règle.

## 2. Trier chaque retour

| Sorte | Ce que c'est | Où ça va |
|---|---|---|
| **Bug** | le jeu ne fait pas ce que la spec dit | lot de correction tout de suite, rattaché à la spec ; un test qui reproduit d'abord |
| **Réglage** | une valeur déjà permise par les fiches (durée, taille à l'écran, volume, lisibilité) | lot court ; la valeur et sa source dites avec le lot |
| **Affichage, son, menus** | ce qui se voit ou s'entend sans changer une règle | lot de `dir-ecran` ; capture avant et après |
| **Règle** | le comportement du jeu change, ou une valeur des fiches change | **pas de code** : question pour Hugo, ou décision de Tom notée ; puis spec, puis code |
| **Idée** | un nouveau jeu, un nouveau mode, une envie | `docs/questions/`, pour Hugo ; rien d'autre |
| **Réseau** | lag, décalage, déconnexion, désynchronisation | `dir-reseau` est en sommeil : noté avec le relevé des compteurs et, si possible, le replay, et dit à Tom ; aucun chantier réseau sans sa demande |

Dans le doute entre « réglage » et « règle » : c'est une règle. Rappels du GDD à opposer d'office : pas d'élimination en sautant sur la tête, pas de 1 contre tous, aucun coup de pouce au dernier, une couleur = un sens.

## 3. En faire des lots

- Chaque lot nomme sa spec. S'il n'entre dans aucune : une spec de retours (comme la 005), relue, « proposée (P) », que Tom valide après coup.
- Le producteur répartit par direction et dit à Tom, en une liste : ce qui part tout de suite, ce qui attend Hugo, ce qui attend sa décision.
- Un retour de Tom qui change une règle sans Hugo : possible seulement s'il le dit, marqué provisoire (P), noté dans `.studio/choix-p/<branche>.md` avec l'alternative, puis reporté au passage quotidien dans `docs/decisions-jour.md` et listé dans `docs/a-relire-hugo.md`.

## 4. Fermer la boucle

Quand le lot est intégré : dans le fichier du playtest, la branche et le commit en face du retour. Le retour n'est « réglé » que lorsque le joueur l'a rejoué et l'a dit.

---
name: spec
description: Rédige la spec d'une tâche ou d'un mini-jeu dans docs/specs/ à partir du GDD, avant toute ligne de code. Utiliser quand une tâche n'a pas encore de spec.
---

# Écrire une spec

1. Lis la partie du GDD concernée (`docs/gdd/`), les ADR (`docs/adr/`) et les specs voisines.
2. Si un point de game design est ambigu, ne l'invente pas : note-le dans « Questions pour Hugo ».
3. Écris `docs/specs/NNN-nom-court.md` (NNN = numéro suivant) avec exactement ces sections :

```
# NNN — Titre

## But
Une ou deux phrases : ce que le joueur ou le dev obtient.

## Hors périmètre
Ce qu'on ne fait pas dans cette tâche.

## Critères de réussite
Liste numérotée, chacun vérifiable par un test ou une commande.

## Cas limites
Liste, chacun avec le comportement attendu.

## Tests attendus
Unitaires, déterminisme (même graine → même état), synchronisation GGRS, replay de référence : lesquels et où.

## Découpage
| # | Tâche | Agent | Dépend de | Taille (≤ 1/2 journée) | Vérification |

## Questions pour Hugo
## Questions pour Tom
```

4. Pas de code dans la spec, sauf une signature de fonction ou un type quand l'interface est l'objet même de la tâche.
5. Termine en demandant à Tom de valider la spec avant de lancer le découpage.

# 0005 — Palette des joueurs et mode daltonien

- Statut : Accepté (Tom, 2026-12-17)
- Date : 2026-12-17

## Contexte

Le GDD demande 8 couleurs de joueurs vives et distinctes pour les daltoniens. Il réserve le rouge-orangé au danger et le jaune aux objectifs. La planche 03 a été passée dans un simulateur de daltonisme (protanopie, deutéranopie, tritanopie, matrices de Machado 2009, écarts mesurés en CIEDE2000).

## Constat

- Avec la première palette, le citron vert (J6) devenait presque le même jaune que l'objectif pour les daltoniens rouge-vert (écart de 2 à 3), et la pêche (J7) s'en approchait.
- Une recherche sur environ 280 couleurs candidates (hors rouge, orange et jaune, avec un contraste suffisant sur le fond) montre qu'aucune palette de 8 couleurs ne reste bien distincte dans les trois formes de daltonisme : la meilleure laisse un écart d'environ 8 entre ses deux couleurs les plus proches.

## Décision

1. **Palette** (en vision normale, toutes les têtes sont rondes) :

| Joueur | Couleur | Code |
| --- | --- | --- |
| J1 | cyan | #22D3EE |
| J2 | bleu | #3B82F6 |
| J3 | violet | #8B5CF6 |
| J4 | magenta | #EC4899 |
| J5 | vert | #22C55E |
| J6 | turquoise | #0EA5A4 |
| J7 | rose | #F98BC2 |
| J8 | lavande | #C4B5FD |

2. **Mode daltonien** : une forme de tête par couleur, répartie pour que deux couleurs qui se confondent dans l'une des trois simulations n'aient jamais la même forme. Rond : J1, J6. Carré : J4, J5, J8. Triangle : J2, J7. Losange : J3. La forme est liée à la couleur, pas au numéro de joueur : si un joueur choisit une autre couleur au lobby, il prend la forme qui va avec (précision de Tom, 2026-12-17). J1 à J8 désignent ici les couleurs du tableau.
3. **Alerte de danger** : contour en rouge-orangé plein, plus un remplissage à 30 %. Le remplissage seul paraît brun sur le fond sombre et saumon sur une plateforme blanche.
4. **Danger** : toujours porté aussi par une forme reconnaissable (scie, pics, laser), car le rouge-orangé vire à l'olive pour les daltoniens rouge-vert.

## Paires encore proches (à couvrir par les formes de tête)

- Protanopie : J2/J3, J1/J8, J6/J7, J7/J8, J1/J7.
- Deutéranopie : J2/J3 et J1/J8 (presque identiques), J4/J6, J4/J7.
- Tritanopie : J5/J6, J1/J5, J2/J6.

## Conséquences

- Plus aucun joueur ne se confond avec l'objectif.
- Le mode daltonien est indispensable, pas optionnel : la couleur seule ne suffit pas à 8 joueurs.

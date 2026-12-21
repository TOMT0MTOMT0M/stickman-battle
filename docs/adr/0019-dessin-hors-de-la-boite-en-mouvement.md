# 0019 — Le dessin peut sortir de la boîte pendant le mouvement

- Statut : Accepté (Tom, 2026-12-21) ; à faire valider par Hugo, qui avait tranché le contraire pour le dash le 17/12 (ADR 0003, « Point tranché »)
- Date : 2026-12-21
- Modifie : ADR 0003, point 4 et « Point tranché »

## Contexte

L'ADR 0003 impose que le dessin du corps (tête, torse, jambes) reste dans la boîte de collision : 28 × 96 px de simulation debout, 28 × 48 en glissade. Hugo l'a confirmé pour le dash le 17/12 (« ce qu'on voit est ce qui compte »).

La spec 011 reprend en code les poses des planches Gemini pour un rendu plus soigné. Codées dans la boîte, ces poses perdent ce qui les rend lisibles : le dash ne s'incline que de 0,19 rad (il ressemble à un stickman debout), le départ de course et l'arrêt sont à peine penchés, la jambe de la glissade est repliée. Les captures de la spec 011 (`docs/animations/captures-jeu/polies-*.png`) le montrent.

## Décision

1. **Pendant le mouvement, le dessin peut dépasser la boîte.** Poses concernées : course (départ, cycle, arrêt), saut, double saut, chute, atterrissage, dash, glissade au sol, glissade au mur, saut mural, accroche au plafond, respiration.
2. **Limite** (P) : le dessin reste dans une boîte élargie à 96 px de large (48 px de chaque côté du centre de la boîte du corps), de même hauteur que la boîte du corps de la pose. La tête reste dans la boîte du corps, sauf au dash et à l'accroche, où elle suit le corps.
3. **La boîte de collision ne change pas.** On est toujours touché sur 28 × 96 (28 × 48 en glissade). Rien ne change dans `sb_sim`, ni dans les règles. Seul le dessin bouge.
4. **Au Sabre, la boîte reste stricte** pour toutes les poses, mouvement compris (P) : on s'y touche, et un joueur doit voir exactement où il peut être touché. Pour Last Stand, qui a aussi des coups, la spec de ses règles reprendra la question ; d'ici là, boîte stricte (P).
5. **Le mode Entraînement** affiche toujours la vraie boîte de collision (ADR 0003, point 4), ce qui garde la lecture exacte possible.

## Conséquences

- Le dash, la course, la glissade et les sauts retrouvent l'inclinaison et l'ampleur des planches.
- Dans un jeu sans coups, un joueur peut croire qu'un obstacle le touchera alors qu'il passe (ou l'inverse) sur quelques pixels ; on l'accepte pour le rendu.
- `fit_in_box` reçoit la boîte à respecter selon la pose et le jeu ; les tests de boîte vérifient la boîte élargie hors Sabre et la boîte stricte au Sabre.

## Alternatives écartées

- **Garder la boîte partout** : rendu bridé, loin des planches (captures de la spec 011).
- **Agrandir la boîte de collision** pendant le dash : change les règles et la simulation, et contredit Hugo (le dash garde la boîte debout).
- **Dépasser partout, Sabre compris** : au Sabre, une lame passerait à travers un bras ou une jambe dessinée sans toucher.

## Questions pour Hugo

- Accepte-t-il ce dépassement pendant le mouvement, qui revient sur son choix du 17/12 pour le dash ?
- Last Stand : boîte stricte, comme au Sabre, ou dépassement permis ?
</content>
</invoke>

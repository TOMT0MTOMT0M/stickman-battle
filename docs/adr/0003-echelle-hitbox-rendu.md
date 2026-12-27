# 0003 — Échelle d'affichage, hitbox et rendu du stickman

- Statut : Accepté (Tom, 2026-12-17)
- Date : 2026-12-17

## Contexte

Les « Fiches du prototype » donnent toutes les valeurs (kit de mouvement, arènes, portées) pour un stickman de 96 px dans une arène logique de 1920 × 1080. Le GDD (paquet 39) et le Dossier de janvier, plus récents sur ce point, veulent un stickman d'environ 130 px à l'écran (1/8 de la hauteur), plus lisible. Recalculer toutes les valeurs à la main risque des erreurs.

## Décision

1. **Échelle** : la simulation garde exactement les valeurs des fiches, en px de simulation (stickman de 96 px). L'affichage applique un zoom de 130/96, soit environ ×1,35. À l'écran, le stickman fait 130 px et tout garde les mêmes proportions : un saut reste « environ 2 corps ».
2. **Conséquences à l'écran (1080p)** : l'écran montre une zone d'un peu moins de 1 418 × 798 px de simulation. L'arène du sabre (1 280 × 600 px de simulation) occupe 1 728 × 810 px à l'écran. La plateforme du Roi au départ (1 400 px de simulation) occupe 1 890 px à l'écran, presque toute la largeur. Les jeux plus larges que l'écran utilisent une caméra qui suit, comme déjà prévu pour le parkour.
3. **Le zoom est un réglage** : une constante unique, à ajuster pendant les tests sans toucher aux règles.
4. **Hitbox** : on est touché sur la boîte du corps (28 × 96 px de simulation debout, 28 × 48 en glissade), et le dessin du corps (tête, torse, jambes) reste dans cette boîte. Les bras qui sortent en course n'ont pas de hitbox. Une attaque a sa propre zone de coup (sa portée), dessinée par le bras et l'arme. Le mode Entraînement affiche les deux.
5. **Tête** : petite tête pleine, diamètre d'environ 18 % de la hauteur du stickman (planche 01b, choix de Tom). Elle reste dans la boîte du corps.
6. **Rendu** : les membres du côté éloigné sont dessinés en premier, dans une teinte plus sombre et opaque (jamais de transparence), pour lire les poses et les gardes.

## Précision (Tom, 2026-12-17)

Le « 1920 × 1080 » des fiches désigne la taille de l'écran, pas celle de l'arène. Une arène à caméra fixe tient dans la zone visible, soit 1 417 × 797 px de simulation au plus. C'est aussi le cas de l'arène de test du jalon 1.

« Unité » veut dire 1/256 px de simulation, partout (ADR 0002). Les longueurs des fiches sont en px de simulation, à ne pas confondre avec les px à l'écran.

## Point tranché

- **Dash** : tranché par Hugo le 17 décembre 2026. Le dash garde la même boîte que debout (28 × 96) ; il est plus dur à toucher seulement parce qu'il va vite. La règle « ce qu'on voit est ce qui compte » impose donc de limiter l'inclinaison du dessin pendant le dash pour que le corps reste dans la boîte.
- **Modifié par l'ADR 0019 (Tom, 21/12)** : pendant le mouvement, hors Sabre, le dessin peut sortir de la boîte (boîte élargie à 96 px de large) ; la boîte de collision ne change pas. Au Sabre, la boîte reste stricte.
- **Exception du Last Stand (Hugo, 20/12, réponse 11 et série 2, n° 20 ; dimensions décidées par Tom le 21/12, spec 006, T7)** : le cadre de ce jeu fait 1 676 × 943 px de simulation, pour garder une marge visible autour de la plateforme. Zoom propre à ce jeu : 110 / 96, les stickmen font 110 px à l'écran en 1080p au lieu de 130. Le bas du cadre, à 943 px, est aussi le bas éliminatoire de la simulation. Les autres jeux gardent 1 417 × 797 px.
- **Exception du Toit suspendu (P, 27/12, spec 016)** : dans cette arène du Last Stand, un double saut depuis le toit monte la tête 75 px au-dessus du cadre. L'image y montre donc 1 920 × 1 080 px de simulation, zoom 1 (stickman de 96 px en 1080p), de 82 px au-dessus du cadre à 55 px sous lui. La plateforme reste à la même hauteur d'écran, la caméra est fixe. Le cadre de la simulation, bas éliminatoire compris, ne change pas : c'est `shown_frame` (`last_stand_display.rs`) qui agrandit l'image.

## Alternatives écartées

- Recalculer toutes les valeurs des fiches pour 130 px : plus de risques d'erreur, et pas de différence de jeu.
- Garder 96 px à l'écran : contredit la décision la plus récente du GDD sur la lisibilité.

## Conséquences

- Toutes les fiches restent valables telles quelles pour le code.
- Les dessins d'arènes et de parcours se font en px de simulation.

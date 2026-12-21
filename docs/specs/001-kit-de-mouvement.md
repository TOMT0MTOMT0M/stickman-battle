# 001 — Jalon 1 : le stickman bouge

## But

Un stickman jouable sur un PC, au clavier et à la manette, avec le kit de mouvement complet des fiches du prototype, dans une arène de test et sur une piste longue. Hugo et Tom peuvent juger le ressenti du saut, du dash et du bunnyhop.

Sources : `docs/gdd/Fiches du prototype.pdf` (kit de mouvement), `docs/gdd/Etude game feel.pdf` (règles de mouvement), `docs/gdd/Equipe outils et jalons.pdf` (jalon 1), ADR 0001, 0002, 0003 et 0005, `docs/guide-de-style.md` (proportions, couleurs et poses). En cas d'écart, les ADR priment sur le guide.

Les longueurs et vitesses sont en px de simulation, comme dans les fiches (stickman de 96 px). Une **unité** vaut 1/256 px (ADR 0002). Le signe **(H)** marque un choix provisoire de Claude ou de Tom, que Hugo peut encore changer.

### Convention : compter les images

Une image = un pas de 1/60 s. Le contact (sol, mur, plafond) est détecté à la fin d'un pas et sert au pas suivant. **L'image 1 d'un événement détecté est donc le pas qui suit celui où il est détecté.** L'image 1 d'une action (dash, glissade) est le pas où elle se déclenche.

- **Coyote time, 5 images.** Le sol n'est plus détecté à la fin du pas 100. Les images 1 à 5 sont les pas 101 à 105 : un saut pressé là est un saut du sol. Au pas 106, c'est un double saut.
- **Buffer, 6 images.** L'atterrissage est détecté à la fin du pas 200. Un appui aux pas 195 à 200 (6 à 1 images avant) fait sauter au pas 201. Un appui au pas 194 vient trop tôt. Un appui au pas 201 est un saut du sol, avec le bonus de bunnyhop.
- **Bunnyhop, 5 images.** Même atterrissage : la fenêtre couvre les pas 201 à 205.
- **Dash, 9 images, recharge de 90.** Déclenché au pas 300, il déplace le stickman aux pas 300 à 308. Le suivant est refusé au pas 389, accepté au pas 390.

## Hors périmètre

- Réseau, GGRS, Steam (jalons 2 et 3). Crates `sb_net` et `sb_replay`.
- Coups, parades, dégâts, interactions entre joueurs : les stickmen se traversent.
- Parcours, chrono, fantômes, menus, écran de remappage.
- Sons, sauf le signal de dash refusé. Poussière au dash.
- S'accroupir à l'arrêt (H).
- Caméra qui suit, sauf sur la piste de test.

## Critères de réussite

### Sol et air

1. Course : 180, 360 puis 540 px/s aux images 1, 2 et 3. Sans direction, arrêt en 3 images. En sens inverse, même variation de 180 px/s par image, soit 6 images pour passer de 540 à −540.
2. En l'air : 135 px/s par image, soit 4 images de 0 à 540 px/s, autant pour s'arrêter sans direction, et 8 pour inverser.
3. Gravité de 3 200 px/s², chute plafonnée à 1 500 px/s.
4. Saut : départ à 1 131 px/s, sommet à 200 px (± 1), montée en 21 images (± 1). La hauteur est la même que le bouton soit tapé ou maintenu.
5. Double saut : départ à 1 012 px/s, 160 px de plus (± 1). Rechargé au contact du sol ou d'un mur.
6. Coyote time de 5 images (convention ci-dessus). Il ne s'ouvre ni après un saut, ni après un dash vers le haut, diagonales comprises.
7. Buffer de 6 images (convention ci-dessus). Il passe avant le double saut : si le sol doit être atteint dans les 6 images, l'appui attend l'atterrissage, même si le double saut est disponible.
8. Gravité réduite au sommet (H) : bouton maintenu, 1 600 px/s² au lieu de 3 200 pendant 6 images au plus. Elle commence au premier pas qui débute avec une vitesse verticale nulle ou vers le bas, et s'arrête pour de bon si on lâche le bouton. Elle vaut une fois par saut, pour le saut, le double saut, le saut mural et le dash-saut (H), mais pas après un dash seul ni une accroche au plafond.
9. Correction de coin : en montée, dash vers le haut compris, si la tête accroche un coin sur 4 px au plus (de 1 à 1 024 unités), le stickman est décalé et garde sa vitesse verticale. À 1 025 unités, il bute.

### Dash et vitesse

10. Dash : 1 600 px/s pendant 9 images, soit 240 px (± 1), gravité coupée, dans les 8 directions de déplacement. En diagonale, les 240 px sont mesurés le long de la diagonale.
11. La boîte reste de 28 × 96 pendant le dash (ADR 0003).
12. Recharge de 90 images à partir du déclenchement (H).
13. Fin du dash sans saut (H) : vitesse horizontale ramenée à 540 px/s au plus, vitesse verticale à 0. Cela vaut aussi quand on avait plus de 540 px/s avant le dash.
14. Dash-saut : un saut pendant les 9 images met fin au dash, garde sa vitesse horizontale et donne l'élan vertical du saut.
15. Direction tenue, au-dessus de 540 px/s : l'excès retombe de 4 000 px/s² au sol. En l'air, il retombe de 1 200 px/s², mais seulement au-dessus de 864 px/s (H).
16. Bunnyhop : un saut dans les 5 images après l'atterrissage, ou gardé en mémoire avant lui, part à la vitesse d'atterrissage + 8 %. Plafond de 864 px/s, atteint au 7e saut en partant de 540.
17. Bunnyhop raté, direction tenue (H) : la retombée au sol commence à la fin de l'image 5. Arrivé à 864 px/s, un saut à l'image 6 part à 797 px/s sans bonus, et à 540 à partir de l'image 10.

### Glissade, murs, plafond

18. Glissade au sol : commence dès que Bas est tenu au sol à 378 px/s ou plus (70 % de 540), recharge finie. Boîte de 28 × 48. La vitesse est gardée 30 images, excès au-dessus de 540 compris (H), puis freinée de 2 000 px/s². La direction n'a pas d'effet, sauf sous un obstacle bas (cas limites). Aucune glissade ne commence pendant un dash.
19. La glissade finit quand on relâche Bas, à l'arrêt complet, au saut, au dash ou en quittant le sol. Recharge de 24 images à partir de la fin (H).
20. Saut depuis la glissade : vitesse + 15 %. (Hugo, 20/12, n° 93 : seulement pour le premier saut qui suit une vraie glissade, les suivants prennent le + 8 % du bunnyhop ; codé, spec 009 tâche 3. **Tranché par Hugo (20/12, série 2, n° 10)** : toute glissade est vraie, sauf celle qui part d'un Bas tenu sans interruption depuis l'atterrissage, ou avant ; ce n'est plus un choix provisoire.)
21. Glissade murale : en poussant vers le mur, chute limitée à 260 px/s.
22. Saut mural : 600 px/s vers l'extérieur, 1 050 px/s vers le haut. Les directions horizontales sont ignorées 8 images. Recharge le double saut. Il suffit de toucher le mur (écart de 0), sans pousser.
23. Accroche au plafond : saut maintenu contre le plafond, gravité coupée, course à 380 px/s avec les accélérations de l'air. En lâchant, on garde la vitesse horizontale. Les 60 images se partagent entre toutes les accroches, jusqu'à la recharge au sol ou sur un mur, sauf pendant qu'on est accroché (Hugo, 20/12, n° 94 ; codé, spec 009 tâche 3).

### Simulation

24. Ordre d'un pas, identique partout : entrées, dash puis glissade puis sauts, gravité et vitesse, collisions horizontales puis verticales, détection sol/mur/plafond pour le pas suivant.
25. Pourcentages calculés sur la valeur absolue de la vitesse, arrondis vers le bas, puis signe remis : un bunnyhop donne la même vitesse à gauche et à droite.
26. Mêmes graine et entrées : même somme de contrôle à chaque pas, sous Windows et Linux, en debug et en release.
27. L'état à 8 joueurs respecte le budget de taille de l'ADR 0002. Les arènes sont des données constantes, hors de l'état, faites de rectangles alignés sur les axes.
28. Le jalon suit le contrat commun des mini-jeux : joueurs, tirage et entrées en entrée ; état et classement (vide ici) en sortie.
29. `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` et `cargo test --workspace` passent en CI.

### Arènes et affichage

30. Arène de test : 1 417 × 797 px de simulation au plus, entière à l'écran, caméra fixe. Sol et plateformes fins en `#F2F2F2`, fond `#1E2230`, rien de dessiné dans le vide. Zoom de 130/96 défini par une constante unique : le stickman debout mesure 130 px en 1080p (± 1). Les autres résolutions montrent la même zone, avec des bandes si le format diffère. Les bandes sont en `#1E2230`, le fond par défaut du guide de style, et non en noir.
31. L'arène contient : sol long, deux murs proches, un mur isolé, un plafond accrochable, un passage de moins de 96 px de haut, un coin à corriger, un vide.
32. Piste de test : environ 4 000 px de simulation de long, 797 de haut au plus, sol plat. On y atteint 864 px/s en bunnyhop en partant de l'arrêt (environ 3 400 px).
33. Caméra de la piste : centrée sur la position affichée du stickman, à l'horizontale seulement, sans lissage, bloquée aux deux bouts. À vitesse constante, loin des bouts, le stickman reste à la même place à l'écran, à 1 px près.
34. Le stickman est un squelette dessiné par le code : trait de 4 à 6 px en 1080p, tête ronde et pleine de 18 % de la hauteur, membres éloignés dessinés d'abord dans une teinte plus sombre et opaque. Proportions et couleurs du guide de style, stickman en cyan `#22D3EE` (ADR 0005).
35. Poses distinctes, décrites dans le guide de style : arrêt, course, saut, double saut (en boule), chute, atterrissage, dash, glissade au sol, glissade murale, saut mural, plafond. Étirement au saut et écrasement à l'atterrissage durent 4 à 6 images. Atterrissage avec une direction tenue : course immédiate, écrasement dessiné par-dessus (H). La boule du double saut dure jusqu'au sommet, et le dash-saut en l'air la montre aussi (H). La glissade au sol est dessinée dans le sens du mouvement (H). Après un saut de glissade, Bas tenu, la pose de glissade est gardée en l'air (H, demandé par Tom le 18 décembre 2026, détail dans les cas limites).
36. Tête, torse et jambes restent dans la boîte, dash et étirement compris. Seuls les bras peuvent en sortir (H).
37. Un trait sous le stickman montre la recharge du dash, plein quand il est prêt.
38. Interpolation : à vitesse constante, avec des images affichées tous les 1/60, 1/144 et 1/240 s, la position affichée ne recule jamais et reste entre les deux derniers pas. La pose et la taille de la boîte viennent du dernier pas, sans interpolation.
39. Au moins 240 images par seconde en moyenne, en 1080p, sans VSync, sur le PC de Tom.

### Contrôles

40. Clavier et souris : ZQSD par position physique (WASD en QWERTY), Espace pour sauter, clic gauche pour Action, clic droit ou Maj pour Défense (dash). Manette : stick gauche, A, X, B ou gâchette droite. Une seule manette est active à la fois. F1 affiche la boîte, F2 passe de l'arène à la piste.
41. Stick converti en 8 directions, zone morte circulaire de 25 %, aucune vitesse analogique. Une même suite de commandes produit les mêmes entrées de simulation au clavier et à la manette.
42. Latence mesurée au clavier et à la manette, entre la réception de l'appui par Godot et la première image qui montre la nouvelle pose : un pas plus une image affichée au maximum. Les mesures sont notées dans la PR.
43. Aucune règle de jeu côté Godot (ADR 0001), vérifié en relecture.
44. Hugo et Tom ont testé au clavier et avec une manette Xbox (PlayStation si l'un d'eux en a une), et déclarent que le saut et le dash semblent instantanés.

## Cas limites

### Entrées

| Cas | Comportement attendu |
|---|---|
| Gauche + droite, ou haut + bas | La dernière direction pressée gagne. Si on la relâche, l'autre reprend. Résolu à la lecture des entrées : la simulation ne reçoit qu'une direction par axe |
| Touche pressée et relâchée entre deux pas | L'appui est gardé pour le pas suivant |
| Fenêtre sans focus, ou manette active débranchée | Toutes les entrées sont relâchées |
| Plusieurs manettes branchées | Une seule manette active, une autre prend la main quand la première est au repos (aucun bouton tenu, stick dans la zone morte). Les autres sont ignorées, et en débrancher une ne change rien |

### Sauts et vitesse

| Cas | Comportement attendu |
|---|---|
| Plusieurs sauts possibles à la fois | Priorité : sol ou coyote time, puis mur, puis buffer si le sol arrive, puis double saut |
| Prévision du buffer | À l'appui, en descente seulement : la simulation prévoit le pas de l'appui et les 5 suivants (pas 195 à 200 pour un appui au pas 195), avec vitesse horizontale constante, gravité normale, chute plafonnée à 1 500 px/s et les mêmes collisions |
| Saut pressé pendant un dash | Toujours un dash-saut, jamais gardé en mémoire |
| Sol prévu, mais finalement pas atteint | Le double saut gardé en réserve part au pas qui suit les 6 images, s'il est encore disponible |
| Aucune direction au-dessus de 540 px/s | Freinage normal : 180 px/s par image au sol, 135 en l'air (H). Pas de freinage pendant la fenêtre de bunnyhop |
| Direction inverse au-dessus de 540 px/s | Même freinage, y compris pendant la fenêtre de bunnyhop, qui part alors de la vitesse du moment |
| Bunnyhop au-dessus de 864 px/s | Ni gain ni perte |
| Correction de coin vers un espace occupé | Pas de correction, le stickman bute |
| Coin et plafond touchés ensemble, saut maintenu | Correction de coin d'abord |

### Dash

| Cas | Comportement attendu |
|---|---|
| Dash sans direction | Part du côté où regarde le stickman |
| Sens du regard | Dernière direction horizontale reçue. Un saut mural le tourne vers l'extérieur, et il ne bouge plus pendant les 8 images |
| Dash et saut au même pas | Le dash passe d'abord : c'est un dash-saut immédiat |
| Dash pendant une glissade, une accroche au plafond, une glissade murale ou les 8 images du saut mural | Il met fin à cet état |
| Dash là où la boîte debout ne passe pas | Refusé. La recharge n'est pas consommée. La simulation expose le refus, Godot fait clignoter le trait de recharge en gris et joue un son court |
| Dash pressé pendant la recharge | Refusé. Le trait de recharge clignote, sans son (H) |
| Dash contre une surface | La composante bloquée s'annule, le dash garde sa durée |
| Dash-saut en l'air | Utilise le double saut. Impossible s'il est déjà dépensé |

### Glissade, murs, plafond

| Cas | Comportement attendu |
|---|---|
| Saut de glissade qui dépasserait 864 px/s | Plafonné à 864, sans jamais faire perdre de vitesse (H) |
| Saut de glissade dans la fenêtre de bunnyhop | Les bonus ne se cumulent pas : + 15 % seulement, et seulement au premier saut qui suit une vraie glissade. Bas pressé après l'atterrissage, dans la fenêtre : vraie glissade, + 15 %. Bas tenu sans interruption depuis l'atterrissage (ou avant) : glissade reprise, pas vraie, son saut prend le + 8 % du bunnyhop dans la fenêtre, et aucun bonus après, même si la glissade ne part qu'après la fenêtre faute de recharge (Hugo, 20/12, n° 93 ; codé, spec 009 tâche 3 ; règle de la « vraie glissade » confirmée par Hugo, 20/12, série 2, n° 10) |
| Glissade là où la boîte debout ne passe pas | Le saut est refusé. La glissade ne peut pas finir : boîte basse, au moins 378 px/s. La direction opposée inverse le sens d'un coup, sans changer la vitesse. Arrêté par un mur, le stickman repart à 378 px/s dès qu'on presse la direction libre (H). Elle finit dès que la boîte debout passe, si Bas est relâché |
| Glissade qui quitte le sol | Le stickman se relève dès qu'il a la place et garde sa vitesse |
| Saut de glissade, Bas tenu (H, demandé par Tom le 18 décembre 2026 après essai, à reporter par Hugo dans les fiches) | La pose reste `Slide` (glissade au sol) au pas du saut et en l'air, montée et descente, tant que Bas reste tenu sans interruption depuis le saut. Seule la pose change : la boîte reste debout (28 × 96) en l'air, vitesses, gravité et fenêtres sont inchangées. Bas relâché en l'air : la pose normale revient (`Jump` en montée, avec l'âge du saut ; `Fall` en descente) et `Slide` ne revient pas avant la prochaine glissade au sol. Double saut, dash, glissade murale, saut mural et accroche au plafond gardent la priorité et y mettent fin. À l'atterrissage, Bas toujours tenu : `Slide` reste au pas de l'atterrissage si la glissade au sol peut reprendre au pas suivant (vitesse d'au moins 378 px/s, recharge finie), sinon la pose normale (`Land` ou `Run`). `pose_since` repart à chaque saut, comme pour tout saut, et ne bouge pas entre le vol et la glissade au sol qui suit. Provisoire : choisie comme la règle la plus simple |
| 8 images du saut mural | La vitesse vers l'extérieur reste à 600 px/s. Une collision horizontale, une accroche au plafond, un dash ou un autre saut mural y met fin. Un double saut, non |
| Arrivée au plafond à plus de 380 px/s | Ramené à 380 px/s |

### Arène et boucle

| Cas | Comportement attendu |
|---|---|
| Vitesse maximale contre un mur fin | Aucune traversée |
| Sortie des limites de l'arène | Retour immédiat au départ, à l'arrêt, comme au premier pas : dash prêt, double saut et plafond rechargés, coyote time et buffer vidés. Les limites sont écrites dans l'arène, en unités. L'affichage n'interpole pas ce déplacement |
| Panique Rust dans la simulation (dépassement, par exemple) | `sb_godot` arrête la partie avec un message d'erreur, jamais de reprise sur un état à moitié calculé (ADR 0002) |
| Ralentissement de l'affichage | 5 pas rattrapés au plus par image affichée. Le retard au-delà est abandonné : le jeu ralentit, aucun pas n'est sauté. À revoir au jalon 3 pour le réseau |

## Tests attendus

- **Unitaires**, `crates/sb_sim` : un test par critère de 1 à 25, 27 et 28, et un par cas limite de simulation. Chaque fenêtre est testée à sa dernière image valable et à la suivante, avec les numéros de pas de la convention. Les règles horizontales sont testées à gauche et à droite, à 1 unité près.
- **Déterminisme**, `crates/sb_sim/tests/` : 8 joueurs, dans l'arène et sur la piste. Deux exécutions identiques sur 3 600 pas d'entrées tirées à graine fixe, puis sauvegarde, restauration et reprise au milieu.
- **Replay de référence**, `crates/sb_sim/tests/` : une suite d'entrées enregistrée qui utilise tout le kit, avec ses sommes de contrôle. La CI la rejoue sous Windows et Linux, en debug et en release.
- **Entrées et interpolation**, `crates/sb_godot` : conversion du stick, directions opposées, appui court, critère 38. Cette logique reste testable sans lancer Godot.
- **Affichage** : en CI, ouverture du projet avec `--headless`, sans erreur. En local, avec une vraie fenêtre (`--headless` ne dessine rien), captures relues pose par pose, boîte affichée.
- **Synchronisation GGRS** : au jalon 2. L'état se sauvegarde et se restaure déjà ici.

## Découpage

| # | Tâche | Agent | Dépend de | Taille (≤ 1/2 journée) | Vérification |
|---|---|---|---|---|---|
| 1 | Workspace Cargo (`sb_sim`, `sb_godot`), projet Godot vide relié au pont, versions figées, lints, CI Windows + Linux | session principale | Rust 1.100.1 et Godot 4.7.2 installés | 1/2 j | 29. Un `f32` ou une `HashMap` ajoutés exprès dans `sb_sim` font échouer la CI |
| 2 | Interface : contrat des mini-jeux, entrées d'un pas, état exposé (position, vitesse, pose, sens, boîte, recharge, refus de dash), somme de contrôle, état factice | `architecte` puis `sim-dev` | 1 | 1/2 j | 27, 28, tests de clonage et de somme de contrôle |
| 3 | Maths entières, pourcentages, table de sinus, tirage, intégration avec reste | `sim-dev` | 2 | 1/2 j | 25, tests unitaires, valeurs négatives comprises |
| 4 | Arène et piste de test, collisions, détection des surfaces, correction de coin, limites de mort | `sim-dev` | 3 | 1/2 j | 9, 24, 31, dimensions de 30 et 32, aucune traversée |
| 5 | Course, contrôle en l'air, saut, double saut, coyote time, buffer et sa prévision, sommet | `sim-dev` | 4 | 1/2 j | 1 à 8 |
| 6 | Dash, dash-saut, bunnyhop | `sim-dev` | 5 | 1/2 j | 8 pour le dash-saut, 10 à 17, vitesse de 864 px/s atteinte sur la piste |
| 7a | Glissade au sol, passage bas, dash refusé | `sim-dev` | 6 | 1/2 j | 18 à 20, cas limites de glissade et de dash refusé |
| 7b | Glissade murale, saut mural, plafond | `sim-dev` | 7a | 1/2 j | 8 pour le saut mural, 21 à 23, cas limites des murs et du plafond |
| 8 | Affichage de l'arène, zoom, interpolation, boîte affichable | `godot-dev` | 2 | 1/2 j | 30 (arène factice aux dimensions maximales), 38, projet ouvert sans erreur |
| 8b | Piste longue : caméra qui suit à l'horizontale, touche F2 | `godot-dev` | 8 | 1/2 j | 33, sur une piste factice de 4 000 px de simulation |
| 9 | Squelette, poses, étirement, trait de recharge | `godot-dev` | 8 | 1/2 j | 34 à 37, captures relues |
| 10 | Lecture du clavier et de la manette | `godot-dev` | 2 | 1/2 j | 40, 41, tests d'entrées |
| 11 | Branchement du vrai état, boucle à 60 pas, signal de dash refusé, mesures | `godot-dev` | 7b, 8b, 9, 10 | 1/2 j | 30 à 33 avec les vraies arènes, 39, 42, 43, panique provoquée exprès qui arrête la partie |
| 12 | Test de déterminisme long et replay de référence | `sim-dev` | 7b | 1/2 j | 26 |
| 13 | Séance de ressenti et réglage des valeurs | Tom et Hugo | 11, 12 | 1/2 j | 44, valeurs reportées dans les fiches par Hugo |

Les tâches 3 à 7b (`sb_sim`) et 8 à 10 (`godot/`, `sb_godot`) avancent en parallèle après la tâche 2. Chaque tâche a sa branche et sa PR, relue par le `reviewer`. Changer une valeur à la tâche 13 oblige à réenregistrer le replay de référence.

## Questions pour Hugo

Aucune ne bloque le code. Les valeurs marquées (H) sont retenues à titre provisoire et seront jugées à la tâche 13. Détail et calculs dans `docs/questions/2026-12-17-contradictions.md`, questions J1 à J22.

**Réponses de Hugo du 20 décembre 2026** (`docs/questions/2026-12-20-reponses-hugo.md`) :

- **J1 à J22 (n° 97)** : les 19 réponses provisoires sont confirmées, avec la correction de la n° 94 ci-dessous. On ajustera à la séance de ressenti.
- **Tenir Bas pendant un bunnyhop (n° 93)** : non voulu. Le +15 % ne vaut que pour le premier saut qui suit une vraie glissade ; les sauts suivants reprennent le +8 % du bunnyhop. Codé (spec 009, tâche 3).
- **Rester accroché sans fin dans un coin (n° 94)** : non. Toucher un mur ne recharge plus la seconde d'accroche au plafond pendant qu'on est accroché. Codé (spec 009, tâche 3).
- **Vraie glissade (série 2, n° 10)** : confirmé, toute glissade est vraie sauf celle qui part d'un Bas tenu sans interruption depuis l'atterrissage (choix de la spec 009, question 4, qui n'est plus provisoire).
- **Bord du sol compté comme un mur (n° 95)** : oui, c'est voulu.
- **Dessin des poses de mouvement (n° 80)** : à corriger : un contour sombre pour le trait de recharge, une boule du double saut plus visible, une glissade au mur avec la main plaquée et de la poussière. Le reste va pour le prototype. À coder (spec 009).
- **Son du dash refusé (n° 81)** : le bourdonnement est gardé en attendant un vrai son.

## Questions pour Tom

Aucune en attente : les points techniques ont été tranchés le 17 décembre 2026.

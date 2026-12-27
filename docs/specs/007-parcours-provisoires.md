# Flow : les trois parcours provisoires (P)

- Statut : **provisoire**. Hugo les validera ou les remplacera à son retour. Rien ici n'est une réponse à sa place.
- But : pouvoir jouer à Flow dès que son écran existe, au lieu du seul parcours de test.
- Fichiers : `crates/sb_sim/courses/1.txt`, `2.txt`, `3.txt` (format : ADR 0022). Suite de la spec 007, tâche 13.

## En bref

| Parcours | Longueur | Visé | Route sûre | Route rapide | Ce qu'on y apprend |
|---|---|---|---|---|---|
| 1. Premiers bonds | 10 800 px | 20 s | 21,9 s | 13,7 s | Courir, sauter ; le double saut, sur la route rapide seulement |
| 2. Dash et glissade | 15 400 px | 30 s | 31,6 s | 21,3 s | Dash, glissade, double saut ; le dash vers le haut, sur la route rapide seulement |
| 3. Tout enchaîner | 18 300 px | 45 s | 46,5 s | 29,4 s | Tout, dans une tour et une descente plus hautes qu'un écran |

**Ces temps sont ceux de pilotes automatiques** : ils ne ratent rien et n'hésitent jamais. Un humain sera plus lent, surtout aux premiers essais. Personne n'a encore joué ces parcours à la main.

Règles communes aux trois :

- Des blocs et des piques immobiles, rien d'autre. Toucher une pique tue. Il n'y a pas de vide sans fond : en bas, on voit soit un sol, soit des piques.
- À chaque choix, les deux routes se séparent au même endroit et se rejoignent avant le point de passage suivant.
- La route sûre se finit sans bunnyhop, ni dash-saut, ni plafond, ni saut mural, ni saut de glissade. La route rapide est jouée avec bunnyhop, dash-saut et plafond dans chaque parcours (fiche, p. 4).
- Rater un grand vide de la route rapide fait souvent tomber dans la vallée de la route sûre : on perd du temps, ou l'on tombe sur ses piques.
- Tomber dans une cave ou une vallée ne bloque jamais : on en ressort par la route sûre.

Techniques des routes rapides, comptées par un test (`parkour_routes.rs`) :

| Parcours | Plafonds | Sauts muraux | Sauts de glissade |
|---|---|---|---|
| 1 | 1 | 0 | 0 |
| 2 | 1 | 0 | 4 |
| 3 | 3 | 7 | 2 |

Dans tout ce document, les positions sont en px de simulation depuis le bord gauche. Le stickman debout fait 96 px de haut.

## Parcours 1 : Premiers bonds

**L'idée** : se déplacer et sauter. Deux choix seulement.

| Où | Route sûre | Route rapide |
|---|---|---|
| 0 à 3 100, commun | Deux fosses de 160 et 240 px, une marche | Dash-saut au départ, puis bunnyhops |
| 3 100 à 4 100, **choix 1** | Descendre dans la cave, remonter par deux corniches | Sauter, s'accrocher sous le grand bloc, passer au-dessus des piques |
| 4 100 à 7 000, commun | Trois piliers au-dessus de piques | Les mêmes, en bunnyhop |
| 7 000 à 9 300, **choix 2** | Courir dans la vallée, sauter trois rangées de piques, remonter par deux corniches | Dash-saut et double saut jusqu'à l'îlot (vide de 1 000 px), bunnyhop et double saut par-dessus le second (880 px) |
| 9 300 à 10 800, commun | Une dernière fosse de 200 px, l'arrivée | Pareil |

**Endroits dangereux** (toutes les piques du parcours) :

- les deux fosses du début : 800 à 960 et 1 900 à 2 140 ;
- les piques hautes sous le plafond, à passer accroché : 3 330 à 3 550 (route rapide) ;
- les quatre fosses autour des piliers : entre 4 950 et 6 300 ;
- les trois rangées de la vallée : 7 620 à 7 760, 8 060 à 8 220, 8 560 à 8 720 ;
- la dernière fosse : 10 100 à 10 300.

**Temps aux points de passage**, en secondes. Sûre : 4,07 ; 9,34 ; 13,04 ; 19,79. Rapide : 2,25 ; 5,61 ; 9,03 ; 12,41.

## Parcours 2 : Dash et glissade

**L'idée** : les passages bas obligent à glisser. Les fosses larges (400 et 420 px) se passent au dash ou au double saut avec de la marge ; un saut tenu pris juste au bord suffit aussi (question 10).

| Où | Route sûre | Route rapide |
|---|---|---|
| 0 à 3 040, commun | Un passage bas, une fosse de 400 px | Dash-saut, glissade, saut de glissade |
| 3 040 à 4 140, **choix 1** | Trois corniches en zigzag, puis par-dessus la tour | Glisser sous les corniches, sauter, s'accrocher sous la tour au-dessus des piques |
| 4 140 à 7 240, commun | Sauter une marche, glisser, sauter un bloc, glisser | Pareil, chaque glissade finie par un saut de glissade |
| 7 240 à 7 700, **choix 2** | Deux corniches, puis un double saut jusqu'en haut du mur (480 px) | Saut, double saut et dash vers le haut contre le mur |
| 7 700 à 8 800, commun | Courir en haut du mur | Pareil, puis dash au bout |
| 8 800 à 12 060, **choix 3** | La vallée : deux rangées de piques, deux passages bas, deux corniches | Trois grands vides d'îlot en îlot : dash-saut, puis deux bunnyhops, avec double saut |
| 12 060 à 15 400, commun | Descendre du mur, une fosse de 420 px, un passage bas | Pareil, en bunnyhop puis en saut de glissade |

**Endroits dangereux** (toutes les piques du parcours) :

- la fosse du début : 1 800 à 2 200 ;
- les piques sous la tour, à passer accroché : 3 750 à 3 990 (route rapide) ;
- la première rangée de la vallée : 9 420 à 9 580 ;
- la seconde, 400 px de piques, à passer au dash ou au double saut : 10 460 à 10 860 ;
- la fosse qui suit la descente du mur : 13 260 à 13 680.

**Temps aux points de passage**, en secondes. Sûre : 4,33 ; 9,92 ; 17,55 ; 26,45. Rapide : 2,54 ; 6,60 ; 12,76 ; 17,78.

## Parcours 3 : Tout enchaîner

**L'idée** : cinq choix à la suite. Le parcours monte de 1 360 px, puis redescend d'autant : la caméra doit suivre en hauteur (réponse 35 de Hugo).

| Où | Route sûre | Route rapide |
|---|---|---|
| 0 à 2 900, commun | Une fosse de 440 px (question 10), un passage bas | Dash-saut, glissade, saut de glissade, bunnyhop |
| 2 900 à 4 600, **choix 1** | La cave : un passage bas, des piques, deux corniches | Deux plafonds de suite, un seul appui au sol entre les deux |
| 4 600 à 5 640, commun | Courir | Dash-saut |
| 5 640 à 6 440, **choix 2** | Sept corniches en zigzag, puis sauter par-dessus le trou de la cheminée | La cheminée : sept sauts muraux entre deux murs, au-dessus de piques |
| 6 440 à 7 400, commun | Courir en haut de la tour | Pareil, puis dash au bout |
| 7 400 à 10 500, **choix 3** | La vallée haute : piques, passage bas, 400 px de piques, deux corniches | Dash-saut, glissade sur l'îlot, saut de glissade |
| 10 500 à 11 200, commun | Courir en haut du mur | Pareil |
| 11 200 à 11 960, **choix 4** | Trois terrasses en zigzag | Sauter dans le puits et rester au milieu, entre les piques des murs |
| 11 960 à 15 100, commun | Trois piliers au-dessus de piques | Les mêmes, en bunnyhop |
| 15 100 à 16 840, **choix 5** | La dernière cave | Dash-saut jusqu'à l'îlot, puis le plafond au-dessus des piques |
| 16 840 à 18 300, commun | Une fosse de 160 px, l'arrivée | Pareil |

**Endroits dangereux** (toutes les piques du parcours) :

- la fosse du début : 700 à 1 140 ;
- les deux massifs de piques sous les plafonds : 3 130 à 3 350 et 3 820 à 4 040 (route rapide) ;
- les piques de la première cave : 3 900 à 4 040 (route sûre) ;
- le fond de la cheminée : 6 300 à 6 440. Sur la route sûre, son trou s'ouvre en haut de la tour : il se saute, et les sauts muraux permettent d'en ressortir ;
- les deux rangées de la vallée haute : 8 030 à 8 190, puis 9 000 à 9 400 ;
- les murs du puits : entre 11 740 et 11 960 (route rapide) ;
- les quatre fosses autour des piliers : entre 12 900 et 14 300 ;
- les piques de la dernière cave : 15 720 à 15 880 (route sûre) ;
- les piques sous le dernier plafond : 16 180 à 16 400 (route rapide) ;
- la dernière fosse : 17 500 à 17 660.

**Temps aux points de passage**, en secondes. Sûre : 10,37 ; 18,16 ; 26,21 ; 34,85 ; 38,64. Rapide : 6,65 ; 11,68 ; 16,16 ; 20,18 ; 23,66.

## Le kit mesuré, qui a servi à dessiner

Mesuré dans la simulation, sur un sol plat, du saut jusqu'au retour au sol. « Court » veut dire bouton lâché après 0,2 s.

| Geste | Mesure |
|---|---|
| Saut en courant | 387 px court, 414 px bouton tenu ; 199 px de haut |
| Double saut pris au sommet | 630 px ; 360 px de haut en tout |
| Dash au sol | 240 px |
| Dash-saut | 845 px ; 1 234 px avec le double saut au sommet |
| Bunnyhops à la suite depuis la course | 583, 629, 680, 734, 793, 856 puis 864 px/s : sept sauts pour le maximum |
| Saut de glissade (Bas encore tenu au moment du saut) | 540 px/s deviennent 621, sans dépasser 864. Dans le parcours 3, le pilote arrive déjà à 864 : le saut garde la vitesse, il n'en ajoute pas |
| Accroche au plafond | 380 px en 1 s, sous un plafond à 276 px du sol |
| Saut mural dans la cheminée (140 px de large) | 172 px de haut tous les 20 pas (0,33 s) |

## Ce que Hugo doit confirmer

1. **La durée visée (20, 30, 45 s) est-elle celle de la route sûre ou de la rapide ?** Pris ici (P) : la sûre.
2. Les trois idées, les noms, et l'ordre : 1 = sauter, 2 = dash et glissade, 3 = tout enchaîner.
3. La route rapide gagne un tiers du temps environ. Est-ce le bon écart ?
4. **Les techniques avancées sont la façon la plus simple de tenir la route rapide, pas la seule.** Un petit programme d'essai, qui n'est pas dans le dépôt, a cherché tout seul des trajets en essayant des milliers de suites de touches : il traverse les parcours 1 et 2 sans dash ni accroche, avec des sauts placés à l'image près (il n'a pas trouvé de trajet complet sur le parcours 3). Est-ce gênant ?
5. Le saut mural sert dans la route rapide du parcours 3 (la cheminée). La fiche ne le cite pas parmi les techniques de la route rapide.
6. Les points de passage : 4, 4 et 5, sur les parties communes.
7. Sortir par le haut ne tue qu'à 600 px au-dessus de l'image. Un mur ferme le bord gauche, derrière le départ.
8. Les temps de médaille : **aucun n'est fixé**. Le temps du créateur viendra d'une vraie course de Hugo ou de Tom (réponse 42).
9. Tant que ces parcours sont provisoires, les retoucher ne monte pas `SIM_VERSION` (P, tranché par le producteur le 26/12/2026). Cela s'arrête aussi dès que Flow se joue en ligne, ou qu'un classement en ligne existe. D'accord ?
10. Les fosses larges de 400 et 420 px (parcours 2) et de 440 px (parcours 3) n'obligent pas au dash ni au double saut : un seul saut, bouton tenu, suffit s'il part au bord (essayé dans la simulation : sur au moins 94, 70 et 56 px autour du bord, délai de grâce compris, soit 6 images ou plus). Les garder, ou les élargir pour obliger au dash ? Les rangées de 400 px de piques des vallées, elles, ne passent pas en un saut.

## Pour changer un parcours

- Modifier `courses/N.txt`, puis ses deux routes dans `crates/sb_sim/tests/parkour/routes/` (`N-safe.txt`, `N-fast.txt`), et recopier la nouvelle empreinte dans `FROZEN_COURSE_PRINTS`. Si le nombre de techniques change, corriger le tableau du début et `announced` dans `parkour_routes.rs`.
- `cargo test -p sb_sim --test parkour_routes -- --nocapture` rejoue les six routes et affiche leurs temps. Aucun temps ni aucun fichier de replay (`.sbr`) n'est figé : cela attend les parcours définitifs (tâche 14).
- Recopier les sommes des six routes (la finale, et l'empreinte de celles de tous les pas) dans `FROZEN_ROUTE_SUMS` (même fichier) : le message d'échec du test les affiche. L'empreinte des pas change dès qu'un trajet change, même quand l'arrivée reste identique. Elles ne dépendent ni de `SIM_VERSION` ni de l'empreinte du parcours : une retouche que les deux routes ne rencontrent pas ne les change pas. Un changement du pilote (`parkour/route.rs`, par exemple `TAP_STEPS`) les change aussi : on les recopie, sans monter `SIM_VERSION`. Si elles changent alors que ni un parcours, ni une route, ni le pilote n'a bougé, c'est une règle du jeu qui a changé, et `SIM_VERSION` monte.
- **`SIM_VERSION` ne monte pas**, ni pour l'ajout de ces parcours, ni pour une retouche tant qu'ils sont provisoires (ADR 0022, point 4, exception (P)). Un replay fait sur l'ancien tracé est refusé, avec un message ; ceux des autres parcours et des autres jeux restent lisibles.
- Cette exception s'arrête dès que les parcours de Hugo arrivent, dès que Flow se joue en ligne, ou dès qu'un classement en ligne existe : toute retouche monte alors `SIM_VERSION`, comme pour le parcours de test. En ligne, rien d'autre ne refuserait deux joueurs qui n'ont pas le même tracé : la carte échangée ne porte pas l'empreinte du parcours.

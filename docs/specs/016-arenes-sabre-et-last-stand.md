# 016 — De nouvelles arènes pour le Sabre et Last Stand

> **Statut** : **validée en provisoire par le producteur à la place de Tom, le 26 décembre 2026**, pour les règles communes, Les Corniches (S1), Le Toit suspendu (L1) et les choix (P) 1, 2, 3, 4, 7 et 8. Les choix 5, 6, 14 et 15 sont appliqués dans la simulation avec Le Dojo, Le Puits, Les Gradins et Les Marches, hors de la version 0.1.3. À confirmer par Hugo à son retour. **(P)** = choix provisoire, avec son alternative. Schémas de travail hors de git, dans `.studio/arenes/`. Choix 9 et 10 : appliqués, à trancher par Hugo.

## But

Le Sabre et Last Stand se jouent aujourd'hui chacun dans une seule arène plate. Tom demande des arènes « plus plaisantes à jouer pour le playtest », avec « plus de verticalité ». Cette spec en propose trois par jeu. Les deux arènes plates restent en jeu, inchangées.

## Sources

- `Fiches du prototype.pdf` : p. 2 et 3 (kit), p. 4 à 6 (Sabre : sol de 1 280 px, plafond à 600 px, départ à 400 px l'un de l'autre, « Une seule arène pour le moment », le coin « n'est pas un piège mortel »), p. 6 et 7 (Last Stand : 1 400 px, 15 % toutes les 10 s, 300 px au minimum, départ à distance égale, « Plateforme toujours plate pour l'instant »).
- `Game Design Document.pdf` : p. 1 et 2 (lisible d'un coup d'œil, code couleur), p. 3 (arène entière à l'écran, caméra fixe, rien sur la zone de jeu), p. 14 (« Enchaîner deux murs proches permet de grimper »), p. 19 et 20 (murs qui se ferment ; la plateforme « ne se casse pas en morceaux »), p. 22 et 23 (Fléchettes et Ricochet : « 3 arènes, tirées au sort »).
- `Etude game feel.pdf` p. 1 à 3. ADR 0002, 0003, 0015. Specs 003, 005, 006, 008, 013.
- Maquettes : `art/nanobanana/refs/` 06-salle, 06-toits, 07 (trois thèmes), 08.

## Ce que le jeu fait aujourd'hui

| Sujet | Aujourd'hui |
|---|---|
| Sabre | Une boîte vide de 1 280 × 600 px (cadre 1 312 × 632), écrite en dur. Les murs se ferment de 440 px chacun, jusqu'à 400 px d'écart |
| Last Stand | Une plateforme de 1 400 × 16 px, dessus à y = 560, écrite en dur, réduite à 1 190, 980, 770, 560 puis 300 px |
| Maquettes | Trois décors de Sabre et un de Last Stand, tous plats. Les images à étages (06-salle, 06-toits) sont celles de Flow |
| Choix d'arène | Aucun. Ni la fiche d'un match en ligne, ni l'en-tête d'un replay ne nomment l'arène |

## Règles communes aux arènes

1. Repère du cadre, en px de simulation, y vers le bas. Rectangles `(x0, y0, x1, y1)`, épais de 16 px, pleins de tous les côtés : on se cogne la tête dessous, on ne traverse pas.
2. Arène symétrique gauche-droite.
3. D'un étage au suivant : 190 px au plus en hauteur, donc à portée d'un saut simple (200 px) quand l'étage est au-dessus ou tout près. S'il est loin sur le côté, il peut demander le double saut, jamais le dash.
4. Passage entre deux surfaces : 140 px au moins (un stickman debout fait 96 px).
5. Pas de cloison verticale fine entre deux joueurs : le coup de sabre porte à 110 px et ne regarde pas les murs, il passerait à travers.
6. Même taille de cadre en hauteur qu'aujourd'hui : ni le zoom ni la place du score ne changent.
7. Rouge-orangé réservé au bord qui va disparaître. Surfaces en `#F2F2F2`, décor plus discret que les surfaces.

## Sabre

**Ce qui ne change pas** : kit, portée, parade, départ au sol à 400 px l'un de l'autre, murs qui se ferment jusqu'à 400 px d'écart, aux mêmes moments.

**Murs qui se ferment.** Un solide intérieur est soit collé au mur (le mur l'avale en avançant, celui qui est dessus est poussé dehors), soit au centre, à 100 px au moins de la position finale des murs. Personne ne peut donc être écrasé entre un mur et le flanc d'une poutre.

### S1 — Les Corniches (à faire en premier)

```
#########################################
#.......................................#
#.......................................#
#.......................................#
#.......................................#
#.......................................#
#.......................................#
#.......................................#
#................#######................#
#................#######................#
#.......................................#
#.......................................#
#.......................................#
#######...........................#######
#######...........................#######
#.......................................#
#.......................................#
#.......................................#
#.............1...........2.............#
#########################################
```

- Cadre 1 312 × 632. En plus des quatre côtés actuels : `(16, 440, 216, 456)`, `(1096, 440, 1296, 456)`, `(556, 280, 756, 296)`. Étages à 176 et 336 px du sol. Départs : x = 456 et 856.
- **Accès** : de la corniche à la poutre (340 px de travers), il faut le double saut. Le saut depuis une glissade et le bunnyhop n'ont pas été essayés.
- **Intention** : le sol reste libre, le duel de Tom y est intact. On prend de la hauteur par une corniche, puis la poutre centrale ; on se suspend sous la poutre et on tombe sur l'autre. Quand les murs se ferment, il reste le sol et la poutre, avec 100 px de chaque côté.
- **Risques** : camper sur une corniche, dos au mur (elle ne fait que 200 px, on y monte aussi par la poutre, et le mur l'avale à partir de 30 s de calme, ou 10 s après la première touche). Un mur ne peut plus être grimpé d'une traite : il faut contourner la corniche.
- **Maquette** : `07-arene-flottante.jpg` (thème validé).

### S2 — Le Puits

```
##########################
#........................#
#........................#
#........................#
#........................#
#........................#
#........................#
#.........######.........#
#.........######.........#
#........................#
#........................#
#........................#
#........................#
#.........######.........#
#........................#
#........................#
#........................#
#........................#
#.....1............2.....#
##########################
```

- Cadre 832 × 632 (intérieur 800 × 600), centré à l'écran. Quatre côtés, plus `(316, 432, 516, 448)` et `(316, 248, 516, 264)`. Étages à 184 et 368 px. Départs : x = 216 et 616.
- **Intention** : les murs sont toujours à portée. On grimpe d'un saut mural à l'autre dans les deux couloirs de 300 px, on tourne autour des poutres. L'arène la plus rapide.
- **Murs** : ils avancent de 200 px chacun au lieu de 440, en 10 s comme aujourd'hui ; même fin à 400 px **(P)**. Alternative : même vitesse qu'aujourd'hui, donc fermés en 4,5 s.
- **Risques** : fuir en grimpant sans fin ; se retrouver collé à l'adversaire sans place pour parer (100 px de chaque côté des poutres à la fin). À mesurer dans des parties entre bots simples et à jouer à la main.
- **Accès, mesurés dans la simulation**, murs ouverts, à mi-course et fermés : du sol à la poutre basse, un saut simple. De la poutre basse à la haute, sortir du bord et revenir au double saut (jusqu'à 32 pas de tolérance), ou par le mur. Du sol à la poutre haute, 368 px : un saut mural puis le double saut (30 à 36 pas de tolérance). **(P) 15** : un saut mural compte pour « atteint depuis le sol » (critère 8), puisqu'il se fait sans dash.
- **Fait** (lot 5) : numéro 3, critères 2, 3, 5 à 9 et 17 (part de la simulation ; le 10 ne la concerne pas, aucune corniche). Reste : dessin, menus, partie en ligne, partie à la main ; les deux risques ci-dessus ne sont pas mesurés, le Sabre n'a pas de bot.
- **Maquette** : `07-bambouseraie.jpg` (les tiges deviennent les murs).

### S3 — Le Dojo

```
#########################################
#.......................................#
#.......................................#
#.......................................#
#.......................................#
#.......................................#
#.......................................#
#.......................................#
########.........................########
#.......................................#
#.......................................#
#.......................................#
#.......................................#
#................#######................#
#.......................................#
#.......................................#
#.......................................#
#.......................................#
#.............1...........2.............#
#########################################
```

- Cadre 1 312 × 632. Quatre côtés, plus `(556, 432, 756, 448)`, `(16, 272, 256, 288)`, `(1056, 272, 1296, 288)`. Étages à 184 et 344 px. Départs : x = 456 et 856.
- **Intention** : l'inverse des Corniches. La poutre est basse, au milieu du duel : passer dessous (168 px, saut coupé), dessus, ou se pendre. Les galeries hautes servent à plonger.
- **Risques** : un premier échange gêné par la poutre pour un débutant ; galeries un peu loin du jeu.
- **Accès, mesurés dans la simulation** : du sol à la poutre, un saut simple (encore possible 10 px plus haut, plus à 16). De la poutre à une galerie, 300 px de travers : le double saut, encore possible galerie 100 px plus loin. Du sol à une galerie sans la poutre, 344 px : le double saut aussi, avec 14 pas de tolérance au mieux sur le second appui et 8 à 12 px de marge en hauteur. Sans dash ni saut mural. Géométrie gardée telle quelle.
- **Fait** (lot 7) : numéro 2, critères 2, 3, 5 à 10 et 17 (part de la simulation). Reste : dessin, menus, partie en ligne, partie à la main.
- **Maquette** : `07-dojo.jpg` (poutres et lanternes).

## Last Stand

**Ce qui ne change pas** : kit, coups, parade, paliers toutes les 10 s, annonce 1 s avant, largeur totale 1 400, 1 190, 980, 770, 560, 300 px, mort subite à 70 s, élimination sous le bas de l'écran, départ à distance égale et places tirées au sort. **Toutes les arènes finissent plates, à 300 px, à 50 s.**

**Étages (P)** : la fiche dit la plateforme « toujours plate pour l'instant ». Un étage perd ses bouts au même moment que la plateforme et ne dépasse jamais au-dessus du vide : il rétrécit, il ne se casse pas. Alternative : étages fixes jusqu'à la fin ; refusée, on y camperait.

**Accroche au rebord (P)** : seulement aux deux bouts qui donnent sur le vide, comme aujourd'hui. Un étage au-dessus du sol ne s'accroche pas, on y saute. Alternative : tous les bords s'accrochent.

### L1 — Le Toit suspendu (à faire en premier)

```
........................................
........................................
........................................
........................................
........................................
........................................
........................................
........................................
........................................
...............##########...............
........................................
........................................
......1...2...3...4..5...6...7..8.......
...##################################...
........................................
........................................
........................................
........................................
........................................
........................................
........................................
........................................
........................................
```

- La plateforme d'aujourd'hui, inchangée, plus un toit, dessus à y = 380 (180 px plus haut) :

| Palier | 0 s | 10 s | 20 s | 30 s | 40 s | 50 s |
|---|---|---|---|---|---|---|
| Toit, x de… à… | 628–1 048 | 670–1 006 | 712–964 | 754–922 | 796–880 | disparu |
| Largeur | 420 | 336 | 252 | 168 | 84 | 0 |

- **Intention** : le toit du ring, décor sur la maquette, devient un perchoir que tout le monde veut et qui fond sous les pieds. En haut on évite la mêlée, mais il y a peu de place et on se fait pousser dans le tas.
- **Risques** : tasser 8 joueurs au centre ; toit qui arrête la projection vers le haut (pas les coups, choix 9) et sauve celui qui est dessous ; un double saut depuis le toit fait sortir la tête de l'écran d'au plus 76 px, une demi-seconde (personne n'est éliminé par le haut).
- **Maquette** : `08.jpg`, le toit à glands.

### L2 — Les Gradins

```
........................................
........................................
........................................
........................................
........................................
........................................
........................................
........................................
........................................
.......#######............#######.......
........................................
........................................
......1...2...3...4..5...6...7..8.......
...##################################...
........................................
........................................
........................................
........................................
........................................
........................................
........................................
........................................
........................................
```

- La plateforme d'aujourd'hui, plus deux gradins, dessus à y = 400 (160 px plus haut), qui perdent leur bout extérieur :

| Palier | 0 s | 10 s | 20 s | 30 s |
|---|---|---|---|---|
| Gauche | 278–578 | 383–578 | 488–578 | disparu |
| Droite | 1 098–1 398 | 1 098–1 293 | 1 098–1 188 | disparu |

- **Intention** : trois zones de combat à 8 au lieu d'une ligne, puis tout le monde ramené au centre. Un gradin aide à revenir quand on a été projeté haut.
- **Risques** : camper sur un gradin pendant 30 s ; à 2 ou 3 joueurs, on peut s'éviter ; la tête peut sortir de 56 px en haut.
- **Accès, mesurés dans la simulation** : de la plateforme à un gradin, un saut simple à chaque palier (encore possible 36 px plus haut). D'un gradin à l'autre, 520 px puis 610 px de travers : le double saut.
- **Fait** (lot 6) : numéro 2, critères 2, 3, 8, 9 et 11 à 17 (part de la simulation) ; seul, le bot tient 70 s sur 100 graines. Reste : dessin, menus, partie en ligne, partie à la main.
- **Maquette** : `08.jpg`, gradins de spectateurs du ring.

### L3 — Les Marches

```
........................................
........................................
........................................
........................................
........................................
........................................
........................................
........................................
........................................
........................................
..............3...4..5...6..............
.............##############.............
..........2..#............#..7..........
........######............######........
........#......................#........
...######......................######...
........................................
........................................
........................................
........................................
........................................
........................................
........................................
```

- Un plateau et deux marches de 100 px de chaque côté. Le rétrécissement d'aujourd'hui mange les marches une à une :

| Morceau (côté gauche, l'autre en miroir) | Rectangle | Perdu |
|---|---|---|
| Marche basse | `(138, 660, 348, 676)` | la moitié à 10 s, le reste à 20 s |
| Montant bas | `(348, 576, 364, 676)` | à 20 s, avec la marche basse |
| Marche du milieu | `(348, 560, 558, 576)` | la moitié à 30 s, le reste à 40 s |
| Montant haut | `(558, 476, 574, 576)` | à 40 s, avec la marche du milieu |
| Plateau | `(558, 460, 1118, 476)` | réduit à 688–988 à 50 s |

- **Intention** : le centre est aussi le sommet. Poussé dehors, on descend d'une marche avant le vide : deux chances de revenir au lieu d'une.
- **Ordre des sols (ADR 0025)** : plateau, marches du milieu, montants hauts, marches basses, montants bas ; la gauche avant la droite. Chaque sol garde son rang, on n'enlève que par la fin de la liste. La plateforme principale est le plateau.
- **Départs (P)** : à distance égale en x, comme la fiche, mais pas à la même hauteur dès 3 joueurs ; places tirées au sort. Alternative : tous sur le plateau, serrés à 62 px l'un de l'autre à 8. **(P) 14** : chacun part du sol le plus haut sous son corps ; à 6 joueurs, deux d'entre eux sont à cheval sur le bord de la marche du milieu, avec 4 px d'appui, et y tiennent. Alternative : les décaler de quelques px vers le centre.
- **Risques** : départ en bas jugé injuste ; le plateau final est 100 px plus haut qu'aujourd'hui, donc plus de temps pour revenir ; le bot ne sait pas monter une marche.
- **Accès, mesurés dans la simulation** : chaque marche d'un saut simple depuis celle du dessous, des deux côtés, à chaque palier. De la marche basse au plateau, il faut le double saut.
- **Cachette sous le plateau, essayée** : contre la face intérieure d'un montant haut, un joueur tient en sauts muraux et double saut jusqu'à ce que le montant disparaisse, à 40 s. Il n'y est pas à l'abri : un coup ne lit pas les montants, un adversaire debout sur la marche du milieu le touche en 99 pas au plus en frappant sans viser. La géométrie n'est donc pas changée. Reste à dire à la main si c'est agréable.
- **Bot** : sur une marche, il va vers le centre et saute quand un sol lui barre la route ; de chaque place de départ, il est sur le plateau en 80 pas au plus. Il s'y bat sans en redescendre : un adversaire resté sur une marche ne le voit pas venir.
- **Fait** (lot 8) : numéro 3, critères 2, 3, 8 et 11 à 17 (part de la simulation) ; seul, le bot tient 70 s sur 100 graines. Reste : dessin, menus, partie en ligne, partie à la main.
- **Maquette** : `06-toits.jpg` pour les toits en escalier, `08.jpg` pour le ring.

## Comment on tombe sur une arène

**Choix (P), tranché par le producteur le 26/12** : on choisit son arène dans l'écran où l'on lance la partie (en local, ce sera l'écran SOLO), en local comme en ligne. Les réponses possibles : « Au hasard » (en local seulement pour commencer), l'arène plate, puis chaque arène nouvelle.

- **En ligne, tout le monde choisit la même.** Un écart arrête le lancement avant le premier pas, avec un refus qui nomme les deux arènes. Sabre : « Duel refusé : ton adversaire joue sur Les Corniches, tu joues sur l'arène plate. Choisis la même arène sur les deux PC, puis relance le duel. » Last Stand, même à 2 : « Partie en ligne refusée : J2 joue sur Le Toit suspendu, tu joues sur l'arène plate. Choisis la même arène sur tous les PC, puis relance la partie. » Si plusieurs choses diffèrent, une seule est dite, dans cet ordre : version, jeu, arène, nombre de joueurs, liste.
- **Une arène que le jeu n'a pas** est refusée avant d'ouvrir Steam (« cette arène n'existe pas au Sabre… »), comme une arène demandée au bac à sable. Une arène inconnue chez l'autre joueur se dit « une arène inconnue ». Les lancements UDP de développement restent sur l'arène plate.
- **Pas de « Au hasard » en ligne au début** : on choisit une arène, la même pour tous. « Au hasard » viendra en ligne plus tard, quand la revanche changera le tirage. En local, l'arène est alors tirée de la graine de la partie.
- **Comment, sans toucher à `sb_net`** : la carte de partie que les machines comparent avant de jouer porte déjà le numéro du jeu, sur un octet que `sb_net` compare sans l'interpréter. Le pont y écrit `jeu + 16 × choix d'arène` (0 pour l'arène plate, 15, réservé à « Au hasard » pour plus tard). Aucun octet de plus sur le fil, `PROTOCOL` inchangé. Le numéro du jeu de l'en-tête d'un replay ne change pas : l'arène y va dans les options, et seule la fonction qui fabrique la carte de partie l'ajoute au numéro du jeu, d'après l'en-tête de la partie : jeu, replay et carte ne peuvent pas nommer deux arènes.
- Alternatives : tirage obligatoire par la graine commune ; une arène par manche ; choix par l'hôte seul, qui demanderait un nouveau message.

## Critères de réussite

**Données et anciennes parties**
1. L'arène plate de chaque jeu donne, pas pour pas, les mêmes sommes qu'avant sur les parties figées, version de simulation mise à part.
2. Un test vérifie sur chaque arène, à chaque palier : symétrie, passages de 140 px au moins, étages de 190 px au plus (hors arènes plates), cadre inchangé en hauteur, solides dans le cadre.
3. L'arène fait partie de la somme de contrôle : deux machines sur deux arènes différentes sont signalées dès le premier pas comparé.
4. L'en-tête d'un replay nomme l'arène, et le replay se rejoue à l'identique. Un en-tête sans arène vaut l'arène plate.

**Sabre**
5. Au départ et à chaque manche, les deux joueurs sont debout au sol, à 400 px l'un de l'autre, face à face.
6. Pour chaque position des murs (0 à 600), aucun espace entre un mur et le flanc d'une poutre centrale n'est inférieur à 100 px. Un joueur sur une corniche avalée est poussé dehors sans jamais recouvrir un solide.
7. Sur 200 graines d'entrées tirées, par arène : aucun joueur ne recouvre un solide, ne sort du cadre, ni ne reste bloqué (partant de chaque position relevée, une suite d'entrées fixée le ramène au sol en 180 pas au plus).
8. Chaque étage s'atteint depuis le sol et depuis l'étage du dessous, dash non utilisé.
9. On se suspend sous chaque poutre et corniche comme au plafond.
10. **Corniche avalée par le mur** : un joueur debout, en glissade ou suspendu sur une corniche est poussé vers le centre par la face du mur, à la vitesse du mur. Quand il ne reste plus sous lui de corniche, il tombe le long du mur, avec son saut mural et son double saut, et arrive au sol. À aucun pas il ne recouvre un solide, n'est coincé, ni ne perd une touche à cause du mur (« le coin n'est pas un piège mortel »). Testé dans les trois postures, des deux côtés, et pour un joueur sans aucune entrée.

**Last Stand**
11. À chaque palier, les bouts du sol sont ceux d'aujourd'hui (tableau des 6 largeurs) ; aucun sol n'apparaît ; il ne reste que 300 px, plats, au pas 3 000.
12. Tout morceau qui disparaît est annoncé en rouge-orangé pâle pendant les 60 pas qui précèdent, et aucun autre.
13. De 2 à 8 joueurs : départs à distance égale en x, chacun debout sur du sol, personne dans un solide.
14. Accroche seulement aux deux bouts au-dessus du vide ; un joueur suspendu tombe si son bout disparaît.
14 bis. **Sur le toit et dessous** : un coup pousse sur le toit comme au sol, mêmes valeurs. Projeté vers le haut sous le toit, on s'y cogne et on retombe, sans rester collé. Tomber du toit sur la tête d'un joueur ne fait rien : les corps se traversent, ni touche, ni rebond, ni élimination. Quand le toit disparaît sous un joueur, il tombe sur la plateforme et garde ses sauts.
15. 100 parties à 8 aux entrées tirées, par arène : aucun joueur dans un solide, aucune panique. À moins de 60 px d'un bout des sols (ou au-delà), la direction tirée est ramenée vers le centre, sans quoi aucune partie ne dure jusqu'à la disparition du toit ; les parties s'arrêtent au pas 3 100.
16. L1 et L2 : seul, le bot tient 70 s sur 100 graines, comme au critère 18 de la spec 013. **Non tenu pour le reste aujourd'hui** : il peut rester planté sous un joueur perché, ou immobile sur le toit si sa cible est dessous. À la charge de `dir-regles`, dans un lot après cette version (viser d'abord un adversaire à sa hauteur, descendre du toit par l'extérieur). Sans effet pour le joueur : le bot n'est branché dans aucune partie. L3 : même exigence, après avoir appris les marches ; tant que ce n'est pas fait, L3 n'est pas proposée. Le bot garde sa seule plateforme, la principale : retour, marge de 60 px et approche se calculent sur elle. Il peut marcher sous un joueur perché sans pouvoir le toucher. Les bots en ligne viennent après les mini-jeux : apprendre les étages au bot n'est pas dans cette spec, sauf pour Les Marches.

**En ligne et dans le jeu**
17. Un test de synchronisation par arène (2 joueurs au Sabre, 8 à Last Stand), avec retours en arrière, sans écart ; `cargo test` en debug et en `--release` pour `sb_sim`, `sb_net` et `sb_replay`.
18. En ligne, deux machines qui ont choisi la même arène jouent dessus ; deux choix différents donnent le message de refus, avec les deux noms d'arène, avant le premier pas.
19. Chaque arène est jouable depuis les menus, au clavier et à la manette ; la revanche locale garde le choix de l'arène. En local, « Au hasard » est proposé ; sur 1 000 graines, chaque arène sort à 5 points près de sa part.
20. L'image montre exactement les solides de la simulation, murs qui se ferment et paliers compris. Le `juge` confirme la lisibilité à 8 sur une capture.
21. Joué à la main par Tom : au moins trois matchs par arène. **Sans cela, la ligne du lot dit « pas joué ».**

## Tâches

Ordre convenu avec le producteur le 26/12. `sabre.rs` et `last_stand.rs` sont à `dir-regles`, menus et affichage à `dir-ecran`.

| N° | Lot | Contenu | Agent | Dépend de |
|---|---|---|---|---|
| 1 | Données | Les Corniches et Le Toit suspendu en données constantes, dans des fichiers nouveaux ; critères 2, 7 et 8 sans murs mobiles, 9, 11 et 13. Spec, choix (P), ADR 0025 | `sim-dev` | rien |
| 2 | Raccord des règles | L'arène devient une donnée du Sabre et de Last Stand, et une option du replay ; critères 1, 3 à 17. `SIM_VERSION` 12 | `sim-dev` (`sb_sim`, `sb_replay`), `net-dev` (tests de synchronisation de `sb_net`), `godot-dev` (ce que `sb_godot` doit adapter pour compiler) | 1, parade 14 intégrée, ordre pris avec `dir-regles` |
| 3a | Dessin | Solides et bandes des nouvelles arènes ; critères 12 et 20. Argument de lancement provisoire, en local seulement, qui ouvre une arène nouvelle pour que Tom l'essaie avant les menus ; pas de touche | `godot-dev` | 2 |
| 3b | Menus | Choix de l'arène, au-dessus de LANCER, noms en trois langues ; critère 19. **En ligne : livré** avec la tâche 4, avant le local (ligne ARÈNE des deux écrans Steam). **En local : à faire**, ni choix ni « Au hasard » ; le critère 19 reste ouvert | `godot-dev` | 3a, et le lot de `dir-ecran` qui déplace les entraînements locaux vers SOLO (`feat/007-solo-ouvre-flow`) |
| 4 | En ligne | Arène dans la carte de partie, message de refus ; critères 17 et 18. **Livré avant 3b en local**, dont il ne dépendait pas | `net-dev` ponctuel | `feat/008-revanche-en-ligne`, `fix/003-refus-texte-joueur` |
| 5 | Le Puits | Largeur d'arène et course des murs en données | `sim-dev` | 2, retours de Tom |
| 6 | Les Gradins | Données seules, plus les essais | `sim-dev` | 2, retours de Tom |
| 7 | Le Dojo | Données seules, plus les essais | `sim-dev` | 5 |
| 8 | Les Marches | Départs à plusieurs hauteurs, montants, bot | `sim-dev` | 6, bot « attaquer » intégré |

**Réseau en sommeil** : rien ne change dans `crates/sb_net/src`, un test de synchronisation par arène, et une arène n'est dite réglée qu'après une vraie partie en ligne de Tom avec un ami.

## Hors de cette spec

Plateformes qui bougent, pièges, glace, arènes à bonus, plateformes qu'on traverse par-dessous (elles changeraient le kit de tous les jeux), décors définitifs, vote d'arène, arène du Parkour.

## Choix provisoires, pour la liste de Hugo

| N° | Choix (P) | Alternative |
|---|---|---|
| 1 | Plusieurs arènes au Sabre, alors que la fiche n'en prévoit qu'une « pour le moment » | Garder la seule arène plate en classé |
| 2 | Étages à Last Stand, alors que la fiche la dit plate « pour l'instant » | Garder la seule plateforme plate |
| 3 | Les étages rétrécissent avec la plateforme et disparaissent avant la mort subite | Étages fixes |
| 4 | Accroche aux seuls bouts au-dessus du vide | Accroche à tous les bords |
| 5 | Le Puits : murs de 200 px de course en 10 s | Même vitesse qu'ailleurs, fermés en 4,5 s |
| 6 | Les Marches : départs à des hauteurs différentes, tirés au sort | Tous sur le plateau |
| 7 | Arène choisie dans l'écran où l'on lance la partie (SOLO en local), la même pour tous en ligne ; « Au hasard » (tiré de la graine, à parts égales) en local seulement pour commencer, en ligne plus tard | Tirage obligatoire à chaque match, ou une arène par manche |
| 8 | Se suspendre sous les poutres du Sabre | Plafond de l'arène seulement |
| 9 | Un coup vers le haut ou vers le bas touche à travers un étage fin de Last Stand | Un étage arrête les coups |
| 10 | Quitter le toit compte comme quitter la plateforme pour départager deux joueurs éliminés au même pas, et se poser sur le toit recharge l'accroche au rebord | Seule la plateforme principale compte |
| 14 | Les Marches : chacun part du sol le plus haut sous son corps, même avec 4 px d'appui (à 6 joueurs) | Décaler ces deux joueurs de quelques px vers le centre |
| 15 | Le Puits : la poutre haute s'atteint depuis le sol par un saut mural, sans dash | Baisser la poutre haute pour l'atteindre sans le mur |

Les choix 11 à 13 portent sur les menus et l'affichage : ils sont dans `docs/decisions-jour.md`.

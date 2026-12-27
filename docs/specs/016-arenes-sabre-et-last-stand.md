# 016 — De nouvelles arènes pour le Sabre et Last Stand

> **Statut** : **validée en provisoire par le producteur à la place de Tom, le 26 décembre 2026**, pour les règles communes, Les Corniches (S1), Le Toit suspendu (L1) et les choix (P) 1, 2, 3, 4, 7 et 8. Les choix 5 et 6 attendent leurs arènes. À confirmer par Hugo à son retour. **(P)** = choix provisoire, avec son alternative. Schémas de travail hors de git, dans `.studio/arenes/`. Choix 9 et 10 : appliqués, à trancher par Hugo. Les choix suivants (réglages en ligne, décor, annonces, cadre du Toit) sont dans `docs/decisions-jour.md`, sections « spec 016 » des 26 et 27 décembre.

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
6. Même cadre de simulation qu'aujourd'hui, dans toutes les arènes, bas éliminatoire compris. Le zoom et la place du score ne changent pas non plus, sauf l'exception d'affichage du Toit suspendu, dont l'image montre plus que le cadre (ADR 0003).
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
- **Risques** : tasser 8 joueurs au centre ; toit qui arrête la projection vers le haut (pas les coups, choix 9) et sauve celui qui est dessous ; un double saut depuis le toit monte la tête 75 px au-dessus du cadre : l'image de cette arène est donc un peu plus petite et va plus haut (zoom 1, ADR 0003), et le saut reste entier à l'écran.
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
- **Ordre des sols (ADR 0025)** : la plateforme principale est le premier sol à tous les paliers et chaque sol garde son rang ; un sol ne disparaît que par la fin de la liste. Ce schéma devra être réordonné avant d'être codé : plateau, marche et montant du milieu, puis marche et montant bas.
- **Départs (P)** : à distance égale en x, comme la fiche, mais pas à la même hauteur dès 3 joueurs ; places tirées au sort. Alternative : tous sur le plateau, serrés à 62 px l'un de l'autre à 8.
- **Risques** : départ en bas jugé injuste ; le plateau final est 100 px plus haut qu'aujourd'hui, donc plus de temps pour revenir ; le bot ne sait pas monter une marche.
- **Maquette** : `06-toits.jpg` pour les toits en escalier, `08.jpg` pour le ring.

## Décor des deux premières arènes

Affichage seulement (`godot/arena_decor.gd`, `godot/arena_backdrop.gd`) : aucun rectangle de jeu n'est recopié, tout vient de ceux que le pont donne pour l'image. D'après les images de Tom, sans piliers ni rien de plein sous une plateforme. L'arène plate et le bac à sable gardent leur dessin, au pixel près.

- **Les Corniches** : fond prune à points, le même dedans et autour du cadre, avec quelques rochers lointains à pointes. Traits de briques gris clair sur les murs, les corniches et la poutre. Le mur dessiné est exactement le mur touché : les joints sont dans la pierre, ils avancent d'un bloc avec la face, et le mur qui avance découvre ou avale les briques.
- **Le Toit suspendu** : fond prune à diagonales, et le grand toit du ring tout en haut, loin derrière, à peine plus clair que le fond et sans bord horizontal. Corde beige **dans** la plateforme (le sol touché reste le haut du blanc) ; elle s'arrête avant les bandes annoncées. Glands vert, bleu ardoise, gris et anthracite sous le toit, tous moins clairs que le plus sombre des joueurs ; ils partent avec lui, et le dernier est le gris.
- **Écran qui n'est pas 16:9** : au Toit, la trame continue dans les bandes jusqu'aux bords de la fenêtre, sinon elle dessine une limite d'arène qui n'existe pas (en 16:10, les chevrons du grand toit continuent aussi). Les bandes cachent toujours ce qui sort de la zone de jeu : un écran large ne montre pas plus de jeu.
- **Quelle arène a quel décor** : une table (jeu, numéro d'arène). Une arène absente de la table se joue sur le fond uni. Derrière un écran de refus ou d'erreur, aucun décor.
- Traits fins et distances à la face du mur : un nombre entier de vrais pixels, à toute taille de fenêtre. Sans cela, les joints tremblaient d'un pixel en 1280×720 quand les murs avançaient.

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
12. Tout morceau qui disparaît est annoncé en rouge-orangé (contour plein, remplissage à 30 %) pendant les 60 pas qui précèdent, et aucun autre.
13. De 2 à 8 joueurs : départs à distance égale en x, chacun debout sur du sol, personne dans un solide.
14. Accroche seulement aux deux bouts au-dessus du vide ; un joueur suspendu tombe si son bout disparaît.
14 bis. **Sur le toit et dessous** : un coup pousse sur le toit comme au sol, mêmes valeurs. Projeté vers le haut sous le toit, on s'y cogne et on retombe, sans rester collé. Tomber du toit sur la tête d'un joueur ne fait rien : les corps se traversent, ni touche, ni rebond, ni élimination. Quand le toit disparaît sous un joueur, il tombe sur la plateforme et garde ses sauts.
15. 100 parties à 8 aux entrées tirées, par arène : aucun joueur dans un solide, aucune panique. À moins de 60 px d'un bout de la plateforme (ou au-delà), la direction tirée est ramenée vers le centre, sans quoi aucune partie ne dure jusqu'à la disparition du toit ; les parties s'arrêtent au pas 3 100.
16. L1 et L2 : seul, le bot tient 70 s sur 100 graines, comme au critère 18 de la spec 013. Sur L1, il vise d'abord un adversaire du même étage et descend du toit si sa cible est dessous (spec 013, critère 20 bis) ; il reste planté seulement quand il est seul sous un joueur perché (accepté, (P)). Sans effet pour le joueur : le bot n'est branché dans aucune partie. L3 : même exigence, après avoir appris les marches ; tant que ce n'est pas fait, L3 n'est pas proposée. Le bot garde sa seule plateforme, la principale : retour, marge de 60 px et approche se calculent sur elle. Il peut marcher sous un joueur perché sans pouvoir le toucher. Les bots en ligne viennent après les mini-jeux : apprendre les étages au bot n'est pas dans cette spec, sauf pour Les Marches.

**En ligne et dans le jeu**
17. Un test de synchronisation par arène (2 joueurs au Sabre, 8 à Last Stand), avec retours en arrière, sans écart ; `cargo test` en debug et en `--release` pour `sb_sim`, `sb_net` et `sb_replay`.
18. En ligne, deux machines qui ont choisi la même arène jouent dessus ; deux choix différents donnent le message de refus, avec les deux noms d'arène, avant le premier pas.
19. Chaque arène est jouable depuis les menus, au clavier et à la manette ; la revanche locale garde le choix de l'arène. En local, « Au hasard » est proposé ; sur 1 000 graines, chaque arène sort à 5 points près de sa part.
    - **En local (écran SOLO)** : une ligne ARÈNE sous ENTRAÎNEMENT SABRE et une sous ENTRAÎNEMENT LAST STAND, avec « Au hasard », l'arène plate, puis les autres, dans l'ordre que donne le pont. L'arène plate est proposée tant que rien n'a été choisi. Le choix est gardé, un par jeu : revanche, « Changer de jeu », retour au menu, prochain lancement du jeu. Une valeur enregistrée inconnue redevient l'arène plate.
    - Une arène du pont sans nom dans une des trois langues fait échouer `menu_text_test.gd` ; à l'écran, elle montre son nom de code, jamais « arène plate ».
    - Tests : `menu_launch_test.gd` (clavier, manette, souris, liste de 7, place, garde du choix), `menu_options_test.gd` (réglages), `arena_choice_test.gd` (pont, revanche), `arena_choice.rs` (parts égales).
19 bis. **Décor** : joints et corde toujours dans les solides, rochers hors du cadre et loin du score, rien pour une arène plate, une arène sans décor ou un écran de refus ; la trame du Toit va jusqu'aux bords de la fenêtre à toute largeur, fenêtre redimensionnée en cours de partie comprise ; un joint garde sa distance à la face du mur, en pixels entiers, pendant que le mur avance (`arena_decor_test.gd`). Joueurs, sols, murs et annonces se lisent avant le décor (captures en 1920×1080, 1280×720 et 21:9).
19 ter. Au Toit suspendu, le sommet d'un double saut depuis le toit, tête comprise, est dans l'écran en 16:9, 16:10 et 21:9 (`top_texts_test.gd`). Sur l'arène plate, l'image est celle d'avant.
20. L'image montre exactement les solides de la simulation, murs qui se ferment et paliers compris. Le `juge` confirme la lisibilité à 8 sur une capture.
21. Joué à la main par Tom : au moins trois matchs par arène. **Sans cela, la ligne du lot dit « pas joué ».**

## Tâches

Ordre convenu avec le producteur le 26/12. `sabre.rs` et `last_stand.rs` sont à `dir-regles`, menus et affichage à `dir-ecran`.

| N° | Lot | Contenu | Agent | Dépend de |
|---|---|---|---|---|
| 1 | Données | Les Corniches et Le Toit suspendu en données constantes, dans des fichiers nouveaux ; critères 2, 7 et 8 sans murs mobiles, 9, 11 et 13. Spec, choix (P), ADR 0025 | `sim-dev` | rien |
| 2 | Raccord des règles | L'arène devient une donnée du Sabre et de Last Stand, et une option du replay ; critères 1, 3 à 17. `SIM_VERSION` 12 | `sim-dev` (`sb_sim`, `sb_replay`), `net-dev` (tests de synchronisation de `sb_net`), `godot-dev` (ce que `sb_godot` doit adapter pour compiler) | 1, parade 14 intégrée, ordre pris avec `dir-regles` |
| 3a | Dessin | Solides et bandes des nouvelles arènes ; critères 12 et 20. Argument de lancement provisoire, en local seulement, qui ouvre une arène nouvelle pour que Tom l'essaie avant les menus ; pas de touche | `godot-dev` | 2 |
| 3b | Menus | Choix de l'arène, au-dessus de LANCER, noms en trois langues ; critère 19. **En ligne : livré** avec la tâche 4, avant le local (ligne ARÈNE des deux écrans Steam). **En local : livré** (`feat/016-arene-solo`) : une ligne ARÈNE sous chaque entraînement de l'écran SOLO, « Au hasard » compris. Pas joué à la main | `godot-dev` | 3a, et le lot de `dir-ecran` qui déplace les entraînements locaux vers SOLO (`feat/007-solo-ouvre-flow`) |
| 4 | En ligne | Arène dans la carte de partie, message de refus ; critères 17 et 18. **Livré avant 3b en local**, dont il ne dépendait pas | `net-dev` ponctuel | `feat/008-revanche-en-ligne`, `fix/003-refus-texte-joueur` |
| 5 | Le Puits | Largeur d'arène et course des murs en données | `sim-dev` | 2, retours de Tom |
| 6 | Les Gradins | Données seules, plus les essais | `sim-dev` | 2, retours de Tom |
| 7 | Le Dojo | Données seules, plus les essais | `sim-dev` | 5 |
| 8 | Les Marches | Départs à plusieurs hauteurs, montants, bot | `sim-dev` | 6, bot « attaquer » intégré |

**Réseau en sommeil** : rien ne change dans `crates/sb_net/src`, un test de synchronisation par arène, et une arène n'est dite réglée qu'après une vraie partie en ligne de Tom avec un ami.

## Hors de cette spec

Plateformes qui bougent, pièges, glace, arènes à bonus, plateformes qu'on traverse par-dessous (elles changeraient le kit de tous les jeux), décors définitifs (ceux des deux premières arènes sont provisoires), vote d'arène, arène du Parkour.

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

Ce tableau s'arrête aux règles et au choix de l'arène. La liste complète des choix (P) de cette spec, avec leurs numéros, est dans `docs/decisions-jour.md` (sections « spec 016 » des 26 et 27 décembre 2026) ; seuls les choix 5 et 6, qui attendent leurs arènes, ne sont qu'ici.

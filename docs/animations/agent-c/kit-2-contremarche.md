# Kit 2 — Contremarche

> Le corps ne ment jamais. C'est l'escalier qui raconte.

## Parti pris

Dans le noir, on ne voit pas l'escalier : on le **compte**. Une marche, deux, trois… et la quatrième n'est pas là. Ce kit ne touche **jamais** au corps : à chaque image, la tête, le torse, les jambes et la lame sont exactement ceux du jeu (écart mesuré : 0 px sur toutes les images des démos). Toute l'animation de transition vit **derrière** le corps, sous forme d'escalier du temps :

- des **échos** creux de la pose de départ, un pour chaque paire d'images passées, chacun posé une marche plus bas et plus en arrière (1,5 px), qui disparaissent du plus ancien au plus récent, marche par marche ;
- des **traînées en marches** : la trajectoire d'une main, d'un pied, de la tête ou de la pointe de la lame, échantillonnée toutes les 2 images et tracée uniquement en horizontales et verticales, comme un profil d'escalier ;
- des **gestes de bras tenus « sur deux »** : quand les bras (qui ont le droit de sortir de la boîte) ont un geste secondaire, il ne prend qu'une valeur par paire d'images, en paliers.

C'est un kit graphique, sec, d'encre et de règle : le contraire du ressort.

## Généalogie (inventée, et assumée comme vraie)

- **Les Escaliéristes de Prague-Nord** (1919-1938), atelier fondé par **Anselm Krüttenbach**, ancien métreur d'escaliers devenu animateur après avoir compté treize marches dans un escalier qui en avait douze. Son traité *Du temps compté en contremarches* (1923) affirme qu'« une durée n'est qu'un escalier dont on a perdu la rampe ».
- **L'axiome du corps honnête** : on ne déforme jamais le personnage pour dire le mouvement ; on dessine ce que le mouvement laisse derrière lui.
- **La règle du nez de marche** : de chaque instant passé, on ne garde que l'arête ; un écho est un contour, jamais une surface.
- **La règle du treizième degré** : aucune transition n'a plus de douze marches visibles à la fois (ici : 3 échos et 4 points de traînée au plus par transition).
- Krüttenbach projetait ses films en comptant les marches à voix haute ; ses assistants appelaient « marche fantôme » l'image qu'il croyait voir et qui n'existait pas. Ici, la marche fantôme, c'est l'écho : l'image d'avant, qu'on croit encore voir.

## Rêvé, puis jeté (trop loin pour le point 3)

| Idée | Pourquoi elle est jetée |
| --- | --- |
| Le corps lui-même animé « sur deux » (une pose tenue 2 images) | La pose du jeu arriverait une image en retard une fois sur deux : lecture retardée. |
| Un écho **devant** le corps à l'arrêt, là où l'élan l'aurait porté (la marche en trop) | Dessine une silhouette là où le joueur n'est pas : fausse information de position. |
| Un vrai escalier dessiné sous les pieds au double saut | Ressemble à une surface où l'on peut se tenir (règle du décor du guide). |
| Des échos de la lame pendant la feinte | Une lame fantôme peut se lire comme la vraie : la garde deviendrait ambiguë. |
| L'écho debout au-dessus d'un joueur qui entre en glissade | Cache que la boîte est passée à 48 px de haut. |
| Les échos dans la couleur pleine du joueur | À 8 joueurs, un écho plein se confondrait avec un autre stickman. |

## Conventions

Mêmes conventions que le kit 1 (repère, i1 = âge 0, `main0` éloignée, `main1` proche, poses de base du Sabre : voir `kit-1-estomac.md`, « Poses de base du Sabre »). En plus :

- **Écho j** (j = 1, 2, 3) d'une transition commencée au pas t0 : le squelette de base du jeu au pas `t0 − (2j − 1)` (1, 3 et 5 images avant), recalculé à partir de l'état présent (pose précédente et son âge final, action précédente), posé dans le monde à `prev_pos(t0) − vel(t0 − 1) × (2j − 1)/60` (vitesse lue au pas d'avant la transition), puis décalé d'une marche : **−1,5·j px en x (vers l'arrière de l'écho), +1,5·j px en y**. Trait de 1 px (le corps en a 4,32), couleur du joueur mélangée à 55 % vers le fond, opaque, tête en cercle creux. Visible tant que `a < 2·(n − j + 1)` : avec 3 échos, le plus ancien dure 2 images, le suivant 4, le plus proche 6.
- **Parties** d'un écho : `tout` ; `sans bras` (ni bras ni lame : au Sabre, toujours) ; `jambes` (seulement les jambes).
- **Traînée en marches** d'un point : ses positions il y a 6, 4, 2 et 0 images (pose du jeu recalculée, déplacée de `−vitesse × k/60`), reliées par une horizontale puis une verticale. Trait de 1 px, couleur des échos, ou gris pâle `#C9CFDB` pour la pointe de la lame.
- **Tenue sur deux** : un décalage de bras `D` vaut `D × (1 − 2·⌊a/2⌋ / durée)` : il change une fois toutes les 2 images.
- Couleurs des effets : écho (couleur du joueur à 45 %), gris `#8A90A0`, gris pâle `#C9CFDB`. Jamais de rouge-orangé ni de jaune.

### Règle d'interruption commune

Les échos appartiennent au passé : une fois posés, ils finissent leur décompte même si une nouvelle transition commence (ils ne bougent plus, ils sont fixés dans le monde). Les traînées et les tenues de bras s'arrêtent net avec leur transition (elles dépendent de l'âge de la transition en cours). Si deux transitions se suivent de près, leurs échos se superposent ; proposition pour le jeu : 6 échos au plus par joueur, les plus anciens retirés d'abord (la démo n'a pas de plafond, aucune de ses boucles n'en montre plus de 4 à la fois).

### Mémoire d'affichage

Comme le kit 1, plus, pour chaque transition, `prev_pos` à son pas de départ et `vel` lue au pas précédent (pour poser les échos). Tout le reste est recalculé à partir de l'état présent : une traînée n'est pas un historique mémorisé, elle ne peut donc pas montrer un passé mal prédit après un rollback.

## Faits du projet utilisés

Ceux du kit 1 (boîte, proportions, poses, durées du kit de mouvement et du Sabre, zone de coup, vues). **Non précisé dans les fichiers** : idem kit 1 (coordonnées des poses du Sabre, longueur de lame 60 px, `action_since` au retour à `Neutral`, pose pendant `Over`, plongeante).

## Transitions

Le corps est **identique à la pose du jeu** dans toutes les lignes : la colonne « images clés » décrit les échos, traînées et bras.

### Déplacement

| # | Départ → arrivée | Durée | Images clés, articulation par articulation | Courbe | Effets dessinés | Si interrompue |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | `Idle` → `Run` | 6 | i1 : course exacte ; 1 écho (tout) de l'arrêt, 1 image avant, à (−1,5 ; +1,5). Traînée du pied éloigné : pointe à −6, −4, −2, 0 images, en marches qui suivent le corps. i3 : écho disparu. i6 : traînée finie. | paliers de 2 images | écho, traînée | écho fini ; traînée coupée |
| 2 | `Run` → `Idle` | 6 | i1 : arrêt exact ; 2 échos de course (1 et 3 images avant, à 9 et 27 px derrière, vitesse 540) ; mains +6 x à i1-i2, +4 à i3-i4, +2 à i5-i6. | sur deux | échos | échos finis ; mains coupées |
| 3 | demi-tour | 6 | i1 : miroir exact ; 2 échos tournés dans l'ancien sens ; traînée de la tête ; mains −6, −4, −2 x (vers l'ancien sens) par paliers de 2. | sur deux | échos, traînée | idem |
| 4 | `Run`/`Idle` → `Jump` | 8 | i1 : saut étiré du jeu ; 3 échos de la course à l'appel (1, 3, 5 images avant), chacun une marche plus bas : l'escalier monte vers le corps. Traînée du pied proche. i3 : écho 3 disparu ; i5 : écho 2 ; i7 : écho 1. | sur deux | échos, traînée | échos finis ; traînée coupée |
| 5 | `Jump` → `DoubleJump` | 8 | i1 : boule exacte ; 3 échos du premier saut (étiré) sous elle ; traînée de la tête. | sur deux | échos, traînée | idem |
| 6 | → `Fall` (sommet) | 8 | i1 : chute exacte ; 2 échos sans bras du saut ; traînées des deux mains ; mains −6 y à i1-i2, −4,5, −3, −1,5 par paliers. | sur deux | échos, 2 traînées | idem |
| 7 | → `Land` / `Run` avec `landed_at` | 6 | i1 : écrasement du jeu ; 2 échos de la chute au-dessus (1 et 3 images avant, déjà plus haut). Poussière en escalier de chaque côté : 3 marches de 4 px de large et 3 px de haut, de (±6, −9) à (±18, 0). | une marche retirée par paire d'images, par le haut | échos, poussière | idem |
| 8 | → `Dash` | 9 | i1 : dash exact ; 3 échos de la course au départ. 3 bouffées **carrées** grises fixées au départ, côtés 4, 3, 2 px, qui perdent 1 px toutes les 2 images. | sur deux | échos, bouffées | échos et bouffées finis |
| 9 | `Dash` → sortie | 6 | i1 : pose d'arrivée exacte ; 2 échos du dash ; traînée de la tête ; mains +8 x, puis +5,3, +2,7 par paliers. | sur deux | échos, traînée | échos finis ; reste coupé |
| 10 | `Run` → `Slide` | 8 | i1 : glissade exacte (boîte de 48) ; 3 échos **des jambes seulement** (jamais plus haut que la boîte présente) ; traînée du pied proche. | sur deux | échos de jambes, traînée | idem |
| 11 | `Slide` → `Run`/`Idle` | 6 | i1 : pose debout exacte ; 2 échos de la glissade au ras du sol ; traînée de la tête qui monte en marches. | sur deux | échos, traînée | idem |
| 12 | `Fall` → `WallSlide` | 8 | i1 : glissade murale exacte ; 2 échos de la chute ; traînée de la main contre le mur (elle descend en marches). | sur deux | échos, traînée | idem |
| 13 | `WallSlide` → `WallJump` | 8 | i1 : poussée du jeu ; 3 échos collés au mur, une marche plus bas chacun ; traînée du pied éloigné. | sur deux | échos, traînée | idem |
| 14 | `Jump` → `Ceiling` | 8 | i1 : suspension exacte ; 2 échos du saut dessous ; traînées des deux mains qui arrivent au plafond. | sur deux | échos, 2 traînées | idem |
| 15 | `Ceiling` → `Fall` | 6 | i1 : chute exacte ; 2 échos suspendus au-dessus ; traînée de la tête. | sur deux | échos, traînée | idem |

### Combat (Duel au sabre)

Au Sabre, les échos n'ont **ni bras ni lame**, et la main qui tient la lame n'a aucune tenue : seule la pointe de la lame laisse une traînée pâle, en marches.

| # | Départ → arrivée | Durée | Images clés | Courbe | Effets dessinés | Si interrompue |
| --- | --- | --- | --- | --- | --- | --- |
| 16 | garde haute → basse | 6 | i1 : garde basse exacte ; 1 écho sans bras de la garde haute (2 images) ; traînée de la pointe, de l'avant au-dessus de la tête jusqu'aux tibias, en 1 à 3 marches. | sur deux | écho, traînée pâle | écho fini ; traînée coupée |
| 17 | garde basse → haute | 6 | i1 : garde haute exacte ; 1 écho accroupi ; traînée de la pointe qui monte en marches. | sur deux | idem | idem |
| 18 | garde → préparation | 8 | i1 : préparation exacte ; 2 échos de la garde ; traînée de la pointe qui part vers l'arrière en marches. | sur deux | échos, traînée | coupée par la feinte ou le coup |
| 19 | feinte | 8 | i1 : nouvelle préparation exacte ; 2 échos de la première préparation (sans lame) ; traînée de la pointe d'un niveau à l'autre, en marches. | sur deux | échos, traînée | une 2ᵉ feinte repose 2 échos |
| 20 | préparation → frappe | 4 | i1 à i3 : frappe exacte. La **coupe est un escalier** : la pointe de la lame à la dernière image de préparation, puis à chaque image active, reliées en marches (2 points à i1, 3 à i2, 4 à i3), gris pâle, trait 1,3. i4 : dernière image. | une marche par image | escalier de coupe | coupé par un contact |
| 21 | frappe → récupération | 8 | i1 : récupération exacte ; 1 écho sans bras du coup ; traînée de la pointe qui descend. | sur deux | écho, traînée | idem |
| 22 | récupération → garde | 6 | i1 : garde exacte ; 1 écho de récupération ; la pointe remonte en marches. | sur deux | écho, traînée | idem |
| 23 | garde → parade ; parade réussie | 6 ; 6 | i1 : parade exacte ; 1 écho de garde ; traînée de la pointe qui se redresse. Réussie (`parried_at`) : un **nez de marche** (équerre de 5 + 5 px) au contact, aux 2/3 de la lame. | sur deux | écho, traînée, équerre | idem |
| 24 | parade → parade ratée | 8 | i1 : déséquilibre exact ; 2 échos de la parade ; la main libre bat l'air par paliers : (+6, −4) à i1-i2, (−4, +2) à i3-i4, (+3, −2) à i5-i6, 0 ensuite. | sur deux | échos | touche : arrêt sur image, tenue coupée |
| 25 | coup paré → désarmé | 8 | i1 : désarmé exact ; 3 échos du coup qui descendent l'escalier (1,5 px par marche) ; traînée de la pointe ; main libre (+8, −4), puis (6, −3), (4, −2), (2, −1) par paliers. | sur deux | échos, traînée | idem |
| 26 | bloc et recul de 120 px | 8 | i1 : garde exacte à la nouvelle place ; 3 échos **à l'ancienne place** (`prev_pos`) ; 3 contremarches grises verticales, hautes de 12, 8 et 4 px, à 4, 8 et 12 px derrière l'ancienne place, qui s'effacent de la plus petite à la plus grande (i3, i5, i7). | sur deux | échos, contremarches | finis |
| 27 | choc (recul de 150 px, les deux) | 8 | i1 : récupération exacte à la nouvelle place ; 3 échos chacun à sa place d'avant le choc ; 2 équerres opposées au point de choc ((50, −74) depuis l'ancienne place), i1 à i6. | sur deux | échos, équerres | finis |
| 28 | touche reçue (arrêt sur image de 4) | 4 | pas de `hit_at` : flash blanc d'une image. Pendant l'arrêt, corps immobile et exact ; un écho sans bras de plus à chaque image, à (−2j, +3j) : le touché « tombe d'une marche » par image, 3 échos à la dernière. | une marche par image | échos qui tombent | le replacement les efface |
| 29 | attaque plongeante | 8 | i1 : plongeante exacte ; 3 échos du saut au-dessus ; traînée de la pointe vers le bas en marches. | sur deux | échos, traînée | atterrissage : échos finis |

### Autres transitions

| # | Départ → arrivée | Durée | Images clés | Courbe | Effets | Si interrompue |
| --- | --- | --- | --- | --- | --- | --- |
| 30 | réapparition (replacement, `Neutral`) | 6 | i1 : garde exacte à la place de départ. 3 échos (tout) **au-dessus** du corps, à (−2j, −4j) : il descend les trois dernières marches. Écho 3 : 2 images, écho 2 : 4, écho 1 : 6. | sur deux | échos | — (entrées ignorées) |
| 31 | début de manche | 4 | i1 : garde exacte ; deux nez de marche gris (équerres de 3 + 4 px) de part et d'autre des pieds, à ±9 et ±13 px. | tenu | nez de marche | finis |
| 32 | fin de match (`Over`) | tenu | toutes les 12 images, un écho sans bras de plus à (−2j, +2j), 3 au plus, qui restent : la partie s'arrête sur un escalier. | toutes les 12 images | échos | — |
| 33 | attente (`Idle` depuis 180 images) | boucle de 90 | toutes les 90 images, pendant 12 images, 3 petites marches grises (traits de 3 px) montent à côté de la tête, une de plus toutes les 4 images : il compte. | toutes les 4 images | marches | toute autre pose les efface |

## Preuve du point 3

### Ce qui vaut pour toutes les transitions

- **Rien ne touche la simulation** : fonction de dessin côté Godot, qui lit la vue et la mémoire d'affichage ; aucune boîte, durée, fenêtre ni position n'est écrite.
- **Lisible à l'image 1, par construction** : le corps (tête, cou, torse, jambes) et la lame sont exactement ceux du jeu à chaque image. Mesuré sur les 2 758 images de joueur des démos : écart maximal 0 px. Seuls les bras libres (au Sabre : la main éloignée seulement) reçoivent une tenue, et la lame ne bouge jamais (0 écart sur 1 480 images du Sabre).
- **Boîte** : le corps est celui du jeu, déjà testé dans la boîte par `skeleton.rs` ; le compteur de la démo donne **0 image sur 2 758** hors de la boîte.
- **Rien de caché** : les échos et traînées sont dessinés **derrière** le corps, en trait de 1 px (le corps en a 4,32), à 45 % de la couleur, tête creuse, et vivent 6 images au plus ; ils ne recouvrent pas le trait de recharge (au sol, sous les pieds : seule la poussière d'atterrissage et les nez de marche de début de manche s'en approchent, à 6 px de côté). Un écho ne montre jamais une silhouette plus haute que la boîte présente (glissade : jambes seulement), ni une lame.
- **Rien d'ajouté qui avantage** : un écho est toujours une position passée réelle (jamais devant, jamais ailleurs), vue au même moment par les deux joueurs ; les traînées sont recalculées à partir de l'état présent (fonction pure), pas d'un historique qui pourrait garder une prédiction fausse.
- **Pas de hasard** : paliers de 2 images comptés sur l'âge en pas ; deux calculs du même état donnent le même dessin.
- **Couleurs** : couleur du joueur à 45 % vers le fond, `#8A90A0`, `#C9CFDB`, blanc du flash : ni rouge-orangé, ni jaune.

### Transition par transition

| # | Arrivée lisible à i1 | Boîte | Rien caché / ajouté | Lit seulement |
| --- | --- | --- | --- | --- |
| 1-3 | corps du jeu ; mains libres en paliers | corps du jeu | échos derrière, positions passées | pose, âge, `facing`, `prev_pos`, `vel` |
| 4-6 | saut, boule, chute du jeu | idem | échos sous ou derrière, sans bras à la chute | idem |
| 7 | écrasement du jeu | idem | poussière au sol, côtés | `landed_at` |
| 8-9 | dash et sortie du jeu | idem | bouffées au départ, pas sur le trait de recharge | pose, `prev_pos` |
| 10 | glissade du jeu, boîte de 48 | idem | échos de jambes seulement : la baisse de la boîte reste visible | pose |
| 11-15 | poses du jeu | idem | échos et traînées derrière | pose, âge |
| 16-17 | lame à son niveau à i1 | idem | écho sans lame ; la traînée de pointe ne dessine aucune lame | `guard`, mémoire du changement |
| 18-19 | préparation exacte à i1 ; la garde haute n'apparaît pas | idem | échos sans lame | `action`, `action_since` |
| 20 | frappe exacte, zone de coup inchangée | idem | escalier sur le trajet réel de la pointe | `action`, `attack_level` |
| 21-22 | récupération, garde exactes | idem | — | `action` |
| 23 | lame verticale exacte | idem | équerre au pas de `parried_at` | `parried_at` |
| 24-25 | déséquilibre, désarmé exacts | idem | échos du passé | `action` |
| 26-27 | garde, récupération à la position du jeu | idem | échos à l'ancienne place = là où était le joueur | `blocked_at`, `clashed_at`, `prev_pos` |
| 28 | flash et pose de touche | idem | échos du corps touché, pendant l'arrêt seulement | `hit_at`, `phase` |
| 29 | plongeante exacte | idem | — | `action` |
| 30-32 | garde exacte, place de départ | idem | échos et nez de marche hors du corps | `phase`, `phase_since` |
| 33 | arrêt exact | idem | 3 traits près de la tête | âge |

## Démo

`kit-2-contremarche.html` : mêmes commandes que le kit 1. Cocher « pose du jeu sans le kit » montre que le corps se superpose exactement au trait fin à chaque image.

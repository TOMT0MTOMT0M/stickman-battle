# Fiche du Sabre (Sword Art), à jour du 20 décembre 2026

Cette fiche remplace, pour le Sabre, les pages 4 à 6 de `docs/gdd/Fiches du prototype.pdf`, qui décrivent encore l'ancien système (deux gardes, feinte, bloc automatique, replacement après une touche). Elle rassemble les règles validées par Hugo : au premier duel du 18 décembre (spec 005), puis dans ses réponses du 20 décembre (`docs/questions/2026-12-20-reponses-hugo.md` et, pour la 2e série, `docs/questions/2026-12-20-reponses-hugo-serie2.md`). Écrite par Claude Code à la demande de Hugo (réponse 88). **Hugo la relit.**

Durées en secondes et en pas de jeu (60 pas par seconde). « (provisoire) » : choix pris faute de règle dans la fiche, jamais tranché par Hugo ; à valider à la relecture. Aujourd'hui, restent dans ce cas : l'opacité du pas atténué de l'invincibilité, le contrôle pendant la glissade du choc (ligne « Choc »), le comportement en l'air d'une parade ratée, et trois détails des murs (avance symétrique, 400 px entre les murs, mur qui pousse). Distances en px de simulation (ADR 0003). « À coder » : règle décidée, pas encore dans le jeu (spec 009).

## Le duel

- 2 joueurs. Une manche se gagne en retirant 3 touches à l'adversaire. Le match va au premier à 3 manches.
- Chrono de 45 s (2 700 pas) par manche. Il ne tourne que pendant le combat, et s'arrête pendant l'arrêt sur image. À zéro, celui qui a le plus de touches restantes gagne la manche ; à égalité, mort subite : la prochaine touche gagne.
- Après 30 s sans touche, les murs se rapprochent pour pousser au combat ; la manche s'arrête à 45 s au plus (réponse 98). Les murs avancent à vitesse constante pendant 10 s, jusqu'à une largeur d'arène de 400 px ; après une touche ils restent où ils sont, et repartent après **10 s (600 pas de combat) sans nouvelle touche** ; les 30 s ne valent que pour le premier départ des murs dans la manche (2e série, n° 1 et 2 ; Hugo, 21/12, question 8). Codé (spec 009, tâche 2) :
  - les 30 s du premier départ (1 800 pas) et les 10 s de la reprise (600 pas) sont des secondes de combat (comme le chrono : rien pendant le calme du début ni pendant l'arrêt sur image) ; seule une touche remet le compte à 0 (une parade ou un choc, non) ; dès qu'il y a eu une touche dans la manche, le seuil est de 600 pas, même si les murs n'ont jamais bougé (une touche au pas de combat 900 : murs en route au pas de combat 1 500, et non 2 700) ; les murs gardent la place atteinte, ils ne reculent jamais ; une nouvelle manche remet les murs à leur place et le seuil à 1 800 ;
  - les deux murs avancent du même écart vers le centre, 440 px chacun en 10 s, soit 44 px/s (provisoire) ;
  - 400 px entre les faces des deux murs (Hugo, 21/12, question 5 : les 400 px se mesurent entre les faces des murs) : les murs finissent pile sur les places de départ (x = 456 et 856) ;
  - un mur qui rejoint un joueur le pousse vers le centre, comme un mur de l'arène (provisoire) : le joueur garde le contrôle (course, saut, saut mural sur le mur) ; personne n'est jamais coincé entre deux murs, il reste toujours 400 px ; un joueur resté sur sa place de départ finit à 14 px de la face du mur (la moitié de sa boîte), poussé vers le centre ; un mur arrête aussi la glissade du choc à sa place du moment ;
  - sans aucune touche, les murs ont fini d'avancer à 40 s, et le chrono finit la manche à 45 s ; une manche en mort subite (égalité au chrono) peut durer plus de 45 s, comme avant les murs, et les murs y suivent la même règle, avec la reprise à 600 pas sans touche.
- 0,4 s (24 pas) de calme au début du match et entre deux manches.
- Arène fermée de 1 280 × 600 px. Places de départ à 400 px l'un de l'autre, face à face (2e série, n° 8).
- Les deux stickmen se traversent.

## Mouvement

- Le kit de mouvement complet : course, sauts, saut mural, accroche au plafond, glissade au sol. La glissade est gardée.
- Dash : Défense avec une direction horizontale, diagonales comprises. Recharge de 1 s (60 pas). Après un dash, un temps mort de 0,1 s (6 pas) bloque tout : attaque, parade, nouveau dash.
- Pas de regard verrouillé : reculer retourne le joueur et son sabre.

## Une seule garde

- Il n'y a plus qu'une garde. La direction verticale ne change rien au Sabre. Plus de garde basse, plus de feinte, plus de bloc automatique.

## Attaque

- Action, au sol ou en l'air : préparation de 0,15 s (9 pas), coup actif 0,05 s (3 pas), récupération 0,25 s (15 pas). Le déplacement reste libre pendant l'attaque (2e série, n° 6).
- Zone du coup : 110 px devant soi à partir du milieu du corps, sur la moitié haute du corps. Un joueur en glissade passe dessous.
- Un coup ne donne qu'un contact.
- Coup plongeant : une attaque lancée en l'air suit l'attaquant. Il reste tel quel ; sa pose a été refaite (la lame traversait le corps) et validée par Hugo (2e série, n° 11).

## Parade

- Bouton à part : clic droit, ou B à la manette. Le dash est sur Maj, ou la gâchette droite.
- Fenêtre de **14 pas** (environ 0,23 s ; Tom, 25/12/2026, (P) à confirmer par Hugo ; alternative 9), au sol comme en l'air, en mouvement. On ne pare jamais de dos : la direction tenue tourne le joueur à chaque pas de la fenêtre, avant que le coup soit jugé, donc se tourner vers l'attaquant au pas même du contact pare. Exception (P) : pendant les 8 pas d'un saut mural, la direction est ignorée et le joueur garde le dos au mur (spec 005, critères 5 à 6 bis).
- Parade réussie : l'attaquant est étourdi 0,5 s (30 pas) et **figé sur place** : il ne peut ni bouger, ni sauter, ni attaquer, ni parer, ni dasher. Le contre est garanti (réponse 89). Codé (spec 009, tâche 1) ; en l'air, il tombe tout droit sans contrôle (2e série, n° 3).
- Parade ratée : 0,3 s (18 pas) vulnérable, et **immobile** : ni déplacement, ni saut, ni dash, ni attaque, ni parade, comme à Last Stand (2e série, n° 7) ; sa vitesse horizontale passe à 0 et un dash en cours s'arrête net ; en l'air, le joueur tombe tout droit sans contrôle (provisoire : Hugo a dit seulement « immobile, comme à Last Stand » ; question 6 de la spec 009). La fenêtre de parade, elle, laisse le déplacement libre. Codé (spec 009, tâche 6).
- Parade et dash pressés au même pas : la parade part (2e série, n° 5).

## Choc

- Deux coups actifs au même pas, dont au moins un touche : choc. Personne n'est touché.
- Les deux joueurs reculent de 150 px en glissade rapide vers l'arrière de chacun, puis passent en récupération (réponses 86 et 101). Codé (spec 009, tâche 1).
- Glissade du choc : 15 px par pas, soit 900 px/s, pendant 10 pas (0,17 s), sans aucun contrôle pendant la glissade, arrêtée par un mur (2e série, n° 4) ; la récupération court déjà pendant la glissade, avec sa durée d'avant (provisoire).
- Chaque coup est jugé seul.

## Touche

- Le touché perd une touche. Arrêt sur image de 0,07 s (4 pas), flash blanc.
- Aucun replacement : positions et sens sont gardés, et la manche continue.
- Le touché est invincible 0,5 s (30 pas) et passe en semi-transparence 10 fois par seconde, sans couleur (2e série, n° 9 ; opacité du pas atténué : 35 %, provisoire). Il peut bouger et parer ; **attaquer met fin à son invincibilité**, dès le pas où il presse l'attaque (réponse 90). Codé (spec 009, tâche 1).

## Apparence

- Lame de 48 px, sauf le coup plongeant : 58 px, seule exception (2e série, n° 12). Elle saute d'une pose à l'autre, sans fondu.
- Poses : celles de la planche, avec « garde », « coup » et « plongeant » refaites (spec 009, tâche 4 : main devant et bras plié pour le coup, bras moins hauts ; mains devant et bas pour le plongeant, lame qui ne traverse plus le corps) : validées par Hugo (2e série, n° 11).
- Bras libres : 6 px au plus hors de la boîte du corps.
- Recul du buste et de la tête au choc, avec les valeurs actuelles.
- Accents gardés tels quels : poussée avant le saut (qui reste discrète), fente pendant l'attaque, choc au désarmement (2e série, n° 13). Codés sans l'historique des vues : fonctions pures de l'état affiché (`anim_kit::accents`). Retouches du trait de recharge du dash, de la boule du double saut et de la glissade au mur : validées (2e série, n° 14).
- Détail des poses : `docs/guide-de-style.md`, section « Duel au sabre ».

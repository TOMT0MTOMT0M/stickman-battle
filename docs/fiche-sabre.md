# Fiche du Sabre (Sword Art), à jour du 20 décembre 2026

Cette fiche remplace, pour le Sabre, les pages 4 à 6 de `docs/gdd/Fiches du prototype.pdf`, qui décrivent encore l'ancien système (deux gardes, feinte, bloc automatique, replacement après une touche). Elle rassemble les règles validées par Hugo : au premier duel du 18 décembre (spec 005), puis dans ses réponses du 20 décembre (`docs/questions/2026-12-20-reponses-hugo.md`). Écrite par Claude Code à la demande de Hugo (réponse 88). **Hugo la relit.**

Durées en secondes et en pas de jeu (60 pas par seconde). « (provisoire) » : choix pris faute de règle dans la fiche, jamais tranché par Hugo ; à valider à la relecture. Distances en px de simulation (ADR 0003). « À coder » : règle décidée, pas encore dans le jeu (spec 009).

## Le duel

- 2 joueurs. Une manche se gagne en retirant 3 touches à l'adversaire. Le match va au premier à 3 manches.
- Chrono de 45 s (2 700 pas) par manche. Il ne tourne que pendant le combat, et s'arrête pendant l'arrêt sur image. À zéro, celui qui a le plus de touches restantes gagne la manche ; à égalité, mort subite : la prochaine touche gagne.
- Après 30 s sans touche, les murs se rapprochent pour pousser au combat ; la manche s'arrête à 45 s au plus (réponse 98). **À coder.**
- 0,4 s (24 pas) de calme au début du match et entre deux manches.
- Arène fermée de 1 280 × 600 px. Places de départ à 400 px l'un de l'autre (provisoire).
- Les deux stickmen se traversent.

## Mouvement

- Le kit de mouvement complet : course, sauts, saut mural, accroche au plafond, glissade au sol. La glissade est gardée.
- Dash : Défense avec une direction horizontale, diagonales comprises. Recharge de 1 s (60 pas). Après un dash, un temps mort de 0,1 s (6 pas) bloque tout : attaque, parade, nouveau dash.
- Pas de regard verrouillé : reculer retourne le joueur et son sabre.

## Une seule garde

- Il n'y a plus qu'une garde. La direction verticale ne change rien au Sabre. Plus de garde basse, plus de feinte, plus de bloc automatique.

## Attaque

- Action, au sol ou en l'air : préparation de 0,15 s (9 pas), coup actif 0,05 s (3 pas), récupération 0,25 s (15 pas). Le déplacement reste libre pendant l'attaque (provisoire).
- Zone du coup : 110 px devant soi à partir du milieu du corps, sur la moitié haute du corps. Un joueur en glissade passe dessous.
- Un coup ne donne qu'un contact.
- Coup plongeant : une attaque lancée en l'air suit l'attaquant. Il reste tel quel ; sa pose a été refaite (spec 009).

## Parade

- Bouton à part : clic droit, ou B à la manette. Le dash est sur Maj, ou la gâchette droite.
- Fenêtre de 7 pas (environ 0,12 s), au sol comme en l'air, en mouvement. On ne pare jamais de dos.
- Parade réussie : l'attaquant est étourdi 0,5 s (30 pas) et **figé sur place** : il ne peut ni bouger, ni sauter, ni attaquer, ni parer, ni dasher. Le contre est garanti (réponse 89). **À coder** : aujourd'hui l'étourdi peut encore se déplacer et sauter.
- Parade ratée : 0,3 s (18 pas) vulnérable, déplacement libre (provisoire).
- Parade et dash pressés au même pas : la parade l'emporte (provisoire).

## Choc

- Deux coups actifs au même pas, dont au moins un touche : choc. Personne n'est touché.
- Les deux joueurs reculent de 150 px en glissade rapide vers l'arrière de chacun, puis passent en récupération (réponses 86 et 101). **À coder** : aujourd'hui le recul est un déplacement d'un coup.
- Chaque coup est jugé seul.

## Touche

- Le touché perd une touche. Arrêt sur image de 0,07 s (4 pas), flash blanc.
- Aucun replacement : positions et sens sont gardés, et la manche continue.
- Le touché est invincible 0,5 s (30 pas) et clignote. Il peut bouger et parer ; **attaquer met fin à son invincibilité** (réponse 90). **À coder** : aujourd'hui il garde son invincibilité en attaquant.

## Apparence

- Lame de 48 px, sauf le coup plongeant : 58 px (Hugo, 20/12, réponse 12). Elle saute d'une pose à l'autre, sans fondu.
- Poses : celles de la planche, sauf « coup » (bras bizarres et trop hauts) et « plongeant » (lame qui traverse le corps), refaites (spec 009, tâche 4 : main devant et bras plié pour le coup, mains devant et bas pour le plongeant, lame de 48 px pour le coup, 58 px pour le plongeant). (H), à relire par Hugo sur les captures `poses-sabre-*.png` et `accent-*.png`.
- Bras libres : 6 px au plus hors de la boîte du corps.
- Recul du buste et de la tête au choc, avec les valeurs actuelles.
- Accents gardés : poussée avant le saut, fente pendant l'attaque, choc au désarmement. Codés sans l'historique des vues : fonctions pures de l'état affiché (`anim_kit::accents`). (H), à relire par Hugo sur les captures `poses-sabre-*.png` et `accent-*.png` : les amplitudes et les courbes par kit sont des choix d'affichage.
- Détail des poses : `docs/guide-de-style.md`, section « Duel au sabre ».

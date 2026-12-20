# Contradictions et questions ouvertes, 17 décembre 2026

Relevé fait en préparant le jalon 1. Les documents de Hugo ne sont pas modifiés ici : c'est à Hugo d'y reporter ses réponses.

## Questions de design

**Statut : réponses provisoires.** Le 17 décembre 2026, Tom a demandé à Claude d'y répondre, et a répondu lui-même à J19 à J22. Hugo a répondu à J4, J13, J15, S6, S7 et S13, marquées **Validé par Hugo**. Il peut encore changer toutes les autres. Une fois d'accord, Hugo les reporte dans le GDD ou les fiches.

**Mise à jour du 20 décembre 2026** : Hugo a confirmé toutes les réponses restantes (`docs/questions/2026-12-20-reponses-hugo.md`, n° 3, 52, 93, 94, 97, 98 et 104), avec trois corrections : J5 (n° 94), S5 (n° 104, la glissade est gardée) et S11 (l'hôte choisit le nombre de jeux). Chaque ligne porte sa réponse.

### Jalon 1 (kit de mouvement)

Les 22 réponses sont retenues telles quelles. Le code les utilise, et elles se règlent à la séance de ressenti (tâche 13 de la spec 001).

| # | Question | Réponse retenue |
|---|---|---|
| J1 | **Bunnyhop.** Si l'excès de vitesse retombe de 1 200 px/s² en l'air, un saut en fait perdre environ 850 px/s, alors qu'un bunnyhop en gagne 43. Il ne servirait à rien. Où l'excès doit-il retomber ? | En l'air, seulement au-dessus de 864 px/s<br>**Validé par Hugo (20/12)** (n° 97). |
| J2 | **Gravité au sommet.** Aucune valeur dans l'étude game feel. Combien, et combien de temps ? Maintenir le bouton ne doit pas faire sauter plus haut. | 50 % pendant 6 images au plus, à partir du sommet<br>**Validé par Hugo (20/12)** (n° 97). |
| J3 | **Fin du dash sans saut.** Si on garde 1 600 px/s, un dash au sol fait environ 520 px au lieu de 240. À quelle vitesse ressort-on ? | 540 px/s au plus, vitesse verticale à 0<br>**Validé par Hugo (20/12)** (n° 97). |
| J4 | **Mur unique.** On regagne environ 160 px à chaque saut sur le même mur, donc on peut grimper un mur seul. Le GDD ne parle que de deux murs proches. Voulu ? | **Validé par Hugo** : oui pour l'instant, à revoir plus tard |
| J5 | **Plafond.** Quand la seconde d'accroche se recharge-t-elle ? | Au sol ou sur un mur<br>**Validé par Hugo (20/12)** avec une correction (n° 94) : au sol ou sur un mur, mais toucher un mur ne recharge plus la seconde **pendant qu'on est accroché**. |
| J6 | **Dessin et boîte.** Le GDD dit que la hitbox est exactement ce qu'on voit. Les bras en course et l'étirement au saut peuvent-ils en sortir ? | Les bras oui, le corps jamais<br>**Validé par Hugo (20/12)** (n° 97). |
| J7 | **S'accroupir à l'arrêt.** Le GDD le suggère, les fiches n'en parlent pas. | Pas au jalon 1<br>**Validé par Hugo (20/12)** (n° 97). |
| J8 | **Recharge du dash.** Les 1,5 s partent-elles du déclenchement ou de la fin du dash ? | Du déclenchement<br>**Validé par Hugo (20/12)** (n° 97). |
| J9 | **« 3,5 écrans en 10 s ».** À 540 px/s, on parcourt 2,8 écrans de 1 920 px, ou 3,8 avec le zoom de l'ADR 0003. Qu'est-ce qui compte, la vitesse ou le nombre d'écrans ? | Garder 540 px/s<br>**Validé par Hugo (20/12)** (n° 97). |
| J10 | **Lâcher la direction à grande vitesse** (dash-saut, bunnyhop) : freinage immédiat ou élan gardé ? | Freinage normal<br>**Validé par Hugo (20/12)** (n° 97). |
| J11 | **Saut depuis la glissade.** Les + 15 % peuvent-ils dépasser le plafond de 864 px/s, ou s'ajouter au bunnyhop ? | Ni l'un ni l'autre<br>**Validé par Hugo (20/12)** (n° 97). Précisé par la n° 93 : le +15 % ne vaut que pour le premier saut qui suit une vraie glissade, les suivants reprennent +8 %. |
| J12 | **Glissade qui s'arrête sous un obstacle bas.** Le stickman resterait coincé. | Il continue à 378 px/s au moins et peut faire demi-tour<br>**Validé par Hugo (20/12)** (n° 97). |
| J13 | **Direction du dash.** Le GDD dit que la souris et le stick droit donnent la direction du dash. Les fiches parlent seulement de 8 directions. Suit-il le déplacement ou la visée ? | **Validé par Hugo** : le déplacement (ZQSD, stick gauche) |
| J14 | **Bunnyhop raté.** Le GDD dit qu'un saut raté remet la vitesse à zéro. Avec les 4 000 px/s² des fiches, rater d'une image ne coûte que 67 px/s, et tout le bonus est perdu en 5 images. Faut-il revenir à 540 px/s d'un coup ? | Garder les 4 000 px/s² des fiches<br>**Validé par Hugo (20/12)** (n° 97). |
| J15 | **Dash pendant un bunnyhop.** Un dash sans saut ramène à 540 px/s (J3), même si on allait à 864 avant. Le dash doit-il faire perdre cette vitesse ? | **Validé par Hugo** : oui, il la fait perdre |
| J16 | **Glissade.** Les 0,4 s de recharge partent-elles de la fin de la glissade ? Garde-t-elle la vitesse au-dessus de 540 px/s pendant ses 0,5 s ? | Oui aux deux<br>**Validé par Hugo (20/12)** (n° 97). |
| J17 | **Plafond.** La seconde d'accroche se partage-t-elle entre plusieurs accroches avant la recharge ? | Oui<br>**Validé par Hugo (20/12)** (n° 97). |
| J18 | **Gravité réduite au sommet.** Vaut-elle aussi pour le double saut, le saut mural et le dash-saut ? | Oui, une fois par saut<br>**Validé par Hugo (20/12)** (n° 97). |
| J19 | **Dash pendant la recharge.** Le trait clignote-t-il et le son part-il, comme sous un plafond bas ? | Le trait clignote, sans son<br>**Validé par Hugo (20/12)** (n° 97). |
| J20 | **Atterrissage avec une direction tenue.** Pose d'atterrissage, ou course tout de suite ? | Course immédiate, écrasement dessiné par-dessus<br>**Validé par Hugo (20/12)** (n° 97). |
| J21 | **Boule du double saut.** Jusqu'à quand dure-t-elle ? Un dash-saut en l'air la montre-t-il ? | Jusqu'au sommet, et oui<br>**Validé par Hugo (20/12)** (n° 97). |
| J22 | **Dessin de la glissade au sol.** Dans le sens du mouvement, ou de la dernière direction pressée ? | Dans le sens du mouvement<br>**Validé par Hugo (20/12)** (n° 97). |

### Jalons suivants

| # | Jeu ou sujet | Question | Réponse retenue |
|---|---|---|---|
| S1 | Flow | Un seul fantôme, en solo seulement. En versus, voit-on encore les autres joueurs courir en direct ? | Oui, en direct et semi-transparents, sans contact. Le fantôme d'un record reste réservé au solo.<br>**Validé par Hugo (20/12)** (n° 52) : en direct, **avec une transparence légère**, sans contact. Le fantôme d'un record reste réservé au solo. |
| S2 | Flow en soirée | 90 s d'essais libres (GDD, paquet 45) ou course unique avec 15 s pour finir (fiches) ? | En soirée, 90 s d'essais libres : c'est la décision la plus récente. En Versus libre, course unique avec 15 s pour finir.<br>**Validé par Hugo (20/12)** (n° 52) : en soirée, 90 s d'essais ; en course libre à plusieurs, 1 course puis 15 s pour finir. |
| S3 | Last Stand | Rétrécissement toutes les 15 s (GDD) ou 10 s (fiches) ? | 10 s. À 15 % par palier, la plateforme fait 350 px à 50 s, juste avant le passage à 300 px prévu par les fiches.<br>**Validé par Hugo (20/12)** (n° 3) : 10 s, 105 px retirés de chaque côté d'un coup, bord en rouge pâle (30 %) 1 s avant, palier final à 300 px annoncé aussi. |
| S4 | Sword Art | Les murs se rapprochent après 30 s sans touche (GDD) et la manche s'arrête à 45 s (fiches) : les deux ? | Les deux. Les murs poussent au combat dès 30 s sans touche, et la manche s'arrête à 45 s.<br>**Validé par Hugo (20/12)** (n° 98) : 30 s puis les murs, 45 s au plus. |
| S5 | Sword Art | Bas veut dire garde basse et glissade. Laquelle garde-t-on ? | La garde basse. La glissade au sol est coupée dans ce jeu, comme les fiches le permettent.<br>**Dépassée (Hugo, 20/12, n° 104)** : il n'y a plus qu'une garde, et la glissade au sol est **gardée** au Sabre. |
| S6 | Trails | Les zones rouge-orangé restent, comme vrai danger, redessinées avec une forme reconnaissable (par exemple une rangée de pics le long du mur). Que se passe-t-il exactement quand on les touche ? | **Validé par Hugo** : on est éliminé au contact. Le rouge-orangé veut dire « ça tue » partout. |
| S7 | Dash | Poussière au dash (paquet 39) ou aucune particule (règle du GDD) ? | **Validé par Hugo** : les particules légères sont autorisées. 3 bouffées grises en aplat, après le jalon 1. Le GDD, qui les interdit, reste à mettre à jour. |
| S8 | TimingS, Freestyle | « 1 joueur » dans le tableau, pas de solo dans les fiches. | Pas de solo pour ces deux jeux. Le tableau passe à 2–8 joueurs.<br>**Validé par Hugo (20/12)** (n° 98) : TimingS et Freestyle de 2 à 8 joueurs, sans solo. |
| S9 | Incognito | Manche de 60 s (tableau) ou 90 s (fiche) ? | 90 s : c'est la durée confirmée au paquet 58.<br>**Validé par Hugo (20/12)** (n° 98) : 90 s. |
| S10 | Hyperball | 4 joueurs au plus (tableau) ou 8 (fiche) ? Le choix change la classe réseau. | 8 joueurs, donc classe réseau C.<br>**Validé par Hugo (20/12)** (n° 98) : 8 joueurs. |
| S11 | Soirée | 1 h, ou 20 à 30 min pour 10 jeux ? Écran des règles de 10 ou 5 s ? Le réglage « fête » est encore cité alors qu'il est supprimé. | 10 jeux, soit 20 à 30 min. Une soirée d'une heure en enchaîne plusieurs. Écran des règles de 10 s, passé dès que tout le monde est prêt. Le réglage « fête » disparaît.<br>**Validé par Hugo (20/12)** (n° 98) avec une précision : **l'hôte choisit le nombre de jeux** (10 par défaut, environ 25 à 30 min). Règles pendant 10 s, passées si tout le monde est prêt. Le mode « fête » est supprimé. |
| S12 | Tournoi | Jusqu'à 16 joueurs, mais le lobby s'arrête à 8. | 8 joueurs au plus, comme le lobby.<br>**Validé par Hugo (20/12)** (n° 98) : 8 joueurs au plus. |
| S13 | Démo | Citée dans Équipe, outils et jalons. Le GDD (paquet 40) refuse la démo gratuite et le Next Fest. | On suit le GDD : pas de démo gratuite ni de Next Fest. Un Steam Playtest sert aux tests. **Validé par Hugo** : pas de Next Fest d'octobre 2027, le jeu sera sorti avant. |

## Points techniques, tranchés par Tom le 17 décembre 2026

| Point | Décision |
|---|---|
| 60 ou 120 pas (GDD), 60 (fiches) | 60 |
| Tolérances de 80 ms (GDD) ou 83 ms (fiches) | En images : 5 pour le bord et le bunnyhop, 6 pour la mémoire de touche |
| « Hors de l'écran » dépend du zoom | Limites de mort écrites dans l'arène, en unités |
| Recharge du dash | Au déclenchement (J8) |
| Vitesse de course | 540 px/s (J9) |
| Dash sous un plafond bas | Refusé, recharge non consommée, signal visuel et sonore court |
| Gauche et droite ensemble | La dernière pressée gagne, résolu à la lecture des entrées, avant GGRS |
| Saut gardé en mémoire avant l'atterrissage | Compte comme bunnyhop |
| Saut pressé en l'air, double saut disponible | Le buffer passe d'abord si le sol arrive dans les 6 images |
| Fin de la glissade au sol | Au relâchement de Bas ou à l'arrêt |
| Numérotation des images | Image 1 = pas qui suit la détection, exemples chiffrés dans la spec 001 |
| Bunnyhop impossible à tester dans 1 417 px | Deuxième arène d'environ 4 000 px, caméra qui suit à l'horizontale seulement, sans lissage |
| Coin et plafond touchés ensemble | Correction de coin d'abord |
| Hyperball, classe B dans le GDD | Classe C, le jeu va jusqu'à 8 joueurs (S10) |
| Classement Steam : exclu du proto (GDD), prévu au jalon 5 | Suivre le jalon 5, tester tôt ce que permet l'app 480 |
| Cadrage cité mais absent de `docs/` | Mention retirée, les ADR font foi |

## Relecture des ADR

### 0001, stack
- Godot remplace Bevy, que recommandent encore trois documents de Hugo : Comparatif, Équipe et Dossier de janvier. Choix assumé.
- « Dernière version stable » désignerait Godot 4.8, sortie le 10 décembre 2026. L'ADR 0002 fige 4.7.2.

### 0003, échelle (accepté)
- Les fiches parlent d'une arène de 1 920 × 1 080. Tranché : c'est la taille de l'écran. Une arène à caméra fixe tient dans 1 417 × 797 px de simulation.
- Une caméra qui suit pour tout jeu plus large contredit le GDD, qui la réserve au parkour, au grappin et à La couronne.
- Last Stand tient de justesse : 1 400 px de simulation, soit 1 896 px à l'écran sur 1 920.
- Bras sans hitbox : voir J6.

### 0004, périmètre v1
- Le GDD prévoit un accès anticipé où des jeux s'ajoutent ensuite. Retarder la sortie pour les deux FPS n'est donc pas la seule option.
- OneTap et Arcane sortent du cadre 2D et de la physique simple (rectangles, segments, cercles) décrits par le GDD.
- Le test technique FPS après le jalon 4 n'apparaît pas dans les jalons de Hugo.

### 0005, palette (accepté)
- La planche des fonds montre encore un rouge, un orange et un jaune comme couleurs de joueurs, maintenant réservés.
- L'alerte de danger a un contour et un remplissage dans l'ADR, l'un ou l'autre dans le GDD.
- Le GDD laisse choisir sa couleur au lobby. Tranché : la forme de tête suit la couleur.
- La palette n'a été testée que sur fond sombre, alors que le GDD propose un fond clair et un choix de la teinte danger.

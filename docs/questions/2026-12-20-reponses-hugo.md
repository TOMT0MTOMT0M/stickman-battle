# Réponses de Hugo aux 104 questions (20 décembre 2026)

Réponses au PDF « Questions pour Hugo » du 19/12. Hugo a validé chaque ligne dans le chat du projet, paquet par paquet. Quand il a corrigé une proposition, c'est indiqué **(Hugo)**.

## 1. Last Stand (ex-Roi de la plateforme)

1. a) On additionne les points de la place et +1 par poussée. b) Le classement de la manche suit l'ordre d'élimination, et les poussées ne font qu'ajouter des points. c) **Pas d'égalité (Hugo)** : départage par celui qui a quitté la plateforme le plus tard, puis par le plus de poussées, puis par un tirage au sort identique sur toutes les machines.
2. Le dash et le bunnyhop sont coupés. On garde la glissade au sol, ainsi que la glissade et le saut contre le flanc de la plateforme (« pas besoin du full mouvement »).
3. Un palier toutes les 10 s. On retire 105 px de chaque côté, d'un coup. Le bord qui va disparaître passe en rouge pâle (30 %) 1 s avant. Le palier final à 300 px est annoncé aussi.
4. Le joueur touché part dans le sens où regarde celui qui frappe.
5. La zone couvre toute la hauteur du corps. Le coup haut touche au-dessus de la tête et le coup bas sous les pieds. La direction est prise à l'appui. Un coup peut toucher plusieurs joueurs. Deux joueurs qui se frappent en même temps sont touchés tous les deux, sans choc.
6. La charge dure jusqu'à 0,6 s et passe de ×1 à ×1,8 de façon linéaire. **Le coup ne part pas tout seul : il faut lâcher le bouton (Hugo).** Au maximum, la charge est gardée tant qu'on tient. On avance à mi-vitesse au sol comme en l'air. Le coup chargé peut être paré.
7. L'attaquant paré reçoit la projection qu'aurait reçue sa victime, dans le sens opposé, sans étourdissement. On ne peut pas parer de dos.
8. Le bord accroche à 24 px du flanc, de 16 px au-dessus à 48 px au-dessous du dessus de la plateforme. Au bout d'1 s, le joueur lâche. L'accroche est interdite pendant 0,5 s après un coup. La remontée compte comme le premier saut, et le double saut reste disponible.
9. Le joueur touché n'a plus de contrôle en l'air pendant 0,3 s, puis il le retrouve.
10. 3 manches, avec les points cumulés (décision du 16/12).
11. Une marge visible autour de la plateforme, pour voir les joueurs tomber. Le joueur éliminé éclate en traits.
12. Les places sont tirées au sort (le même tirage partout), à égale distance, avec un espace libre aux deux bouts. Tout le monde regarde vers le centre au départ.
13. La parade est sur le même bouton qu'au Sabre (clic droit / B). Le bouton du dash ne fait rien.
14. La propulsion remplace la vitesse que le joueur avait.
15. 900 px/s vers l'extérieur et 300 px/s vers le haut : ce sont bien les valeurs du coup normal.
16. Pour le coup vers le bas, c'est l'attaquant qui est en l'air. Bas + coup au sol donne un coup normal. La cible tombe tout droit, sans vitesse horizontale.
17. Les 3 s sont comptées jusqu'au passage sous l'écran. Un coup paré ne compte pas comme une touche. **En revanche, une parade qui fait tomber l'attaquant rapporte le bonus à celui qui a paré (Hugo).**
18. La plateforme fait 16 px d'épaisseur, avec le dessus à 560 px du haut de l'écran. Valeurs à ajuster en test.
19. Pas d'accroche sous la plateforme.
20. Le délai de grâce pour sauter (coyote, environ 0,1 s) s'applique aussi quand le sol disparaît.
21. a) On ne bouge pas pendant une parade ratée. b) Coup et parade appuyés au même instant : la parade part. c) L'action d'une cible touchée est annulée. d) Deux attaquants qui touchent en même temps ont tous les deux le bonus.

## 2. Déconnexions et parties à 8

22. Le bot reprend le stickman tout de suite. Un vote de pause est possible, 60 s au plus. On n'attend pas un joueur déjà éliminé. **Les points gagnés par le bot comptent pour le joueur parti (Hugo).** Arrêter la partie pour tout le monde n'est toléré que dans le prototype.
23. Les seuils proposés sont ok (1 % d'attente, 5 % au maximum). Au plus 1 accroc visible par manche. Ping maximal de 150 ms. Si 2 joueurs sur 8 ou plus citent du lag, ce n'est pas jouable.
24. La manche continue avec le bot. **Aucune pénalité pour celui qui quitte : « tu quittes tant pis » (Hugo).**
25. Un joueur à plus de 150 ms n'est pas compté pour juger le lag, et il est seulement averti.
26. L'alerte de ping s'affiche en haut à droite en jeu, puis aussi dans le salon quand il existera.
27. A partout (rollback). Le plan B n'est utilisé que là où A ne tient pas.
28. Le rôle de l'hôte tourne à chaque manche, pour être « le plus équitable possible ».
29. Terminer la manche suffit pour commencer.
30. Le plan B s'applique jeu par jeu.
31. On essaie d'abord d'autres réglages de délai.
32. On ajoute la question « as-tu senti du lag ? ».
33. En duel, une pause de 60 s puis un forfait suffisent pour le prototype.

## 3. Flow (Parkour)

34. Les 3 parcours seront décrits avec Claude dans le projet d'ici le 31/12 (Claude fait les schémas).
35. Au début, seulement des blocs et des piques immobiles. Les dangers mobiles viendront ensuite. Un parcours peut être plus haut qu'un écran, avec une caméra qui suit aussi verticalement.
36. L'arrivée est une ligne verticale.
37. Le stickman est figé pendant le compte à rebours. Il part dès le « Go » si on tient une touche.
38. On peut rejouer 0,3 s après une mort, sans compte à rebours. Le chrono démarre au premier mouvement.
39. Arrivée et pique au même instant : l'essai est réussi.
40. En solo, le jeu attend « Recommencer ». En soirée, il relance tout seul.
41. Un essai solo est relancé au bout de 5 minutes.
42. Le temps du créateur est le meilleur temps de Hugo ou de Tom. L'or est à +10 %, l'argent à +25 % et le bronze à +50 %. Ces temps seront ajustés après les tests.
43. Hugo place 3 à 5 points de passage sur ses dessins. L'écart reste affiché 2 s.
44. Un seul fantôme, choisi par le joueur. Par défaut, c'est son record, ou le record du monde s'il n'en a pas.
45. Son propre record est blanc, celui d'un pote prend la couleur du pote, et le record du monde est doré.
46. Le fantôme reste à l'arrivée.
47. Après un réglage, le classement repart à zéro. L'ancien temps reste dans le profil, marqué « ancienne version ».
48. Prototype : seulement le classement des potes.
49. Le Flow à plusieurs viendra à l'étape des menus.
50. Les touches provisoires sont ok. « Recommencer » = R au clavier, Y à la manette.
51. Un record non vérifié est caché.
52. Confirmé. En course à plusieurs, on voit les autres en direct, **avec une transparence légère (Hugo)** et sans contact. En soirée : 90 s d'essais. En course libre : 1 course, puis 15 s pour finir.

## 4. Menus et écrans

53. Les maquettes 09 à 14 font foi. « Jouer en ligne » ouvre un sous-écran : party privée ou party publique.
54. Écran titre : le logo, le stickman et « Appuie sur une touche ». Toute touche le passe sauf Échap. SKILLSTICK reste provisoire. Le stickman du I a les bras le long du corps.
55. « Retour » sur le premier écran propose de quitter. Les listes bouclent. Le curseur revient sur le choix qu'on avait quitté.
56. On navigue avec les flèches et ZQSD. Le survol de la souris sélectionne. Le curseur se cache dès qu'on utilise le clavier ou la manette.
57. Le menu Échap contient Reprendre, Options et Quitter, plus « Demander une pause » en party privée (vote à la majorité, 60 s au plus). Le stickman reste immobile pendant le menu. Hors ligne, Échap met en pause.
58. Écran de résultat hors soirée : Revanche (en duel, les deux doivent accepter), Changer de jeu, Retour au menu.
59. Quitter est un départ immédiat : le bot reprend en groupe, et c'est un forfait immédiat en duel. On demande une confirmation.
60. Claude écrit les textes (tutoiement, court, un peu fun) et Hugo valide. Claude traduit en anglais et en espagnol, des potes relisent, avant le Playtest.
61. La même règle de sélection vaut partout. Le contour cyan dans le salon veut dire « c'est toi ». Le fond des menus est une grille.
62. On prend un pack d'icônes gratuit (Kenney) : Xbox, PlayStation et clavier-souris.
63. Sons : tic (naviguer), clac (valider), tic grave (revenir), bzz (erreur). Claude propose 3 ou 4 musiques libres de droits et Hugo choisit. **Hugo peut acheter des packs de sons si besoin.**
64. Glissement de 0,2 s entre les menus, fondu au noir pour entrer dans un jeu.
65. Ordre : Options, Récap, Solo, Profil, Pass. Indispensables pour l'étape des menus : Options et Récap.
66. Le drapeau n'apparaît que sur le menu principal. La langue est détectée via Steam.
67. Son : général, musique, effets, annonceur. Image : plein écran, résolution, synchronisation verticale, limite de FPS, affichage des FPS et du ping. Touches : tout remappable. Sensibilité : souris (Flick, OneTap, Arcane, avec un convertisseur CS/Valorant) et zone morte de la manette. Daltonisme : 3 modes. Tout s'applique tout de suite. On peut choisir la teinte du danger, mais une seule à la fois.
68. Recommencer et Pause sont remappables. Deux actions sur la même touche : leurs touches sont échangées automatiquement. Il y a un bouton « tout réinitialiser ».
69. AZERTY et QWERTY sont gérés automatiquement, sans réglage visible.
70. Les entrées pas encore faites ouvrent une page « À venir ».
71. L'écran de règles arrive à l'étape des menus, et le tuto plus tard.

## 5. Apparence, textes, nom

72. SKILLSTICK reste provisoire. Vérifier les marques (EUIPO, INPI, USPTO) avant la page Steam.
73. Les textes provisoires sont gardés.
74. La lame fait 48 px. **Poses à refaire : « coup » (les bras sont bizarres et trop hauts, Hugo) et « plongeant » (la lame traverse le corps).**
75. Les bras raccourcis sont validés.
76. Les bras libres dépassent de 6 px au plus.
77. Le recul du buste et de la tête est ok avec les valeurs actuelles.
78. Les 3 accents sont gardés : poussée avant le saut, fente pendant l'attaque, choc au désarmement.
79. La lame saute d'une pose à l'autre, sans fondu.
80. À corriger : un contour sombre pour le trait de recharge, une boule du double saut plus visible, et une glissade au mur avec la main plaquée et de la poussière. Le reste va pour le prototype.
81. Le bourdonnement du dash refusé est ok en attendant un vrai son.

## 6. Divers

82. Au Sabre, les joueurs se traversent.
83. **Pas de regard verrouillé (Hugo : « bizarre pour se déplacer ») : reculer retourne le joueur.**
84. Une diagonale compte comme un dash. Le temps mort de 0,1 s bloque tout.
85. La zone couvre la moitié haute du corps, sur 110 px à partir du milieu du corps. Un joueur en glissade passe dessous.
86. Il y a choc si au moins un coup touche. Les deux joueurs passent en récupération, et chaque coup est jugé seul.
87. 0,4 s de calme. Le chrono s'arrête pendant l'arrêt sur image.
88. Tom (ou Claude Code) met à jour la fiche du Sabre et le guide de style, et Hugo relit.
89. L'attaquant paré est figé pendant 0,5 s : le contre est garanti.
90. Le joueur invincible peut bouger et parer, mais attaquer met fin à son invincibilité. L'arrêt sur image de 0,07 s est gardé.
91. À la manette : parade sur B, dash sur la gâchette droite.
92. Le coup plongeant est inchangé (sauf sa pose, voir 74).
93. Le +15 % ne vaut que pour le premier saut qui suit une vraie glissade, ensuite +8 % par saut.
94. Toucher un mur ne recharge plus l'accroche au plafond pendant qu'on est accroché.
95. Le bord du sol compte comme un mur : c'est voulu.
96. On garde les touches d'enregistrement jusqu'aux menus, puis elles passent dans un menu réservé aux développeurs.
97. Les 19 réponses sont confirmées, avec la correction de la 94. On ajustera à la séance de ressenti.
98. Tout est confirmé. Sword Art : 30 s puis murs, 45 s max. TimingS et Freestyle : 2 à 8 joueurs, sans solo. Incognito : 90 s. Hyperball : 8 joueurs. Soirée : l'hôte choisit le nombre de jeux (10 par défaut, environ 25 à 30 min). Règles : 10 s, passées si tout le monde est prêt. Le mode « fête » est supprimé. Tournoi : 8 joueurs au plus.

## 7. Questions anciennes

99 à 104 : dépassées. Il n'y a plus qu'une garde, la glissade est gardée, il n'y a plus de bloc ni de feinte, et aucun replacement après une touche. Pour le recul du choc (101) : 150 px en glissade rapide vers l'arrière de chacun.

---

## Où chaque réponse est appliquée (dépôt, 20 décembre 2026)

Le texte des questions est dans le PDF du 19/12 (`target/questions-hugo/questions-hugo.pdf`, hors dépôt). Dans chaque fichier, la réponse est écrite sous la question, en « **Réponse de Hugo (20/12)** », et les règles du corps du fichier sont marquées « (Hugo, 20/12) ». Les réponses qui changent du code déjà écrit sont dans la spec 009. Les trous laissés par certaines réponses sont écrits comme questions ouvertes dans les specs 006, 007, 008 et 009.

| N° | Où |
| --- | --- |
| 1 à 21 | Last Stand : spec 006 (critères 2 à 19, convention des pas, cas limites, questions H1 à H14 et bloc 13 à 21), ADR 0015 (partie B, questions ouvertes), guide de style (coup chargé, bord qui disparaît, élimination) |
| 22, 24 | Spec 006 (H10, critères 25 et 40, tâche 25 à spécifier : bot, vote de pause, points du bot) ; ADR 0016 (questions 2 et 3, S8) ; spec 002 (stickman du déconnecté) ; ADR 0015 (déconnexion) |
| 23, 25 | Spec 006 (H13, critères 24 et 40) ; ADR 0016 (questions 1 et 4, seuils S2 à S5) |
| 26 | Spec 003 (question « avertissement de ping ») |
| 27 à 32 | ADR 0016 (questions 5 à 10, esquisse du plan B) ; spec 006 (H13, critère 40) |
| 33 | Spec 003 (question « déconnexion ») |
| 34 à 51 | Flow : spec 007 (critères 20 à 39, cas limites, questions H1 à H18) ; ADR 0017 (44 à 48, 51) ; guide de style (fantômes, 44 et 45 ; écart affiché 2 s, 43) |
| 52 | Spec 007 (hors périmètre, course à plusieurs, soirée) ; `docs/questions/2026-12-17-contradictions.md` (S1, S2) ; guide de style (fantômes) |
| 53 à 71 | Menus : spec 008 (critères, « Décisions de Hugo par écran », questions H1 à H19) ; ADR 0018 (55 à 57, 60 à 64, 66) ; guide de style (61 : sélection, contour cyan, fond en grille ; 62 : icônes Kenney ; 64 : transitions ; 67 : teinte du danger) |
| 72 | Spec 008 (H2) ; guide de style (écran titre, marques EUIPO, INPI, USPTO) |
| 73 | Spec 008 (critère 20) ; ADR 0018 |
| 74 à 78 | Spec 004 (questions pour Hugo) ; guide de style (duel au sabre) ; fiche du Sabre ; spec 009 (74 : poses à refaire ; 78 : accents) |
| 79 | Spec 005 (question 7) ; guide de style ; fiche du Sabre |
| 80, 81 | Spec 001 (réponses de Hugo) ; guide de style (dash, double saut, glissade au mur) ; spec 009 (80) |
| 82 à 87 | Spec 003 (questions et critères 6, 7, 8, 23, 26, convention) ; fiche du Sabre |
| 85, 88 à 92 | Spec 005 (questions 1 à 6, critères 4, 8, 12, 15, 16) ; fiche du Sabre (88 : `docs/fiche-sabre.md`, à relire par Hugo) ; guide de style ; spec 009 (89, 90) |
| 93 à 95 | Spec 001 (réponses de Hugo) ; contradictions J5 et J11 ; spec 009 (93, 94) |
| 96 | Spec 002 (questions pour Hugo) |
| 97 | Spec 001 ; contradictions J1 à J22 |
| 98 | Contradictions S4, S8 à S12 ; fiche du Sabre (murs à 30 s) ; spec 009 (murs du Sabre) |
| 99 à 103 | Spec 003 (questions « Garde », « Feinte », « Bloc », « Parade », « Après une touche ») ; 101 aussi dans la spec 009 (recul du choc en glissade) |
| 104 | Contradictions S5 ; spec 003 (critère 6) |

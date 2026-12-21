# Réponses de Hugo, 2e série (44 questions, 20 décembre 2026)

Réponses au PDF « Questions pour Hugo, deuxième série ». Hugo a validé dans le chat du projet. Règle de Hugo pour cette série : une question qu'il ne commente pas vaut accord avec la proposition. Ses corrections sont marquées **(Hugo)**.

## 1. Sword Art

1. Les murs avancent à vitesse constante pendant 10 s, jusqu'à une largeur d'arène de 400 px (l'écart de départ). Après une touche, ils restent où ils sont.
2. Le compte des 30 s repart à chaque touche. Les murs arrêtés repartent après 30 s sans nouvelle touche.
3. Un attaquant paré en l'air tombe tout droit, sans contrôle (A).
4. Recul du choc : 15 px par pas pendant 10 pas (1/6 de seconde), sans contrôle. Un mur arrête le recul.
5. Si parade et dash sont pressés au même instant, la parade part.
6. On garde le déplacement libre pendant sa propre attaque.
7. On est immobile pendant une parade ratée, comme à Last Stand (A).
8. Arène de 1 280 × 600 px, départ à 400 px, face à face (A).
9. Le joueur invincible passe en semi-transparence 10 fois par seconde, sans couleur.

## 2. Mouvement de base

10. Règle retenue : toute glissade est vraie, sauf celle qui part d'un Bas tenu sans interruption depuis l'atterrissage (A).

## 3. Apparence

11. Les poses garde, coup et plongeant refaites : ça va.
12. La lame du plongeant fait 58 px (B). C'est la seule exception aux 48 px.
13. Les trois accents restent tels quels. La poussée reste discrète.
14. Les retouches (trait du dash, boule du double saut, glissade au mur) : ça va.
15. Couleur des fantômes : son record et celui d'un pote prennent la couleur du joueur, en transparence. Le record du monde est gris neutre, avec une petite couronne au-dessus de la tête. On n'utilise plus ni blanc ni doré.
16. En Flow à plusieurs, les autres joueurs sont à 60 % d'opacité.
17. Le contour « c'est toi » est blanc (B).

## 4. Last Stand

18. **Mort subite (Hugo)** : à 70 s, s'il reste plusieurs survivants, les coups deviennent plus forts et repoussent plus loin, jusqu'à ce qu'il n'en reste qu'un. Valeurs : projection ×1,5 à 70 s, puis +0,25 toutes les 5 s. Une annonce « MORT SUBITE » s'affiche et la musique monte. Pas de première place partagée.
19. a) On coupe la plateforme en N + 1 parts égales. b) Un joueur placé au centre regarde d'un côté tiré au sort.
20. a) Les stickmen font 110 px à l'écran (marge d'environ 10 % de chaque côté). b) Le bas éliminatoire descend avec le cadre.
21. Le coup haut touche jusqu'à 48 px au-dessus de la tête, et le coup bas jusqu'à 48 px sous les pieds.
22. Pendant les 0,3 s sans contrôle, le joueur ne peut rien faire : ni double saut, ni coup, ni parade.
23. L'attaquant paré va au bout de sa récupération (A).
24. a) On compte la dernière sortie de la plateforme. b) Une « poussée » est un coup qui a fait tomber quelqu'un (celui qui rapporte le bonus).
25. Le délai de grâce reste à 5 pas (A).
26. S'il reste moins de 2 humains, la manche s'arrête et le dernier humain gagne. Les autres sont classés dans l'ordre de sortie (B).

## 5. Flow

27. Sans record perso, on montre le meilleur temps des potes, et aucun fantôme s'il n'y en a pas.
28. L'ancien temps est gardé sans être montré tant que le Profil n'existe pas (A).
29. a) Après un Recommencer volontaire, on peut rejouer 0,3 s plus tard. b) Pendant le premier compte à rebours, Recommencer ne fait rien.
30. L'arrivée compte à reculons, par le haut et en plein dash.
31. Les temps de médaille sont arrondis au centième, vers le haut.
32. **Pas de fantôme « créateur » (Hugo).** Le temps du créateur reste la meilleure course de Hugo ou de Tom.

## 6. Menus et options

33. La « config low » entre dans les options : dans Image, une partie « Lisibilité » (épaisseur des traits, fond clair ou sombre) ; dans Son, des sons d'alerte renforcés.
34. Les modes sont protanopie, deutéranopie et tritanopie. Chacun change la palette des joueurs et la teinte du danger. Les formes de tête restent en plus.
35. Flick (stand de tir), OneTap (FPS à l'arme) et Arcane (FPS à la magie) sont les trois jeux où l'on vise à la souris. Une seule sensibilité pour les trois, avec un convertisseur depuis la sensibilité CS ou Valorant.
36. Si Steam est dans une autre langue, le jeu se met en anglais (A).
37. Après une partie à plusieurs hors soirée, la revanche est proposée et se fait si la majorité accepte. Ceux qui refusent retournent au menu.
38. « Quitter » dans le menu Échap veut dire quitter la partie (A).
39. Pendant le menu Échap en ligne, le stickman ne reçoit plus de commandes, mais sa chute continue (A).
40. La marque « PROVISOIRE » reste jusqu'à ce que Hugo valide le texte (A).
41. **Budget (Hugo) : 30 € au plus pour les sons et la musique, mais pour l'instant on reste sur des ressources gratuites.**
42. Le fondu au noir dure 0,3 s.

## 7. Relecture

43. Tom exporte la fiche du Sabre et le guide de style en PDF. Claude les résume à Hugo en un paquet, et Hugo corrige.
44. Hugo relit seulement ce qui touche aux règles des jeux, pas le code. Tom fournit les descriptions des PR 115 à 119, Claude en fait un résumé en français, et Hugo valide. Pour la centaine de PR déjà fusionnées, on ne regarde que celles qui changent des règles.

---

## Où chaque réponse est appliquée (dépôt, 20 décembre 2026)

Dans chaque fichier, les règles du corps sont marquées « (Hugo, 20/12, série 2, n° N) » et, sous les questions, la réponse est écrite en « **Réponse de Hugo (20/12, série 2, n° N)** » ou « 2e série ». Ce qui change du code déjà écrit est dans la spec 009. Les trous laissés par certaines réponses sont des questions ouvertes dans les specs 006, 007, 008 et 009.

| N° | Où |
| --- | --- |
| 1, 2 | Spec 009 (tableau, critère 5, tâche 2 débloquée, questions pour Hugo 1 et 2) ; fiche du Sabre (« Le duel ») |
| 3 | Spec 009 (critère 1, choix provisoire confirmé, question 3) ; fiche du Sabre (parade) |
| 4 | Spec 009 (critère 4, choix provisoire confirmé, question 4) ; fiche du Sabre (« Choc ») |
| 5 | Spec 005 (critère 13, question 8) ; fiche du Sabre (parade) |
| 6 | Spec 003 (critère 12 et réponses) ; fiche du Sabre (attaque) |
| 7 | Spec 003 (critère 22 réécrit et réponses) ; spec 005 (critère 7) ; spec 009 (tableau des changements, critère 11, tâche 6, question 6) ; fiche du Sabre (parade ratée) ; guide de style (duel au sabre) |
| 8 | Spec 003 (critères 2 et 5 et réponses) ; fiche du Sabre (« Le duel ») |
| 9 | Spec 005 (critère 17, question 9) ; spec 009 (tableau, critère 12, tâche 7, question 7) ; fiche du Sabre (touche) ; guide de style (invincible) |
| 10 | Spec 001 (critère 20, cas limite du saut de glissade, réponses de Hugo) ; spec 009 (choix provisoire confirmé, question 4) |
| 11, 13, 14 | Fiche du Sabre (apparence) ; guide de style (duel au sabre, mouvement) ; spec 004 (note sous la réponse 74 pour n° 11 et 12, note sous la réponse 78 pour n° 13 et 14) ; spec 009 (tâches 4 et 5, validées) |
| 12 | Fiche du Sabre (apparence) ; guide de style (attaque plongeante) ; spec 004 ; spec 009 (tableau, critère 13, tâche 7) |
| 15 | Spec 007 (critère 31, question 12, trou 1) ; ADR 0017 (décisions de Hugo, couleurs) ; guide de style (fantômes et replays : doré contre jaune réglé) |
| 16 | Spec 007 (critère 31, trou 6, hors périmètre Flow à plusieurs) ; guide de style (fantômes et replays) |
| 17 | Spec 008 (critère 15, décisions de Hugo, trou 7) ; ADR 0018 (apparence) ; guide de style (règles communes de l'interface) |
| 18 | Spec 006 (critères 7 et 9, cas limite « 70 s », convention des pas, critère 35 HUD, tests, tâche 11, point ouvert 1) ; ADR 0015 (tableau « Fin du temps », points ouverts) ; guide de style (coups, touches et morts ; HUD de Last Stand) |
| 19 | Spec 006 (critère 2, point ouvert 2) ; ADR 0015 (départs) |
| 20 | Spec 006 (critères 4 et 8, point ouvert 3) ; ADR 0015 (tâche 11) ; guide de style (le stickman : 110 px) |
| 21 | Spec 006 (critère 11, point ouvert 4) ; ADR 0015 (coup : portée) |
| 22 | Spec 006 (critère 12, convention des pas, point ouvert 5) ; ADR 0015 (projection) |
| 23 | Spec 006 (critère 16, point ouvert 6) ; ADR 0015 (parade réussie) |
| 24 | Spec 006 (critère 9, point ouvert 7) ; ADR 0015 (égalité) |
| 25 | Spec 006 (cas limites, point ouvert 8) ; ADR 0015 (coyote) |
| 26 | Spec 006 (critère 25, tâche 25, point ouvert 9) ; ADR 0016 (question 3) ; ADR 0015 (points ouverts) |
| 27 | Spec 007 (critère 31, trou 1) ; ADR 0017 (un seul fantôme) ; guide de style (fantômes) |
| 28 | Spec 007 (critère 30, trou 2) |
| 29 | Spec 007 (critère 24, cas limites, trou 3) |
| 30 | Spec 007 (critère 22, cas limites, trou 4) |
| 31 | Spec 007 (critère 33, trou 5) |
| 32 | Spec 007 (critères 31 et 33, trou 7) ; ADR 0017 ; guide de style (fantômes) |
| 33 | Spec 008 (tableau du GDD, décisions de Hugo, trou 1, réponse 15) ; ADR 0018 (décisions de Hugo, « config low ») ; guide de style (écrans sans maquette) |
| 34 | Spec 008 (décisions de Hugo, trou 2) ; guide de style (couleurs des joueurs, couleurs réservées) |
| 35 | Spec 008 (décisions de Hugo, trou 3) ; guide de style (écrans sans maquette) |
| 36 | Spec 008 (décisions de Hugo, trou 4) ; ADR 0018 (langue) ; guide de style (règles communes de l'interface) |
| 37 | Spec 008 (décisions de Hugo, trou 5, réponse 58) ; ADR 0018 (menu de partie) |
| 38 | Spec 008 (critère 29, décisions de Hugo, trou 6) ; ADR 0018 (menu de partie) |
| 39 | Spec 008 (critère 12, tableau « Aujourd'hui », question 5, trou) ; ADR 0018 (entrée vide) |
| 40 | Spec 008 (critère 20, décisions de Hugo, trou 8) ; ADR 0018 (marque « provisoire ») ; guide de style |
| 41 | Spec 008 (tableau 45, décisions de Hugo, trou 9) ; ADR 0018 (sons) ; `docs/decisions-jour.md` |
| 42 | Spec 008 (tableau 45, décisions de Hugo, trou 10) ; ADR 0018 (transitions) ; guide de style (règles communes) |
| 43, 44 | `docs/a-relire-hugo.md` (section « Comment Hugo relit ») ; `docs/decisions-jour.md` (entrée du 20/12, 2e série) |

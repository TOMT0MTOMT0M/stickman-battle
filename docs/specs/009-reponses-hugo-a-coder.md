# 009 — Réponses de Hugo du 20 décembre : ce qui change dans le code déjà écrit

> **Statut** : écrite le 20 décembre 2026 à partir des réponses de Hugo (`docs/questions/2026-12-20-reponses-hugo.md`). **Validée par Tom le 20 décembre 2026** (« code-la »). Les tâches 1, 3, 4 et 5 sont parties avec des choix provisoires (P), que Hugo a confirmés le 20 décembre (2e série, `docs/questions/2026-12-20-reponses-hugo-serie2.md`, n° 1 à 4, 10 à 14). **La tâche 2 (murs) n'est plus bloquée** : les réponses 1 et 2 de la 2e série donnent les règles chiffrées. Les lignes, critères et tâches marqués « série 2 » (parade ratée immobile, semi-transparence, lame du plongeant à 58 px) viennent de cette 2e série ; le statut reste « validé par Tom ».

## But

Mettre le Sabre, le kit de mouvement et leur affichage en accord avec les réponses de Hugo qui **changent une règle déjà codée**. Les réponses sur Last Stand, les parties à 8, Flow et les menus vont dans les specs 006, 007 et 008, qui n'ont pas encore leur code : elles ne sont pas reprises ici. Sources : `docs/fiche-sabre.md`, specs 001, 003, 004 et 005, `docs/guide-de-style.md`.

## Ce qui change

| Réponse | Règle aujourd'hui dans le jeu | Règle décidée par Hugo | Où |
| --- | --- | --- | --- |
| 89 | L'attaquant paré, étourdi 30 pas, peut se déplacer et sauter | Il est figé sur place pendant 30 pas : le contre est garanti | `sb_sim`, `games/sabre.rs` |
| 90 | Le joueur invincible (30 pas après une touche) garde son invincibilité en attaquant | Il peut bouger et parer ; **attaquer met fin à son invincibilité**. L'arrêt sur image de 4 pas reste | `sb_sim`, `games/sabre.rs` |
| 101, 86 | Au choc, chacun recule de 150 px d'un coup (`CLASH_PUSH`) | Recul de 150 px en glissade rapide vers l'arrière de chacun | `sb_sim`, `games/sabre.rs` |
| 98, série 2 n° 1 et 2 | Aucun mur mobile au Sabre | Après 30 s sans touche, les murs avancent à vitesse constante pendant 10 s, jusqu'à une largeur d'arène de 400 px ; après une touche ils restent où ils sont et repartent après 10 s sans nouvelle touche (les 30 s ne valent que pour le premier départ, Hugo, 21/12, question 8) ; la manche s'arrête à 45 s au plus | `sb_sim` (arène du Sabre), `godot/` |
| 93 | En tenant Bas, chaque saut d'un bunnyhop part en saut de glissade (+15 %) ; un saut dans les 0,5 s après une glissade part aussi à +15 % | Le +15 % ne vaut que pour le premier saut qui suit une vraie glissade ; les sauts suivants reprennent le +8 % du bunnyhop | `sb_sim`, `movement.rs` |
| 94 | Pendant une accroche au plafond, chaque contact avec un mur recharge la seconde d'accroche (accroche sans fin dans un coin) | Toucher un mur ne recharge plus l'accroche pendant qu'on est accroché | `sb_sim`, `movement.rs` |
| 74 | Poses « coup » et « plongeant » de la planche | Refaire « coup » (bras bizarres et trop hauts) et « plongeant » (la lame traverse le corps) | `sb_godot`, `sabre_display.rs` |
| 78 | Accents d'animation laissés de côté | Garder la poussée avant le saut, la fente pendant l'attaque, le choc au désarmement | `sb_godot`, module `anim_kit` |
| 80 | Trait de recharge cyan peu visible sur sol clair ; boule du double saut peu visible au premier instant ; glissade au mur qui peut se lire « grimper » | Contour sombre pour le trait de recharge ; boule du double saut plus visible ; glissade au mur avec la main plaquée et de la poussière | `sb_godot`, `godot/` |
| Série 2, n° 7 | Pendant une parade ratée (18 pas), le déplacement est libre (spec 003, critère 22) | **Immobile**, comme à Last Stand : ni déplacement, ni saut, ni dash, ni attaque, ni parade pendant les 18 pas | `sb_sim`, `games/sabre.rs` |
| Série 2, n° 9 | Clignotement d'invincibilité, 3 pas atténué puis 3 pas plein (P) | Semi-transparence 10 fois par seconde, sans couleur : c'est déjà la cadence du code (6 pas par cycle) ; reste à confirmer l'opacité du pas atténué (35 %, P) | `sb_godot`, `sabre_display.rs` |
| Série 2, n° 12 | Lame de 48 px dans toutes les poses | Lame de 58 px pour le coup plongeant seulement, seule exception aux 48 px (la PR 118, branche `feat/009-poses-sabre-accents`, avait supprimé `PLUNGE_BLADE_LENGTH` pour tout mettre à 48 : à remettre à 58 sur cette branche ; les autres poses restent à 48) | `sb_godot`, `sabre_display.rs` |

Réponses déjà conformes au jeu, sans code : 79, 81 à 85, 87, 91, 92, 95, 96 (jusqu'aux menus), 97, et les réponses 75 à 77. De la 2e série : n° 3 (étourdi en l'air tombe tout droit), n° 4 (recul du choc de 15 px par pas pendant 10 pas, arrêté par un mur), n° 5 (la parade part si parade et dash sont pressés ensemble), n° 6 (déplacement libre pendant sa propre attaque), n° 8 (arène et départs), n° 10 (vraie glissade), n° 11, 13 et 14 (poses refaites, accents et retouches validés : tâches 4 et 5 ci-dessous, sans nouveau code).

## Critères de réussite

1. Un attaquant paré ne change ni de position ni de vitesse horizontale pendant ses 30 pas d'étourdissement ; il ne peut ni sauter, ni attaquer, ni parer, ni dasher. S'il était en l'air, il tombe tout droit (la gravité continue) et ne contrôle rien (Hugo, 20/12, série 2, n° 3 : confirmé).
2. Le contre est garanti : une attaque du défenseur pressée au pas qui suit la parade, à portée, touche avant la fin de l'étourdissement, même si l'attaquant tient une direction ou Saut.
3. Un joueur invincible qui lance une attaque perd le reste de son invincibilité au pas où l'attaque part. Il peut se déplacer et parer sans la perdre.
4. Au choc, chaque joueur recule de 150 px au total, en glissade rapide vers l'arrière (dans le sens opposé à son regard) : 15 px par pas pendant 10 pas (1/6 de seconde), sans contrôle ; un mur arrête le recul (Hugo, 20/12, série 2, n° 4 : confirmé, ce n'est plus un choix provisoire).
5. Au Sabre, après 30 s de combat sans touche, les murs avancent vers le centre à vitesse constante pendant 10 s, jusqu'à une largeur d'arène de 400 px (l'écart de départ des joueurs) ; après une touche ils restent où ils sont, sans reculer ; le compte repart à 0 à chaque touche, et les murs repartent après **10 s (600 pas de combat) sans nouvelle touche** (Hugo, 21/12, question 8, qui remplace les 30 s de la reprise) ; les 30 s (1 800 pas) ne valent que pour le premier départ des murs dans la manche, tant qu'aucune touche n'a eu lieu ; la manche ne dépasse jamais 45 s (Hugo, 20/12, série 2, n° 1 et 2). Les 400 px se mesurent entre les faces des murs (Hugo, 21/12, question 5). Les murs avancent donc de 440 px chacun en 10 s si les deux bougent ; vitesse en sous-pixels entiers à fixer par `sim-dev` (pas d'arrondi qui fasse dépasser 400 px).
   **Codé (tâche 2)**, avec trois choix provisoires (P) : les deux murs avancent symétriquement vers le centre (P, question 5 bis), 440 px chacun en 600 pas ; 400 px entre leurs faces intérieures (P, question 5) ; un mur qui rejoint un joueur le pousse vers le centre, comme un mur de l'arène (P, question 5 bis). Les 30 s du premier départ et les 10 s de la reprise sont des pas de combat (le compte s'arrête avec le chrono pendant l'arrêt sur image et le calme de 24 pas) ; seule une touche remet le compte à 0, et le seuil passe alors de 1 800 à 600 pas pour le reste de la manche (même si les murs n'ont pas encore bougé) ; une nouvelle manche remet les murs à leur place de départ. Place calculée à partir du nombre de pas d'avance (440 px × n / 600, arrondi vers le bas en unités) : pas de dérive, chaque mur avance de 187 ou 188 unités par pas, et exactement 400 px de large au 600e pas. Sans touche depuis le pas 25 : murs en mouvement aux pas 1 825 à 2 424. « 45 s au plus » : c'est le chrono existant (2 700 pas de combat), qui finit la manche quand un joueur mène ; à égalité, la mort subite de la spec 003 (critère 26) prolonge la manche au-delà de 45 s, comme avant les murs : écart avec la lettre de ce critère, non tranché (question 8 ci-dessous). Les murs passent dans la vue `WallsView` (faces du pas précédent et du pas, pour l'interpolation), et `sb_godot` dessine les solides du moment, relus par Godot à chaque image. `SIM_VERSION` 7 ; la règle de reprise à 600 pas (Hugo, 21/12, question 8) la monte à 8.
   **Attention : à 400 px de large, les murs tombent pile sur les places de départ** (x = 456 et 856, spec 003, critère 5, à 440 px des faces intérieures des murs de départ) : chaque boîte de 28 px recouvre alors un mur, jusqu'à la fin de la manche. Il faut dire ce qui arrive à un joueur ainsi recouvert (question 5 pour Hugo). **Godot ne peut plus lire les murs une fois au lancement** : ils bougent, donc la vue du jeu les donne à chaque pas, comme `PlatformView` au Last Stand (spec 003, critère 2, renvoie ici).
6. Bunnyhop : seul le premier saut après une vraie glissade donne +15 % ; tenir Bas pendant un bunnyhop ne donne plus +15 % à chaque saut. Le plafond de 864 px/s ne change pas. « Vraie glissade » : toute glissade, sauf celle qui part d'un Bas tenu sans interruption depuis l'atterrissage (Hugo, 20/12, série 2, n° 10).
7. Accroche au plafond : pendant l'accroche, un contact avec un mur ne recharge pas `hang_left`. La recharge au sol et contre un mur hors accroche ne change pas (J5).
8. Les poses « coup » et « plongeant » sont redessinées et relues sur captures par Hugo ; la lame ne traverse plus le corps ; corps dans la boîte, bras libres à 6 px au plus.
9. Les trois accents sont visibles en jeu sous les trois kits, sans changer l'état du jeu.
10. Le trait de recharge a un contour sombre lisible sur le sol clair ; la boule du double saut se voit dès son premier pas ; la glissade au mur montre la main plaquée et de la poussière (3 bouffées grises en aplat au plus, comme le dash : réponse S7).
11. Parade ratée (série 2, n° 7) : pendant ses 18 pas, le joueur ne change ni de position ni de vitesse horizontale de lui-même, et ne peut ni sauter, ni dasher, ni attaquer, ni parer ; en l'air, il tombe tout droit sans contrôle. Au pas qui suit les 18 pas, il redevient neutre. Un test dans `sb_sim` ; la pose de parade ratée et le texte de la fiche restent ceux de la fiche du Sabre. **Codé (tâche 6)** : au premier des 18 pas, avant le kit, vitesse horizontale à 0, dash arrêté net sans temps mort, saut gardé en mémoire et saut mural perdus ; puis entrée vide pour le kit pendant les 18 pas ; la fenêtre de parade garde le déplacement libre ; `SIM_VERSION` 6.
12. Invincibilité visible (série 2, n° 9) : le joueur invincible passe en semi-transparence 10 fois par seconde (cycle de 6 pas), sans couleur. Déjà codé ; garder le test de la cadence et le lien avec l'opacité (35 %, P).
13. Lame (série 2, n° 12) : 58 px pour le coup plongeant, 48 px pour toutes les autres poses ; test sur `BLADE_LENGTH` et `PLUNGE_BLADE_LENGTH`, sans changement d'état du jeu.
14. Les critères 1 à 7 et 11 changent les sommes du Sabre ou du bac à sable : `SIM_VERSION` monte, les fichiers figés sont réenregistrés selon la procédure de l'ADR 0002, et le test de synchronisation GGRS passe avec les nouvelles règles.

## Tests attendus

- `cargo test -p sb_sim` : un test par critère 1 à 7, dont le contre garanti, l'invincibilité perdue en attaquant, le recul de choc contre un mur, les murs à 30 s et la fin à 45 s, le bunnyhop en tenant Bas, l'accroche dans un coin, la parade ratée immobile (critère 11).
- Murs (critère 5), un test par règle : premier départ à 1 800 pas ; les murs restent en place après une touche ; ils repartent après 600 pas sans nouvelle touche, depuis la place atteinte ; une touche pendant la reprise les arrête de nouveau ; touche à 900 pas : murs en route à 1 500 pas ; mort subite : reprise à 600 pas ; ils s'arrêtent à 400 px de large ; la manche s'arrête à 45 s.
- `cargo test -p sb_net -p sb_replay` (debug et release) : synchronisation et replays figés régénérés.
- `cargo test -p sb_godot` et captures pour les critères 8 à 10.

## Découpage proposé

| # | Tâche | Agent | Vérification |
| --- | --- | --- | --- |
| 1 | Étourdi figé, invincibilité perdue en attaquant, recul de choc en glissade (codé) | `sim-dev` | critères 1 à 4, 14 |
| 2 | Murs du Sabre après 30 s (débloquée par la série 2, n° 1 et 2) ; les murs passent dans la vue du jeu, lue à chaque pas par Godot (codé) | `sim-dev`, puis `godot-dev` | critères 5, 14 |
| 3 | Bunnyhop et accroche au plafond (codé) | `sim-dev` | critères 6, 7, 14 |
| 4 | Poses « coup » et « plongeant », accents | `godot-dev` | critères 8, 9 |
| 5 | Trait de recharge, boule du double saut, glissade au mur | `godot-dev` | critère 10 |
| 6 | Parade ratée immobile (série 2, n° 7) (codé) | `sim-dev` | critères 11, 14 |
| 7 | Semi-transparence 10 fois par seconde (déjà en place : vérifier et tester) et lame du plongeant remise à 58 px sur la branche de la PR 118 (série 2, n° 9 et 12) | `godot-dev` | critères 12, 13 |

Les tâches 4 et 5 (poses refaites, accents, retouches) sont validées par Hugo (série 2, n° 11, 13, 14) ; elles sont sur la branche `feat/009-poses-sabre-accents`. Les tâches 1 à 3 et 6 touchent aux règles : relecture par Hugo (de retour le 21 décembre).

## Choix provisoires pour coder (P), confirmés par Hugo (2e série, 20 décembre)

- Question 3 (confirmé, série 2 n° 3) : l'étourdi en l'air n'est pas suspendu : sa vitesse horizontale passe à 0 et il tombe sans aucun contrôle.
- Question 4 (confirmé, série 2 n° 10) : une « vraie glissade » est une glissade au sol déclenchée en courant (Bas pendant la course), pas l'état de glissade repris à l'atterrissage d'un bunnyhop en tenant Bas. Seul le premier saut qui en sort donne +15 %. Codé (tâche 3) ainsi : toute glissade est vraie, sauf si elle part d'un Bas tenu sans interruption depuis le pas de l'atterrissage (ou avant) ; Bas pressé après l'atterrissage, même dans la fenêtre de bunnyhop, donne une vraie glissade.
- Critère 4 (confirmé, série 2 n° 4) : glissade du choc de 15 px par pas pendant 10 pas, sans contrôle, arrêtée par un mur.
- Reste provisoire (P) : l'opacité de 35 % du pas atténué de l'invincibilité (critère 12).
- Question 6 (P, tâche 6) : en parade ratée en l'air, le joueur tombe tout droit sans contrôle, comme l'étourdi (vitesse horizontale à 0, gravité qui continue).
- Questions 5 et 5 bis (P, tâche 2) : 400 px entre les faces des murs ; les deux murs avancent du même écart (440 px chacun) ; un mur qui rejoint un joueur le pousse vers le centre. Joueur « coincé » : il ne peut pas l'être entre deux murs (400 px restent toujours, pour une boîte de 28 px) ; contre un mur qui avance, il est poussé avec lui, garde tout son contrôle (il peut s'éloigner, sauter, faire un saut mural sur le mur) ; resté sur sa place de départ, il finit les pieds à 14 px de la face du mur. Le mur ne change pas d'aspect pendant qu'il avance (pas de rouge-orangé : il ne tue pas).
- Question pour Tom 2 : une montée de `SIM_VERSION` par PR (tâches 1 et 3), pour que chaque PR soit complète seule.

## Questions pour Hugo

Les quatre questions du 20 décembre ont reçu leur réponse dans la 2e série :

1. **Murs du Sabre** : vitesse, distance, recul après une touche ?
   **Réponse de Hugo (20/12, série 2, n° 1)** : vitesse constante pendant 10 s, jusqu'à une largeur d'arène de 400 px ; après une touche, les murs restent où ils sont.
2. **« 30 s sans touche »** : le compte repart-il à chaque touche ?
   **Réponse de Hugo (20/12, série 2, n° 2)** : oui, il repart à chaque touche ; les murs arrêtés repartent après 30 s sans nouvelle touche. **Remplacé (Hugo, 21/12, question 8)** : après une touche, ils repartent après 10 s (600 pas de combat) sans nouvelle touche ; les 30 s ne valent que pour le premier départ.
3. **Étourdi en l'air** : suspendu, ou il tombe sans contrôle ?
   **Réponse de Hugo (20/12, série 2, n° 3)** : il tombe tout droit, sans contrôle.
4. **« Vraie glissade »** (réponse 93) et recul du choc :
   **Réponse de Hugo (20/12, série 2, n° 4 et 10)** : recul du choc de 15 px par pas pendant 10 pas, arrêté par un mur ; toute glissade est vraie sauf celle qui part d'un Bas tenu sans interruption depuis l'atterrissage.

Points ouverts après la 2e série (aucun ne bloque le code, chacun sera codé au plus simple et marqué (P)) :

5. **Murs à 400 px : entre les murs ou entre les joueurs ?** 400 px entre les murs les fait tomber sur les places de départ (x = 456 et 856) : les boîtes recouvrent les murs. Veux-tu 400 px entre les murs, ou 400 px entre les joueurs, ce qui fait environ 428 px entre les murs (400 px + une boîte de 28 px) ? Sans réponse, la règle de Hugo (400 px de largeur d'arène) est codée telle quelle (P).
   **Réponse de Hugo (21/12)** : les 400 px se mesurent entre les faces des murs. C'est ce qui est codé (`WALLS_MIN_WIDTH`) : rien ne change.
5 bis. **Murs, détails** : les deux murs avancent-ils du même écart (440 px chacun, symétrique) ? Que devient un joueur que le mur rejoint (il est poussé, ou le mur s'arrête contre lui) ? Le mur change-t-il d'aspect pendant qu'il avance (le rouge-orangé est réservé au danger : il ne tue pas) ?
6. **Parade ratée immobile** : au sens de Last Stand, le joueur ne reçoit aucune commande ; en l'air, tombe-t-il tout droit comme l'étourdi (choix provisoire, critère 11) ?
7. **Opacité du pas atténué** de l'invincibilité : 35 % dans le code (P). Quelle valeur ?
8. **« 45 s au plus » et la mort subite** (tâche 2) : le chrono finit la manche à 45 s quand un joueur mène. À égalité, la mort subite (spec 003, critère 26) continue sans chrono jusqu'à la prochaine touche : la manche peut alors dépasser 45 s (les murs, à 400 px, y restent ; arrêtés par une touche avant la mort subite, ils y repartent après 10 s sans touche). Autre effet du chrono avec une reprise à 30 s : une touche faite après 900 pas de combat (15 s) empêchait en pratique les murs de bouger jusqu'à la fin du chrono, puisque 900 + 1 800 > 2 700. Avec la reprise à 600 pas, ce cas n'existe plus. Faut-il une vraie limite à 45 s, et que se passe-t-il alors à égalité ? Sans réponse, la mort subite reste telle quelle.
   **Réponse de Hugo (21/12)** : après une touche, les murs s'arrêtent et repartent après 10 s (600 pas de combat) sans touche, et non plus 30 s ; les 30 s ne valent que pour le premier départ des murs dans la manche. Le cas d'une touche à 15 s qui bloquait les murs jusqu'à la fin de la manche est corrigé : touche à 900 pas, murs en route à 1 500 pas. En mort subite, les murs repartent aussi après 600 pas sans touche. La mort subite elle-même reste telle quelle.

## Questions pour Tom

1. Les accents (réponse 78) demandent-ils l'historique des vues dans le pont (première question pour Tom de la spec 004) ? Si oui, c'est un ADR avant la tâche 4.
2. Une seule montée de `SIM_VERSION` pour les tâches 1 et 3, ou une par PR ?

# 009 — Réponses de Hugo du 20 décembre : ce qui change dans le code déjà écrit

> **Statut** : écrite le 20 décembre 2026 à partir des réponses de Hugo (`docs/questions/2026-12-20-reponses-hugo.md`). **Validée par Tom le 20 décembre 2026** (« code-la »). Les tâches 1, 3, 4 et 5 partent avec les choix provisoires (P) ci-dessous ; la tâche 2 (murs) attend les réponses de Hugo aux questions 1 et 2.

## But

Mettre le Sabre, le kit de mouvement et leur affichage en accord avec les réponses de Hugo qui **changent une règle déjà codée**. Les réponses sur Last Stand, les parties à 8, Flow et les menus vont dans les specs 006, 007 et 008, qui n'ont pas encore leur code : elles ne sont pas reprises ici. Sources : `docs/fiche-sabre.md`, specs 001, 003, 004 et 005, `docs/guide-de-style.md`.

## Ce qui change

| Réponse | Règle aujourd'hui dans le jeu | Règle décidée par Hugo | Où |
| --- | --- | --- | --- |
| 89 | L'attaquant paré, étourdi 30 pas, peut se déplacer et sauter | Il est figé sur place pendant 30 pas : le contre est garanti | `sb_sim`, `games/sabre.rs` |
| 90 | Le joueur invincible (30 pas après une touche) garde son invincibilité en attaquant | Il peut bouger et parer ; **attaquer met fin à son invincibilité**. L'arrêt sur image de 4 pas reste | `sb_sim`, `games/sabre.rs` |
| 101, 86 | Au choc, chacun recule de 150 px d'un coup (`CLASH_PUSH`) | Recul de 150 px en glissade rapide vers l'arrière de chacun | `sb_sim`, `games/sabre.rs` |
| 98 | Aucun mur mobile au Sabre | Après 30 s sans touche, les murs se rapprochent ; la manche s'arrête à 45 s au plus | `sb_sim` (arène du Sabre), `godot/` |
| 93 | En tenant Bas, chaque saut d'un bunnyhop part en saut de glissade (+15 %) ; un saut dans les 0,5 s après une glissade part aussi à +15 % | Le +15 % ne vaut que pour le premier saut qui suit une vraie glissade ; les sauts suivants reprennent le +8 % du bunnyhop | `sb_sim`, `movement.rs` |
| 94 | Pendant une accroche au plafond, chaque contact avec un mur recharge la seconde d'accroche (accroche sans fin dans un coin) | Toucher un mur ne recharge plus l'accroche pendant qu'on est accroché | `sb_sim`, `movement.rs` |
| 74 | Poses « coup » et « plongeant » de la planche | Refaire « coup » (bras bizarres et trop hauts) et « plongeant » (la lame traverse le corps) | `sb_godot`, `sabre_display.rs` |
| 78 | Accents d'animation laissés de côté | Garder la poussée avant le saut, la fente pendant l'attaque, le choc au désarmement | `sb_godot`, module `anim_kit` |
| 80 | Trait de recharge cyan peu visible sur sol clair ; boule du double saut peu visible au premier instant ; glissade au mur qui peut se lire « grimper » | Contour sombre pour le trait de recharge ; boule du double saut plus visible ; glissade au mur avec la main plaquée et de la poussière | `sb_godot`, `godot/` |

Réponses déjà conformes au jeu, sans code : 79, 81 à 85, 87, 91, 92, 95, 96 (jusqu'aux menus), 97, et les réponses 75 à 77.

## Critères de réussite

1. Un attaquant paré ne change ni de position ni de vitesse horizontale pendant ses 30 pas d'étourdissement ; il ne peut ni sauter, ni attaquer, ni parer, ni dasher. S'il était en l'air, il tombe (la gravité continue) mais ne contrôle rien (à confirmer par Hugo : « figé » en l'air).
2. Le contre est garanti : une attaque du défenseur pressée au pas qui suit la parade, à portée, touche avant la fin de l'étourdissement, même si l'attaquant tient une direction ou Saut.
3. Un joueur invincible qui lance une attaque perd le reste de son invincibilité au pas où l'attaque part. Il peut se déplacer et parer sans la perdre.
4. Au choc, chaque joueur recule de 150 px au total, en glissade rapide vers l'arrière (dans le sens opposé à son regard), sur plusieurs pas ; la glissade s'arrête contre un mur. Vitesse et durée : à proposer (P) et à juger à la main.
5. Au Sabre, après 30 s de combat sans touche, les murs avancent vers le centre ; la manche ne dépasse jamais 45 s. Vitesse des murs, distance minimale et remise à zéro après une touche : non fixées par Hugo, questions ci-dessous.
6. Bunnyhop : seul le premier saut après une vraie glissade donne +15 % ; tenir Bas pendant un bunnyhop ne donne plus +15 % à chaque saut. Le plafond de 864 px/s ne change pas. « Vraie glissade » : à définir (question pour Hugo).
7. Accroche au plafond : pendant l'accroche, un contact avec un mur ne recharge pas `hang_left`. La recharge au sol et contre un mur hors accroche ne change pas (J5).
8. Les poses « coup » et « plongeant » sont redessinées et relues sur captures par Hugo ; la lame ne traverse plus le corps ; corps dans la boîte, bras libres à 6 px au plus.
9. Les trois accents sont visibles en jeu sous les trois kits, sans changer l'état du jeu.
10. Le trait de recharge a un contour sombre lisible sur le sol clair ; la boule du double saut se voit dès son premier pas ; la glissade au mur montre la main plaquée et de la poussière (3 bouffées grises en aplat au plus, comme le dash : réponse S7).
11. Les critères 1 à 7 changent les sommes du Sabre ou du bac à sable : `SIM_VERSION` monte, les fichiers figés sont réenregistrés selon la procédure de l'ADR 0002, et le test de synchronisation GGRS passe avec les nouvelles règles.

## Tests attendus

- `cargo test -p sb_sim` : un test par critère 1 à 7, dont le contre garanti, l'invincibilité perdue en attaquant, le recul de choc contre un mur, les murs à 30 s et la fin à 45 s, le bunnyhop en tenant Bas, l'accroche dans un coin.
- `cargo test -p sb_net -p sb_replay` (debug et release) : synchronisation et replays figés régénérés.
- `cargo test -p sb_godot` et captures pour les critères 8 à 10.

## Découpage proposé

| # | Tâche | Agent | Vérification |
| --- | --- | --- | --- |
| 1 | Étourdi figé, invincibilité perdue en attaquant, recul de choc en glissade | `sim-dev` | critères 1 à 4, 11 |
| 2 | Murs du Sabre après 30 s (après réponse de Hugo aux questions 1 à 3) | `sim-dev`, puis `godot-dev` | critère 5 |
| 3 | Bunnyhop et accroche au plafond | `sim-dev` | critères 6, 7, 11 |
| 4 | Poses « coup » et « plongeant », accents | `godot-dev` | critères 8, 9 |
| 5 | Trait de recharge, boule du double saut, glissade au mur | `godot-dev` | critère 10 |

Les tâches 1 à 3 touchent aux règles : relecture par Hugo (de retour le 21 décembre).

## Choix provisoires pour coder (P), à confirmer par Hugo

- Question 3 : l'étourdi en l'air n'est pas suspendu : sa vitesse horizontale passe à 0 et il tombe sans aucun contrôle.
- Question 4 : une « vraie glissade » est une glissade au sol déclenchée en courant (Bas pendant la course), pas l'état de glissade repris à l'atterrissage d'un bunnyhop en tenant Bas. Seul le premier saut qui en sort donne +15 %. Codé (tâche 3) ainsi : toute glissade est vraie, sauf si elle part d'un Bas tenu sans interruption depuis le pas de l'atterrissage (ou avant) ; Bas pressé après l'atterrissage, même dans la fenêtre de bunnyhop, donne une vraie glissade.
- Critère 4 : vitesse et durée de la glissade du choc choisies par `sim-dev` pour couvrir 150 px, écrites dans la PR et marquées (P).
- Question pour Tom 2 : une montée de `SIM_VERSION` par PR (tâches 1 et 3), pour que chaque PR soit complète seule.

## Questions pour Hugo

1. **Murs du Sabre** : à quelle vitesse avancent-ils, jusqu'où, et reculent-ils après une touche ?
2. **« 30 s sans touche »** : le compte repart-il à chaque touche, ou part-il du début de la manche ?
3. **Étourdi en l'air** : figé veut-il dire suspendu en l'air, ou il tombe sans contrôle ?
4. **« Vraie glissade »** (réponse 93) : une glissade d'au moins combien de temps ?

## Questions pour Tom

1. Les accents (réponse 78) demandent-ils l'historique des vues dans le pont (première question pour Tom de la spec 004) ? Si oui, c'est un ADR avant la tâche 4.
2. Une seule montée de `SIM_VERSION` pour les tâches 1 et 3, ou une par PR ?

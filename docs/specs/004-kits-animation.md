# 004 — Kits d'animation de transition

## But

Le stickman passe d'une pose à l'autre en douceur, au lieu de changer de pose d'un pas au suivant. Trois kits (souple, sec, lourd) donnent chacun un caractère à ces transitions ; le kit souple est celui du jeu, et une touche de debug permet de comparer les trois en jouant. C'est de l'habillage : le corps du stickman seulement, sans particule, traînée, ombre ni flash nouveaux. Aucune règle, aucune boîte et aucune durée de jeu ne bouge, et le joueur ne peut rien faire de plus ni de moins avec l'un ou l'autre kit.

Sources : les fiches et démos des trois kits (`docs/animations/v2/` sur la branche de la PR 42, pas encore dans `main`, avec leur `LISEZMOI.md`), `docs/guide-de-style.md`, spec 001 (critères 34 à 38), spec 003 (critère 43), ADR 0003 (échelle d'affichage), ADR 0005 (palette), ADR 0006 et ADR 0011 (affichage sous rollback), `docs/gdd/Etude game feel.pdf`.

Vocabulaire : celui des specs 001 et 003. Une **pose clé** est la pose que le jeu dessine aujourd'hui pour un état (`skeleton.rs`, `sabre_display.rs`). Une **transition** est le chemin entre la pose affichée et la pose clé du nouvel état. Un **rôle** dit à quelle vitesse un groupe du corps (jambes, hanche, buste, tête, mains) rejoint la pose clé : exact (tout de suite), porteur, secondaire, extrémité. Le signe **(H)** marque un choix d'affichage que le GDD ne tranche pas ; chacun est dans `docs/decisions-jour.md`.

Les trois kits partagent les mêmes poses clés (vérifié : la section « Poses clés » des trois fiches est identique, ligne pour ligne) et ne diffèrent que par leurs paramètres :

| | souple (défaut) | sec | lourd |
|---|---|---|---|
| Caractère | danseur : le geste coule du centre vers les bouts | boxeur : tout claque dans la pose en 2 à 4 pas | lutteur : appuis plantés en 3 pas, haut du corps sur un ressort |
| Part faite au pas 1 (porteur / reste) | 80 % / 50 à 55 % | 90 % / 60 à 75 % | 80 % / 50 à 55 % (appuis 80 à 85 %) |
| Durée de la plus longue transition | 9 pas | 4 pas | 10 pas |
| Étirement du saut | 5 pas | 4 pas | 6 pas |
| Écrasement à l'atterrissage | 6 pas, jusqu'à 0,80 | 4 pas, jusqu'à 0,84 | 6 pas, jusqu'à 0,76 |
| Recul au bloc et au choc | 5 pas | 3 pas | 6 pas |

## Hors périmètre

- Toute règle, durée, fenêtre, boîte ou entrée du jeu. Aucun changement dans `sb_sim`, `sb_net`, `sb_replay` : leurs tests, sommes et replays ne bougent pas, `SIM_VERSION` non plus.
- Tout ce qui se dessine hors du stickman : particules, traînées, ombres, lueurs, flashs nouveaux, changement de couleur ou d'épaisseur du trait.
- Un menu de réglages, un enregistrement du choix de kit (il n'y a pas de menu avant le jalon 6).
- Un historique des vues dans le pont (voir « Questions pour Tom »).
- Les neuf kits de la première passe de la PR 42, refusés par Tom ; la v2 les remplace.
- Les accents (micro-anticipation, poussée, réception) et l'inertie des extrémités des fiches : ils demandent l'historique des vues ou des poses inventées. Laissés de côté, listés plus bas.
- Un son, une animation de menu, un cosmétique.

## Critères de réussite

### Choix du kit

1. Le kit souple est celui du jeu au lancement, pour le bac à sable comme pour le Sabre (local et en ligne).
2. Une touche de fonction libre, **F7**, passe au kit suivant (souple, sec, lourd, puis souple). Le nom du kit s'affiche environ 2 secondes, en gris d'interface (même teinte que F1, F3 et F5), en bas à gauche, à part : il n'écrase pas le message de F5 ou F6.
3. L'argument de lancement `--anim-kit=souple|sec|lourd` (après `--`) choisit le kit pour les tests et les captures. Un nom inconnu, ou l'argument sans valeur, est refusé avec un message (à l'écran et dans la sortie) et le kit souple reste.
4. Le choix n'est écrit nulle part : pas de fichier, pas de réglage du projet, pas dans l'en-tête d'un replay, pas dans le réseau. Il vaut pour cette machine, pour cette session.
5. Changer de kit en cours de partie, même au milieu d'une transition, n'interrompt rien : la transition repart de la pose réellement à l'écran, avec les paramètres du nouveau kit.

### Ce que les kits ne touchent pas

6. La simulation est la même sous les trois kits : mêmes entrées, mêmes pas, mêmes positions, mêmes poses, mêmes sommes (test Godot qui mène la même partie sous chaque kit, et en changeant de kit toutes les 7 images, et compare).
7. Deux joueurs en ligne peuvent avoir chacun un kit différent sans rien désynchroniser : le kit n'entre ni dans une entrée, ni dans une somme, ni dans un message.
8. Les boîtes de collision, la portée du coup et la zone de touche ne changent pas. La lame du Sabre, la main qui la tient et leurs poses sont celles d'aujourd'hui, pas en retard d'un pas sous aucun kit (rôle « exact »).
9. Les indices de jeu restent aux mêmes pas qu'aujourd'hui, lisibles : trait de recharge du dash, flash de touche (1 pas, blanc), barre de touches, arrêt sur image, et au Sabre les poses de préparation, de coup actif, de récupération, de parade, de parade ratée et de désarmement. Une transition ne retarde jamais le pas où un coup devient visible : la lame est à sa pose clé au premier pas de son état.

### Dessin

10. Tête, cou, torse et jambes restent dans la boîte du joueur (28 × 96 px debout, 28 × 48 en glissade), à tout instant d'une transition. Les bras libres dépassent de 6 px au plus ; seul le bras de la lame (et la lame) sort davantage, comme la portée du coup l'exige.
11. Chaque kit rend une pose finie (aucun NaN ni infini) pour chaque état, chaque sens, chaque âge, chaque couple d'états de départ et d'arrivée.
12. Une transition part de la pose affichée (pas de saut), fait au premier pas au moins la part prévue par la fiche (porteur 80 % au moins, reste 50 % au moins), et finit exactement sur la pose clé d'arrivée dans la durée annoncée par la fiche : 4 pas au plus pour le sec, 9 pour le souple, 10 pour le lourd.
13. Les poses clés des trois kits sont identiques une fois l'étirement et l'écrasement finis. Seuls changent, par kit, la durée de l'étirement du saut, la durée, l'ampleur et la courbe de l'écrasement.
14. À 8 joueurs, rien ne se dessine hors des 8 stickmen et des lames : couleurs de l'ADR 0005, jamais de rouge-orangé (danger) ni de jaune (objectif).
15. L'animation avance au temps d'affichage, en pas fractionnaires : une transition est fluide à 144 ou 240 Hz, et ne dépend ni du numéro de pas ni de l'heure du système.

### Sous rollback

16. L'animation se calcule à partir de l'état affiché (les vues du pont) et du temps d'affichage ; la seule mémoire est, par joueur, la pose affichée à l'instant et d'où part la transition en cours, côté affichage (pas dans la simulation, pas dans le pont de la partie).
17. Quand une correction de rollback annule une action déjà affichée (un saut, un coup), la vue change et la transition repart de la pose à l'écran vers la pose du nouvel état. Aucune pose n'est bloquée : au plus 10 pas après, le dessin est la pose clé de l'état affiché.
18. Un replacement ou une téléportation (plus de 96 px entre deux dessins, comme le lissage de l'ADR 0011), une nouvelle partie ou une relecture remettent les poses à zéro : la pose clé tout de suite.

## Cas limites

- **Interruption** : un nouvel état qui arrive en pleine transition part de la pose intermédiaire réellement affichée, pas de la pose clé de l'état quitté. Aucun saut, aucune attente.
- **Changement de sens sans changement de pose** (demi-tour en courant) : l'image à l'écran est conservée (le dessin se retourne en miroir), puis une transition courte rejoint la pose du nouveau sens.
- **Glissade** : la boîte passe à 48 px dès le premier pas ; le garde-fou ramène le corps dans la boîte basse même au premier pas.
- **Dépassement** : le kit souple et le kit lourd peuvent dépasser un peu la pose clé (ressort) ; le garde-fou de la boîte s'applique aussi à ce dépassement.
- **Parade ratée, désarmé** : le bras libre est ramené à 6 px de la boîte, plus près qu'aujourd'hui (validé par Hugo le 20/12, réponse 76).
- **Raccord bras-corps de la lame** : la main de la lame se pose à « épaule de la pose clé + décalage », pas sur l'épaule animée ; le bras part de l'épaule animée. Si la main est hors de portée de cette épaule, l'avant-bras s'allonge d'autant (la lame ne bouge jamais).
- **Horloge** : un `delta` qui n'est pas un nombre fini compte pour 0.
- **Coup plongeant** (coup en l'air) : les deux mains tiennent la lame, rôle exact, aucune transition.
- **Premier dessin d'une partie** : la pose clé, sans transition.
- **Pause, image très longue** : le temps d'affichage avance de 6 pas au plus par image, une transition ne saute jamais.
- **Replay et relecture** : le dessin est recalculé depuis les vues, le kit n'est pas dans le fichier ; le même replay peut se regarder sous les trois kits.
- **Kit inconnu** : refusé, le kit souple reste.

## Tests attendus

- `cargo test -p sb_godot` : pour chaque kit, pose finie pour chaque état, sens, âge, étirement, écrasement ; poids de chaque rôle (au premier pas, exactement 1 à la durée de la fiche) ; durées maximales 4, 9 et 10 pas ; poses clés identiques entre kits ; transition de chaque état vers chaque état finie, finissant exactement sur la pose d'arrivée, dans la boîte (corps 0 px, bras 6 px) à chaque quart de pas ; garde-fou qui mord, sans toucher une pose clé ; animateur : premier dessin, départ depuis la pose affichée, action annulée en cours de transition, changement de kit en cours de transition, demi-tour, téléportation ; bras libre du Sabre : rôle, arrivée exacte, lame et main de la lame indépendantes du kit ; réaction au bloc et au choc ; écrasement et étirement par kit.
- `bash scripts/ci/godot-smoke.sh` : `anim_kit_test.gd` (défaut souple, F7 en boucle, nom en gris, argument, nom inconnu refusé, même simulation sous chaque kit et en changeant de kit en cours de route) ; `skeleton_test.gd` (le dessin de la pose installée est exactement la pose clé du pont).
- Captures du jeu (bac à sable et Sabre local, souple, sec, lourd) dans `docs/animations/captures-jeu/`, relues à l'œil.
- Les tests existants de `sb_sim`, `sb_net`, `sb_replay` passent sans changement.

## Découpage

| # | Tâche | Agent | Dépend de | Taille | Vérification |
|---|---|---|---|---|---|
| 1 | Poses clés : retouches des bras (4), `Shape` par kit, squelette depuis une `Rig` | `godot-dev` | — | 1/4 j | 10, 11, 13 |
| 2 | Module `anim_kit` : kits, rôles, mélange, garde-fou, animateur, réactions | `godot-dev` | 1 | 1/2 j | 10 à 13, 15 à 18 |
| 3 | Pont : animateurs par joueur, `anim_kit_name`, `set_anim_kit`, `next_anim_kit`, bras libre du Sabre | `godot-dev` | 2 | 1/4 j | 5, 8, 9, 16 à 18 |
| 4 | `main.gd` : F7, `--anim-kit=`, texte gris ; tests Godot ; outil de capture | `godot-dev` | 3 | 1/4 j | 1 à 7 |
| 5 | Captures et relecture à l'œil | `godot-dev` | 4 | 1/4 j | 14 |

## Questions pour Hugo

Chaque point est codé au plus simple, marqué (H) et listé dans `docs/decisions-jour.md`.

**Hugo a répondu le 20 décembre 2026** (`docs/questions/2026-12-20-reponses-hugo.md`, n° 74 à 78, et n° 80 pour le dessin des poses de mouvement). Ce qui reste à faire est dans la spec 009. La 2e série (20/12) valide les poses refaites, la lame de 58 px du plongeant, les accents et les retouches des poses de mouvement (n° 11 à 14).

- Les kits supposent des poses du Sabre que le GDD ne donne pas : les poses de `sabre_display.rs` (écrites pour la spec 003) sont gardées, et la lame fait 48 px, pas les 44 px de la fiche. Quelle longueur de lame et quelles poses ?
  **Réponse de Hugo (20/12, n° 74)** : la lame fait 48 px. Les poses de la planche sont gardées, sauf deux à refaire : « coup » (les bras sont bizarres et trop hauts) et « plongeant » (la lame traverse le corps).
  **2e série (20/12, n° 11 et 12)** : les poses garde, coup et plongeant refaites sont validées ; la lame du plongeant fait 58 px, seule exception aux 48 px.
- Quatre retouches de bras dans les poses de mouvement, pour tenir la limite de 6 px hors de la boîte : saut montant (mains à 26,5 px de l'épaule au lieu de 31), chute (main éloignée à 13,5 px au lieu de 15), saut mural (mains à 26 et 25 px au lieu de 30 et 29), dash vers l'avant (bras ramenés à 21,5 px au lieu de 29 ; la fiche dit 24,5 px, qui ne tient pas sur ce squelette). Hugo valide-t-il ces silhouettes ?
  **Réponse de Hugo (20/12, n° 75)** : oui, les bras raccourcis sont validés.
- Les bras libres ne dépassent la boîte que de 6 px (règle de lisibilité à 8 joueurs de la fiche). La main libre de la parade ratée et du désarmement partait jusqu'à 9,5 px plus loin : le geste « bras jeté en arrière » est donc moins ample. Garder les 6 px, ou autoriser plus pour ces deux états ?
  **Réponse de Hugo (20/12, n° 76)** : on garde 6 px au plus, y compris pour ces deux états.
- Faut-il un recul du buste et de la tête au bloc encaissé et au choc (les fiches le proposent, 3 à 6 pas) ? Le recul est de 0,10 rad pour le buste, 0,06 pour la tête et 1,5 px pour la hanche, au pas du bloc ou du choc.
  **Réponse de Hugo (20/12, n° 77)** : oui, avec les valeurs actuelles. (Le bloc n'existe plus depuis la spec 005 : le recul ne joue plus qu'au choc.)
- Les fiches ajoutent des accents (poussée avant un saut, fente d'une attaque, choc du désarmement) qui animent des états que le GDD ne décrit pas : laissés de côté, à décider avec les poses du Sabre.
  **2e série (20/12, n° 13 et 14)** : les trois accents restent tels quels et la poussée reste discrète (n° 13) ; les retouches du trait de recharge du dash, de la boule du double saut et de la glissade au mur sont validées (n° 14).
  **Réponse de Hugo (20/12, n° 78)** : on garde les trois accents : poussée avant le saut, fente pendant l'attaque, choc au désarmement. Ils sont à coder (spec 009) ; la première question pour Tom ci-dessous (historique des vues) dit s'ils demandent l'anneau de vues.

## Questions pour Tom

- **Historique des vues dans le pont (ADR).** Les fiches font partir chaque transition de la pose dessinée aux pas précédents, ce qui demande un anneau de 24 vues par joueur dans le pont, réécrit à chaque resimulation. Cette spec ne le fait pas : l'animateur garde une seule pose (celle à l'écran) et repart d'elle à chaque changement d'état. Conséquence : l'inertie des extrémités (le geste précédent qui se prolonge) et les accents ne sont pas repris. Faut-il l'anneau ? Ce serait un ADR, et le plus propre pour les replays regardés au ralenti.
- Le kit souple reste-t-il le défaut en jeu, et F7 reste-t-elle une touche de debug à retirer au jalon 6, ou devient-elle un vrai réglage dans le menu ?
- Les pas de l'animation suivent le temps d'affichage, pas les pas de simulation : en ralenti ou en pause d'une relecture, la transition continue de s'écouler. Acceptable pour une relecture, ou faut-il l'accrocher aux pas ?

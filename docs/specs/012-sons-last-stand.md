# 012 (suite) — Sons propres au Last Stand

> **Statut** : proposée (P), écrite le 27 décembre 2026 par l'architecte. Ni Hugo ni Tom ne l'ont lue. Suite de `012-sons-complets.md`, qui mettait ces sons hors périmètre : critères et tâches continuent sa numérotation. Branche conseillée : `feat/012-sons-last-stand`, depuis `jour/2026-12-26`. Affichage et son seulement : aucune règle ne change, `SIM_VERSION` ne monte pas.
>
> Code lu au commit 3036393 de `jour/2026-12-26`. **(P)** : choix provisoire, écrit nulle part chez Hugo, donné avec son autre possibilité. **(H)** : déjà codé au plus simple, noté dans `docs/decisions-jour.md`.

## But

À 8 joueurs, chacun comprend à l'oreille ce qui se passe : quelqu'un charge, quelqu'un est prêt à frapper fort, un coup a porté, un joueur est tombé, le bord va disparaître. Aujourd'hui le jeu emprunte les sons du Sabre : on entend une lame alors que personne n'a d'épée, un petit coup sonne comme un coup à pleine charge, et la charge, la parade ratée et la victoire sont muettes.

Règle suivie : garder un son existant chaque fois qu'il suffit. **Cinq fichiers neufs**, le reste est réutilisé.

## Ce que disent les sources

| Point | Source |
|---|---|
| « Un son court et distinct par événement (parade, coup, saut, mort, point marqué), audible même en vocal » | GDD, « Retours d'action sans effets visuels » |
| « Une voix d'annonceur ponctue les moments forts (« KO ! », « Record ! ») » | GDD, « Retours d'action sans effets visuels » |
| Un son différent pour toucher, parer et éliminer ; son de touche unique ; « ding » en plus « quand le coup élimine ou marque » ; son grave à l'élimination | Étude game feel, « Règles des coups » |
| Coup chargé : jusqu'à 0,6 s et ×1,8, « on est visible en train de charger ». **Rien sur un son** | Fiches, « Roi de la plateforme » |
| Bord annoncé 1 s avant, en rouge. **Rien sur un son** | Fiches ; GDD, jeu 12 |
| Mort subite : annonce « MORT SUBITE » et « la musique monte » | Hugo, 20/12, série 2, n° 18 |
| La musique monte ou accélère dans les 10 dernières secondes | GDD, paquet 38 |
| Pas, sauts et atterrissages : présents mais discrets | GDD, paquet 37 |
| Direction « bâtons et encre » : validée sur le papier par Hugo, pas encore à l'oreille | Spec 012, réponses du 21/12 |

Le « son qui monte pendant 1 s » du GDD est celui de Zero G (changement de gravité), pas du Last Stand.

## Hors périmètre

- Toute règle, toute valeur et tout champ de `crates/sb_sim` ; `sb_net` et `sb_replay`.
- Licence commerciale : sons ElevenLabs provisoires, plan gratuit non commercial, refaits avant le Playtest (décidé le 21/12, spec 012).
- Sons du Sabre et du mouvement : fichiers, niveaux et déclencheurs inchangés.
- Clins d'œil au ring de sumo (GDD, paquet 56) : question 7.
- Sons d'alerte renforcés (spec 008), sons de marque cosmétiques, enchaînement de 3 manches et podium (jalon 6), son placé à gauche ou à droite de l'écran.

## Les moments et leurs sons

`ls` = `crates/sb_sim/src/games/last_stand.rs`. Les vues sont `ContenderView` (un joueur), `PlatformView` et `RoundView`. « À créer » = lecture à ajouter dans `crates/sb_godot`, sans toucher à la simulation. Niveaux : familles de `art/elevenlabs/README.md`.

| Moment | Ce qui le déclenche dans l'état | Son | Matière | Famille | À 8, au même pas |
|---|---|---|---|---|---|
| **Charge qui monte** | `ContenderView.action == Charging`, numéro de pas `action_since`, à partir de `held_steps` ≥ 10. État lisible, signal à créer | **Neuf** : `charge.wav`, 0,43 s (P) | Bâton de bois souple qu'on plie, tension qui monte, sans claquement | Mouvement (−22) (P) | Un lecteur par joueur ; niveau de chacun baissé de max(0, 10·log10 n − 3) dB (P), n = nombre de `charge.wav` en train de jouer, recalculé à chaque image |
| **Charge pleine** | Pas d'événement dans l'état. Même `action`, `held_steps` ≥ 36, numéro `action_since + LAST_STAND_CHARGE_STEPS − 1`. À créer | **Neuf** : `charge_pleine.wav`, 0,12 s au plus (P) | Petit cran de bois sec et clair | Mouvement (−22) (P) | Un seul lancement, monté de 3 dB au plus |
| **Coup relâché, charge faible** | `strike_signal` (`last_stand_display.rs`) : `action_since` de `Active`, ou de `Recovery` en ligne. Existe. Force : `held_steps`, gardé jusqu'au coup suivant | **Neuf** : `poussee.wav`, 0,25 s au plus (P), remplace `coup.wav` | Souffle court de paume et de tissu, sans lame | Mouvement (−22) (P) | Un seul lancement, monté de 3 dB au plus |
| **Coup relâché, moitié de charge ou plus** | Même signal, avec `charge_level(held_steps)` ≥ 0,5 (21 pas tenus, ×1,4). Lecture à créer | **Neuf** : `poussee_chargee.wav`, 0,35 s au plus (P) | Souffle plus grave et plus large, comme un gros pinceau | Partie (−20) (P) | Un seul lancement ; les deux sortes de coup peuvent partir ensemble |
| **Touche** | `ContenderView.hit_at`, sauf recul dû aux seules parades (`knocked_by_parry`). Existe | Gardé : `touche.wav` | Bâtons de bois qui claquent | Combat | Un seul lancement, **sans montée** au Last Stand (P) ; le Sabre garde la sienne |
| **Projection** | Même pas que la touche ; `knocked_left` ne dit que la perte de contrôle | Aucun son en plus (P) | — | — | — |
| **Parade réussie** | `ContenderView.parried_at`. Existe | Gardé : `parade.wav` (P) | Acier fin, une note | Combat | Un seul lancement, monté de 3 dB au plus. L'attaquant repoussé n'a pas de son de touche (déjà codé) |
| **Parade ratée** | `ContenderView.action == ParryMissed`, numéro `action_since`. Lisible, branché au Sabre seulement : à créer | Réutilisé : `parade_ratee.wav`, baissé de 7 dB (P) | Bois sourd | Combat (−13), joué à −20 | Un seul lancement, monté de 3 dB au plus |
| **Rebond** | **N'existe pas** : aucune règle de rebond au Last Stand, ni chez Hugo, ni dans la spec 006, ni dans le code | Aucun. Un projeté qui retombe a l'atterrissage normal (`landed_at`) | — | — | — |
| **Accroche au rebord** | `ContenderView.ledge_since`. Lisible, signal à créer | Réutilisé : `atterrissage_1..3` (P) | Feutre sur bois | Mouvement | Compté avec les atterrissages du même pas |
| **Remontée au rebord** | Pose `Jump` du kit. Existe | Gardé : `saut_1..3` | Pinceau | Mouvement | Comme les sauts |
| **Élimination** | `ContenderView.eliminated_at`, pas confirmé. Existe | Gardé : `elimination.wav` | Choc grave, baguettes qui s'éparpillent | Combat | Un seul lancement sans montée, quel que soit le nombre de tombés (déjà codé) |
| **Élimination due à un coup** | Pas d'événement direct. `hit_at` ≠ 0 et `eliminated_at − hit_at` ≤ 180, la règle de la poussée. `hit_at` compte aussi le recul d'une parade : un attaquant paré qui tombe a donc le ding. Lecture à créer | Gardé : `elimination_ding.wav`, seulement dans ce cas (P) | Cloche de verre | Combat | Un seul ding si au moins un des tombés l'a été par un coup |
| **Annonce du rétrécissement** | `PlatformView.change_at` ≠ 0, pas confirmé. Existe (`shrink`) | **Neuf** : `retrecissement.wav`, 0,6 s au plus, remplace `decompte.wav` (P) | Planche tendue qui grince, sans choc grave ni baguettes qui cassent (réservés à l'élimination) | Partie (−20) | Un seul, commun à tous |
| **Le bord disparaît** | Pas d'événement : `change_at` revient à 0 au pas du palier | Aucun (P) | — | — | Les chutes ont leurs sons |
| **Mort subite** | `RoundView.sudden_death` et `in_play` > 1, pas confirmé. Existe | Gardé : voix « Mort subite ! » et `musique_tension.ogg`. **La musique n'est pas branchée** (constat 1) | Voix, percussions de bois | Annonceur, musique | Un seul |
| **Paliers de la mort subite** (+0,25 toutes les 5 s) | `RoundView.knockback_permille` | Aucun (P) | — | — | — |
| **Victoire** | `RoundView.over_at`, pas confirmé. Lisible, **aucun son aujourd'hui** : à créer | Réutilisé : `victoire.wav` et « Victoire ! » (P) | Marimba et cloches | Partie, annonceur | Un seul, même si les deux derniers tombent ensemble. Part avec l'élimination qui finit la manche |
| **Départ de la manche** | **N'existe pas** : aucune phase d'attente, on joue dès le pas 1 | Aucun, comme aujourd'hui (P) | — | — | — |

Sauts, double saut, saut mural, glissade, pas et atterrissages : inchangés, déjà branchés.

### Constats dans le code

1. **La musique de tension ne part jamais au Last Stand.** `main.gd::_update_music` lit `match_view()`, vide hors du Sabre. La demande de Hugo (n° 18, « la musique monte ») n'est donc pas remplie. `RoundView.steps_left` et `sudden_death` suffisent à la brancher.
2. **La touche est aujourd'hui plus faible que le coup.** `choix.md` mesure `touche.wav` à −18,6 LUFS, bridée par sa crête, et `coup.wav` à −15,1. Au Last Stand, le coup part au pas de la touche ou jusqu'à 3 pas avant : il la couvre. D'où les coups neufs hors de la famille Combat.
3. **Deux touches au même pas dépassent 0 dB.** La crête de `touche.wav` est à −1 dBTP ; la montée de 3 dB la fait passer à +2, et le limiteur agit. Un seul coup qui touche deux joueurs suffit : c'est du jeu normal ici, contre l'intention de la spec 012. D'où « sans montée ».

## Choix (P)

| N° | Choix (P) | Autre possibilité, et ce qu'on perd en la rejetant |
|---|---|---|
| 1 | La charge s'entend, pour tous les joueurs, au même niveau | Muette : la fiche dit seulement « visible ». On perd du calme à 8. Ou plus forte pour soi : on perd un meilleur retour personnel, mais tous n'entendraient plus la même chose |
| 2 | Le son de charge part à 10 pas tenus, pas à 7 | Dès le début de la charge : on perd 3 pas (50 ms) d'avertissement. Un simple appui un peu long ferait alors un bruit de charge à chaque coup |
| 3 | Un cran séparé à pleine charge, au pas où le corps se met à trembler à l'écran | Finir `charge.wav` par ce cran : on perd un fichier de moins. Découvert en retard en ligne, le son sonnerait plein trop tard |
| 4 | Deux forces de coup, seuil à la moitié de la charge | Un seul son (plus simple, mais on n'entend pas le danger), ou seuil à la pleine charge (un coup à ×1,7 sonnerait faible) |
| 5 | Le même son pour les coups normal, haut et bas | Trois sons : on perd une information, déjà donnée par la pose. Cela ferait six fichiers avec la charge |
| 6 | Coups en Mouvement (−22) et Partie (−20), sous la touche | Combat (−13), comme au Sabre : on perd des coups plus présents, mais ils couvrent la touche (constat 2) |
| 7 | Aucun son de projection en plus | Un souffle de corps qui vole : on perd un retour plus spectaculaire. Il tomberait sur la touche |
| 8 | La parade garde l'acier du Sabre | Une parade en bois : on perd la cohérence avec un jeu sans lame. En échange, une parade se reconnaît partout pareil |
| 9 | La parade ratée s'entend, plus bas qu'au Sabre | Muette comme aujourd'hui : on perd du calme, mais personne n'entend qu'un joueur est vulnérable 18 pas |
| 10 | Le ding seulement si un coup a causé la chute | À chaque élimination, comme aujourd'hui : on perd la simplicité, mais le ding ne dirait plus « quelqu'un a marqué » |
| 11 | L'accroche prend le son d'atterrissage | `saut_mural.wav`, ou rien : on perd un geste plus distinct. Le même sens suffit : « je touche la plateforme » |
| 12 | Un son à l'annonce du palier, rien quand le bord disparaît | Un son aux deux : on perd un repère au moment exact. L'annonce est la seule utile pour bouger à temps |
| 13 | Musique de tension dès 60 s, gardée en mort subite | Seulement à 70 s : on perd une vraie montée à la mort subite. En échange, la règle est celle du paquet 38 et du Sabre |
| 14 | « Victoire ! » pour tout le monde, à la fin de l'unique manche | Un autre son pour les perdants (`fin_de_manche.wav`) : on perd une fin plus juste pour eux. Au Sabre aussi, tous entendent la victoire |
| 15 | Pas de « K.O. ! » ((H), déjà codé), alors que le GDD le cite ; pas d'annonce au départ | « K.O. ! » jusqu'à 7 fois par manche ; « Partez ! » et `depart.wav` au premier pas : on perd un départ marqué |
| 16 | Plusieurs charges à la fois : chacune baissée selon leur nombre, 6 dB de moins à 8 | Niveau fixe : on perd une formule de moins, mais huit charges couvriraient la touche |
| 17 | Une charge interrompue est fondue en 40 ms | La laisser finir : on perd un code plus simple, mais un joueur déjà éliminé s'entendrait charger |
| 18 | La victoire attend le pas confirmé | À la prédiction : on perd environ 0,1 s, mais une victoire annoncée à tort serait pire qu'un retard |

## Rollback (ADR 0011)

- **À la prédiction** : charge, charge pleine, coup, touche, parade, parade ratée, accroche. Un numéro de pas par événement, règle de `Host::signal_due` : en ligne, il sonne s'il dépasse le dernier joué de plus de 8 pas.
- **Événement prédit puis annulé** : son bruit est déjà parti. Il n'est ni rattrapé, ni excusé par un autre son, ni rejoué si l'événement revient à 8 pas ou moins.
- **Au pas confirmé** : élimination et ding, annonce du palier, mort subite, victoire. Ils partent environ 8 pas (133 ms) plus tard, jamais à tort. L'ADR 0011 (décision 4) fait partir les sons à la prédiction, et note comme exceptions déjà codées l'élimination, l'annonce du palier et la mort subite (spec 006, tâche 20 (H)). Cette suite les garde et y ajoute la victoire (question 1 pour Tom).
- **Son qui dure** : seul `charge.wav` s'arrête avant sa fin. À chaque image, s'il ne correspond plus à une charge en cours, il est fondu en 40 ms : coup relâché, joueur touché, éliminé, manche finie, ou charge annulée par une correction. Un fondu, jamais une coupure nette (cas limite de la spec 012).
- **Hors ligne et en relecture** : règle de l'ADR 0006, tout pas est confirmé.

## Critères de réussite

8. **Simulation intacte** : aucun fichier de `crates/sb_sim`, `crates/sb_net` ni `crates/sb_replay` ne change ; `SIM_VERSION` et les fichiers figés non plus.
9. **Fichiers** : les cinq sons neufs passent `test_sons.py` (crête, niveau de la famille, dynamique, format) sans que ce test soit affaibli. `charge.wav` dure 0,43 s à 0,02 près. La sonie de `poussee.wav` et de `poussee_chargee.wav` est au moins 1 dB sous celle de `touche.wav`.
10. **Charge** : tenue 9 pas, aucun son de charge ; tenue 10 pas, un seul. Relâchée, touchée, éliminée ou manche finie : le lecteur est muet en 40 ms. Tenue 36 pas : un cran, un seul, même tenue 5 s ou figée par la fin de la manche.
11. **Force du coup** : 20 pas tenus, `poussee` ; 21 pas tenus, `poussee_chargee`. Jamais les deux pour un même coup. `coup.wav` ne sonne plus jamais au Last Stand, et sonne comme avant au Sabre.
12. **Parade et accroche** : une parade ratée et une accroche font chacune un son, une fois. Une parade réussie fait le son de parade, sans son de touche pour l'attaquant repoussé ni parade ratée. Le son du coup paré reste.
13. **Élimination** : tombé 180 pas après un coup, ding et élimination ; 181 pas après, ou jamais touché, élimination seule. Trois tombés au même pas : une seule élimination, et un seul ding si l'un d'eux au moins est tombé 180 pas ou moins après un coup.
14. **Fin** : la victoire (jingle et voix) part une fois par manche, au pas confirmé, avec aussi le cas des deux derniers tombés ensemble.
15. **Palier** : un son par annonce, cinq par manche complète, aucun pour une annonce que la fin de la manche précède, sur `retrecissement.wav`.
16. **Musique** : tension dès que `steps_left` ≤ 600, sans redémarrer à la mort subite ; retour au combat à la fin confirmée de la manche.
17. **À 8** : au plus un lancement par son et par image, sauf `charge.wav` (un par joueur). Huit touches au même pas : aucune montée.
18. **En ligne**, sous retard, gigue et perte : élimination, ding, mort subite et victoire sonnent exactement une fois par événement réel ; une annonce de palier aussi, sauf si la manche finit avant sa confirmation. Coup, touche, parade : borne du test actuel (un quart, plus deux). Charge, charge pleine, parade ratée, accroche : écart mesuré, borne écrite dans le test avec sa mesure ; le réseau prédit un bouton toujours tenu, un adversaire qui relâche juste avant 10 ou 36 pas donne donc un faux départ. Le scénario tient des charges nettes (par exemple 5, 20 et 45 pas).
19. **Écoute** : Hugo ou Tom reconnaît, les yeux fermés, une charge, une charge pleine, une touche, une parade et une élimination sur des extraits. Tant que ce n'est pas fait, l'écrire : « personne n'a écouté ces sons ».

## Cas limites

- **Éliminé ou manche finie pendant une charge** : la simulation fige `action` à `Charging` et n'efface rien. Les lectures exigent donc `eliminated_at == 0` et `over_at == 0`.
- **Numéro de la charge pleine** : ne pas le calculer depuis le pas courant. Après la fin, le pas avance et `held_steps` est figé : le cran se répéterait à chaque pas.
- **Charge commencée pendant l'accroche** : le coup est perdu, aucun son.
- **Coup découvert à sa récupération en ligne** : il sonne quand même (déjà codé), avec la force lue dans `held_steps`.
- **Deux joueurs qui se frappent au même pas** : un lancement de coup et un lancement de touche.
- **Touché et paré au même pas** : touche et parade ensemble, ce sont deux événements.
- **Fin avant la confirmation d'une annonce de palier** : pas de son (déjà codé).
- **Partie en ligne arrêtée par un départ** : pas de `over_at`, donc pas de victoire.
- **Nouvelle partie, relecture (F6), changement de jeu** : les huit lecteurs de charge s'arrêtent, pas seulement ceux des joueurs de la nouvelle partie, et les repères repartent à zéro (`view_epoch` : `_after_new_game` n'est appelé ni au début ni à la fin d'une relecture). La musique de tension s'arrête aussi quand on passe au bac à sable (F8).
- **Fichier absent** : silence, sans erreur.

## Tests attendus

- **`sb_godot`, sans Godot** : charge à 9, 10, 35, 36 et 300 pas tenus ; seuil à 20 et 21 ; éliminé et fin de manche pendant une charge ; parade ratée ; accroche ; victoire confirmée et non confirmée. Pour le ding : 179, 180 et 181 pas, comparés à `pushes` dans une vraie partie. Le nombre 180 n'est pas exposé par la simulation : ce test casse si sa valeur y change.
- **En ligne** : `last_stand_sounds_follow_the_real_events_under_rollback` (`host/last_stand_online_tests.rs`) compte aussi charge, charge pleine, parade ratée, accroche et victoire. Son scénario doit atteindre chacun de ces événements au moins une fois.
- **Godot sans affichage** : `sounds_test.gd` (lecteurs, bus, fondu de la charge, niveaux à 1, 2 et 8 charges, touche sans montée) ; `last_stand_local_test.gd` (coup, ding absent quand personne n'a frappé, paliers, musique, victoire). Les attentes actuelles de ce test qui changent (`coup`, ding) sont remplacées, pas retirées.
- **Fichiers** : `python -m unittest test_audio test_sons` dans `art/elevenlabs`.
- **Non-régression** : `cargo test -p sb_sim` et `cargo test -p sb_net -p sb_replay`, sans fichier figé modifié ; sons du Sabre inchangés dans `sounds_test.gd`.

## Découpage

| # | Tâche | Agent | Dépend de | Taille | Vérification |
|---|---|---|---|---|---|
| 5 | Cinq sons : catalogue, génération, choix sur mesures, `.import`, `choix.md`, tableau des sons du README. Clé jamais affichée. Garde-fous sous le tableau. Environ 400 crédits, 1 200 au plus | `godot-dev` | — | 1/4 j | 9 |
| 6 | Pont : lectures et repères neufs (`last_stand_display.rs`, `host.rs`, `display.rs`), tests sans Godot | `godot-dev` | — | 1/2 j | 8, 10 à 14 côté pont |
| 7 | Branchement des sons : `main.gd`, `game_sounds.gd` (huit lecteurs de charge, fondu, niveaux), victoire, tests Godot. La parade ratée a sa propre entrée dans `SOUNDS` (même fichier, `"db": -7.0`), celle du Sabre ne change pas. Lignes du README des sons que ce branchement rend fausses | `godot-dev` | 6 ; écoute des fichiers : 5 | 1/2 j | 10 à 15, 17 |
| 8 | Musique : `steps_left` et fin confirmée ajoutés à `last_stand_hud()`, `_update_music`, test | `godot-dev` | 7 (mêmes fichiers) | 1/4 j | 16 |
| 9 | Sons sous rollback : test à 3 joueurs étendu | `godot-dev` | 6 | 1/2 j | 18 |
| 10 | Suites complètes, sur le commit final | `test-runner` | 5, 7, 8, 9 | 1/4 j | 8, 9 et tous les tests |
| 11 | Relecture contre cette suite, dont les sons sous rollback | `reviewer` | 10 | 1/4 j | 8 à 18 |
| 12 | Extraits MP3 : chaque son seul, puis une mêlée à 8 mélangée par script, sans fenêtre de jeu ; écoute | `godot-dev` prépare, Hugo ou Tom écoute | 7 | 1/4 j | 19 |

Les tâches 5 et 6 partent ensemble. `main.gd`, `display.rs` et `host.rs` sont aussi modifiés par d'autres lots : poser les tâches 6 et 7 après eux.

**Garde-fous de la tâche 5.** Les candidats déjà payés sont dans `T:\stick\art\elevenlabs\out\`, hors de git, donc absents d'une copie de travail, et `generate.py` réécrit tout `choix.md` avec les seuls sons présents dans `out/`.

- Avant tout, copier ce dossier dans la copie de travail ; à la fin, y recopier les nouveaux candidats.
- Toujours nommer les cinq sons dans la commande. Jamais `generate.py` seul, ni `--auto-pick --force` sans nom : tout le catalogue serait refait (environ 7 500 crédits).
- Vérifier que `choix.md` ne fait que gagner cinq lignes.
- Pour `charge` et `retrecissement`, le choix automatique préfère un claquement ou une attaque franche, l'inverse de ce qui est demandé : choisir avec `--pick`, raison écrite.

Pistes de prompts pour la tâche 5, en anglais comme le catalogue :

- `charge` : *a flexible wooden stick slowly bent under growing tension, soft rising creak, no snap*
- `charge_pleine` : *one tiny dry bright wooden click, a peg locking into place*
- `poussee` : *one short soft airy palm push, quick cloth swish, no blade*
- `poussee_chargee` : *one deep broad heavy whoosh of a large brush stroke, powerful, no blade, no impact*
- `retrecissement` : *one long strained creak of a wooden plank under tension, no crack, no thud*

## Questions pour Hugo

1. La charge doit-elle s'entendre, ou seulement se voir ? Si oui, par tout le monde ?
2. Le ding seulement quand un coup a fait tomber le joueur, ou à chaque élimination ?
3. La musique monte-t-elle dès 60 s, ou seulement à la mort subite, à 70 s ?
4. À la fin, les perdants entendent-ils aussi « Victoire ! » ?
5. Faut-il un départ annoncé (« Partez ! ») et un « K.O. ! », que ton GDD cite, à certaines éliminations ?
6. La parade garde-t-elle son bruit d'acier dans un jeu sans épée ?
7. Le thème du ring de sumo doit-il s'entendre (claquoirs de bois, tambour), et où ?

## Questions pour Tom

1. L'ADR 0011 dit que tous les sons partent à la prédiction. Le Last Stand en fait déjà attendre trois, et cette suite en ajoute un, plus un son qui s'arrête avant sa fin. Faut-il compléter l'ADR 0011 pour l'écrire ?

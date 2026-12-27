# 003 — Jalon 3 : premier duel en ligne

> **Règles du Sabre remplacées.** Les règles de combat de cette spec (gardes haute et basse, feinte, niveau du coup, zone basse, bloc automatique, désarmé de 24 pas, replacement et neutre après une touche, critères 11, 13 à 15, 17, 19 et 21, convention des images et cas limite « Action et Défense au même pas ») sont remplacées par la spec 005 et les réponses de Hugo du 20 décembre 2026 (spec 009). Les règles à jour du Sabre sont dans `docs/fiche-sabre.md`. Cette spec reste la référence pour la session en ligne, le rollback et Steam.

## But

Deux PC jouent au Duel au sabre via Steam (identifiant de test 480), avec le ping affiché. Tout ce qui peut l'être est prouvé sans Steam : le Sabre dans la simulation, une vraie session pair à pair de GGRS avec des prédictions fausses, le rollback dans le jeu lancé par Godot, et des replays faits des seules images confirmées. Le vrai duel entre deux PC reste une vérification à la main de Tom et Hugo.

Sources : `docs/gdd/Equipe outils et jalons.pdf` (jalon 3), `docs/gdd/Fiches du prototype.pdf` (« Duel au sabre », pages 4 à 6, seule source des règles), `docs/gdd/Etude game feel.pdf`, `docs/guide-de-style.md` (« Duel au sabre », « Coups, touches et morts »), `docs/recherches-2026-12.md`, ADR 0002, 0006, 0007, 0008, et les ADR 0009 à 0012 écrits avec cette spec, au statut « Proposé ».

Vocabulaire : celui de la spec 002 (pas, image, somme, entrées tirées). Une **image confirmée** est une image dont GGRS a reçu les entrées de tous les joueurs. Un **tour** du transport en mémoire est un appel d'`advance` de chacune des deux sessions. Le signe **(H)** marque un choix provisoire, le plus simple, pris parce que la fiche ne tranche pas ; chacun est listé dans `docs/decisions-jour.md` avec son alternative.

### Convention : compter les images du Sabre

L'image 1 d'une action est le pas où elle se déclenche (spec 001). Tous les exemples partent d'un événement au pas 100.

- **Attaque** pressée au pas 100 : préparation aux pas 100 à 108 (9), coup actif aux pas 109 à 111 (3), récupération aux pas 112 à 126 (15), état neutre au pas 127.
- **Feinte** : attaque pressée au pas 100, garde changée au pas 104. Il restait 5 pas de préparation (104 à 108) ; il en reste 11 : préparation jusqu'au pas 114, coup actif aux pas 115 à 117, à l'autre niveau. `action_since` vaut 104.
- **Parade** pressée au pas 100 : fenêtre aux pas 100 à 113 (14 ; Tom, 25/12/2026, (P) à confirmer par Hugo ; alternative 9 ; 7 avant, pas 100 à 106). Ratée : vulnérable aux pas 114 à 131 (18), état neutre au pas 132. Réussie au pas 103 : le défenseur est neutre au pas 104, l'attaquant est désarmé aux pas 104 à 127 (24) et neutre au pas 128.
- **Choc** au pas 100 : les deux sont en récupération aux pas 101 à 115 (15), neutres au pas 116.
- **Dash** déclenché au pas 100 : dash aux pas 100 à 108, temps mort aux pas 109 à 114 (6). Si un dash-saut met fin au dash au pas 104, le temps mort couvre les pas 105 à 110 : il commence au pas qui suit le dernier pas de dash.
- **Début du match** : neutre aux pas 1 à 24, combat à partir du pas 25 (Hugo, 20/12, réponse 87).
- **Touche** au pas 100 qui ne finit pas la manche : arrêt sur image aux pas 101 à 104 (4). Au pas 105, les deux joueurs sont replacés ; neutre aux pas 105 à 128 (24) ; combat au pas 129.
- **Touche** au pas 100 qui finit la manche : même arrêt sur image. Au pas 105, la manche est comptée, les touches reviennent à 3, le chrono à 2 700, `round` augmente ; neutre aux pas 105 à 128 ; combat au pas 129.
- **Touche** au pas 100 qui finit le match : même arrêt sur image. Au pas 105, la phase passe à `Over` et `ranking()` se remplit.
- **Fin du chrono** : le chrono passe à 0 à la fin du pas 100, après la résolution des coups de ce pas. S'il y a un gagnant, pas d'arrêt sur image : au pas 101, la manche est comptée et les joueurs replacés ; neutre aux pas 101 à 124 ; combat au pas 125. Si le match est fini, la phase passe à `Over` au pas 101.
- **Manche nulle** : comme une manche finie, mais personne ne marque, `round` n'augmente pas et `last_round_winner` vaut 255.

En phase `HitStop`, `Neutral` ou `Over`, le kit ne tourne pas, les entrées sont ignorées et chaque joueur a `prev_pos = pos` : l'affichage n'a rien à interpoler. Un replacement repart d'un état de joueur neuf (à l'arrêt, recharges à zéro, `prev_pos = pos`), à la place de départ de son emplacement.

## Hors périmètre

- Lobby, code à 6 lettres, invitation, liste d'amis, mise en relation automatique (jalon 6) : chaque joueur donne l'identifiant de l'autre au lancement (ADR 0012).
- Le tournoi à 8, les points de soirée, la pose ou la danse du gagnant entre deux manches, les cosmétiques.
- Reprise d'une partie après une déconnexion déclarée, y compris en relançant le jeu ; spectateurs ; plus de 2 joueurs en ligne (jalon 4).
- Toute valeur ou règle du kit de mouvement. Les sommes du bac à sable ne bougent pas, le replay de référence et les replays figés existants ne sont pas réenregistrés.
- `SIM_VERSION` reste à 2 pendant cette spec. Exception écrite à la règle de l'ADR 0002 : les sommes du Sabre bougent aux tâches 1b à 4 sans changer la version, car aucun replay du Sabre n'existe hors des tests avant la tâche 5. À partir de la tâche 5, la procédure de l'ADR 0002 s'applique au Sabre, avec `sabre.sbr` ajouté à sa liste (ADR 0009).
- Toute montée de version. `steamworks` entre en 0.13.1 exactement, dans `sb_net` seulement (ADR 0012). `bincode` 1.3.3 devient une dépendance normale de `sb_net` sans changer de version.
- Sons du Sabre autres qu'un son de touche et un son de parade provisoires ; musique ; écran de remappage ; mode Entraînement.
- Lancer Steam, créer un compte, utiliser un autre identifiant que 480 : jamais dans une tâche automatique.

## Critères de réussite

### Kit et arène (`sb_sim`, ADR 0009)

1. `movement::step` reçoit un `KitTuning` (recharge du dash en pas). Le bac à sable passe 90. Ses sommes ne changent pas : `FROZEN_LONG_RUN`, le replay de référence et les replays figés de `sb_replay` passent sans être réenregistrés.
2. Arène `ArenaId::Sabre` (numéro 2), en px depuis le coin haut gauche, solides de 16 px d'épaisseur : mur gauche de x = 0 à 16, mur droit de x = 1 296 à 1 312, plafond de y = 0 à 16, sol de y = 616 à 632, chacun sur toute la longueur de son côté. L'intérieur fait donc 1 280 × 600 px. `frame` et `bounds` vont de (0, 0) à (1 312, 632). `Arena` ne change pas : son champ `spawn` vaut le milieu du sol (656, 616) ; les deux places de départ du Sabre sont des constantes du module du Sabre. Le bac à sable accepte cette arène comme les autres, et `sb_replay` connaît son numéro (H). Arène de 1 280 × 600 px confirmée (Hugo, 20/12, série 2, n° 8). Cette arène est constante tant que les murs mobiles n'existent pas ; avec eux (spec 009, tâche 2), les murs ne sont plus une arène lue une fois : ils changent au cours de la manche et Godot les lit dans la vue à chaque pas.
3. Dans cette arène, le saut mural marche sur les deux murs et l'accroche marche au plafond (tests avec le kit, depuis le sol).

### Sabre : contrat, entrées, temps mort

4. `Sabre::new(players, seed)` suit la convention de création de l'ADR 0006 et panique si `players` n'est pas 2. Il suit le contrat `MiniGame`. `StepInput`, `PlayerView`, `Pose`, `Arena` et le trait ne changent pas. Les vues `FighterView` et `MatchView` ont les champs de l'ADR 0009.
5. Places de départ : pieds au sol (y = 616), x = 456 pour l'emplacement 0 et x = 856 pour l'emplacement 1, soit 440 et 840 px depuis la face intérieure du mur gauche, à 400 px l'un de l'autre. Le joueur 0 regarde à droite, le joueur 1 à gauche (Hugo, 20/12, série 2, n° 8 : départ à 400 px l'un de l'autre, face à face, confirmés).
6. Le kit complet s'applique à chaque combattant en phase de combat (course, sauts, saut mural, accroche, glissade), avec une recharge du dash de 60 images. Les stickmen se traversent (Hugo, 20/12, réponse 82). La glissade au sol reste active (Hugo, 20/12, réponses 99 et 104).
7. Défense pressée avec une direction horizontale (diagonales comprises, Hugo, 20/12, réponse 84) est un dash du kit. Défense pressée sans direction horizontale n'est jamais donnée au kit.
8. Temps mort du dash : 6 images à partir du pas qui suit le dernier pas de dash (convention). Pendant ce temps, le kit reçoit l'entrée vide, et le combattant ne peut ni lancer une attaque, ni parer, ni dasher, ni bloquer (Hugo, 20/12, réponse 84 : le temps mort bloque tout). Une attaque déjà lancée continue. Le temps mort est un compteur à part (`dash_rest_left`), pas une valeur de `FighterAction`.
9. État du Sabre : 4 096 octets au plus, clonable, tout dans la somme de contrôle (ADR 0002). Mêmes graine et entrées : mêmes sommes à chaque pas, sous Windows et Linux, en debug et en release.
10. `sb_replay` connaît le jeu numéro 1 (Sabre, options vides). Un replay du Sabre s'écrit, se relit et se rejoue à l'identique. Refus de contenu ajoutés, chacun avec son test : options non vides pour le Sabre (erreur existante de longueur d'options, à sa place existante, donc avant le nombre de joueurs) ; nombre de joueurs qui n'est pas celui du jeu (nouvelle erreur, qui donne le jeu, le nombre attendu et le nombre lu), contrôlé après « nombre de joueurs hors de 1 à 8 ». Les mêmes refus valent à l'enregistrement et à la création du jeu. `replay-check` affiche le jeu.

### Sabre : garde, attaque, bloc, touche

11. Garde : basse tant que Bas est tenu, haute sinon (H). Le changement est immédiat.
12. Attaque : Action pressée en état neutre, hors temps mort, lance la préparation, le coup actif et la récupération de la convention. Possible au sol et en l'air. Le déplacement reste libre pendant l'attaque (Hugo, 20/12, série 2, n° 6 : confirmé). Action pressée dans un autre état est ignorée, sans mémoire (H).
13. Feinte : chaque changement de garde pendant la préparation ajoute 6 images à la préparation restante et fait repartir `action_since` (convention) ; l'attaque frappera au niveau de la garde du premier pas actif. Pas de limite au nombre de feintes (H).
14. Niveau du coup : celui de la garde au premier pas actif, gardé pour les 3 pas (H).
15. Zone de coup, pendant les pas actifs : rectangle de 110 px de large devant le combattant, à partir du milieu de son corps, du côté où il regarde (`facing` du kit, H). En hauteur, la moitié haute de la boîte debout pour un coup haut, la moitié basse pour un coup bas, mesurées depuis les pieds de l'attaquant (H). Il y a contact quand la zone chevauche la boîte du corps de l'adversaire (28 × 96, ou 28 × 48 en glissade). Un coup bas passe donc sous un adversaire dont les pieds sont à 48 px ou plus au-dessus de ceux de l'attaquant ; un coup haut touche un joueur en l'air à sa portée ; une attaque lancée en l'air suit l'attaquant (attaque plongeante).
16. Un coup ne donne qu'un contact : après une touche, un bloc, une parade ou un choc, ses pas actifs restants ne font plus rien.
17. Bloc : si le défenseur est en état neutre, hors temps mort, et que sa garde est au niveau du coup, le coup est bloqué, quel que soit le sens où il regarde (H). Le défenseur recule de 120 px dans le sens où regarde l'attaquant (H), d'un coup, par un déplacement qui s'arrête contre un mur ; le reste de l'axe x est remis à 0 et les contacts sont relus (ADR 0002). `blocked_at` prend le pas courant. Un défenseur en préparation, en coup actif, en récupération, désarmé, en parade ratée ou en temps mort ne bloque pas (H).
18. Un joueur repoussé contre un mur par un bloc peut faire un saut mural au pas suivant (règle de la fiche).
19. Touche : sinon, le défenseur perd une touche (`touches_left`, 3 au début d'une manche) et `hit_at` prend le pas courant. Suivent l'arrêt sur image, le replacement aux places de départ et le neutre de la convention (H : la fiche dit « repoussés à 400 px l'un de l'autre »). Les attaques en cours sont annulées.

### Sabre : parade, désarmement, choc

20. Parade : Défense pressée sans direction horizontale, en état neutre, hors temps mort, ouvre la fenêtre de 14 images (Tom, 25/12/2026, (P) à confirmer par Hugo ; alternative 9 ; 7 avant), au sol comme en l'air (H). (Depuis la spec 005, la parade a son bouton et s'ouvre avec ou sans direction ; le regard au moment du coup : spec 005, critères 6 et 6 bis.) Un coup qui donnerait un contact pendant la fenêtre est paré, quel que soit son niveau (H) : l'attaquant est désarmé, `parried_at` du défenseur prend le pas courant, le défenseur redevient neutre au pas suivant.
21. Désarmé : pendant 24 images, le combattant ne peut ni attaquer, ni parer, ni bloquer, et le kit reçoit l'entrée vide : il ne se déplace plus de lui-même (H). Le contre est garanti : une attaque du défenseur pressée au pas qui suit la parade, à portée, touche avant la fin du désarmement.
22. Parade ratée : si la fenêtre (14 images : Tom, 25/12/2026, (P) à confirmer par Hugo ; alternative 9) se ferme sans avoir paré, 18 images vulnérable (durée inchangée, juste après la fenêtre : pas 114 à 131) : ni attaque, ni parade, ni bloc, et **immobile : le joueur ne se déplace pas, ne saute pas et ne dashe pas, comme à Last Stand (Hugo, 20/12, série 2, n° 7 ; change l'ancien « déplacement libre (H) », codé : spec 009, tâche 6)**. Le kit reçoit l'entrée vide, comme pour le désarmement (critère 21) ; en l'air, la gravité continue et le joueur tombe sans contrôle (provisoire (P) : Hugo a dit seulement « immobile, comme à Last Stand » ; même règle que l'étourdi ; question 6 de la spec 009).
23. Deux coups actifs au même pas, dont au moins un donne un contact (H) : au même niveau, c'est un choc. Personne n'est touché, chacun recule de 150 px à l'opposé du sens où il regarde (même déplacement que le bloc ; **Hugo, 20/12, réponse 101 : le recul est une glissade rapide vers l'arrière, pas un déplacement d'un coup, à coder, spec 009**), `clashed_at` prend le pas courant pour les deux, et les deux passent en récupération (convention ; Hugo, 20/12, réponse 86). À des niveaux différents, chaque coup est résolu à part : celui qui donne un contact touche (Hugo, 20/12, réponse 86 : chaque coup est jugé seul). Depuis la spec 005, il n'y a plus qu'un niveau.
24. Ordre de résolution d'un contact : parade, puis choc, puis bloc, puis touche. La résolution traite les deux joueurs en même temps : dans chaque test d'un cas simultané, échanger les deux emplacements (états, positions et entrées) donne exactement le résultat échangé.

### Sabre : manches et match

25. Une manche se gagne en retirant ses 3 touches à l'adversaire. Le match va au premier à 3 manches ; `ranking()` rend alors `[1, 2]` ou `[2, 1]` et la phase passe à `Over` (convention) ; avant, il est vide. Après la fin, `advance` ne fait qu'augmenter le pas (H).
26. Chrono : 2 700 pas par manche, décomptés seulement en phase de combat, donc arrêtés pendant l'arrêt sur image (Hugo, 20/12, réponse 87). À zéro, celui qui a le plus de touches restantes gagne la manche (convention). À égalité, mort subite : plus de chrono, la prochaine touche gagne la manche.
27. Début du match, manche suivante et manche nulle suivent la convention. Deux touches au même pas qui mettent les deux joueurs à 0 touche, ou deux touches au même pas en mort subite : manche nulle, rejouée (H).
28. Un replay figé du Sabre (`crates/sb_replay/tests/data/sabre.sbr`) est rejoué par la CI sous Windows et Linux, en debug et en release. Ses entrées viennent d'un script écrit dans le test ; il contient au moins une touche, un bloc, une parade réussie suivie d'un contre, une parade ratée, un choc, une feinte, une manche gagnée au chrono et une fin de match, ce que le test vérifie dans les vues. Régénération par variable d'environnement, jamais en CI, décrite dans l'en-tête du test et ajoutée à la procédure de `SIM_VERSION` (ADR 0002, commentaire de la constante).

### Session pair à pair (`sb_net`, ADR 0010)

29. Transport en mémoire : deux bouts dans un même processus, retard compté en tours, perte et désordre tirés d'une graine. Sans retard ni perte, tout message envoyé arrive au tour suivant.
30. Deux `DuelSession` sur le bac à sable à 2 joueurs, reliées par le transport en mémoire, se synchronisent puis jouent 3 600 pas d'entrées tirées avec un délai d'entrée de 2 images et 8 images de prédiction : retard de 0, 3 et 6 tours sans perte, dans l'arène et sur la piste ; et retard de 3 tours avec 10 % de perte, dans l'arène. La durée totale du test est notée dans la PR.
31. Vraies prédictions fausses : avec un retard de 3 tours ou plus, chaque session a chargé un état sauvegardé et rejoué des pas au moins une fois, et le test compte ces rollbacks. Il vérifie qu'au moins une somme a changé entre le premier passage d'un pas et son passage confirmé, sinon il ne prouve rien.
32. Après chaque combinaison, pour chaque pas confirmé des deux côtés, les deux sessions ont la même somme, et c'est celle d'une partie jouée d'une traite avec les entrées confirmées.
33. `advance` rend ce qui s'est passé : si un nouveau pas a été simulé, combien de pas ont été rejoués (possible même sans nouveau pas), et si l'entrée locale a été prise par GGRS (ADR 0010). Fenêtre de prédiction pleine : aucun nouveau pas, aucune erreur ; l'entrée locale n'est prise qu'une fois pour l'image bloquée, et le test vérifie qu'aucun appui (`pressed`) n'est perdu ni doublé.
34. `take_confirmed()` rend chaque pas confirmé une seule fois, dans l'ordre, sans trou, avec ses entrées et sa somme (mécanisme : ADR 0010). Les suites (entrées, somme) des deux bouts sont égales sur leur partie commune. Enregistrées par `sb_replay` jusqu'au même pas, elles donnent deux fichiers égaux octet pour octet, qui se rejouent à l'identique. Un enregistrement fait au premier passage du même match, lui, ne se rejoue pas à l'identique : le test le montre.
35. Reprise : quand un bout cesse de recevoir puis reçoit de nouveau avant le délai de déconnexion, la partie reprend et les sommes restent égales des deux côtés.
36. Déconnexion : avec des délais raccourcis par le test, l'état passe à « interrompu » (avec le temps restant) puis « déconnecté », et le jeu n'avance plus. En jeu, le délai est de 60 s (fiche).
37. Désynchronisation : un jeu fautif écrit exprès dans les tests (résultat qui dépend du bout) fait passer les deux sessions à « désynchronisé », et le jeu n'avance plus.
38. `ping_ms()` ne rend rien pendant la première seconde (GGRS n'a pas encore de mesure), puis une valeur : le test attend le temps réel nécessaire, et avec le transport en mémoire sans retard elle est sous 50 ms. `skip_frames()` relaie le conseil d'attente de GGRS ; le test le provoque en laissant un bout avancer seul jusqu'à la fenêtre pleine.
39. Transport UDP local : deux sessions reliées par `127.0.0.1` dans un même processus de test jouent 600 pas avec les vérifications du critère 32. Un paquet illisible ou d'un expéditeur inconnu est ignoré sans panique. Un port déjà pris rend une erreur.
40. Sabre sous GGRS : le test de synchronisation (`SyncTestSession`, `check_distance` de 2 et de 7, délai de 0 et de 2) passe sur 3 600 pas d'entrées tirées, et le test vérifie dans les vues qu'elles ont déclenché des attaques, des parades, des dashs et des touches ; deux `DuelSession` en mémoire (retard de 3 tours, perte de 10 %) jouent un match de Sabre jusqu'à `Over` avec les vérifications des critères 31, 32 et 34.
41. Coût : un rollback complet du Sabre (1 chargement, 8 sauvegardes, 9 pas) reste sous la limite de 2 ms de la spec 002, mesuré par le même test.

### Rollback dans le jeu (`sb_godot`, ADR 0011)

42. Le pont héberge un jeu de `sb_replay::Game`. F4 (H) lance un Sabre local : le joueur 1 est aux commandes, le joueur 2 reçoit l'entrée vide ; F4 de nouveau revient au bac à sable. L'arène du Sabre et les deux stickmen, en cyan et en bleu (ADR 0005), sont dessinés. F2, F5 et F6 marchent comme avant dans le bac à sable ; F5 et F6 marchent aussi au Sabre local ; F2 y est refusé avec un message.
43. Affichage du Sabre, d'après le guide de style : sabre dessiné selon la garde et l'action (garde haute et basse, préparations, frappe, parade, désarmé, parade ratée, attaque plongeante), barre de 3 segments au-dessus de chaque joueur, manches gagnées, chrono, flash blanc d'une image sur le joueur touché, trait de recharge du dash rempli d'après `dash_cooldown_max`, texte de fin de match. Le rouge-orangé et le jaune ne servent pas à ces éléments. Aucune règle côté Godot : les scripts ne lisent que les vues.
44. Boucle en ligne du pont, testée sans Godot avec le transport en mémoire : pas fixe, 5 pas rattrapés au plus par image, arrêt sur panique, conseil d'attente appliqué, appui gardé tant que GGRS n'a pas pris l'entrée (critère 33). En attente (synchronisation, fenêtre pleine), rien n'avance et l'état d'attente est exposé.
45. Duel sur la boucle locale : lancé avec `--duel=udp --slot=<0|1> --local=<adresse:port> --peer=<adresse:port>` (H) après `--`, le jeu ouvre un Sabre sous `DuelSession`, avec une graine fixe écrite dans une constante du pont (H). Sans ces arguments, rien ne change. Un argument invalide ou un port déjà pris : refus au lancement, sans arène, avec un message qui reste (critère 59). F2, F4 et F6 sont refusés pendant un duel, avec un message.
46. Test sans affichage, dans `godot-smoke.sh` : un seul processus Godot crée deux hôtes reliés par UDP sur `127.0.0.1` et leur donne des entrées différentes pendant 600 pas. Pour provoquer des prédictions, l'hôte B n'avance qu'une image sur deux pendant 60 images, deux fois dans le test. Le test vérifie que les deux hôtes ont la même somme à chaque pas confirmé et que l'hôte A a compté au moins un rollback.
47. Replays en ligne : pendant un duel, l'enregistrement ne reçoit que les pas de `take_confirmed()`. F5 écrit un fichier qui passe `replay-check` ; pendant la synchronisation, F5 n'écrit rien et le dit. Dans le test du critère 46, les enregistrements des deux hôtes, arrêtés au même pas, donnent deux fichiers égaux.
48. Ping : affiché en permanence pendant un duel, en millisecondes (aller-retour mesuré par GGRS), mis à jour au moins une fois par seconde ; « — » tant qu'il n'est pas connu, « < 1 ms » pour une mesure nulle. Au-dessus de 150 ms, un avertissement s'affiche en jeu, dès la première mesure (corrigé à la tâche 13 : GGRS ne mesure rien pendant la synchronisation, l'avertissement « avant le match » de la fiche attend le lobby du jalon 6).
49. Interruption : un texte annonce la pause et le temps restant avant le forfait. Déconnexion déclarée : texte de victoire par forfait pour le joueur resté, la partie ne repart pas (H : le forfait est annoncé par le pont de chaque côté resté en ligne, pas par `ranking()`). Désynchronisation ou erreur de rollback : écran d'erreur, comme pour une panique.
50. Lissage des corrections (ADR 0011) : après un appel qui a rejoué des pas, l'écart entre la position affichée et la nouvelle position devient un décalage d'affichage qui retombe à zéro en 6 images, sauf au-delà de 96 px. Testé en fonctions pures : décalage initial, valeur à chaque image, retour exact à zéro, cas sans lissage.
51. Signaux ponctuels (ADR 0011) : en ligne, un son déjà joué n'est pas rejoué quand son numéro de pas avance de 8 pas ou moins ; au-delà, il est rejoué ; un signal jamais joué part toujours, quel que soit son numéro. Hors ligne, la règle de l'ADR 0006 ne change pas. Testé sans Godot pour le dash refusé, la touche et la parade.

### Steam (`sb_net`, ADR 0012)

52. `steamworks = "=0.13.1"` est une dépendance optionnelle de `sb_net` seulement, derrière la feature `steam`. Sans la feature, rien ne lie Steam : `cargo test --workspace` et `godot-smoke.sh` passent sans bibliothèque Steam. Le diff de `Cargo.lock` ne contient que des ajouts ; si une entrée déjà verrouillée devait changer de version, la tâche s'arrête et le note dans `docs/decisions-jour.md`. La tâche commence par relire l'API de la crate téléchargée contre l'ADR 0012 et note tout écart.
53. Avec la feature, `sb_net` compile et passe Clippy sous Windows et Linux ; une étape ajoutée à la CI le vérifie, sans rien exécuter. La tâche 16 y ajoute `sb_godot` avec sa feature. Aucune étape existante n'est retirée ni modifiée.
54. Le transport Steam suit l'ADR 0012 : identifiant 480 dans une constante, envoi non fiable, demandes de session acceptées du seul adversaire attendu, `run_callbacks` à chaque `poll`. La partie pure (emplacement d'après les deux identifiants, graine du match, découpage des octets) est testée sans Steam et sans la feature. Si Steam n'est pas lancé, l'initialisation rend une erreur lisible, sans panique.
55. Le jeu lancé avec `--duel=steam --peer=<identifiant Steam 64 bits>` (H), compilé avec la feature, ouvre un Sabre sous `DuelSession` par Steam et affiche l'identifiant Steam du joueur local. Sans la feature, cet argument affiche un message qui dit comment compiler ; Steam non lancé affiche un message aussi. Dans les deux cas, pas d'arène (critère 59). Un script (`scripts/steam/`) copie la bibliothèque Steam à côté du pont.
56. Vérification à la main, jamais déclarée faite par une tâche : un test `#[ignore]` marqué « à la main » initialise Steam et affiche l'identifiant du joueur ; `docs/duel-a-la-main.md` décrit pas à pas le duel entre deux PC (compilation, copie de la bibliothèque, identifiants, lancement, ce qu'il faut regarder).

### Même version des deux côtés (ajouté le 25 décembre 2026)

> **Statut** (critères 58 et 59, tâches 17 et 18) : validé par le producteur à la place de Tom (25/12/2026), à relire par Hugo.

58. Deux machines n'entrent en duel, en UDP comme par Steam, que si elles ont la même carte de partie, celle du groupe (spec 006, tâche 20) : protocole (`PROTOCOL`), version des règles (`SIM_VERSION`), jeu, nombre de joueurs, graine. Sinon, aucun pas n'est joué, la session s'arrête sur `NetError::OtherMatch` des deux côtés, et chaque joueur lit un texte qui dit quoi faire. Pour une version différente (P) : « Duel refusé : ton adversaire a les règles 9, toi les 10. Mets le jeu à jour sur les deux PC, puis relance le duel. » (sans les numéros quand ils ne sont pas connus). Avec la même carte, rien ne change en jeu : mêmes entrées, mêmes sommes, aucun octet de plus après la poignée de main. **Limite** : une version sortie avant ce critère n'a pas de carte et n'en lit pas. Face à elle, seul le joueur à jour lit le message ; l'autre reste sur « Synchronisation ». De même, si les paquets de refus se perdent tous, l'autre joueur reste sur « Synchronisation » sans explication, même entre deux versions à jour, jusqu'à ce que son adversaire relance. Le pont le dit par `online_refused()` : vrai si la partie en ligne s'est arrêtée sur une erreur sans qu'aucun pas ait été demandé au jeu, en duel comme en groupe ; le texte est celui de `failure_message()`.
59. Donner son propre identifiant Steam comme adversaire (vu par Tom en jouant, 25/12) : aucun duel, **aucune arène**, et un message qui reste à l'écran : « C'est ton propre identifiant Steam : il faut celui de l'autre joueur. » (P ; au tutoiement, spec 008, réponse 60). Par le menu, l'écran du duel reste ouvert avec ce message. Par argument de lancement, la règle vaut pour **toute** partie en ligne refusée, duel ou groupe, en UDP comme par Steam, quelle que soit la raison (P) : aucune arène, ni partie locale derrière, et un message qui reste, à l'écran et dans la console. Il y a deux moments de refus :
    - **Au lancement** (argument manquant ou illisible, propre identifiant, port déjà pris, Steam non lancé, jeu compilé sans Steam) : le pont rend `ok` faux, le texte est le `message` du dictionnaire. Une valeur manquante ou inconnue de `--duel` ou `--room`, que `main.gd` refuse lui-même, suit la même règle. Préfixes (P) : « Duel refusé : » et « Partie en ligne refusée : ». `main.gd` ne montre ni arène, ni stickman, ni affichage de partie, n'avance pas la simulation (donc pas d'écran de panique), et ignore F1 à F8 (F11 reste).
    - **À la synchronisation** (versions différentes, autre partie, délai de synchronisation du groupe dépassé) : `online_refused()` devient vrai (critère 58), le texte est celui de `failure_message()`. Même écran qu'au lancement : l'arène déjà ouverte se ferme, le texte s'affiche tel quel, sans préfixe ajouté ni « La simulation s'est arrêtée sur une erreur… Relancez le jeu. ». `main.gd` garde son `SimDisplay` : le menu et les tests y lisent l'état. Cela vaut aussi pour une partie lancée par le menu, qui garde en plus son invite de retour (spec 008, critère 31). Une panique pendant la synchronisation rend aussi `online_refused()` vrai : même écran, avec son propre texte (P). Un duel sans réponse n'a pas de délai : il reste sur « Synchronisation ». Un refus à la synchronisation commence par « Duel refusé : » pour le duel au Sabre et par « Partie en ligne refusée : » pour une partie de groupe, même à 2 joueurs (le jeu décide, pas le nombre de joueurs) ; « Erreur du duel en ligne » et « Erreur de la partie en ligne » ne restent que pour une erreur en cours de partie. Aucun texte de refus ne parle d'un argument de lancement ; les détails de développeur vont à la console. Une panique pendant la synchronisation dit : « … : le jeu a rencontré une erreur. Ferme-le, puis relance-le. » (P). Par le menu, titre, message et bouton « Retour au menu » sont groupés au centre.

    Ne sont pas des refus et ne changent pas : `--duel=steam` ou `--room=steam` seuls, qui donnent l'identifiant Steam du joueur, et une erreur en cours de partie (désynchronisation, coupure).

### Outillage

57. `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, les garde-fous de `sb_sim` et `godot-smoke.sh` passent à chaque PR, sous Windows et Linux.

## Cas limites

| Cas | Comportement attendu | Vérifié par |
|---|---|---|
| Action et Défense pressées au même pas, en état neutre | L'attaque part, la parade est ignorée (H) | Test `sb_sim` |
| Défense pressée avec une direction horizontale pendant la recharge du dash | Refus du kit (`dash_early_at`), pas de parade | Test `sb_sim` |
| Dash pendant une attaque | L'attaque continue pendant le dash et le temps mort (H) | Test `sb_sim` |
| Bloc ou choc contre un mur | Le déplacement s'arrête au contact, le reste est perdu | Test `sb_sim` |
| Les deux joueurs au même x, bloc ou choc | Le sens du recul vient du regard (critères 17 et 23), jamais des positions | Test `sb_sim` |
| Coup qui touche au dernier pas du chrono | La touche compte, puis le chrono est jugé | Test `sb_sim` |
| Deux parades face à face, aucun coup | Deux parades ratées | Test `sb_sim` |
| Sortie des limites de l'arène | Impossible (arène fermée) ; si elle arrive, retour à la place de départ du joueur | Test `sb_sim` avec un état placé à la main |
| `Sabre` avancé avec un nombre d'entrées différent de 2 | Panique, comme le bac à sable | Test `sb_sim` |
| Entrée d'un joueur au statut `Disconnected` | Entrée vide (ADR 0007) ; la session est déjà arrêtée | Test `sb_net` existant |
| Message réseau d'une adresse inconnue, ou illisible | Ignoré | Test `sb_net` (critère 39) |
| Les deux bouts lancés avec le même emplacement | GGRS ne le voit pas à la synchronisation : la partie finit en désynchronisation (écran d'erreur) ou reste en attente ; jamais de panique | À la main |
| Port UDP déjà pris | Message qui reste, pas d'arène (critère 59) | Test `sb_net` pour l'erreur ; message à la main |
| F2, F4 ou F6 pendant un duel en ligne | Refusés, avec un message | Test du pont sans Godot |
| F5 pendant la synchronisation | Rien n'est écrit, un message le dit | Test du pont sans Godot |
| Fin de match en ligne | Le texte de fin reste ; la session continue d'échanger jusqu'à la fermeture | À la main |
| Fenêtre sans focus pendant un duel | Les entrées sont relâchées (spec 001) ; la session continue | À la main |
| Steam non lancé, feature active | Message qui reste, pas d'arène (critère 59) | À la main |
| Duel entre deux versions différentes (protocole ou règles) | Refusé des deux côtés avant le premier pas, avec le texte du critère 58 | Test `sb_net` et du pont, en UDP ; par Steam, à la main |
| Duel contre une version sans carte (d'avant le critère 58) | Refusé du côté à jour ; l'autre reste en synchronisation, jamais en jeu | Test `sb_net` |
| Un joueur relance le duel pendant que l'autre est encore dans la partie d'avant | Les messages de la partie d'avant sont jetés ; avec la même carte, il attend, puis joue quand l'autre relance aussi | Test `sb_net` |

## Tests attendus

- **Unitaires**, `crates/sb_sim` : un test par critère de 1 à 27 et par cas limite de simulation, chaque fenêtre testée à sa dernière image valable et à la suivante avec les numéros de pas de la convention, règles horizontales testées dans les deux sens, et les tests d'échange du critère 24.
- **Déterminisme**, `crates/sb_sim/tests/` : Sabre sur 3 600 pas d'entrées tirées, deux exécutions identiques, clone au milieu puis reprise ; et une partie longue de 10 800 pas qui enchaîne plusieurs matchs (il faut 2 700 pas de combat dans une manche pour une fin au chrono), dont les sommes sont figées à la tâche 4 (`FROZEN_SABRE_RUN`) et qui traverse chaque règle, compteurs à l'appui ; les tests du bac à sable ne changent pas.
- **Replays**, `crates/sb_replay` : critères 10 et 28.
- **Session**, `crates/sb_net/tests/` : critères 29 à 41. Ce sont les tests principaux du jalon ; la CI les lance en debug et en release.
- **Pont**, `crates/sb_godot` : critères 44, 47, 50 et 51 et les cas limites marqués « test du pont », en fonctions pures ou avec le transport en mémoire, sans Godot.
- **Godot sans affichage**, `godot-smoke.sh` : critères 42, 45, 46 et 47.
- **À la main** (Tom, puis Tom et Hugo) : l'affichage du Sabre (43), deux fenêtres sur un PC en UDP (45, 48 à 51), les cas limites marqués « à la main », puis le duel entre deux PC par Steam (55, 56). Aucune tâche ne les déclare vérifiés.

## Découpage

| # | Tâche | Agent | Dépend de | Taille (≤ 1/2 journée) | Vérification |
|---|---|---|---|---|---|
| 1a | `KitTuning` dans le kit, arène du Sabre | `sim-dev` | — | 1/4 j | 1 à 3 |
| 1b | Sabre : module `games/`, deux combattants qui bougent, entrées filtrées, temps mort du dash, phases et vues complètes (début du match, valeurs neutres ailleurs), somme, jeu numéro 1 dans `sb_replay` | `sim-dev` | 1a | 1/2 j | 4 à 10 |
| 2 | Garde, attaque, feinte, zone de coup, bloc, touche, arrêt sur image, replacement | `sim-dev` | 1b | 1/2 j | 11 à 19 |
| 3 | Parade, désarmement, parade ratée, choc, ordre de résolution, échange des emplacements | `sim-dev` | 2 | 1/2 j | 20 à 24 |
| 4 | Manches, chrono, mort subite, fin de match, classement, test de déterminisme long | `sim-dev` | 3 | 1/2 j | 25 à 27, 9 |
| 5 | Replay figé du Sabre et son test, procédure de `SIM_VERSION` | `sim-dev` (`sb_replay`, plus un commentaire dans `sb_sim` et l'ADR 0002) | 4 | 1/4 j | 28 |
| 6 | Transport en mémoire et `DuelSession` sur le bac à sable, vraies prédictions fausses, résultat d'`advance` | `net-dev` | — | 1/2 j | 29 à 33 |
| 7a | Pas confirmés et replays en ligne | `net-dev` | 6 | 1/2 j | 34 |
| 7b | Reprise, interruption, déconnexion, désynchronisation, ping, conseil d'attente | `net-dev` | 7a | 1/2 j | 35 à 38 |
| 8 | Transport UDP local | `net-dev` | 7b | 1/4 j | 39 |
| 9 | Sabre sous GGRS : test de synchronisation, match entier en pair à pair, coût | `net-dev` | 4, 8 | 1/2 j | 40, 41 |
| 10 | Pont générique sur `sb_replay::Game`, Sabre local (F4), arène et deux stickmen | `godot-dev` | 1b | 1/2 j | 42 |
| 11 | Affichage du Sabre : sabre, gardes, actions, barres, manches, chrono, flash | `godot-dev` | 10 | 1/2 j | 43 |
| 12a | Boucle en ligne du pont sur le transport en mémoire (`sb_godot` dépend de `sb_net`) | `godot-dev` | 7b, 11 | 1/2 j | 44 |
| 12b | Arguments de lancement, duel en UDP, test à deux hôtes dans Godot | `godot-dev` | 8, 12a | 1/2 j | 45, 46 |
| 13 | Replays des pas confirmés en jeu, ping, textes de pause, de forfait et d'erreur | `godot-dev` | 12b | 1/2 j | 47 à 49 |
| 14 | Lissage des corrections et signaux ponctuels sous rollback | `godot-dev` | 13 | 1/2 j | 50, 51 |
| 15 | Transport Steam derrière la feature `steam`, étape de CI ajoutée | `net-dev` | 9 | 1/2 j | 52 à 54 |
| 16 | Duel par Steam dans le jeu, script de copie, marche à suivre à la main | `godot-dev` | 14, 15 | 1/2 j | 55, 56 |
| 17 | Même version des deux côtés : la carte de partie du groupe, posée aussi sur le duel, UDP et Steam, et son texte. Commence par un test qui montre deux versions différentes entrer en duel. Ni `PROTOCOL` ni `SIM_VERSION` ne changent | `net-dev` | 16, spec 006 tâche 20 | 1/4 j | 58, texte du 59 |
| 18 | Partie en ligne refusée, au lancement par argument ou à la synchronisation : le message reste, pas d'arène | `godot-dev` | 17 pour le texte seulement | 1/4 j | 59 |

Trois files qui ne touchent pas les mêmes fichiers : simulation (1a à 5), réseau (6 à 9, puis 15), Godot (10 à 14, puis 16). Dans une file, les tâches se suivent. `Cargo.toml` et `Cargo.lock` sont touchés par les tâches 8 (`bincode` en dépendance normale : la tâche 6 n'en a pas eu besoin, le transport en mémoire porte les messages sans les sérialiser), 12a (`sb_godot` dépend de `sb_net`), 15 (`steamworks`) et 16 (feature de `sb_godot`) : ces PR sont fusionnées l'une après l'autre, chacune repartant de `main` à jour. Chaque tâche a sa branche et sa PR, relue par le `reviewer` ; le critère 57 vaut pour toutes. Les PR des tâches 6 à 9 et 12a à 16 touchent au rollback ou au réseau : relecture à 3 relecteurs (`SWARM.md`, moment 2). Les tâches 15 et 16 sont fusionnées derrière le test « à la main » du critère 56 : le jalon n'est « fini » qu'après le duel réel.

## Questions pour Hugo

Aucune ne bloque le code : chaque point est codé au plus simple, marqué (H), et listé dans `docs/decisions-jour.md` avec son alternative.

**Hugo a répondu à toutes le 20 décembre 2026** (`docs/questions/2026-12-20-reponses-hugo.md`, réponses 26, 33, 82 à 87 et 99 à 103). Les règles à jour du Sabre sont dans `docs/fiche-sabre.md`.

- Les deux stickmen se traversent-ils, ou se bloquent-ils ?
  **Réponse de Hugo (20/12, n° 82)** : ils se traversent.
- Garde : Bas tenu pour la garde basse, ou Haut et Bas qui basculent une garde qui reste ? La glissade au sol (Bas en courant) reste-t-elle au Sabre ?
  **Réponse de Hugo (20/12, n° 99)** : dépassé. Il n'y a plus qu'une garde, et la glissade est gardée au Sabre.
- « Devant soi » : la zone de coup suit le regard du kit, donc reculer retourne le joueur et son sabre. Faut-il un regard verrouillé sur l'adversaire ?
  **Réponse de Hugo (20/12, n° 83)** : pas de regard verrouillé (« bizarre pour se déplacer ») : reculer retourne le joueur et son sabre.
- Dash : les diagonales comptent-elles comme « gauche/droite » ? Que bloque exactement le temps mort de 6 images ?
  **Réponse de Hugo (20/12, n° 84)** : une diagonale compte comme un dash dans la direction horizontale tenue. Le temps mort de 6 pas (0,1 s) bloque tout : attaque, parade et nouveau dash.
- Feinte : « + 6 images » s'ajoute au reste de la préparation, ou la préparation repart ? Combien de feintes par attaque ?
  **Réponse de Hugo (20/12, n° 100)** : dépassé. Il n'y a plus de changement de garde, donc plus de feinte.
- Zone de coup : d'où partent les 110 px, et quelle hauteur couvre chaque niveau ?
  **Réponse de Hugo (20/12, n° 85)** : 110 px à partir du milieu du corps, sur la moitié haute du corps. Un joueur en glissade passe dessous.
- Bloc : faut-il faire face à l'attaquant ? Bloque-t-on pendant sa propre attaque ? Les reculs de 120 et 150 px sont-ils immédiats ou une vitesse, et dans quel sens ?
  **Réponse de Hugo (20/12, n° 101)** : dépassé pour le bloc, qui n'existe plus. Le recul du choc est de 150 px, en glissade rapide vers l'arrière de chacun (une vitesse, pas un déplacement immédiat).
- Choc : faut-il qu'un des deux coups porte ? Que deviennent les deux joueurs ensuite ? À des niveaux différents, les deux sont-ils touchés même hors de portée ?
  **Réponse de Hugo (20/12, n° 86)** : il y a choc si au moins un des deux coups touche. Les deux joueurs passent en récupération. Chaque coup est jugé seul.
- Parade : pare-t-elle les deux niveaux ? En l'air ? Le joueur désarmé est-il immobile (choix fait ici, pour garantir le contre) ? Peut-on bouger après une parade ratée ?
  **Réponse de Hugo (20/12, n° 102)** : dépassé. Il n'y a plus de niveaux, et l'attaquant paré est figé 0,5 s (réponse 89, spec 005).
- Après une touche : replacés aux places de départ, ou écartés de 400 px autour de l'endroit de la touche ?
  **Réponse de Hugo (20/12, n° 103)** : dépassé. Aucun replacement après une touche : le joueur touché est invincible 0,5 s et la manche continue.
- Double touche qui finit la manche pour les deux, durée du neutre au début du match et entre deux manches, chrono pendant l'arrêt sur image.
  **Réponse de Hugo (20/12, n° 87)** : 0,4 s (24 pas) de calme au début du match et entre deux manches. Le chrono de la manche s'arrête pendant l'arrêt sur image. (La double touche ne peut plus arriver depuis la spec 005.)
- Déconnexion : la fiche dit pause puis forfait à 60 s « s'il ne revient pas ». Ici la pause est l'arrêt de la partie des deux côtés, la partie reprend seule si le réseau revient avant 60 s, et chaque joueur resté en ligne voit sa victoire par forfait à 60 s ; relancer le jeu ne permet pas de revenir. Suffisant pour le prototype ?
  **Réponse de Hugo (20/12, n° 33)** : oui, une pause de 60 s puis un forfait suffisent pour le prototype. Quitter volontairement par le menu est en revanche un forfait immédiat, après confirmation (réponse 59, spec 008).
- Avertissement de ping au-dessus de 150 ms : où, tant qu'il n'y a pas de lobby ?
  **Réponse de Hugo (20/12, n° 26)** : en haut à droite pendant le jeu (là où il est aujourd'hui), puis aussi dans le salon quand il existera.

Points marqués (H) confirmés dans la série 2 (`docs/questions/2026-12-20-reponses-hugo-serie2.md`) :

- Le déplacement est-il libre pendant sa propre attaque (critère 12) ?
  **Réponse de Hugo (20/12, série 2, n° 6)** : oui, on garde le déplacement libre pendant sa propre attaque.
- Le joueur peut-il bouger pendant une parade ratée (critère 22) ?
  **Réponse de Hugo (20/12, série 2, n° 7)** : non, il est immobile pendant une parade ratée, comme à Last Stand. Changement de règle, codé (spec 009, tâche 6).
- Arène et places de départ (critères 2 et 5) ?
  **Réponse de Hugo (20/12, série 2, n° 8)** : arène de 1 280 × 600 px, départ à 400 px, face à face. Confirmé.

## Questions pour Tom

- Valider ou corriger les ADR 0009 à 0012, écrits en autonomie et laissés au statut « Proposé ». Les ADR 0007 et 0008 le sont toujours aussi.
- `SIM_VERSION` : une seule version pour tous les jeux veut dire qu'une règle du Sabre changée par Hugo oblige à réenregistrer aussi les fichiers du bac à sable (leurs sommes ne bougent pas, mais ils portent la version). Garder cela, ou passer à une version par jeu (ADR 0008 à revoir) ?
- Steam derrière une feature de compilation (ADR 0012) : c'est ce qui laisse la CI et les tests sans bibliothèque Steam. D'accord ?
- Mise en relation par identifiant Steam donné au lancement, en attendant le lobby du jalon 6 : d'accord ?
- Valeurs du lissage (6 images, 96 px) et de la règle des sons (8 pas) : à régler au premier duel.
- Cette spec n'a pas été validée par Tom avant le découpage : il a demandé le 18 décembre 2026 de l'enchaîner en autonomie, après relecture par le `reviewer` contre les ADR 0002, 0006, 0007 et 0008. Les points de cette relecture (4 bloquants, 16 à corriger, 6 mineurs) sont intégrés ici et dans les ADR 0009 à 0012.

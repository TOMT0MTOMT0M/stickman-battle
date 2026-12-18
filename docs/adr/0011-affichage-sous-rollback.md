# 0011 — Boucle du jeu et affichage sous rollback (`sb_godot`)

- Statut : Proposé (écrit en autonomie le 18 décembre 2026, à valider par Tom)
- Date : 2026-12-18
- Décideurs : Tom (tech lead)

## Contexte

Jusqu'au jalon 2, la boucle de `sb_godot` avance un `Sandbox` sans réseau. Le jalon 3 y met le rollback. L'ADR 0006 a laissé deux risques ouverts, repoussés par la spec 002 : après une correction, le stickman peut sauter d'un coup à l'écran, et le son du dash refusé peut se jouer deux fois si le refus change de pas. L'étude game feel demande des « corrections de rollback lissées ». Aucune règle de jeu ne va côté Godot (ADR 0001).

## Décision

1. **Le pont héberge un jeu de la liste `sb_replay::Game`** (bac à sable ou Sabre), plus seulement un `Sandbox`. Il a deux boucles : la boucle locale du jalon 1, inchangée, et une boucle en ligne qui appelle `DuelSession` (ADR 0010). Les deux gardent le pas fixe de 60 par seconde, les 5 pas rattrapés au plus par image, et l'arrêt sur panique par `catch_unwind` (ADR 0002). `sb_godot` dépend de `sb_net`, jamais de `ggrs` ni de `steamworks`.
2. **Lissage des corrections**, en fonctions pures de `sb_godot` (`smoothing.rs`), testées sans Godot. Après chaque appel qui a rejoué des pas, le pont compare, pour chaque joueur, la position affichée juste avant et la position du nouvel état au même pas. L'écart devient un **décalage d'affichage** ajouté à la position dessinée, qui retombe à zéro en 6 images de simulation (H), de façon linéaire. La simulation n'en sait rien.
   - Pas de lissage si l'écart dépasse 96 px (H, un corps) : c'est une réapparition ou un replacement, on montre la vraie position tout de suite. C'est le seul critère : une réapparition plus courte que 96 px est lissée comme une correction.
   - Le joueur local est lissé comme les autres : au Sabre, un coup de l'adversaire peut le déplacer.
   - Le décalage ne touche que le dessin : la boîte affichée par F1 reste la vraie.
3. **Signaux ponctuels sous rollback.** La règle de l'ADR 0006 (« jouer si le numéro de pas est supérieur au dernier joué ») rejoue un son quand une correction déplace l'événement d'un pas. Nouvelle règle, **en ligne seulement**, pour tout signal porté par un numéro de pas : jouer si aucun numéro n'a encore été joué dans cette partie, ou si le numéro est supérieur au dernier joué **de plus de 8 pas** (la fenêtre de prédiction) ; sinon retenir le nouveau numéro sans rejouer. Un signal qui disparaît après correction n'est pas rattrapé : le son est déjà parti. Hors ligne, il n'y a pas de correction : la règle de l'ADR 0006 s'applique telle quelle.
4. **Les sons et les flashs partent à la prédiction**, pas à la confirmation : attendre l'image confirmée ajouterait le ping à chaque retour.
5. **Boucle en ligne du pont** (`online_loop.rs`, tâche 12a), choix que la spec ne tranche pas :
   - À chaque image : `poll`, puis au plus 5 pas dus par l'horloge existante (`StepClock`). Un `advance` sans pas nouveau (fenêtre de prédiction pleine) arrête l'image : le retard est abandonné, comme en boucle locale. Pendant la synchronisation, l'entrée locale n'est pas lue : les appuis restent chez le lecteur.
   - L'entrée lue pour un `advance` que GGRS n'a pas pris (`input_taken` faux) est gardée, puis fusionnée avec la lecture suivante : tout appui (`pressed`) est conservé, le reste (tenu, directions) vient de la lecture la plus récente. Un appui fait fenêtre pleine part une fois, ni perdu ni doublé.
   - Le conseil d'attente (`skip_frames`) est compté en **pas dus**, pas en images affichées : à 144 Hz, 3 images ne font pas 3 pas. Chaque pas dû ainsi laissé passer ne simule rien ; `poll` continue à chaque image.
   - `take_confirmed` suit chaque `advance`. Les pas rendus sont donnés à l'appelant dans `OnlineFrame::confirmed` et jamais gardés par la boucle (la tâche 13 y branche le replay).
   - Un état final (`Disconnected`, `Desynchronized`, `Failed`) arrête la boucle : plus d'appel à la session, plus de lecture d'entrée, ni panique ni erreur ; `OnlineLoop::status` le dit. Une panique du jeu ou de la lecture de l'entrée supprime la session (`catch_unwind`, ADR 0002) : l'hôte n'a plus de jeu.
   - **Interpolation figée en attente** : tant que la dernière image qui devait un pas n'en a simulé aucun de nouveau (fenêtre pleine, pas laissés passer, état final), `alpha` reste à 1. Sinon l'horloge, qui consomme les pas dus, ferait aller et venir le stickman d'un pas sur un jeu immobile (jusqu'à 60 s en `Interrupted`). Une image sans pas dû garde l'état précédent (144 Hz).
   - **Conseil d'attente conservé** quand l'image s'arrête : ce qui reste du conseil n'est pas perdu, il se consomme aux pas dus suivants.
   - **`waiting`** : une seule définition. Vrai si la dernière image n'a pas pu avancer alors qu'un pas était dû, ou laisse passer des pas : synchronisation, fenêtre pleine, conseil d'attente non épuisé. Faux dès qu'un pas nouveau est simulé, et dans un état final. Exposé à GDScript (`online_waiting()`).
   - **Ce que 12b, 13 et 14 lisent** : les pas confirmés s'accumulent dans la boucle jusqu'à `take_confirmed` (ils survivent à une panique plus tard dans la même image ; l'appelant doit les prendre à chaque image, sinon la liste grossit) ; compte cumulé de pas rejoués, dernière image, ping lu à chaque image. `Desynchronized` porte le pas de la désynchronisation. Tout appel à la session (`poll`, `advance`, `status`) est gardé : une panique supprime la session. En état final, l'entrée locale est lue et jetée à chaque image.
   - **L'hôte** (`Host::start_online`) remplace la partie locale par la boucle en ligne ; le jeu affiché est celui de la session, prédictions et pas rejoués compris. Tant qu'un duel n'est pas dans un état final, `Host::start` refuse (donc F2, F4 et le `start` de Godot, avec un message), et F5 et F6 répondent « indisponible pendant un duel en ligne » (l'enregistrement en ligne est la tâche 13). `SimDisplay` expose `online_status()`, `online_waiting()` et `online_local_slot()` ; le lancement (arguments, UDP) est la tâche 12b.
   - **Lancement du duel en UDP** (`duel.rs`, tâche 12b) : GDScript lit `--duel=udp --slot --local --peer` et passe les trois textes au pont (`SimDisplay.start_duel_udp`), qui vérifie tout. Sont refusés, avec un message qui nomme l'argument : emplacement hors de 0 ou 1, adresse illisible ou sans port, port 0 (l'autre bout ne pourrait pas le connaître), `--local` égal à `--peer`, familles d'adresses différentes, **adresse qui n'est pas de la boucle locale** (`127.0.0.0/8` ou `[::1]`, pour `--local` comme pour `--peer` ; le message renvoie au duel par Steam, ce qui ferme aussi `--local=0.0.0.0:p --peer=127.0.0.1:p`), port déjà pris, relecture ou duel déjà en cours. L'ordre est : arguments, refus de l'hôte, liaison du socket, session, puis seulement `Host::start_online` ; un refus ne laisse ni socket lié ni partie touchée, et le jeu local continue. La graine (`DUEL_SEED`) et les réglages (`DuelSettings::default()`) sont des constantes du pont, donc les mêmes aux deux bouts. Le `PeerId` de l'adversaire est son emplacement.
   - **Test à deux hôtes** (`duel_udp_test.gd`) : un seul processus Godot ; l'hôte A est lancé par les arguments de `main.gd`, l'hôte B par `start_duel_udp`. Les entrées (déplacements, sauts, dashs, attaques) sont déterministes en images, et le test exige au moins une touche. Pour qu'il provoque des rollbacks, B n'avance qu'une image sur deux pendant 60 images, deux fois : sans cela la boucle locale n'en provoque aucun (mesuré : 0 pas rejoués), avec cela A en rejoue plus d'une centaine. `SimDisplay` expose `online_replayed_total()` et, pour les tests, `test_confirmed_sums()` (lecture seule : elle ne prend pas les pas confirmés). Tant que la tâche 13 ne les prend pas, les pas confirmés s'accumulent sans borne en jeu.

Cet ADR précise l'ADR 0006 sur ces deux points sans le remplacer.

## Alternatives écartées

- **Lisser dans la simulation** (position visuelle dans l'état) : on perd un pont plus simple. Écartée, car l'état grossit et l'affichage entrerait dans la somme de contrôle.
- **Ne jouer un son qu'une fois son image confirmée** : on perd tout son en double ou fantôme. Écartée, car le retard s'entend dès 50 ms de ping, et le saut et le dash doivent sembler instantanés (spec 001, critère 44).
- **File d'événements dédoublonnée** : déjà écartée par l'ADR 0006.
- **Retour exponentiel du décalage** : on perd un mouvement plus doux. Écartée pour l'instant : le linéaire se teste à la valeur près ; à revoir après le premier duel.

## Conséquences

- Facile : la simulation et le réseau ne changent pas pour l'affichage ; le lissage et la règle des sons se testent sans Godot ni réseau.
- Difficile : à l'écran, un stickman peut être dessiné à quelques pixels de sa boîte pendant 6 images au plus. C'est contraire à « ce qu'on voit est ce qui compte », accepté parce que l'alternative est un saut d'image.
- Risque accepté : un signal apparu à tort (prédiction fausse) a déjà fait son bruit ; en ligne, deux vrais signaux à moins de 9 pas ne font qu'un son, alors qu'ils en font deux hors ligne. Les valeurs (6 images, 96 px, 8 pas) sont provisoires et se règlent au premier duel réel.

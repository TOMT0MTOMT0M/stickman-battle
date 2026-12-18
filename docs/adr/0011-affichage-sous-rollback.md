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
   - L'hôte (`Host::start_online`) remplace la partie locale par la boucle en ligne ; le jeu affiché est celui de la session, prédictions et pas rejoués compris. `SimDisplay` expose seulement `online_status()` et `online_local_slot()` ; le lancement (arguments, UDP) est la tâche 12b.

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

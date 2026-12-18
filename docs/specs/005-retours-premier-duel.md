# 005 — Retours du premier duel sur le Sabre

## But

Corriger le Sabre d'après le premier duel en ligne de Tom et Hugo (`docs/playtests/2026-12-18-premier-duel.md`) : un sabre tenu naturellement, des zones de coup qui se lisent, un coup dans le dos qui touche, une parade possible en mouvement, et une réapparition du joueur touché au lieu du replacement des deux joueurs.

Sources : le compte rendu du playtest, la fiche du Sabre (`docs/gdd/Fiches du prototype.pdf`), la spec 003 (critères 11 à 27 et 43), les ADR 0002, 0006 et 0009. Vocabulaire : celui de la spec 003. (H) marque un choix à confirmer par Hugo, (T) par Tom.

**Préalable.** `CLAUDE.md` : toute nouvelle règle de jeu va d'abord dans le GDD ou les fiches, puis dans le code. Les points 3, 4 et 5 changent des règles du Sabre. `docs/gdd/` est en lecture seule pour les agents : Hugo met la fiche du Sabre à jour, ou écrit ici qu'il valide ces règles en attendant, avant la première tâche de règles.

## Ce que le jeu fait aujourd'hui

| Retour | Aujourd'hui | Où |
|---|---|---|
| 1. Sabre tenu en l'air | En garde haute, la main est au-dessus de l'épaule et la lame part à l'horizontale à hauteur de tête. Affichage seulement. | `crates/sb_godot/src/sabre_display.rs` |
| 2. Zones de coup bizarres | La zone d'un coup fait 110 px de large à partir du milieu du corps, du côté où regarde l'attaquant, sur la moitié haute ou basse de la boîte selon la garde. La lame dessinée fait 48 px : la zone va bien plus loin que la lame. Elle n'est active que 3 pas. | `sabre.rs`, `hit_zone`, `HIT_REACH` ; spec 003 critère 15 (H) |
| 3. Taper dans le dos pousse | Un défenseur neutre dont la garde est au niveau du coup bloque **quel que soit le sens où il regarde**, puis recule de 120 px. Un coup dans le dos au bon niveau est donc bloqué. | `sabre.rs`, `blocks`, `BLOCK_PUSH` ; spec 003 critère 17 (H) |
| 4. Parade en mouvement | Défense **sans** direction horizontale ouvre la parade ; **avec** une direction, c'est un dash. Un joueur qui se déplace ne peut pas parer. Le format des entrées a trois boutons (saut, action, défense). | `sabre.rs`, `kit_input` ; spec 003 critère 20 ; ADR 0006 |
| 5. Replacement à chaque vie | Après une touche : arrêt sur image de 4 pas, puis les **deux** joueurs repartent de leur place de départ, 24 pas de neutre. | `sabre.rs`, `restart`, `replace` ; spec 003 critère 19 (H) |

## Hors périmètre

- Toute valeur du kit de mouvement (fiches du prototype).
- Les durées de l'attaque, de la parade, du désarmement, le nombre de touches et de manches, le chrono.
- Le réseau, le rollback, le transport Steam, le lanceur.
- Un menu de réglages des touches.
- Les autres mini-jeux.

## Critères de réussite

Les nombres marqués (H) sont des propositions à confirmer ; aucune tâche de règles ne part sans réponse aux questions de la fin.

**Tenue du sabre (affichage seulement)**

1. En garde haute, neutre et à l'arrêt, la main de la lame est sous la hauteur de l'épaule et la lame monte en oblique devant le corps, pointe vers l'adversaire (H : forme exacte). La garde basse reste distincte au premier coup d'œil : pointe vers le bas.
2. Les poses d'action (préparation, coup, récupération, parade, parade ratée, désarmé, coup plongeant) partent de cette nouvelle garde sans saut de la lame.
3. Aucun changement de l'état du jeu : le replay figé du Sabre et les tests de `sb_sim` passent sans modification après cette tâche. La lame reste identique sous les trois kits d'animation (test de la spec 004).

**Zone de coup lisible**

4. La touche F1 dessine, au Sabre, la zone de coup d'une attaque pendant ses pas actifs, en plus des boîtes des joueurs (affichage seulement, lu dans une vue du jeu).
5. La zone de coup et la lame dessinée pendant le coup coïncident : la pointe de la lame au coup est à moins de 8 px du bord de la zone (H : on raccourcit la zone vers la lame, on allonge la lame vers la zone, ou un compromis ; valeur à fixer).

**Coup dans le dos**

6. Un défenseur qui tourne le dos à l'attaquant ne bloque pas : le coup touche, quelle que soit sa garde (H). « Tourner le dos » : le défenseur regarde dans le même sens que l'attaquant.
7. Un défenseur de face bloque comme aujourd'hui (critère 17 de la spec 003, recul de 120 px inchangé).
8. La parade reste valable de dos comme de face (H : ou de face seulement).

**Parade en mouvement**

9. La parade a sa propre commande, distincte du dash (H et T : laquelle, voir les questions). Elle s'ouvre que le joueur tienne une direction ou non, au sol comme en l'air.
10. Le dash garde sa commande et ses règles (recharge de 60 pas, temps mort de 6 pas).
11. Parade et dash pressés au même pas : la parade l'emporte (H).
12. Clavier-souris et manette ont chacun une commande confortable pour la parade (règle de design : aussi bon à la manette qu'au clavier-souris).

**Réapparition après une touche**

13. Après une touche qui ne finit pas la manche, seul le joueur touché est déplacé (H). L'attaquant garde sa position, sa vitesse est remise à zéro (H).
14. Le point de réapparition est tiré avec le tirage à graine de la partie, parmi des points au sol de l'arène à au moins 400 px de l'adversaire (H : distance ; la fiche parle de 400 px). Même graine et mêmes entrées : même point sur les deux machines.
15. Le joueur réapparu est invincible pendant 30 pas (0,5 s) : aucun coup ne le touche ni ne le pousse (H : peut-il attaquer pendant ce temps ?).
16. L'invincibilité se voit : le joueur clignote pendant ces 30 pas (H : forme), sans utiliser le rouge-orangé (danger) ni le jaune (objectifs).
17. L'arrêt sur image de 4 pas est gardé ; le neutre de 24 pas après une touche est supprimé, le combat reprend dès la fin de l'arrêt sur image (H).
18. Au début d'une manche, les deux joueurs partent toujours de leurs places de départ, sans invincibilité.

**Simulation fiable**

19. `SIM_VERSION` passe à 3 : les règles du Sabre changent. Le replay figé du Sabre est régénéré selon la procédure de l'ADR 0002, et l'ancien est refusé avec un message lisible.
20. Le test de synchronisation de GGRS et le match entier en pair à pair (spec 003, critère 40) passent avec les nouvelles règles, y compris un rollback qui traverse une réapparition.
21. Si la parade prend un bouton nouveau, le format compact des entrées (ADR 0006) gagne un bouton dans ses bits libres, par un ADR ; les replays du bac à sable de la spec 001 restent lisibles.

## Cas limites

- Touche pendant l'invincibilité de l'attaquant : la touche compte.
- Deux touches au même pas (coups croisés à des niveaux différents) : chaque joueur touché réapparaît, chacun à au moins 400 px du point de réapparition de l'autre ; les deux tirages se font dans l'ordre des emplacements.
- Aucun point de l'arène à 400 px de l'adversaire : le point le plus éloigné est pris.
- Réapparition pendant la mort subite : la touche finit la manche, il n'y a pas de réapparition.
- Rollback qui annule une touche : la réapparition et le tirage sont annulés avec elle, l'état du tirage fait partie de l'état sauvegardé.
- Parade ouverte pendant un dash en cours : (H) refusée pendant le dash et son temps mort, comme aujourd'hui pendant le temps mort.
- Défenseur de dos en pleine parade : voir le critère 8.

## Tests attendus

- `sb_sim` : un test par critère de règles (6 à 11, 13 à 18), le test de déterminisme long du Sabre mis à jour, un test « même graine, même point de réapparition ».
- `sb_replay` : replay figé régénéré, ancien replay refusé (critère 19).
- `sb_net` : synchronisation et match entier (critère 20).
- `sb_godot` : poses de garde (critères 1 à 3), zone de coup sous F1 (critère 4), clignotement lu dans la vue (critère 16), lecture de la nouvelle commande au clavier et à la manette (critère 12).
- À la main, à deux : la tenue du sabre, la lisibilité des zones, la parade en mouvement, la réapparition.

## Découpage

Provisoire : il dépend des réponses aux questions.

| # | Tâche | Agent | Dépend de | Taille (≤ 1/2 journée) | Vérification |
|---|---|---|---|---|---|
| 1 | Nouvelle pose de garde haute et poses d'action raccordées | `godot-dev` | réponse à la question 1 | 1/2 j | critères 1 à 3 |
| 2 | Zone de coup dessinée sous F1 | `godot-dev` | — | 1/4 j | critère 4 |
| 3 | Zone de coup et lame accordées | `sim-dev`, puis `godot-dev` | 2, question 2 | 1/4 j | critère 5 |
| 4 | Coup dans le dos | `sim-dev` | question 3 | 1/4 j | critères 6 à 8 |
| 5 | Commande de parade : ADR, format des entrées, lecture clavier et manette | `architecte`, `sim-dev`, `godot-dev` | question 4 | 1/2 j | critères 9 à 12, 21 |
| 6 | Réapparition tirée, invincibilité | `sim-dev` | question 5 | 1/2 j | critères 13 à 15, 17, 18 |
| 7 | Clignotement d'invincibilité | `godot-dev` | 6 | 1/4 j | critère 16 |
| 8 | `SIM_VERSION` à 3, replay figé régénéré, synchronisation GGRS | `sim-dev`, `net-dev` | 4, 5, 6 | 1/2 j | critères 19 et 20 |

Les tâches 4, 5, 6 et 8 touchent aux règles : relecture par l'autre membre de l'équipe. La tâche 8 touche au rollback : relecture à 3 relecteurs.

## Questions pour Hugo

1. **Tenue du sabre.** « Naturellement » : lame oblique devant le corps, pointe vers le haut et vers l'adversaire, main à hauteur de hanche ? Ou une autre référence (un croquis suffit) ? La garde haute et la garde basse doivent rester distinctes : comment veux-tu les différencier ?
2. **Zones de coup.** Qu'est-ce qui était bizarre : une touche sans que la lame atteigne l'adversaire (la zone fait 110 px, la lame 48), une touche manquée alors que la lame le traversait, le niveau haut ou bas, autre chose ? On raccourcit la zone ou on allonge la lame ?
3. **Coup dans le dos.** Il touche toujours, quelle que soit la garde ? La parade reste-t-elle possible de dos ?
4. **Parade en mouvement.** Quelle commande ? Propositions : (a) un quatrième bouton pour la parade (clic droit et B), le dash passe sur Maj et la gâchette droite ; (b) parade sur un appui bref de Défense, dash sur un double appui de direction ; (c) parade sur Défense seule, dash sur Défense et Saut. La proposition (a) est la plus simple à apprendre et demande d'ajouter un bouton au format des entrées.
5. **Réapparition.** Seul le joueur touché se déplace, ou les deux ? Distance minimale : 400 px ? L'invincible peut-il attaquer ? L'attaquant peut-il l'attendre au point de réapparition ? Le neutre de 24 pas disparaît-il ?
6. **Forme de l'invincibilité.** Clignotement, silhouette en contour, autre ? Elle ne doit prendre ni le rouge-orangé ni le jaune.

## Questions pour Tom

1. Un quatrième bouton dans le format des entrées (bits libres de l'ADR 0006) : d'accord sur le principe, par un ADR « Proposé » ?
2. `SIM_VERSION` passe à 3 et le replay figé du Sabre est régénéré : d'accord ?
3. Ordre des tâches : je propose l'affichage d'abord (1 et 2, sans risque), puis les règles une fois la fiche à jour.

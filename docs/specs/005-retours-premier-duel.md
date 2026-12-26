# 005 — Retours du premier duel sur le Sabre

## But

Corriger le Sabre d'après le premier duel en ligne de Tom et Hugo (`docs/playtests/2026-12-18-premier-duel.md`) : un sabre tenu naturellement, une seule défense qui demande du timing (la parade, sur sa propre touche, possible en mouvement, jamais de dos), un attaquant paré étourdi une demi-seconde, et plus aucun replacement après une touche : le joueur touché est invincible une demi-seconde et la partie continue.

Sources : le compte rendu du playtest, la fiche du Sabre (`docs/gdd/Fiches du prototype.pdf`), la spec 003 (critères 11 à 27 et 43), les ADR 0002, 0006 et 0009. Vocabulaire : celui de la spec 003. (H) marque un choix à confirmer par Hugo, (T) par Tom.

**Fiche du Sabre.** `CLAUDE.md` : toute nouvelle règle de jeu va d'abord dans le GDD ou les fiches, puis dans le code. Ces règles s'écartent de la fiche. D'après Tom, Hugo les a validées au playtest : le code part, et Hugo met la fiche à jour ensuite (`docs/gdd/` est en lecture seule pour les agents).

**Réponses de Hugo du 20 décembre 2026** (`docs/questions/2026-12-20-reponses-hugo.md`, n° 79, 85, 88 à 92). Elles sont reportées ci-dessous, marquées « (Hugo, 20/12) ». Deux changent une règle déjà codée : l'étourdi est figé sur place (critère 8) et attaquer met fin à l'invincibilité (critère 16, cas limite « touche pendant l'invincibilité »). Ces changements sont à coder (spec 009). La fiche du Sabre à jour est `docs/fiche-sabre.md` (réponse 88).

## Ce que le jeu fait aujourd'hui

| Retour | Aujourd'hui | Où |
|---|---|---|
| 1. Sabre tenu en l'air | En garde haute, la main est au-dessus de l'épaule et la lame part à l'horizontale à hauteur de tête. Affichage seulement. | `crates/sb_godot/src/sabre_display.rs` |
| 2. Zones de coup bizarres | La zone d'un coup fait 110 px de large à partir du milieu du corps, du côté où regarde l'attaquant, sur la moitié haute ou basse de la boîte selon la garde. La lame dessinée fait 48 px : la zone va bien plus loin que la lame. Elle n'est active que 3 pas. | `sabre.rs`, `hit_zone`, `HIT_REACH` ; spec 003 critère 15 (H) |
| 3. Taper dans le dos pousse | Un défenseur neutre dont la garde est au niveau du coup bloque **quel que soit le sens où il regarde**, puis recule de 120 px. Un coup dans le dos au bon niveau est donc bloqué. | `sabre.rs`, `blocks`, `BLOCK_PUSH` ; spec 003 critère 17 (H) |
| 4. Parade en mouvement | Défense **sans** direction horizontale ouvre la parade ; **avec** une direction, c'est un dash. Un joueur qui se déplace ne peut pas parer. Le format des entrées a trois boutons (saut, action, défense). | `sabre.rs`, `kit_input` ; spec 003 critère 20 ; ADR 0006 |
| 5. Replacement à chaque vie | Après une touche : arrêt sur image de 4 pas, puis les **deux** joueurs repartent de leur place de départ, 24 pas de neutre. | `sabre.rs`, `restart`, `replace` ; spec 003 critère 19 (H) |

## Réponses de Tom après le playtest (18 décembre 2026)

Données par Tom à la suite du duel joué avec Hugo, en réponse à la première version de cette spec.

| Sujet | Décision |
|---|---|
| Tenue du sabre | Oui : sabre tenu naturellement. |
| Défense | « Une seule parade » : aujourd'hui on pare à chaque coup sans le vouloir. La défense doit être une affaire d'adresse et de bon moment, pas de direction. |
| Attaquant paré | Étourdi 0,5 s, avec une animation. |
| Zones de coup | On les laisse comme elles sont : c'est sûrement la défense automatique qui cassait la sensation. |
| Parade de dos | Impossible. |
| Commande de la parade | Clic droit. |
| Silhouette | Tronc des personnages raccourci de 15 % (demande ajoutée pendant la rédaction). |
| Après une touche | Aucune réapparition, aucun replacement : 0,5 s d'invincibilité pour le joueur touché, le temps de se replacer, et la partie continue. |

Précisions données ensuite par Tom, le même soir :

- **Une seule garde** : plus de garde haute ni basse, plus de feinte. Une garde, une attaque, une parade au bon moment. Le bloc automatique disparaît.
- **Hugo valide ces règles** (il était au playtest) : le code part sans attendre la fiche, que Hugo mettra à jour ensuite. Exception écrite à la règle « la fiche d'abord » de `CLAUDE.md`, pour cette spec seulement.
- **Tronc raccourci** : même hauteur totale, les jambes s'allongent d'autant.

## Hors périmètre

- Toute valeur du kit de mouvement (fiches du prototype).
- La zone de coup (110 px, 3 pas actifs) : inchangée.
- Les durées de l'attaque et de la fenêtre de parade (la fenêtre a changé ensuite, critère 5 : Tom, 25/12/2026, (P) à confirmer par Hugo ; alternative 9), le nombre de touches et de manches, le chrono.
- Le réseau, le rollback, le transport Steam, le lanceur.
- Un menu de réglages des touches.
- Les autres mini-jeux.

## Critères de réussite

(P) marque un choix provisoire pris faute de réponse, le plus simple, à confirmer.

**Tenue du sabre (affichage seulement)**

1. En garde, neutre et à l'arrêt, la main de la lame est sous la hauteur de l'épaule et la lame monte en oblique devant le corps, pointe vers l'adversaire (P : forme exacte, à juger sur captures).
2. La préparation part de cette garde sans saut de la lame (fondu de 3 pas, comme avant). Les autres poses d'action (coup, récupération, parade, parade ratée, étourdi, coup plongeant) et le retour à la garde changent d'un pas au suivant, comme avant cette spec : la lame est toujours celle de la pose clé (spec 004), pour ne jamais cacher le moment exact d'une action. (Corrigé à la tâche 1 : la première rédaction demandait « sans saut » pour toutes les poses, ce que la vue du jeu ne permet pas sans mémoriser l'historique côté affichage. Question 7 pour Hugo.)
3. Cette tâche ne change pas l'état du jeu : le replay figé du Sabre et les tests de `sb_sim` passent sans modification. La lame reste identique sous les trois kits d'animation (test de la spec 004).

**Silhouette (affichage seulement)**

3 bis. Le tronc dessiné (de la hanche à l'épaule) est 15 % plus court qu'aujourd'hui, dans toutes les poses, au bac à sable comme au Sabre. La hauteur totale du personnage ne change pas : les jambes s'allongent d'autant, pour que le dessin reste calé sur la boîte de collision. La boîte, les zones de coup et l'état du jeu ne changent pas ; la lame reste accrochée comme le veut la spec 004.

**Une seule défense : la parade**

4. Une seule garde : la garde basse, le niveau d'une attaque et la feinte disparaissent (critères 11 à 14 de la spec 003). La direction verticale ne fait plus rien au Sabre. La zone de coup est celle de l'ancienne garde haute : la moitié haute de la boîte, 110 px à partir du milieu du corps ; un joueur en glissade passe dessous (Hugo, 20/12, question 1).
4 bis. Le bloc automatique disparaît (critère 17 de la spec 003) : un coup qui donne un contact hors d'une parade touche. Le recul de 120 px du bloc disparaît avec lui.
5. La parade pare un coup qui donne un contact pendant sa fenêtre de **14 pas** (0,23 s ; Tom, 25/12/2026, (P) à confirmer par Hugo ; alternative 9). Pressée au pas 100, elle pare aux pas 100 à 113. Avant : 7 pas (fiche, p. 5) ; l'alternative de 9 pas est la borne haute du GDD (p. 6 : 100 à 150 ms). Décision prise après une partie par Steam (`docs/playtests/2026-12-25-duel-steam-avec-un-ami.md`, retour 4).
6. La parade ne pare pas de dos : si le défenseur regarde dans le même sens que l'attaquant au pas du contact, le coup touche, même pendant la fenêtre.
6 bis. **Le regard suit la direction pendant la fenêtre** (Tom, 25/12/2026, (P) à confirmer par Hugo ; alternative 9 pour la durée ; règle déjà dans le code, écrite ici) : à chaque pas de la fenêtre, appui compris, une direction gauche ou droite tenue tourne le joueur de ce côté **avant** que le coup soit jugé, au sol comme en l'air, et c'est ce regard qui décide. Tourner vers l'attaquant au pas même du contact pare ; lui tourner le dos à ce pas-là fait toucher. Direction relâchée : le joueur reste tourné du dernier côté tenu. **Exception (tranché par le producteur, (P))** : pendant les 8 pas d'un saut mural, son premier pas compris, le kit ignore la direction (spec 001, critère 22) : le joueur garde le dos au mur, et la parade juge ce regard-là. **Dash dans la fenêtre (P)** : pendant le temps mort de 6 pas d'un dash lancé dans la fenêtre, la direction est ignorée aussi, et aucun coup n'est paré (spec 003, critère 8) ; si la fenêtre dure encore après ce temps mort, elle pare de nouveau. Parade au pas 100, dash-saut au pas 101, temps mort aux pas 102 à 107 : touché au pas 107, paré aux pas 108 à 113. C'était impossible avec 7 pas ; comportement gardé tel quel, sans code en plus.
7. Une parade ratée laisse vulnérable 18 pas, comme aujourd'hui, juste après la fenêtre (pas 114 à 131 pour un appui au pas 100, neutre au pas 132 ; Tom, 25/12/2026, (P) à confirmer par Hugo ; alternative 9 pour la fenêtre, les 18 pas ne changent pas). **Elle rend aussi immobile (Hugo, 20/12, série 2, n° 7 ; codé, spec 009, tâche 6)** : le déplacement libre d'aujourd'hui disparaît.

**Attaquant paré : étourdi**

8. Un attaquant paré est étourdi 30 pas (0,5 s) au lieu de 24 : il ne peut ni attaquer, ni parer, ni dasher. **Il est figé sur place : il ne se déplace pas et ne saute pas, pour que le contre soit garanti (Hugo, 20/12, question 3 ; change le choix provisoire « il peut se déplacer et sauter », à coder).**
9. L'étourdissement a sa pose, distincte de toutes les autres, lue dans la vue du jeu.

**Parade sur sa propre commande**

10. Le format des entrées gagne un quatrième bouton, la parade (ADR à écrire, bits libres de l'ADR 0006). Les replays existants du bac à sable restent lisibles.
11. La parade s'ouvre sur l'appui du bouton (`parry.pressed`, jamais sur le bouton seulement tenu : ADR 0013), que le joueur tienne une direction ou non, au sol comme en l'air, en état neutre et hors temps mort du dash.
12. Commandes : parade sur clic droit et, à la manette, B ; dash sur Maj et gâchette droite (Hugo, 20/12, question 5). Le dash garde ses règles (recharge de 60 pas, temps mort de 6 pas).
13. Parade et dash pressés au même pas : la parade l'emporte (Hugo, 20/12, série 2, n° 5 : confirmé ; ce n'est plus un choix provisoire).

**Après une touche**

14. Après une touche qui ne finit pas la manche, aucun joueur n'est déplacé : positions et sens gardés. Le neutre de 24 pas disparaît.
15. L'arrêt sur image de 4 pas est gardé (Hugo, 20/12, réponse 90), puis le combat reprend aussitôt. Les attaques en cours sont annulées, comme aujourd'hui.
16. Le joueur touché est invincible 30 pas (0,5 s) à la reprise : aucun coup ne le touche. Il peut se déplacer et parer. **Attaquer met fin à son invincibilité** (Hugo, 20/12, question 4 ; à coder). L'arrêt sur image de 4 pas (0,07 s) est gardé.
17. L'invincibilité se voit : pendant ces 30 pas, le joueur passe en semi-transparence 10 fois par seconde, sans couleur : ni rouge-orangé (danger) ni jaune (objectifs) (Hugo, 20/12, série 2, n° 9). Le code de la tâche 7 fait déjà 3 pas atténué puis 3 pas plein, soit 10 fois par seconde ; la règle est confirmée, et l'opacité de 35 % du pas atténué reste un choix provisoire (P) : Hugo n'a pas donné de valeur (question ouverte, spec 009).
18. Au début d'une manche, les deux joueurs partent toujours de leurs places de départ, avec le neutre de 24 pas, sans invincibilité.

**Simulation fiable**

19. `SIM_VERSION` passe à 3 à la première tâche qui change une règle du Sabre (tâche 3), selon la procédure de l'ADR 0002 : le replay figé du Sabre est régénéré et l'ancien est refusé avec un message lisible. Elle reste à 3 jusqu'à la fin de cette spec : les tâches de règles suivantes (4 et 5) régénèrent le replay figé et les sommes figées du Sabre sans la remonter, car aucun replay de version 3 n'existe hors des tests tant que la spec n'est pas finie (même exception écrite que la spec 003). (Corrigé à la relecture de la tâche 2 : la première rédaction ne montait la version qu'à la tâche 8, ce qui aurait changé des sommes sans changer la version.)
20. Le test de synchronisation de GGRS et le match entier en pair à pair (spec 003, critère 40) passent avec les nouvelles règles, y compris un rollback qui traverse une touche et son invincibilité.

## Cas limites

- Touche pendant l'invincibilité de l'attaquant : la touche compte ; l'invincibilité a pris fin dès le début de son attaque (Hugo, 20/12, question 4).
- Deux touches au même pas (coups croisés) : les deux joueurs perdent une touche et sont tous deux invincibles 30 pas.
- Coup sur un joueur invincible : aucun effet, ni touche ni recul ; l'attaque continue jusqu'à sa récupération.
- Touche en mort subite ou dernière touche d'une manche : la manche finit, comme aujourd'hui ; pas d'invincibilité.
- Rollback qui annule une touche : l'invincibilité est annulée avec elle (elle fait partie de l'état).
- Parade ouverte pendant un dash en cours ou son temps mort : refusée, comme aujourd'hui pendant le temps mort.
- Les deux joueurs dos à dos : aucune parade possible, tout coup qui donne un contact touche.
- Choc de deux coups (critère 23 de la spec 003) : inchangé.

## Tests attendus

- `sb_sim` : un test par critère de règles (4 à 8, 11, 13 à 16, 18), le test de déterminisme long du Sabre mis à jour.
- `sb_sim` et `sb_replay` : le quatrième bouton dans le format compact, anciens replays du bac à sable relus sans changement (critère 10) ; replay figé du Sabre régénéré, ancien refusé (critère 19).
- `sb_net` : synchronisation et match entier (critère 20).
- `sb_godot` : pose de garde et pose d'étourdi (critères 1, 2, 9), clignotement lu dans la vue (critère 17), lecture de la parade et du dash au clavier-souris et à la manette (critère 12).
- À la main, à deux : la tenue du sabre, la parade en mouvement, la sensation sans bloc automatique, l'invincibilité.

## Découpage

| # | Tâche | Agent | Dépend de | Taille (≤ 1/2 journée) | Vérification |
|---|---|---|---|---|---|
| 1 | Nouvelle pose de garde et poses d'action raccordées | `godot-dev` | — | 1/2 j | critères 1 à 3 |
| 1 bis | Tronc raccourci de 15 % dans le squelette dessiné | `godot-dev` | — | 1/4 j | critère 3 bis |
| 2 | ADR du quatrième bouton, format des entrées, anciens replays lisibles | `architecte`, `sim-dev` | — | 1/2 j | critère 10 |
| 3 | Parade sur son bouton, en mouvement ; jamais de dos ; étourdi 30 pas | `sim-dev` | 2 | 1/2 j | critères 5 à 8, 11, 13 |
| 4 | Une seule garde : garde basse, feinte et bloc automatique supprimés | `sim-dev`, puis `godot-dev` pour l'affichage | 3 | 1/2 j | critères 4 et 4 bis |
| 5 | Après une touche : plus de replacement, invincibilité de 30 pas | `sim-dev` | — | 1/2 j | critères 14 à 16, 18 |
| 6 | Lecture clavier-souris et manette de la parade et du dash | `godot-dev` | 2 | 1/4 j | critère 12 |
| 7 | Pose d'étourdi, clignotement d'invincibilité | `godot-dev` | 3, 5 | 1/2 j | critères 9, 17 |
| 8 | Synchronisation GGRS et match entier avec les règles finales, replay figé final | `sim-dev`, `net-dev` | 3, 4, 5 | 1/2 j | critères 19 et 20 |

Les tâches 2 à 5 et 8 touchent aux règles ou au format des entrées : relecture par l'autre membre de l'équipe. Les tâches 2 et 8 touchent au réseau et au rollback : relecture à 3 relecteurs.

## Questions pour Hugo

1. **Zone de coup avec une seule garde.** La moitié haute de la boîte, comme l'ancienne garde haute, ou toute la hauteur du corps ? Un coup passe-t-il au-dessus d'un adversaire qui glisse ?
   **Réponse de Hugo (20/12, n° 85)** : la moitié haute du corps, sur 110 px à partir du milieu du corps. Un joueur en glissade passe dessous.
2. **Fiche du Sabre.** À mettre à jour avec ces règles : une garde, pas de bloc, parade sur sa touche, étourdi 0,5 s, pas de replacement, invincibilité 0,5 s.
   **Réponse de Hugo (20/12, n° 88)** : Tom (ou Claude Code) met à jour la fiche du Sabre et le guide de style, et Hugo relit. Fait : `docs/fiche-sabre.md` et `docs/guide-de-style.md`.
3. **Étourdi.** Peut-il se déplacer et sauter pendant ses 30 pas, ou est-il figé sur place ?
   **Réponse de Hugo (20/12, n° 89)** : l'attaquant paré est figé pendant 0,5 s : le contre est garanti.
4. **Invincible.** Peut-il attaquer et parer pendant ses 30 pas ? L'arrêt sur image de 4 pas reste-t-il ?
   **Réponse de Hugo (20/12, n° 90)** : le joueur invincible peut bouger et parer, mais attaquer met fin à son invincibilité. L'arrêt sur image de 0,07 s est gardé.
5. **Manette.** Parade sur B et dash sur la gâchette droite : d'accord ?
   **Réponse de Hugo (20/12, n° 91)** : oui, parade sur B, dash sur la gâchette droite.
6. **Coup plongeant.** Il reste tel quel ?
   **Réponse de Hugo (20/12, n° 92)** : inchangé, sauf sa pose, à refaire (la lame traverse le corps, réponse 74).
7. **Lame entre deux poses.** Aujourd'hui la lame saute d'une pose à l'autre (sauf au début de la préparation), pour montrer le moment exact de chaque action. Veux-tu un fondu de la lame sur les retours à la garde, au risque de brouiller la lecture du timing ?
   **Réponse de Hugo (20/12, n° 79)** : non, la lame saute d'une pose à l'autre, sans fondu.
8. **Parade et dash au même instant (critère 13, choix provisoire).** La parade l'emporte ?
   **Réponse de Hugo (20/12, série 2, n° 5)** : oui, si parade et dash sont pressés au même instant, la parade part.
9. **Invincibilité visible (critère 17, choix provisoire).** Quelle forme ?
   **Réponse de Hugo (20/12, série 2, n° 9)** : le joueur invincible passe en semi-transparence 10 fois par seconde, sans couleur. Reste ouvert : le niveau d'opacité (35 % dans le code, P).

## Questions pour Tom

1. `SIM_VERSION` passe à 3 et le replay figé du Sabre est régénéré : d'accord ?
2. L'ADR du quatrième bouton sera au statut « Proposé » : à toi de l'accepter.

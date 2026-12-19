# 006 — Jalon 4 : Groupe à 8, Roi de la plateforme en ligne

> **Statut** : écrite en autonomie le 19 décembre 2026 par l'architecte, à la demande de Tom d'enchaîner sur le jalon 4. **Pas encore validée par Tom ni par Hugo.** Les valeurs marquées (P) ne viennent pas de la fiche : aucune règle du Roi qui dépend d'elles n'est codée avant la réponse de Hugo. Seule la piste réseau (tâches 1 à 6) est lancée sans attendre.

## But

Roi de la plateforme (2 à 8 joueurs) tourne en ligne à 8, par Steam, sans lag gênant : c'est le « fini quand » du jalon 4 (`docs/gdd/Equipe outils et jalons.pdf`, p. 3), avec une première vraie soirée de test et, si besoin, la décision sur le plan B réseau. Tout ce qui peut l'être est prouvé sans Steam et sans huit PC : les règles du jeu dans `sb_sim`, une session GGRS à N joueurs sur un réseau simulé en mémoire (retard, gigue, perte, coupure d'un joueur), 8 sockets UDP sur la boucle locale, et des mesures qui donnent à Hugo et Tom de quoi décider. La vraie soirée reste une vérification à la main.

Sources (page entre parenthèses) :

- `docs/gdd/Fiches du prototype.pdf` : « Roi de la plateforme », p. 6 et 7, **seule source des règles** ; boutons et 8 directions, p. 1 ; parade du Sabre (fenêtre 7, ratée 18), p. 5.
- `docs/gdd/Stickman Battle - Game Design Document.pdf` : code couleur et télégraphe d'un danger à 30 % (p. 2) ; caméra fixe, joueur déconnecté remplacé par un bot et pause au choix des autres (p. 3) ; « les stickmen se traversent » hors La couronne, Mini-foot et Gravité folle (p. 4) ; schéma des 4 boutons (p. 5) ; fenêtres de parade identiques aux deux périphériques, pas d'invincibilité cachée (p. 6) ; Soirée 2 à 8 (p. 7) ; fiche du Roi version GDD (p. 20) ; barème et éliminés (p. 26) ; classe réseau C, « à trancher : rollback à 8 joueurs, ou hôte qui fait autorité » (p. 27) ; exigences de la simulation et services Steam (p. 28) ; risque « groupe à 8 trop lourd en rollback » (p. 30).
- `docs/gdd/Comparatif moteur et reseau.pdf` : décision pour la classe C, point faible et plan B (p. 2 et 3), risque « rollback à 8 trop instable : tester Roi de la plateforme à 8 très tôt » (p. 4).
- `docs/gdd/Etude game feel.pdf` : règles de l'en ligne (2 images de délai, ping, lissage, test en conditions réelles, p. 3), « à vérifier au prototype » 3 et 4 (p. 3).
- `docs/guide-de-style.md` (Last Stand : coup chargé jusqu'à 36 images, accroche au rebord jusqu'à 60 images, HUD) ; `docs/questions/2026-12-17-contradictions.md` (S3 : rétrécissement toutes les 10 s) ; `docs/recherches-2026-12.md` (rollback à 8) ; `docs/decisions-jour.md` (questions ouvertes : joueur déconnecté à 8, bot, vote de pause, caméra, graine, lobby).
- ADR 0002, 0003, 0005, 0006, 0007, 0008, 0009, 0010, 0011, 0012, 0013 ; specs 002, 003 et 005 (forme et vocabulaire).

Vocabulaire : celui des specs 002, 003 et 005 (pas, image GGRS, somme, entrées tirées, tour du transport en mémoire). Un **tour** du transport en mémoire est un appel d'`advance` de chaque session, comme en spec 003. **(P)** marque un choix provisoire, le plus simple, pris parce que la fiche ne tranche pas ; chacun renvoie à une question pour Hugo (H) ou Tom (T) et sera copié dans `docs/decisions-jour.md` à la fusion de sa tâche. **(H)** seul, sur une limite chiffrée, marque une valeur de test à resserrer après la première mesure.

**Nom du jeu.** La fiche dit « Roi de la plateforme », le GDD (p. 20) et le guide de style « Last Stand ». Cette spec garde le nom de la fiche ; le nom du module est choisi par l'ADR du jeu.

**Fiche du Roi.** `CLAUDE.md` veut que toute règle vienne des fiches. Ici elle en vient : rien n'est écrit hors fiche sans (P).

### Convention : compter les pas

Tous les exemples partent d'un événement au pas 100 (l'image 1 d'une action est le pas où elle se déclenche, spec 001).

- **Coup** pressé au pas 100 et relâché tout de suite : préparation aux pas 100 à 105 (6), coup actif aux pas 106 à 109 (4), récupération aux pas 110 à 121 (12), état neutre au pas 122.
- **Coup chargé** : Action pressée au pas 100 et tenue jusqu'au pas 119 compris, donc relâchée au pas 120 (20 pas tenus) : préparation aux pas 100 à 105, charge aux pas 106 à 119, coup actif aux pas 120 à 123, récupération aux pas 124 à 135. Tenue 36 pas ou plus (pas 100 à 135), le coup part tout seul au pas 136, à pleine charge (P).
- **Parade** pressée au pas 100 : fenêtre aux pas 100 à 106 (7). Ratée : vulnérable aux pas 107 à 124 (18), neutre au pas 125. Réussie au pas 103 : le parant est neutre au pas 104 ; l'attaquant est projeté au pas 103.
- **Rétrécissement** : le palier k (k = 1 à 4) prend effet au pas 600 × k, premier pas simulé avec la nouvelle largeur ; il est annoncé aux 60 pas qui précèdent (pas 540 à 599 pour le palier 1). Le palier 5, la largeur minimale, prend effet au pas 3 000 (50 s). La manche finit au pas 4 200 (70 s) s'il reste plusieurs joueurs.
- **Élimination** au pas 100 : le joueur est éliminé à la fin de ce pas et ne bouge plus à partir du pas 101. Un coup donné aux pas 1 à 100 d'un tiers à ce joueur compte pour le bonus si l'élimination a lieu au plus 180 pas (3 s) après ce coup.
- **Accroche** déclenchée au pas 100 : suspendu aux pas 100 à 159 au plus (60 pas), qui finissent par un lâcher au pas 160.

## Ce que le jeu fait aujourd'hui

| Sujet | Aujourd'hui | Où |
|---|---|---|
| Jeux | Le bac à sable (1 à 8 joueurs, sans règles) et le Sabre (2 joueurs exactement). Aucun jeu de groupe. | `sandbox.rs`, `games/sabre.rs` |
| Kit coupé par un jeu | `KitTuning` n'a qu'un champ (recharge du dash). Le Sabre filtre les entrées avant le kit : même technique pour couper le dash. | `movement.rs`, `sabre.rs` |
| Entrées | 4 boutons (saut, action, défense, parade, ADR 0013). `held` est prédit par GGRS, `pressed` jamais. Parade : clic droit et B ; dash : Maj et gâchette droite (spec 005). | `input.rs`, `sb_net/src/input.rs` |
| Session | `DuelSession<G>` accepte 1 à 8 joueurs (`check_players`) mais n'a jamais tourné à plus de 2. | `sb_net/src/session.rs` |
| Déconnexion | La première déconnexion lue **termine la session pour tous** (`disconnected.get_or_insert`), et un pas qui porte l'entrée d'un déconnecté non lue est une erreur (`UnreadDisconnection`). `blocking_slot` rend le premier pair distant. | `session.rs`, ADR 0010 point 2 |
| Transport mémoire | Deux bouts exactement (`ends: [PeerId; 2]`). | `transport/memory.rs` |
| Transport UDP | Une table `PeerId` vers adresse : plusieurs pairs possibles, testé avec un seul. Aucune garantie hors boucle locale. | `transport/udp.rs` |
| Transport Steam | Un pair par socket (`SteamPeerSocket`, filtre `OnePeer`), un rappel de demande de session unique que « un nouvel enregistrement remplace ». | `transport/steam/client.rs`, `wire.rs`, ADR 0012 |
| Mise en relation | `SteamPairing::new(local, peer)` : deux identifiants, emplacement 0 au plus petit, graine FNV-1a des deux. `--duel=steam --peer=<id>`. | `transport/steam.rs`, `duel_steam.rs` |
| Replays | `Game` = bac à sable ou Sabre ; `required_players` est un nombre exact. L'en-tête sait déjà dire 1 à 8 joueurs. | `sb_replay/src/game.rs` |
| Coût du rollback | Mesuré à 8 joueurs sur le bac à sable (médiane sous 2 ms en release), à 2 sur le Sabre. | `tests/rollback_cost.rs` |
| Affichage en ligne | Textes « adversaire » et « forfait », caméra sur le joueur 0, arène lue une seule fois au lancement, 2 couleurs. | `online_texts.rs`, `online_loop.rs`, `main.gd` |

## Réseau : de 2 à 8 joueurs

### Ce qui manque

| Sujet | Ce qu'il faut | Où |
|---|---|---|
| Session GGRS à N | Le code accepte N joueurs. À démontrer : synchronisation, prédictions fausses venues de 7 pairs (chacun peut démentir une prédiction), pas confirmés identiques sur 8 machines. | `session.rs`, tests |
| Maillage pair à pair | Chaque machine parle aux 7 autres (28 liens). Le transport doit porter N pairs : en mémoire (nouveau), en UDP (la table existe), par Steam (un seul socket pour les 7 pairs, car le rappel de demande de session est unique). | `transport/` |
| Mise en relation sans lobby | Liste de 2 à 8 identifiants Steam, la même sur toutes les machines, chacune y trouve son propre identifiant. Emplacement = rang de l'identifiant dans la liste triée, graine = FNV-1a de la liste triée : pour N = 2 le résultat est celui de `SteamPairing` (les duels ne changent pas). | `transport/steam.rs` |
| Fenêtre de prédiction | 8 images, comme le Sabre (fiche, p. 7 : « mêmes réglages que le sabre »). GGRS attend le **plus lent** des 7 pairs : un seul mauvais lien arrête les 8 machines, fenêtre pleine. C'est la pause, et le critère du plan B. | `session.rs` |
| Coût du rollback à 8 | Chaque pair qui démentit une prédiction fait rejouer jusqu'à 8 pas à toute la machine : plus de rollbacks qu'à 2. À mesurer avec le vrai jeu (état d'environ 1 Ko à 8 joueurs, estimation). | `rollback_cost.rs` |
| Joueur déconnecté | Il ne doit plus terminer la partie des 7 autres. À 3 joueurs ou plus, GGRS peut déconnecter sans événement un joueur signalé par un tiers, à une image qui dépend de la machine (ADR 0010) : **non démontré** que les 7 restent d'accord. Première vérification de la tâche 6, avant tout code. | `session.rs` |
| Synchronisation à 8 | Aucune progression visible : tant qu'un pair manque, tout le monde reste en « synchronisation ». Il faut dire combien sont synchronisés et lesquels manquent, avec un délai maximal. | `session.rs`, `online_texts.rs` |
| Qui est lent | `Interrupted { slot }` vient des événements de GGRS (exact). Une fenêtre pleine sans événement ne dit pas quel pair manque (`blocking_slot` rend le premier) : limite connue, à mesurer. | `session.rs` |
| Débit | Chaque machine envoie à 7 pairs (60 messages par seconde et par pair). Ordre de grandeur à mesurer, pas à supposer. | mesure |
| Spectateurs | Aucun : un éliminé reste un joueur de la session (ses entrées circulent, la simulation les ignore). | — |

### Ce qui se teste seul, sur un PC

- 8 sessions dans un seul processus sur un transport en mémoire avec retard, gigue, perte et coupure d'un joueur : synchronisation, prédictions fausses, pas confirmés, replays égaux, déconnexion, compteurs. C'est le gros du jalon, et tout est déterministe (même graine, mêmes tours).
- 8 sockets UDP sur 127.0.0.1 dans un processus : transport réel et horloge réelle de GGRS (poignée de main, relances), sans perte ni retard.
- 8 hôtes Godot dans un processus, en UDP local, comme `duel_udp_test.gd` : chemin du pont, de la boucle en ligne et de l'affichage.
- Le coût du rollback et le débit en mémoire. Compilation et Clippy avec la feature `steam` (ADR 0012).
- Les tests marqués `#[ignore = "à la main …"]` ne comptent jamais comme vérifiés.

### Ce qui ne se teste qu'à la main, à plusieurs PC

- Le relais Steam (SDR) à plus de 2 pairs : établissement des 28 sessions, temps de synchronisation, pare-feu, chemins asymétriques. Steam ne laisse qu'un client par PC et par compte : il faut **un PC et un compte Steam par joueur** (app 480).
- Le vrai ping, la gigue et la perte entre joueurs, donc le ressenti du lag.
- Un joueur qui quitte ou perd sa connexion pour de bon, un Steam qui plante.
- Le test de l'Étude game feel (p. 3, « à vérifier au prototype » 3 et 4) : pas de téléportation visible à 80 ms de ping ; personne ne dit « c'est du hasard » après une partie.

### Choix proposés (alternative et ce qu'on perd en la rejetant)

| Choix | Alternative écartée | Ce qu'on perd en la rejetant |
|---|---|---|
| Rollback GGRS en maillage complet pour les 8 (comparatif, p. 3) | Hôte qui fait autorité, avec prédiction locale (plan B) | Une seule connexion par joueur et plus aucun blocage dû au plus lent des 7. On perd aussi un modèle réseau unique pour tout le jeu et l'équité (l'hôte a zéro ping). Le plan B reste prêt en réserve (ADR 3 plus bas), sans code. |
| `DuelSession` généralisée à N, avec le comportement du duel inchangé à 2 | Un type `GroupSession` à côté | Moins de risque de régression pour le duel, deux fois moins de code partagé. On évite la duplication de 700 lignes de session au prix d'un cas particulier « 2 joueurs » à garder testé. |
| Nouveau transport en mémoire à N bouts, `MemoryLink` laissé tel quel | Étendre `MemoryLink` à N | Une seule implémentation du retard et de la perte. On accepte la duplication, pour ne pas toucher aux tests de la spec 003 ; à fusionner plus tard. |
| Un seul socket Steam pour les 7 pairs | 7 sockets | Le rappel de demande de session est unique (ADR 0012) : 7 sockets se le disputeraient. Rien à perdre. |
| Mise en relation par liste d'identifiants (fichier ou argument), provisoire | Lobby Steam minimal (création, rejoindre par identifiant, liste des membres) | Plus de confort (rien à copier) et la graine donnée par l'hôte. On évite d'écrire un lobby jetable avant celui à code du jalon 6, et de polluer les lobbies partagés de l'app 480. Question T3. |
| Déconnexion à N : la partie des autres continue, le déconnecté reçoit l'entrée vide (P) | Fin de la partie pour tous (comme le duel) ; ou bot dans la simulation | Fin de partie : on perd une soirée à cause d'un seul joueur. Bot : on perd un joueur de remplacement fidèle à la règle générale du GDD (p. 3), mais il demande une IA déterministe dans `sb_sim` et que GGRS dise à la simulation quels emplacements sont déconnectés. Questions H10 et T2. |
| Réseau simulé par « tours » en mémoire, comme la spec 003 | Un enrobage de dégradation autour de l'UDP, à l'horloge réelle | On perd les délais réels de GGRS sous perte (relances, délai de déconnexion) : couverts seulement sans perte par l'UDP local et par la main. On gagne des tests rapides et reproductibles. |
| Coupure du dash par filtrage de l'entrée (comme le Sabre) | Un drapeau dans `KitTuning` | Rien : pas de changement du kit pour couper le dash. |

## ADR à écrire (statut Proposé, par l'architecte, avant le code de leur tâche)

Aucun n'est décidé dans cette spec. Numéros indicatifs.

1. **Session à N joueurs** (tâche 1) : maillage complet, `DuelSession` généralisée, déconnexion qui ne finit pas la partie des autres à 3 joueurs ou plus (change le point 2 de l'ADR 0010, sans le remplacer), délai de déconnexion de groupe, transport mémoire à N, socket Steam multi-pairs, mise en relation à N sans lobby (complète le point 4 de l'ADR 0012), compteurs de session. Alternatives : voir le tableau ci-dessus.
2. **Roi de la plateforme dans `sb_sim`** (tâche 10) : module, état, vues (le dessin lit la plateforme dans la vue à chaque image, car sa largeur change, ce que l'ADR 0006 n'avait pas prévu pour les arènes), `ArenaId`, numéro de jeu dans les replays et plage de joueurs de 2 à 8 (complète l'ADR 0008), réglage du kit (paramètre de vitesse, T1), procédure de `SIM_VERSION` et du replay figé du Roi (même règle que l'ADR 0009 point 9). Alternatives : couper le dash par un drapeau du kit ; une plateforme faite de plusieurs solides.
3. **Plan B réseau : critères de bascule et esquisse** (tâche 24) : quels chiffres de la soirée font basculer la classe C vers un hôte qui fait autorité, et ce que le plan B changerait (couche réseau seulement, la simulation reste la même, comparatif p. 3), sans l'écrire. Alternatives : décider après la soirée seulement ; ne rien écrire avant. À écrire **avant** la soirée pour que la décision soit prête (T6).

## Hors périmètre

- Lobby avec code à 6 lettres, invitation, liste d'amis, réglage de la soirée, vote des jeux, écran des règles de 10 s, chat, choix de couleur (jalon 6). Ici, la liste d'identifiants Steam (H/T3).
- Enchaînement de plusieurs manches, points de soirée, barème, podium, titres de fin : jalon 6. Le jeu rend le classement d'**une** manche (P, H11).
- Bot de remplacement, vote de pause, reprise d'un joueur après une déconnexion déclarée (H10). Ici : le déconnecté reçoit l'entrée vide.
- Replay de la partie confirmée **après** une déconnexion : comme en spec 003, l'enregistrement s'arrête au dernier pas confirmé avant (ADR 0010).
- Plan B codé (hôte qui fait autorité) : seulement ses critères, dans un ADR.
- Parkour (classe A), fantômes, classement Steam, records (jalon 5). Les autres jeux de groupe. Mode Entraînement et bots.
- Toute valeur du kit de mouvement. La seule évolution du kit est un paramètre de vitesse (T1), à 100 % partout ailleurs : les sommes du bac à sable et du Sabre ne bougent pas.
- Décor, thème « ring de sumo », plateforme non plate (la fiche dit « toujours plate pour l'instant »), cosmétiques, sons définitifs, éclatement des éliminés (H12).
- Toute montée de version de crate ou de Godot. `SIM_VERSION` ne monte pas pour cette spec (critère 21). Lancer Steam ou utiliser un autre identifiant que 480 : jamais dans une tâche automatique.
- Les spectateurs de GGRS. La caméra sur le joueur local des autres jeux (Roi : caméra fixe, GDD p. 3).

## Critères de réussite

(P) : choix provisoire, voir les questions. Valeurs de la fiche en px de simulation, vitesses en px/s.

**Le jeu (`sb_sim`)**

1. Le jeu se crée avec `new(players, seed)` de 2 à 8 joueurs et panique hors de cette plage (0, 1 et 9 testés). Il suit le contrat `MiniGame` ; `ranking()` est vide jusqu'à la fin de la manche. (Fiche, p. 6 : « de 2 à 8 joueurs ».)
2. Départs répartis à égale distance sur la plateforme, un par emplacement, de gauche à droite dans l'ordre des emplacements (P, H14), regard vers le centre, le joueur du milieu, s'il y en a un, vers la droite (P). Chacun est debout, à l'arrêt, sur la plateforme. Les stickmen se traversent (GDD, p. 4). (Fiche, p. 7.)
3. Kit : course, saut et double saut. Défense n'a aucun effet (pas de dash) ; l'accroche au plafond est sans objet (aucun plafond). Glissade, bunnyhop, glissade et saut muraux gardés tels quels (P, H2). Aucune valeur du kit ne change ; les sommes du bac à sable, du Sabre, du replay de référence et des replays figés existants restent identiques. (Fiche, p. 6.)
4. Plateforme au départ : 1 400 px de large, 16 px d'épaisseur (P), dessus à 560 px, centrée dans un cadre de 1 417 × 797 px (le maximum de l'ADR 0003, P, T7). Rien d'autre n'est solide : pas de mur ni de plafond. (Fiche, p. 6 ; GDD, p. 20 : « elle ne se casse pas en morceaux ».)
5. Rétrécissement : à chacun des pas 600, 1 200, 1 800 et 2 400 (10, 20, 30 et 40 s, contradiction S3 tranchée à 10 s, H3), la largeur perd 15 % de la largeur de départ, soit 210 px : 1 190, 980, 770, 560 px. La perte se répartit par moitié sur les deux bords (P), d'un coup (P). Au pas 3 000 (50 s), la largeur passe d'un coup à la largeur minimale, 300 px. (Fiche, p. 6 et 7.)
6. Annonce : pendant les 60 pas qui précèdent chaque changement de largeur, le pas 3 000 compris (P), la vue du jeu donne la bande qui va disparaître. Godot la dessine en rouge-orangé à 30 % d'opacité (télégraphe d'un danger, GDD p. 2 ; lecture de « bord annoncé en rouge à 30 % 1 s avant », H3). Aucune bande en dehors de ces 60 pas.
7. Fin du temps : au pas 4 200 (70 s), s'il reste au moins 2 joueurs, la manche finit et ils partagent la première place. (Fiche, p. 7.)
8. Élimination : un joueur dont la boîte est entièrement sous le bas du cadre (y ≥ 797 px) est éliminé à la fin de ce pas ; son corps ne bouge plus, ses entrées sont ignorées, il ne peut plus toucher ni être touché. Aucune limite sur les côtés ni en haut : un joueur hors de l'image reste en jeu tant qu'il n'a pas dépassé le bas (P, H12). (Fiche, p. 7 : « passer sous le bas de l'écran élimine ».)
9. Classement : une fois la manche finie (un seul joueur en jeu, tous éliminés au même pas, ou pas 4 200), `ranking()[slot]` vaut 1 + le nombre de joueurs éliminés strictement après lui (premier : le dernier debout ; égalités : mêmes places, ensuite 1, 2, 2, 4) (P, H1). Deux joueurs éliminés au même pas sont à égalité ; si les deux derniers tombent au même pas, ils partagent la première place. Ensuite la simulation ne fait qu'avancer son compteur. (Fiche, p. 7.)

**Coups**

10. Coup : Action pressée en état neutre (au sol comme en l'air) donne une préparation de 6 pas, un coup actif de 4 pas et une récupération de 12 pas. La zone du coup fait 90 px, du milieu du corps vers le regard, sur toute la hauteur de la boîte (P, H5). Un coup qui touche une fois ne touche plus la même cible pendant ses pas actifs ; il peut toucher plusieurs cibles. (Fiche, p. 6 et 7.)
11. Trois coups, selon la direction **tenue au pas de l'appui** (P, H5) : normal (pas de direction verticale), vers le haut (Haut), vers le bas (Bas, **en l'air seulement** ; au sol, Bas donne un coup normal). La direction horizontale n'a aucun effet sur le coup. Les trois ont la même zone (P). (Fiche, p. 7.)
12. Projection : au pas du contact, la vitesse de la cible est **imposée** (pas ajoutée) : normal, 900 px/s vers l'extérieur et 300 px/s vers le haut ; vers le haut, 1 000 px/s vers le haut et 200 px/s vers l'extérieur ; vers le bas, 800 px/s vers le bas. « Extérieur » : le sens où regarde l'attaquant (P, H4). Elle ne dépend pas du nombre de coups reçus. L'action en cours de la cible est annulée ; elle garde ensuite tout son contrôle, sans étourdissement (P, H9). Deux coups qui se croisent touchent chacun l'autre, il n'y a pas de choc (P, H5). (Fiche, p. 7.)
13. Coup chargé : si Action est encore tenue (`held`) à la fin des 6 pas de préparation, le coup attend ; il devient actif au pas où Action n'est plus tenue, ou après 36 pas tenus au total depuis l'appui (0,6 s). Le multiplicateur de projection, en millièmes, vaut 1 000 + 800 × (pas tenus − 6) / 30, divisé à l'entier inférieur, plafonné à 1 800 ; relâché avant 6 pas tenus, 1 000. Il s'applique à toutes les composantes (entier de 64 bits intermédiaire, arrondi à l'unité la plus proche). Un appui et un relâchement entre deux pas (`pressed` sans `held`) donnent un coup non chargé. Le coup chargé peut être paré (P, H6). La charge est lisible dans la vue (pas tenus). (Fiche, p. 7 ; guide de style : 36 images.)
14. Pendant la charge, la vitesse horizontale maximale est la moitié de celle de la course, au sol et en l'air (P, H6). Le saut garde sa hauteur. Cette règle demande un paramètre de vitesse dans `KitTuning` (T1) ; à 100 %, les autres jeux ne changent pas. (Fiche, p. 7.)

**Parade**

15. La parade s'ouvre sur l'appui du bouton parade (`parry.pressed`, jamais sur `parry.held` : ADR 0013), clic droit et B, en état neutre, au sol ou en l'air, immobile ou en mouvement. Fenêtre de 7 pas ; parade ratée : 18 pas vulnérable, déplacement libre (P, comme le Sabre). Maj et la gâchette droite n'ont aucun effet (P, H7). Action et parade pressés au même pas : l'attaque part (P, comme le Sabre). (Fiche, p. 7.)
16. Parade réussie : un coup qui donne un contact pendant la fenêtre est paré si le parant regarde l'attaquant (jamais de dos : P, comme le Sabre, H7). Le parant n'est pas touché et sa parade se termine ; l'attaquant reçoit la projection de son propre coup, dans le sens opposé à celui du coup (P, H7), charge comprise, et passe en récupération complète (P). Plusieurs coups de pas identique sur un même parant sont tous parés. (Fiche, p. 7 : « l'attaquant est projeté à sa place ».)

**Score et bord**

17. Dernier touché : chaque joueur retient qui l'a touché en dernier et à quel pas (un attaquant paré est « touché » par le parant, P). Un joueur éliminé au plus 180 pas (3 s) après ce coup rapporte 1 point de bonus au dernier touchant, même éliminé depuis. Le compteur de chaque joueur est lisible dans la vue ; le classement n'en dépend pas (P, H1). (Fiche, p. 7.)
18. Accroche au rebord (P, valeurs à régler en test, H8) : un joueur en l'air qui tombe (vitesse verticale vers le bas ou nulle), dont le bord de la boîte tourné vers la plateforme est à 24 px au plus du flanc, côté extérieur, et dont le haut de la boîte est entre 16 px au-dessus et 48 px sous le dessus de la plateforme, s'y accroche automatiquement : immobile contre le flanc, regard vers la plateforme. Il tient 60 pas au plus puis lâche. Saut pressé : il remonte (saut de la hauteur du saut simple, double saut rechargé). Pas d'accroche pendant les 30 pas qui suivent un coup reçu (sinon un coup n'enverrait personne dehors près du bord). Tout coup qui touche un joueur accroché le décroche ; la fiche ne cite que le coup vers le bas. Un rétrécissement le décroche. (Fiche, p. 7 ; guide de style : 60 images.)
19. Rien d'autre : pas d'arrêt sur image après un coup (la fiche n'en parle pas et il figerait 8 joueurs), pas d'invincibilité (GDD, p. 6 : « pas d'invincibilité cachée »). Se poser sur un autre joueur n'a aucun effet : jamais d'élimination en sautant sur la tête. (P, H9.)

**Simulation fiable**

20. L'état complet à 8 joueurs, `Vec` compris, tient en 4 096 octets au plus (estimation : environ 1 Ko, mesurée). Deux parties de même graine et mêmes entrées donnent la même somme à chaque pas, à 2, 3, 5 et 8 joueurs, sur 3 600 pas d'entrées tirées qui traversent paliers, élimination, coups des trois sortes, charge, parade et accroche ; sauvegarde puis reprise au milieu : mêmes sommes. Changer un seul champ de l'état change la somme. Somme finale et empreinte figées (`FROZEN_PLATFORM_RUN`).
21. Versions et fichiers figés : le jeu a son numéro dans l'en-tête des replays (2, après le bac à sable 0 et le Sabre 1), options vides, 2 à 8 joueurs (le Sabre garde exactement 2), et son replay figé (`platform.sbr`) rejoué par la CI sous Windows et Linux. `SIM_VERSION` reste à sa valeur, car aucune somme existante ne change. Dès que le replay figé existe, toute règle du Roi qui change une somme monte la version et suit la procédure de l'ADR 0002, `platform.sbr` et `FROZEN_PLATFORM_RUN` ajoutés à sa liste (comme l'ADR 0009 point 9). Les replays existants sont relus sans changement.

**Réseau (`sb_net`)**

22. Transport en mémoire à N bouts (2 à 8) : un retard, une gigue et une perte par défaut ou par lien, tirés d'une graine (mêmes pertes pour les mêmes envois) ; coupure d'un joueur entier (rien ne sort ni n'entre) et d'un seul lien ; compteurs par lien (messages et octets sérialisés). Un message adressé hors du groupe est jeté et compté. `MemoryLink` et ses tests de la spec 003 passent sans modification.
23. Synchronisation GGRS à N, avec de vraies prédictions fausses : le bac à sable (tâche 5), puis le Roi (tâche 21), à 3, 5 et 8 joueurs, avec un délai d'entrée de 2 images et 8 images de prédiction, sur 3 600 pas d'entrées tirées, avec au moins une fenêtre pleine. Chaque session reçoit l'entrée tirée de son emplacement. Les N sessions finissent avec la même somme, égale à celle d'une partie jouée d'une traite avec les entrées prises ; aucune erreur (`NetError`, désynchronisation) ; `input_taken` ne perd ni ne double aucun appui ; les pas confirmés pris par `take_confirmed` sont identiques sur les N sessions, sans trou, et égaux à la partie d'une traite ; les replays enregistrés des N sessions sont égaux octet pour octet et se rejouent (`play_back`).
24. Mesure du lag à 8 sur trois profils (une fois le Roi fini, tâche 23) : « bon » (retard de 1 tour de plus que le tour de base, soit 33 ms à sens unique, gigue 1, perte 1 %), « moyen » (3 tours, 67 ms, gigue 2, perte 2 %), « mauvais » (6 tours, 117 ms, gigue 3, perte 5 %). Pour chacun, sur 3 600 pas : aucune erreur ni désynchronisation, et la part des appels sans nouveau pas (fenêtre pleine) est affichée avec les pas rejoués par seconde, la profondeur maximale de rollback et le débit. Limites : fenêtre pleine sur 1 % des appels au plus (« bon »), 5 % au plus (« moyen ») (H) ; « mauvais » : mesuré, sans limite. Les chiffres vont dans la PR et dans `docs/decisions-jour.md`.
25. Déconnexion à 3 joueurs ou plus : coupure totale d'un joueur parmi N (en mémoire), à plusieurs pas de départ choisis (dont une fenêtre pleine et un rollback en cours). Les autres le voient interrompu après 1 s (`Interrupted` avec son emplacement), la partie s'arrête d'elle-même, puis, à la fin du délai de déconnexion de groupe (P : 10 s, H10), il est déclaré déconnecté et les N − 1 autres reprennent avec son entrée vide. Les N − 1 sessions restent d'accord : même somme à chaque pas sur au moins 600 pas après la reprise, aucun `UnreadDisconnection`, aucun pas confirmé repris. La session du coupé voit tous les autres injoignables et s'arrête sans erreur. Deux coupures successives et deux coupures au même moment sont testées. La session ne finit que s'il reste moins de 2 joueurs connectés, soi-même compris. À 2 joueurs, rien ne change : la déconnexion finit la partie et le pont annonce le forfait (spec 003). Si la tâche 6 montre que GGRS ne garantit pas l'accord des N − 1, la tâche 7 s'arrête et la question remonte à Tom.

    *Note du 19 décembre 2026 : critère remplacé pour l'instant par la décision de Tom (option 3 de `006-experience-deconnexion.md`) : à N joueurs, une déconnexion finit la session de tout le groupe ; chaque machine nomme le joueur qu'elle attend (`waiting_for`, `disconnected`). Voir l'ADR 0014 (note finale) et `docs/decisions-jour.md`. La question H10 reste ouverte.*
26. État de la session à N : `SessionStatus` dit combien de pairs sont synchronisés sur combien et lesquels manquent ; la synchronisation a un délai maximal (P : 30 s) après lequel la session s'arrête sur une erreur qui nomme les emplacements manquants, sans lancer la partie. Les emplacements interrompus ou déconnectés sont lisibles pour tous les joueurs (liste), pas seulement un.
27. Compteurs et journal : la session compte les pas nouveaux, les pas rejoués, les rollbacks et leur profondeur maximale, les appels sans nouveau pas (fenêtre pleine), la plus longue attente, les interruptions, le ping de chaque pair (dernier, maximum) et les octets envoyés et reçus. Un fichier texte (un compteur par ligne, sans identifiant Steam, emplacements seulement) s'écrit à la fin de la partie et sur demande ; c'est le relevé de la soirée.
28. Coût et débit à 8 : le Roi à 8 joueurs, en rollback complet (1 chargement, 8 sauvegardes, 9 pas) et sur une image sans rollback, a une médiane sous 2 ms en release (limite du critère 13 de la spec 002, T5) ; le débit moyen envoyé par session en mémoire, à 8 joueurs, est mesuré et affiché ; limite 64 Kio/s (H).
29. UDP à 8 : 8 sockets sur 127.0.0.1 dans un processus, une table de 7 pairs chacun, finissent la poignée de main et jouent 600 pas du Roi avec la même somme finale ; durée sous 30 s (H). Le transport jette et compte tout paquet d'une adresse hors de sa table (comme à 2).
30. Steam et mise en relation : `RoomPairing::new(local, ids)` donne l'emplacement du joueur local (rang dans la liste triée) et la graine (FNV-1a des identifiants triés, chacun en petit-boutiste) ; pour 2 identifiants, emplacement et graine sont exactement ceux de `SteamPairing` (test). Refus, avec un message : doublon, plus de 8 ou moins de 2 identifiants, identifiant local absent, forme d'identifiant invalide (celle des duels). La liste vient d'un argument ou d'un fichier texte, un identifiant par ligne. Un socket Steam unique porte les N − 1 pairs et n'accepte que les demandes de session des identifiants de la liste ; il se compile et passe Clippy avec `--features steam` (étape de CI de l'ADR 0012), sans rien exécuter. Deux machines avec des listes différentes se désynchronisent dans la première seconde et le disent (la graine est dans l'état).
31. Non-régression du duel : tous les tests de la spec 003 (session, transports, pont, Sabre en mémoire, UDP, replays) passent sans modification de leurs valeurs, en debug et en release.

**Affichage et lancement (`sb_godot`, `godot/`)**

32. Le pont héberge le Roi à 2 à 8 joueurs, en local (touche de développement, comme F4 pour le Sabre) et en ligne, sans présupposé de 2 joueurs (aucun `1 - slot`, aucun « adversaire »). Godot lit la plateforme (position, largeur, bande annoncée) dans la vue du jeu **à chaque image**, avec l'interpolation habituelle, et non dans l'arène lue au lancement. Aucune règle côté Godot.
33. Plateforme blanche sur fond sombre ; bande annoncée en rouge-orangé à 30 % d'opacité pendant l'annonce, et cette teinte ne sert nulle part ailleurs ; aucun jaune (ADR 0005 et GDD, p. 2).
34. Huit stickmen aux couleurs de l'ADR 0005 par emplacement (J1 à J8), jamais en rouge, orange ni jaune. Poses lisibles, jugées sur captures (comme la spec 004) : préparation, coup actif et récupération pour les trois coups, charge (accroupi, bras tiré en arrière, bien visible), parade, parade ratée, projeté, accroche (suspendu d'une main), éliminé hors image. Pas de dash : pas de trait de recharge. Un sabre n'est pas dessiné (P).
35. HUD : temps restant en haut au centre (jusqu'à 70 s) et nombre de joueurs en jeu (P) ; rien d'autre sur l'aire de jeu (guide de style). En ligne : ping maximum, texte d'attente avec la couleur du joueur dont on attend la réponse, texte de synchronisation avec « n sur N − 1 », texte quand un joueur quitte (la partie continue), écran d'erreur de désynchronisation comme au duel. Textes provisoires en français, clairs et gris, jamais rouge-orangé ni jaune.
36. Commandes : Action tenue (clic gauche tenu, X tenu), Haut et Bas avec Action pour les trois coups, parade sur clic droit et B, saut sur Espace et A, 8 directions. Même lecture au clavier-souris et à la manette (test de lecture comme en spec 005). Aucune commande ne dépend d'un seul périphérique.
37. Lancement en ligne à N : `--room=steam --ids-file=<fichier>` (ou `--ids=<liste séparée par des virgules>`) ; `--room=steam` seul affiche l'identifiant Steam du joueur ; `--room=udp` pour les tests sur la boucle locale (emplacement, adresse locale, liste des pairs). Noms provisoires, tranchés par l'ADR 1. Même ordre qu'aux duels : arguments, refus de l'hôte, Steam, appariement, socket, session, enregistrement, hôte ; un refus ne laisse rien à moitié lancé. Le Sabre et `--duel=` ne changent pas.
38. F5 écrit le replay du Roi en ligne à N (pas confirmés seulement), qui passe `replay-check` ; F6 le rejoue. Le journal du critère 27 s'écrit au même moment.

**À la main**

39. Deux PC par Steam (Tom et Hugo), puis 3 ou 4 PC : le Roi se joue du début à la fin, avec la même liste d'identifiants sur chaque machine, sans désynchronisation. Journal joint aux notes.
40. Soirée à 8, un PC et un compte Steam par joueur : une partie complète à 8 sans désynchronisation, une partie où l'un des joueurs ferme le jeu en cours de manche (les 7 autres continuent), journaux des 8 machines relevés, et les trois questions de l'Équipe et jalons (fun, frustrant, on relance). Décision écrite sur le plan B (H13, T6).

## Cas limites

- Deux joueurs tombent au même pas : même place. Les deux derniers au même pas : première place partagée. Tous au même pas : tous premiers.
- Le dernier survivant et l'avant-dernier : la manche finit dès qu'il ne reste qu'un joueur en jeu ; les coups en cours et le bonus du dernier touché sont résolus au pas de l'élimination.
- 70 s avec plusieurs survivants : ils partagent la première place ; les éliminés suivent selon l'ordre d'élimination (premier à 1, suivant à 1 + nombre de survivants).
- Un rétrécissement sous les pieds d'un joueur : il tombe si plus aucune partie de sa boîte ne touche la plateforme, sinon il reste dessus (règles du kit, aucune téléportation). Un joueur accroché au rebord est décroché.
- Coup sur un joueur éliminé, ou sur le bord d'un joueur accroché : sur un éliminé, aucun effet ; sur un accroché, projection normale et décrochage.
- Plusieurs attaquants frappent le même joueur au même pas : chaque coup est résolu à part, dans l'ordre des emplacements, mais seuls les états d'avant le pas sont lus (le résultat ne dépend pas de l'ordre). La dernière projection écrite l'emporte sur les vitesses ; le dernier touché est le plus petit emplacement parmi les attaquants (P).
- Parade ouverte en même temps que deux coups au même pas : les deux attaquants sont parés.
- Attaque pressée pendant une récupération, une parade ou une parade ratée : ignorée, sans mémoire (comme le Sabre).
- Joueur qui meurt (est éliminé) pendant sa charge ou sa parade : tout s'arrête avec lui.
- Un éliminé qui reste connecté : ses entrées circulent mais la simulation les ignore. Un éliminé qui quitte le jeu bloque les autres jusqu'au délai de déconnexion de groupe, comme n'importe quel joueur : limite acceptée pour l'instant (H10, T10).
- Un joueur sans entrée (déconnecté) reste debout : il peut être poussé, tomber, ou être le dernier debout (il gagne alors par défaut).
- Un seul joueur très lent : fenêtre pleine pour tous, pause générale ; elle s'arrête quand ses messages reviennent ou à la déclaration de déconnexion. Le texte dit qui, quand GGRS le sait.
- Un pair qui ne se synchronise jamais : la partie ne démarre pas, erreur lisible après 30 s.
- Listes d'identifiants différentes entre deux machines : désynchronisation signalée dans la première seconde ; le texte d'erreur nomme la liste comme cause possible.
- Désynchronisation, erreur de rollback ou panique : la partie s'arrête sur l'écran d'erreur, comme au duel (ADR 0002).
- Une partie à 2 joueurs : toutes les règles valent (2 places, 1 palier de plateforme inchangé).
- Un rollback qui traverse un rétrécissement, une élimination, un coup chargé, une accroche ou une déconnexion : l'état entier est dans la sauvegarde, donc tout est annulé avec lui.
- Entrée gauche et droite ensemble : résolue avant GGRS (ADR 0002), inchangé.

## Tests attendus

- `sb_sim` : un test par critère de règles (1 à 19), dont des positions posées à la main pour les égalités, la fin à 70 s, les trois coups, la charge à 6, 20 et 36 pas tenus (valeurs de la convention), la parade réussie, ratée et de dos, le bonus à 179, 180 et 181 pas, l'accroche et son interdiction après un coup ; taille à 8 joueurs et somme sensible à chaque champ (critère 20) ; déterminisme long et sauvegarde-reprise à 2, 3, 5 et 8 joueurs ; somme figée. Non-régression : sommes figées du bac à sable, du Sabre et du replay de référence inchangées après chaque tâche qui touche au kit (critère 3). Un test d'information (sans limite) donne la distance parcourue par un joueur projeté, avec et sans direction opposée tenue : il sert au réglage de Hugo (H9).
- `sb_replay` : `GameSetup` du Roi, plage de 2 à 8 joueurs, Sabre toujours à 2 exactement, anciens fichiers relus, `platform.sbr` rejoué à l'identique, version refusée lisiblement (critère 21).
- `sb_net`, en mémoire : transport à N (retard, gigue, perte, coupure, compteurs), synchronisation à 3, 5 et 8 sur le bac à sable puis sur le Roi, profils de réseau et mesures, déconnexion (une, deux, simultanées, à plusieurs pas), progression de synchronisation, compteurs et journal, coût du rollback à 8, débit (critères 22 à 28). En UDP : 8 sockets sur la boucle locale (critère 29). Mise en relation à N et refus (critère 30). Tests de la spec 003 inchangés (critère 31). La CI les lance aussi avec `--release`, et compile avec `--features steam`.
- `sb_godot` : fonctions pures testées sans Godot : lecture de la plateforme dans la vue, bande annoncée, textes en ligne à N, arguments de lancement, refus sans effet de bord, commandes au clavier-souris et à la manette (critères 32, 35 à 37). `godot/tests/` : lancement, 8 hôtes UDP dans un processus (durée à borner, sinon test à part), replay F5 à 8, captures des poses (critères 33, 34, 38).
- À la main : critères 39 et 40, avec le journal de session.

## Découpage

Trois pistes avancent en parallèle (deux agents à la fois au plus) : le réseau (2 à 9, 23), les règles du jeu (10 à 16, 21) et l'affichage (17 à 22). Les tâches 1 à 4 ne dépendent d'aucune question ouverte. Les tâches qui touchent aux fichiers figés de `sb_replay` (16, 21) attendent que la spec 005 ait fusionné sa tâche 8 (replay figé final du Sabre).

| # | Tâche | Agent | Dépend de | Taille (≤ 1/2 journée) | Vérification |
|---|---|---|---|---|---|
| 1 | ADR 1 « session à N joueurs » (Proposé) | `architecte` | — | 1/4 j | ADR relu par Tom ; couvre les critères 22, 25, 26, 30 |
| 2 | Transport en mémoire à N bouts (retard, gigue, perte, coupure d'un joueur ou d'un lien, compteurs) | `net-dev` | — | 1/2 j | critère 22 ; tests de la spec 003 inchangés |
| 3 | Mise en relation à N : `RoomPairing`, lecture de la liste (argument et fichier), refus | `net-dev` | — | 1/4 j | critère 30 (sans Steam) ; égalité avec `SteamPairing` à 2 |
| 4 | Ensemble de pairs dans `wire.rs` ; test UDP à 8 sockets sur la boucle locale | `net-dev` | — | 1/2 j | critère 29 ; tests UDP de la spec 003 inchangés |
| 5 | Conducteur de N sessions ; synchronisation du bac à sable à 3, 5 et 8 joueurs, prédictions fausses, pas confirmés et replays égaux | `net-dev` | 2 | 1/2 j | critère 23 (bac à sable) |
| 6 | Déconnexion à N, première partie : expérience en mémoire (coupure d'un joueur sur 8, les 7 autres restent-ils d'accord ?), résultat écrit dans la PR | `net-dev` | 5 | 1/4 j | test qui passe ou rapport de l'écart ; décide du sort de la tâche 7 |
| 7 | Déconnexion à N, seconde partie : la session continue à 3 joueurs ou plus, liste des déconnectés, entrée vide, délai de groupe, comportement du duel inchangé | `net-dev` | 1, 6, T2 | 1/2 j | critères 25 et 31 |
| 8 | Progression de la synchronisation et délai maximal, ping par pair, compteurs de session, journal en texte | `net-dev` | 5 | 1/2 j | critères 26 et 27 |
| 9 | Steam : un socket pour N − 1 pairs, demandes de session limitées à la liste (feature `steam`) | `net-dev` | 3, 4 | 1/2 j | compilation et Clippy avec `--features steam` ; à la main : 2 PC (ADR 0012) |
| 10 | ADR 2 « Roi de la plateforme dans `sb_sim` » (Proposé) | `architecte` | — | 1/4 j | ADR relu par Tom ; réserve le paramètre de vitesse jusqu'à T1 |
| 11 | Roi, squelette : création 2 à 8, départs, kit sans dash, plateforme, paliers, annonce, élimination, classement, fin à 70 s, somme, vues | `sim-dev` | 10 | 1/2 j | critères 1 à 9, 20 (taille et somme) |
| 12 | Roi, coups : trois coups, zone, projection, dernier touché et bonus, contacts entre corps sans effet | `sim-dev` | 11 | 1/2 j | critères 10, 11, 12, 17, 19 |
| 13 | Roi, parade : bouton parade, fenêtre, ratée, parade réussie, jamais de dos | `sim-dev` | 12 | 1/2 j | critères 15 et 16 |
| 14 | Roi, accroche au rebord | `sim-dev` | 12 | 1/2 j | critère 18 |
| 15 | Roi, coup chargé et paramètre de vitesse du kit (valeur 100 pour les autres jeux) | `sim-dev` | 12, T1 | 1/2 j | critères 13, 14, 3 (sommes existantes inchangées) |
| 16 | `sb_replay` : jeu 2 (Roi), plage de joueurs par jeu, anciens fichiers relus | `sim-dev` | 11, spec 005 tâche 8 | 1/4 j | critère 21 (hors fichier figé) |
| 17 | Hôte à N joueurs, caméra fixe, plateforme et bande annoncée lues dans la vue, 8 couleurs, HUD de la partie | `godot-dev` | 11, 16 | 1/2 j | critères 32, 33, 35 (hors réseau) |
| 18 | Poses du Roi, première série : coups, charge | `godot-dev` | 12, 15, 17 | 1/2 j | critère 34 sur captures |
| 19 | Poses du Roi, seconde série : parade, parade ratée, projeté, accroche, éliminé | `godot-dev` | 13, 14, 17 | 1/2 j | critère 34 sur captures |
| 20 | Lancement à N (`--room=…`), textes en ligne à N, sons provisoires, commandes du Roi | `godot-dev` | 7, 8, 3, 17 | 1/2 j | critères 35 (en ligne), 36, 37 ; lancement refusé sans effet de bord |
| 21 | Match entier du Roi à 8 en mémoire avec les règles finales (rollback à travers élimination, projection, charge, accroche et déconnexion), `FROZEN_PLATFORM_RUN`, replay figé | `sim-dev`, `net-dev` | 5, 7, 13, 14, 15, 16 | 1/2 j | critères 20, 21 et 23 (Roi) |
| 22 | Test Godot à 8 hôtes en UDP local ; F5 et F6 à 8 ; journal écrit | `godot-dev` | 4, 8, 20 | 1/2 j | critère 38 ; `godot/tests/` |
| 23 | Mesures à 8 : profils de réseau bon, moyen, mauvais ; coût du rollback ; débit | `net-dev`, `test-runner` | 8, 21 | 1/2 j | critères 24 et 28 ; chiffres dans la PR |
| 24 | ADR 3 « plan B réseau : critères de bascule et esquisse » (Proposé), avec les chiffres de la tâche 23 | `architecte` | 23, H13, T6 | 1/4 j | ADR relu par Tom et Hugo avant la soirée |

Soirée de test (critères 39 et 40) : après la tâche 24, à la main, par Tom et Hugo puis le groupe. Elle n'est pas une tâche d'agent.

Les tâches 7 et 11 à 16, 21 touchent aux règles ou au réseau : relecture par l'autre membre de l'équipe. Les tâches 2, 5 à 9 et 21 touchent au réseau et au rollback : relecture à 3 relecteurs (conformité sur Sonnet, déterminisme et rollback sur Opus). La tâche 6 peut changer le plan : sa PR est relue avant que la 7 ne commence.

## Questions pour Hugo

Chacune a son choix provisoire (P) dans les critères ; tout est codé au plus simple en attendant, et copié dans `docs/decisions-jour.md`.

1. **Points et égalités.** Les points suivent l'ordre d'élimination et chaque poussée rapporte 1 point de bonus (fiche, p. 7). Le barème (10, 7, 5, 4, 3, 2, 1, 0, GDD p. 26) et le bonus s'additionnent-ils ? Le bonus change-t-il le classement du jeu ? Deux joueurs à égalité prennent-ils la même place puis on saute (1, 2, 2, 4) ? (P : le classement du jeu suit l'ordre d'élimination seul, 1, 2, 2, 4 ; le bonus est compté et affiché à part, le jalon 6 les combinera.)
2. **Kit du Roi.** La fiche coupe le dash et l'accroche au plafond. La glissade au sol, le bunnyhop, la glissade et le saut muraux contre le flanc de la plateforme restent-ils ? (P : oui, seul le dash est coupé.)
3. **Rétrécissement.** 10 s (fiche, et S3 retenu provisoirement) ou 15 s (GDD, p. 20) ? 15 % de 1 400 px = 210 px par palier, répartis des deux côtés, d'un coup ? « Bord annoncé en rouge à 30 % 1 s avant » : rouge à 30 % d'opacité pendant la dernière seconde (GDD, p. 2) ? Annonce aussi pour le passage à 300 px à 50 s ? (P : 10 s, 105 px par côté, d'un coup, annonce de 60 pas, annonce aussi à 50 s.)
4. **« Vers l'extérieur ».** Dans les projections (900/300, 200/1 000), « extérieur » veut-il dire dans le sens du coup, ou vers l'extérieur de la plateforme ? (P : dans le sens où regarde l'attaquant.)
5. **Zone et direction des coups.** 90 px devant, sur toute la hauteur du corps ? Les coups vers le haut et vers le bas ont-ils une autre zone (au-dessus, en dessous) ? La direction est-elle lue à l'appui ou au moment où le coup devient actif ? Un coup peut-il toucher plusieurs joueurs ? Deux coups qui se croisent se touchent-ils tous les deux, ou y a-t-il un choc comme au Sabre ? (P : toute la hauteur, même zone pour les trois, direction lue à l'appui, plusieurs cibles, pas de choc.)
6. **Coup chargé.** 36 pas depuis l'appui avec 6 de préparation, multiplicateur de 1 à 1,8 linéaire, départ automatique à 36 pas, demi-vitesse au sol et en l'air, parable ? (P : oui à tout.)
7. **Parade.** « L'attaquant est projeté à sa place » : reçoit-il sa propre projection dans le sens opposé, et tombe-t-il en récupération ? Parade impossible de dos, comme au Sabre ? Maj et la gâchette droite ne font rien au Roi ? (P : oui à tout ; pas d'étourdissement.)
8. **Accroche au rebord.** « Près du bord » : 24 px du flanc, entre 16 px au-dessus et 48 px sous le dessus de la plateforme ? Lâche-t-on après 60 pas, ou remonte-t-on tout seul ? Pas d'accroche 30 pas après un coup ? La remontée est-elle un saut ? (P : valeurs du critère 18.)
9. **Pas d'arrêt sur image, pas d'invincibilité, pas d'étourdissement après un coup.** Un joueur projeté peut contrer la projection en tenant la direction opposée, donc la poussée horizontale peut devenir courte (la mesure est prévue). Faut-il réduire le contrôle en l'air après une projection ? (P : non, rien, la fiche ne le dit pas.)
10. **Déconnexion à 8.** Bot (règle générale, GDD p. 3), vote de pause, ou stickman immobile ? Combien de temps attendent les 7 autres avant de continuer ? Un joueur éliminé qui quitte fige-t-il les autres jusqu'à ce délai ? (P : entrée vide, la partie des autres reprend après 10 s sans bot ni vote.)
11. **Manches.** Une seule manche pour ce jalon, ou 3 enchaînées comme en soirée (GDD, p. 20) ? (P : une seule manche ; pour rejouer, on relance le jeu ; l'enchaînement est le jalon 6.)
12. **Cadre et éliminés.** La plateforme de 1 400 px remplit presque tout l'écran (ADR 0003) : un joueur poussé de côté sort de l'image presque aussitôt, et personne ne le voit tomber. Veut-on une marge visible (cadre plus large, joueurs un peu plus petits, T7) ? Faut-il l'éclatement en traits à l'élimination, qui se passe hors de l'écran ? (P : cadre de l'ADR 0003, pas d'éclatement, un son grave au passage du bord.)
13. **Seuils du « lag gênant » et du plan B.** Quels chiffres disent « le jeu à 8 en rollback est jouable » : part de temps en attente, nombre de pauses, ping maximal toléré, ressenti ? À partir de quand bascule-t-on la classe C vers un hôte qui fait autorité ? (Pas de (P) : les mesures de la tâche 23 et le journal de soirée donnent les chiffres, la décision est à Hugo et Tom.)
14. **Départs.** L'ordre des places est-il l'ordre des emplacements, ou tiré avec la graine ? (P : emplacements, de gauche à droite.)

## Questions pour Tom

1. **Paramètre de vitesse dans `KitTuning`** (mécanisme, pas une valeur) pour la demi-vitesse pendant la charge, à 100 % pour tous les autres jeux, sommes existantes inchangées : d'accord ? Sinon, la charge ne ralentit pas (on perd une règle de la fiche, p. 7) ou on ralentit en filtrant l'entrée (on perd la netteté de la course).
2. **Déconnexion à N** : la partie des autres continue, au lieu de finir pour tous (change le point 2 de l'ADR 0010 pour 3 joueurs ou plus, le duel restant tel quel). Délai de déconnexion de groupe de 10 s (P) au lieu de 60 s. D'accord ? Si la tâche 6 montre que GGRS 0.13.0 ne garantit pas l'accord des autres, que fait-on : une règle de déconnexion écrite dans notre session (image convenue entre les pairs), ou la fin de partie pour tous comme au duel ?
3. **Mise en relation à 8** : liste d'identifiants dans un fichier partagé (P, aucun code jetable, tous doivent connaître les 8 identifiants) ou lobby Steam minimal (confort, mais un lobby de plus avant le jalon 6, partagé avec tous les testeurs de l'app 480) ?
4. **CI** : le test UDP à 8 utilise l'horloge réelle de GGRS. Dans la CI Windows et Linux, ou dans un job à part, ou `#[ignore]` lancé à la main ? Même question pour le test Godot à 8 hôtes.
5. **Limites chiffrées (H)** : 2 ms de rollback à 8, 64 Kio/s par session, profils de réseau (33, 67 et 117 ms), 1 % et 5 % d'appels sans nouveau pas. À garder ou à changer ?
6. **Plan B** : l'ADR 3 est-il écrit avant la soirée (P), pour que la décision soit prête, ou après les chiffres ? Qui tranche, et sur quels seuils (H13) ?
7. **Cadre du Roi plus large que 1 417 × 797 px** (zoom propre à ce jeu, donc stickmen d'environ 110 px au lieu de 130 px à l'écran en 1080p), qui s'écarte du dernier alinéa de l'ADR 0003 ? (P : non, cadre de l'ADR 0003.)
8. **La soirée** : huit PC et huit comptes Steam (un par joueur, app 480 uniquement) sont nécessaires ; qui, quand, et avec quel palier de 3 ou 4 PC avant ? Chaque machine doit avoir le build avec la feature `steam`, compilé de la même source (aucune poignée de main de version, ADR 0013).
9. **Ordre avec la spec 005** : les tâches 2 à 10 ne touchent pas au Sabre et peuvent partir tout de suite. Les tâches 16 et 21, qui ajoutent des fichiers figés, attendent la tâche 8 de la spec 005. D'accord ?
10. **Éliminé qui quitte** : pour ne pas figer 7 joueurs, la session pourrait connaître l'état « éliminé » (le contrat `MiniGame` exposerait `is_active(slot)`) et déclarer ce joueur déconnecté tout de suite. Ça change le contrat de l'ADR 0006. (P : non, même délai pour tous.)
11. **`SIM_VERSION`** : les valeurs du Roi sont « à régler en test ». Après la soirée, chaque réglage montera la version (4, puis 5…) et régénérera `platform.sbr` et `FROZEN_PLATFORM_RUN`, comme pour le Sabre. D'accord, ou regroupe-t-on les réglages en une seule montée avant la soirée suivante ?

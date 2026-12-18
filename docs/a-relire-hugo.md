# PR fusionnées sans la relecture de Hugo

Hugo n'est pas disponible jusqu'au lundi 21 décembre 2026. D'ici là, Tom est le seul relecteur. Cette liste se complète à chaque fusion, une ligne par PR. Les PR 12 à 18 ont été fusionnées pendant la nuit du 17 au 18 décembre, sans relecture humaine.

Les PR marquées « règles » changent le comportement du jeu : ce sont celles à relire en premier. Les choix faits sans source sont dans `docs/decisions-nuit.md`, avec leur alternative.

| PR | Fusionnée le | Type | Ce qu'elle change |
|---|---|---|---|
| 12 | 18 décembre 2026 | règles | Course, saut, double saut, coyote time, buffer de saut, gravité réduite au sommet (tâche 5). |
| 13 | 18 décembre 2026 | règles | Dash dans 8 directions, dash-saut, bunnyhop jusqu'à 864 px/s (tâche 6). |
| 14 | 18 décembre 2026 | règles | Glissade au sol, passage bas sous la dalle, dash refusé quand la place manque (tâche 7a). |
| 15 | 18 décembre 2026 | règles | Glissade murale, saut mural, accroche au plafond (tâche 7b). |
| 16 | 18 décembre 2026 | affichage | Squelette du stickman, onze poses, étirement, trait de recharge du dash (tâche 9). |
| 17 | 18 décembre 2026 | affichage | Vrais contrôles clavier et manette, boucle à 60 pas, écran d'erreur sur panique, son et clignotement du dash refusé (tâche 11). |
| 18 | 18 décembre 2026 | tests | Format compact des entrées, test de déterminisme long à 8 joueurs, replay de référence, `SIM_VERSION` (tâche 12). |
| 19 | 18 décembre 2026 | docs | Bilan de la nuit dans `docs/rapport-nuit.md`. |
| 20 | 18 décembre 2026 | affichage | Plein écran fenêtré (F11), repères verticaux au fond, vitesse en px/s (F3). |
| 21 | 18 décembre 2026 | règles | En bunnyhop avec Bas tenu, la pose de glissade est gardée en l'air ; le mouvement ne change pas. `SIM_VERSION` passe à 2. À reporter dans les fiches du prototype. |
| 22 | 18 décembre 2026 | docs | Cette liste, et la ligne de `CLAUDE.md` qui fait de Tom le seul relecteur jusqu'au 21 décembre. |
| 23 | 18 décembre 2026 | docs | Spec 002 du jalon 2 (simulation fiable), ADR 0007 (branchement de GGRS) et ADR 0008 (format des replays) au statut « Proposé », `docs/decisions-jour.md`. |
| 24 | 18 décembre 2026 | outillage | Crates `sb_net` et `sb_replay`, `ggrs` 0.13.0 dans `sb_net`, étape de CI pour leurs tests en release (spec 002, tâche 1). |
| 26 | 18 décembre 2026 | replays | Format binaire des replays dans `sb_replay` : écriture, lecture, un refus par cas (spec 002, tâche 5a). |
| 25 | 18 décembre 2026 | rollback | `NetInput`, `HeldPredictor`, `SbConfig` et `apply_requests` dans `sb_net` : GGRS branché sur le contrat des mini-jeux, sans session ni réseau (spec 002, tâche 2). Relue par 3 relecteurs. |
| 27 | 18 décembre 2026 | rollback | Test de synchronisation GGRS sur le kit de mouvement, 16 combinaisons, et preuve qu'il mord sur deux jeux fautifs (spec 002, tâche 3). Tests seulement. Relue par 3 relecteurs. |
| 28 | 18 décembre 2026 | replays | Enregistreur de replays, relecture pas à pas avec localisation du premier écart, création du jeu d'après l'en-tête (spec 002, tâche 5b). |
| 29 | 18 décembre 2026 | rollback | Test de prédiction fausse corrigée par chargement et rejeu, mesure du coût du rollback, étape de CI qui affiche cette mesure (spec 002, tâche 4). Tests seulement. Relue par 3 relecteurs. |
| 30 | 18 décembre 2026 | replays | Lecture du format texte du replay de référence, replays figés à 8 joueurs rejoués par la CI, outil `replay-check`, étape ajoutée à la procédure de `SIM_VERSION` (spec 002, tâche 6). Dans `sb_sim`, des commentaires seulement. |
| 31 | 18 décembre 2026 | rollback, replays | Entrées de référence dans le test de synchronisation à 8 joueurs, et replay enregistré sous rollback puis rejoué à l'identique (spec 002, tâche 7). Tests seulement. Relue par 3 relecteurs. |
| 32 | 18 décembre 2026 | Godot, replays | F5 enregistre la partie en cours dans `user://replays/` (spec 002, tâche 8a). Aucune règle de jeu côté Godot. Non regardé à l'écran. |
| 33 | 18 décembre 2026 | Godot, replays | F6 rejoue le dernier replay enregistré, contrôles ignorés (spec 002, tâche 8b). Le code de `SimDisplay` passe dans `host.rs`. Aucune règle de jeu côté Godot. Non regardé à l'écran. |
| 34 | 18 décembre 2026 | docs | Rapport du jour : jalon 2, PR fusionnées, décisions, vérifications à la main (`docs/rapport-jour.md`). |
| 35 | 18 décembre 2026 | docs | Spec 003 du jalon 3 (premier duel en ligne), ADR 0009 (Sabre dans `sb_sim`), 0010 (session pair à pair et transports), 0011 (affichage sous rollback) et 0012 (transport Steam) au statut « Proposé », choix provisoires du Sabre dans `docs/decisions-jour.md`. |
| 36 | 18 décembre 2026 | règles (kit, sans effet) | `KitTuning` : la recharge du dash devient un réglage par jeu, 90 dans le bac à sable comme avant ; arène du Sabre (intérieur de 1 280 × 600 px) (spec 003, tâche 1a). Aucune somme du bac à sable ne change. |
| 37 | 18 décembre 2026 | réseau, rollback | Transport en mémoire et `DuelSession` : première session pair à pair de GGRS, avec de vraies prédictions fausses corrigées par rollback, sur le bac à sable (spec 003, tâche 6). Aucun réseau réel. Relue par 3 relecteurs. |
| 38 | 18 décembre 2026 | règles (Sabre) | Squelette du Sabre dans `sb_sim` : deux combattants avec le kit, recharge du dash de 60 images, Défense sans direction horizontale réservée à la parade, temps mort de 6 images après un dash, vues du Sabre ; jeu numéro 1 dans `sb_replay` (spec 003, tâche 1b). Choix (H) dans `docs/decisions-jour.md`. |
| 39 | 18 décembre 2026 | Godot, pont | Le pont héberge le bac à sable ou le Sabre ; F4 (H) lance un Sabre local (joueur 2 immobile), replays du Sabre enregistrés et relus (spec 003, tâche 10). Aucune règle de jeu. Affichage non vu à l'écran : à vérifier à la main. |
| 40 | 18 décembre 2026 | réseau, rollback, replays | `take_confirmed` : la session rend les pas confirmés une fois chacun, et un replay en ligne fait de ces pas est la partie vraie, égal octet pour octet des deux bouts (spec 003, tâche 7a). Transport en mémoire seulement. Relue par 3 relecteurs. |
| 41 | 18 décembre 2026 | règles (Sabre) | Garde, attaque, feinte, bloc avec recul, touche et replacement du Sabre (spec 003, tâche 2). Sept choix (H) provisoires dans `docs/decisions-jour.md` : feinte, niveau du coup, recul, saut mural après un bloc. |
| 43 | 18 décembre 2026 | Godot, affichage | Affichage du Sabre lu dans les vues : lame et bras selon la garde et l'action, barre de touches, chrono, textes (spec 003, tâche 11). Aucune règle de jeu. Poses du corps du guide de style non faites (provisoire). Non vu à l'écran : à vérifier à la main. |
| 44 | 18 décembre 2026 | règles (Sabre) | Parade, désarmement, choc et ordre de résolution du Sabre (spec 003, tâche 3). Choix (H) provisoires dans `docs/decisions-jour.md` : parade et temps mort du dash, contre garanti, désarmé en plein dash, choc d'un coup qui a déjà porté. |
| 45 | 18 décembre 2026 | réseau, rollback | États de la session (interrompu, déconnecté, désynchronisé), reprise, ping et conseil d'attente ; plus aucun pas confirmé après une déconnexion ou une désynchronisation (spec 003, tâche 7b). Choix provisoires dans `docs/decisions-jour.md` : joueur déconnecté, coupure dans un seul sens. Relue par 3 relecteurs. |
| 48 | 18 décembre 2026 | règles (Sabre) | Manches, chrono de 45 s, mort subite, manche nulle, fin du match et classement du Sabre ; partie longue de 10 800 pas à sommes figées (spec 003, tâche 4). Cinq choix (H) provisoires dans `docs/decisions-jour.md`. |
| 49 | 18 décembre 2026 | réseau (pont) | Boucle en ligne du pont : le jeu lancé par Godot fait tourner une session GGRS au pas fixe, avec rollback, attente, arrêt sur panique et refus de F2/F4/F5/F6 pendant un duel (spec 003, tâche 12a, ADR 0011). Jamais vu à l'écran. |
| 50 | 18 décembre 2026 | réseau | Transport UDP local de la session de duel : messages de GGRS en `bincode` limités à 4 096 octets, source inconnue ou paquet illisible jeté ; duel de 600 pas sur la boucle locale (spec 003, tâche 8, ADR 0010). Risque noté et non résolu : un message d'entrées malformé peut faire paniquer le décodage de GGRS (ADR 0012). |
| 51 | 18 décembre 2026 | règles (Sabre), replays | Replay figé du Sabre `sabre.sbr` : un match écrit en scènes qui traverse les règles, relu à l'identique par le test et par `replay-check` ; la procédure de l'ADR 0002 s'applique désormais au Sabre, `SIM_VERSION` reste à 2 (spec 003, tâche 5). |
| 52 | 18 décembre 2026 | réseau, rollback | Sabre sous GGRS : test de synchronisation sur 3 600 pas, match entier entre deux sessions avec perte et retard (vrais rollbacks, pas confirmés et replays identiques des deux bouts), coût du rollback du Sabre mesuré (spec 003, tâche 9). Tests seulement. |
| 53 | 18 décembre 2026 | réseau (pont, Godot) | Duel UDP lancé depuis Godot par `--duel=udp --slot --local --peer`, boucle locale seulement (toute autre adresse refusée, choix provisoire dans `docs/decisions-jour.md`) ; test sans affichage à deux hôtes : 600 pas confirmés identiques avec rollbacks (spec 003, tâche 12b, ADR 0011). Jamais vu à l'écran. |
| 54 | 18 décembre 2026 | réseau (Steam) | Transport Steam de `sb_net` derrière la feature `steam` : crate `steamworks` =0.13.1, app id 480, mise en relation sans lobby (emplacement et graine tirés des deux identifiants) ; format et limites partagés avec l'UDP (`wire.rs`) ; étape de CI qui compile sans exécuter (spec 003, tâche 15, ADR 0012). Jamais lancé avec Steam : trois tests « à la main ». |

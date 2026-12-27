# Décisions et questions de la journée du 18 décembre 2026

Tom a demandé un travail en autonomie sur le jalon 2 (spec 002). Aucune question de game design n'est tranchée ici : elles sont notées pour Hugo et Tom. Les choix techniques provisoires sont marqués (H) dans le code et listés avec l'endroit où les changer.

## Questions de game design, non tranchées

| Question | Ce que fait le code en attendant | Quand trancher |
|---|---|---|
| Que devient le stickman d'un joueur déconnecté : immobile, retiré, piloté ? | Il reçoit l'entrée vide (rien n'est touché), comme le prévoit GGRS | Jalon 3 |

## Choix techniques provisoires

| Choix | Où le changer | Alternative |
|---|---|---|
| ADR 0007 (branchement de GGRS) et ADR 0008 (format des replays) écrits sans Tom, statut « Proposé » | `docs/adr/` | Tom les corrige ; le code suit |
| Limite de 2 ms pour 1 chargement, 8 sauvegardes et 9 pas à 8 joueurs | Critère 13 de la spec 002, constante du test de coût dans `crates/sb_net/tests/` | Une limite plus serrée une fois la mesure connue sur plusieurs machines |
| Touches F5 (enregistrer) et F6 (rejouer), outils de développement | Spec 002, critères 22 et 23 | Un menu, au jalon 6 |
| Plafond de 5 184 000 pas (24 h de jeu) à la relecture d'un replay : un fichier court peut annoncer des milliards de pas. L'enregistreur, lui, n'a pas de plafond | `MAX_PLAYBACK_STEPS`, `crates/sb_replay/src/playback.rs` | Pas de plafond, ou un plafond par jeu |
| F5 n'arrête rien : la partie est enregistrée en continu depuis son pas 0, F5 écrit ce qui a été joué jusque-là et l'enregistrement continue (un second F5 donne un fichier plus long). La mémoire de l'enregistrement grandit avec la partie, sans borne | `crates/sb_godot/src/recording.rs`, `game_loop.rs` | Un F5 qui démarre puis arrête : il faudrait recommencer la partie au démarrage |
| Nom des replays : `replay-AAAAMMJJ-HHMMSS.sbr`, heure UTC (une heure de moins qu'à Paris en hiver), puis `_0002`, `_0003` dans la même seconde. Un fichier existant n'est jamais écrasé | `file_name`, `crates/sb_godot/src/recording.rs` | L'heure locale |
| Une partie de plus de 24 h est écrite quand même par F5, avec un avertissement : la relecture et `replay-check` refuseront ce fichier | `Saved::message`, `crates/sb_godot/src/recording.rs` | Refuser d'écrire, ou couper à 24 h |
| F6 rejoue le dernier replay (dernier nom `.sbr` de `user://replays/` dans l'ordre des octets) au rythme du jeu. Sur un écart, la relecture s'arrête sur son image avec un texte (point, pas, sommes) jusqu'à F6 ; à la fin ou sur F6, partie neuve (pas 0, enregistrement neuf) dans l'arène d'avant la relecture. F5 et F2 sont refusés pendant la relecture (message). La partie du joueur est mise de côté, intacte, si la relecture ne démarre pas. Une panique de la simulation pendant une relecture arrête tout, comme en partie (ADR 0002) : il faut relancer le jeu. Le dernier pas d'un replay est joué mais pas affiché : la partie neuve le remplace dans la même image | `crates/sb_godot/src/host.rs`, `replaying.rs`, `godot/main.gd` | Garder l'image finale quelques secondes ; reprendre la partie mise de côté au lieu d'une partie neuve |

# Jalon 3 (spec 003), même journée, en autonomie

Tom a demandé d'enchaîner le jalon 3 sans attendre. La fiche du Sabre ne tranche pas tout : chaque point ci-dessous est codé au plus simple, marqué (H) dans la spec 003 et dans le code, et reste à trancher par Hugo. Rien ici n'est une décision de game design.

## Sabre : choix provisoires, à trancher par Hugo

| Point que la fiche ne tranche pas | Choix provisoire (le plus simple) | Alternative |
|---|---|---|
| Les deux stickmen se bloquent-ils ? | Ils se traversent, comme dans le bac à sable | Collision entre joueurs |
| Places de départ | À 400 px l'un de l'autre, à égale distance du centre, tournés l'un vers l'autre | — |
| Comment choisit-on la garde ? | Basse tant que Bas est tenu, haute sinon | Haut et Bas basculent une garde qui reste |
| Glissade au sol (Bas en courant) | Gardée : le kit n'est pas coupé | Coupée au Sabre |
| Dash avec une diagonale | C'est un dash (toute direction horizontale), dans la direction tenue | Dash horizontal seulement ; diagonale = parade |
| Temps mort de 6 images après le dash | Ni attaque, ni parade, ni dash, ni bloc ; le kit reçoit l'entrée vide | Seul le dash suivant est bloqué |
| Feinte « + 6 images » | Chaque changement de garde ajoute 6 images au reste de la préparation ; nombre de feintes illimité | La préparation repart ; une feinte par attaque |
| Niveau du coup | Garde au premier pas actif, gardée 3 pas | Garde relue à chaque pas actif |
| Zone de coup | 110 px devant le milieu du corps ; moitié haute ou basse de la boîte debout, depuis les pieds de l'attaquant | Autres mesures |
| Se déplacer pendant une attaque ou après une parade ratée (périmé depuis la série 2, n° 7 pour la parade ratée : immobile ; libre pendant l'attaque confirmé, n° 6) | Libre | Immobile |
| Joueur désarmé | Immobile de lui-même (le kit reçoit l'entrée vide), pour que le contre soit garanti comme le dit la fiche | Libre de bouger, sans dash |
| « Devant soi » | La zone de coup suit le regard du kit : reculer retourne le joueur | Regard verrouillé sur l'adversaire |
| Sens des reculs | Bloc : dans le sens où regarde l'attaquant. Choc : chacun à l'opposé de son regard | D'après les positions |
| Choc : faut-il qu'un coup porte ? | Oui, au moins un des deux coups doit donner un contact | Choc dès que deux coups sont actifs |
| Coups actifs à des niveaux différents | Chaque coup est résolu à part : celui qui porte touche | Les deux sont touchés même hors de portée |
| Début du match | 24 images de neutre | Compte à rebours |
| Action pressée hors de l'état neutre | Ignorée, sans mémoire | Gardée en mémoire |
| Bloc : faut-il faire face ? | Non | Oui |
| Qui bloque ? | Seulement un défenseur en état neutre | Aussi pendant sa préparation |
| Reculs de 120 px (bloc) et 150 px (choc) | Déplacement immédiat, arrêté par un mur | Vitesse donnée, recul sur plusieurs images |
| Après un choc | Les deux passent en récupération | Retour au neutre |
| Parade | Pare les deux niveaux, au sol et en l'air | Niveau à choisir ; au sol seulement |
| Action et Défense au même pas | L'attaque part | La parade part |
| Après une touche | Les deux reviennent aux places de départ, à l'arrêt, recharges à zéro | Écartés de 400 px autour de l'endroit de la touche |
| Chrono de 45 s | Décompté seulement en phase de combat | Décompté tout le temps |
| Pause entre deux manches | 24 images de neutre, comme après une touche | Plus long, avec la pose du gagnant |
| Double touche qui finit la manche pour les deux, ou double touche en mort subite | Manche nulle, rejouée | Les deux marquent ; la manche continue |
| Sortie des limites de l'arène (impossible en jeu, arène fermée) | Corps neuf à la place de départ de l'emplacement, temps mort du dash remis à zéro, le reste de l'état du Sabre gardé | Compter une touche |
| Garde changée au pas même de l'appui d'attaque | Ce n'est pas une feinte : la garde passe avant l'attaque dans l'ordre d'un pas (ADR 0009), le coup part avec la nouvelle garde | Feinte dès le pas de l'appui |
| Garde changée au premier pas actif | Ce n'est pas une feinte : elle fixe le niveau du coup | Niveau figé à la fin de la préparation |
| `attack_level` pendant la préparation | Suit la garde du moment (le niveau qu'aurait le coup s'il partait maintenant) | Niveau figé à l'appui |
| `phase_since` de l'arrêt sur image | Premier pas de la phase (101 pour une touche au pas 100), comme `phase_since` = 1 au début du match ; il peut donc dépasser le pas affiché d'une unité | Pas de la touche |
| Vitesse du défenseur après le recul d'un bloc | Gardée s'il est libre ; vitesse x à 0 s'il est arrêté par un mur | Vitesse remise à 0 dans tous les cas |
| Replacement après une touche | Le temps mort du dash revient aussi à 0, comme les recharges ; garde, score et signaux gardés | Temps mort gardé |
| Saut mural au pas suivant un bloc contre un mur | Vaut en l'air et hors dash : au sol le kit donne un saut normal, et pendant un dash le kit refuse le saut mural (règles du kit, non modifiées) | Changer le kit pour le Sabre |
| Après la fin du match | La simulation ne fait plus qu'avancer son compteur | — |
| Actions écrites par une parade réussie ou un choc (provisoire) | Écrites dès la résolution du pas de la parade ou du choc, avec `action_since` = pas suivant, leur premier pas (comme `phase_since`) : à la fin du pas 103, l'attaquant paré est déjà `Disarmed` depuis 104 et le défenseur `Neutral` depuis 104. Conséquence d'affichage : les vues montrent le désarmé et la récupération du choc dès le pas de la résolution, une image avant la convention (la touche, elle, garde `action_since` = pas de la touche) | Coup actif et parade gardés jusqu'à la fin du pas 103, changement au pas 104 (un champ de plus dans l'état) |
| Déplacement pendant la fenêtre de parade (provisoire) | Libre, dash compris, comme pendant la parade ratée (périmé depuis la série 2, n° 7 : la parade ratée est immobile) : le kit ne reçoit l'entrée vide que pendant le temps mort et le désarmement (ADR 0009) | Immobile pendant la fenêtre, ou sans dash |
| Parade pendant un dash (provisoire) | Permise : un dash n'est pas un temps mort (comme l'attaque). Pendant le temps mort, la parade n'agit pas (critère 8) : une fenêtre ouverte avant ne pare plus dès que le temps mort commence, le coup touche | La fenêtre pare jusqu'au bout, temps mort compris |
| Temps mort du défenseur après une parade réussie (provisoire) | Remis à 0, pour que le contre pressé au pas suivant parte toujours (critère 21) | Le temps mort court toujours : contre non garanti après un dash |
| Désarmé en plein dash (provisoire) | Le dash s'arrête net (compteur et vitesse à 0, sans temps mort après, le désarmement dure plus longtemps) : le désarmé reste à portée du contre. Fait dans le Sabre, sans toucher au kit | Le dash se finit (jusqu'à 8 pas) : le désarmé peut traverser l'adversaire et sortir de portée |
| Choc et coup qui a déjà porté (provisoire) | Un coup qui a déjà porté (touche, bloc) ne fait plus de choc, d'après le critère 16 | Tout coup actif fait choc |
| Garde pendant une action (provisoire) | Suit toujours Bas, désarmé compris : elle ne sert qu'au niveau d'un coup ou d'un bloc | Garde figée pendant le désarmement ou la parade |
| Affichage du Sabre : poses du corps | Le corps garde la pose du kit ; seuls les bras et la lame changent. Le guide de style demande une garde basse accroupie, un corps armé, un recul à la parade et un buste en arrière au désarmé : rien de cela n'est dessiné | Poses du corps du Sabre, à faire avec le kit d'animation que Tom choisira |
| Texte « MANCHE n » | Montré en phase neutre seulement quand les deux joueurs ont toutes leurs touches (le neutre suit aussi chaque touche) | Montré à chaque neutre, ou déclenché par un signal de la simulation |
| Couleur de la lame | Gris acier pour les deux joueurs ; le corps garde la couleur du joueur | Lame à la couleur du joueur |
| Flash blanc de la touche | Un pas de simulation, au pas de la touche (`hit_at` = pas affiché) : hors ligne et en relecture. En ligne, depuis le 25 décembre (`feat/006-flash-en-ligne`), 3 pas affichés à partir du moment où la touche est découverte | Une image affichée exacte, ou quelques pas |
| Égalité à la fin du chrono (provisoire) | Mort subite dès la fin du pas où le chrono passe à 0 : ni pause, ni replacement, le combat continue, les touches restent ce qu'elles sont, le chrono reste à 0 | Une pause de 24 images et un replacement avant la mort subite ; touches remises à 3 |
| Touche au dernier pas du chrono qui laisse un meneur (provisoire) | La touche compte, puis le chrono est jugé à la fin de l'arrêt sur image : la manche est comptée au pas 105, pas au pas 101 de la convention « fin du chrono » | Manche comptée au pas 101, sans arrêt sur image |
| Touche au dernier pas du chrono qui laisse les deux à égalité (provisoire) | La touche compte, puis le chrono est jugé à la fin de l'arrêt sur image : mort subite à partir du replacement (pas 105), touches gardées | Manche nulle ; touches remises à 3 |
| Manche finie au chrono pendant une attaque (provisoire) | Les attaques et actions en cours sont annulées au pas où la manche est comptée (neutre depuis ce pas), comme par une touche | Actions gelées dans leur état |
| Valeurs en phase `Over` (provisoire) | `last_round_winner` vaut le gagnant de la dernière manche, donc du match (une manche nulle ne finit jamais le match) ; touches, `round`, chrono, `sudden_death`, actions et positions restent ceux de la fin de la dernière manche, personne n'est replacé. L'affichage lit le gagnant dans `rounds_won`, comme le classement | `last_round_winner` à 255 ; replacement et remise à neuf |

## Joueur déconnecté (question ouverte depuis le jalon 2)

La fiche du Sabre répond pour les duels : pause automatique, forfait après 60 s. Choix provisoire, le plus simple : quand l'adversaire ne répond plus, la fenêtre de prédiction de GGRS se remplit et la partie s'arrête d'elle-même des deux côtés (c'est la pause) ; si les messages reviennent avant 60 s, elle reprend ; à 60 s, GGRS déclare la déconnexion et le jeu affiche la victoire par forfait. Pas de retour possible après 60 s ni en relançant le jeu, et le forfait est annoncé par le pont à chaque joueur resté en ligne, pas par le classement de la simulation. Pour les jeux à 8 (bot, vote de pause), la question reste entière : jalon 4.

## Choix techniques provisoires du jalon 3

| Choix | Où le changer | Alternative |
|---|---|---|
| ADR 0009 à 0012 écrits sans Tom, statut « Proposé » | `docs/adr/` | Tom les corrige ; le code suit |
| Steam derrière une feature de compilation `steam` (ADR 0012) | `crates/sb_net/Cargo.toml`, `crates/sb_godot/Cargo.toml` | Dépendance toujours active, bibliothèque Steam copiée à chaque build |
| Mise en relation sans lobby : identifiant de l'adversaire donné au lancement (`--duel=steam --peer=…`, ou `--duel=udp …` sur la boucle locale) | Spec 003, critères 45 et 55 | Lobby Steam, au jalon 6 |
| Désynchronisation vérifiée toutes les 10 images ; interruption signalée après 1 s | ADR 0010 | Autres valeurs après mesure |
| Coupure d'un seul sens : une session bloquée fenêtre pleine passe à « interrompu » après le délai d'interruption et à « déconnecté » après le délai de déconnexion, comptés depuis le début du blocage | ADR 0010, point 3 ; `crates/sb_net/src/session.rs` | Laisser GGRS seul (déconnexion vers 120 s pour le bout qui reçoit encore) ; message de déconnexion explicite entre pairs |
| Désynchronisation vue d'un seul côté (rapport de somme perdu) : l'autre bout finit en interruption puis déconnexion, et le pont y annonce un forfait | ADR 0010, point 2 | Message de désynchronisation renvoyé jusqu'à accusé de réception |
| Lissage des corrections en 6 images, pas de lissage au-delà de 96 px ; un son n'est pas rejoué si son pas avance de 8 pas ou moins | ADR 0011 | À régler au premier duel réel |
| `SIM_VERSION` reste à 2 pendant l'écriture du Sabre (exception écrite à l'ADR 0002, jusqu'au replay figé) | Spec 003, hors périmètre ; ADR 0009 | Une version par jeu |
| Graine fixe pour le duel en UDP local ; le bac à sable accepte l'arène du Sabre | Spec 003, critères 45 et 2 | Graine échangée ; arène réservée au Sabre |
| Duel en UDP refusé hors de la boucle locale (`--local` et `--peer` en 127.0.0.0/8 ou `[::1]`) ; le duel entre deux PC passe par Steam | Spec 003, critère 45 ; ADR 0010 point 4 ; `crates/sb_godot/src/duel.rs` | Accepter un réseau local de confiance, avec un avertissement |
| Touche F4 pour le Sabre local ; avertissement de ping au-dessus de 150 ms affiché en jeu faute de lobby | Spec 003, critères 42 et 48 | Un menu, au jalon 6 |
| Ping : affiché en haut à droite pendant tout le duel, « — » sans mesure (GGRS ne mesure rien pendant la synchronisation ; un `Some(0)`, fréquent sur la boucle locale où l'aller-retour vaut vraiment 0, est affiché « < 1 ms »). L'avertissement au-dessus de 150 ms ne peut donc venir qu'en jeu, après une mesure, pas « pendant la synchronisation » comme l'écrit la spec | Spec 003, critère 48 ; ADR 0010 (limites de `ping_ms`) ; ADR 0011 | « — » pour 0 (mais le ping resterait « — » sur la boucle locale) ; une mesure à nous pendant la poignée de main (changement de `sb_net`) ; un écran d'avant-match avec le lobby, au jalon 6 |
| Textes du duel : pause avec les secondes avant forfait, « Victoire par forfait » pour le joueur resté (couleur de son joueur), écran d'erreur pour la désynchronisation et l'erreur de rollback ; wording provisoire, texte d'interface clair et gris, jamais rouge-orangé ni jaune | Spec 003, critère 49 ; `crates/sb_godot/src/online_texts.rs` | Wording et mise en page de Hugo |
| À vérifier à la main (duel à deux fenêtres) : le ping se met à jour au moins une fois par seconde (critère 48). Le pont le relit à chaque image et GGRS échange ses rapports toutes les 200 ms, mais aucun test ne mesure la fréquence | Spec 003, critère 48 | Test en temps réel de la fréquence |
| Après une désynchronisation, le fichier de replay de chaque bout est cohérent avec lui-même mais peut différer de celui de l'adversaire (les derniers pas diffèrent, ADR 0010) ; F5 l'écrit quand même | Spec 003, critère 47 ; ADR 0010 | Ne rien écrire après une désynchronisation |
| Replay du duel : l'enregistrement tourne toujours pendant un duel (mémoire de même nature que la partie locale), aucune autre copie des pas confirmés ; une nouvelle partie après la fin d'un duel jette l'enregistrement non écrit | Spec 003, critère 47 ; ADR 0011 | Écriture automatique en fin de duel ; borne de mémoire |
| Partie longue à sommes figées du Sabre (critère 9) : 10 800 pas, matchs enchaînés (un match neuf, graine suivante, 60 pas après `Over`), entrées tirées en lisant la partie ; graine du tirage choisie parmi celles qui traversent touches, blocs, parades réussies, chocs, manches aux touches et au chrono, mort subite et fins de match. La manche nulle, trop rare au tirage, n'est vérifiée que par les tests unitaires. À recopier (`FROZEN_SABRE_RUN`) à chaque montée de `SIM_VERSION` : la procédure de la constante a été complétée à la tâche 5 | `crates/sb_sim/tests/sabre.rs` | 3 600 pas d'un seul match ; tirage qui force une manche nulle |
| Transport Steam (tâche 15, provisoire) : un seul pair par socket ; un pair égal au joueur local est refusé (`SteamError::SelfAsPeer`, et `SteamPairing::new` rend `None`) ; aucun contrôle de la forme de l'identifiant donné (compte individuel, univers public) : un identifiant faux ne se connecte jamais et finit en déconnexion | `crates/sb_net/src/transport/steam.rs`, `steam/client.rs` | Vérifier la forme de l'identifiant au lancement, avec un message |
| Graine du duel Steam : FNV-1a 64 bits des deux identifiants, le plus petit d'abord, chacun en petit-boutiste (ADR 0012, point 4) ; valeur figée par un test | `SteamPairing::new`, `crates/sb_net/src/transport/steam.rs` | Graine tirée par l'emplacement 0 et envoyée à l'autre. Limite connue : même tirage à chaque revanche entre deux mêmes joueurs, connu à l'avance de qui connaît l'identifiant adverse (à revoir au lobby du jalon 6) |
| Duel par Steam dans le jeu (tâche 16, provisoire) : `--duel=steam --peer=<identifiant>` ; `--duel=steam` seul affiche l'identifiant Steam du joueur (à l'écran en haut à droite et dans la sortie) sans ouvrir de duel ; l'identifiant reste affiché pendant le duel | `crates/sb_godot/src/duel_steam.rs`, `godot/main.gd` | Un menu avec un champ à remplir, ou le lobby du jalon 6 |
| Forme de l'identifiant Steam vérifiée au lancement par le pont (32 bits hauts `0x0110_0001`, compte non nul) : remplace, pour le jeu, le « aucun contrôle » de la tâche 15. Un code ami est refusé avec un message, pas converti | `SteamRequest::parse`, `crates/sb_godot/src/duel_steam.rs` | Accepter le code ami (numéro de compte) et le convertir ; ne rien vérifier |
| Bibliothèque Steam copiée par un script à côté du pont de `target/debug/` (Godot lancé depuis le dépôt charge le pont de debug) ; deux scripts, PowerShell en ASCII pur (Windows PowerShell 5.1 lit un script sans BOM dans la page de code locale) et Bash | `scripts/steam/` | Copie faite par un `build.rs` de `sb_godot` (écrirait hors de `OUT_DIR`) ; export du jeu |
| Lissage (tâche 14) : l'écart est mesuré à chaque `advance` qui rejoue des pas, décalage en cours compris, seuil de 96 px sur ce total ; retour linéaire en 6 pas de simulation sur l'instant d'affichage ; appliqué dans le pont à l'origine du squelette, de la lame, des barres et de la caméra, pas à la boîte de F1. Sons de touche et de parade provisoires générés par le code (`sabre_sounds.gd`), mêmes règles que le refus de dash | ADR 0011 ; spec 003, critères 50 et 51 | Retour exponentiel ; sons en fichiers audio |
| Limites connues du lissage et des signaux (tâche 14), non corrigées : une rafale de vrais signaux espacés de 8 pas ou moins ne fait qu'un son en ligne ; le flash de touche d'un pas peut manquer (touche découverte par un rollback, image à plusieurs pas) alors que son son part ; la caméra suit le joueur 0, donc l'adversaire sur le PC de l'emplacement 1 ; des écarts répétés dans le même sens s'empilent jusqu'à 96 px puis la vraie position est montrée d'un coup **En partie dépassé le 25 décembre** (`feat/006-flash-en-ligne`) : en ligne, une touche découverte par un rollback flashe 3 pas. | ADR 0011 | Caméra sur le joueur local ; flash de plusieurs pas |

# Kits d'animation de transition (spec 004), 18 décembre 2026

Tom a demandé les animations souples de base, et un réglage de debug pour choisir entre les trois kits de la PR 42. Aucune règle de jeu n'est touchée ; ce qui suit est de l'affichage, provisoire, et reste à trancher par Hugo ou Tom.

| Choix provisoire | Où le changer | Alternative |
|---|---|---|
| Kit souple par défaut ; F7 passe au kit suivant, `--anim-kit=souple\|sec\|lourd` choisit au lancement ; jamais enregistré | `godot/main.gd`, `crates/sb_godot/src/anim_kit.rs` (`Kit`) | Un vrai réglage dans le menu, au jalon 6 |
| Pas d'historique des vues dans le pont : une seule pose mémorisée par joueur (celle à l'écran), la transition repart d'elle. Sans accents ni inertie des extrémités | `Animator`, `crates/sb_godot/src/anim_kit.rs` | Anneau de 24 vues par joueur : un ADR |
| Horloge d'animation = temps d'affichage en pas fractionnaires (6 pas au plus par image), pas le numéro de pas | `advance_animators`, `crates/sb_godot/src/display.rs` | Accrocher aux pas de simulation |
| Les poses du Sabre restent celles de `sabre_display.rs` (lame de 48 px, pas 44 ; sauf le plongeant, 58 px depuis la série 2 de Hugo, n° 12) ; seuls la main libre, le corps et la hanche passent par le kit, la lame et sa main restent exactes | `sabre_display.rs`, `anim_kit.rs` (`free_arm_role`) | Poses du Sabre de la fiche, quand Hugo les aura tranchées |
| Quatre retouches de bras dans les poses clés : saut montant (mains à 26,5 px de l'épaule), chute (main éloignée à 13,5 px), saut mural (26 et 25 px), dash avant (21,5 px, la fiche donne 24,5 px qui ne tient pas sur ce squelette) | `pose_rig`, `crates/sb_godot/src/skeleton.rs` | Autres silhouettes, ou limite de bras plus large |
| Bras libres à 6 px de la boîte au plus, y compris au Sabre : la parade ratée et le désarmement jetaient la main jusqu'à 9,5 px plus loin | `ARM_OVERSHOOT`, `fit_in_box`, `anim_kit.rs` | Limite plus large pour ces deux états |
| Recul au bloc et au choc : buste 0,10 rad, tête 0,06 rad, hanche 1,5 px, courbe du kit | `REACTION_*`, `anim_kit.rs` | Pas de recul |
| Demi-tour sans changement de pose : l'image à l'écran est conservée (miroir), puis transition courte | `Animator::advance`, `anim_kit.rs` | Retournement immédiat |
| Garde-fou de la boîte : un point qui sortirait est ramené au bord (jamais une pose clé) | `fit_in_box`, `anim_kit.rs` | Décaler et tasser le corps comme les fiches |
| Laissés de côté : accents (poussée, réception, fente), inertie des extrémités, buste et hanche propres au Sabre (les fiches les décrivent pour des poses que le dépôt n'a pas) | spec 004, « Hors périmètre » | À reprendre avec l'anneau d'historique et les poses du Sabre de Hugo |


# Spec 005 (retours du premier duel), 19 décembre 2026, en autonomie

Tom a demandé de finir la spec 005 sans attendre. Pour chaque question encore ouverte pour Hugo, le choix marqué (P) dans la spec est pris, provisoire. Aucune autre question de game design n'est tranchée : ce que la spec ne dit pas est codé au plus simple et listé ici pour Hugo.

## Choix (P) de la spec, pris tels quels

| Question de la spec | Choix provisoire (P) | Alternative |
|---|---|---|
| Question 3, critère 8 : l'étourdi peut-il bouger ? | Il peut se déplacer et sauter ; il ne peut ni attaquer, ni parer, ni dasher. **Attention** : la spec écrit « comme le désarmé d'aujourd'hui », mais le désarmé d'avant était immobile (kit à l'entrée vide). Le texte (P) est suivi à la lettre ; conséquence : le contre après une parade n'est plus garanti, l'étourdi peut fuir | Figé sur place 30 pas, contre garanti comme le dit la fiche |
| Question 5, critère 12 : manette | Parade sur B, dash sur la gâchette droite (seuil 0,5) | Autres boutons |
| Critère 13 : parade et dash pressés au même pas | La parade l'emporte, le dash ne part pas | Le dash l'emporte |

## Tâches 3 et 6 : points que la spec ne tranche pas, codés au plus simple

| Point | Choix provisoire | Alternative |
|---|---|---|
| « Jamais de dos » | Le défenseur pare seulement s'il regarde dans le sens opposé à l'attaquant **et** vers lui ; au même x avec des regards opposés, il pare. Le seul sens des regards ne suffisait pas pour le cas limite « dos à dos » de la spec | Seulement les sens des regards |
| Parade refusée et dash au même pas | Le dash n'est supprimé que si la parade s'ouvre vraiment ; si elle est refusée (pendant sa propre attaque par exemple), le dash part | Dash toujours supprimé |
| Action et parade au même pas | L'attaque part, comme le choix (H) d'avant | La parade part |
| « Dash en cours » pour refuser la parade | Un pas où le dash était encore actif au début du pas ; un dash-saut compte | — |
| Fenêtre de parade déjà ouverte, puis dash | Le dash reste libre ; la fenêtre pare pendant le dash mais pas pendant son temps mort (comme avant) | Dash interdit pendant la fenêtre |
| Attaquant paré en plein dash | Son dash s'arrête net (comme avant) | Le dash se finit |
| Ancienne commande | Clic droit et B faisaient aussi Défense : ils ne font plus que la parade. Une commande = une action | — |
| Étourdi pendant le temps mort de son dash | Il ne bouge pas pendant ces pas (6 au plus) : le temps mort donne toujours l'entrée vide au kit, étourdi ou non | L'étourdi bouge même pendant le temps mort |

## Tâche 4 (une seule garde) : choix (P) et points non tranchés

| Point | Choix provisoire | Alternative |
|---|---|---|
| Question 1, critère 4 : zone de coup avec une seule garde | (P) La moitié haute de la boîte, comme l'ancienne garde haute, 110 px et 3 pas inchangés. Constaté : un défenseur debout est touché si ses pieds sont moins de 96 px plus haut ou moins de 48 px plus bas que ceux de l'attaquant ; **un défenseur en glissade sur le même sol passe sous le coup** | Toute la hauteur du corps |
| Question 6 : coup plongeant | (P) Inchangé : un attaquant qui tombe de 60 px touche encore un défenseur au sol | — |
| « La direction verticale ne fait plus rien au Sabre » | Vrai pour les règles du Sabre ; le kit de mouvement garde Bas et Haut (glissade, dash en diagonale), il est hors périmètre | Couper aussi la glissade au Sabre |
| Choc de deux coups | Sans niveau, deux coups actifs dont un donne un contact font toujours un choc. **Conséquence** : deux touches au même pas et la manche nulle ne peuvent plus arriver en jeu ; le comptage d'une double touche et de la manche nulle (fin de l'arrêt sur image) est gardé et testé depuis un état posé à la main ; la résolution des coups, elle, ne peut plus produire deux touches au même pas | Les coups croisés touchent tous les deux |
| Ordre de résolution d'un contact | Parade, puis choc, puis touche | — |
| Affichage | Dessins de garde basse et planche « garde basse » supprimés. `docs/guide-de-style.md` (ligne « Garde basse ») n'a pas été touché : à mettre à jour par Hugo avec la fiche | — |
| Fichiers figés du Sabre régénérés sans monter `SIM_VERSION` | Elle reste à 3 aux tâches 4 et 5 (critère 19 de la spec 005) : aucun build de version 3 n'a été diffusé, le paquet du 18 décembre est en version 2. Le replay figé final est celui de la tâche 8 | Une version par tâche de règles |

## Tâche 5 (après une touche) : choix (P) et points non tranchés

Touche au pas 100 : arrêt sur image aux pas 101 à 104, reprise au pas 105 sans replacement, touché invincible des pas 105 à 134, premier coup qui peut le toucher de nouveau au pas 135.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Question 4, critère 15 : arrêt sur image | (P) Gardé, 4 pas | Supprimé |
| Question 4, critère 16 : l'invincible peut-il agir ? | (P) Il se déplace, attaque et pare ; sa touche compte | Il ne peut pas attaquer |
| Coup sur un invincible | Aucun contact du tout : ni touche, ni recul, ni parade. Un invincible qui presse la parade ne pare rien et finit en parade ratée (18 pas) | La parade d'un invincible réussit et étourdit |
| Coup de l'invincible contre un coup de l'autre | Choc, avec le recul des deux, comme avant | Pas de choc |
| Invincible qui touche à son tour | Son invincibilité ne baisse pas pendant l'arrêt sur image de sa propre touche : 30 pas de combat au total | Décomptée pendant l'arrêt sur image |
| Actions en cours au moment d'une touche | Toutes annulées vers le neutre, étourdi et parade ratée compris (comme avant) | L'étourdi continue |
| Corps au moment d'une touche | Tout est gardé : positions, vitesses, dash en cours, recharges, temps mort du dash (il reprend après l'arrêt sur image) | Vitesses remises à 0 |
| Touche au dernier pas du chrono qui laisse une égalité | Mort subite dès la reprise (pas 105), sans replacement, le touché est invincible | Replacement et neutre avant la mort subite, comme avant |
| Fin de manche | Une manche comptée efface toute invincibilité restante, celle de l'attaquant comprise | — |
| Ordre d'un pas de combat | Résolution des coups, baisse de l'invincibilité, chrono, puis invincibilité des joueurs touchés à ce pas | — |

## Tâche 7 (pose d'étourdi, clignotement) : formes provisoires (P), affichage seulement

| Point | Choix provisoire | Alternative |
|---|---|---|
| Critère 9 : pose d'étourdi | Lame qui pend presque à la verticale, pointe vers le sol (main de la lame à 6 px devant et 26 px sous l'épaule, lame à 100°), bras libre qui pend ; le corps garde la pose du kit | Buste en arrière, pose du corps propre au Sabre (guide de style) |
| Critère 17 : clignotement d'invincibilité | Opacité de la couleur du joueur seulement (corps, bras, lame) : 3 pas à 35 %, 3 pas pleins, en alternance, calculé depuis `invincible_left` ; les 3 derniers pas sont pleins ; l'arrêt sur image est atténué, le flash blanc de touche reste plein. Aucune couleur nouvelle | Contour, autre cadence, clignotement plus rapide à la fin |

# Spec 006, tâche 7 : déconnexion à N, décision de Tom (19 décembre 2026)

**Décision de Tom : option 3** de `docs/specs/006-experience-deconnexion.md`. À N joueurs, une déconnexion finit la session pour tout le groupe, comme au duel. La politique `Continue` de l'ADR 0014 n'est pas codée : avec GGRS 0.13.0 tel quel, un survivant qui continue peut paniquer (tâche 6).

**Conséquence** : une soirée à 8 s'arrête pour un seul départ (ou une seule coupure de lien). La question H10 de Hugo (que fait le groupe quand un joueur part, combien de temps il attend) reste ouverte pour la suite : y répondre autrement que « fin pour tous » demandera une copie corrigée de GGRS ou un autre transport (plan B).

| Point | Choix technique provisoire | Alternative |
|---|---|---|
| Qui un blocage attend | Les pairs dont la dernière entrée reçue par GGRS est la plus ancienne, lue dans l'`ack_frame` des messages que GGRS leur envoie (forme privée de GGRS 0.13.0, version figée) ; égalité : tous, l'état nomme le plus petit emplacement | Le pair au plus long silence (faux pour les tiers d'une coupure de lien, tous envoient leur maintien) ; les statuts `Predicted` (jamais corrigés si la prédiction était juste) |
| Ce que le coupé lui-même nomme | Les pairs qu'il a entendus en dernier le moins loin (tous s'ils étaient au même pas) : il ne sait pas que c'est lui qui est coupé | Tous les pairs ; « vous êtes déconnecté » quand tous se taisent |
| Coupure d'un seul lien A–B | A nomme B, B nomme A ; les autres nomment A ou B (ou les deux), qu'ils attendent vraiment | — |
| Plusieurs `Disconnected` de GGRS au même appel | Tous dans la liste, l'état nomme le plus petit (l'ordre de GGRS suit une table de hachage) | Le premier lu |
| Lectures pour le pont | `disconnected()`, `interrupted()`, `waiting_for()`, `PeerLink::Interrupted` aussi pour un pair attendu ; aucun nouvel état | Un état `TooFewPlayers` (lié à `Continue`, non codé) |
| Échéance de la poignée de main | 30 s dans `SessionSettings::group()`, `None` au duel ; erreur `NetError::SyncTimeout { missing }`, état `Failed` | État `SyncFailed` (ADR 0014) : une variante de plus à gérer dans le pont |
| Délai de déconnexion d'un groupe | Celui du duel, 60 s, inchangé | 10 s (valeur (H) de l'ADR 0014, liée à H10) |
| Mesure des délais | Horloge de la session (`SessionClock`), réelle en jeu, à la main dans les tests | `sleep` et seuils de temps réel |
| Texte du pont pour `SyncTimeout` | Une ligne provisoire dans `sb_godot/src/online_texts.rs` (« la synchronisation n'a pas abouti à temps »), seulement pour que l'appariement exhaustif compile ; le vrai texte de groupe reste à la tâche du pont | — |

# Spec 006, tâche 23 : mesures à 8 joueurs, 19 décembre 2026, en autonomie

**Sur le bac à sable, pas sur le Roi de la plateforme**, qui n'existe pas (ses règles attendent Hugo). 8 sessions dans un processus, réseau simulé en mémoire, 3 600 pas d'entrées tirées, 2 images de délai, 8 de prédiction (`crates/sb_net/tests/group_measures.rs`). Chiffres d'une exécution en release ; ils bougent un peu d'une exécution à l'autre, car GGRS cadence ses relances sur l'horloge réelle.

| Profil | Appels sans nouveau pas (fenêtre pleine) | Pas rejoués par seconde, par machine | Profondeur max de rollback | Débit envoyé par machine |
|---|---|---|---|---|
| bon (33 ms à sens unique, perte 1 %) | 0 % | 58 (pire machine : 118) | 6 | 43 ko/s |
| moyen (67 ms, perte 2 %) | 0,4 % (pire machine : 0,5 %) | 167 (230) | 7 | 51 ko/s |
| mauvais (117 ms, perte 5 %) | 15 à 17 %, **surestimé** (voir plus bas) | 290 | 7 | 58 ko/s |

- Limites (H) de la spec tenues : fenêtre pleine sous 1 % (« bon ») et 5 % (« moyen »), débit sous 64 Kio/s. Aucune erreur ni désynchronisation, pas confirmés et replays identiques chez les 8.
- Coût en release, bac à sable à 8 : rollback complet (1 chargement, 8 sauvegardes, 9 pas) 11 µs, image sans rollback 1,5 µs. Limite : 2 ms.
- Le débit compte les octets sérialisés, sans les en-têtes UDP ni Steam : le vrai débit sera plus haut. La marge sous 64 Kio/s est faible sur « mauvais » (90 %).
- Le chiffre de fenêtre pleine de « mauvais » ne vaut pas pour un vrai joueur : quand tout est bloqué, le test tourne à vide jusqu'à la relance de GGRS (200 ms d'horloge réelle), ce qui compte environ 200 appels là où une machine à 60 images par seconde en compterait une douzaine.

| Choix provisoire | Où le changer | Alternative |
|---|---|---|
| La limite de débit n'est affirmée par le test que sur « bon » et « moyen » ; « mauvais » est affiché sans limite | `group_measures.rs` | L'affirmer partout : risque d'échec sur une machine de CI lente, une part du trafic suivant l'horloge réelle |
| Limites (H) gardées telles quelles (1 %, 5 %, 64 Kio/s, 2 ms) | Spec 006, critères 24 et 28 ; question T5 | Les resserrer après la mesure sur le Roi |

Jamais mesuré : le Roi, le ping, le débit réel en UDP ou par Steam, plus de 2 PC.

# Spec 006, tâche 20 : lancement et textes à N, 19 décembre 2026, en autonomie

**Sur le bac à sable** (le Roi n'existe pas), réglages `SessionSettings::group()`. Pont : `sb_godot/src/room.rs`, `online_texts.rs`, `online_hud.gd`, `main.gd`. Test Godot : `godot/tests/room_udp_test.gd` (3 hôtes UDP). Wording provisoire, en français, gris, jamais rouge-orangé ni jaune.

| Point | Choix technique provisoire | Alternative |
|---|---|---|
| Arguments UDP | `--room=udp --slot=<n> --local=<ip:port> --peers=<ip:port>,<ip:port>,...` : `--peers` liste les adresses de **tous** les joueurs, la vôtre comprise, dans l'ordre des emplacements, la même sur chaque instance ; `--local` doit être `peers[slot]` (sinon refus au lancement). Boucle locale seulement, 2 à 8 adresses distinctes de même famille, graine fixe | `--peers` sans soi-même (les N − 1 autres, l'emplacement étant donné par `--slot`) : une liste différente par instance, plus de risques d'erreur |
| Arguments Steam | `--room=steam --ids=<liste>` ou `--ids-file=<fichier>` (un identifiant par ligne, `#` commentaire), les deux ensemble refusés ; `--room=steam` seul affiche l'identifiant ; forme de chaque identifiant vérifiée comme au duel ; sans la feature `steam`, même refus que le duel | Un seul argument `--ids` (fichier si le texte existe comme chemin) |
| Textes de groupe à partir de | 3 joueurs. Un groupe de 2 lancé par `--room` garde les textes du duel (forfait compris) : à 2, la fin par déconnexion est un forfait (`Session::status`) | Textes de groupe dès 2 |
| Synchronisation | « Synchronisation : n sur N−1 prêts. » puis « Manque : J3. » / « Manquent : J2, J5 et J7. » (J1 à J8 = emplacement + 1) | Barre ou liste d'états par joueur |
| Attente | Fenêtre pleine : « En attente de J3 et J6. » (`waiting_for`), texte teinté de la couleur (ADR 0005) du premier joueur attendu (critère 35). Interruption : « Connexion interrompue : la partie est en pause. / On attend J3. Fin de la partie pour tout le groupe dans n s si la connexion ne revient pas. » (`interrupted`, sinon l'emplacement de l'état) | Ne rien écrire avant l'interruption (la fenêtre pleine peut clignoter) |
| Déconnexion | « J2 est déconnecté : la partie est terminée pour tout le groupe. » (« J2 et J3 sont déconnectés… »), d'après `disconnected()`. Ni « forfait » ni « la partie continue », aucune teinte de vainqueur | Texte d'écran d'erreur |
| Échéance de synchronisation | « Erreur de la partie en ligne : la synchronisation n'a pas abouti en 30 s : J3 et J6 n'ont pas répondu » (remplace la ligne provisoire de la tâche 7 ; le duel garde la sienne). `Session::poll` arrête la session sans rendre d'erreur : la boucle reconnaît le passage de la synchronisation à l'échec et lit les manquants dans `sync_progress` | — |
| Désynchronisation | « …les machines du groupe ne calculent plus la même partie (contrôle du pas n). Cause possible : la liste des joueurs (identifiants ou adresses) n'est pas la même sur toutes les machines. » Plus d'« adversaire » | Détecter la liste différente au lancement (échange d'une empreinte de la liste, ADR 0014, conséquences) |
| Ping | Ligne principale « Ping max : 12 ms » (« — », « < 1 ms » comme le duel) et une ligne par pair sous elle (« J2 : 12 ms », « J3 : — », « J5 : déconnecté »), en gris ; avertissement au-dessus de 150 ms sur le maximum | Colorer le nom du pair avec sa couleur de l'ADR 0005 |
| Lecture du groupe | `OnlineLoop` relit `sync_progress`, `peers`, `waiting_for`, `interrupted`, `disconnected` à chaque image d'un groupe (dès la création) | Les lire seulement à l'affichage |

Pas dans la CI : `godot/tests/room_udp_test.gd` n'est pas dans la liste de `scripts/ci/godot-smoke.sh`, et la CI n'a pas été modifiée (consigne). À ajouter par une tâche qui a le droit de toucher le script, avec le même `timeout` que `duel_udp_test.gd`.


# Spec 006, tâche 22 : relevé des compteurs et essai à 8, 19 décembre 2026, en autonomie

**Sur le bac à sable** (le Roi n'existe pas). Pont : `sb_godot/src/report.rs` (mise en texte pure, testée sans Godot), `host.rs`, `display.rs`, `main.gd`. Test Godot : `godot/tests/room_udp_8_test.gd` (8 hôtes UDP, un processus). Script : `scripts/dev/room-local.sh`.

**Format du relevé** : un fichier texte, une ligne `nom valeur`, emplacements seulement (numéros 0 à N−1). En tête, écrit par le pont : `game` (`sandbox`), `state` (`running`, `synchronizing`, `interrupted`, `disconnected`, `desynchronized`, `failed`), puis selon l'état `disconnected_slots 0,2`, `desync_step n`, `failure <message court>` ou `interrupted_slot n`, puis `confirmed_steps n` (pas confirmés de l'enregistrement). Suit le texte de `SessionCounters` tel quel (`players`, `local_slot`, `new_steps`, ..., `peerK.*`). Sans session (panique), le pont écrit `players` et `local_slot` à la place du bloc. Le message d'échec passe par `scrub` : tout mot qui contient une adresse IP ou 15 chiffres de suite ou plus devient `[masqué]`.

**Quand** : à la fin de la session (une seule fois, à la première image dans un état final, dans `SimDisplay.update`) ; avec F5, au même moment que le replay (même dossier, nom `replay-...counters.txt`) ; à la fermeture de la fenêtre (sauf s'il est déjà écrit à la fin) ; à la sortie de `--quit-after`. Seulement pour un groupe lancé par `--room` : le duel (`--duel=`) n'écrit rien de plus. Une erreur d'écriture est affichée (message de F5, sortie de Godot) et ignorée.

**Arguments** (après `--`) : `--report-file=<chemin>` (sinon `counters-slot<i>-<secondes unix>.txt` dans le dossier des replays, quand rien n'a été écrit par F5) ; `--quit-after=<pas>` (entier positif, sinon refus avec message ; sans effet hors d'une partie en ligne ; l'instance écrit son relevé puis quitte, aussi si la partie finit avant : déconnexion, désynchronisation, échec).

| Choix provisoire | Où le changer | Alternative |
|---|---|---|
| Durée de la synchronisation non écrite : la session ne la mesure pas, et le pont n'a pas d'horloge à lui | `report.rs`, `Session` | Un compteur de la session lu à la fin de la synchronisation (sb_net) |
| `players` et `local_slot` viennent du bloc de compteurs, pas répétés en tête | `report::render` | Les répéter en tête (doublons) |
| `confirmed_steps` = pas de l'enregistrement, pas `new_steps` (qui compte aussi les pas non confirmés) | `Host::online_report` | `new_steps` |
| Nom par défaut daté de l'horloge du système (comme les replays), jamais dans le contenu | `ReportPlan::path` | Numéro d'ordre dans le dossier |
| Test à 8 hôtes hors CI (question T4 de la spec) : **ajouté à `godot-smoke.sh` le 21 décembre** (tâche 22), avec `room_udp_test.gd` | `scripts/ci/godot-smoke.sh` | Fait, sous `timeout` comme `duel_udp_test.gd` |
| Script : ports consécutifs depuis `ROOM_BASE_PORT` (47200), garde-fou `ROOM_TIMEOUT` ; un port pris laisse l'instance en jeu local jusqu'au garde-fou | `scripts/dev/room-local.sh` | Sonder des ports libres (pas simple en Bash) |


# Spec 006, suite de la tâche 7 : déconnexion signalée par un pair avant l'événement, 19 décembre 2026, en autonomie

**Défaut** (troisième ajout de `docs/specs/006-experience-deconnexion.md`) : à 3 joueurs ou plus, un survivant pouvait lire la déconnexion d'un troisième dans les entrées d'un pair avant son propre événement `Disconnected`, et s'arrêter sur l'erreur `UnreadDisconnection` au lieu de l'état `Disconnected` (option 3 : fin pour tout le groupe, le bon joueur nommé).

**Correction** (`crates/sb_net/src/session.rs`) : la décision est isolée dans `unread_disconnection` (nombre de joueurs, statuts des entrées des requêtes, déconnexions déjà lues → issue). Groupe : la session finit comme à la lecture de l'événement, sans exécuter les requêtes. Duel : garde-fou inchangé.

| Point | Choix technique provisoire | Alternative |
|---|---|---|
| Plusieurs joueurs signalés au même appel | Tous dans `disconnected()`, l'état nomme le plus petit emplacement (même règle que plusieurs événements au même appel) | Le premier vu dans les requêtes |
| Entrée déconnectée d'un joueur déjà lu, dans un groupe | Garde-fou `UnreadDisconnection` conservé (impossible : rien n'est exécuté après une déconnexion lue) | La traiter comme une fin `Disconnected` |
| Preuve | Tests unitaires de la décision seule et de son effet sur une session (`end_disconnected`) ; le chemin de bout en bout suit l'horloge réelle de GGRS, aucun test de la suite ne l'attend | Un test sur le maillage en mémoire avec les délais réels de GGRS (fragile en CI, comme la PR 84) |

**Non prouvé par la suite** : qu'une session à 3 machines ou plus finisse bien en `Disconnected` par ce chemin. Vu en local, hors suite (essai décrit dans le troisième ajout, 6 réglages sur 9 : B `Failed` avant, `Disconnected { slot: 0 }` après ; les 3 autres paniquent dans GGRS). À voir entre machines réelles (relevé des compteurs : `state disconnected`, pas `failed`). Le même essai montre une panique de GGRS 0.13.0 chez la machine qui déclare, quand la dernière entrée du déclaré précède d'une image l'image courante : hors de portée de la `Session`, à garder pour la question d'une copie corrigée de GGRS.

**Trou relevé à la relecture** : le branchement lui-même dans `advance` (décision `Reported` → fin de session et retour sans exécuter les requêtes) n'est exercé par aucun test de la suite ; le test d'effet pose la fin à la main et son `advance` sort par le retour anticipé d'une session déjà finie. Ce branchement n'a été vu fonctionner que dans l'essai local hors suite.

# Spec 007, tâche 6 : mesure du fantôme et de la vérification, 19 décembre 2026, en autonomie

Critère 19, mesure affichée sans limite affirmée : `cargo test -p sb_replay --release --test cost -- --nocapture` (lignes `record-cost:`). Replay de 2 700 pas (45 s), bac à sable à 8 joueurs, entrées tirées à graine fixe et enregistrées par le test (aucun nouveau fichier figé), point de contrôle tous les 60 pas, fichier d'environ 46 Ko. Médianes ; trois lancements en release, chiffres stables à 1 % près.

**Mesures d'un seul PC** (Intel Core i7-10700K, Windows 11, rustc 1.100.1), sans autre charge contrôlée : des ordres de grandeur, pas une garantie.

| Mesure | Arène, release | Piste, release | Arène, debug | Piste, debug |
|---|---|---|---|---|
| `verify_replay`, 2 700 pas, lecture comprise (médiane de 30 en release, 3 en debug) | 3,9 ms | 3,1 ms | 31,7 ms | 21,0 ms |
| Fantôme, passage complet de 2 700 pas, un `advance_to` par pas | 3,6 ms | 2,7 ms | 28,0 ms | 17,2 ms |
| Un pas de fantôme (`advance_to(step + 1)`), médiane sur 81 000 pas (8 100 en debug) | 1,2 µs | 0,9 µs | 9,3 µs | 5,9 µs |

Ce que le test affirme, sans horloge : le résultat de chaque vérification, le statut `Finished` et la somme finale du fantôme, et son compteur `simulated_steps` (exactement 2 700 pas par passage). La durée d'un pas est prise avec un chronomètre par pas : elle inclut son coût et sa résolution (100 ns sous Windows). Aucune limite n'est tirée de ces chiffres : le budget reste à fixer par Tom.

## 19 décembre 2026 : menus, tâche 2 (pile d'écrans), mécanismes de Godot vérifiés

Essayés avec Godot 4.7.2 en `--headless` (tests `menu_screens_test.gd` et `menu_navigation_test.gd`). L'ADR 0018 n'est pas modifié.

- **`CanvasLayer` couche 16 et `Camera2D`** : confirmé. Avec une caméra de zoom 2 déplacée, `UiRoot` garde sa transformation (celle du calque) et ses 1920 × 1080.
- **`Input.parse_input_event` en `--headless`** : confirmé, à condition d'appeler `Input.flush_buffered_events()` (sinon l'événement attend l'image suivante). Des `InputEventAction` (`ui_up`, `ui_cancel`...) font bouger le focus de l'interface et sortent en `_unhandled_input`. Les touches (`InputEventKey`, `keycode` et `physical_keycode` posés) marchent aussi.
- **Ordre des `_input` et `set_input_as_handled`** : confirmé. Un `_input` de la racine du menu qui avale un événement l'empêche d'arriver à l'interface et à `_unhandled_input`.
- **Écho** : écart. Le `BaseButton` de Godot ignore déjà l'écho de `ui_accept`, et `is_action_pressed` ignore l'écho de `ui_cancel` : le critère 8 tiendrait sans l'avalement de la racine. Gardé quand même (ADR, point 4) ; le test le voit avec une sonde en `_unhandled_input`. Les flèches ne sont pas avalées : leur écho déplace le focus (répétition dans une liste).
- **Bords** : sans réglage, le focus s'arrête en haut et en bas d'une liste verticale (`VBoxContainer`). `WRAP_FOCUS` (dans `menu_stack.gd` ; `false` et provisoire à l'époque, **`true` depuis le 21/12 : Hugo a tranché, réponse 55, les listes bouclent**) pose `focus_neighbor_top` du premier et `focus_neighbor_bottom` du dernier contrôle de chaque écran (ordre de l'arbre) ; le test lit la constante et échoue si elle est ignorée. Seuls haut et bas sont réglés.
- **`change_scene_to_file.call_deferred` depuis `_ready`** : confirmé (`MenuRoot` devient la scène courante). Point nouveau : les nœuds que `main.gd` crée comme valeurs initiales de champs (labels, lecteurs audio) ne sont jamais dans l'arbre dans cette branche, et Godot les signale en objets perdus à la sortie (`ERROR`/`WARNING`, ce que `godot-smoke.sh` lit comme un échec). La branche `--menu` de `_ready` les libère avant de partir.
- **`_wants_menu`** est `static` : les tests l'appellent sans construire `main.gd` (qui laisserait les mêmes nœuds perdus).

# Spec 008, tâche 3 : thème des menus, 19 décembre 2026, en autonomie

API de Godot 4.7.2 marquées « à vérifier » par l'ADR 0018, essayées avec `godot/tests/menu_theme_test.gd` (lancé à la main, hors `godot-smoke.sh`) :

- **Parcours d'un `Theme`** : `get_color_type_list` / `get_color_list`, `get_stylebox_type_list` / `get_stylebox_list`, `get_font_size_*`, `get_font_*` existent et marchent sans affichage. Confirmé, aucun écart avec l'ADR.
- **Couverture des glyphes** : `ThemeDB.fallback_font.has_char(code)` existe et rend vrai pour é è ê à ç œ ñ ¿ ¡ en `--headless`. Confirmé.
- **Écart de détail** : un `Theme` n'a pas de taille de police par état (normal, focus). « Plus grand » pour la sélection ne passe donc pas par `build()` : le thème ne porte que la barre épaisse à gauche (`border_width_left` du style focus) et le blanc pur. L'agrandissement reste à faire par les écrans (tâche 2 ou 5) via une variation de type, ou à retirer. L'ADR n'est pas modifié.
- **Ombre des `StyleBoxFlat`** : `shadow_color` vaut noir par défaut ; le thème met `shadow_size = 0` et le test ne regarde l'ombre que si `shadow_size > 0`.
- **Taille minimale de texte** : la spec ne la fixe pas (T5 ouverte). Valeurs provisoires : 32 px par défaut, 24 px minimum dans le test. À remplacer par la réponse de Tom.

# Spec 008, tâche 4 : catalogue de textes des menus, 19 décembre 2026, en autonomie

Mécanismes de Godot 4.7.2 marqués « à vérifier » par l'ADR 0018 (point 6), essayés avec `godot/tests/menu_text_test.gd` (lancé à la main, hors `godot-smoke.sh`), y compris sans dossier `godot/.godot` (aucun import). L'ADR n'est pas modifié.

- **Chargement d'un `.po` sans import** : confirmé. `load("res://menus/text/menu_fr.po")` rend une `Translation` ; aucune ligne dans `project.godot`, aucun fichier `.import`.
- **Commentaires `#.`** : confirmés, tolérés par le chargeur. La marque `#. PROVISOIRE` n'est lue que par `MenuText.provisional_keys()` (lecture du `.po` comme texte).
- **Traduction automatique du `text` des contrôles** : confirmée (`Button`, `Label`), avec une clé en `text` dans la scène. `atr()` rend le texte traduit, `text` garde la clé.
- **`TranslationServer.set_locale("fr")`** : confirmé ; changer la locale vers une langue de test (`xx`) puis revenir change puis restaure les libellés.
- **Texte du pont non traduit** : `auto_translate_mode = AUTO_TRANSLATE_MODE_DISABLED` marche (`MenuText.show_raw`). Le test l'essaie avec un texte égal à une clé. La tâche 7 s'en sert pour les refus du pont.
- **Clé absente** : Godot affiche la clé en silence. Le test la voit par `MenuText.has_key` (et refuse toute clé d'écran absente du catalogue).
- **Une fois (hors tâche)** : au premier lancement de `godot-smoke.sh` sur un worktree sans `godot/.godot`, `playback_test.gd` n'a pas fini en 18 minutes ; interrompu, relancé seul puis le smoke complet : verts. Non expliqué.

## 19 décembre 2026 : menus, tâches 15 et 16 (écran titre et menu principal), d'après les maquettes 09 et 10

Lancé par Tom à partir des maquettes, sans attendre Hugo. Choix non évidents :

- **Police** : aucun fichier de police. Gras = `FontVariation` sur la police de repli avec `variation_embolden = 0.7` (`MenuTheme.bold_font()`), retenu après capture : le rendu est net et proche des maquettes. `SystemFont` écarté : le rendu dépendrait de la machine. Le gras ne sert qu'au logo, à « APPUIE SUR UNE TOUCHE », aux entrées du menu, au nom de la carte et au titre de « à venir » ; la police du thème reste la police de repli simple.
- **Sélection plus grande** : par écran, pas par thème. Au focus, le bouton passe de 56 à 76 px (`add_theme_font_size_override`). Les lignes ont une hauteur minimale fixe (108 px, marges verticales des styles mises à 0 pour ces boutons) : la liste ne bouge pas quand la sélection change (le test le mesure).
- **Survol souris** : donne le focus (`mouse_entered` → `grab_focus`). Un seul aspect pour souris, clavier et manette ; le style `hover` du thème (aplat) est remplacé par celui de `normal` sur ces boutons.
- **« N'importe quelle touche »** (écran titre) : nouvel appui de touche (pas d'écho), bouton de manette ou clic. Retour (`ui_cancel`, touche Échap comprise) ne compte pas : la spec dit que Retour ne fait rien sur l'écran titre. Les mouvements de stick ne comptent pas (dérive). L'événement est consommé : il ne valide rien dans le menu qui s'ouvre.
- **Logo** : texte gras où le premier « I » est un stickman de face, bras le long du corps, tracé avec `StickmanDraw.stroke` (le squelette du jeu est de profil : il ne se lit pas comme un « I »). Le nom `GAME_NAME` (« SKILLSTICK ») est PROVISOIRE dans le catalogue.
- **Stickman du menu** : `SimDisplay.preview_skeleton` (pose Idle), tracé par `StickmanDraw.draw_skeleton`, couleur du joueur 0 (cyan, ADR 0005, via `menu_player.gd`). La pose du jeu est de profil et sans mouvement : la maquette montre une marche et un bandeau (cosmétique), non repris.
- **Couleurs** : celles du thème, plus la couleur du joueur (stickman, silhouette de la carte) et les trois bandes du drapeau (`menu_flag.gd`, seul fichier du menu avec des littéraux de couleur hors thème : le rouge du drapeau n'est pas le rouge-orangé du danger). `menu_theme_test` refuse maintenant tout littéral de couleur dans `godot/menus/` sauf `menu_theme.gd` et `menu_flag.gd`.
- **Barre d'aide** : version clavier seulement (« [Entrée] VALIDER   [Échap] RETOUR »). Le suivi du dernier appareil est la tâche 5.
- **Grille** : cellules de 160 × 180 px (12 × 6 sur 1920 × 1080), traits en tirets et repères carrés ou en losange, dans `menu_background.gd` (nœud de fond de `MenuRoot`, remplace le `ColorRect`). Couleur `BORDER` du thème.
- **Pile** : la racine est `title` ; `launch` (JOUER EN LIGNE) et `placeholder` restent provisoires. SOLO, PROFIL, PASS et OPTIONS ouvrent `coming_soon` avec `{"section": clé du catalogue}`.
- **Test ajouté** : `godot/tests/menu_title_test.gd` (hors `godot-smoke.sh` et CI, comme les autres tests de menus).

# Spec 008, tâche 6 : code de lancement partagé et écran de lancement, 19 décembre 2026, en autonomie

`godot/launch.gd` : une fonction statique par mode (`sandbox`, `sabre_local`, `duel_udp`, `duel_steam`, `room_udp`, `room_steam`, `started`), qui appelle une seule méthode du pont et rend son dictionnaire tel quel. `main.gd` (arguments, F4, `_start_game`) et les écrans du menu appellent les mêmes fonctions. `MenuRoot.start_game(sim, result)` instancie `main.tscn` en enfant de `GameHost`, lui donne le `SimDisplay` par `adopt_display` avant `add_child`, vide la pile et masque le fond.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Entrées locales | Le bac à sable et le Sabre local restent sur l'écran de lancement, marqués « OUTIL DE DEV » dans le catalogue (le GDD veut un jeu en ligne seulement) | Les retirer au premier écran final |
| Bac à sable lancé par le menu | Arène 0 (arène de test), comme `--box`/sans argument ; la piste reste à `--track` ou F2 | Une entrée de plus pour la piste |
| `Launch.sandbox` | Rend `{ok, message}` : `SimDisplay.start` ne dit que oui ou non, le message est le texte que `main.gd` écrivait déjà dans `push_error` | Changer le pont pour qu'il rende un dictionnaire |
| F4 | Passe aussi par `Launch.sabre_local` (même appel qu'avant, rien ne change à l'écran) | Garder l'appel direct |
| Une partie lancée par le menu | `main.gd` montre le message du lancement en avis et dans la sortie, comme après un argument ; aucun message si le bac à sable réussit (il est vide) | — |
| Pas de retour au menu | Une fois la partie lancée, la pile est vide et rien ne ramène au menu : l'écran `in_game` et `leave_game` sont les tâches 8 et 9 | — |
| Écran `placeholder` | Retiré (plus utilisé) ; `menu_navigation_test.gd` construit ses écrans de test par code (`_fabricate_counting`) et ne perd rien de ce qu'il prouvait | Le garder |
| Les boutons de lancement | Dans le groupe `launches` : `menu_screens_test.gd` ne les appuie pas à l'aveugle (ils lanceraient une partie, ou Steam) ; `menu_launch_test.gd` les appuie | Test par liste de noms |
| Bords de liste (`_apply_edges`) | Recalculés juste avant chaque touche de navigation (`MenuStack._input`), et ce que la pile avait posé est effacé d'abord. Avant : posés une fois à l'ouverture, donc faux dès qu'un écran montrait ou cachait un contrôle (constaté par test : un bouton montré après l'ouverture n'était plus atteignable vers le bas) | Un signal par contrôle |
| Écho d'Espace | `MenuRoot._input` n'avale plus l'écho d'un caractère (`unicode >= 32`) quand le focus est dans un `LineEdit` ou un `TextEdit` modifiable : un espace tenu se répète. Sur un bouton, l'écho reste avalé | — |
| Critère 8, touche tenue à l'ouverture | Test réécrit. L'ancien ne pouvait pas échouer : la touche était pressée sur un écran sans bouton d'action, puis relâchée. Les boutons de Godot s'activent au **relâchement**, et seulement s'ils ont vu l'appui : le nouveau test appuie sur un bouton, ouvre un écran par-dessus, envoie des échos et relâche, exige zéro activation en haut et en bas, puis vérifie par un nouvel appui qu'un bouton s'active bien | — |
| `GODOT4_BIN` et import | Rien changé ; les `.uid` des nouveaux scripts sont versionnés | — |

# Spec 008, tâche 7 : écrans de saisie provisoires, 19 décembre 2026, en autonomie

Trois écrans de développement, ouverts depuis l'écran de lancement : `duel_steam`, `room_udp`, `room_steam` (`godot/menus/screens/`, base commune `menus/menu_dev_screen.gd`, et `menus/menu_steam_screen.gd` pour les deux écrans Steam). Aucune maquette n'existe : même style que le menu principal, textes du catalogue, tous marqués PROVISOIRE. Chaque essai crée un `SimDisplay` neuf, appelle la fonction de `launch.gd` avec les champs tels que tapés (aucun contrôle en GDScript) et n'entre en partie que si `Launch.started(result)`.

**Constaté avec Godot 4.7.2 (essais, pas de mémoire)**

- `LineEdit` avale la vraie touche Échap, la flèche Bas du clavier et, avec elle, le retour : un champ piège donc le focus tel quel. La flèche Haut et la croix directionnelle de la manette passent. Les champs de ces écrans traitent eux-mêmes `ui_cancel`, `ui_down` et `ui_up` (signal `gui_input`, avant le `LineEdit`) : retour ferme l'écran (`menu.pop()`, la même voie que la pile), haut et bas déplacent le focus avec les voisins de la pile. Entrée dans un champ passe au suivant.
- **`ui_accept` et `ui_cancel` n'ont aucune touche de manette dans `InputMap`** (relevé : `ui_accept` = Entrée, Entrée du pavé, Espace ; `ui_cancel` = Échap ; seul le D-pad et le stick gauche sont liés à `ui_up` et `ui_down`), avec ou sans fenêtre, sans manette branchée. Aucun `[input]` dans `project.godot` (ADR 0018). Conséquence : à la manette on ne peut ni valider ni revenir dans les menus tant qu'une liaison n'est pas ajoutée (tâche 5, critère 9). Non corrigé ici (`project.godot` interdit). Le test du retour « manette » envoie donc l'action `ui_cancel` elle-même ; le D-pad est testé avec de vrais événements.
- Les boutons désactivés restent atteignables par les flèches (focus géométrique de Godot) : l'écran Steam n'en utilise pas ; un seul bouton « afficher mon identifiant » devient « copier » quand l'identifiant est connu.
- Presse-papiers : `DisplayServer.clipboard_get` écrit une ERREUR en `--headless` : l'accès est gardé par `FEATURE_CLIPBOARD` (le collage et la copie ne sont donc **pas** testés sans fenêtre ; essayés à la main dans une fenêtre : le collage par A de la manette remplit le champ, le bouton copie l'identifiant).

| Point | Choix provisoire | Alternative |
|---|---|---|
| Un refus du pont | Texte affiché tel quel (`MenuText.show_raw`, traduction coupée), en couleur de texte du thème (pas de rouge-orangé), focus sur le bouton Lancer ; l'écran reste, rien n'est lancé. Les messages citent la ligne de commande (« --peers=… ») : non réécrits | Mettre le focus sur le champ en cause (le message ne le dit pas de façon lisible par code) |
| Duel UDP | Pas d'écran : reste par argument (T7, spec 008) ; `Launch.duel_udp` sert à `main.gd` | Un quatrième écran |
| Groupe Steam | Seulement la liste d'identifiants (`--ids`) ; `--ids-file` reste en ligne de commande | Un champ pour le fichier |
| Champ vide sur un écran Steam, build Steam | « Lancer » avec le champ vide veut dire « donne-moi mon identifiant » pour le pont : il **initialise Steam**. Même comportement que `--duel=steam` seul ; seul un appui le déclenche, jamais l'ouverture de l'écran | Un contrôle en GDScript (interdit par le critère 22) |
| Identifiant Steam propre | Montré seulement s'il est dans le résultat du pont (`steam_id`) ; le pont ne le donne qu'après avoir initialisé Steam, donc jamais à l'ouverture. Sans la feature `steam`, le pont refuse avant Steam : aucun identifiant, rien d'inventé | Une méthode du pont qui lit l'identifiant sans lancer (changement de `crates/`, non fait) |
| Collage à la manette | A (bouton du bas) dans un champ colle le presse-papiers à la place du texte ; Ctrl+V du clavier est celui de Godot. T8 (saisie à la manette) reste ouverte | Un bouton « coller » par champ (focus plus lourd) |
| Aide | Une seule ligne clavier (`FORM_HELP`) : le suivi du dernier appareil est la tâche 5 | — |
| Tests | `menu_launch_test.gd` : 9 refus du groupe UDP et 3 refus Steam par écran (texte du pont, comparé aussi à la ligne de commande avec son préfixe) ; port pris, puis libéré, groupe de 3 hôtes qui atteint `running` (temps réel : quelques centaines de ms de poignée de main) ; sortie de chaque champ au clavier et par les événements de manette. Les tests n'ouvrent jamais Steam : seuls des refus avant Steam, et l'identifiant factice « 76561197960340293 » (forme valide, jamais passé au pont) | — |
| Bords | Recalculés avant chaque touche de navigation (voir la tâche 6) : un écran peut montrer ou cacher des contrôles | — |

# Spec 008, tâche 8 : menu de partie et isolement des entrées, 19 décembre 2026, en autonomie

- **Pont** : seul changement de `crates/`, `InputReader.set_suspended(bool)` (`input_reader.rs`). Champ `suspended` distinct de `focused` ; `input` ne lit que si `focused && !suspended` ; suspendre appelle `release_all()` (reprendre ne relâche rien). Sans appel, rien ne change. Trois tests unitaires dans la crate (table de vérité de la lecture, suspension qui relâche appuis en attente compris, reprise qui ne relâche pas) et un test Godot avec un vrai `InputReader` (un retour de focus ne lève pas la suspension).
- **Qui suspend** : `MenuRoot._isolate_game`, sur le signal `changed` de la pile : `set_suspended(pile non vide)` et `game.keys_enabled = pile vide`. Une seule condition. `main.gd` gagne `keys_enabled` (F1 à F7 ignorées si faux ; F11 reste à `main.gd` tant qu'une scène de partie existe, `MenuRoot` le traite sinon).
- **Ouverture et fermeture** : Échap ou Start (`JOY_BUTTON_START`, lu directement : l'`InputMap` n'est pas touchée) ouvrent `in_game` quand la pile est vide, qu'une partie existe et que `failure_message()` est vide ; l'événement est marqué traité pour ne pas fermer ce qu'il ouvre. Échap, Start ou `ui_cancel` ferment l'écran quand `in_game` est seul sur la pile (la pile ne remonte pas sous deux écrans). Un écho d'Échap n'ouvre rien. Le menu n'ajoute rien à l'aire de jeu tant qu'il est fermé (`UiRoot` sans enfant).
- **Pas de pause** : la scène de partie continue de tourner ; le test voit `recorded_steps` avancer menu ouvert. Le stickman reçoit une entrée vide (H5 : ce qu'il doit faire reste ouvert).
- **Touche de validation du lancement** : un bouton s'active au relâchement ; la scène de partie n'existe qu'à ce moment, son lecteur n'a vu aucun appui. Essayé avec Espace et Entrée sur « Bac à sable » : aucun saut au premier pas ni après. Le test le prouve ; aucune ligne de plus n'a été nécessaire.
- **Panique** : `MenuRoot._process` vide la pile si `failure_message()` n'est pas vide (écran d'erreur de `main.gd` laissé tel quel), et rien ne s'ouvre ensuite.
- **Voile** : `MenuTheme.VEIL` (couleur du fond à 78 % d'opacité), pour qu'aucun littéral de couleur ne sorte du thème.
- **Écran `in_game`** : repose sur `menu_dev_screen.gd` (même style que l'écran de lancement). Entrées REPRENDRE et QUITTER LA PARTIE, textes PROVISOIRE (le contenu réel attend H5). La spec dit « Retour au menu » pour le critère 29 ; la consigne de la tâche a fixé « QUITTER LA PARTIE ».
- **`menu_screens_test.gd`** : `in_game` n'est plus exigé atteignable depuis la racine par des boutons (on y entre par Échap sur une partie) ; `menu_return_test.gd` le couvre.
- **`menu_return_test.gd`** : la partie « panique » écrit les deux lignes `ERROR` attendues (crochet de gdext et message du pont), comme `panic_test.gd` ; le test n'est donc pas à ajouter au smoke tel quel.

## 19 décembre 2026 : menus, tâche 5 (manette, dernier périphérique, barre d'aide)

- **Constat vérifié au démarrage** : `ui_accept` = Entrée, Entrée du pavé, Espace ; `ui_cancel` = Échap seul ; aucun bouton de manette. La croix et le stick gauche sont déjà liés à `ui_up/down/left/right` (zone morte 0,5) : rien à y ajouter.
- **Liaisons** : `InputSource.bind_gamepad_actions()`, appelé par `MenuRoot._ready` (donc seulement avec `--menu`), ajoute A (bouton sud) à `ui_accept` et B (bouton est) à `ui_cancel` avec `InputMap.action_add_event`. Un bouton déjà lié n'est pas rajouté : rouvrir la racine ne double rien. `project.godot` inchangé ; les boutons de jeu A et B restent à isoler sous un menu (tâches 8 et 9).
- **Zone morte du stick** : celle des actions `ui_*`, 0,5, inchangée. Un stick sous 0,5 ne navigue pas et ne bascule pas vers la manette.
- **Règle de bascule** : touche ou clic enfoncé, ou mouvement de souris d'au moins 2 unités de viewport (base 1920 x 1080) = clavier-souris ; bouton de manette enfoncé, stick (axes 0 à 3) à 0,5 ou plus en valeur absolue, gâchette (axes 4 et 5) tirée à 0,5 ou plus = manette. Un mouvement de souris de relatif nul ou sous 2 (fenêtre qui bouge sous le curseur, jitter), un relâchement et un `InputEventAction` ne prouvent rien. Les gâchettes comptent seulement tirées : certains pilotes les reposent à -1. La source est le DERNIER enfant de `MenuRoot` pour voir l'événement avant l'écran titre, qui le consomme.
- **Barre d'aide** : un seul composant (`menu_help_bar.gd`) dans `UiRoot`, en bas à gauche ; chaque écran déclare `help_actions()` (défaut : valider, retour ; titre : aucune, barre cachée). Pastilles dessinées par le code (`menu_key_cap.gd`) : disque pour A et B, cadre pour une touche ou la croix. Sur les formulaires, A colle à la manette : la barre le dit pour tout l'écran, même si le focus est sur LANCER (A y valide).
- **Textes** : VALIDER et RETOUR viennent du guide ; CHOISIR, CHAMP, SUIVANT, COLLER sont PROVISOIRE. Les noms de touches sont au catalogue ; `menu_input_test.gd` vérifie que chaque touche ou bouton montré est lié dans l'`InputMap`.

# Spec 008, tâche 9 : cycle de vie de la partie, 19 décembre 2026, en autonomie

- **`leave_game`** a été écrit avec la tâche 8 (le bouton QUITTER LA PARTIE en a besoin pour marcher) ; la tâche 9 le prouve et ajoute les fins de partie. Ordre : relevé (`write_report_on_exit`, message imprimé), pile vidée, scène retirée de `GameHost` tout de suite puis libérée, références lâchées, fond rendu, racine ouverte avec son focus. Retirer la scène de l'arbre avant `queue_free` évite une dernière image de `main.gd` après le relevé.
- **Prouvé par `menu_return_test.gd`** (groupe de 3 hôtes UDP sur boucle locale, ports donnés par le système) : relevé absent pendant la partie, écrit au départ, jamais réécrit ensuite ; scène et `SimDisplay` libérés (référence faible vide après quelques images) ; la même adresse se relie dans le processus ; un deuxième groupe, le bac à sable, le Sabre et un duel UDP se lancent après un retour (et le duel quitté se relie aussi). Les deux autres hôtes voient le départ : état `interrupted` après environ 1 s de temps réel (`DISCONNECT_NOTIFY_DELAY`), mesuré 1007 ms ; le test attend au plus 15 s. `disconnected` demande 60 s de silence (`DISCONNECT_TIMEOUT`) : non attendu en vrai, couvert par le faux.
- **Fin de partie** : `MenuRoot._process` lit `online_status()` et `failure_message()` (objet quelconque, un faux dans le test). `disconnected` ouvre une fois l'écran `game_over` : une carte en bas, sans fond plein, le HUD en ligne reste lisible. `interrupted` n'ouvre rien (l'autre hôte peut revenir ; l'invite couperait en plus les entrées du joueur). Écart avec la consigne de la tâche, qui citait `interrupted` : l'ADR ne le cite pas, et ce n'est pas une fin. Il n'existe pas de fin « normale » côté pont : aucun état ne la distingue (H6).
- **Erreurs** (`desynchronized`, `failed`) : l'écran d'erreur de `main.gd` n'est pas touché (le texte et l'arrêt de la boucle restent) ; `MenuRoot` ouvre en plus la même carte avec « LA PARTIE S'EST ARRÊTÉE » et RETOUR AU MENU, sans toucher au pont (critère 31 ; l'ADR 0018 disait « rien de changé » : écart à confirmer par Tom, T-A). Le texte de `main.gd` dit encore « Relancez le jeu. » à côté de cette carte. **Panique** (message d'échec sans session en échec) : corrigé à la relecture pour suivre le critère 32 : la pile est vidée, l'écran d'erreur reste seul, Échap n'ouvre rien, aucune nouvelle partie dans le processus.
- **Steam** : quitter une partie Steam puis en relancer une dans le même processus (un seul client par processus, ADR 0012) n'est pas essayé : aucun test n'appelle Steam, à faire à la main.

# Réponses de Tom aux specs 007 et 008, 19 décembre 2026

Tom a accepté toutes les recommandations de Claude sur les questions pour Tom des specs 007 et 008. Le détail est écrit en fin de chaque spec, section « Réponses de Tom ». **Tom valide les specs 007 et 008** (les questions pour Hugo restent ouvertes). Relecture des ADR 0008, 0012 et 0018 mise de côté ; pas de relecture réseau en plus pour la tâche 9 ; essais à plusieurs PC remis à plus tard. **T-A** : on garde le retour au menu après une désynchronisation ou une erreur de session (déjà codé, PR 104) ; une panique en ligne reçoit la même invite, car le pont la note aussi `failed`.

- **Spec 008** : tests de menus dans le smoke de la CI ; menu derrière `--menu` jusqu'à la fin du jalon 6 ; lobbies dans une spec 009 ; police de repli ; zone 16:9 vérifiée aussi en 1280 × 800 ; `--windowed` de Godot pour le développement ; touches de développement inchangées ; collage à la manette suffisant.
- **Spec 007** : pas de classement dans l'app 480, concours par échange de fichiers de replay ; fantôme d'un pote par Steam reporté ; arrondi vers le bas ; parcours compilés ; temps lu par le jeu, contrat inchangé ; Parkour = jeu 3.

## 19 décembre 2026 : captures des menus en 1280 x 800 (Steam Deck)

- **Outil** : `capture_menus.gd` ne rend plus dans un `SubViewport` fixe mais dans la vraie fenêtre, redimensionnée à `--size=LxH` (défaut 1920x1080), avec l'étirement du projet et les mêmes bandes que le jeu (`bands.gd`, couche 10). Une taille autre que 1920x1080 écrit dans `docs/menus/LxH/`. Les 29 captures 1920 x 1080 regénérées sont identiques octet pour octet à celles de `docs/menus/`.
- **Vu en 1280 x 800** (zone 16:9 de 1280 x 720, marges de 40 px) : aucun texte coupé ni hors de la zone, aucun chevauchement, barre d'aide dans la zone (texte vers y = 725 sur 760), titre, menu principal, lancement, saisies (groupe UDP, duel Steam), menu de partie, invite de fin, « à venir » : tous lisibles. Le fond couvre toute la fenêtre, les marges ne se voient pas à part. Rien à corriger.
- **Plus petit texte** : pastilles de touche de la barre d'aide, police 24 donc 16 px réels (24 x 720 / 1080) ; ensuite 28 (aide, sous-titres, légendes) = 18,7 px. À noter : l'invite de fin touche le bas de la zone 16:9 (y = 760), sans marge, par construction.
- **Non vérifié** : pas d'écran de Steam Deck réel (taille perçue, contraste en plein jour, manette en main).

# Spec 008, tâche 10 : parcours complet des écrans, 19 décembre 2026, en autonomie

- **Test** : `godot/tests/menu_traversal_test.gd`, sans affichage, avec de vrais événements (touche, bouton et mouvement de manette, mouvement et bouton de souris). Il part de `MenuScreens.LIST` et des contrôles de chaque écran (boutons, champs, etc., sans regarder leur `focus_mode`, pour qu'un bouton rendu non focalisable fasse échouer le test) ; rien n'est écrit par écran. Les chemins pour arriver sur chaque écran sont **découverts** : le test appuie sur chaque bouton, depuis la racine, sur un menu neuf, et note quel bouton ouvre quel écran. Un écran ajouté à la liste et accroché à un bouton est parcouru sans toucher au test ; un écran qu'aucun bouton n'ouvre fait échouer le test (sauf `in_game` et `game_over`, ouverts comme `menu_return_test.gd` : bac à sable local et Échap ou Start ; faux jeu qui rend `disconnected`).
- **Sécurité** : aucun bouton du groupe `Launch.GROUP` n'est activé (ni pendant la découverte ni au clic), donc ni « Lancer », ni « Afficher l'identifiant Steam », ni le Sabre. Seul « Bac à sable » est pressé, une fois par contexte `in_game` : partie locale, sans réseau ni Steam.
- **Fenêtre** : la fenêtre sans affichage fait 64 x 64 par défaut, ce qui étire l'interface en carré (mode `expand`). Le test la met à 1152 x 648 (16:9, échelle 0,6) : les positions de souris passent par `get_final_transform()`, et « dans la fenêtre » se mesure sur `get_visible_rect()`, pas sur 1920 x 1080 en dur.
- **Manette** : croix, A, B, Start et stick gauche (le stick parcourt la même chaîne que la croix). **Clavier** : flèches, Entrée, Échap, Tab (le projet garde le `ui_focus_next` de Godot). **Souris** : survol puis clic aux centres réels des contrôles ; clic droit et clic dans le vide.
- **Résultat** : tous les contrôles de tous les écrans sont atteints dans les trois modes (tableau imprimé par le test), aucun focus piégé (y compris les champs, la sortie par haut/bas et le retour avec le focus dans un champ), le retour rend le focus au contrôle d'où l'on venait, la racine s'atteint en profondeur - 1 appuis, rien ne bouge sur la racine, aucune ligne `ERROR` ni `WARNING`.
- **Constats** (les points 1 à 3 ont été corrigés le 19 décembre 2026, voir la section « Navigation des menus » en fin de fichier ; le point 4 reste) :
  1. **`main_menu` : aucun retour à la souris** (pas de bouton, le clic droit ne fait rien). Au clavier et à la manette, Échap ou B rend le titre. Tous les autres écrans ont un bouton RETOUR, RETOUR AU MENU ou REPRENDRE. À décider avec la maquette 10 (bouton, ou clic droit = retour partout).
  2. **`game_over` : Échap et B ne font rien** (la pile n'a qu'un écran, `MenuStack.pop` ne quitte pas le dernier ; `menu_return_test.gd` vérifie même qu'Échap n'ouvre rien par-dessus). La seule sortie est le bouton, atteignable aux trois périphériques. Le critère 6 dit « sur tous les écrans sauf la racine » ; ici l'écran est seul sur la pile. Le test le note et appuie sur le bouton.
  3. **Tab boucle** (dernier contrôle vers le premier) alors que `WRAP_FOCUS` est faux : le réglage ne gouverne que les flèches et la croix. Godot gère Tab ; non corrigé, c'est le comportement par défaut du moteur.
  4. **Souris** : sur `room_udp` (champs) le survol ne donne pas le focus (3 contrôles sur 5, les boutons seulement) ; le clic le donne. La barre d'aide montre les noms du clavier (Entrée, Échap...) tant que le dernier événement est une souris : la source regroupe clavier et souris, il n'y a pas de nom propre à la souris.
- **Pas couvert** : une vraie manette (événements synthétiques seulement, mêmes indices de boutons que l'`InputMap` : pas de test du pilote, de la disposition Sony ni de la zone morte réelle d'un stick usé) ; le piège du focus à la souris (cliquer hors d'un champ de texte) ; la saisie de texte à la manette (T8) ; Steam ; les tailles de fenêtre autres que 16:9 (T5).

## 19 décembre 2026 : navigation des menus, trois défauts du parcours complet corrigés

Décision de Tom, sur les constats 1 à 3 du parcours complet (tâche 10).

- **Clic droit = retour, sur tous les écrans sauf la racine.** `MenuRoot._input` (avant l'interface, que les écrans en plein cadre bloquent à la souris) transforme l'appui d'un clic droit en `ui_cancel` (appui puis relâchement) et avale le clic : la pile, `game_over` et le menu de partie le traitent avec le code d'Échap et de B, pas une copie. Pas d'écho, pas de relâchement seul. Écran titre : inchangé (tout clic ouvre le menu principal). Menu principal : retour au titre. Menu de partie : reprend la partie. Le clic qui ferme n'arrive pas au jeu (pas de parade).
- **Clic droit dans un champ de texte** : le clic sur le champ reste au champ (son menu contextuel, copier-coller, utile pour coller un identifiant) ; il ne revient pas en arrière et ne prend pas le focus. Pas de piège : un clic droit ailleurs, même avec le focus dans le champ, est un retour comme Échap. Choix : garder le menu contextuel plutôt que le désactiver.
- **Clic droit pendant une partie, aucun menu ouvert** : les menus ne font rien (c'est la touche de parade du jeu, lue par `InputReader`) et le menu de partie ne s'ouvre pas. Les entrées du jeu, `project.godot` et `crates/` ne changent pas.
- **`game_over` se ferme avec Échap, B et le clic droit** : même chemin que le bouton RETOUR AU MENU (`leave_game`, relevé écrit une fois). Idem après une désynchronisation ou une erreur de session (T-A : on garde le retour au menu). Une panique n'ouvre toujours aucun écran. La barre d'aide de cet écran reste cachée.
- **Tab et Maj+Tab s'arrêtent aux bords**, comme les flèches : `MenuStack` pose `focus_next` et `focus_previous` des bords comme leurs voisins haut et bas ; `WRAP_FOCUS` gouverne les deux (vrai : boucle partout).
- **Tests** : `menu_traversal_test.gd` (les trois constats sont des assertions), `menu_return_test.gd` (invite de fin : bouton, Échap, B, clic droit, une seule fois, relevé non réécrit ; clic droit en partie), `menu_navigation_test.gd` (champ de texte, menu principal, titre). Chaque assertion nouvelle échoue sans sa correction (vérifié en retirant chacune).
- **Pas couvert** : une vraie souris (événements synthétiques) ; le menu contextuel d'un `TextEdit` (aucun écran n'en a) ; un clic droit pendant que le menu contextuel d'un champ est ouvert (il le ferme, comme partout dans Godot).

## 19 décembre 2026 : sons des menus branchés

Les trois sons provisoires des menus sont joués par `MenuRoot` (côté Godot seulement, ni `main.gd` ni `crates/`).

- **Trois lecteurs `AudioStreamPlayer`**, enfants de `MenuRoot` (ils suivent son cycle de vie), sur le bus « Master » ; pas de `default_bus_layout`. Un fichier absent donne un lecteur sans flux : pas de son, pas d'erreur. Ils sont distincts des sons de jeu, qu'ils ne coupent pas, y compris pour le menu de partie.
- **Règle : un son par action, décidé sur l'événement.** `MenuRoot._input` lit l'événement avant les écrans : touche de navigation (flèches, croix, stick, Tab) ou mouvement de souris = déplacement, joué seulement si le focus change (signal `gui_focus_changed`) dans la même image ; valider (Entrée, A, Espace, clic gauche) sur un bouton actif = `menu_valider` ; `ui_cancel` (Échap, B, clic droit) qui ferme un écran = `menu_retour`. Un focus posé par le code (ouverture d'un écran, retour sur l'écran du dessous) n'a pas de cause : silence. Valider qui ouvre un écran ne donne donc que `menu_valider`.
- **Silences** : bout de liste (le focus ne bouge pas), écho d'une touche tenue qui ne déplace rien, retour sur la racine, ouverture du menu de partie.
- **Test** : `menu_sounds_test.gd` (ajouté à la boucle des menus de `godot-smoke.sh`) compte les sons par le signal `sound_played`, sans rien écouter. Chaque assertion échoue quand on retire son branchement (vérifié).
- **Sans affichage** (`DisplayServer` « headless ») : le signal part, mais aucun flux n'est lancé (pas de carte son, et une lecture en cours à la sortie fait fuir un objet).
- **Pas couvert** : le rendu réel du son (test sans audio) ; le survol à la souris dans un test (le même chemin que la navigation, non compté séparément).

## 19 décembre 2026 : sons de jeu provisoires branchés (saut, atterrissage, dash, fin de manche, départ)

Branchement des fichiers de `godot/sons/` (`art/elevenlabs/README.md`) sur les événements de jeu, avec la règle des trois sons existants : un numéro de pas lu dans les vues, un repère par emplacement ou par match, `Host::signal_due` (ADR 0006 hors ligne, ADR 0011 en ligne). Le pont expose `take_jump_sound`, `take_landing_sound`, `take_dash_sound`, `take_elimination_sound(slot)` et `take_match_sounds()` ; `sb_sim` ne change pas.

- **Saut** : passage à la pose `Jump`, `DoubleJump` ou `WallJump`, numéro `pose_since`. Un saut en glissade (pose `Slide`, touche bas tenue) n'a pas de pose de saut dans la vue : **pas de son**, la simulation n'est pas modifiée.
- **Atterrissage** : changement de `landed_at`. **Dash** : pose `Dash`, numéro `pose_since` (un dash refusé garde son son propre).
- **Saut, atterrissage, dash** : un seul `AudioStreamRandomizer` par son, qui tire une variante (3, 3 et 2) et varie la hauteur de plus ou moins 5 % (`random_pitch` 1,05). Le tirage est celui du moteur audio : aucun effet sur une règle de jeu.
- **Touche qui gagne la manche** (Sabre) : le combattant touché a 0 touche, ou la manche est en mort subite, pendant l'arrêt sur image de cette touche (numéro `hit_at`, touche au pas `phase_since - 1`) ; une fois le match fini, la dernière touche d'un combattant à 0. Elle joue `elimination_ding` et `elimination`, **en plus** du son de touche, sans variante ni changement de hauteur. Deux éliminations au même pas : un seul ding et un seul son grave. **Choix provisoire : « éliminer ou marquer » est compris comme gagner la manche.** Non lue : une touche portée au dernier pas du chrono, qui fait juger l'horloge (le combattant garde des touches ; seule la fin de manche sonne).
- **Fin de manche** : passage de `Fighting` ou `HitStop` à `Neutral` ou `Over`, numéro `phase_since`. Le neutre du début du match n'en est pas une. Une manche nulle ou finie à l'horloge sonne aussi.
- **Départ** : passage de `Neutral` à `Fighting`, numéro `phase_since`, la première manche comprise (elle commence en `Neutral`). Une reprise après un arrêt sur image n'en est pas un.
- **Décompte : non branché.** `NEUTRAL_STEPS` vaut 24 pas (0,4 s) dans `sabre.rs`, bien moins que les 3 s demandées (180, 120 et 60 pas avant la fin) : il n'y a pas de décompte à rythmer. `decompte.wav` reste sans usage. Un vrai décompte demande une règle de jeu (une phase plus longue) : d'abord dans le GDD.
- **Objectif** : rien (pas de Parkour sur `main`).
- **Relectures** : même règle que les trois sons existants (repères remis à zéro à chaque relecture, numéros de pas lus dans la vue rejouée).
- **Repère du match** : `MatchMarks` garde seulement « une phase de combat a été vue » et « un neutre a été vu » ; le numéro de pas reste la règle contre le double son sous rollback.
- **Limites** (ADR 0011, acceptées) : un événement prédit à tort a déjà fait son bruit ; deux vrais événements à 8 pas ou moins n'en font qu'un en ligne. Pour le saut, l'atterrissage et le dash, qui reviennent souvent, les tests sous rollback tolèrent un quart d'écart avec les événements réels ; pour la touche gagnante, la fin de manche et le départ, l'égalité est exacte.
- **Tests** : `cargo test -p sb_godot` (`jump_`, `landing_`, `dash_signal_plays_once_per_real_event_under_rollback`, `round_sounds_play_once_per_real_event_under_rollback`, et les tests purs de `view.rs`) ; `game_loop_test.gd` (fichiers joués, variantes, hauteur, un son par saut, atterrissage et dash) ; `sabre_local_test.gd` (un départ, ni fin ni élimination au début).
- **Test sans son** : en mode sans affichage, un son encore en cours à la sortie fait signaler des ressources perdues (le mixeur ne les libère qu'après une trentaine d'images). `Main.silence()` retire les flux ; `skeleton_test.gd` et `anim_kit_test.gd`, qui ne parlent pas de son, l'appellent.
- **Pas écouté** : personne n'a écouté ces sons dans le jeu (niveaux, choix du ding contre la touche, saut contre atterrissage rapprochés).

## 20 décembre 2026 : réponses de Hugo aux 104 questions

Hugo a répondu aux 104 questions du PDF du 19 décembre (`docs/questions/2026-12-20-reponses-hugo.md`). Les choix provisoires (H) et (P) de ce journal qu'il a tranchés sont reportés dans les specs 001 à 008, les ADR 0015 à 0018, `docs/questions/2026-12-17-contradictions.md` et `docs/guide-de-style.md`, marqués « (Hugo, 20/12) ». La fiche du Sabre à jour est `docs/fiche-sabre.md`. Ce qui change dans le code déjà écrit (Sabre, kit de mouvement, affichage) est dans la spec 009. Le tableau en fin de `docs/questions/2026-12-20-reponses-hugo.md` dit où chaque réponse est appliquée.

## 20 décembre 2026 : réponses de Hugo aux 44 questions de la 2e série

Hugo a répondu aux 44 questions du PDF « Questions pour Hugo, deuxième série » (`docs/questions/2026-12-20-reponses-hugo-serie2.md`). Règle de Hugo : une question qu'il ne commente pas vaut accord avec la proposition ; ses corrections sont marquées « (Hugo) ». Elles sont reportées dans les specs 001, 003, 004, 005, 006, 007, 008 et 009, les ADR 0015 à 0018, `docs/fiche-sabre.md` et `docs/guide-de-style.md`, marquées « (Hugo, 20/12, série 2, n° N) ». Le tableau en fin du fichier des réponses dit où chaque n° est appliqué.

- **Changements de règle** : mort subite à Last Stand (n° 18, remplace la première place partagée à 70 s) ; parade ratée immobile au Sabre (n° 7) ; lame du plongeant à 58 px (n° 12) ; pas de fantôme « créateur » (n° 32) ; fantômes sans blanc ni doré, record du monde gris avec une couronne (n° 15) ; contour « c'est toi » blanc (n° 17).
- **Murs du Sabre** (n° 1 et 2) : règles chiffrées écrites dans la spec 009, la tâche 2 n'est plus bloquée.
- **Choix (P) ou (H) confirmés** : n° 3 à 6, 8, 10, 19 à 26, 28 à 31, 36 à 40.
- **Budget** (n° 41) : 30 € au plus pour les sons et la musique, ressources gratuites pour l'instant. Les sons provisoires ElevenLabs (plan gratuit, PR 112) restent à régénérer avant Steam.
- **Relecture** (n° 43 et 44) : Hugo relit seulement les règles des jeux, pas le code ; voir la section « Comment Hugo relit » de `docs/a-relire-hugo.md`.
- **Trous restants** : écrits comme questions ouvertes dans les specs 006 (mort subite : plafond, cumul avec la charge ; bandes des coups haut et bas ; cadre exact), 007 (gris et couronne, temps du créateur), 008 (couleurs des modes daltoniens, convertisseur de sensibilité, majorité de la revanche) et 009 (murs : poussée d'un joueur, opacité de l'invincibilité).

## 21 décembre 2026 : options Son et Image (spec 008, tâche 18, première tranche)

L'entrée OPTIONS du menu principal et du menu de partie ouvre une liste de rubriques : SON, IMAGE, RÉINITIALISER. Contenu décidé par Hugo (réponses 57 et 67) ; tout s'applique tout de suite. Ce qui n'est pas dans cette tranche (touches, sensibilité, zone morte, daltonisme, lisibilité, sons d'alerte renforcés) n'est pas affiché.

- **Réglages** : l'autoload `godot/reglages.gd` (`Reglages`) lit `user://settings.cfg` (`ConfigFile`) au démarrage, avec ou sans menus. Fichier absent, abîmé ou valeur hors bornes ou d'un autre type : valeur par défaut, valeur par valeur, sans plantage. Valeurs par défaut = le jeu d'avant : volumes à 100 % (0 dB), plein écran, synchronisation verticale, pas de limite, FPS cachés, ping affiché. En `--headless` : rien ne s'écrit, rien ne touche la fenêtre, et le vrai fichier n'est pas lu (les réglages d'un PC n'influencent pas les tests). Un fichier abîmé (octets de contrôle, lignes qui ne sont pas de ce format) est refusé avant `ConfigFile`, qui écrirait une erreur.
- **Son** : quatre volumes de 0 à 100 % par pas de 10 sur `Master`, `Musique`, `Effets`, `Annonceur`. À 0 le bus est coupé (`mute`), à 100 il est à 0 dB. Un changement du volume des effets rejoue le son `menu_deplacement` existant au nouveau niveau ; aucun son créé.
- **Image** : plein écran, résolution, synchronisation verticale, limite de FPS (30, 60, 120, 144, 240, sans limite), affichage des FPS, affichage du ping.
- **Simulation** : la limite de FPS ne change pas la vitesse du jeu. Le test `the_simulation_runs_at_60_steps_a_second_whatever_the_frame_rate` (`crates/sb_godot/src/host.rs`) donne 60 pas par seconde à 30, 60, 144 et 240 images par seconde.
- **Fichiers** : écrans `godot/menus/screens/options_*.tscn`, ligne `godot/menus/menu_option_row.gd`, page `godot/menus/options_page.gd`, test `godot/tests/menu_options_test.gd` (jamais le vrai fichier : `use_test_path`).

Choix que la spec ne tranche pas (H) :

1. **(H) Trois écrans** : une liste de rubriques (SON, IMAGE, RÉINITIALISER) puis une page par rubrique, plutôt qu'une seule page à onglets. Retour revient sur la rubrique ouverte, puis sur OPTIONS.
2. **(H) Réinitialiser** : un bouton sur la liste des rubriques, qui remet Son et Image ensemble, sans confirmation (tout se refait en quelques touches). Il affiche une ligne de confirmation.
3. **(H) Pas de 10 %** pour les volumes ; ils s'arrêtent à 0 et à 100 (ils ne bouclent pas), les listes de choix (taille, limite de FPS) bouclent.
4. **Listes bouclantes** (plus un choix (H)) : Hugo a tranché (réponse 55 ; spec 008, critère 7). `MenuStack.WRAP_FOCUS` passe à `true` : Bas sur la dernière ligne ramène à la première, et Haut sur la première à la dernière, aussi avec Tab. Les tests de menus lisent la constante ; `menu_sounds_test.gd` et `menu_traversal_test.gd` (Tab, bâton gauche) ont été adaptés à une liste qui boucle. Les volumes, eux, s'arrêtent à 0 et à 100 ; les listes de choix (taille, limite) bouclent.
5. **(H) Résolution** : tailles proposées 1280 x 720, 1280 x 800, 1366 x 768, 1600 x 900, 1920 x 1080, 2560 x 1440, 3840 x 2160, seulement celles qui tiennent dans la zone utile de l'écran. En plein écran la ligne est grisée mais garde le focus (la navigation ne change pas quand une valeur change) et ses changements sont ignorés. Quitter le plein écran recentre la fenêtre à la taille choisie, barre de titre comprise dans l'écran utilisable : les tailles proposées tiennent avec une barre de 48 px (mesurée sur la vraie fenêtre ensuite), donc sur un écran de 1366 x 768 on propose 1280 x 720 mais pas 1366 x 768.
6. **(H) Arguments de lancement** : `--windowed`, `--fullscreen`, `--maximized`, `--resolution`, `--position` (et leurs formes courtes), `--disable-vsync` et `--max-fps` gagnent sur l'option enregistrée tant que le joueur ne change pas lui-même ce réglage (F11 ou l'option pour la fenêtre). L'option affiche alors l'état réel (une limite hors de la liste, comme `--max-fps=45`, se montre « sans limite »). **Cet état imposé n'est jamais écrit dans `settings.cfg`** : le fichier garde le choix du joueur (`_stored`). Sans fichier de réglages, la fenêtre reste ce que le projet et les arguments ont fait.
7. **(H) F11** : appelle le même code que l'option (`toggle_fullscreen`), donc l'option suit et s'enregistre.
8. **(H) FPS et ping** : les FPS sont un petit texte gris en bas à droite (rafraîchi quatre fois par seconde). Le ping de `online_hud.gd` était déjà permanent pendant un duel (spec 003, critère 48) : l'option le rend cachable, affiché par défaut ; l'avertissement de ping élevé reste affiché dans tous les cas.
9. **(H) Menu de partie** : OPTIONS entre REPRENDRE et QUITTER (l'entrée s'appelle encore « RETOUR AU MENU » dans le code provisoire). La partie en ligne continue pendant ce temps (rien n'est mis en pause).
10. **(H) Textes** : noms de rubriques et de réglages sans marque (ils viennent de Hugo) ; OUI, NON, SANS LIMITE, RÉINITIALISER, CHANGER et les sous-titres sont marqués PROVISOIRE. Barre d'aide : nouvelle action « CHANGER » (Gauche/Droite, ou la croix).

Constats du premier lancement réel (Godot 4.7.2, écran 1920 x 1080) :

- **F11 ne quittait pas le plein écran** (défaut d'avant cette tâche) : Godot reprenait une fenêtre de 1920 x 1080, qui couvre tout l'écran et que Windows garde en plein écran. `project.godot` donne maintenant 1280 x 720 à la fenêtre hors plein écran (`window_width_override`).
- **Taille enregistrée trop grande** (1920 x 1080 sur cet écran) : la ligne et la fenêtre prennent la plus grande taille proposée qui tient ; le choix reste dans le fichier.
- **F11 sur l'écran titre** ouvrait le menu principal au lieu de basculer : F11 n'est plus « n'importe quelle touche ».
- **Options par-dessus une partie** : les plateformes claires traversaient le texte ; les options posent le voile du menu de partie. **Dépassé le 25 décembre** (`fix/008-details-menus`) : OPTIONS, SON et IMAGE ont maintenant un voile à 93 % (section « détails des menus » du 25 décembre).
- **(H)** `--windowed` seul ne sort pas du plein écran avec `window/size/mode=3` : constaté, non traité.

## 21 décembre 2026 : menu Échap (spec 008, tâche 19, critère 46)

Reprendre, Options, Quitter la partie (Hugo, réponses 57 et 59, série 2, n° 38 et 39). Godot dit au pont qu'un menu est ouvert (`SimDisplay.set_menu_open`) et le pont décide (`Host::is_paused`) : hors ligne et en relecture, plus aucun pas n'avance ; en ligne la partie continue, le stickman ne reçoit plus de commandes et sa chute continue.

- **La pause ne change rien à la simulation ni aux replays** : c'est seulement l'absence de pas. Le temps passé en pause n'est pas rattrapé. Test `a_game_paused_in_the_middle_plays_back_identically`.
- **« Demander une pause »** (vote en party privée) : pas codé, il dépend des lobbies (noté dans la spec).
- **Forfait et bot au départ** (réponse 59) : côté réseau, pas fait ici. Aujourd'hui les autres voient une déconnexion (pause puis forfait). Le texte de confirmation ne promet donc ni forfait ni bot.
- **(H) Confirmation** : écran « QUITTER LA PARTIE ? », « NON, RESTER » (focus) puis « OUI, QUITTER » ; Retour vaut non. Elle est demandée aussi au bac à sable, hors ligne. L'écran de fin de partie n'en demande pas.
- **(H) Sous-titre** : « La partie est en pause. » hors ligne, « La partie continue pendant ce menu. » en ligne.
- **(H) Animations** : en pause, l'horloge d'animation s'arrête avec la partie ; la musique continue.


## 21 décembre 2026 : spec 006 validée par Tom, choix (P) du Last Stand

Tom valide la spec 006 et la partie A de l'ADR 0015. Décisions :

- **Kit (T1)** : `KitTuning` gagne un pourcentage de la vitesse de course (100 partout ailleurs, 50 pendant la charge du Last Stand) et deux drapeaux, bunnyhop et accroche au plafond, actifs partout sauf au Last Stand. Le dash reste coupé par filtrage de Défense.
- **Cadre (T7)** : 1 676 × 943 px de simulation ; dessus de la plateforme à 560 px ; bas éliminatoire à 943 px (ADR 0003 mis à jour).
- **Noms** : `games/last_stand.rs`, `LastStand`, `ArenaId::LastStand`, `last_stand.sbr`, `FROZEN_LAST_STAND_RUN`.
- **`SIM_VERSION`** : de 8 à 9 avec les règles du Last Stand.

Choix (P) codés tels qu'écrits dans la spec 006 :

- Mort subite : le multiplicateur se multiplie avec celui de la charge et vaut aussi pour la projection renvoyée sur un attaquant paré (critère 7). **Mise à jour après la relecture de la PR #128 (P, Tom, 21/12)** : il est plafonné à 10 000 ‰ (×10), atteint au pas 14 400. Sans plafond, après 45 à 80 min de mort subite, un coup enverrait un joueur au-delà d'un `i32` en position (ni borne sur les côtés, ni plafond à la vitesse de montée) et tous les pairs paniqueraient. Avec la charge (×1,8), le maximum est ×18 : 18 000 px/s pour le coup vers le haut, sommet à environ 50 000 px, loin de tout débordement.
- Coups haut et bas : bandes de 90 px de large et 48 px d'épaisseur, juste au-dessus de la tête et juste sous les pieds ; elles ne touchent pas un corps à leur propre hauteur (critère 11).
- Aucune limite sur les côtés ni en haut : seul le bas du cadre élimine (critère 8).
- Tout coup qui touche un joueur accroché le décroche ; un rétrécissement le décroche aussi (critère 18).
- Pas d'arrêt sur image après un coup (critère 19).
- Charge en l'air (choix confié par Tom, après la PR 126) : au-dessus de la demi-vitesse, le joueur qui charge freine jusqu'à 270 px/s avec la décélération en l'air du kit ; au sol, le kit freine déjà avec sa décélération au sol ; pas de glissade lancée pendant la charge (critère 14, tâche 15).
- Plusieurs attaquants sur la même cible au même pas : chaque coup est lu sur l'état d'avant le pas, la dernière projection écrite (ordre des emplacements) l'emporte sur la vitesse (cas limites).
- Dessus de la plateforme à 560 px, à régler en test (point ouvert 6 de Hugo).
- Hors `sb_sim`, toujours ouverts : bot et deux sorties au même pas (tâche 25), joueur éliminé qui quitte (T10), CI du test UDP à 8 (T4), limites chiffrées (T5), plan B (T6, ADR 0016), soirée (T8), regroupement des montées de version (T11), enchaînement des 3 manches.

## 21 décembre 2026 : Last Stand, tâche 11 (squelette), points codés au plus simple (H)

Points que ni la spec 006 ni l'ADR 0015 ne tranchent, codés au plus simple dans `crates/sb_sim/src/games/last_stand.rs` :

- **Plateforme calculée depuis le pas** : aucun champ `ledge` dans l'état (l'ADR 0015, point 3, en esquissait un). La largeur ne dépend que du numéro du pas, comme le multiplicateur de la mort subite ; `PlatformView` garde la forme de l'ADR, `prev_*` toujours égal à la largeur courante (rétrécissement d'un coup).
- **Sol qui disparaît** : le jeu ne relit pas les contacts après un palier. Le contact de la fin du pas 599 sert au pas 600 (saut du sol encore possible à ce pas), le sol est perdu à la fin du pas 600, puis le délai de grâce du kit couvre les pas 601 à 605, comme une marche hors du bord (question laissée ouverte par l'ADR 0015, Conséquences).
- **Joueur du centre** : son côté est tiré après les places ; 0 regarde à gauche, 1 à droite. Les places sont tirées par Fisher-Yates depuis la droite, un tirage par place sauf la première.
- **Tirage du départage** : consommé seulement s'il reste une égalité après la sortie de la plateforme et les poussées (Fisher-Yates sur le groupe à égalité).
- **Fin de manche** : la plateforme, le temps restant et le multiplicateur restent ceux du pas de la fin ; aucune bande annoncée après la fin.
- **`bounds` de `ArenaId::LastStand`** : le cadre ; le jeu ne le lit pas, il élimine sous le bas du cadre (943 px).
- **`sb_replay`** : `arena_number(LastStand)` vaut 3 (le compilateur le réclame) ; `arena_from_number(3)` reste `None` jusqu'à la tâche 16.

## 21 décembre 2026 : Last Stand, tâche 12 (coups), points codés au plus simple (H)

Points que ni la spec 006, ni l'ADR 0015, ni les (P) du jour ne tranchent, codés dans `crates/sb_sim/src/games/last_stand.rs` :

- **Contrôle en l'air coupé pendant les 18 pas** : en plus de l'entrée vide, le kit reçoit un réglage `KitTuning::air_control = false` (nouveau champ, vrai partout ailleurs : aucune somme existante ne change). En l'air, la vitesse horizontale de la projection est gardée au lieu d'être freinée de 135 px/s par pas. Sans cela, l'entrée vide freine exactement comme la direction opposée tenue et la perte de contrôle ne sert à rien. Mesure (test d'information, coup normal ×1) : 217 px parcourus en 18 pas sur la plateforme et 270 px en l'air, contre 50 px avec le freinage du kit.
- **Projection vers le haut d'une cible au sol** : son contact au sol est effacé au pas de la touche, et la sortie de la plateforme comptée à ce pas. Sinon, le kit freinerait la projection de 180 px/s au sol au pas suivant, avant le décollage.
- **Coup vers le bas « en l'air »** : lu à la fin du déplacement du pas de l'appui, comme le reste des actions.
- **Zone sur « toute la hauteur du corps »** : la boîte courante de l'attaquant (48 px s'il glisse au sol). Les bandes haute et basse partent du haut et du bas de cette boîte. Rectangles semi-ouverts : une boîte qui affleure la zone n'est pas touchée. Une tête qui dépasse d'une unité dans la bande haute est touchée.
- **Saut gardé en mémoire et saut mural** : effacés à la touche, comme pour l'étourdi du Sabre. Sinon, ils feraient sauter ou garder l'ancienne vitesse sans entrée.
- **Poussées du pas d'élimination** : elles sont comptées avant le départage de ce pas. Un attaquant qui tombe au même pas que sa cible est donc classé devant elle.
- **Débordement** : chaque composante d'une projection est plafonnée à 2^29 unités par seconde. C'est une garde, pas une règle : avec le plafond de la mort subite (×10) et la charge (×1,8), une projection ne dépasse jamais 18 000 px/s, et la garde n'est jamais atteinte en partie. Le produit passe par un entier de 64 bits saturé.

## 21 décembre 2026 : Last Stand, tâche 13 (parade), points codés au plus simple (H)

Points que ni la spec 006, ni l'ADR 0015, ni les (P) du jour ne tranchent, codés dans `crates/sb_sim/src/games/last_stand.rs` :

- **Perte de contrôle de l'attaquant paré** : il subit aussi les 18 pas du critère 12 (entrée vide, contrôle en l'air coupé), sans que son coup soit annulé : il va au bout de sa récupération. Le critère 19 dit que cette perte « n'est pas un étourdissement au sens du Sabre ». Sans elle, le kit freinerait tout de suite en l'air la projection renvoyée : il ne resterait qu'environ 50 px.
- **Sens de la projection renvoyée** : celle qu'aurait reçue la victime, horizontale inversée (vers le dos de l'attaquant), verticale gardée. Coup normal paré : 900 px/s vers l'arrière et 300 px/s vers le haut ; coup vers le haut : 200 px/s vers l'arrière et 1 000 px/s vers le haut ; coup vers le bas : 800 px/s vers le bas, tout droit. La mort subite s'y applique (P du critère 7). Conséquence : l'attaquant dont le coup vers le bas est paré part vers le bas, comme sa victime ; à côté de la plateforme, la parade le rapproche de l'élimination. **Question à poser à Hugo : doit-il partir vers le haut ?** (Spec 006, critère 16 et point ouvert 7.)
- **« Le parant regarde l'attaquant »** : le milieu de l'attaquant est du côté de son regard. À la même abscisse (un coup vers le bas ou vers le haut juste au-dessus ou en dessous), la parade marche quel que soit le regard.
- **Fin de la parade réussie** : le parant est neutre au pas suivant (convention de la spec) et retient le pas de son dernier renvoi (`parried_at`, dans la vue).
- **Plusieurs auteurs au même pas** : un attaquant paré et touché par un tiers au même pas a les deux pour derniers touchants. Comme entre attaquants (P), le plus grand emplacement donne la vitesse. Seule la touche annule son action. Un parant touché de dos au même pas pare quand même les coups qu'il regarde, et sa parade est annulée par la touche.
- **Parade ratée** : au premier pas après la fenêtre, la vitesse horizontale passe à 0. Le saut gardé en mémoire et le saut mural sont effacés, comme au Sabre. Ensuite, le kit reçoit l'entrée vide pendant 18 pas.
- **Éliminé pendant sa parade** : son action reste figée, comme celle d'un éliminé pendant un coup. Il n'a ni parade ratée ni renvoi, et un coup sur lui n'a aucun effet.

## 21 décembre 2026 : Last Stand, tâche 14 (accroche au rebord), points codés au plus simple (H)

Points que ni la spec 006, ni l'ADR 0015, ni les (P) du jour ne tranchent, codés dans `crates/sb_sim/src/games/last_stand.rs` :

- **Une seule accroche par passage en l'air** : sans cela, un joueur qui lâche au bout de 60 pas, encore dans la zone, se raccrocherait aussitôt. Elle se recharge en se posant sur la plateforme et à chaque coup reçu. Une remontée ne la recharge pas.
- **Renvoi de parade** : il compte comme un coup reçu. Il décroche l'attaquant accroché, lui interdit l'accroche pendant 30 pas et la recharge ensuite.
- **Pendant l'accroche, seul l'appui sur Saut agit** : Action, parade et direction sont ignorées, sans mémoire, dès le pas de l'accroche. Au pas du lâcher (le 61e), tout rejoue ; Saut y est l'appui ordinaire du kit (saut contre le flanc ou double saut), plus une remontée.
- **Action commencée avant l'accroche** : le critère 18 n'exige pas l'état neutre. Le joueur s'accroche donc aussi pendant un coup, une fenêtre de parade ou une parade ratée, et l'action va à son terme. Seule exception (tâche 15) : un coup dont Action est encore tenue à la fin de sa préparation, ou pendant sa charge, est perdu. Pendant une parade ratée, Saut est ignoré aussi.
- **Hauteur de l'accroche** : le joueur est collé au flanc (24 px au plus d'un coup), à la hauteur où il se trouve.
- **Remontée** : le premier saut du kit (1 131 px/s, environ 200 px). Depuis le bas de la zone (tête 48 px sous le dessus), les pieds passent environ 55 px au-dessus de la plateforme : la direction tenue vers elle suffit à s'y poser. Sans direction, il retombe le long du flanc.
- **Remontée tête sous le dessous de la plateforme** (haut de la boîte à plus de 16 px sous le dessus) : la direction est ignorée jusqu'à ce que la tête touche le flanc, deux pas au plus. Sans cela, tenir la direction vers la plateforme faisait passer le joueur dessous, et sa tête butait. Si un palier retire le flanc avant ce contact, la direction agit dès le pas du palier. Aucun champ ne sépare cette remontée d'un vrai saut contre le flanc : c'est la vitesse horizontale qui le fait, nulle pour la remontée, jamais nulle pour le saut (600 px/s, freinés jusqu'à 270 px/s pendant une charge), qui garde son comportement.
- **Saut pressé au pas exact d'un palier** : le palier décroche d'abord, puis le kit joue un pas ordinaire avec les contacts de la fin du pas d'avant, comme pour le sol qui disparaît. Ce n'est donc pas une remontée : saut contre le flanc si le haut de la boîte était à moins de 16 px sous le dessus, double saut sinon.
- **Double saut** : rechargé par l'accroche à toute hauteur, même s'il avait déjà servi, comme par tout contact avec un mur dans le kit.
- **Pose** : le kit n'en a pas pour l'accroche, il reste sur `Fall`. Godot lit `ledge_side` et `ledge_since` dans la vue.

Questions ouvertes (Hugo) :

- Bas doit-il faire lâcher avant les 60 pas ? Aujourd'hui, non.
- Un coup normal donné depuis la plateforme ne couvre que ce qui dépasse au-dessus d'elle : il touche un joueur accroché seulement si sa tête dépasse (haut de la boîte entre 16 px au-dessus et le dessus, soit un quart de la zone). Plus bas, il faut le coup vers le bas, donné en l'air. Est-ce voulu ?
- L'accroche pendant une parade ratée ou la récupération d'un coup doit-elle rester permise ?

## 21 décembre 2026 : Last Stand, tâche 15 (coup chargé), points codés au plus simple (H)

Points que ni la spec 006, ni l'ADR 0015, ni les (P) du jour ne tranchent, codés dans `crates/sb_sim/src/games/last_stand.rs` et `crates/sb_sim/src/movement.rs` :

- **Accroche au rebord, Action tenue** : le coup ne part jamais tant qu'Action est tenue (critère 13). Un joueur accroché à la fin de sa préparation (accroche à ce pas comprise) ou pendant sa charge perd donc son coup et redevient neutre, sans coup.
- **Accroche au rebord, Action relâchée** : le coup part. Relâchée pendant la préparation, accroché ou non : au pas P + 6, sans charge. Relâchée pendant la charge, au pas même de l'accroche : à ce pas, avec sa charge.
- **Accroche finie avant la fin de la préparation** (remontée ou palier) : les pas tenus pendant l'accroche comptent et la charge commence au pas P + 6, comme d'habitude.
- **Action relâchée puis pressée de nouveau pendant la préparation** : le relâchement compte, le coup part sans charge. Un nouvel appui entre deux pas compte aussi comme un relâchement (ADR 0006, section 2).
- **Nouvel appui pendant la charge, bouton vu tenu à chaque pas** : il compte aussi comme un relâchement (même règle). Le coup part à ce pas, avec les pas tenus jusque-là ; le nouvel appui est ignoré, sans mémoire.
- **Parade pressée pendant la charge, ou au pas du relâchement** : ignorée, sans mémoire, comme pendant un coup.
- **Glissade en cours au début de la charge** : elle finit au premier pas de la charge, comme si Bas était relâché, et le joueur freine jusqu'à 270 px/s. Sinon, glisser avant de charger garderait 540 px/s pendant les 30 images de la glissade, soit toute la charge.
- **Saut mural pendant la charge** : il part à 600 px/s et freine dès son pas (465, 330, puis 270 px/s). Ses 8 images ignorent toujours les directions ; sa hauteur ne change pas.
- **Direction du coup** : celle de l'appui, gardée pendant toute la charge. Un coup vers le bas chargé en l'air reste un coup vers le bas s'il est relâché au sol.
- **Réglages du kit** : `KitTuning` gagne `air_excess_kept` et `ground_slide`, vrais partout ailleurs : aucune somme existante ne change. Au sol, la charge freine avec la décélération au sol du kit (4 000 px/s², direction tenue).

Questions ouvertes (Hugo) :

- Un coup vers le bas chargé en l'air puis relâché au sol frappe sous la plateforme : il ne touche presque personne. Est-ce voulu, ou doit-il devenir un coup normal ?
- Un joueur qui charge peut se retourner, et le coup part du côté où il regarde au relâchement. Est-ce voulu ?

## 21 décembre 2026 : Last Stand, tâche 16 (replays), points codés au plus simple (H)

Points que ni la spec 006, ni l'ADR 0015 ne tranchent, codés dans `crates/sb_replay` et `crates/sb_godot/src/replaying.rs` :

- **Arène 3 relue** : `arena_from_number(3)` rend le cadre de Last Stand. Un replay de bac à sable dans ce cadre devient lisible, ce que l'ADR 0015 accepte (« valide et inutile », rien de solide). Avant, il s'écrivait mais ne se relisait pas. Aucun menu ni aucune touche n'y mène.
- **Classement dans `replay-check`** : une ligne « Classement : » suit « Résultat : identique », pour Last Stand seulement ; le texte des autres jeux ne change pas. C'est la place de chaque joueur dans l'ordre des emplacements, comme dans `record-verify`, et « aucun » si la manche n'est pas finie. Rien n'est affiché en cas d'écart.
- **1 joueur** : refusé par `GamePlayerRange` (« 1 joueur pour le jeu 2, qui en demande de 2 à 8 »). 9 joueurs gardent l'erreur existante (« 9 joueurs, attendu de 1 à 8 »), vérifiée avant.
- **Relecture dans Godot** : un replay de Last Stand y était refusé avec un texte jusqu'à la tâche 17. Depuis la tâche 17, le refus et son test sont retirés : F6 rejoue un Last Stand comme un Sabre (F5 l'enregistre, F6 le rejoue).

## 21 décembre 2026 : Last Stand, tâche 17 (hôte à N joueurs, caméra, plateforme, HUD), points codés au plus simple (H)

Points que ni la spec 006, ni les ADR 0003, 0005, 0015 et 0019 ne tranchent, codés dans `crates/sb_godot` et `godot/` :

- **Touche F8** (touche de développement libre : F1 à F7 et F11 sont prises) : lance un Last Stand local, ou revient au dernier bac à sable s'il est affiché. Le nombre de joueurs vient de l'argument `--last-stand-players=<n>` après `--` (2 à 8, **8 par défaut**) : on change de nombre sans recompiler. Hors de 2 à 8 : refus avec un message, rien n'est touché. Le joueur 1 est aux commandes, les autres n'ont pas d'entrée (comme F4 au Sabre). F4 depuis le Last Stand lance un Sabre ; F8 depuis le Sabre lance un Last Stand ; F2 y est refusé.
- **Graine du Last Stand local** : 1, fixe (`LOCAL_LAST_STAND_SEED`). Elle tire les places et le regard du joueur du centre : deux lancements locaux donnent la même manche.
- **Zoom 110/96** : c'est l'exception de l'ADR 0003. Le pont donne le zoom du jeu affiché (`game_zoom`) et `main.gd` le relit avec le cadre à chaque changement de partie (y compris le début et la fin d'une relecture). Le cadre de 1 676 × 943 px tient alors dans les 1 920 × 1 080 px de l'écran : la caméra reste au milieu du cadre et ne suit personne.
- **Fond** : le fond sombre commun (`#1E2230`), pas le prune ni le vert sapin du guide de style, qui restent à trancher. Pas de repères de défilement (la grille des autres jeux) : le cadre est fixe.
- **Bande annoncée** : rouge-orangé `#FF5A1F` à 30 % d'opacité, dessinée par-dessus la plateforme, de chaque bord au bord annoncé ; opacité fixe pendant toute l'annonce (pas de clignotement). C'est la seule place de cette teinte dans ce jeu.
- **Plateforme** : bords interpolés entre `prev_*` et le dernier pas avec l'alpha du dessin, comme les murs du Sabre. Le palier est instantané : `prev_*` vaut déjà `left`/`right`, il n'y a rien à lisser.
- **Joueur éliminé** : plus dessiné du tout (ni stickman, ni trait). Son éclatement en traits est la tâche 19.
- **Pas de trait de recharge** : le Last Stand n'a pas de dash (critère 34), le dessin du trait est coupé pour ce jeu.
- **HUD** : temps restant « m:ss » en haut au centre, en gris ; « MORT SUBITE » à sa place, en blanc, à 70 s s'il reste plusieurs survivants (critère 35, (P) : à la place du temps) ; en dessous, « n joueurs en jeu ». Le guide de style dit « au centre, en grand » pour la mort subite : non codé ici, le haut de l'écran suit le critère 35 et la tâche. Les textes sont écrits en français dans le pont (`last_stand_display.rs`), comme ceux du Sabre ; le fichier `.po` ne sert qu'aux menus.
- **Fin de manche** : grand texte « JOUEUR n GAGNE » dans la couleur du gagnant, puis une ligne par joueur « 1.  J3 », « 2.  J5 »... de la première place à la dernière, chacune dans la couleur du joueur. Rien de plus (pas de points, pas de manche suivante : le groupe est la tâche 20 et suivantes).
- **Poses** : les poses du kit, sans coup, charge, parade, accroche ni projeté : ce sont les tâches 18 et 19. Aucun sabre n'est dessiné, aucune barre de touches.
- **Sons** : ceux du mouvement partent comme au bac à sable (ils lisent `PlayerView`). Aucun son du Sabre ne part (leurs lectures passent par `FighterView` et `MatchView`, vides ici) ; les sons propres au Last Stand sont hors tâche.
- **Rapport en ligne** : `online_report` écrit `last_stand` à la place de `sandbox` pour ce jeu. Le jeu en ligne à N reste la tâche 20 : rien n'est branché.
- **Captures** : `godot/tools/capture_last_stand.gd`, images dans `target/captures-last-stand/` (hors de git). À 70 s, un groupe immobile n'a plus que deux survivants (les autres tombent aux rétrécissements) : la capture de la mort subite montre donc 2 joueurs en jeu.
- **Bouton « LAST STAND LOCAL   (OUTIL DE DEV) »** (demande de Tom, commit séparé) : sous le Sabre local de l'écran de lancement, clé `LAUNCH_LAST_STAND` (marque PROVISOIRE comme celle du Sabre), dans le groupe `Launch.GROUP`, par `_try_launch` et un `SimDisplay` neuf : le bouton ouvre donc toujours le Last Stand (F8 bascule, le bouton jamais). Nombre de joueurs : `Launch.last_stand_players()` (`--last-stand-players=<n>`, 8 par défaut), partagé avec F8 ; un refus du pont s'affiche comme les autres refus du menu. **Non lancé** : tout ce commit est écrit sans avoir tourné dans Godot (Tom jouait sur ce PC) ; tests complétés : `menu_launch_test.gd`, `menu_return_test.gd`.
- **Corrections de relecture (non lancées dans Godot)** : le classement de fin tient au-dessus des têtes (titre à y = 230, 8 lignes de 26 pt tous les 32 px de 285 à 509, calculé) ; tests écrits pour les retours de cadre et de zoom (menu : Last Stand puis bac à sable, Sabre, Last Stand ; F4 depuis le Last Stand ; F6 d'un replay de bac à sable depuis le Last Stand et l'inverse), les sons communs après une élimination, et la boucle de `main.gd` à 2, 3 et 5 joueurs ; test de l'hôte aux pas 599, 600 et 601 ; `guide-de-style.md` ligne 135 alignée sur la spec (mort subite en haut à la place du temps), question posée à Hugo.

## 21 décembre 2026 : Last Stand, tâches 20 et 22 (en ligne de 2 à 8 joueurs), points codés au plus simple (H)

Points que ni la spec 006, ni les ADR 0011 et 0014 ne tranchent, codés dans `crates/sb_net`, `crates/sb_godot` et `godot/` :

- **Jeu du groupe** : `--room=udp` et `--room=steam` lancent Last Stand, comme les écrans du menu. `--room-game=sandbox` garde le bac à sable pour les essais et les mesures (`--room-game=last-stand` est le défaut, tout autre texte est refusé). `scripts/dev/room-local.sh` : variable `ROOM_GAME`.
- **Fiche de partie** (`sb_net/src/transport/card.rs`) : 22 octets devant les seuls messages de synchronisation GGRS : marque, numéro de protocole (1), jeu, `SIM_VERSION`, nombre de joueurs, graine. Un message sans la même fiche n'arrive jamais à GGRS : aucun pas n'est joué, la session s'arrête sur `NetError::OtherMatch` et chaque machine affiche ce qui diffère. Une seule différence est dite par joueur, dans cet ordre : version, jeu, nombre de joueurs, liste. La graine vient de la liste triée : deux listes différentes de même taille sont donc vues ici. Elle n'est jamais affichée.
- **Trois adieux** : une machine qui refuse envoie 3 fois sa fiche seule, pour que l'autre s'arrête aussi au lieu d'attendre 30 s. Si les trois se perdent, l'autre machine s'arrête au bout du délai de synchronisation.
- **Duel** : aucune fiche, aucun octet ne change. Un groupe de 2 joueurs a une fiche, mais garde les textes du duel (« Erreur du duel en ligne », « adversaire »), comme avant.
- **Limite** : une machine absente de ma liste reste une inconnue, ses paquets sont jetés sans être lus. Le refus vient alors au bout des 30 s, avec le nom des joueurs manquants.
- **Sons à la prédiction** (coup, touche, parade) : la règle de l'ADR 0011, comme au Sabre. Jamais deux fois pour un même événement, mais un son parti sur une prédiction fausse ne se reprend pas. Les attendre jusqu'à la confirmation les ferait partir jusqu'à 8 pas (133 ms) après l'image.
- **Sons confirmés** (élimination, annonce d'un rétrécissement, mort subite) : ils attendent que le pas où l'événement est vu soit confirmé, donc jamais pour un événement annulé. Une annonce que la fin de la manche coupe avant sa confirmation n'a pas de son.
- **Coup découvert tard** : en ligne, un coup dont les 4 pas actifs ont été sautés par une correction sonne au début de sa récupération au lieu d'être perdu.
- **Sons choisis** : le même pour les trois coups et la charge relâchée (`coup.wav`) ; `decompte.wav`, qui ne servait pas, pour l'annonce d'un rétrécissement ; « Mort subite ! » de l'annonceur ; élimination avec son ding, sans « K.O. ! » (jusqu'à 7 par manche) ni son de victoire. Un attaquant repoussé par une parade n'a que le son de parade, pas celui de la touche.
- **Départ après la fin** : si un joueur part quand le classement est confirmé, le texte le dit sans parler d'une partie interrompue ; le classement reste affiché.
- **F6 après une partie en ligne** : refusé pendant la partie, permis dès qu'un départ l'a arrêtée. Le jeu local reprend après la relecture.
- **Tests Godot dans la CI** : `room_udp_test.gd` (3 hôtes, refus) et `room_udp_8_test.gd` (8 hôtes à Last Stand, relevés, F5, `replay-check`, F6) passent dans `godot-smoke.sh`, quelques secondes chacun.
- **Attente dans le relevé (ADR 0016)** : deux lignes de plus, comptées par la boucle du pont et non par la session, qui ne voit que les appels à `advance` : `skipped_steps` (pas dus passés sur conseil de GGRS) et `dropped_steps` (pas dus de l'image abandonnés après un appel bloqué, sans cet appel). Un relevé d'avant n'a pas ces lignes : leur absence veut dire « non mesuré », pas 0. La formule de G1 dans l'ADR 0016 (`blocked_calls` seul) ne change pas ici : à revoir avant la soirée. Reste hors du relevé : le temps que l'horloge jette au-delà de 5 pas par image, quand une machine rame.
- **Relance pendant que les autres jouent encore** : un message en jeu n'atteint la session que s'il vient de la session du pair dont la dernière poignée de main portait la bonne carte. (**Remplacé le 27 décembre** : la session qui a fini la poignée de main, voir la fin de ce fichier.) Sans cela, GGRS paniquait chez celui qui relance (test `a_machine_left_in_the_previous_match_does_not_break_the_next_one`). (Le duel n'avait pas de carte à cette date ; il a la même depuis le 25 décembre, spec 003, critère 58, donc la même protection.)
- **Limites connues, laissées ainsi** : une machine qui arrive après le refus des autres lit « n'ont pas répondu » au bout de 30 s, pas la raison. Fenêtre pleine, un coup garde son appui mais prend la direction la plus récente (critère 11, à revoir). Ouvrir le menu Échap pendant une charge fait partir le coup, comme une perte de focus. En UDP, deux listes dans un ordre différent ne sont pas refusées (outil de développement). Relancer par Steam dans le même processus : à essayer à la main.

## 21 décembre 2026 : Last Stand, tâches 18 et 19 (poses), points codés au plus simple (H)

Points que ni la spec 006, ni le guide de style, ni l'ADR 0019 ne tranchent, codés dans `crates/sb_godot/src/last_stand_poses.rs` et `godot/` :

- **Priorité** : éliminé ; puis les pas actifs du coup (un coup qui peut encore toucher se voit, même paré ou accroché) ; puis accroché ; puis perte de contrôle ; puis l'action en cours. La manche finie, plus de pose de coup, de charge, de parade ni de projeté : pose générale.
- **Disque au bout du membre** : un disque de la couleur du joueur au poing (au pied pour le coup vers le bas) pendant le coup actif, et au poing pendant la charge. Il grossit avec la charge (rayon 2,5 à 5 px), le corps descend et le bras recule ; à pleine charge, il tremble de 0,7 px.
- **Charge** : la hauteur du poing tiré dit le coup qui vient (bas derrière : haut ; levé derrière : bas ; entre les deux : normal). La force plafonne à l'écran à 36 pas tenus, comme le guide.
- **Portée non dessinée** : le dessin reste dans la boîte (28 px, plus 6 px de bras). Rien ne montre les 90 px du coup ni les bandes de 48 px (question pour Hugo).
- **Préparation** : elle s'installe en 3 pas depuis la pose du kit, comme au Sabre. La récupération se tient jusqu'au bout, sans fondu vers le neutre.
- **En course**, les jambes continuent leur cycle sous le coup et la charge, sauf le coup de pied vers le bas ; **en glissade**, seuls les bras changent.
- **Projeté** : en l'air, le dessin garde le regard du joueur (il ne se retourne pas), corps arqué s'il part le dos devant, poitrine devant s'il a été touché dans le dos, bras et jambes en l'air s'il est envoyé droit vers le bas. Au sol, tant que dure la perte de contrôle : sonné, à genoux, bras ballants (distinct de la parade ratée). **Complété le 25 décembre** (`feat/006-pose-projete`) : envoyé en arrière, le joueur a les bras ouverts et détendus, un devant et un derrière, mains sous les épaules, au lieu des mains devant le visage. Le reste de la ligne tient.
- **Parade réussie** : la vue repasse au neutre au pas même de la parade ; la pose reste jusqu'à 8 pas lus sur `parried_at`, tant que le joueur n'a rien d'autre à montrer et que sa pose du kit est à l'arrêt ou à l'atterrissage (`Idle`, `Land`). Un joueur qui court, saute, glisse au mur ou pend au rebord n'a donc pas les bras en parade après coup : parée au contact dans ces cas, elle ne se voit pas. **Remplacé le 25 décembre** (`feat/006-touche-parade-visibles`) : la garde se voit aussi en course, en saut, en chute, en glissade, au mur et au rebord (section « touche et parade visibles » du 25 décembre).
- **Parade d'un accroché** : tant que la fenêtre d'une parade commencée avant l'accroche est ouverte, une main tient le rebord et l'autre bras pare.
- **Coup d'un accroché** : une main tient le rebord, l'autre (ou le pied) frappe, avec le disque.
- **Accroche** : la main va à l'angle de la plateforme. Quand le joueur s'est accroché bas (dessus de la plateforme jusqu'à 144 px au-dessus des pieds, soit 48 px au-dessus de la tête), la main s'arrête au plus haut que la boîte permet (101 px) : passé 117 px (l'épaisseur de 16 px en plus), elle est **sous** la plateforme, dans le vide, sans la toucher. Le bras ne s'allonge pas hors de la boîte (question pour Hugo).
- **Éclatement** : 30 pas (500 ms), effacement sur les 12 derniers ; 11 morceaux (tête, cou, torse, bras et jambes en deux). Le corps étant sous le cadre, la gerbe part du bord bas, à sa verticale (à 90 px au moins des côtés), et remonte dans la marge. Calculé depuis `eliminated_at` seul : un rollback qui annule l'élimination l'efface.
- **Pas de flash blanc ni de son** à la touche ou à l'élimination : hors de ces tâches. **Dépassé** : les sons de Last Stand, dont la touche et l'élimination, sont branchés depuis les tâches 20 et 22 du 21 décembre (section plus haut). Le joueur touché a un flash blanc depuis le 25 décembre (`feat/006-touche-parade-visibles`) ; l'éliminé n'en a toujours pas.

## 21 décembre 2026 : Last Stand, tâches 21, 23 et 24 (match à 8 sous rollback, mesures, soirée), points codés au plus simple (H)

Une manche entière de Last Stand tient sous rollback à 3, 5 et 8 joueurs, en mémoire, avec les réglages de l'ADR 0010. Aucun défaut trouvé dans les règles, le rollback ni les replays. Rien n'a été joué entre deux machines.

**Mesures de Last Stand à 8** (release, 3 600 pas ; remplacent celles du bac à sable du 19 décembre) :

| Mesure | Bon | Moyen | Mauvais | Limite |
|---|---|---|---|---|
| Ping calculé (moyenne) | 67 à 100 ms (83) | 133 à 200 ms (167) | 233 à 333 ms (283) | 150 ms (Hugo) |
| Attente, pire machine, médiane de 20 tirages du réseau (min à max) | 0,02 % (0 à 0,05) | 0,6 % (0,4 à 1,9) | 14 % (13,7 à 15,5) | 1 %, 5 %, aucune |
| La même comme en jeu : conseil de GGRS suivi, une machine partie 20 images après | 0,6 % (0,5 à 0,7) | 1,0 % (0,7 à 2,6) | 14,5 % (14,1 à 16,0) | 1 %, 5 %, aucune |
| Sans conseil, tirage du test, 12 exécutions | 0 % | 0,47 % | 14,5 % (14,3 à 14,6) | 1 %, 5 %, aucune |
| Pas rejoués par seconde, moyenne des 8 (pire machine) | 44 (95) | 140 (192) | 239 (245) | aucune |
| Profondeur maximale de rollback | 6 | 7 | 7 | 8 (fenêtre) |
| Plus longue attente, au rythme réel, un tirage, sans conseil | 0 | 0,2 s | 0,6 s | aucune |
| Plus longue attente comme en jeu, médiane de 20 tirages (max) | 0,3 s (0,3) | 0,6 s (1,2) | 1,0 s (2,1) | aucune |
| Débit envoyé, pire machine, au rythme réel, sans en-têtes | 44 ko/s | 51 ko/s | 58 ko/s | 65,5 ko/s (64 Kio/s) |

| Coût à 8, médiane de 30 exécutions (min à max) | Release | Limite |
|---|---|---|
| Rollback complet : 1 chargement, 8 sauvegardes, 9 pas | 12,8 µs (12,3 à 18,7) | 2 ms |
| Image sans rollback | 1,7 µs (1,5 à 2,3) | 2 ms |

Mesures dérangées : d'autres compilations tournaient sur le PC (charge de 30 à 100 %). Les durées sont donc plutôt gonflées ; les comptes ne dépendent presque pas de la charge.

**Corrigé après relecture** : le ping des profils est une plage, car la gigue ne fait qu'ajouter. « Moyen » dépasse 150 ms en moyenne. Limites des mesures : pertes sans rafales, 56 liens identiques, pas de dérive d'horloge, un tirage par profil en CI (détail dans l'ADR 0016).

**À savoir** : avec les en-têtes UDP (calcul, environ 940 messages par seconde), les trois profils passent les 64 Kio/s (environ 69, 75 et 82 Kio/s). La limite se juge aujourd'hui sans en-têtes (T5).

| Point | Choix provisoire | Alternative |
|---|---|---|
| Entrées des manches de test | Un pilote qui lit la partie et vise à atteindre la mort subite avec au moins 2 survivants, un seul fichier pour trois crates (`crates/sb_sim/tests/last_stand/round.rs`) | Entrées tirées sans regarder la partie : tout le monde tombe avant 20 s |
| `FROZEN_LAST_STAND_RUN` | 4 manches entières (2, 3, 5 et 8 joueurs), plus 60 pas après la fin ; la manche à 8 est aussi `last_stand.sbr` | Une seule manche à 8 |
| Taille de `last_stand.sbr` | 82 Ko (le pilote change souvent de touche) ; les deux tests qui abîment un fichier octet par octet gardent les trois petits fichiers | Un pilote plus calme, un fichier plus petit |
| « Un rollback a traversé un événement » | Il charge un état d'avant, rejoue le pas et y revoit l'événement de la manche confirmée. Pour les coups, la charge, la parade et la projection, le test exige aussi au moins un premier passage faux, corrigé | Compter seulement les pas rejoués |
| Maillages joués | 3 à 3 joueurs, 2 à 5, 1 à 8 : un seul maillage à 3 joueurs ne rejoue la fin de manche qu'une à quatre fois | Un seul maillage, test moins sûr |
| Conducteur des tests de groupe | Quand tout attend la relance de GGRS (200 ms), il dort une image par tour au lieu de 1 ms : l'attente compte 12 appels comme en jeu, au lieu de 200. Limites inchangées | Garder 1 ms : 2 tirages sur 12 du profil « moyen » dépassaient 5 % pour cette seule raison |
| Mesure au rythme réel | Test ignoré par défaut (plus d'une minute), à lancer à la main avant la soirée | Le lancer en CI |
| Part d'attente (G1) | Appels bloqués, pas sautés sur conseil de GGRS et pas abandonnés, sur ce total plus les pas nouveaux. Un ancien relevé est marqué « * » | Garder les appels bloqués seuls : attente sous-estimée |
| Joueur hors périmètre (S4) | `ping_fin` au-dessus de 150 ms dans au moins 2 parties comptées, confirmé par les relevés des autres ; un pic seul ne suffit pas | Ajouter un ping moyen au relevé |
| S2 entre 1 % et 5 %, et S5 raté seul | S3 et S5 tranchent le premier ; le second se traite par les réglages, puis une soirée courte, avant de parler du plan B | À fixer par Tom et Hugo |
| Coupure d'un joueur en test | Liens à 5 % de perte, 100 à 133 ms à sens unique ; instant choisi pour que des corrections arrivent après la coupure, et test raté si aucun rollback ne la traverse | Liens sans perte |
| Limite de 2 ms | Sur la médiane, en release seulement ; 10e et 90e centiles affichés | Limite sur le 90e centile : instable en CI |
| Soirée à 8 (`docs/playtests/soiree-8-last-stand.md`) | Valable avec au moins 3 parties comptées, les 8 relevés et 8 réponses écrites ; ordre des réglages à essayer avant le plan B ; question sur le lag posée en dernier | À fixer par Tom et Hugo |
| Lecture des relevés | `scripts/dev/playtest-reports.sh`, un tableau de G1 à G6 | Lire les fichiers à la main |

**Ne bloque plus la soirée** : `--room` lance Last Stand depuis les tâches 20 et 22, faites le même jour. Il manque l'essai Steam à 2 PC, puis à plus de 2.

## 21 décembre 2026 : touches, côté Godot (spec 008, tâches 23 à 29), points codés au plus simple (H)

Points que ni la spec 008 ni l'ADR 0020 ne tranchent :

- **Noms des actions** (H) : GAUCHE, DROITE, HAUT, BAS, SAUTER, ACTION, DASH, PARER, PAUSE, DÉPLACEMENT, ZONE MORTE DU STICK. Tous les textes de la page sont provisoires.
- **R et Y** (H) : réservées pour Recommencer, refusées à la capture avec une ligne, pour toutes les actions.
- **TOUT RÉINITIALISER** (H) : un seul appui, sans demande de confirmation.
- **Molette** : refusée (question H1 de l'ADR encore ouverte chez Hugo).
- **Pause sur une touche des menus** (H) : elle ouvre le menu de partie ; dans ce menu, les flèches, Entrée, A, les clics gauche et droit gardent leur rôle de menu et ne le ferment pas. Échap et Start le ferment toujours.
- **Capture** (H) : Échap au clavier et Start à la manette annulent quel que soit le périphérique de la capture (sur la ligne Pause : ils rendent la touche par défaut de ce périphérique). La barre d'aide est cachée pendant la capture.
- **Voile de la page en partie** (H) : 93 % au lieu de 78 % sur la seule page TOUCHES, les plateformes traversaient le texte. **Remplacé le 25 décembre** (`fix/008-details-menus`) : voile plein sur TOUCHES, 93 % sur OPTIONS, SON et IMAGE, 78 % au menu Échap.
- **Manette PlayStation** (H) : reconnue par son nom (« PS3 », « PS4 », « PS5 », « DualShock », « DualSense », « Sony », « PlayStation »), celui de la dernière manette utilisée.
- **Pont sans affichage** : `keyboard_get_label_from_physical` n'existe pas en `--headless` (une erreur est écrite) : elle n'y est pas appelée, la lettre QWERTY de la position est rendue. Avec une fenêtre sur un clavier AZERTY, la position A rend « Q ».
- **Langues** : le catalogue reste en français seul (T6) ; l'anglais et l'espagnol demandés par la tâche 25 ne sont pas écrits. **Remplacé le 25 décembre** (PR 156) : les noms des touches sont écrits en anglais et en espagnol, textes provisoires. Les claviers AZERTY et QWERTY restent à essayer à la main.
- **Ligne abîmée** : après un titre de section illisible, les lignes suivantes sont ignorées jusqu'au prochain titre, pour ne pas tomber dans la section précédente.

## 25 décembre 2026 : fin de la navigation des menus (spec 008, critères 6 à 9), choix sans source (H)

- **Quitter le jeu** (H) : écran à part (`quit_game`), textes « QUITTER LE JEU ? » et « Tu veux vraiment partir ? », boutons repris de la confirmation de partie. Sur le titre, le clic droit ne passe donc plus au menu principal : il demande à quitter.
- **ZQSD** (H) : ajoutés aux actions `ui_*` par position physique ; la barre d'aide garde « Haut/Bas ». Dans un champ de texte, ce sont des lettres ; un caractère tapé dans un champ atteint avec les flèches ouvre la saisie.
- **Survol** (H) : il sélectionne aussi les champs de texte, seulement sur un vrai mouvement de souris, sans bouton tenu.
- **Curseur** (H) : un mouvement de moins de 2 px par événement ne le fait pas revenir (même seuil que le dernier périphérique).
- **Pause sur Z, Q, S ou D** (H) : la touche ouvre le menu de partie mais ne le ferme plus, car elle y est une touche de menu, comme les flèches ; Échap et Start le ferment toujours.

## 25 décembre 2026 : transitions des menus (spec 008, tâche 38, critère 45), choix provisoires (P)

Valeurs dans `godot/menus/menu_transitions.gd`, à confirmer par Hugo :

| Point | Choix provisoire | Alternative |
|---|---|---|
| Les 18 pas du fondu (P) | Passage au noir seul ; le jeu apparaît d'un coup à l'image suivante et commence là | 18 pas au total : noircir puis découvrir le jeu |
| Sens du glissement (P) | Ouverture : l'écran arrive par la droite ; retour : par la gauche (`SIDE_OPEN`, `SIDE_BACK`) | Sens inverse, ou vertical |
| Distance et écran quitté (P) | L'écran qui arrive part à 96 px (`SLIDE_DISTANCE`), à l'ouverture comme au retour, et ralentit en fin de course ; l'écran quitté disparaît tout de suite | Toute la largeur, avec une image inerte de l'ancien écran qui sort |
| Menu Échap (P) | Il s'ouvre et se ferme sur la partie sans glisser ; ses pages glissent, le voile reste en place | Glisser aussi à l'ouverture |
| Retour d'un jeu au menu (P) | Coupure | Fondu au noir aussi |
| Direction tenue pendant le noir (P) | Pressée puis gardée pendant le noir, elle ne compte pas dans la partie : il faut un nouvel appui (comme sous un menu, critère 12) | Reprendre les touches tenues au départ de la partie |
| Tâche 37 : touches des menus (P) | Les menus restent sur ZQSD et les flèches, même si le joueur a remappé ses déplacements | Suivre ses touches |
| Tâche 37 : curseur (P) | Il ne se cache que dans les menus, rien ne change en partie | Le cacher aussi en partie |

## 25 décembre 2026 : décor et champs des menus (spec 008), choix provisoires (P)

Réglés dans `godot/menus/menu_theme.gd` et `godot/menus/menu_stage.gd`. Tous réversibles. Vu sur captures, pas joué à la main.

| Point | Choix provisoire | Alternative |
|---|---|---|
| (P) Cadre d'un champ sélectionné | Il reste gris (`BORDER`), seule la barre blanche s'ajoute : un contour blanc veut dire « c'est toi » | Cadre blanc |
| (P) Taille d'un champ sélectionné (« plus grand ») | Inchangée : un thème ne règle pas la police par état, et grandir ferait sauter les champs et les boutons en dessous | Police ou hauteur plus grandes au focus, réglées dans l'écran de base |
| (P) Texte tapé d'un champ | `TEXT` dans tous les cas : le blanc pur veut dire « sélectionné » et un thème n'a pas de couleur de texte « focus » pour un champ | Blanc pur au focus, par script |
| (P) Texte d'exemple, champ sélectionné | Reste gris, pour rester distinct du texte tapé | Gris clair (`HOVER`) |
| (P) Décor du menu principal | Sol et rampe dessinés 4 000 px au-delà de la zone 16:9, coupés par la fenêtre | Suivre la taille de la fenêtre à chaque image |

## 25 décembre 2026 : ADR 0022, parcours en fichiers texte, choix provisoires

ADR 0022 (spec 007, tâche 8), accepté par le producteur à la place de Tom le 25/12/2026. Rien n'est codé à cette date. Les choix (P) sont pris en provisoire et Hugo peut les corriger à son retour ; les valeurs (H) sont techniques, réversibles, et Tom peut les changer.

| Point | Choix provisoire | Alternative |
|---|---|---|
| (P) Arrivée et points de passage | Segments verticaux `x y0 y1`, bornés par les limites de mort ; tracés du haut au bas de ces limites sauf demande de Hugo | Segment court donné par Hugo : on peut passer au-dessus sans que ça compte |
| (P) Point de passage dans une montée | Ligne verticale aussi | Ligne horizontale : un mot nouveau, format numéro 2 |
| (P) Zone mortelle des piques | Tout le rectangle écrit ; bord à bord ne tue pas | Zone plus petite que le dessin |
| (P) Épaisseur d'un bloc non cotée sur le schéma | 16 px, comme dans les arènes | La valeur que Hugo donne |
| (P) Temps du créateur (point ouvert de la spec 007) | Vient d'un replay rangé dans le dépôt ; vaut pour une `SIM_VERSION` et une empreinte ; table dans `sb_replay` | Temps écrit à la main dans la table |
| (H) Parcours de test après les 3 parcours | Il reste dans le binaire, absent du choix du joueur | Le retirer et refaire les replays figés des tâches 10 à 12 |
| (H) Coordonnées | Entre −100 000 et 100 000 px | Plus large : marge plus faible sous la limite d'un `i32` |
| (H) Nombres | 1 000 blocs, 1 000 zones de piques, 5 points de passage, 4 096 lignes, 200 octets par ligne | À resserrer après mesure du coût d'un pas |
| (H) En-tête | `id` de 1 à 255, nom de 1 à 40 caractères | Autres bornes, sans effet sur le jeu |
| (H) Blocs et piques dans le cadre | Un bloc ou une zone de piques qui dépasse du cadre de la caméra est refusé | Les laisser dépasser |
| (H) Ordre des blocs | Triés par l'analyseur : l'ordre des lignes est sans effet sur l'empreinte | Ordre du fichier gardé dans l'empreinte, par prudence |
| (H) Parcours de test | `id 255`, seul parcours de la liste au début, jamais proposé au joueur | Attendre les parcours de Hugo |

Une question pour Hugo : la durée visée (20, 30, 45 s) est-elle celle de la route sûre ou de la rapide ? Depuis le 27 décembre, prise en (P) sans l'attendre : la route sûre (section du 27 décembre sur les parcours provisoires). Les deux questions sur les médailles sont prises en (P) par le producteur (section de l'ADR 0023). Tranché par le producteur à la place de Tom : le script de build dans `sb_sim`, oui ; `SIM_VERSION` qui monte à chaque retouche d'un parcours, gardé au prototype, à revoir avant les 8 parcours de la sortie ; une exception depuis, pour les parcours provisoires (section du 27 décembre).

Repères calculés à la main pour Hugo, à vérifier en jeu (tableau de l'ADR) : saut en courant de 414 px tenu et 387 px tapé, saut à 864 px/s de 619 à 662 px, dash-saut de 845 à 888 px, double saut au sommet de 621 à 648 px, saut mural de 172 px de haut.

## 25 décembre 2026 : langue lue chez Steam (spec 008, critère 39), choix provisoire (P)

Écart avec la réponse 66 de Hugo (langue détectée via Steam), qu'il peut corriger à son retour.

| Point | Choix provisoire | Alternative |
|---|---|---|
| (P) Moment de la détection | La langue de Steam n'est lue qu'une fois Steam ouvert pour une partie (ADR 0012, complément du 25 décembre 2026) : `steam_language()` rend "" tant que Steam n'a pas été ouvert pour une partie ; le menu choisit alors la langue (spec 008, tâche 17). Condition de retour : notre propre identifiant d'application | Ouvrir Steam dès le lancement, au prix du statut « en jeu sur Spacewar » visible par les amis, même en partie locale |

## 25 décembre 2026 : ADR 0023, Parkour chrono, choix provisoires

ADR 0023 (spec 007, tâche 7), accepté par le producteur à la place de Tom le 25/12/2026. Rien n'est codé à cette date. « P producteur » : question pour Hugo, réponse prise par le producteur en son absence.

| Point | Choix provisoire | Alternative |
|---|---|---|
| (P producteur) Direction tenue pendant la mort | Repart seul après 0,3 s, chrono compris (les réponses 37 et 38 ne le disent pas mot pour mot) | Relâcher puis appuyer de nouveau (un champ de plus dans `ParkourSolo`, rien dans les replays) |
| (P producteur) Coin de pique frôlé en cours de pas | Ne tue pas, seule la fin de pas compte ; peut se voir sur un écran rapide | Tout le trajet dessiné tue (environ 25 lignes, montée de `SIM_VERSION`) |
| (P producteur, ADR 0022) Réglage des médailles | Seul le temps du créateur se règle à la main | Chaque médaille, ou les pourcentages |
| (P producteur, ADR 0022) Après un réglage du parcours | Aucune médaille tant que le créateur n'a pas recouru | Anciennes médailles gardées, marquées |
| (P) Premier mouvement après une relance | Première entrée qui déplace le stickman | Première touche, même sans effet |
| (P) Boutons tenus au « Go » | Tout bouton tenu compte comme appuyé au premier pas | Seulement la direction et le saut |
| (P) Regard au départ | À droite | Vers le premier point de passage, ou écrit dans le fichier (format 2) |
| (P) Points de passage | Comptés dans l'ordre ; un point manqué n'affiche plus d'écart ensuite | Chaque point compte seul |
| (P) Arrivée et sortie des limites au même pas | Mort, par les quatre côtés | Réussi |
| (P) Pendant les 18 pas ; au bout des 5 minutes | Le stickman reste où il est mort ; relance comme après une mort | Retour immédiat au départ |
| (H) État du jeu | 256 octets au plus | À resserrer après mesure |
| (H) Zones de piques | 4 px au moins en largeur et en hauteur | À resserrer après mesure |
| (H) Blocs près de l'arrivée | Aucun bord gauche ou droit à moins de 31 px | À resserrer après mesure |

À confirmer par Hugo à son retour, début janvier 2027 : les lignes (P). Le coin de pique d'abord : après la tâche 11, le changer monte `SIM_VERSION` et refait les replays figés ; dès qu'il existe des records (tâche 17), il les efface aussi.

## 25 décembre 2026 : spec 013 et ADR 0021 complétés (éliminé encore connecté), en autonomie

Docs seulement : rien n'est codé, rien n'a été lancé par l'architecte (statut de la spec et de l'ADR plus bas). Les règles ajoutées viennent d'une lecture de GGRS 0.13.0 et de l'essai de la tâche 1 ; les tâches 1b et 1c les essaient avant le code.

Une seconde passe, le même jour, a corrigé le texte après relecture et trié les questions. Les deux PDF de Hugo ont été lus : fiches p. 6 et 7, GDD p. 3, 4, 20 et 26.

**Statut.** Spec 013 validée et ADR 0021 accepté par le producteur à la place de Tom (25/12/2026), à relire par Hugo à son retour. Tom a délégué cette validation et confirmé la délégation le même jour (relayé par le producteur) ; il n'a pas relu lui-même. Règles « à prouver » : tâches 1b et 1c d'abord.

**Pris par le producteur (P), à confirmer par Hugo à son retour** (spec 013, même titre ; 25/12/2026). Hugo est absent jusqu'au début de janvier 2027. Chaque choix tient dans une fonction ou une constante à part (tâches 9, 11, 16).

| n° | Sujet | Choix (P) | Alternative |
| --- | --- | --- | --- |
| 2 | « Moins de 2 humains » : qui compte | Les joueurs connectés, éliminés compris | Seulement ceux encore en jeu : la manche s'arrête dès qu'il reste un seul humain en jeu |
| 3 | Le dernier humain était déjà éliminé | Il gagne quand même (réponse n° 26 à la lettre), si le dernier départ est un `Leave` (n° 10) | Il garde sa place d'éliminé |
| 4 | Ordre de sortie des autres | Ceux encore en jeu (bot, ou joueur qui vient de partir) d'abord, le dernier parti devant ; puis les éliminés, le dernier éliminé devant | Le seul ordre des éliminations |
| 8 | Un seul lien coupé : qui sort | Entre deux joueurs en jeu, le plus grand emplacement. Entre un joueur en jeu et un éliminé, l'éliminé cède | Une règle tirée du jeu (le moins bien placé), au risque que les deux sortent ; ou la seule règle des emplacements, où un joueur en jeu peut devenir un bot à cause d'un spectateur |
| 10 | Le dernier départ (écart avec la réponse n° 26 de Hugo) | Quand on passe de 2 humains à 1, seul ce dernier départ établi compte. Par `Leave` : le joueur restant gagne. Par silence, sans avoir quitté : « Connexion perdue », sans vainqueur ni classement. Raison : on ne peut pas savoir lequel des deux est en panne | La victoire au joueur restant dans les deux cas |
| 13 | Le dernier autre humain est un éliminé qui perd le spectacle sans l'avoir voulu | La manche s'arrête et le joueur restant gagne | La manche va à son terme contre les bots |

Effet du n° 13 sur les deux spectateurs du n° 12 : un bot, un joueur en jeu, deux éliminés qui regardent, et le lien entre les deux éliminés tombe. Les deux sortent, le joueur en jeu reste seul humain, sa manche s'arrête et il gagne, pour un lien qui ne le concernait pas. Seule l'option (b) du n° 12 l'évite.

Ce que coûte l'écart du n° 10 : si le dernier adversaire plante vraiment, le joueur restant n'a pas de victoire. Une manche qui finit pendant ce silence est retenue, puis jetée (spec 013, critère 16 ter).

**Pris en provisoire, à corriger par Hugo** (spec 013, même titre ; détails à régler en jouant).

| n° | Sujet | Choix (P) | Alternative |
| --- | --- | --- | --- |
| 5 | Niveau du bot | Il revient sur la plateforme et donne des coups normaux ; il ne charge pas et ne pare pas | Un bot qui pare et charge : des points donnés à un absent |
| 6 | Marque et texte du remplacement | Marque « BOT » près du nom ; « J3 est parti, un bot le remplace » | Un autre texte, ou une autre marque |
| 11 | Texte de l'éliminé qui perd le spectacle | Le même que pour le joueur exclu (tâche 17) | Un texte à part, qui dit que la partie continue sans lui |

**Questions ouvertes pour Hugo, aucune réponse prise** (spec 013, « Change les règles ou le ressenti »). Aucune ne bloque une tâche.

| n° | Question | Ce que fait le code en attendant |
| --- | --- | --- |
| 1 | Combien de temps attend-on un joueur muet avant de le remplacer pour de bon : 3 s (gel de 3 à 4,5 s pour tous, puis remplacement définitif) ou 10 s. Hugo a dit « tout de suite » (n° 22) | 3 s, valeur de travail, une constante |
| 7 | Retour du joueur : la fiche p. 7 (bot jusqu'à la fin du jeu) ou le GDD p. 3 (pause jusqu'à son retour) ; et au jeu suivant | La spec est écrite sans retour : écart avec le GDD |
| 12 | Deux éliminés dont le lien mutuel tombe : les deux perdent le spectacle, ou seul le plus grand emplacement (seuil de plus, abandon à 115) | Les deux sortent : c'est ce que donnent les règles sans rien ajouter |
| 14 | L'éliminé qui a perdu le spectacle, aux manches suivantes : un bot à sa place, ou il reprend sa place | Rien : l'enchaînement des manches est au jalon 6 |

La question 9 est retirée : la fiche p. 7 (« jusqu'à la fin du jeu ») et le GDD p. 20 (3 manches) y répondent.

**Tranché par le producteur à la place de Tom (25/12/2026)** (spec 013, n° 1, 4 et 10), avec l'alternative écartée :

| n° | Tranché | Alternative écartée |
| --- | --- | --- |
| 1 | Le mécanisme réseau en bloc : oui (messages de GGRS fabriqués, canal de groupe, `bot_input` et `is_active` au contrat `MiniGame`) | Une copie corrigée de GGRS : dépendance à maintenir, essais à refaire |
| 4 | Partition en deux moitiés : oui dans le prototype, à revoir avant tout classement en ligne | Exiger une majorité : une coupure à 4 contre 4 arrête tout le monde |
| 10 | Un éliminé qui regarde tient 1,67 s, un joueur en jeu 3 s : oui | Renvoyer nous-mêmes nos entrées au-delà des 128 de GGRS : une tâche d'essai et une tâche de code |

Le reste est sous « Pris, réversible » dans la spec, et repris ci-dessous.

**Choix techniques (P), pris et réversibles**

| Sujet | Choix (P) | Alternative |
| --- | --- | --- |
| Statut de l'éliminé abandonné | Il entre dans `G` comme un joueur muet ; personne n'attend plus son rapport ; il reçoit `Excluded` | Abandon local : deux listes de survivants, éliminé à moitié servi |
| Éliminé servi par une partie des machines (A) | Garde de file : sa machine finit avec une erreur nommée si un message porterait l'écart au-delà de 112 images (panique de GGRS à 127) | Laisser le pont attraper la panique : erreur sans nom |
| Lien coupé avec un éliminé (B) | Celui qui doit céder attend avant d'accuser : 30 images entre joueurs en jeu, 60 pour un éliminé face à un joueur en jeu. Deux éliminés s'abandonnent l'un l'autre à 100, avant cet arbitrage | Tous accusent au même moment : accusations croisées, les deux sortent |
| Départ juste après l'élimination (C) | Un rapport ne porte que des entrées réellement reçues, gardées à part de ce que GGRS a reçu | Rapports tirés de GGRS, comme dans l'essai : arrêt à tort |
| Rafale de pertes à sens unique (D) | Accusé répété tous les 4 passages de l'enveloppe sans accusé parti (tranché le 25 décembre au soir, après la tâche 1b ; remplace « toutes les 8 images ») | Abandon dès 16 images sans accusé : spectacle coupé à la moindre gigue |
| Retard d'un éliminé, pour le rattrapage | Plus petite dernière image reçue d'une vraie machine en jeu, moins l'image courante. S'il n'en reste aucune : la plus grande image vue chez un autre survivant | Aucun rattrapage dans le second cas : les éliminés ne finissent pas au même moment |
| Abandon et fin de manche | Départ établi : un joueur ne sort du compte des humains qu'à son `Leave`, ou après un silence complet de 3 s. L'abandon à 100 ne finit donc aucune manche | Accusés fabriqués sans `G` jusqu'au délai de silence : un état de plus, rapport attendu 1,3 s de plus |
| Avant la tâche 11 | Moins de 2 humains : arrêt nommé, sans vainqueur ni classement. Il reste utile : les tâches 7b à 10 sont fusionnées avant la 11, qui le remplace | Rien : la session continue seule |
| Sens unique entre un éliminé et un joueur en jeu, jeu figé par un autre départ | Accepté : l'éliminé qui n'entend plus le joueur en jeu l'accuse à 3 s + 1 s, et le joueur en jeu sort | Le second détecteur de la ligne suivante |
| Coupure à sens unique | Celui qu'on n'entend plus sort, même au plus petit emplacement | Un second détecteur, pour que le plus grand emplacement cède toujours |
| Lien coupé avant toute confirmation de l'élimination | Accepté : le joueur en jeu peut devenir un bot, l'éliminé reste | Un tiers refuse l'accusation : `G` ne grandit plus par simple union |
| Garde de file sans abandon | Deux pauses de 70 pas rapprochées dépassent 112 : même fin nommée | Aucune : sans la garde, GGRS panique |
| Filtre de `QualityReply` | Sorti de la spec 013, vers la spec 014 (décision du producteur) | Le garder dans la tâche 8 : la panique attendrait le bot |
| Décodeur borné | Tâche 3a, à part, avant la tranche verticale 3b | Dans 3b : plus d'une demi-journée |
| `is_active` de Last Stand | `over_at == 0 && eliminated_at == 0` : faux pour tous dès la fin de la manche. La session distingue « éliminé confirmé » et « manche finie » par `ranking()` ; le classement sorti est acquis. Accepté : un vainqueur figé plus de 1,67 s avant d'avoir confirmé la fin finit exclu | `is_active` vrai après la fin pour ceux encore en jeu : un vainqueur parti fige 3 s une scène finie |
| Résultat retenu à la fin d'une manche | Jusqu'à l'accusé d'un autre humain sur nos entrées du pas de fin | Jusqu'à un simple message reçu : deux vainqueurs quand un seul sens est coupé |
| Deux départs établis au même passage, dont un silence | Le silence compte : « Connexion perdue » | Le `Leave` compte : une victoire donnée dans le doute |
| Enveloppes de jeu (tâche 2) | `Game` (`sb_replay`) et `Logged` (tests de `sb_net`) transmettent `bot_input` et `is_active` | Aucune : sinon elles prennent les valeurs par défaut sans erreur |
| Découpage | Tâches 1b, 1c (essai seulement), 3a, 7b et 10b ajoutées ; 3b dépend de 3a ; 4 et 5 dépendent de 3b ; 9 et 10 dépendent de 7b ; 9 dépend de 10 ; 11 dépend de 10 | Tout coder dans les tâches 3b, 7 et 10 : plus d'une demi-journée |
| Groupe commencé à 2 (n° 7) | Il garde l'arrêt actuel, sans bot | Bot aussi à 2 : la règle n° 26 arrête la manche aussitôt |
| Éliminé figé quand un autre joueur part (n° 8) | Les autres attendent son rapport, 3 s au plus | Décider sans lui, au risque de lui couper le spectacle |
| Replay d'une partie avec bot (n° 5) | Il ne dit pas qui était un bot : format 1 gardé | Un champ de plus, format 2 |
| Deux versions dont le bot diffère (n° 6) | Même build pour tous, puis version exigée par le lobby (jalon 6) | Une poignée de main de version dans `sb_net` |
| Machine à qui il manque une entrée (n° 22) | Elle s'arrête seule ; les autres continuent | Arrêt pour tous |
| Envoi d'`Excluded` (n° 23) | 3 envois, puis un toutes les 30 images au plus (H) ; reçu en tâche 7b | Aucun message : le joueur exclu attend sans savoir |

**Relu dans le code, sans rien lancer**

- GGRS 0.13.0 : 128 entrées sans accusé avant déconnexion (`PENDING_OUTPUT_SIZE`), 128 entrées en file avant un `assert!` (`INPUT_QUEUE_LENGTH`), 16 images de référence au décodage (`2 * max_prediction`).
- `QualityReply` avec un `pong` nul ou vieux de plus de 19,9 heures : d'après le code, `ping * fps` déborde un `i32` chez celui qui la reçoit, et le dépôt compile avec `overflow-checks = true`. Cette lecture n'a rien exécuté. Depuis, `dir-reseau` a montré la panique en duel, en debug et en release (`protocol.rs:303`), et confirmé la borne de 19,9 h en debug (71 582 790 ms) : c'est leur mesure. Le filtre est sorti de la spec 013, vers la spec 014.
- GGRS 0.13.0, `p2p_session.rs` : `set_last_confirmed_frame` passe avant `advance_frame`. L'image `c` relue après l'appel peut donc valoir 1 de plus que celle dont GGRS s'est servi.
- Essai de la tâche 1 : les deux pauses de 70 pas sont à 70 passages d'écart (`a_late_spectator_catches_up`). Rapprochées à 10, le retard passerait 127 : à essayer en tâche 1b.
- CI : l'essai `injection_experiment.rs` tourne en debug et en release, sous Windows et Linux ; aucun cas n'est `#[ignore]` ; en debug, à 8 joueurs, un cas sur trois des séries longues.

**Textes dépassés corrigés** : « Rien n'est codé » (la tâche 1 est fusionnée, PR 140 dans la PR 143) et « la CI n'a pas encore tourné » (verte sur la PR 143 et sur `main`).

## 25 décembre 2026 : lecture des fichiers de parcours (spec 007, tâche 9, PR 157), choix provisoires (P)

Techniques, pris là où l'ADR 0022 se tait, sans effet pour le joueur. Reportés de la description de la PR.

| Point | Choix provisoire | Alternative |
|---|---|---|
| (P) Départ mal placé (refus 19 à 23) | L'erreur donne la ligne de `start` | Celle du bloc, des piques ou du segment touché |
| (P) Plusieurs erreurs sur une même ligne | Le refus au plus petit numéro gagne | Les lister toutes |
| (P) Deux zones de piques au même rectangle | Départagées par leur côté | Les refuser |
| (P) Zéros en tête (`course 01`, `id 007`) | Acceptés | Les refuser |

## 25 décembre 2026 : contrat de jeu pour le bot (spec 013, tâche 2), choix provisoires (P)

Technique, sans effet pour le joueur. Les enveloppes `Game` et `Logged` sont déjà dans la section « spec 013 et ADR 0021 ».

| Point | Choix provisoire | Alternative |
|---|---|---|
| (P) Autres enveloppes de test | `CountedSandbox` et `ScoredSandbox` (tests de `sb_net`) gardent les valeurs par défaut, égales à celles du bac à sable | Transmettre aussi |

## 25 décembre 2026 : langue des menus (spec 008, tâche 17), choix provisoires (P)

Critère 39. Textes anglais et espagnols dans `godot/menus/text/`, tous marqués PROVISOIRE (validation de Hugo et relecture humaine). Vu sur captures, pas joué. Deux lignes sont déjà remplacées par la détection de la langue (section « langue au premier lancement » plus bas).

| Point | Choix provisoire | Alternative |
|---|---|---|
| (P) Valider le drapeau | Passe à la langue suivante : français, anglais, espagnol, puis retour | Une petite liste des trois langues |
| (P) Sans choix du joueur | **Remplacé le 25 décembre** par `feat/008-langue-detectee`. Avant : français tant que la détection par Steam n'était pas branchée, la fonction `MenuText.language_for` étant prête (langue connue gardée, autre langue : anglais) | L'anglais dans un build sans Steam, le (P) de la spec |
| (P) Drapeau de l'anglais | Royaume-Uni | États-Unis |
| (P) HUD et messages du pont | Restent en français pour l'instant | Les traduire dans le lot qui touche au pont |
| (P) Couleurs des drapeaux | Vraies couleurs, rouge et jaune compris (drapeau espagnol) : un drapeau n'est ni un danger ni un objectif, et il n'est que sur le menu principal. Espagne sans les armoiries | Drapeaux aux couleurs atténuées, ou le code de la langue (FR, EN, ES) |
| (P) Atteindre le drapeau | Droite depuis une entrée ; gauche ou bas ramène à l'entrée quittée ; haut et droite ne bougent pas. La liste des cinq entrées boucle sans lui ; Tab l'atteint, après OPTIONS | Haut depuis la première entrée, ce qui casserait la boucle |
| (P) Aspect du drapeau | 96 × 64 au repos, sans atténuation (le jaune espagnol atténué tirait sur l'orange du danger) ; 120 × 80 quand il est sélectionné, avec le nom de la langue à gauche et, à gauche du nom, la barre épaisse des boutons (pas de contour blanc : il veut dire « c'est toi ») | Nom toujours affiché |
| (P) RÉINITIALISER et la langue | Les boutons de réinitialisation des options et des touches ne changent pas la langue | RÉINITIALISER revient au français |
| (P) Message à l'écran au changement | Seuls OPTIONS et TOUCHES effacent leur ligne de message | La réécrire dans la nouvelle langue |
| (H) Carte de fin de partie | Remontée de 10 px : elle dépassait d'1 px en bas de la fenêtre, dans les trois langues. La carte a depuis changé de place (section « détails des menus ») | Réduire sa hauteur |
| (P) Annonceur sans choix enregistré | **Remplacé le 25 décembre** par `feat/008-langue-detectee` : l'annonceur suit la langue du jeu, donc la langue détectée. Avant : il parlait français, même sur un PC réglé dans une autre langue | Suivre la langue du système tant que la détection par Steam n'est pas branchée |

## 25 décembre 2026 : décodeur borné des messages d'entrées (spec 013, tâche 3a), choix provisoires (P)

Technique, sans effet pour le joueur : le jeu n'appelle pas encore ce décodeur, la tâche 3b le fera.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Ordre des gardes (accordé par le producteur) | La tâche 3b applique dès le départ la garde de file (prévue en 10b) et l'effacement des annonces de déconnexion (prévu en 8), avec un test par famille vu échouer d'abord. Lignes de la spec mises à jour dans un autre lot (`docs/specs-008-012-013`) | Garder l'ordre de la spec, et rester exposé jusqu'aux tâches 8 et 10b |
| Lecture d'un message | Deux temps, `parse` puis `decode`, car la référence dépend de l'image de départ | Une seule fonction, avec un rappel qui fournit la référence |
| Taille d'un varint | 2 octets au plus | 10 octets, comme GGRS, avec des additions vérifiées |
| 129 images | Refusées : GGRS n'en envoie 129 qu'au moment de déclarer le pair déconnecté | Borne à 129 |
| États de connexion | 8 au plus, sans exiger le nombre de joueurs de la partie | Passer ce nombre à `parse` |

## 25 décembre 2026 : Parkour, essai et boucle solo (spec 007, tâche 10), choix provisoires (P)

Simulation seulement, rien à jouer encore. La direction tenue pendant la mort et le coin de pique frôlé sont dans la section « ADR 0023 » : déjà codés ainsi, à confirmer par Hugo.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Recommencer au pas même du « Go » | Accepté : le premier pas est joué puis on relance | L'ignorer aussi à ce pas |
| Essai relancé qui se termine dès son premier pas | Il suit la règle normale (relance ou arrivée) | Un pas de plus sur un essai déjà fini |
| Saut gardé appuyé depuis la mort | Au redépart, le stickman court mais ne saute pas : il faut relâcher et rappuyer. Au « Go », la même touche tenue fait sauter | La compter comme appuyée aux deux moments |
| Exports (technique) | Nommés `PARKOUR_COUNTDOWN_STEPS` et `PARKOUR_RESTART_STEPS` | Les noms nus de l'ADR |

## 25 décembre 2026 : mise à jour des specs 008, 012 et 013, choix provisoires (P)

| Point | Choix provisoire | Alternative |
|---|---|---|
| Garde de file à 112 hors des parties à bot | Elle vaut aussi là, contre un paquet truqué. Lu dans GGRS, pas exécuté | La garder aux seules parties à bot, et un tel paquet ferait encore paniquer le jeu ailleurs |
| Ordre des tâches | La tâche 3b attend la 1b, qui essaie cette garde (la 1b a été intégrée le même jour) | La coder sans attendre l'essai |
| Son du plongeant | Voir la section « son du plongeant » plus bas : Hugo doit l'écouter | Voir la même section |
| Langue au premier lancement (tranché par le producteur) | Voir la section « langue au premier lancement » plus bas | Français au premier lancement |

## 25 décembre 2026 : détails des menus (spec 008, critères 9, 14 à 21 et 29 à 31), choix provisoires (P)

Vu sur captures, pas joué.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Voile par-dessus une partie | Toute la fenêtre ; le contenu reste en 16:9 | Bandes pleines autour d'une zone voilée |
| TOUCHES | Voile plein : la partie ne se voit plus sur cette page | Voile à 93 % comme les autres pages |
| OPTIONS, SON, IMAGE | Voile à 93 % | Voile à 78 %, ou plein |
| Menu Échap, quitter la partie | Voile à 78 %, inchangé | Voile à 93 % |
| Place de la carte de fin | En haut à gauche de la fenêtre, sous le compteur px/s, comme le HUD (en 21:9, hors de la zone 16:9) | Au bord gauche de la zone 16:9 ; ou en bas à 60 px (cache les stickmen) |
| Forme de la carte de fin | Deux lignes, texte 32 et bouton 34, largeur ajustée | Une ligne fine au centre (trop serrée avec la bannière) |
| Message de capture | Seule la touche de l'appareil est affichée ; à la manette, « Bouton d'origine » pour PAUSE | « Touche d'origine » pour les deux |
| Valeur grisée | Gris atténué même sélectionnée, sans flèches | Blanc quand la ligne est sélectionnée |

## 25 décembre 2026 : touche et parade visibles au Last Stand (spec 006, critères 15 à 17), choix provisoires (P)

Affichage seulement. Vu sur captures, pas joué.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Flash du joueur touché | Un pas, comme au Sabre (en ligne, 3 pas depuis `feat/006-flash-en-ligne`, section plus bas) ; aucun flash pour l'attaquant renvoyé par une parade | Flash aussi sur l'attaquant renvoyé |
| Flash d'un éliminé | Rien de plus, il n'est plus dessiné | Éclats blancs au premier pas |
| Durée de la garde après une parade réussie | 8 pas, aussi en mouvement | Plus longue en mouvement |
| Apparition et disparition de la garde | D'un coup | Installation en 3 pas |
| Quand la garde se voit | Seulement si rien d'autre n'a commencé depuis la parade | Pendant tout état neutre dans les 8 pas |
| Sens des bras en mouvement | Vers le regard, même si le corps suit la vitesse (glissade, saut mural) | Dans le sens du corps |
| Course et saut | Mains hautes, jambes et buste du mouvement | Garde basse comme en chute |
| Double saut et glissade | Même garde, un peu chargée près de la tête | Rien dans ces deux cas |
| Chute | Garde basse, mains au menton | Garde haute (se confond avec la chute) |
| Mur | Bras proche en garde côté mur, l'autre main tient le mur | Rien au mur |
| Rebord | Avant-bras sous le sommet de la tête ; même pose pendant la fenêtre de parade | Pose différente après la parade |

## 25 décembre 2026 : fausses mesures réseau d'un pair (spec 014, tâche 1), choix provisoires (P)

| Point | Choix provisoire | Alternative |
|---|---|---|
| Test du joueur honnête sur une machine figée | Rejoué 3 fois au plus si l'aller-retour dépasse 300 ms, puis échec nommé | Échouer dès la première fois, au risque de tests instables |
| Gel par une fausse avance | Compté sur 3 s, puis 600 pas de plus | Compter sur toute la partie, mais les à-coups de la machine s'y ajoutent |
| Lecture de l'heure | Une fois par réception | Une lecture par message |
| Message corrigé que `bincode` ne relirait pas (cas cru impossible) | Jeté et compté | Le laisser passer |
| Règle 3 complétée : `ChecksumReport` | Gardé seulement si son image est entre `S - 512` et `S + 128`, `S` étant la première image de notre dernier message d'entrées envoyé à ce pair | Ne jeter que les images négatives : un tricheur peut alors faire grossir la table de GGRS sans fin et figer la partie (lu et calculé, non exécuté) |
| Choix de `S` | Le dernier message envoyé, pas le plus grand vu | Garder le maximum : même valeur tant que GGRS ne recule pas |
| Essai honnête sans aucune mesure ramenée | Accepté même si le ping a dépassé 300 ms | Le rejouer aussi : tests plus longs |

## 25 décembre 2026 : langue au premier lancement (spec 008, tâche 17), choix provisoires (P)

Critère 39. Remplace « français tant que la détection n'est pas branchée » (section « langue des menus »). Le moment où la langue de Steam est lue reste celui de la section « langue lue chez Steam » : Steam n'est pas ouvert pour cela.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Langue au premier lancement | Choix du joueur, sinon langue de Steam notée lors d'une partie précédente, sinon langue du système ; autre langue : anglais (tranché par le producteur) | Toujours le français au premier lancement |
| Langue de Steam | Notée au retour d'une partie et à la fermeture, sert au lancement suivant ; la langue ne change jamais en cours de session | L'appliquer tout de suite |
| Langue du système inconnue (vide) | Français | Anglais |
| Tests et outils | Toujours en français, quel que soit le PC | Détecter aussi, et forcer le français dans chaque outil |
| Fichier de réglages | Seule la ligne de la langue de Steam est changée ; créé avec cette seule ligne s'il n'existe pas ; les commentaires ajoutés à la main sont perdus | Un fichier à part |
| Fichier de réglages abîmé | Jamais modifié, donc la langue de Steam n'est pas notée | L'écrire en perdant la partie abîmée |
| Outils de capture | Isolés des réglages du joueur, dans `reglages.gd` | Chaque outil s'isole lui-même |

## 25 décembre 2026 : questions du soir pour Hugo (specs 006, 007 et 013), choix provisoires (P)

Docs seulement. L'accusé répété de l'éliminé (tous les 4 passages) est dans la section suivante.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Arrivée courte (spec 007, tâche 13), pas encore codé | Un parcours dont l'arrivée courte n'est pas fermée aux deux bouts ne se charge pas, avant tout record | Compter tout le trajet du pas |
| Manche de Last Stand sans fin (spec 006, question 11) | Rien n'est changé, question à Hugo. Recommandé : la plateforme recommence à rétrécir en mort subite | Trois réponses sont proposées dans la spec 006, question 11 |

## 25 décembre 2026 : essai de la garde et de l'accusé répété (spec 013, tâche 1b), choix provisoires (P)

Dans l'essai `injection_experiment.rs` seulement, aucun code de production. La règle D (accusé répété) n'est prouvée que sans perte.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Écart de la garde de file | Calculé sur ce que GGRS saura décoder | La dernière image écrite dans le message : sans décodeur, mais la garde coupe un peu plus tôt (deux pauses jusqu'à 28 passages d'écart au lieu de 26) |
| Où les règles A et D sont actives | Seulement dans les nouveaux scénarios de l'essai | Partout, en changeant les deux témoins `NoCatchUp` et `PlainGgrs` |
| Cas joués à 8 joueurs en debug | Un cas sur trois des coupures et un sur deux de « ne sert plus » ; tout en release | Tout en debug aussi, plus long |
| Accusé répété de l'éliminé (tranché par le producteur) | Tous les 4 passages de l'enveloppe ; seuils 100 (abandon) et 112 (garde) inchangés. Mesure **simulée** (3 et 5 joueurs, coupure de 60 tours, 5 tours de retard, 3 de gigue, 20 % de pertes, 600 parties par cas) : 0 abandon à tort sur 600, au plus 97 entrées sans accusé | Toutes les 8 : 8 abandons à tort sur 600 à 3 joueurs, 0 sur 600 à 5 |

À confirmer par Hugo, et à remesurer sur deux PC avant de figer les seuils.

## 25 décembre 2026 : son du plongeant (spec 012, critère 6, PR 161), choix provisoires (P)

Pas écouté.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Son d'une attaque de Sabre en l'air | `plongeant` remplace `coup` | Les deux ensemble, ou `coup` seul |

## 25 décembre 2026 : horloge reculée pendant une partie en ligne (spec 014, tâche 2), choix provisoires (P)

Réseau. Sans la règle, une horloge du PC remise avant la création de la partie fait paniquer GGRS.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Avance d'un pair (`frames_behind`) pendant la garde | Absente aussi, comme le ping | Garder la dernière valeur |
| Compteurs | Ils gardent leur dernier ping et leur ping le plus haut | Les remettre à vide |
| Test du joueur honnête | Rejoué si une mesure est ramenée avant le premier ping | Un seuil d'une seconde |

Mesure du trou fermé par la tâche 1 (simulée, duel en mémoire, release, une seule passe) : sans la règle de la tâche 1, à 5 000 faux rapports par seconde, la partie s'effondre à 1 pas par seconde après 27 s ; à 20 000 par seconde, après 7 s ; à 1 000 par seconde, elle reste jouable pendant les 55 s mesurées. Avec la règle, l'appel reste à 0,3 ms au plus en médiane.

## 25 décembre 2026 : réglages avec deux fenêtres du jeu (spec 008, tâches 18 et 22 à 29), choix provisoires (P)

Deux fenêtres sur un même PC ne s'écrasent plus leurs réglages. Prouvé par des tests, pas essayé avec deux vraies fenêtres.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Écriture des réglages | Chaque fenêtre n'écrit que ce qu'elle a changé ; même réglage des deux côtés : la dernière écriture gagne | Tout réécrire, comme avant |
| Touches | Un bloc pour le clavier, un pour la manette : si les deux fenêtres changent des touches du même appareil, celles de la dernière sont gardées | Fusion touche par touche, qui peut déplacer une touche sans le dire |
| Changement fait dans l'autre fenêtre | Vu au prochain lancement | Appliqué en direct |
| Fichier supprimé pendant la partie | Réécrit en entier au prochain changement | N'écrire que le changement |
| Fichier abîmé, quand le joueur change un réglage | Réécrit, avec les lignes encore lisibles | Tout réécrire depuis la mémoire |

Limite : deux écritures au même instant exact ne sont pas protégées. Laissé tel quel (mineur, déjà vrai avant) : un fichier d'une version plus récente du jeu est réécrit avec `version=1` ; une écriture ratée n'est pas retentée à la fermeture. L'ADR 0020 dit encore qu'un build plus ancien efface les lignes qu'il ne connaît pas : avec ce lot, le jeu les garde.

## 25 décembre 2026 : pose du joueur projeté au Last Stand (spec 006, critère 34), choix provisoires (P)

Affichage seulement. Vu sur captures, pas joué.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Bras du joueur projeté en arrière | Ouverts et détendus, un devant et un derrière, mains sous les épaules | L'ancienne pose, mains devant le visage (se confond avec une parade) |
| Projeté en avant, ou envoyé vers le bas | Inchangés, le défaut ne s'y voit pas | Les reprendre dans le même esprit |

## 25 décembre 2026 : flash d'une touche découverte en retard, en ligne (spec 006, critères 15 à 17), choix provisoires (P)

Last Stand et Sabre, affichage seulement. Prouvé par des tests à vraies corrections de rollback, pas joué.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Durée du flash en ligne | 3 pas à partir du moment où la touche est découverte ; un pas hors ligne et en relecture, inchangé | Un seul pas partout, à partir de la découverte |
| Unité | Des pas affichés | Temps réel |
| Touche qui devient un recul de parade, ou annulée | Le flash s'arrête | Il finit ses 3 pas |
| Recul de parade qui devient une vraie touche | Le joueur flashe | Rien, comme le son |
| Fin, départ, erreur ou coupure du réseau | Le flash s'arrête, personne ne reste figé en blanc | Le laisser |

Limite : deux vraies touches sur le même joueur à 8 pas ou moins ne font qu'un flash en ligne, comme pour le son. Une touche annulée puis rétablie par deux corrections peut refaire un flash, ou l'écourter.

## 25 décembre 2026 : Parkour, arrivée et temps (spec 007, tâche 11), choix provisoires (P)

Pris là où l'ADR 0023 se tait. `SIM_VERSION` passe à 10 : les replays enregistrés avant ce lot ne se relisent plus, et deux PC doivent avoir le même jeu. Le jeu ne permet pas encore de jouer un parcours.

| Point | Choix provisoire | Alternative |
|---|---|---|
| (P) Arrivée courte dépassée en diagonale par-dessus un bout, au milieu d'un pas. **Visible du joueur**, à confirmer par Hugo avant de dessiner un parcours à arrivée courte (écart possible avec sa réponse n° 30, « toute traversée compte ») | Pas comptée. Le contrôle des parcours (tâche 13, codé depuis) refuse une arrivée courte non fermée aux deux bouts, donc le cas ne doit pas arriver en jeu | Compter tout le trajet du pas ; fait après des records, ce changement les efface |
| (P) Temps d'arrivée | La formule telle quelle, même s'il est plus petit que le dernier temps de passage (possible seulement si un point de passage est posé après l'arrivée et franchi au même pas) | Prendre le plus grand des deux |
| (P) Essais figés des tests | Quatre essais à graine qui vont jusqu'à l'arrivée et un qui meurt sur les piques, joués par un pilote partagé avec `sb_net` | Un script fixe, plus court, qui couvre moins de mouvements |
| (P) Cartes d'exemple des tests de `sb_net` | `sim_version: 9` y reste (valeurs arbitraires) | Les passer à 10 |

## 25 décembre 2026 : bot de Last Stand (spec 013, tâches 12 et 13), choix provisoires (P)

Le bot existe dans la simulation, pas encore en partie. Question n° 15 pour Hugo : quel niveau pour ce bot.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Niveau. **Visible du joueur** | Il revient de 300 px du bord et de tout coup normal non chargé, hors mort subite ; plus loin, il peut tomber | Plus faible (un joueur parti devient une poussée facile), ou plus fort (il cherche le meilleur saut et prend plus de points pour un absent) |
| Plateforme qui rétrécit dans la seconde après un coup non chargé | Le bot tombe (mesuré aux cinq paliers) | Le rendre plus fort pour ce seul cas |
| Trop près du bord | 60 px : il se recentre tôt | Moins, il reste plus au bord |
| Rythme de ses coups | 30 pas entiers d'attente après la fin de sa dernière action, donc un coup toutes les 0,88 s face à un immobile ; aucun avant le pas 31 de la manche | Pas donnée |
| Course vers un bord | Seulement s'il lui reste 27 px avant la marge de 60 px | Pas donnée |
| Adversaire dans son dos | Il se retourne d'un pas ; trop près de la marge, il va d'abord vers le centre | Pas donnée |
| « Le plus proche » | En ligne droite, hauteur comprise ; un joueur qui tombe à côté peut l'attirer vers ce bord, sans l'en faire sortir | Pas donnée |
| Adversaire en glissade, plus bas que lui | Vu debout : le bot peut frapper au-dessus | Pas donnée |
| `PROTOCOL` | Monté à chaque réglage du bot, dès qu'il jouera en ligne | Rien, et deux versions différentes se désynchronisent |

## 25 décembre 2026 : version du duel et refus sans arène (spec 003, critères 58 et 59, tâches 17 et 18), choix provisoires (P)

Retour de jeu de Tom. Les textes ont été réécrits ensuite pour un joueur, au « tu » ; la spec 003 donne les textes en vigueur.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Deux versions différentes en duel | Refus des deux côtés, avec un texte qui dit de mettre le jeu à jour | Le texte du groupe |
| Ce qui est comparé | Les règles (`SIM_VERSION`) et le format (`PROTOCOL`) : deux versions aux mêmes règles jouent ensemble | Exiger exactement le même numéro de version |
| Toute partie en ligne lancée par argument et refusée | Aucune arène, un message qui reste | Seulement pour son propre identifiant ; les autres refus gardent le jeu local |
| `--duel` ou `--room` sans valeur ou avec une valeur inconnue | Même règle, pas d'arène | Garder le jeu local pour ces fautes de frappe |
| `--duel=steam` ou `--room=steam` seuls, pour afficher son identifiant | Gardent le jeu local | Pas d'arène non plus |
| `--duel` refusé | `--room` n'est pas essayé | Essayer `--room` |
| Groupe de 2 lancé par `--room` | Garde les textes du groupe | Les textes du duel dès qu'il y a 2 joueurs |
| Panique pendant la synchronisation | Même écran qu'un refus, avec son propre texte ; lancée par le menu, la carte « Retour au menu » reste | Garder l'écran de panique ; aucun retour, il faut fermer le jeu |
| Musique quand le refus arrive pendant la connexion | Celle du menu, même si la partie a été lancée sans menu (refus dès le lancement : silence) | Silence |
| Touches sur l'écran de refus | F1 à F8 ne font rien, F5 compris ; F11 (plein écran) marche | F2 et F4 ouvrent une partie locale |

## 25 décembre 2026 : jeu en `.exe` autonome (spec 015, ADR 0024), choix provisoires (P)

| Point | Choix provisoire | Alternative |
|---|---|---|
| Double-clic sur le jeu exporté | Les menus s'ouvrent, alors que Tom avait gardé le menu derrière `--menu` jusqu'à la fin du jalon 6 ; le lancement depuis Godot ne change pas | Le launcher passe `-- --menu` |
| Nom du jeu | Stickman Battle | SKILLSTICK, le nom de l'écran titre, que Hugo a noté provisoire (réponse 72) |
| Fichiers | Données dans le `.exe`, exporté depuis une copie du commit | Un `.pck` à côté, si un antivirus bloque le `.exe` |
| Bibliothèque Visual C++ | Intégrée à `sb_godot.dll` pour ce build | Livrer `vcruntime140.dll` |
| Réglages et replays | Partagés avec le jeu lancé depuis Godot | Un dossier propre au jeu exporté |
| Démarrage | Fond uni sans logo de Godot ; l'icône reste celle de Godot | Tom fournit une icône et une image |
| `version.txt` | Cinq clés ; on en ajoute, on n'en retire pas | `game_version` = le numéro donné à la publication par le launcher |
| Touches de développement (pris le 26/12, à confirmer par Tom) | F1 à F4 et F6 à F8 ne font rien dans le jeu exporté, sauf avec `-- --dev-keys` ; F5, qui enregistre le replay, reste actif | Tout garder ; ou couper aussi F5 |

## 25 décembre 2026 : replays de Flow (spec 007, tâche 12), choix provisoires (P)

| Point | Choix provisoire | Alternative |
|---|---|---|
| Essai sans arrivée, texte pour qui vérifie un record | La raison (« encore en cours », « mort sur des piques », « sorti des limites du parcours », « 5 minutes écoulées »), puis la longueur du replay | Pas donnée |
| Fichier de Flow illisible ou abîmé | L'outil de vérification écrit « Jeu : 3 » (le numéro de Flow), sans ligne d'arène. À part : `replay-check` n'affiche pas de classement pour Flow | Pas donnée |
| Limite de pas plus basse donnée par l'appelant | Reste valable sous les 18 000 | Pas donnée |

À trancher avant les records en ligne : la vérification accepte n'importe quelle graine, alors qu'un essai solo doit porter la graine 0. Sans effet sur le temps. L'ADR 0023 n'en dit rien.

## 25 décembre 2026 : écran « JOUER EN LIGNE » (spec 008, critère 47, tâche 39), choix provisoires (P)

| Point | Choix provisoire | Alternative |
|---|---|---|
| « SOLO » | Ouvre Flow dès que son écran existe, « À venir » d'ici là | Garder « À venir » jusqu'au vrai écran Solo |
| Sabre et Last Stand en local dans le jeu exporté | Restent proposés, « ENTRAÎNEMENT SABRE » et « ENTRAÎNEMENT LAST STAND » (le GDD dit : en ligne seulement) | Les retirer du jeu exporté |
| Bac à sable et « GROUPE UDP LOCAL » | Retirés du jeu exporté, gardés en développement | Tout garder |
| Jeux en ligne | Proposés par leur nom, aussi sur les écrans Steam qui suivent | Par mode : duel, groupe |

## 25 décembre 2026 : parade à 14 images, Sabre et Last Stand (specs 003, 005 et 006), choix provisoires (P)

Tom a décidé, après une partie par Steam et sans Hugo, les 14 images et la parade qui suit la direction ; le producteur a pris les autres choix. `SIM_VERSION` passe à 11 : les replays d'avant ne se relisent plus, et les joueurs doivent avoir une version aux mêmes règles.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Fenêtre de parade. **Visible du joueur** | 14 images (233 ms) au lieu de 7, hors de la borne du GDD (p. 6, 100 à 150 ms). La parade ratée reste à 18 images | 9 images, le maximum du GDD |
| Direction pendant la parade | Tenir gauche ou droite tourne déjà le joueur, et ce regard décide si le coup est paré. « Pas de parade de dos » ne change pas ; des tests garantissent qu'on pare en se tournant à l'image de l'impact | Si Tom dit que courir en parant le gêne : pendant la fenêtre, gauche et droite orientent sans faire courir |
| Exceptions | Les 8 images après un saut mural, et accroché au rebord à Last Stand : la direction ne tourne pas le joueur | Pas donnée |
| Sabre, parade puis dash-saut | La fenêtre pare de nouveau après le temps mort du dash, 6 images au plus (dash-saut lancé juste après la parade). Impossible avec 7 images | Un dash ferme la fenêtre |
| Last Stand en ligne | Un seul appui peut donner deux sons de parade, si la première parade, déjà entendue, est annulée par une correction du réseau et qu'un autre coup est paré plus de 8 images après. Rare, son seulement | Pas donnée |

Risque à juger en jouant : une parade trop forte. Celui qui la martèle est protégé 44 % du temps au lieu de 28 %.

## 25 décembre 2026 : arrivée fermée des parcours (spec 007, tâche 13, partie sans Hugo), choix provisoires (P)

Pour qui dessine un parcours. Rien à jouer.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Bouts d'une arrivée courte (qui ne va pas du haut au bas du parcours) | Chacun est au bord des limites du parcours, ou pris dans un seul bloc qui dépasse d'au moins 31 px de chaque côté de la ligne ; deux blocs jointifs ne suffisent pas (ADR 0022, refus 24) | Pas donnée |
| Points de passage près de l'arrivée | Aucun à moins de 31 px : du côté opposé au départ pour une ligne de haut en bas, des deux côtés pour une ligne courte (ADR 0023, point 12). Un point au même x que l'arrivée est accepté. La hauteur du point ne compte pas | Pas donnée |
| Blocs près de l'arrivée | Aucun bord gauche ou droit de bloc à moins de 31 px de l'arrivée, à sa hauteur : la plus petite unité de hauteur en commun suffit, bout à bout ne compte pas (ADR 0023, point 4) | Pas donnée |
| Ordre des messages d'erreur | Le refus 24 (arrivée) passe après ceux du départ (19 à 23) | Pas donnée |

## 26 décembre 2026 : nouvelles arènes (spec 016), choix provisoires (P)

Validés par le producteur à la place de Tom, à confirmer par Hugo à son retour. Les Corniches et Le Toit suspendu sont branchés dans les règles et les replays (`SIM_VERSION` 12 : les replays d'avant ne se relisent plus, deux PC doivent avoir le même jeu). En ligne, l'arène se choisit dans les menus : les deux écrans Steam (duel et groupe) ont une ligne ARÈNE. En local, depuis le 27 décembre : une ligne ARÈNE par entraînement sur l'écran SOLO, « Au hasard » compris (voir plus bas).

| N° | Choix provisoire | Alternative |
|---|---|---|
| 1 | Plusieurs arènes au Sabre, alors que la fiche n'en prévoit qu'une « pour le moment » | Garder la seule arène plate en classé |
| 2 | Étages à Last Stand, alors que la fiche la dit plate « pour l'instant » | Garder la seule plateforme plate |
| 3 | Les étages rétrécissent avec la plateforme et disparaissent avant la mort subite | Étages fixes |
| 4 | Accroche aux seuls bouts au-dessus du vide | Accroche à tous les bords |
| 7 | Arène choisie dans l'écran où l'on lance la partie (SOLO en local), la même pour tous en ligne ; « Au hasard » (tiré de la graine, à parts égales) en local seulement pour commencer, en ligne plus tard | Tirage obligatoire à chaque match, ou une arène par manche |
| 8 | Se suspendre sous les poutres du Sabre | Plafond de l'arène seulement |
| 9 | Un coup vers le haut ou vers le bas touche à travers un étage fin de Last Stand. **Pour Hugo** | Un étage arrête les coups |
| 10 | Quitter le toit compte comme quitter la plateforme pour départager deux joueurs éliminés au même pas, et se poser sur le toit recharge l'accroche au rebord | Seule la plateforme principale compte |
| 11 | (P) L'arène du dernier lancement en ligne accepté est proposée d'office au suivant, même après avoir fermé le jeu ; une pour le duel, une pour le groupe | Toujours repartir de l'arène plate |
| 12 | (P) Sur Le Toit suspendu, le classement de fin de manche s'affiche sous la plateforme ; sur l'arène plate, il reste au-dessus | Même place partout, par-dessus le toit |
| 13 | (P) La phrase d'information du bas passe sous le sol, sur toutes les arènes, et descend avec lui en 16:10. À la fin d'une manche sur Le Toit suspendu, si elle devait couvrir le classement (message long, ou menu ouvert), elle se met à sa gauche | La laisser sur le sol, ou en haut de l'écran |

**Critère 16 de la spec 016 baissé** (bot sur Le Toit suspendu). Tenu : seul, il reste 70 s sur 100 graines. Non tenu : il peut rester planté sous un joueur perché, ou immobile sur le toit si sa cible est dessous. À la charge de `dir-regles`, dans un lot après cette version. Sans effet pour le joueur : le bot n'est branché dans aucune partie.

## 27 décembre 2026 : décor des Corniches et du Toit suspendu (spec 016), choix provisoires (P)

Affichage seulement, aucune règle touchée. À confirmer par Tom et Hugo sur les captures.

| N° | Choix provisoire | Alternative |
|---|---|---|
| 14 | Tour du cadre des Corniches : le prune de l'arène, et des rochers à peine plus clairs. Un seul fond, comme sur l'image de Tom : le cadre blanc ressort seul | Le gris bleuté de l'interface, avec des rochers plus sombres (essayé, capture gardée) : deux fonds se voient en même temps |
| 15 | Grand toit du ring tout au fond du Toit suspendu, presque ton sur ton, sans bord horizontal pour ne pas passer pour un sol | Pas de grand toit : seulement les diagonales |
| 16 | Fond du Toit suspendu prune `#2A1E2C`, comme la maquette et l'image de Tom | Le vert sapin `#1C2A26` de la planche des fonds de Hugo |
| 17 | Traits de briques jusqu'au bord de la pierre ; un mur qui avance découvre la suite des briques | Petits groupes de joints enfermés dans une bande de 16 px (essayé : on aurait dit des lettres) |
| 18 | Gland blanc de la maquette ramené à un gris `#6E6A66`, moins clair que le joueur le plus sombre (le violet) ; c'est lui qui reste au dernier palier | Blanc cassé `#A9A59C` ; le vert en dernier |
| 19 | Au Toit, sur un écran plus large ou plus haut que 16:9, la trame va jusqu'aux bords de la fenêtre | Trame arrêtée au bord de la zone de jeu : on croit voir une limite d'arène |
| 20 | Une arène nouvelle sans décor prévu se joue sur le fond uni | Lui prêter le décor des Corniches ou du Toit |

## 27 décembre 2026 : annonces de chute et haut de l'écran (spec 016), choix provisoires (P)

Affichage seulement, aucune règle touchée. Le contour plein est accordé par le producteur et déjà écrit dans l'ADR 0005 (point 3). À confirmer par Tom et Hugo sur les captures.

| N° | Choix provisoire | Alternative |
|---|---|---|
| 21 | Contour de 4 px en 1080p, peint dans la bande, et remplissage pâle à 30 % gardé : il dit quelle partie part, le contour dit où elle s'arrête | Contour seul, l'intérieur reste blanc |
| 22 | Un étage qui part en entier (le toit à 50 s) n'a qu'un contour | Un contour par bande, avec un double trait au milieu |
| 23 | Le temps et « 8 joueurs en jeu » remontent sur les lignes du score et de la manche du Sabre (56 et 90 px au lieu de 72 et 108), **sur l'arène plate aussi**. Toujours pleins. **Pour Hugo** | Garder les anciennes hauteurs, plus près des joueurs ; ou les faire pâlir quand un joueur passe derrière (essayé, retiré : pour que le temps reste lisible, il ne pouvait pâlir que de 30 %) |
| 24 | Le texte « RELECTURE … » est en haut à droite, sur deux lignes et un peu plus petit (24 px), à côté du score ou du temps | En bas de l'écran, où passent déjà les phrases d'information |
| 25 | Relecture arrêtée sur un écart : une phrase courte à la même place ; les sommes de contrôle passent une fois en bas de l'écran | Tout le détail en permanence (il descendait sur le terrain) |

## 27 décembre 2026 : cadre du Toit suspendu (spec 016), choix provisoires (P)

Avant, un double saut depuis le toit sortait de l'écran : au sommet, il ne restait que les pieds. Affichage seulement : aucune règle, aucune donnée de la simulation. L'arène plate ne change pas. À confirmer par Tom et Hugo sur les captures.

| N° | Choix provisoire | Alternative |
|---|---|---|
| 26 | Au Toit suspendu seulement, l'image est un peu plus petite (zoom 1 au lieu de 110/96 : un stickman fait 96 px au lieu de 110) et montre 82 px de plus en haut. La caméra ne bouge pas, la plateforme reste à la même hauteur, le classement reste dessous | Garder la taille d'avant et accepter la sortie d'écran ; ou zoom 1,05, avec la plateforme 34 px plus bas et le classement qui touche la phrase d'information |
| 27 | On voit aussi 55 px sous la ligne d'élimination : la gerbe d'un éliminé part toujours du bas de l'écran | La faire partir de la ligne d'élimination |
| 28 | Le temps et « 8 joueurs en jeu » sont dessinés derrière les joueurs, dans les deux arènes de Last Stand : au sommet d’un double saut au Toit, le chiffre coupait la tête du joueur. **Pour Hugo** | Les laisser par-dessus les joueurs, comme le reste de l’interface |

Reste possible : un joueur projeté vers le haut depuis le toit peut encore sortir de l'écran par le haut, comme sur l'arène plate.

## 27 décembre 2026 : trois parcours provisoires pour Flow (spec 007, tâche 13), choix provisoires (P)

En attendant les parcours de Hugo. Le détail et les questions arrivent avec le lot, dans `docs/specs/007-parcours-provisoires.md`.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Les trois parcours. **Visible du joueur** | Tracés, noms, points de passage et ordre : sauter ; dash et glissade ; tout enchaîner | Les parcours de Hugo |
| Durée visée (20, 30, 45 s) | Celle de la route sûre | Celle de la route rapide |
| Route rapide du parcours 3 | Sa cheminée demande des sauts muraux, que la fiche ne cite pas | Pas donnée |
| Fosses de 400, 420 et 440 px | Elles se passent aussi d'un saut tenu pris au bord | Les élargir, pour obliger au dash ou au double saut |
| `SIM_VERSION` | Retoucher un de ces parcours ne la monte pas : son empreinte refuse déjà un replay fait sur un ancien tracé. L'exception finit au premier des trois : parcours de Hugo, Flow joué en ligne, classement en ligne | La règle normale, qui périme tous les replays à chaque retouche |

## 27 décembre 2026 : Last Stand, sortir par les côtés (spec 006), proposition (P)

Aujourd'hui, le gagnant peut finir loin hors de l'image : l'écran de fin montre alors une plateforme vide. Rien n'est codé : la réponse de Hugo est attendue. Recommandation : A. B seul ne corrige pas l'image, il faudrait A en plus.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Règle | A : elle ne change pas, seule l'image de fin change | B : on est éliminé aussi par les côtés |
| A : gagnant hors du cadre | Dessiné debout au milieu de la dernière plateforme | Une flèche de sa couleur au bord ; ou un dézoom |
| A : moment | 30 images après la fin | Tout de suite |
| B : distance hors du cadre | 2 000 px | 950 px, qui élimine des joueurs qui pouvaient revenir en mort subite |
| B : haut du cadre | Aucune limite | Une ligne en haut |
| B : éclatement d'une sortie de côté | Une gerbe au bord gauche ou droit, à la hauteur du joueur | La gerbe du bas, dans le coin |
| B : mort subite | Distance fixe | Distance qui grandit avec le multiplicateur |

## 27 décembre 2026 : le mini-jeu suivant est Hop, choix provisoire (P) du producteur

| Point | Choix provisoire | Alternative |
|---|---|---|
| Mini-jeu après Flow | Hop (sauter un laser bas, glisser sous un laser haut, le dernier debout gagne). Jouable de 1 à 8, donc Tom peut l'essayer seul ; il reprend le kit de mouvement et le chemin en ligne de Last Stand, alors que le GDD le met en classe A (chacun simule chez soi) | Bang Bang, premier de la liste écrite pour l'après-jalon 6 (Hop n'y est pas) et plus chiffré, mais à deux joueurs seulement ; nos appuis datés à 1/60 s y feraient trop d'égalités, et le corriger toucherait au réseau, en sommeil |

La vitesse, la hauteur et la cadence des lasers seront prises en (P) dans la spec de Hop.

## 27 décembre 2026 : sons du Last Stand (spec 012, suite), choix provisoires (P)

Une spec proposée, dans `docs/specs/012-sons-last-stand.md` : aucun son n'est produit ni écouté. Ses dix-huit choix y sont, avec leur alternative. Les plus discutables :

| Point | Choix provisoire | Alternative |
|---|---|---|
| Charge | Elle s'entend, par tous. La fiche dit seulement qu'elle se voit | Muette |
| Coups | Deux forces, seuil à la moitié de la charge | Un seul son |
| « Ding » d'élimination | Seulement si un coup a causé la chute | À chaque élimination, comme aujourd'hui |
| Parade | Elle garde l'acier du Sabre | Du bois |
| Musique de tension | Dès 60 s | Seulement à la mort subite, à 70 s |
| « Victoire ! » | Pour tous, perdants compris | Un autre son pour les perdants |

## 27 décembre 2026 : défaut connu en ligne, partie bloquée après une relance

- **Ce que voit le joueur** : après une relance, la partie se bloque pour tout le monde. Au bout de 1 s, le joueur lit « Connexion interrompue » avec le temps restant ; au bout de 60 s, un joueur pourtant présent est déclaré déconnecté : forfait injuste en duel, fin de la partie en groupe. (Corrigé le même jour : cette ligne disait « sans message ».)
- **Que faire** : tout le monde quitte et relance.
- **Cause** : une vieille poignée de main, portant la même carte de partie, arrive en retard et remplace la session en cours (`CardGate::greet`, `crates/sb_net/src/transport/card.rs`).
- **Où** : reproduit sur un faux relais, en duel et à 4. Fréquence avec le vrai Steam inconnue. Le code date du 21 décembre : le défaut est aussi dans les versions 0.1.1 et 0.1.2, il ne vient pas des arènes.
- **Suite** : pas corrigé. Un lot à part, avant la Revanche en ligne. Le producteur juge qu'il n'empêche pas de publier la 0.1.3. **Corrigé depuis**, section suivante.

## 27 décembre 2026 : partie bloquée après une relance, corrigé (spec 006, critère 41)

- **Ce qui change pour le joueur** : un vieux message de la partie d'avant ne peut plus bloquer une partie relancée, ni donc faire déclarer forfait un joueur présent. Chaque joueur doit avoir la version corrigée pour être protégé. Ce lot ne change aucun octet sur le réseau.
- **Choix** : un pair n'entre en jeu chez nous que lorsque sa poignée de main est finie (5 réponses à des nombres que nous venons de tirer), et seule la session qui l'a finie est écoutée. C'est la règle de GGRS, appliquée aussi à ce qui arrive avant la fin.
- **Écarté** : garder la première session vue (une vieille poignée de main arrivée d'abord bloquerait la partie) ; accepter plusieurs sessions et laisser GGRS trier (avant la fin de sa poignée de main, GGRS prend les entrées de n'importe quelle session, donc celles de la partie d'avant).
- **Trouvé en route** : avec l'ancienne règle, une vieille poignée de main suivie de vieilles entrées, arrivées avant la bonne, faisait déjà jouer ces entrées dans la nouvelle partie.
- **Limite, inchangée** (elle vient de GGRS) : si un seul joueur ferme et relance dès qu'un autre a fini sa poignée de main avec lui, même si la partie n'a pas commencé, cet autre n'écoute toujours que sa session fermée : « Connexion interrompue », puis arrêt au bout de 60 s, ou arrêt au bout de 30 s si le groupe se formait encore. **Consigne : si l'un relance, tout le monde relance.**
- **Reste à prouver à la main** : le vrai Steam entre deux machines, et une partie avec une 0.1.3.

## 27 décembre 2026 : choix de l'arène en local (spec 016, tâche 3b, critère 19), choix provisoires (P)

Prouvé par les tests et vu sur captures, pas joué à la main.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Forme sur l'écran SOLO | Une ligne ARÈNE sous chaque entraînement, comme PARCOURS sous FLOW ; les lignes de l'écran sont resserrées pour tenir | Un écran par entraînement, ou une seule ligne ARÈNE pour les deux jeux |
| Arène proposée tant que rien n'est choisi | L'arène plate | « Au hasard » |
| Quand le choix est enregistré | Dès qu'il change, comme une option | Après un lancement accepté seulement, comme sur les écrans Steam |
| RÉINITIALISER des options | Ne touche pas au choix d'arène, comme pour les écrans Steam | Le remettre sur l'arène plate |
| Clic sur le triangle de gauche d'une ligne de réglage (PARCOURS compris) | Valeur précédente ; un clic ailleurs sur la ligne passe à la suivante | Toujours la suivante |
| Réglage qui n'a qu'une valeur (aucun aujourd'hui : PARCOURS en a trois) | La ligne garde le focus : blanc pur sélectionnée, gris des autres réglages sinon, sans triangles ; la barre d'aide reste la même sur tout l'écran (elle dit « changer » dès qu'une ligne a un choix), pour que la grille du fond ne bouge pas avec la sélection | Sauter la ligne ; ou la griser davantage (ancien rendu, illisible en 720p) |
| Réglage changé au stick (options et volumes compris) | Un cran par poussée, comme à la croix. Limite connue : si une autre manette ou le clavier tient déjà la même direction, la poussée ne compte pas | Répéter tant que le stick est poussé |
| Arène sans nom traduit | Son nom de code s'affiche, et un test échoue | Une ligne vide |
| Graine de « Au hasard » | Neuve à chaque lancement ; une arène choisie garde la graine fixe du jeu local | Une graine neuve partout |
| `--arena=random` | Lance le Sabre, ou Last Stand avec `--last-stand-players=<n>` | Un argument qui nomme le jeu |
| `--arena=flat` | Reste refusé en ligne de commande | L'accepter |
| Fin d'une relecture d'une partie « Au hasard » | La même partie repart, et le choix « Au hasard » reste pour la revanche | Tirer de nouveau |
| Message de lancement | Dit l'arène tirée | Garder la surprise |
| « Au hasard » en ligne | Refusé avec son propre texte ; il viendra quand la revanche changera le tirage | Le proposer dès maintenant |

## 27 décembre 2026 : les parcours de Flow dans SOLO (spec 007), choix provisoires (P)

Prouvé par les tests et vu sur captures, pas joué à la main.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Parcours proposés | Les parcours provisoires 1, 2 et 3, dans cet ordre, le 1 à l'ouverture. Le parcours de test s'ouvre par F9 et `--flow` seulement | Le garder en quatrième, ou seulement dans la version de développement |
| Garde du choix | Pendant la session seulement : le 1 revient à chaque lancement du jeu | Retenir le dernier parcours choisi dans les réglages |

## 27 décembre 2026 : la fin d'un match au Sabre (spec 011), choix provisoires (P)

Affichage seulement. Vu sur captures, pas joué à la main.

| Point | Choix provisoire | Alternative |
|---|---|---|
| Pose du perdant | À genoux, tête basse, épée à terre devant lui | À genoux, appuyé sur son épée plantée ; ou le « désarmé » de la spec 011 (debout, mains basses : se lit mal en miniature) |
| Gagnant | Garde sa pose, debout, épée levée, dessiné devant | Une pose de victoire (le guide la réserve aux cosmétiques) |
| Joueurs à moins de 82 px | Le perdant tombe à l’opposé du gagnant (et s’écarte de 12 px au plus à moins de 24 px), à l’écran seulement | Toujours devant lui, sans bouger |
| Épée quand il se retourne | Elle saute par-dessus sa tête, 24 pas | Elle passe devant le corps (interdit par le guide) |
| Mur ou bord trop proche pour l'épée, gagnant près | L'épée se plante droite devant ses genoux, il recule un peu pour elle | La poser contre le mur ; la laisser tomber de la plateforme ; se tourner vers le gagnant (elle finit alors à ses pieds) |
| Même cas, gagnant à 24 px ou moins | Le perdant passe derrière lui, du côté libre, l'épée à plat | L'épée plantée au travers de ses genoux |
| Seuil de 82 px | 20 + 48 + 14 px : l'épée ne peut plus toucher la boîte du gagnant | 70 px (demandé d'abord) : à 71 px, la pointe finit encore à 3 px du milieu du gagnant |
| Joueur arrêté en l'air | Il retombe au sol à l'écran | Le laisser figé en l'air |
| Début de la chute | 8 pas après la fin du match, partout | Tout de suite hors ligne, à la confirmation en ligne (les images d'un replay seraient alors décalées) |
| Durée | 18 pas (souple), 12 (sec), 22 (lourd) | Une seule durée |

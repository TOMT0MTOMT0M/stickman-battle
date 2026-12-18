# Décisions prises pendant la nuit du 17 au 18 décembre 2026

Tom a demandé un travail en autonomie. Quand une tâche demandait une décision de game design, l'option la plus simple et la plus facile à changer a été prise. Chaque décision est provisoire, marquée (H) dans le code, et attend la validation de Tom ou de Hugo.

## Tâche 4 : arènes et collisions

Ces décisions datent d'avant la nuit, elles sont reprises ici pour avoir une seule liste.

| Décision | Où la changer | Alternative |
|---|---|---|
| Géométrie de l'arène de test et de la piste, épaisseur de 16 px | Constantes de `crates/sb_sim/src/arena.rs` | Toute autre disposition qui garde les sept éléments du critère 31 |
| Limites de mort égales au cadre : sortir par le haut ou les côtés renvoie au départ | `bounds` de chaque arène, `arena.rs` | Ne mourir que par le bas, avec des limites plus larges en haut et sur les côtés |
| Piste sans mur aux bouts : on sort des limites par le côté | Solides de la piste, `arena.rs` | Un mur à chaque bout |
| Correction de coin refusée si le décalage est bloqué ou si la tête bute au niveau du coin | `corner_shift`, `collision.rs` | Autoriser le décalage dès que la place finale est libre |

## Tâche 5 : course et sauts

| Décision | Où la changer | Alternative |
|---|---|---|
| La pose `Land` dure 6 pas, puis `Idle` | `LAND_POSE_STEPS`, `crates/sb_sim/src/movement.rs` | 4 ou 5 pas, le bas de la fourchette du guide de style |
| `Run` ou `Idle` suit la direction tenue, pas la vitesse : `Idle` s'affiche dès qu'on lâche, même en freinant | Choix de la pose, `movement.rs` | Suivre la vitesse : `Run` tant que le stickman bouge |
| Pour le buffer, une vitesse verticale de 0 n'est pas une descente : l'appui donne un double saut | Condition `vel.y > 0`, `movement.rs` | Compter 0 comme une descente |
| Au pas d'un saut depuis le sol, l'accélération horizontale est encore celle du sol | Calcul de la vitesse horizontale, `movement.rs` | Passer à l'accélération de l'air dès ce pas |
| Un double saut gardé par le buffer part s'il est disponible à la fin de la fenêtre, même s'il ne l'était pas à l'appui | Phase des sauts, `movement.rs` | Retenir sa disponibilité au moment de l'appui, avec un champ d'état en plus |
| Un nouvel appui pendant la fenêtre du buffer la relance | Phase des sauts, `movement.rs` | Ignorer l'appui tant qu'un saut attend |
| Tête contre un plafond : la gravité réduite au sommet démarre, comme le dit la lettre du critère 8 | Phase de gravité, `movement.rs` | Ne la démarrer qu'après un vrai sommet |

## Tâche 6 : dash, dash-saut, bunnyhop

| Décision | Où la changer | Alternative |
|---|---|---|
| Sortie par le haut des limites : retour au départ, comme avant (demande de Tom) | `TOP_EXIT_RESPAWNS`, `crates/sb_sim/src/arena.rs` | `false` : les limites n'ont plus de haut, on ne meurt que par les côtés et le bas |
| « Part à » se lit comme pour le critère 4 : vitesse de départ avant les accélérations du pas. Au pas d'un saut, l'excès au-dessus de 540 px/s, direction tenue, suit donc la règle de l'air : le bunnyhop part à sa vitesse, le dash-saut au sol à 1 600 px/s (1 580 à la fin du pas) | Condition `ground && jump == Jump::None`, `horizontal_speed`, `movement.rs` | Règle du sol au pas du saut : un bunnyhop à l'image 5 repartirait à 797 px/s, un dash-saut au sol à 1 533 |
| Bunnyhop raté : l'excès retombe au sol à partir du pas de l'image 5 (L + 5), d'où 797 px/s pour un saut à l'image 6 (critère 17). Sans direction, aucun freinage pendant les images 1 à 5 (cas limite) | `GROUND_EXCESS_FROM_IMAGE`, `movement.rs` | Commencer à l'image 6 dans les deux cas : un saut à l'image 6 partirait alors à 864 sans bonus |
| « Pas de freinage pendant la fenêtre de bunnyhop » sans direction ne vaut qu'au-dessus de 540 px/s, comme la ligne du cas limite | Branche `sign == 0`, `horizontal_speed`, `movement.rs` | Aucun freinage dans la fenêtre, quelle que soit la vitesse |
| La pose `Dash` dure les 9 images du dash, l'image 9 comprise, même si sa fin ramène déjà la vitesse à 540 | `choose_pose`, `movement.rs` | Montrer la pose suivante dès l'image 9 |
| Un dash vide le buffer de saut : un saut gardé en mémoire avant le dash ne part pas pendant le dash | `dash`, `movement.rs` | Laisser le buffer courir : il pourrait déclencher un dash-saut à l'atterrissage |
| Composante du dash bloquée par une surface : elle reste nulle jusqu'à la fin du dash, même une fois l'obstacle dépassé (le dash avance avec sa vitesse du moment) | `step`, `movement.rs` (`v1 = v0` pendant le dash) | Recalculer la vitesse depuis `dash_dir` à chaque pas : le stickman repartirait de côté après le haut d'un mur |
| Atterrissage pendant un dash : `landed_at` est noté (la fenêtre de bunnyhop s'ouvre), la pose reste `Dash` | `step` et `choose_pose`, `movement.rs` | Ne pas noter l'atterrissage pendant le dash |
| Un dash horizontal ou vers le bas qui quitte un rebord ouvre le coyote time ; seul le dash vers le haut ne l'ouvre pas (critère 6) | Condition `dash_up`, `movement.rs` | Ne jamais ouvrir le coyote time pendant un dash |
| Un dash vers le haut, diagonales comprises, ferme un coyote time déjà ouvert, comme un saut : il ne donne jamais un saut de plus que le même dash depuis le sol | `dash`, `movement.rs` | Garder la fenêtre ouverte : sol perdu, dash vers le haut, puis saut du sol avec le double saut en réserve |
| Bunnyhop sous 540 px/s : les 8 % portent sur la vitesse du moment, pas sur celle de l'atterrissage. Atterrissage à 300 px/s, direction tenue, saut à l'image 3 : départ à 583 px/s (540 + 8 %) | Phase des sauts, `jumps`, `movement.rs` | Partir de la vitesse d'atterrissage (324 px/s ici), avec un champ d'état en plus pour la retenir |

## Tâche 7a : glissade au sol, passage bas, dash refusé

| Décision | Où la changer | Alternative |
|---|---|---|
| Recharge de la glissade comptée comme celle du dash : 24 au pas de la fin, baissée à la fin de chaque pas, celui-ci compris. Fin au pas 400 : refusée au pas 423, acceptée au pas 424 | `SLIDE_COOLDOWN_STEPS`, `crates/sb_sim/src/movement.rs`, et la baisse dans `move_player`, `sandbox.rs` | Compter à partir du pas qui suit la fin (acceptée au pas 425) |
| Fin de la glissade décidée au début du pas, dans la phase de glissade : Bas relâché au pas E, fin au pas E ; arrêt complet (vitesse nulle) ou sol perdu à la fin du pas N, fin au pas N + 1, comme tout contact détecté | `slide`, `movement.rs` | Finir dès la fin du pas N, après les collisions |
| Une glissade et un saut au même pas comptent comme un saut de glissade (ordre du critère 24 : glissade puis sauts). Bas tenu à l'atterrissage, le saut gardé en mémoire ou pressé dans la fenêtre de bunnyhop part donc à + 15 % au lieu de + 8 % | `slide` puis `jumps`, `movement.rs` | Un nombre minimal d'images de glissade avant le saut de glissade, ou un bonus réservé à la vitesse de départ de la glissade |
| La pose `Slide` dure tant que la boîte est basse, en l'air compris, pour que le dessin reste dans la boîte (ADR 0006 : boîte de 28 × 48, pose `Slide`). Depuis le 18 décembre, l'inverse n'est plus vrai : `Slide` est aussi gardée en l'air avec la boîte debout après un saut de glissade, Bas tenu (section « Après l'essai du 18 décembre ») | `choose_pose`, `movement.rs` | Pose de l'air normale avec une boîte basse |
| Boîte basse posée au sol sans glissade (glissade sortie d'un rebord sous un plafond bas, retombée toujours sans place ; impossible dans les arènes actuelles) : course normale, saut et dash refusés, relevé dès que la boîte debout passe | `slide`, `movement.rs` | Relancer une glissade forcée à 378 px/s au moins |
| Sous un obstacle bas, arrêté par un mur : presser la direction du mur met aussi 378 px/s, que la collision annule aussitôt ; seule la direction libre fait repartir | `slide`, `movement.rs` | Ignorer la direction du mur |
| Dash pressé pendant la recharge là où la boîte debout ne passe pas : dash pressé trop tôt (`dash_early_at`, clignotement sans son), la recharge est vérifiée avant la place | `dash`, `movement.rs` | Vérifier la place d'abord : `dash_refused_at`, avec le son |
| Dash vers le bas au sol : toujours bloqué par le sol (cas limite « dash contre une surface »), pas refusé, car la boîte debout passe. Le stickman reste sur place 9 images et la recharge est consommée | `dash`, `movement.rs` | Le refuser comme un dash sans place, sans consommer la recharge |
| Glissade qui quitte le sol : « garde sa vitesse » se lit sans perte au moment de se relever ; les règles de l'air s'appliquent ensuite (freinage de 135 px/s par image sans direction). Le coyote time s'ouvre comme pour une course, et le saut qui en profite n'a pas le bonus de glissade, la glissade étant finie | `slide` et `horizontal_speed`, `movement.rs` | Garder la vitesse de glissade sans freinage jusqu'à l'atterrissage, ou donner le bonus pendant le coyote time |

## Tâche 7b : glissade murale, saut mural, accroche au plafond

| Décision | Où la changer | Alternative |
|---|---|---|
| Glissade murale : la chute est ramenée à 260 px/s d'un coup, dès le pas qui suit le contact, comme le plafond de chute de 1 500 px/s | `WALL_SLIDE_MAX_FALL` et `vertical_speed`, `crates/sb_sim/src/movement.rs` | Un freinage progressif jusqu'à 260 px/s |
| Pose `WallSlide` : en l'air, en poussant contre un mur détecté à la fin du pas, sauf pendant la montée d'un saut (la pose du saut reste jusqu'au sommet) | `choose_pose`, `movement.rs` | `WallSlide` dès le contact, montée comprise |
| La pose `WallJump` dure jusqu'au sommet, puis `Fall` (ou `WallSlide` si on pousse contre un mur), comme `Jump` et `DoubleJump` : question laissée ouverte par l'ADR 0006 | `choose_pose`, `movement.rs` | Jusqu'au contact suivant (sol, mur ou plafond) |
| Saut pressé pendant un dash contre un mur : toujours un dash-saut (au sol, ou en l'air avec le double saut), qui garde la vitesse horizontale du dash (critère 14, « dash et saut au même pas »). La règle du dash prime sur la priorité du mur | Condition `!dashing` du saut mural, `jumps`, `movement.rs` | Le saut mural, aux vitesses du saut mural, qui remplace celle du dash |
| Un mur de chaque côté (puits de 28 px pile) : le saut mural part vers la droite | `Jump::Wall`, `jumps`, `movement.rs` | Partir du côté opposé au regard |
| 8 images du saut mural comptées comme les recharges : 8 au pas du saut, baissé à la fin de chaque pas. Saut au pas W : directions ignorées aux pas W à W + 7, de retour au pas W + 8 | `WALL_JUMP_STEPS`, `movement.rs`, et la baisse dans `move_player`, `sandbox.rs` | Compter à partir du pas suivant (directions de retour au pas W + 9) |
| « Collision horizontale » qui finit les 8 images : l'axe x bloqué pendant le pas (même si la montée du même pas passe ensuite le haut d'un mur court et ne laisse aucun contact), ou un contact détecté du côté extérieur (celui du regard) à la fin du pas, même si le déplacement finit pile au contact. Un atterrissage n'y met pas fin | Fin de `step`, `movement.rs`, avec le retour de `move_and_collide`, `collision.rs` | Finir aussi à l'atterrissage |
| Quand un dash ou une accroche met fin aux 8 images, le regard suit tout de suite la direction de ce pas | `dash` et `hang`, `movement.rs` | Regard figé jusqu'au pas suivant |
| Accroche : 60 images rechargées par tout contact de sol ou de mur détecté, même pendant une accroche. Sous un plafond qui touche un mur, une accroche contre ce mur ne s'épuise donc jamais (aucun tel coin dans les arènes actuelles) | `HANG_STEPS` et effets des contacts, `step`, `movement.rs` | Ne recharger qu'en dehors d'une accroche, ou seulement au sol |
| Arrivée au plafond à plus de 380 px/s : ramené à 380 px/s au premier pas accroché ; 380 px/s pile ne change pas | `HANG_SPEED` et `hang`, `movement.rs` | Freinage progressif vers 380 px/s |
| En lâchant le plafond, la vitesse horizontale est gardée telle quelle, puis les règles de l'air s'appliquent dès ce pas (vers 540 px/s avec la direction, freinage de 135 par image sans) | `hang` et `horizontal_speed`, `movement.rs` | Garder la vitesse sans freinage jusqu'au prochain contact |
| Un appui pendant une accroche y met fin (il suppose un bouton relâché) et compte comme un saut ordinaire selon la priorité : saut mural contre un mur, sinon double saut, qui bute aussitôt sur le plafond ; l'accroche reprend au pas suivant si le bouton reste tenu | `hang` et `jumps`, `movement.rs` | Ignorer l'appui tant qu'on est accroché |
| Correction de coin avant l'accroche : une tête pile au contact d'un coin que la correction dégage n'accroche pas si le pas monterait réellement (déplacement vertical d'au moins une unité vers le haut, gravité comprise) ; le coin la décale. Si le pas ne monterait pas (vitesse nulle, ou -5 000 unités/s que la gravité retourne), elle accroche. Au-delà de 4 px de recouvrement, c'est un plafond : elle accroche | `hang`, `rises_without_hanging` et `corner_clears`, `movement.rs` et `crates/sb_sim/src/collision.rs` | Décider d'après le signe de la vitesse : à -5 000, ni correction ni accroche, le stickman tombe bouton tenu |
| Boîte qui se relève au début d'un pas (fin de glissade, dash) : les contacts sont relus pour la boîte debout avant les sauts. Un mur ou un plafond qui ne touche que la boîte debout sert dès ce pas | `step`, `movement.rs` | Interdire saut mural et accroche au pas où la boîte se relève |
| Double saut gardé en réserve (sol prévu, pas atteint) : au pas qui suit les 6 images, il part en double saut même si le stickman touche un mur à ce pas | Phase des sauts, branche `buffered && buffer_left == 0`, `jumps`, `movement.rs` | Un saut mural quand un mur est touché à ce pas |

## Tâche 9 : squelette, poses, étirement, trait de recharge

Les chiffres du guide de style (proportions, 18 % de tête, 4,5 % de trait, 30 % d'assombrissement) sont repris tels quels. Ce qui suit est ce que le guide et la spec ne tranchent pas. Tout est dans `crates/sb_godot/src/skeleton.rs` sauf mention contraire, en constantes nommées.

| Décision | Où la changer | Alternative |
|---|---|---|
| Étirement au saut : 5 images à partir de `pose_since`, sur `Jump` et `WallJump` seulement (pas sur le double saut, qui est une boule) | `STRETCH_STEPS`, `stretch` | 4 ou 6 images ; étirer aussi le double saut |
| L'étirement est un fondu entre une pose de saut au repos (genoux pliés, bras ouverts) et une pose tendue (jambes serrées, bras vers le haut), et non un agrandissement : le stickman debout remplit déjà les 96 px, et tête, torse et jambes doivent rester dans la boîte (critère 36) | `pose_rig` (`Pose::Jump`, `Pose::WallJump`) | Agrandir le dessin de 10 % en hauteur et rétrécir la pose debout à 87 px, contre le guide (130 px à l'écran) |
| Écrasement à l'atterrissage : 6 images à partir de `landed_at`, comme la pose `Land` de la simulation ; dessiné sur les poses au sol (arrêt, course, atterrissage), pas sur le dash, la glissade ni l'accroche | `SQUASH_STEPS`, `squash` | 4 ou 5 images ; écraser aussi les autres poses |
| Écrasement = hauteur du corps ramenée à 78 % (tête toujours ronde, trait inchangé), sans élargissement : la boîte fait 28 px et la course est déjà presque à ses bords | `SQUASH_MIN_HEIGHT`, `skeleton` | Élargir le corps aussi, avec une pose de course plus étroite |
| Jambes de 39 % moins le demi-trait du pied (35,3 px au lieu de 37,4) : le bas du trait arrondi touche le bas de la boîte, pour que le dessin tienne dans la boîte, trait compris | `LEG_LENGTH` | Jambes de 39 % et pieds qui dépassent de 2 px sous la boîte ; ou test de boîte sans l'épaisseur du trait |
| Le test « dans la boîte » compte l'épaisseur du trait et le rayon de la tête (plus strict que les seuls points) | `Skeleton::body_inside_box` | Tester les seuls points du squelette |
| Cycle de course de 24 pas (deux foulées), calculé sur l'âge de la pose ; cycle de l'accroche, main sur main, de 40 pas | `RUN_CYCLE_STEPS`, `HANG_CYCLE_STEPS` | Cycle lié à la vitesse horizontale, ou plus rapide |
| La course s'anime tant que la pose `Run` dure, même arrêté contre un mur (la pose suit la direction tenue, décision de la tâche 5) ; l'accroche s'anime même à l'arrêt sous le plafond | `pose_rig` (`Pose::Run`, `Pose::Ceiling`) | Figer le cycle quand `vel.x` vaut 0 |
| Dash : corps penché de 0,2 rad au plus vers l'avant, jambes serrées, bras en arrière (en V derrière le corps quand le dash est vertical). Le guide demande une inclinaison limitée pour rester dans la boîte de 28 px. Dessiné dans le sens horizontal de `dash_dir`, du regard sans direction horizontale | `dash_rig`, `anim_of` | Corps plus couché (la boîte l'interdit tant qu'elle ne change pas) |
| Double saut : boule rendue par un torse et un cou raccourcis (60 % et 50 %), corps décollé du sol, genoux montés contre la poitrine (au-dessus des hanches, sous les épaules, dans la boîte), bras autour des genoux. La boîte de 28 px n'est pas ce qui limite : c'est le torse raccourci qui garde la tête dans la boîte | `Pose::DoubleJump` dans `pose_rig` (cibles des pieds et des mains) | Torse à pleine longueur, donc tête hors de la boîte |
| Glissade : torse raccourci à 40 %, cou à pleine longueur (5,8 px, visible au-delà des bouts arrondis), tête posée presque sur les genoux, pieds devant, pour tenir dans 28 × 48 avec une tête de 17 px | `Pose::Slide` dans `pose_rig` | Torse plus long, donc boîte basse plus haute ; ou cou plus court |
| Saut mural dessiné selon le signe de `vel.x` (le regard si elle est nulle), pas selon le regard : la pose dure jusqu'au sommet, le regard n'est figé que 8 images. Revers : si la vitesse horizontale change de signe en montant, le dessin se retourne à ce moment | `anim_of`, `skeleton.rs` | Dessiner selon le regard (le dessin se retourne dès qu'on repart vers le mur) ; ou figer le sens à la pose, ce qui demande un champ de plus dans l'état |
| Plafond : mains au haut de la boîte (y = −96), bras tendus, jambes repliées derrière ; les bras ont le droit de sortir de la boîte | `Pose::Ceiling` dans `pose_rig` | Mains un peu sous le plafond |
| Les bras sont exemptés du test de boîte, comme le dit le critère 36 | `body_inside_box` | Les inclure : bras plus courts ou collés au corps |
| Trait de recharge : aussi long que la boîte (28 px), 8 px sous les pieds (donc dans le sol quand le stickman est posé), même épaisseur que le stickman ; la partie vide est dans la teinte sombre du joueur | `BAR_LENGTH`, `BAR_OFFSET` (`skeleton.rs`), `draw_recharge_bar` (`godot/stickman_draw.gd`) | Trait plus court, ou plus bas, ou partie vide invisible |
| Couleur du trait : une seule fonction, `_bar_color(slot)` dans `godot/main.gd`, rend la couleur du joueur. La tâche 11 y mettra le gris du dash refusé | `_bar_color`, `godot/main.gd` | Un paramètre d'état passé par le pont |
| Couleur du joueur = couleur de la palette (ADR 0005) de même rang que le numéro de joueur, jusqu'au choix de couleur au lobby | `PLAYER_COLORS`, `skeleton.rs` | Couleur choisie au lobby, lue dans l'état de la partie |
| Teinte sombre des membres éloignés : chaque canal × 0,70, arrondi (cyan : `#1894A7`) | `FAR_DARKEN`, `far_tint` | Assombrir en luminosité (HSV) plutôt qu'en RGB |
| Poses de la planche et du jeu : le squelette ne lit pas la boîte, il est posé sur le milieu des pieds. Seule la planche des poses (`pose_sheet.gd`) déduit la boîte affichée de la pose (48 pour `Slide`, la glissade au sol). En jeu, un test de simulation vérifie que le dessin tient dans la boîte exposée (`body_size`) sur 24 000 pas aux entrées aléatoires, et un autre que la pose `Slide` gardée en l'air (boîte debout de 96, depuis le 18 décembre) est dessinée exactement comme au sol, chevilles au bas de la boîte | `skeleton.rs`, tests `real_poses_fit_the_box_the_simulation_reports` et `slide_pose_kept_in_the_air_is_drawn_on_the_feet` | Passer la hauteur de la boîte du dernier pas à `skeleton()` |

À juger sur les captures (Hugo) :

- Dash presque debout : la boîte de 28 px interdit de le coucher, il se lit « penché, bras en arrière ».
- Dash vers le haut : proche de l'arrêt, avec les bras en V derrière le corps.
- Poses bras levés (saut, plafond, saut mural) : distinguées surtout par le décor (sol, plafond, mur).
- Étirement : un redressement (de genoux pliés à jambes serrées), pas un allongement.
- Glissade murale : peut se lire comme « grimper » (une main contre le mur, corps debout).
- Trait de recharge : cyan peu lisible sur le sol clair `#F2F2F2`, car il est posé dans le sol.

## Tâche 11 : branchement du vrai état, boucle à 60 pas, dash refusé, mesures

Tout est en constantes nommées ; les valeurs de ressenti sont marquées (H).

| Décision | Où la changer | Alternative |
|---|---|---|
| (H) Le signal d'un dash refusé ou pressé trop tôt dure 18 pas (0,3 s) | `DASH_FLASH_STEPS`, `crates/sb_godot/src/view.rs` | Plus court (12) ou plus long (30) |
| (H) Le clignotement alterne gris et couleur du joueur par phases de 3 pas, donc trois allumages gris dans les 18 pas, le premier au pas du signal | `DASH_FLASH_PERIOD`, `view.rs` | Gris fixe pendant toute la durée ; phases de 2 ou 4 pas |
| (H) Gris du clignotement `#8A90A0` (le gris d'interface de la boîte de debug), partie vide du trait en `#505668` ; tout le trait passe en gris, partie pleine comprise. Ni rouge-orangé (danger) ni jaune (objectif) | `FLASH_GRAY`, `FLASH_GRAY_EMPTY`, `godot/main.gd` | Un gris plus clair ; ne griser que la partie pleine |
| Le plus récent des deux signaux (`dash_refused_at`, `dash_early_at`) pilote le clignotement : un second appui pendant un clignotement le relance | `dash_flash_gray`, `view.rs` | Ignorer un signal tant que le précédent clignote |
| (H) Son du refus : bourdonnement carré de 0,12 s qui descend de 220 à 110 Hz et s'éteint, volume 0,3, fabriqué par le code (`AudioStreamWAV`, aucun fichier audio). Un seul son par numéro de pas (`refusal_sound_due`) ; aucun son pour l'appui pendant la recharge | `START_HZ`, `END_HZ`, `DURATION`, `VOLUME`, `godot/refusal_sound.gd` | Un fichier audio de Hugo plus tard ; un son plus aigu |
| Seul le joueur 0 reçoit les entrées du clavier et de la manette ; les autres joueurs d'une partie à plusieurs n'ont rien d'enfoncé. Le jeu se lance à 1 joueur | `FrameLoop::run_frame`, `crates/sb_godot/src/game_loop.rs` | Donner la même entrée à tous les joueurs (comme l'ancien trajet scripté) |
| Fenêtre sans focus : la simulation continue d'avancer avec toutes les entrées relâchées (c'est la lettre de la spec). Pas de pause | `InputReader`, `crates/sb_godot/src/input_reader.rs` ; `_process`, `godot/main.gd` | Mettre la partie en pause tant que la fenêtre n'a pas le focus |
| Après une panique, la boucle s'arrête pour de bon : message à l'écran (texte du message de Rust, en anglais, sous un titre en français) et dans la sortie, F2 ne relance rien. Il faut relancer le jeu | `_stop_on_crash`, `_input`, `godot/main.gd` ; `SimDisplay::update` | F2 ou une touche qui relance une partie neuve |
| Entrées de test : `SimDisplay.test_set_input` (entrée imposée du joueur 0, appuis valables pour un pas) et `debug_provoke_panic`, jamais utilisées par défaut ; le drapeau `--provoke-panic` (arguments après `--`) fait paniquer le premier pas pour voir l'écran d'erreur | `display.rs`, `main.gd` | Un pont de test séparé, compilé seulement pour les tests |
| Le filtre de `godot-smoke.sh` (ERROR ou WARNING fait échouer) reste en place ; seul le script de panique passe par `run_expecting_panic`, qui tolère les deux lignes ERROR attendues (crochet de gdext et message du pont) et échoue sur toute autre | `run_expecting_panic`, `scripts/ci/godot-smoke.sh` | Désactiver le filtre pour ce script (refusé) |
| Mesures : outil `godot/tools/measure.tscn`. La latence va de l'injection de l'appui (remis tout de suite à Godot) à `frame_post_draw` de la première image qui dessine la pose attendue ; la borne est un pas plus le 95e centile de la durée d'image | `godot/tools/measure.gd` | Chrono sur le temps d'affichage réel de l'écran (caméra rapide) |
| Une touche ou un stick tenus pendant la perte de focus restent sans effet au retour tant qu'on ne les presse pas de nouveau (c'est `release_all` de l'ADR 0006) | `InputAccumulator::release_all`, `input.rs` ; `on_notification`, `input_reader.rs` | Relire l'état réel des touches au retour du focus |
| Les entrées de test (`--provoke-panic`, `debug_provoke_panic`, `test_set_input`, `test_clear_input`) sont dans le jeu livré, actives seulement sur appel explicite | `display.rs`, `godot/main.gd` | Les réserver à `OS.is_debug_build()` |
| La lecture des entrées est gardée comme le pas : une panique dedans arrête la partie de la même façon, et le message d'erreur n'est jamais vide (« panic without a message », ou « no game is running » si le départ a été refusé) | `FrameLoop::run_frame`, `non_empty`, `game_loop.rs` ; `_stop_on_crash`, `main.gd` | Laisser la panique de la lecture remonter à gdext |

À juger sur les captures (Hugo) : voir le rapport de la tâche 11 (dash et saut mural lisibles mais petits, boule du double saut peu visible à son premier pas).

## Tâche 12 : déterminisme long et replay de référence

| Décision | Où la changer | Alternative |
|---|---|---|
| Replay de référence en deux parties d'un seul joueur, une dans l'arène (tout le kit sauf le bunnyhop jusqu'à 864 px/s) et une sur la piste (bunnyhop, dashes dans les directions qui manquent, dash-sauts) ; graine 12 | `SESSIONS`, `SEED`, `crates/sb_sim/tests/reference_replay.rs` | Une partie à 8 joueurs ; les 8 joueurs sont couverts par le test long, dont la somme finale et l'empreinte des 3 600 sommes sont figées (`FROZEN_LONG_RUN`, `crates/sb_sim/tests/determinism.rs`) |
| Points de contrôle tous les 10 pas et au dernier : somme de l'état après le pas et empreinte (FNV-1a 64) des sommes de chaque pas depuis le point précédent. Un écart est localisé à 10 pas près, même s'il disparaît avant le point suivant | `CHECKPOINT_EVERY`, `reference_replay.rs` | La somme de chaque pas dans le fichier (écart au pas près, fichier dix fois plus long) |
| Replay enregistré par un pilote en boucle fermée qui vise des positions de l'arène, pas des numéros de pas ; réenregistrement par `SB_SIM_RECORD_REPLAY=1 cargo test -p sb_sim --test reference_replay`, qui réécrit les fichiers puis fait les vérifications habituelles | `crates/sb_sim/tests/reference_replay/pilot.rs` | Suite d'entrées écrite à la main, à reprendre à chaque réglage |
| Le test reconnaît une partie du kit à des valeurs de la spec (gravité au sommet, 260 px/s, 864 px/s, 5 images de bunnyhop, 60 images d'accroche) : un réglage de ces valeurs à la tâche 13 demande de les changer aussi en tête du test | Constantes en tête de `reference_replay.rs` | Exposer ces constantes dans l'interface publique de `sb_sim` (non prévu par l'ADR 0006) |
| Numéro de version de simulation `SIM_VERSION` (1), public, écrit dans chaque fichier du replay et vérifié par le test. À monter à chaque changement de règle, de valeur, d'arrondi, d'ordre, de tirage ou de somme (ADR 0002, qui décrit la procédure). Réenregistrer sans la monter passe le test : c'est à la relecture de le voir | `SIM_VERSION`, `crates/sb_sim/src/lib.rs` | Version gardée seulement dans les fichiers du replay |
| Test du mouvement à 8 joueurs : les compteurs d'événements sont cumulés sur 20 graines (2026 à 2045) au lieu d'une, car le dash refusé sous la dalle n'arrive que dans un tirage sur trois environ | `COVERAGE_SEEDS`, `movement_is_deterministic_with_eight_players`, `crates/sb_sim/src/movement/tests.rs` | Une seule graine choisie pour sa marge (2008 en donne 6), qui redevient fragile au premier changement de règle |

## Après l'essai du 18 décembre

| Décision | Où la changer | Alternative |
|---|---|---|
| Demande de Tom : en bunnyhop Bas tenu, la pose de glissade est gardée en l'air après un saut de glissade, tant que Bas reste tenu depuis le saut. Seule la pose change (boîte debout en l'air, mouvement identique au pas près). Bas relâché, double saut, dash, mur ou plafond y mettent fin jusqu'à la prochaine glissade au sol. À l'atterrissage, `Slide` reste si la glissade reprend au pas suivant, sinon `Land` ou `Run`. Provisoire, à reporter par Hugo dans les fiches (spec 001, cas limites « Saut de glissade, Bas tenu ») | `choose_pose` et `StepEvents`, `crates/sb_sim/src/movement.rs` ; l'état « pose gardée » est la paire pose `Slide` + boîte debout (`slide_pose_kept`), sans champ de plus dans `PlayerState` | Garder aussi la boîte basse (28 × 48) en l'air : le stickman passerait sous des obstacles en sautant, c'est une règle de jeu à faire juger par Hugo ; garder la pose même après relâchement de Bas, jusqu'à l'atterrissage ; ou une pose propre au saut de glissade, à dessiner |

## Effets à connaître avant les essais

- **Contre un mur, un appui est un saut mural**, vers l'extérieur : on ne grimpe plus sur place à coups de double saut. Deux exceptions : pendant un dash, c'est un dash-saut (avec le double saut en l'air, à la vitesse du dash) ; et un double saut gardé en réserve par le buffer part en double saut même contre un mur. Mais on grimpe encore un mur seul : saut mural, retour vers le mur une fois les 8 images passées, nouveau saut mural au contact. Chaque cycle de 26 images gagne environ 155 px (test `what_remains_possible_against_a_single_wall`), sans jamais utiliser le double saut, qui reste en réserve. Entre les deux murs proches de l'arène, chaque traversée gagne environ 158 px : quatre sauts muraux mènent au-dessus du mur proche.
- **Flanc du sol au bord du vide** : il compte comme un mur (16 px de haut). Il recharge le double saut et l'accroche, et permet une glissade murale et un saut mural : un stickman qui tombe dans le vide en frôlant le bord peut s'en sortir par un saut mural.
- **Accroche sans fin dans un coin** : un mur touché recharge les 60 images, même pendant l'accroche. Sous un plafond qui touche un mur, en poussant contre ce mur, on reste accroché indéfiniment. Aucun tel coin dans l'arène de test. À trancher avec Hugo.
- **Dash vers le bas au sol** : le sol bloque le dash, ce n'est pas un refus (la boîte debout passe). Le stickman reste sur place 9 images, en pose `Dash`, et la recharge est consommée. En diagonale vers le bas, Bas tenu, le dash glisse sur le sol puis enchaîne une glissade à 540 px/s.
- **Bas tenu en bunnyhop** : chaque saut part en saut de glissade, + 15 % au lieu de + 8 %. On atteint 864 px/s en 4 sauts au lieu de 7 (540, 621, 714, 821, 864).
- **Bas tenu à l'atterrissage, fenêtre de bunnyhop sans objet** : la glissade garde la vitesse 30 images, et un saut à n'importe laquelle de ces images part à + 15 %, plafonné à 864. Atterrissage à 864 px/s, saut 20 images plus tard : départ à 864, alors qu'un bunnyhop raté repart vers 540 (critère 17). À trancher avec Hugo.
- **Saut de glissade sans direction** : comme tout saut sans direction, il perd 180 px/s au pas du saut, puis 135 par image en l'air. Il faut tenir la direction du mouvement pour garder les + 15 %.
- **Dash refusé sous la dalle basse** : `dash_refused_at` est enfin rempli par la simulation (son et clignotement gris côté Godot). La recharge n'est pas consommée. Le dash refusé n'est pas gardé en mémoire : il faut le presser de nouveau une fois que la boîte debout passe.
- **Sortie par le haut** : toujours un retour au départ (`TOP_EXIT_RESPAWNS`). On y arrive par sauts muraux le long du bord gauche de l'arène, dont le mur monte jusqu'au haut du cadre (entre les deux murs proches, puis le long du mur de gauche seul), ou par un dash vers le haut près du haut de l'écran.
- **Saut tenu sous un plafond** : il accroche au lieu de buter. La gravité réduite au sommet après une tête contre le plafond (décision de la tâche 5) ne se voit plus que si les 60 images d'accroche sont déjà dépensées.

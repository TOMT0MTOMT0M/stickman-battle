# 0020 — Réglages et remappage des touches (options, spec 008)

- Statut : Accepté par Tom le 21 décembre 2026 pour les touches (points 1 à 7 et zone morte). Couleurs et lisibilité (points 9 et 10) : en attente des réponses T2 et H4 à H6
- Date : 2026-12-21
- Décideurs : Tom (tech lead). Hugo pour ce qui touche au design : les points qui lui reviennent sont listés à la fin, sans réponse.

## Contexte

La première tranche des options (Son et Image) est écrite sur `feat/008-options-son-image` : l'autoload `Reglages` lit et écrit `user://settings.cfg`. Restent les touches, la zone morte, la sensibilité, le daltonisme et la lisibilité.

**Déjà tranché par Hugo, non rediscuté ici** : tout est remappable, Recommencer et Pause compris ; deux actions sur la même touche échangent leurs touches ; bouton « tout réinitialiser » ; AZERTY et QWERTY automatiques, sans réglage (réponses 67 à 69) ; Recommencer = R et Y (50) ; protanopie, deutéranopie et tritanopie changent la palette des joueurs et la teinte du danger, les formes de tête restent en plus (série 2, n° 34) ; une seule teinte de danger à la fois (67) ; Lisibilité dans Image, sons d'alerte renforcés dans Son (n° 33) ; une seule sensibilité pour Flick, OneTap et Arcane (n° 35) ; tout s'applique tout de suite (67).

**Lu dans le code le 21 décembre 2026** (rien n'a été exécuté) :

- `input_reader.rs` et `input.rs` : liaisons en dur, une touche et un bouton par action. À la manette, seuls le stick gauche, A, X, B et la gâchette droite sont lus. Zone morte fixe de 25 %, seuil de gâchette de 0,5.
- **Aucun mouvement de souris n'est lu**, et `StepInput` n'a aucun champ de visée.
- Les menus passent par les actions `ui_*` de Godot, sans lien avec les liaisons du jeu.
- Les couleurs des joueurs sont dans `skeleton.rs`, celles de l'arène dans `main.gd`. Un seul danger est dessiné, la bande annoncée de Last Stand (`#FF5A1F` dans `last_stand_display.rs`, PR 133), et **aucun son d'alerte n'existe**.
- `reglages.gd::looks_valid` rejette tout le fichier pour une seule ligne inconnue.

## Décision

### 1. Principe : une ligne n'apparaît que si elle change quelque chose

Un réglage sans effet dans le jeu du jour n'est ni affiché ni enregistré. Cela retarde la sensibilité, les sons d'alerte et la ligne Recommencer (point 6 et suivants).

### 2. Stockage

- **Même fichier, même autoload.** Deux sections de plus dans `settings.cfg`, une ligne par action :

```ini
[file]
version=1
[keyboard]
jump="key:32"
action="mouse:1"
[gamepad]
jump="button:0"
defense="axis:5"
move="left_stick"
```

- **Touches par position physique** (`physical_keycode`), comme aujourd'hui : ZQSD en AZERTY et WASD en QWERTY sont la même donnée. C'est ce que demande la réponse 69.
- **Des nombres, pas des noms** : ils ne dépendent ni de la langue ni du clavier, et la version de Godot est figée.
- **Version** : absente = 1. Elle ne monte que si le sens d'une clé change ; ajouter un réglage ne la change pas.
- **Fichier abîmé** : une ligne illisible est ignorée seule, au lieu de faire perdre tout le fichier. Un contenu binaire donne toujours les valeurs par défaut.
- **Liaison absente, invalide, réservée ou en double** : réparation, périphérique par périphérique. Les actions sont lues dans un ordre fixe et gardent leur touche si elle est valide et libre. Les autres reçoivent leur touche par défaut si elle est libre, sinon la première touche par défaut libre. Il en reste toujours une, car il y a autant de touches par défaut que d'actions. Si c'est Échap ou Start, Pause la reprend et cède la sienne. Ajouter une action plus tard ne fait donc jamais perdre les réglages d'un joueur.

### 3. Qui lit quoi

| Élément | Rôle |
|---|---|
| `godot/touches.gd` (nouveau, fonctions pures) | Liste des actions, touches par défaut, touches réservées, échange, réparation |
| `Reglages` | Garde les liaisons, les enregistre, signale `changed` |
| `InputReader` (Rust) | Reçoit la table par `set_bindings(keyboard, gamepad) -> bool` et `set_dead_zone(percent)` |
| `main.gd` | Pousse la table au lecteur au démarrage et à chaque changement |
| `MenuRoot` | Lit Pause ; le Parkour lira Recommencer |

- **Le remappage s'arrête à l'accumulateur.** Il change quelle touche alimente quelle commande. `StepInput`, le réseau, les replays et `SIM_VERSION` ne bougent pas : deux joueurs aux touches différentes produisent les mêmes bits.
- `set_bindings` relâche tout (`release_all`), et refuse en bloc une table invalide en gardant la précédente. Sans appel, le lecteur garde les liaisons d'aujourd'hui : les tests existants passent sans modification.
- **Pause et Recommencer ne sont pas dans `StepInput`** (fiches, p. 1). Godot les lit. Sur une gâchette, l'appui est le franchissement de 0,5, une seule fois, comme dans le pont.

### 4. Une touche par action et par périphérique

- **Clavier-souris et manette séparés**, chacun avec **une** touche par action. Un conflit n'existe qu'à l'intérieur d'un même périphérique.
- **Conflit** : échange automatique, avec une ligne qui le dit (« SAUTER a pris E, PARER a pris ESPACE »).
- **Aucune action sans touche** : il n'existe pas de commande « effacer », et un échange laisse toujours une touche à chacune.
- **Déplacement à la manette** : un choix, stick gauche ou croix. Le stick droit reste réservé à la visée (GDD, p. 5).

### 5. Toujours pouvoir revenir en arrière

- **Les touches des menus sont fixes** : flèches, Entrée, Échap, souris, croix, stick, A et B. Le remappage ne touche jamais l'`InputMap`. Une zone morte mal réglée non plus : les menus gardent la leur (0,5).
- **Échap et Start ouvrent toujours le menu de partie**, même si Pause est sur une autre touche. Aucune autre action ne peut les prendre.
- **Seule exception à l'échange** : si Pause est sur Échap (ou Start) et qu'on veut lui donner une touche déjà prise, l'échange donnerait Échap à une action de jeu. La demande est refusée, avec le nom de l'action qui tient la touche.
- **« TOUT RÉINITIALISER » sur la page TOUCHES** remet les deux périphériques et la zone morte. Le bouton RÉINITIALISER de la liste des options ne touche pas aux touches : une configuration ne se perd pas en un clic sans confirmation.

### 6. La page TOUCHES et la capture

- La page montre **les touches du dernier périphérique utilisé**, comme la barre d'aide : le guide interdit de mélanger les deux sur un écran. La zone morte et le choix du déplacement n'apparaissent qu'à la manette.
- La ligne Recommencer n'apparaît qu'avec le Parkour jouable. Sa touche (R, Y) est réservée dans la table dès maintenant.

| Cas pendant la capture | Comportement |
|---|---|
| Début | On attend que tout soit relâché : la touche qui a validé la ligne n'est pas capturée |
| Périphérique | Celui qui a ouvert la capture ; l'autre est ignoré jusqu'à la fin |
| Annuler | Échap ou Start, ou 5 s sans appui (H). Rien ne change |
| Ligne Pause | Échap ou Start lui rendent sa touche par défaut ; seul le délai annule |
| Gâchettes | Capturées au-delà de 0,5, après être repassées au repos |
| Sticks et croix | Ignorés : déplacement et visée |
| Clics gauche, droit, milieu, boutons latéraux | Acceptés |
| Molette | **Refusée** : elle ne se tient pas, et ses rafales d'appuis faciliteraient le bunnyhop et le martèlement |
| Touches réservées | F1 à F12 (développement, plein écran, capture Steam), Tab (Maj + Tab ouvre Steam), Alt, Windows, touches de verrouillage, Impr. écran, bouton Guide : son d'erreur et une ligne, la capture continue |
| Touche sans position physique | Refusée de la même façon |
| Manette débranchée, fenêtre qui perd le focus | Annulation |

L'événement capturé est consommé dans `_input` avant `MenuRoot` : sinon le clic droit fermerait la page. Maj gauche et droite restent une seule touche.

### 7. Les noms des touches

- **Une seule fonction** rend le nom d'une liaison, pour la page, la future page de règles et les invites en jeu.
- **Clavier** : la lettre du clavier du joueur, par `DisplayServer.keyboard_get_label_from_physical` (**à vérifier par la tâche**, y compris en `--headless`). Espace, Maj, Entrée, flèches et clics viennent du catalogue, donc se traduisent.
- **Manette** : noms Xbox, ou PlayStation si le nom de la manette le dit. Steam Input peut présenter toute manette comme une Xbox : les noms Xbox s'affichent alors.
- **La barre d'aide des menus ne change pas** : ses touches sont fixes. Aucun texte n'affiche encore de touche en jeu. Les icônes de Kenney remplaceront plus tard le dessin de `menu_key_cap.gd`, sans changer cette fonction.

### 8. Zone morte et sensibilité

| Réglage | Aujourd'hui | Dans les jeux de visée |
|---|---|---|
| **Zone morte** (10 à 60 %, pas de 5, 25 % par défaut) (H) | Réel mais limité : elle dit à partir de quand le stick compte. Pas de vitesse analogique, donc elle ne change ni la vitesse ni les 8 directions. Basse, le stick répond un peu plus tôt ; haute, elle masque un stick usé | Même réglage pour le stick droit |
| **Sensibilité de la souris** | **Aucun effet : rien ne lit le mouvement de la souris** | Flick d'abord, puis OneTap et Arcane |

- **La sensibilité n'est ni affichée ni enregistrée avant Flick.** Un curseur sans effet ferait croire à un bug.
- **Règle posée d'avance** : la sensibilité s'appliquera dans le pont, avant la simulation, qui recevra une visée en entiers. Un replay ne dépendra donc jamais du réglage. Le format de cette visée demande son propre ADR : il ne reste que 4 bits libres dans l'entrée compacte (ADR 0013).
- Le convertisseur CS ou Valorant attend le même moment : ces jeux règlent un angle de caméra, alors que Flick a une vue fixe. L'équivalence est un choix à faire avec le jeu sous les yeux.

### 9. Couleurs : daltonisme et danger

- **Une seule source par rôle.** `palette.rs` (Rust, testable) contient les tables : 8 couleurs de joueurs et teintes de danger par mode. `godot/apparence.gd` donne au dessin la couleur d'un **rôle** (joueur n, membre éloigné, danger, objectif, sol, fond), selon les réglages poussés par `Reglages`. Aucun script de dessin ne garde sa propre couleur.
- **ADR 0005 respecté** : sans mode daltonien, la palette est exactement la sienne. Dans un mode, la couleur n garde son numéro et sa forme de tête ; seule sa teinte change.
- **« Une couleur = un sens » devient un test**, pour chaque mode et chaque teinte proposée, sous la simulation de ce mode : le danger reste distinct de chaque joueur et du jaune ; deux joueurs trop proches n'ont jamais la même forme de tête. Une teinte qui échoue n'est pas proposée dans ce mode. Le danger garde en plus sa forme à lui (ADR 0005, point 4). L'interface est grise et blanche : elle ne peut entrer en conflit avec aucune teinte.
- **Teinte du danger** : « automatique » (celle du mode) par défaut, ou une teinte de la liste. Une seule est active, partout. Le jaune des objectifs ne change jamais. La ligne peut donc apparaître dès cette tranche, puisque Last Stand dessine sa bande.
- **Affichage local** : ni la simulation, ni le réseau, ni les replays ne connaissent ces réglages.

### 10. Lisibilité et sons d'alerte

- **Épaisseur des traits** : un facteur appliqué au tracé seulement. Le squelette, les poses et la boîte ne bougent pas. Plafond : 5,7 px de simulation, soit 7,7 px à l'écran (5,85 aujourd'hui). Au-delà, le trait devient plus long que le cou et la tête se colle aux épaules. À ce plafond, le dessin dépasse la boîte de 0,7 px de simulation par côté.
- **Fond clair** : un second jeu de rôles, pas une couleur changée seule. Le GDD (p. 2) le prévoit : sur fond clair, sols et plateformes passent au noir. Lame, flash de touche et textes de jeu, clairs aujourd'hui, doivent s'inverser aussi. Recommandation : l'arène, ses bandes et le HUD de jeu ; les menus restent sombres.
- **Sons d'alerte renforcés** : un bus `Alertes` sous `Effets`, monté de quelques dB par l'option. Jamais un son de plus : tout le monde reçoit la même information (GDD, p. 5). La ligne apparaît avec le premier son qui annonce un danger.

## Alternatives écartées

| # | Écarté | Ce qu'on perd |
|---|---|---|
| 2 | Un fichier à part pour les touches | Un fichier abîmé n'emporterait pas l'autre. L'oubli ligne par ligne donne la même protection, sans second chemin de lecture |
| 2 | Touches par caractère | « Z » resterait Z en changeant de clavier. Mais ZQSD casserait en QWERTY, contre la réponse 69 |
| 2 | Tout remettre par défaut au premier défaut | Du code plus simple. Mais une action ajoutée plus tard effacerait les réglages de tous |
| 3 | Actions de l'`InputMap` lues par le pont | L'outil prévu par Godot. Mais la manette active, la fusion des deux Maj et le stick appliqué une fois par image lisent les événements bruts : il faudrait les réécrire, et un remappage pourrait casser les menus |
| 3 | Traduire les événements dans Godot avant le pont | Aucun Rust à changer. Mais deux lecteurs d'entrées à garder d'accord, et un risque de latence |
| 4 | Deux touches par action | Flèches **et** ZQSD, ou saut sur deux touches. Mais il faut des cases vides, une commande « effacer » et une règle contre l'action sans touche. Une seconde touche pourra s'ajouter au format sans le casser |
| 4 | Refuser un conflit, ou avertir | Aucune surprise. Tranché par Hugo : échange |
| 5 | Laisser remapper les menus | Tout serait vraiment au choix. Mais on pourrait s'enfermer dehors, et la barre d'aide devrait suivre |
| 6 | Deux colonnes, clavier et manette | Tout voir d'un coup. Mais deux jeux d'icônes sur un écran, interdit par le guide |
| 6 | Accepter la molette pour les actions brèves | Une habitude de joueurs de CS. Mais un avantage réel au bunnyhop, contre « le skill décide » |
| 8 | Afficher la sensibilité grisée « bientôt » | La liste de Hugo serait complète dès maintenant. Mais une ligne morte dans un menu fini |
| 9 | Un filtre de couleur sur tout l'écran | Un seul shader, aucune palette à choisir. Mais il change aussi le blanc et le danger, et ne garantit aucun écart entre joueurs |
| 9 | Couleurs lues directement dans chaque script | Aucun fichier de plus. Mais un rôle oublié garderait l'ancienne teinte : deux couleurs pour un sens |
| 10 | Épaissir le squelette lui-même | Un dessin qui resterait dans la boîte. Mais toutes les poses, réglées au pixel, seraient à refaire |

## Conséquences

- **Facile** : ajouter une action ou un réglage ; tester la réparation et l'échange sans fenêtre ; garder réseau et replays intacts.
- **Difficile** : `main.gd`, les HUD et `stickman_draw.gd` passent tous par `apparence.gd`, et tout nouveau dessin devra le faire aussi.
- **Risque accepté** : la touche par défaut d'une action peut différer de celle d'un ami. Les textes doivent donc toujours demander le nom de la touche, jamais l'écrire en dur.
- **Risque accepté** : en vocal, « le bleu » peut ne pas être bleu chez un joueur en mode daltonien.
- **Risque accepté** : un build plus ancien qui réécrit `settings.cfg` efface les lignes qu'il ne connaît pas.
- L'ADR 0005 sera complété par les palettes des trois modes quand Hugo les aura validées. L'ADR 0018 (point 8) reste vrai pour les menus.

## Questions ouvertes

Pour Tom :

- **T1.** Une seule touche par action et par périphérique suffit-elle pour cette version ? **Tom, 21/12 : oui.**
- **T2.** Acceptes-tu que l'option « traits épais » fasse dépasser le dessin de 0,7 px de simulation au plus, Sabre compris (écart aux ADR 0003 et 0019) ?

Pour Hugo :

- **H1.** Molette refusée comme touche de jeu : d'accord ?
- **H2.** Échap et Start ouvrent toujours le menu, même si Pause est ailleurs, avec la seule exception à l'échange décrite au point 5 : d'accord ?
- **H3.** Sensibilité et sons d'alerte restent cachés tant qu'ils ne changent rien : d'accord ?
- **H4.** Couleurs des trois modes et teintes de danger : à choisir sur captures simulées.
- **H5.** Épaisseurs proposées : lesquelles, sous le plafond de 7,7 px à l'écran ?
- **H6.** Fond clair : l'arène seule, ou les menus aussi ? Quelle teinte ?

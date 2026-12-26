# 0018 — Écrans, pile, thème et catalogue de textes (menus, spec 008)

- Statut : Proposé (écrit en autonomie le 19 décembre 2026 ; relecture complète mise de côté par Tom le 19 décembre 2026, seule T-A est tranchée)
- Date : 2026-12-19
- Décideurs : Tom (tech lead). Hugo pour ce qui touche au contenu et à l'apparence : cet ADR ne décide ni l'un ni l'autre (textes finaux, mise en page, sons, transitions, logo, liste et parcours des écrans). Hugo a répondu le 20/12/2026 (réponses 53 à 73 de `reponses-hugo-104.md`) : voir « Décisions de Hugo (20/12/2026) » après les alternatives.

## Contexte

La spec 008 (`docs/specs/008-menus-et-navigation.md`, piste technique, tâches 1 à 12) veut un squelette d'interface qui marche à la manette, au clavier et à la souris : une pile d'écrans avec retour, un thème unique, un catalogue de textes, et un écran de lancement provisoire qui remplace les arguments de ligne de commande. Tom a fixé six choix de départ, réversibles : `main.tscn` reste la scène principale du projet ; le menu ne s'ouvre qu'avec `--menu` ; sans cet argument rien ne change et les tests existants passent sans modification ; la CI n'est pas touchée ; police de repli de Godot, barre d'aide en texte ; interface dans la zone 16:9 ; catalogue de Godot, français seul ; captures dans `docs/menus/`.

Lu dans le code le 19 décembre 2026 (rien n'a été exécuté, aucune commande lancée) :

- **Scène principale.** `godot/project.godot` : `run/main_scene="res://main.tscn"`, `config/features` à `4.7`, base 1920 × 1080, `canvas_items` + `expand`, plein écran (`window/size/mode=3`). Aucune section `[input]`, `[autoload]` ni `[internationalization]`. `godot/main.tscn` : `Main` (Node2D, `main.gd`), `InputReader`, `Camera2D`, `BandsLayer` (couche 10), `ErrorLayer` (couche 20, `ErrorLabel`). Le HUD (couche 15) est créé dans `main.gd::_ready`. Aucun `class_name` dans `godot/` : les scripts se chargent par `preload` (`main.gd`, lignes 30 à 34).
- **Lancement par arguments.** `main.gd::_ready` crée la partie locale (`_start_game(0)`), puis lit `OS.get_cmdline_user_args()` : `--box`, `--track`, `_start_duel_from_arguments`, `_start_room_from_arguments`, `_choose_anim_kit_from_arguments`, `_configure_report_from_arguments`, `--provoke-panic`. Chaque lancement appelle directement une méthode du pont (`_sim.start`, `start_duel_udp`, `start_duel_steam`, `start_room_udp`, `start_room_steam`) puis écrit ses propres textes (`_duel_refused`, `_room_refused`, `_show_notice`, `_steam_label`). `var _sim := SimDisplay.new()` est une valeur initiale de champ : la scène de partie possède son `SimDisplay`.
- **Tests.** Onze des 14 scripts du critère 24 de la spec instancient `res://main.tscn`, l'ajoutent à `root` et lisent ses champs. `duel_udp_test.gd` lit `main._sim`, `main._notice_label`, et appelle `main._start_duel_from_arguments(PackedStringArray(...))` (lignes 183 à 213). `godot-smoke.sh` lance `run --quit-after 10`, option du moteur : elle charge la scène principale sans argument d'utilisateur.
- **Pont.** `SimDisplay` (`display.rs`) rend un dictionnaire par lancement. `start_duel_udp`, `start_room_udp` : `ok`, `message`. `start_duel_steam`, `start_room_steam` : en plus `duel` et `steam_id` ; `ok` vrai avec `duel` faux veut dire « identifiant rendu, aucune partie » (`steam_outcome`, `duel_steam.rs::start_with`). Un refus ne touche à rien : `duel.rs::start_udp` lit les arguments, appelle `host.online_refusal()`, puis lie le socket, et ne confie la session à l'hôte qu'à la fin. Un `SimDisplay` neuf lance une partie en ligne sans partie locale d'abord (`duel_udp_test.gd`, lignes 251 à 259) et `toggle_sabre` sur un hôte vide lance un Sabre (`host.rs::toggle_sabre`, `unwrap_or_else`). `Host::start` refuse de remplacer une partie en ligne qui n'est pas dans un état final.
- **Fin et relevé.** Le crate `sb_godot` n'a ni `Drop`, ni `static`, ni thread : une session tombe avec le `SimDisplay` qui la possède. `write_report_on_exit` (`display.rs`) n'écrit rien si `final_written()` (`report.rs::ReportPlan`) : une seule écriture. `main.gd::_notification(NOTIFICATION_WM_CLOSE_REQUEST)` l'appelle ; rien ne l'appelle quand la scène est libérée. Le commentaire de `duel_udp_test.gd` (lignes 241 à 244) dit qu'un ancien hôte libéré libère son socket ; ce n'est pas un test de ce fait.
- **États finals.** `OnlineStatus::is_final` : `Disconnected`, `Desynchronized`, `Failed`. `online_loop.rs` (lignes 490 à 497) pose `failure` pour les deux derniers via `online_texts::error_text_for`, qui rend `None` pour `Disconnected`. `SimDisplay::update` rend alors faux et `main.gd::_stop_on_crash` affiche l'écran d'erreur « Relancez le jeu » et pose `_crashed`. Une panique de la session met aussi l'état à `Failed` (`abort`, ligne 514) : `online_status` ne distingue pas une panique d'une erreur réseau. **Conséquence : le critère 31 de la spec (HUD conservé et invite de retour pour `desynchronized` et `failed`) n'est pas ce que le code fait aujourd'hui ; seul `disconnected` le fait.** Voir question T-A.
- **Entrées.** `input_reader.rs::InputReader` lit les événements bruts dans `input` et ne marque rien comme traité. Il a un drapeau `focused` (faux entre perte et retour du focus, `release_all()` à la perte) et ne lit que Z/Q/S/D par position, Espace, Maj, clic gauche et droit, A, X, B, stick gauche, gâchette droite. Échap, Entrée et Start ne lui servent à rien ; Espace, A et B servent au jeu et à `ui_accept` ou `ui_cancel`. `input.rs::release_all` vide aussi les appuis en attente.
- **Touches de développement.** `main.gd::_input` lit F1 à F7 et F11 sans condition.

Mécanismes de Godot 4.7 que je ne connais que de mémoire (aucun n'a été essayé ici) : marqués **« à vérifier par la tâche »** dans le texte.

## Décision

### 1. Écrans, pile, liste unique

- **Une scène par écran, une pile, une liste.** Tout vit sous `godot/menus/` :

| Fichier | Rôle |
|---|---|
| `menus/menu_root.tscn` + `menu_root.gd` | Racine de l'interface (`MenuRoot`). Possède la pile, le thème, la barre d'aide, la scène de partie quand il y en a une. Scène courante en mode `--menu`. |
| `menus/menu_stack.gd` | La pile (`MenuStack`, un `Node`). Testable sans la racine. |
| `menus/menu_screen.gd` | Classe de base d'un écran (`MenuScreen`, `extends Control`). |
| `menus/menu_screens.gd` | **La liste unique** : `const LIST := {&"launch": "res://menus/screens/launch_screen.tscn", ...}` et `const ROOT := &"launch"`. |
| `menus/screens/*.tscn` + `.gd` | Les écrans. **Seul dossier d'écrans** : tout `.tscn` qui y est doit être dans `LIST`, tout chemin de `LIST` doit exister (critère 2). |
| `menus/menu_theme.gd`, `menus/menu_text.gd`, `menus/input_source.gd` | Voir points 5, 6 et 8. |
| `godot/launch.gd` | Fonctions de lancement partagées (point 3). Hors de `menus/` : `main.gd` s'en sert aussi. |

  Pas de `class_name`, comme le reste du dépôt : `const MenuStack := preload("res://menus/menu_stack.gd")`, et un écran fait `extends "res://menus/menu_screen.gd"`. Chaque nouveau script reçoit son `.gd.uid` à l'import de Godot : à committer avec lui, comme les existants.
- **Contrat minimal d'un écran** (`MenuScreen`) :

```gdscript
var screen_id: StringName            # la clé de LIST, posée par la pile avant add_child
var menu: Node                       # la MenuRoot, posée par la pile : menu.push(id, params), menu.pop(),
                                     # menu.start_game(sim, launch), menu.leave_game()
func setup(params: Dictionary) -> void:   # appelé avant add_child ; {} doit toujours marcher
func initial_focus() -> Control:          # le contrôle focalisé à l'ouverture ; jamais null (critère 4)
```

  Un écran n'implémente pas « retour » : c'est la pile. Il ne connaît pas la pile : il passe par `menu`.
- **La pile** (`MenuStack`) : `push(id, params := {}) -> Control`, `push_scene(id, packed, params := {})` (pour les tests : écrans de fabrication), `pop() -> bool` (faux s'il ne reste que la racine ou rien), `top()`, `depth()`, `ids()`, `reset()` (vide tout, libère tout), `signal changed`.
  - `push` : mémorise le contrôle qui a le focus dans l'écran du dessus (`get_viewport().gui_get_focus_owner()`), le **masque** (`visible = false`), instancie le nouveau, appelle `setup`, l'ajoute, puis `initial_focus().grab_focus()` (après l'entrée dans l'arbre).
  - `pop` : `queue_free()` du dessus, ré-affiche le précédent, redonne le focus au contrôle mémorisé s'il est encore visible et actif, sinon à `initial_focus()`.
  - Retour : `MenuStack._unhandled_input` ferme l'écran du dessus sur `ui_cancel` (appui, sans répétition : `is_action_pressed` ignore `echo` par défaut). Un seul endroit.
  - Bords de liste : un seul réglage `const WRAP_FOCUS := <valeur>` lu par la racine et appliqué à tous les `focus_neighbor_*` des conteneurs (critère 7). **Valeur : vrai, les listes bouclent (Hugo, 20/12, réponse 55)** ; le code ne fait que lire la constante.
- **Pas de pause décidée côté Godot.** Quand un écran est ouvert au-dessus d'une partie, la scène de partie continue de tourner (GDD p. 4). La pile ne masque que des écrans, jamais la scène de partie. Depuis la tâche 19 (Hugo, 20/12, réponse 57), Godot dit seulement au pont qu'un menu est ouvert (`SimDisplay.set_menu_open`) et le pont décide : hors ligne il n'avance plus de pas (le replay n'en voit rien), en ligne il continue.
- **Où se dessine l'interface.** `MenuRoot` met tout sous un `CanvasLayer` de **couche 16** (au-dessus du HUD, couche 15, et des bandes, couche 10 ; sous l'écran d'erreur, couche 20) : sans cela la `Camera2D` de `main.tscn` déplacerait et zoomerait les contrôles (**à vérifier par la tâche 2**). Sous ce calque : un fond plein (affiché seulement quand il n'y a pas de partie) et un `Control` `UiRoot` de 1920 × 1080 centré (même taille que `bands.gd::zone_size`, critère 19 et choix T5), qui porte le thème.

### 2. Aiguillage du démarrage

- **`main.tscn` reste la scène principale.** `main.gd` est le seul à lire `--menu`. Au début de `_ready`, avant toute création :

```gdscript
var _adopted := false                      # vrai si le menu a posé un SimDisplay (point 3)
func _wants_menu(args: PackedStringArray) -> bool   # "--menu" présent, ET aucun de --duel, --room, --track, --box ?
```

  Si `_wants_menu(OS.get_cmdline_user_args())` est vrai et que la scène n'est pas adoptée : `set_process(false)`, `set_process_input(false)`, `get_tree().change_scene_to_file.call_deferred("res://menus/menu_root.tscn")`, `return`. Sinon `_ready` suit son cours, inchangé. Les tests prennent `args` en paramètre, comme `_start_duel_from_arguments` : ils n'ont pas à toucher la ligne de commande.
- **Précédence proposée** (cas non décidé par la spec) : `--menu` avec `--duel` ou `--room` ou `--track` → les arguments de lancement gagnent, le menu ne s'ouvre pas, une ligne le dit dans la sortie (`print`). Les arguments de réglage (`--report-file`, `--quit-after`, `--anim-kit`, `--box`, `--provoke-panic`) restent valables avec `--menu` : la scène de partie lancée par le menu les lit elle-même dans son `_ready`.
- **Sans `--menu`**, `_wants_menu` rend faux et rien d'autre ne change : mêmes lignes, même ordre, mêmes messages. Les 14 scripts n'en savent rien. **Aucune ligne de `project.godot` ne change** (pas d'autoload, pas de scène principale, pas de réglage de langue : tout se fait par code).
- **Cohabitation.** En mode menu, `MenuRoot` est la scène courante ; il instancie `main.tscn` en enfant (nœud `GameHost`) quand une partie démarre, et le libère au retour. La scène de partie lancée ainsi est « adoptée » (point 3) : `_wants_menu` vaut faux pour elle.
- **Touches F1 à F7.** `main.gd` gagne `var keys_enabled := true`, et `_input` commence par `if not keys_enabled and event.physical_keycode != KEY_F11: return` pour les touches clavier. **F11** : traité par `main.gd` quand une scène de partie existe, par `MenuRoot` sinon (jamais les deux : il basculerait deux fois).

### 3. Passage du `SimDisplay`

- **L'écran de lancement possède un `SimDisplay` neuf par essai**, appelle la fonction de lancement du mode, et **n'entre en partie que si `Launch.started(result)`**. Sur un refus : le dictionnaire du pont est affiché tel quel (`result["message"]`, aucune réécriture ni traduction), le focus revient sur le bouton, le `SimDisplay` est jeté (refus = hôte non touché, aucun socket lié : `duel.rs::start_udp`). Rien n'est à moitié lancé.
- **Succès** : l'écran appelle `menu.start_game(sim, result)` puis **lâche sa référence** (`sim = null`). `MenuRoot.start_game` vide la pile (`reset()`), instancie `res://main.tscn`, appelle `adopt_display(sim, result)` **avant** `add_child`, l'ajoute à `GameHost`, masque le fond, garde `sim` pour lire l'état.
- **Ce qui change dans `main.gd`** (tout le reste est intact : champs, noms, textes, ordre) :
  1. `adopt_display(display: SimDisplay, launch: Dictionary)` : pose `_sim = display`, `_adopted = true`, garde `launch`.
  2. `_ready`, en mode adopté : saute `_start_game(0)`, `--track`, `_start_duel_from_arguments` et `_start_room_from_arguments` (la partie est déjà lancée ; `_start_game(0)` ferait refuser `host.start` sur une partie en ligne) ; fait `_after_new_game()`, montre `launch["message"]` en avis et dans la sortie, remplit `_steam_label` si `launch.get("steam_id", "")` n'est pas vide ; garde `--box`, `_choose_anim_kit_from_arguments`, `_configure_report_from_arguments`, `--provoke-panic`.
  3. Les cinq appels directs au pont deviennent des appels à `Launch` (ci-dessous). Les textes de refus, `print`, `printerr`, `push_error` ne changent pas d'un caractère : critère 23, et les tests existants lisent `_notice_label.text`. (Complément du 25 décembre 2026 : une partie en ligne refusée par argument n'ouvre plus d'arène et son message change, spec 003, critère 59.)
  4. `_wants_menu`, `keys_enabled` (point 2).
- **`godot/launch.gd`** (fonctions statiques, chacune appelle **une** méthode du pont, rend son dictionnaire sans le toucher ; les textes sont ceux de la ligne de commande, bruts, aucun contrôle en GDScript) :

```gdscript
static func sandbox(sim: SimDisplay, arena: int) -> Dictionary    # sim.start(1, 1, arena) ; {ok, message}, message vide si ok,
                                                                    # sinon le texte actuel de push_error de main.gd
static func sabre_local(sim: SimDisplay) -> Dictionary             # sim.toggle_sabre()
static func duel_udp(sim, slot: String, local: String, peer: String) -> Dictionary    # args seulement (question T7)
static func duel_steam(sim, peer: String) -> Dictionary            # {ok, message, duel, steam_id}
static func room_udp(sim, slot: String, local: String, peers: String) -> Dictionary
static func room_steam(sim, ids: String, ids_file: String) -> Dictionary
static func started(result: Dictionary) -> bool                    # result["ok"] and result.get("duel", true)
```

  Les arguments de `main.gd` (`_argument(args, "slot")`, chaîne vide si absent) et l'écran donnent les mêmes chaînes à la même fonction : le test de parité du critère 22 compare les deux dictionnaires.
- **Le pont ne change pas** pour ce point. Les refus du pont citent la ligne de commande (« --peer=… ») : ils s'affichent quand même tels quels (critère 25) ; les réécrire est hors périmètre.
- **Steam** : `started` lit `duel`, donc une demande d'identifiant seule (`ok` vrai, `duel` faux) n'entre pas en partie. Pour l'afficher et le copier (critère 26), l'écran garde `result["steam_id"]` et le `SimDisplay` jusqu'à un vrai lancement ou jusqu'à sa fermeture. Aucun appel Steam à l'ouverture d'un écran : seul un bouton appelle `Launch.duel_steam` ou `room_steam`.

### 4. Isolement des entrées

- **Un seul changement du pont : `InputReader.set_suspended(bool)`** (`crates/sb_godot/src/input_reader.rs`, environ 10 lignes). Un champ `suspended`, distinct de `focused` (un retour de focus de la fenêtre ne doit pas le lever) ; `input` ne lit que si `focused && !suspended` ; passer à vrai appelle `acc.release_all()` (la même règle que la perte de focus : tout relâché, appuis en attente compris). Pas de règle de jeu ajoutée.
- **Qui l'appelle** : `MenuRoot`, et personne d'autre, à chaque `changed` de la pile : `reader.set_suspended(not stack.is_empty())` et `game.keys_enabled = stack.is_empty()`. L'isolement est donc une fonction d'une seule condition (« un écran est ouvert »), qui vaut aussi pour l'invite de fin de partie.
- **Pas d'entrée fantôme** : à l'ouverture, tout est relâché ; pendant, les événements sont ignorés ; à la fermeture, rien n'est enfoncé. Une touche tenue pendant tout le menu demande un nouvel appui (règle existante de la perte de focus, spec : cas limite « Fenêtre qui perd le focus »). Pendant le menu, `SimDisplay::update` reçoit une entrée vide : la partie continue (en ligne, elle n'attend personne). Le stickman reste immobile pendant le menu (Hugo, 20/12, réponse 57) : c'est ce que donne l'entrée vide. Hugo (2e série, n° 39, A) : en ligne il ne reçoit plus de commandes, mais sa chute continue : c'est bien l'entrée vide, sans geler la simulation.
- **Répétitions** : `MenuRoot._input` avale (`set_input_as_handled`) les événements clavier `echo` de `ui_accept` et `ui_cancel` pendant qu'un écran est ouvert ; la manette n'en a pas. Les flèches gardent le comportement de Godot (répétition dans une liste). Critère 8 lu ainsi : question T-D.
- **Ouverture du menu de partie** : `MenuRoot._unhandled_input`, quand la pile est vide, qu'une partie existe et que `sim.failure_message()` est vide : Échap (clavier) ou Start (`JOY_BUTTON_START`, manette ; B et A servent au jeu et ne conviennent pas) ouvre l'écran `in_game`, puis `set_input_as_handled()` pour que le même événement ne ferme pas ce qu'il vient d'ouvrir. Start comme ouverture à la manette : question T-C.

### 5. Thème

- **Un script, pas un `.tres`** : `menus/menu_theme.gd`, `static func build() -> Theme`. Les couleurs sont des constantes en hexadécimal comme dans `main.gd` :

| Rôle (provisoire) | Couleur |
|---|---|
| Fond | #1E2230 |
| Texte | #F2F2F2 |
| Texte atténué | #8A90A0 |
| Désactivé | #505668 |
| Repères, bordures | #394058 |
| Survol, appui | #D9DEE8 |
| Sélection | blanc pur |

  Ce sont les sept couleurs d'interface déjà dans le code (`main.gd`, `online_hud.gd`) : aucune nouvelle couleur, aucune couleur de joueur (ADR 0005) dans le thème, rien de rouge-orangé ni de jaune. L'affectation des rôles est un point de départ ; Hugo la change en modifiant ce seul fichier. Il a décidé que la même règle de sélection vaut partout (réponse 61).
- **Appliqué une fois**, à `UiRoot` (`theme = MenuTheme.build()`), jamais ailleurs. Les écrans ne contiennent ni `theme_override_*` ni `add_theme_*_override` (critère 14) : le test balaie les `.tscn` et `.gd` de `menus/screens/`. Le rendu de la sélection (plus grande, blanc pur, barre épaisse à gauche) passe par des variations de type du thème : le détail est la tâche 3 et les captures, le rendu final se règle aux captures (règle commune à tous les contrôles, Hugo, réponse 61).
- **Test de palette** (tâche 3) : parcourt le thème (`get_color_type_list` et `get_color_list`, les `StyleBoxFlat` : `bg_color`, `border_color`, les constantes de couleur d'icône ; **API à vérifier par la tâche**) et exige chaque couleur, canal alpha ignoré, dans la liste du test (les sept ci-dessus) ; teinte HSV de 340° à 65° avec saturation d'au moins 25 % : échec ; styles « focus » différent de « normal » et de « désactivé » pour bouton, case, sélecteur, champ, liste.
- **Police** : `default_font = ThemeDB.fallback_font` et une taille par défaut écrite une fois dans `build()` (explicite, pour que le test désigne une police). Aucun fichier de police. Le test exige `has_char` pour é è ê à ç œ ñ ¿ ¡ (critère 18). Ⓐ et Ⓑ ne sont pas utilisés : barre d'aide en texte (point 8).

### 6. Catalogue de textes

- **Format : `.po`**, `menus/text/menu_fr.po`, **chargé par le code** (`MenuText.install()` : `TranslationServer.add_translation(load(...))`, puis `TranslationServer.set_locale("fr")`, ce qui évite aussi qu'un système en anglais affiche les clés). Aucun changement de `project.godot` et aucune étape d'import. **Chargement d'un `.po` sans import, `#.` toléré dans le fichier, traduction automatique du `text` des contrôles : à vérifier par la tâche 4.**
- **Clés** : `MAJUSCULES_AVEC_TIRETS_BAS`, préfixées par l'écran : `LAUNCH_SANDBOX`, `DUEL_STEAM_PEER_LABEL`, `COMMON_BACK`, `HELP_KEYBOARD`, `HELP_GAMEPAD`. Les scènes ne contiennent que des clés dans `text`, `placeholder_text`, `tooltip_text` ; les scripts n'appellent que `tr(&"CLÉ")` (critère 20) : le test balaie les fichiers et exige que chaque clé trouvée soit dans le catalogue.
- **Marque « provisoire »** : le commentaire d'extraction `#. PROVISOIRE` juste avant l'entrée ; le test lit le `.po` comme du texte et imprime la liste des entrées marquées (ce que Hugo doit remplacer). La marque reste jusqu'à ce que Hugo valide le texte (2e série, n° 40, A). Quand Hugo valide un texte, la ligne `#. PROVISOIRE` disparaît ; la clé et les écrans ne bougent pas.
- **Catalogue de test** (critère 21) : une `Translation` créée dans le test (locale `xx`), ajoutée au `TranslationServer`, avec une autre valeur pour une clé : le libellé change sans toucher l'écran.
- **Hors catalogue** : les messages du pont (refus, relevé) sont du texte français fabriqué en Rust, affiché tel quel ; ils ne seront pas traduits par ce catalogue. Le `Label` qui les montre coupe la traduction automatique (`auto_translate_mode` : **à vérifier par la tâche 7**) pour qu'un message ne soit jamais pris pour une clé.

### 7. Cycle de vie de la partie

- **Quitter = libérer la scène de partie**, pas une fonction du pont. `MenuRoot.leave_game()`, dans cet ordre :
  1. `sim.write_report_on_exit()` (existant : écrit le relevé d'un groupe une seule fois, rien ailleurs), et on imprime son `message` s'il n'est pas vide, comme `main.gd::_write_report_on_exit` ;
  2. `stack.reset()` ;
  3. `game.queue_free()`, puis `game = null` et `sim = null` : la dernière référence au `SimDisplay` tombe avec les nœuds (`main.gd` et ses deux HUD le tiennent), donc l'hôte, la session et le socket ;
  4. `stack.push(MenuScreens.ROOT)` : la racine, avec son focus initial.
- **Ce qui doit être prouvé par test** (tâche 9, `menu_return_test.gd`, deux hôtes UDP dans le processus, comme `duel_udp_test.gd`) : le relevé est écrit **une fois** (fichier présent, jamais deux écritures) ; **le socket est libre** après deux images (relancer sur la même adresse réussit) ; l'autre hôte passe à `interrupted` en un nombre d'images borné ; un autre mode se lance dans le même processus (local, puis UDP) ; après un `leave_game`, plus aucun nœud de la scène de partie n'est dans l'arbre. Après avoir libéré une scène qui a joué un son, laisser passer une trentaine d'images avant de quitter, comme `duel_udp_test.gd` (lignes 374 à 379) : sinon Godot signale à la sortie un flux audio perdu, que `godot-smoke.sh` lit comme un avertissement.
- **Ce qui ne peut être essayé qu'à la main** : quitter une partie Steam puis en relancer une dans le même processus. Un seul client Steam par processus (ADR 0012), créé par `real::init` à chaque lancement et relâché avec la session : jamais démontré (T9 de la spec). Aucun test automatique n'appelle Steam.
- **Fin d'une partie en ligne** : `MenuRoot` lit `sim.online_status()` et `sim.failure_message()` à chaque image, sur un objet quelconque qui répond à ces deux méthodes (donc un faux dans le test). État `disconnected` : une fois, l'écran `game_over` s'ouvre (invite provisoire, un bouton « Retour au menu » qui appelle `leave_game()`, sans fond plein : le HUD en ligne reste lisible). `desynchronized` et `failed` : l'écran d'erreur existant reste, et la même invite « Retour au menu » s'y ajoute (réponse de Tom à T-A, 19 décembre 2026).
- **Panique** (message d'échec sans état `desynchronized` ni `failed`) : `failure_message()` non vide → l'écran d'erreur de `main.gd` reste, le menu de partie ne s'ouvre pas (Échap sans effet) et, s'il était ouvert, la pile est vidée. Aucune nouvelle partie dans le processus (ADR 0002).

### 8. Dernier périphérique et barre d'aide

- **Une seule source** : `menus/input_source.gd`, un `Node` enfant de `MenuRoot`, lit **tous** les événements dans `_input` (donc avant que l'interface ne les consomme). `last: StringName` vaut `&"keyboard_mouse"` (touche, bouton ou mouvement de souris) ou `&"gamepad"` (bouton de manette, ou axe au-delà de 0,5 en valeur absolue) ; `signal changed(device)`. Valeur avant tout événement : clavier-souris (provisoire). Deux événements dans la même image : le dernier gagne.
- **Barre d'aide** : un `Label` de `MenuRoot`, visible seulement quand la pile n'est pas vide (critère 13 : rien en permanence sur l'aire de jeu), qui montre `HELP_KEYBOARD` ou `HELP_GAMEPAD` du catalogue, jamais les deux. Les noms sont écrits en toutes lettres dans le catalogue (« ENTRÉE valider », « A valider »), sans icône pour l'instant (le pack gratuit de Kenney les fournira, Hugo, 20/12, réponse 62) ; le test vérifie qu'ils correspondent aux liaisons de l'`InputMap` (Entrée dans `ui_accept`, Échap dans `ui_cancel`, A et B de la manette), lues et non supposées (critère 9).

## Décisions de Hugo (20/12/2026)

Ce que les réponses de Hugo changent pour cet ADR (aucune ne remet en cause la pile, le thème ni le catalogue) :

- **Textes (réponses 60 et 73).** Les 38 textes provisoires de `menu_fr.po` sont gardés comme base. Claude écrit les textes définitifs (tutoiement, court, un peu fun), Hugo les valide, Claude traduit en anglais et en espagnol, des potes relisent avant le Playtest. La marque `#. PROVISOIRE` disparaît à la validation d'un texte (point 6) ; la clé et les écrans ne bougent pas. Le catalogue `.po` accueillera `menu_en.po` et `menu_es.po` sans changer les écrans (critère 21 de la spec).
- **Langue (réponse 66).** Le drapeau n'est que sur le menu principal et la langue est détectée via Steam : `MenuText.install()` ne force plus `set_locale("fr")` quand ce choix sera codé ; si Steam renvoie une langue hors FR, EN, ES, le jeu se met en anglais (2e série, n° 36, A). Aujourd'hui (français seul) il reste inchangé.
- **Sons (réponse 63).** Tic (naviguer), clac (valider), tic grave (revenir), bzz (erreur) : des événements de la pile (navigation, validation, retour, refus), jouables depuis `MenuRoot` sans toucher aux écrans. Musique : 3 ou 4 propositions de Claude, Hugo choisit ; budget de 30 € au plus pour les sons et la musique, mais ressources gratuites pour l'instant (2e série, n° 41). Rien n'est codé ici.
- **Transitions (réponse 64).** Glissement de 0,2 s (12 pas) entre les menus et fondu au noir de 0,3 s (18 pas, 2e série, n° 42) pour entrer dans un jeu : la pile et `MenuRoot` devront pouvoir les porter (à décider quand elles seront codées) ; pas de flou ni de particules (GDD).
- **Apparence (réponses 61 et 62).** Même règle de sélection partout ; fond des menus en grille (motif léger sur #1E2230, pas une nouvelle couleur) ; icônes du pack Kenney (Xbox, PlayStation, clavier-souris) à la place des noms de touches en toutes lettres du point 8. Le contour « c'est toi » du salon est **blanc** (2e série, n° 17, B) : le blanc pur est déjà dans la palette du thème (point 5), aucune couleur n'est ajoutée.
- **Curseur et navigation (réponses 55 et 56).** Listes bouclantes (`WRAP_FOCUS`), retour au choix quitté, ZQSD en plus des flèches, survol qui sélectionne, curseur caché dès clavier ou manette : réglages de la racine et de `InputSource`.
- **Menu de partie (réponse 57).** Reprendre, Options, Quitter, et « Demander une pause » en party privée ; Échap met en pause hors ligne. Le vote et la pause sont des règles du pont, pas de Godot. « Quitter » veut dire quitter la partie, pas le jeu (2e série, n° 38, A). Après une partie à plusieurs hors soirée, la revanche se fait si la majorité accepte (n° 37) : règle du pont ou du salon, pas de Godot.
- **Options, « config low » (2e série, n° 33 à 35).** Elle entre dans les options : dans Image une partie « Lisibilité » (épaisseur des traits, fond clair ou sombre), dans Son des sons d'alerte renforcés ; modes protanopie, deutéranopie, tritanopie ; une sensibilité pour Flick, OneTap et Arcane. Rien n'est codé ici. Le fond clair de « Lisibilité » est un second thème : il sortira de la palette du critère 15 de la spec 008 et demandera de changer sa liste (question ouverte, spec 008).

## Alternatives écartées

| # | Retenu | Alternative sérieuse | Ce qu'on perd en la rejetant |
|---|---|---|---|
| 1 | Une scène par écran + pile + liste `const` | Un seul écran qui montre et cache des panneaux | Un seul focus à gérer, moins de fichiers. Mais le test « chaque écran s'ouvre » n'a plus d'objet et retour et superposition se réécrivent à la main |
| 1 | Idem | Changer la scène entière à chaque écran (`change_scene_to_file`) | Le plus simple. Plus de retour ni de superposition sur une partie qui tourne (critère 29) |
| 1 | Liste `const` | Lire le dossier `screens/` au démarrage | Aucune liste à tenir. Mais un écran oublié passerait sans test, et `DirAccess` sur `res://` dans un jeu exporté voit des `.remap` (**à vérifier**) |
| 2 | `main.tscn` reste principal, `--menu` ouvre le menu (Tom, choix de départ) | `menu_root.tscn` devient la scène principale et un argument garde la partie directe | Le menu au lancement sans argument (GDD p. 1). Mais `godot-smoke.sh` (`run --quit-after 10`) testerait le menu au lieu de la partie, et 11 tests passeraient par un autre chemin (spec T2) |
| 2 | Idem | Un autoload qui lit `--menu` | `main.gd` intact. Mais il s'exécute aussi dans les 14 tests, change `project.godot` et rend le comportement par défaut dépendant d'un autre fichier |
| 3 | Le menu crée le `SimDisplay`, tente, passe | `main.gd` reçoit une demande et lance lui-même | Aucun changement de la façon dont `main.gd` possède son `SimDisplay`. Mais l'erreur n'apparaît pas dans le menu et un refus laisserait le joueur dans un bac à sable (spec, tableau) |
| 3 | Une fonction statique par mode dans `launch.gd` | Garder la logique dans `main.gd` et la dupliquer dans l'écran | Aucun fichier de plus. Mais deux copies des cinq lancements, que la parité du critère 22 ne tiendrait qu'à l'effort |
| 4 | `InputReader.set_suspended` (10 lignes de Rust) | Sans Rust : `reader.set_process_input(false)` et `reader.notification(NOTIFICATION_WM_WINDOW_FOCUS_OUT)` depuis GDScript pour réutiliser la règle de perte de focus | `git diff main -- crates` reste vide, pas de `cargo test` en plus. Mais un faux « focus out » à la main, et un vrai retour de focus de la fenêtre lève la suspension si on ne coupe pas aussi `_input` (deux mécanismes à garder d'accord) |
| 4 | Idem | `set_input_as_handled()` dans la racine du menu | Rien à écrire côté pont. Mais dépend de l'ordre des `_input` (**à vérifier**), et ne vide pas une touche tenue à l'ouverture : l'entrée fantôme que la spec interdit |
| 5 | Thème construit par script | `.tres` écrit à la main ou dans l'éditeur | Réglage visuel direct dans l'éditeur de Godot. Mais ses couleurs sont des flottants (`Color(0.1176…)`, comme `project.godot` ligne 23), les diffs se lisent mal, et une variante (fond clair, daltonien, épaisseur : « config low ») demande un fichier de plus au lieu d'un paramètre |
| 6 | `.po`, chargé par le code | CSV de Godot | Un tableur pour Hugo ou un traducteur ; l'éditeur de Godot le gère. Mais il demande l'import, une ligne dans `project.godot` (critère 35) et n'a pas de colonne pour la marque « provisoire » (la première colonne est la clé, les autres des langues) |
| 6 | Catalogue maintenant | Textes en dur marqués d'un préfixe | La rapidité du provisoire. Mais un second passage sur chaque écran quand les 3 langues arrivent (spec, T6) |
| 7 | Libérer la scène de partie | Fonction du pont « quitter la partie en ligne » | Un état explicite de la session et une libération qui ne dépend pas du cycle de vie de Godot, testable en Rust. Mais du code de plus dans `host.rs` et `display.rs`, avec ses tests, pour un fait (la session tombe quand son propriétaire tombe) que le test à deux hôtes prouve déjà |
| 8 | Une source, une barre pour tout l'écran | Une barre par écran qui lit les événements elle-même | Chaque écran maître de son aide. Mais des états du dernier périphérique qui divergent, et le critère « jamais les deux jeux d'icônes » à vérifier écran par écran |
| 8 | Noms de touches écrits dans le catalogue | Les lire dans l'`InputMap` (`as_text`) | Un affichage qui suit les liaisons tout seul. Mais le texte dépend de la langue du système, et le remappage n'existe pas (contenu décidé par Hugo, réponses 67 et 68) : à reprendre avec lui |

## Qui code quoi

| Tâche | Ce que cet ADR lui donne |
|---|---|
| 2 | `menu_stack.gd`, `menu_screen.gd`, `menu_screens.gd`, `menu_root.tscn` + `.gd` (calque 16, `UiRoot`, `GameHost`), une racine `launch` avec un seul contrôle focalisable et sans action, `main.gd` : `_wants_menu`, branche `--menu`. Tests : critères 1 à 8 et le démarrage du 24 |
| 3 | `menu_theme.gd`, application à `UiRoot`, police, tests de palette, de teinte, d'états, de glyphes, de taille |
| 4 | `menus/text/menu_fr.po`, `menu_text.gd` (`install`, liste des provisoires), catalogue de test, balayage des littéraux |
| 5 | `input_source.gd`, barre d'aide, tests des trois périphériques par vrais événements |
| 6 | `launch.gd`, `main.gd` : les cinq appels deviennent `Launch.*`, `adopt_display`, `_adopted`, branche adoptée de `_ready` ; `MenuRoot.start_game` ; entrées bac à sable et Sabre de `launch` ; les 14 tests existants sans modification |
| 7 | Écrans `duel_steam`, `room_udp`, `room_steam` ; affichage du refus du pont tel quel ; `steam_id` et presse-papiers ; champs qui ne piègent pas le focus |
| 8 | Écran `in_game`, ouverture par Échap ou Start, `set_suspended` (Rust) et `keys_enabled`, F11 ; `cargo test -p sb_godot` et Clippy |
| 9 | `leave_game`, écran `game_over` (état `disconnected`), règle de panique, relance ; `menu_return_test.gd` |
| 10, 11 | Parcours par manette seule, clavier seul et souris sur `MenuScreens.LIST` ; `capture_menus.gd` qui parcourt la même liste |
| 12 | Lancement complet par le `test-runner` ; `git diff main -- crates Cargo.lock` ne doit montrer que `input_reader.rs` |

## Conséquences

- Facile : un écran = une scène + un script + une ligne dans `LIST` ; navigation, retour, focus, thème, catalogue se testent sans affichage ; le menu ne coûte rien au démarrage par défaut ; les arguments et l'écran de lancement partagent le même code ; les refus du pont s'affichent sans réécriture ; l'isolement des entrées dépend d'une seule condition.
- Difficile : `main.gd` gagne une branche « adoptée » et un champ public (`keys_enabled`) ; un second chemin d'entrée dans la partie existe (menu) à côté de celui des arguments ; la libération du socket repose sur le décompte de références de Godot (prouvée par test, pas par construction) ; `Launch.started` code une règle du pont (`ok` et `duel`).
- Une touche de manette sans événement d'écho et un appui sur Entrée tenu à l'ouverture sont couverts ; une touche de jeu tenue pendant tout le menu demande un nouvel appui à la fermeture.
- `crates/sb_godot/src/input_reader.rs` est touché (10 lignes) : c'est l'écart au critère 35 que cet ADR nomme. `Cargo.lock`, `sb_sim`, `sb_net`, `sb_replay`, `SIM_VERSION`, `project.godot` ne bougent pas.
- Risque accepté : un affichage non testé à la main (fenêtre, plein écran, Steam Deck) ; les messages du pont citent des arguments de ligne de commande dans un menu ; l'écran d'erreur reste un cul-de-sac (« Relancez le jeu »).
- Les mécanismes de Godot marqués « à vérifier » peuvent changer un détail (ordre des `_input`, API de parcours d'un `Theme`, chargement du `.po`) sans changer la décision ; si l'un d'eux la contredit, la tâche concernée le dit dans sa PR et cet ADR est amendé.

## Questions ouvertes

Les questions de la spec 008 restent celles de la spec : **Tom T1 à T12** (en particulier T2 scène principale et CI, T4 police, T5 zone 16:9, T6 catalogue, T7 touches de développement et `--duel=udp`, T8 saisie à la manette, T9 Steam à la main, T11 relecture de la tâche 9, T12 relecture de cet ADR) et **Hugo H1 à H19**, auxquelles Hugo a répondu le 20/12 (voir « Décisions de Hugo » ci-dessous). Cet ADR ne décide toujours rien à sa place. Questions nées de sa lecture du code :

Pour Tom :

- **T-A. États finals réseau (critère 31).** Aujourd'hui `desynchronized` et `failed` posent `failure` et affichent l'écran d'erreur « Relancez le jeu » (`online_loop.rs` l. 490 à 497, `main.gd::_stop_on_crash`) ; seul `disconnected` laisse le HUD. `online_status` ne distingue pas une panique d'une erreur réseau (`abort` met `Failed`). Garde-t-on ce comportement (l'ADR le fait par défaut), ou ajoute-t-on au pont de quoi les distinguer pour proposer le retour au menu après une erreur réseau ? Cela touche le pont et la règle « jamais de reprise sur un état douteux » (ADR 0002).
  **Réponse de Tom (19 décembre 2026)** : on garde le retour au menu après une désynchronisation ou une erreur. Codé sans toucher au pont (PR 104) : l'invite s'ouvre pour `desynchronized` et `failed`. Limite connue : une panique pendant une partie en ligne met aussi `failed` (`abort`), elle reçoit donc la même invite ; seule une panique hors ligne garde l'écran d'erreur seul.
- **T-B. Une modification de `input_reader.rs`.** Acceptes-tu ce seul écart au critère 35 (`set_suspended`), ou préfères-tu la variante sans Rust (alternative du point 4) ?
- **T-C. Ouvrir le menu de partie à la manette.** Start comme proposition : tu valides ? (Hugo a décidé le contenu du menu, réponse 57, pas la touche de manette ; la question reste ouverte.)
- **T-D. Répétitions.** L'ADR n'avale que l'écho de `ui_accept` et `ui_cancel` ; la répétition des flèches dans une liste est gardée. Est-ce le sens du critère 8 ?
- **T-E. `--menu` avec un argument de lancement.** Les arguments gagnent (proposition), ou le programme refuse de démarrer ?
- **T-F. `.po` ou CSV.** Hugo ou un traducteur travaillera-t-il dans un tableur (alors CSV malgré l'import et la ligne de `project.godot`) ?

Pour Hugo : rien de nouveau dans cet ADR ; les trous 1 à 10 de la spec 008 sont tranchés dans la 2e série (n° 17, 33 à 42). La liste des textes provisoires que le test imprime est la base gardée par Hugo (réponse 73) ; il valide les textes définitifs écrits par Claude (réponse 60).

À vérifier par les tâches (non essayé ici) : couche 16 et `Camera2D` (tâche 2) ; ordre et propagation de `set_input_as_handled` dans `_input` (tâche 2 et 8) ; écho et `ui_accept` dans `BaseButton`, `ui_cancel` dans `LineEdit` (tâches 2 et 7) ; `Input.parse_input_event` jusqu'à la navigation de l'interface en `--headless` (tâche 5) ; API de parcours d'un `Theme` et couverture des glyphes de la police de repli (tâche 3) ; chargement d'un `.po` sans import et traduction automatique (tâche 4) ; presse-papiers en `--headless` (tâche 7) ; `.remap` et `DirAccess` en export (hors de cette spec).

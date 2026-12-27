extends Node
## Réglages du joueur (spec 008, tâche 18, première tranche : Son et Image). Autoload : il est lu
## au démarrage avec ou sans menus. Aucune règle de jeu ici : seulement les bus audio, la fenêtre
## et la limite d'images. La simulation reste à 60 pas par seconde quoi qu'il arrive (elle
## accumule le temps écoulé, voir `host.rs`).
##
## Stockage : `user://settings.cfg`, au format de `ConfigFile`, lu et écrit ligne par ligne
## (`Lines`) : ce que cette version ne comprend pas est recopié octet pour octet. Fichier absent, abîmé ou valeur hors
## bornes : valeur par défaut, sans plantage. Les valeurs par défaut donnent le jeu d'avant les
## options (volumes à 100 %, plein écran fenêtré, synchronisation verticale, pas de limite).
## Touches (ADR 0020, spec 008, tâche 24) : une ligne par action dans `[keyboard]` et `[gamepad]`,
## plus `move` et `dead_zone`, et `[file] version=1`. Les règles (échange, réparation) sont dans
## `touches.gd`. Une ligne abîmée est ignorée seule ; un contenu binaire donne les défauts.
## En `--headless` rien ne touche à la fenêtre, rien ne s'écrit et le vrai fichier n'est pas lu
## (les réglages d'un PC n'influencent pas les tests). Pareil pour un outil (`res://tools/`), avec
## ou sans fenêtre.
##
## Arguments de lancement : `--windowed` (et les autres arguments de fenêtre), `--disable-vsync` et
## `--max-fps` gagnent sur l'option enregistrée tant que le joueur ne change pas lui-même ce
## réglage. L'option montre alors l'état réel, et cet état imposé n'est jamais écrit dans le
## fichier : on écrit ce que le joueur a choisi (`_stored`), pas ce que l'argument a imposé.
##
## Deux fenêtres du jeu sur un même PC partagent le fichier : une écriture repart du fichier sur
## disque et n'y change que ce que cette fenêtre a changé (`_pending`), touche par touche (voir
## `_keys_to_write` pour deux actions sur une touche). Le même réglage changé des deux côtés :
## la dernière écriture gagne. Une fenêtre n'applique pas en direct les changements de l'autre.
##
## Identifiants Steam (spec 008, critère 47) : `[steam] duel_peer` et `group_ids`, la dernière saisie
## acceptée par le pont sur chaque écran Steam. Données personnelles : jamais affichées dans la
## sortie ni dans un relevé.
## Arènes (spec 016) : `[steam] duel_arena` et `group_arena`, l'arène du dernier lancement accepté ;
## `[solo] sabre_arena` et `last_stand_arena`, le choix affiché sur l'écran SOLO, « Au hasard » compris.

const DEFAULT_PATH := "user://settings.cfg"
const Touches := preload("res://touches.gd")
const MenuText := preload("res://menus/menu_text.gd")
const Launch := preload("res://launch.gd")
## Version du format : absente = 1. Elle ne monte que si le sens d'une clé change.
const FILE_VERSION := 1
## Suffixes du nouveau fichier, écrit à côté avant de prendre la place du vrai, et de l'ancien,
## gardé le temps du remplacement.
const BESIDE := ".tmp"
const ASIDE := ".old"
## Longueur maximale gardée pour un identifiant Steam et pour la liste d'un groupe de 8.
const DUEL_PEER_MAX := 32
const GROUP_IDS_MAX := 256
## Les arènes proposées sur les écrans Steam, la première par défaut. Ce sont les textes écrits
## dans le fichier.
const DUEL_ARENAS: Array[String] = ["flat", "ledges"]
const GROUP_ARENAS: Array[String] = ["flat", "hanging_roof"]
## Le choix d'arène de l'écran SOLO : numéro du jeu -> nom dans le fichier. Ses valeurs sont celles
## de `Launch.local_arenas(jeu)`, jamais les deux listes ci-dessus.
const SOLO_ARENA_NAMES := {1: &"sabre_arena", 2: &"last_stand_arena"}
## Les blancs Unicode que le pont ignore autour d'un identifiant (`char::is_whitespace` de Rust).
const BLANKS := [9, 10, 11, 12, 13, 32, 0x85, 0xA0, 0x1680, 0x2000, 0x2001, 0x2002, 0x2003, 0x2004,
		0x2005, 0x2006, 0x2007, 0x2008, 0x2009, 0x200A, 0x2028, 0x2029, 0x202F, 0x205F, 0x3000]

## Une valeur a changé (menu, F11, réinitialisation). Pour les touches : `bindings`, `move` ou
## `dead_zone` ; pour la langue : `language`.
signal changed(key: StringName)

## Les bus audio réglés par les volumes (default_bus_layout.tres).
const BUSES := {
	&"volume_master": &"Master",
	&"volume_music": &"Musique",
	&"volume_effects": &"Effets",
	&"volume_announcer": &"Annonceur",
}
const VOLUME_STEP := 10
## Limites d'images proposées, 0 = sans limite.
const FPS_LIMITS := [30, 60, 120, 144, 240, 0]
## Tailles de fenêtre proposées ; seules celles qui tiennent sur l'écran sont montrées.
const RESOLUTIONS := [
	Vector2i(1280, 720), Vector2i(1280, 800), Vector2i(1366, 768), Vector2i(1600, 900),
	Vector2i(1920, 1080), Vector2i(2560, 1440), Vector2i(3840, 2160),
]

## Clé -> [section du fichier, nom dans le fichier, valeur par défaut]. L'ordre est celui du
## fichier.
const FIELDS := {
	&"volume_master": ["sound", "master", 100],
	&"volume_music": ["sound", "music", 100],
	&"volume_effects": ["sound", "effects", 100],
	&"volume_announcer": ["sound", "announcer", 100],
	&"fullscreen": ["image", "fullscreen", true],
	&"resolution": ["image", "resolution", Vector2i(1920, 1080)],
	&"vsync": ["image", "vsync", true],
	&"fps_limit": ["image", "fps_limit", 0],
	&"show_fps": ["image", "show_fps", false],
	&"show_ping": ["image", "show_ping", true],
}

## Changements qui sont une seule variable : `_<nom>`.
const SINGLES: Array[StringName] = [&"move", &"dead_zone", &"language", &"duel_peer", &"group_ids",
		&"duel_arena", &"group_arena"]
## Un fichier tenu par un autre programme est réessayé à cet intervalle, en secondes.
const READ_AGAIN := 1.0

## Fichier lu et écrit. Les tests le changent (`use_test_path`) : jamais le vrai fichier.
var path := DEFAULT_PATH
## Faux : rien n'est écrit (par défaut en `--headless`).
var writes_enabled := true
## Faux : la fenêtre, la synchronisation verticale et la limite d'images ne sont pas touchées
## (par défaut en `--headless`, et pour la fenêtre quand un argument de lancement la décide).
var video_enabled := true
## Vrai quand la fenêtre peut suivre l'option : un fichier a été lu et aucun argument de lancement
## ne décide de la fenêtre, ou le joueur vient de la changer lui-même. Sans fichier, la fenêtre
## reste ce que le projet et les arguments ont fait.
var _window_free := false
## Taille de l'écran utilisable, fixée par les tests ; (0, 0) = la lire sur l'écran.
var screen_size_override := Vector2i.ZERO
## Tests : la taille de la fenêtre lancée, sans fenêtre.
var window_size_override := Vector2i.ZERO

## Liaisons par périphérique (Touches.KEYBOARD, Touches.GAMEPAD) : toujours complètes.
## Remplies dès la déclaration : une scène peut les lire avant le `_ready` de cet autoload
## (tests lancés par `--script`).
var _bindings := {"keyboard": Touches.defaults("keyboard"), "gamepad": Touches.defaults("gamepad")}
var _move := Touches.DEFAULT_MOVE
var _dead_zone := Touches.DEAD_ZONE_DEFAULT
## Langue choisie par le joueur avec le drapeau, "" tant qu'il n'a rien choisi (spec 008,
## critère 39). Hors de FIELDS : RÉINITIALISER ne change pas la langue.
var _language := ""
## Dernières saisies acceptées des écrans Steam, telles que tapées sans les espaces autour, "" sans.
## Hors de FIELDS : RÉINITIALISER les garde.
var _duel_peer := ""
var _group_ids := ""
## Arènes du dernier lancement Steam accepté, "" sans. Même règle que les identifiants.
var _duel_arena := ""
var _group_arena := ""
## Choix d'arène de l'écran SOLO, par numéro de jeu, "" sans. Hors de FIELDS aussi.
var _solo_arenas := {1: "", 2: ""}
## Fonctions que les tests remplacent. La langue du système : "" sans affichage, pour que les tests
## et la CI restent en français. La langue de Steam n'ouvre jamais Steam (`steam_language` du pont).
var system_locale: Callable = func() -> String:
	return system_language_for(DisplayServer.get_name())
var steam_language: Callable = func() -> String: return SimDisplay.steam_language()
## Langue de Steam notée lors d'une partie ("" sinon), enregistrée à part du choix du joueur.
var _noted_steam := ""
## Langue détectée, figée à la lecture du fichier : elle ne change pas en cours de session.
var _detected := ""
## Ce qui est affiché et appliqué.
var _values := {}
## Ce qui s'écrit dans le fichier : la valeur du joueur, jamais un état imposé par un argument.
var _stored := {}
## Réglages dont la valeur affichée vient d'un argument de lancement.
var _imposed := {}
## Ce que cette fenêtre a changé et pas encore écrit : clés de FIELDS, `keyboard/<action>`,
## `gamepad/<action>`, `move`, `dead_zone`, `language`, `duel_peer`, `group_ids`,
## `duel_arena`, `group_arena`, `sabre_arena`, `last_stand_arena`.
var _pending := {}
## Vrai quand le fichier existe et n'a pas encore pu être lu (tenu par un autre programme) : les
## valeurs en mémoire ne sont pas celles du joueur, et rien ne s'écrit avant de l'avoir lu.
var _unread := false
var _since_read := 0.0
## Vrai à la fermeture du jeu : les réglages lus en retard servent à écrire, plus à la fenêtre.
var _closing := false
## Ouvrir (chemin, mode) et renommer un fichier ; les tests les remplacent pour qu'ils échouent.
var open_file: Callable = func(file_path: String, mode: int) -> FileAccess:
	return FileAccess.open(file_path, mode)
var rename_file: Callable = func(from: String, to: String) -> bool:
	return DirAccess.rename_absolute(from, to) == OK
## Place que prend la barre de titre autour d'une fenêtre, en px, pour ne proposer que des tailles
## dont la barre reste visible. Mesurée sur la vraie fenêtre une fois en mode fenêtre ; les tests
## la fixent.
var decoration := Vector2i(0, 48)


func _ready() -> void:
	var isolated := DisplayServer.get_name() == "headless" or runs_a_tool(OS.get_cmdline_args())
	writes_enabled = not isolated
	video_enabled = not isolated
	var had_file := false
	if isolated:
		reset_values()
	else:
		load_file()
		had_file = FileAccess.file_exists(path) and not _unread
	var actual := {}
	if video_enabled:
		actual = {
			"fullscreen": get_window().mode in [Window.MODE_FULLSCREEN, Window.MODE_EXCLUSIVE_FULLSCREEN],
			"vsync": DisplayServer.window_get_vsync_mode() != DisplayServer.VSYNC_DISABLED,
			"fps_limit": Engine.max_fps,
		}
	var args := OS.get_cmdline_args()
	if video_enabled:
		args.append_array(args_seen_in_state(actual,
				int(ProjectSettings.get_setting("application/run/max_fps", 0)),
				int(ProjectSettings.get_setting("display/window/vsync/vsync_mode", 1)) != 0,
				int(ProjectSettings.get_setting("display/window/size/mode", 0)) >= Window.MODE_FULLSCREEN))
	start_with(args, had_file, actual)
	apply_all()
	set_process(_unread)


## Tourne seulement tant que le fichier n'a pas pu être lu.
func _process(delta: float) -> void:
	_since_read += delta
	if _since_read >= READ_AGAIN:
		_since_read = 0.0
		_retry_failed_write()


## Vrai si le jeu est lancé sur une scène ou un script de `res://tools/` (captures, mesures) : les
## réglages du joueur ne sont alors ni lus ni écrits.
static func runs_a_tool(args: PackedStringArray) -> bool:
	for arg in args:
		if arg.begins_with("res://tools/") or arg.begins_with("tools/"):
			return true
	return false


## La langue du système, "" pour l'affichage `headless`.
static func system_language_for(display_name: String) -> String:
	return "" if display_name == "headless" else OS.get_locale()


## Décide ce que les arguments de lancement imposent. `actual` : l'état réel au lancement
## (`fullscreen`, `vsync`, `fps_limit`), vide quand on ne lit rien (tests, `--headless`). Ne touche
## ni la fenêtre ni le moteur.
func start_with(args: PackedStringArray, had_file: bool, actual: Dictionary) -> void:
	_imposed.clear()
	for key in imposed_keys(args):
		_imposed[key] = true
		if actual.has(key):
			var value = actual[key]
			# Une limite hors de la liste (`--max-fps=45`) se montre comme « sans limite » :
			# l'état réel reste celui de l'argument, il n'est pas dans la liste du menu.
			_values[key] = value if key != &"fps_limit" or value in FPS_LIMITS else 0
	_window_free = had_file and not launch_decides_window(args)


## Godot retire ses propres arguments (`--max-fps`, `--disable-vsync`, `--windowed`) de
## `OS.get_cmdline_args()` : on les reconnaît à un état qui n'est pas celui du projet.
static func args_seen_in_state(actual: Dictionary, project_fps: int, project_vsync: bool,
		project_fullscreen: bool) -> PackedStringArray:
	var out := PackedStringArray()
	if actual["fps_limit"] != project_fps:
		out.append("--max-fps")
	if project_vsync and not actual["vsync"]:
		out.append("--disable-vsync")
	if actual["fullscreen"] != project_fullscreen:
		out.append("--fullscreen" if actual["fullscreen"] else "--windowed")
	return out


## Les réglages que les arguments de lancement décident.
static func imposed_keys(args: PackedStringArray) -> Array[StringName]:
	var out: Array[StringName] = []
	if launch_decides_window(args):
		out.append(&"fullscreen")
	if "--disable-vsync" in args:
		out.append(&"vsync")
	for arg in args:
		if arg == "--max-fps" or arg.begins_with("--max-fps="):
			out.append(&"fps_limit")
			break
	return out


## Vrai si la valeur affichée de `key` vient d'un argument de lancement (pas encore changée par
## le joueur).
func is_imposed(key: StringName) -> bool:
	return _imposed.has(key)


## Vrai si la fenêtre suit l'option enregistrée (faux : un argument de lancement la décide, ou
## aucun fichier n'a été lu, et le joueur ne l'a pas encore changée).
func window_follows_option() -> bool:
	return _window_free


## Vrai si un argument de lancement de Godot décide de la fenêtre.
static func launch_decides_window(args: PackedStringArray) -> bool:
	for arg in args:
		if arg in ["--windowed", "-w", "--fullscreen", "-f", "--maximized", "-m", "--minimized", "--resolution", "--position"]:
			return true
		if arg.begins_with("--resolution=") or arg.begins_with("--position="):
			return true
	return false


## --- Lecture et écriture ---

## Les tests : un fichier à eux, des valeurs par défaut, des écritures permises, la fenêtre
## intacte.
func use_test_path(test_path: String) -> void:
	assert(test_path != DEFAULT_PATH, "a test must never use the real settings file")
	path = test_path
	decoration = Vector2i.ZERO
	writes_enabled = true
	video_enabled = false
	_window_free = false
	reset_values()


## Remet les valeurs par défaut en mémoire et les applique (sans rien écrire).
func reset_values() -> void:
	_imposed.clear()
	_pending.clear()
	_unread = false
	_values.clear()
	for key in FIELDS:
		_values[key] = FIELDS[key][2]
	_stored = _values.duplicate()
	_reset_controls_values()
	_language = ""
	_noted_steam = ""
	_detected = ""
	_duel_peer = ""
	_group_ids = ""
	_duel_arena = ""
	_group_arena = ""
	_solo_arenas = {1: "", 2: ""}
	_apply_language()
	apply_all()


func _reset_controls_values() -> void:
	for device in Touches.ACTIONS:
		_bindings[device] = Touches.defaults(device)
	_move = Touches.DEFAULT_MOVE
	_dead_zone = Touches.DEAD_ZONE_DEFAULT


## Lit le fichier. Un fichier absent ou abîmé laisse les valeurs par défaut ; une valeur hors
## bornes ou d'un mauvais type revient à la sienne. La langue est décidée ici et appliquée tout de
## suite : le premier écran (et l'annonceur, avec ou sans menus) la voit.
func load_file() -> void:
	_pending.clear()
	var file := _disk_file()
	_unread = file == null
	set_process(_unread)
	_take(Lines.new() if _unread else file)
	_apply_language()


## Prend les réglages de `file` : ce qu'il n'a pas, ou qui n'est pas permis, est par défaut.
func _take(file: Lines) -> void:
	_values.clear()
	for key in FIELDS:
		_values[key] = FIELDS[key][2]
	_stored = _values.duplicate()
	_reset_controls_values()
	for key in FIELDS:
		var field: Array = FIELDS[key]
		if file.has(field[0], field[1]):
			_stored[key] = sanitize(key, file.read(field[0], field[1]))
	_values = _stored.duplicate()
	for device in Touches.ACTIONS:
		var table := {}
		for action in Touches.ACTIONS[device]:
			if file.has(device, action):
				table[action] = file.read(device, action)
		_bindings[device] = Touches.repair(device, table)
	_language = _language_code(file.read("game", "language"))
	_noted_steam = _language_code(file.read("game", "steam_language"))
	_duel_peer = _steam_entry(file.read("steam", "duel_peer"), DUEL_PEER_MAX)
	_group_ids = _steam_entry(file.read("steam", "group_ids"), GROUP_IDS_MAX)
	_duel_arena = _arena_entry(file.read("steam", "duel_arena"), DUEL_ARENAS)
	_group_arena = _arena_entry(file.read("steam", "group_arena"), GROUP_ARENAS)
	for game: int in SOLO_ARENA_NAMES:
		_solo_arenas[game] = _arena_entry(file.read("solo", SOLO_ARENA_NAMES[game]),
				Launch.local_arenas(game))
	_move = Touches.sanitize_move(file.read(Touches.GAMEPAD, "move"))
	_dead_zone = Touches.sanitize_dead_zone(file.read(Touches.GAMEPAD, "dead_zone"))
	_detected = _noted_steam if not _noted_steam.is_empty() else str(system_locale.call())


## Le fichier tenu au lancement se laisse enfin lire : ses réglages arrivent maintenant, sauf ceux
## que le joueur a changés entre-temps. Appelée avant tout changement et toute écriture.
func _catch_up() -> void:
	if not _unread:
		return
	var file := _disk_file()
	if file == null:
		return
	_unread = false
	set_process(false)
	var values := _values
	var stored := _stored
	var tables := _bindings
	var singles := {}
	for name in SINGLES:
		singles[name] = get("_" + name)
	var solo_arenas := _solo_arenas.duplicate()
	var spoken := language()
	_values = {}
	_bindings = {}
	_take(file)
	for key in FIELDS:
		if _pending.has(key):
			_stored[key] = stored[key]
			_values[key] = stored[key]
		if _imposed.has(key):
			_values[key] = values[key]
	for name in SINGLES:
		if _pending.has(name):
			set("_" + name, singles[name])
	for game: int in SOLO_ARENA_NAMES:
		if _pending.has(SOLO_ARENA_NAMES[game]):
			_solo_arenas[game] = solo_arenas[game]
	for device in Touches.ACTIONS:
		_bindings[device] = _with_changes(device, _bindings[device], tables[device])
	if _closing:
		return
	if not _imposed.has(&"fullscreen"):
		_window_free = true
	apply_all()
	if language() != spoken:
		_apply_language()
		changed.emit(&"language")
	for key in FIELDS:
		if _values[key] != values[key]:
			changed.emit(key)
	if _bindings != tables:
		changed.emit(&"bindings")
	for name in [&"move", &"dead_zone"]:
		if get("_" + name) != singles[name]:
			changed.emit(name)


## `table` avec les touches de `mine` que le joueur a changées (même règle que `_keys_to_write`).
func _with_changes(device: String, table: Dictionary, mine: Dictionary) -> Dictionary:
	var out := {}
	for action in table:
		if _pending.has(_key_id(device, action)):
			out[action] = mine[action]
	_give_up_taken_keys(device, func(action): return table[action], mine, out)
	return Touches.repair(device, table.merged(out, true))


## Le fichier sur disque : vide s'il est absent ou si ce n'est pas du texte (`damaged`), null s'il
## existe et ne se laisse pas lire pour l'instant. Un fichier tenu n'est pas un fichier vide.
func _disk_file() -> Lines:
	if not _finish_replacing():
		return null
	if not FileAccess.file_exists(path):
		return Lines.new()
	var source: FileAccess = open_file.call(path, FileAccess.READ)
	if source == null:
		return null
	var length := source.get_length()
	var bytes := source.get_buffer(length)
	if bytes.size() != length:
		return null
	var content = _text_of(bytes)
	if content == null:
		var binary := Lines.new()
		binary.damaged = true
		return binary
	return Lines.parse(content)


## Le texte de `bytes`, ou null si ce n'est pas du texte.
static func _text_of(bytes: PackedByteArray) -> Variant:
	# BOM UTF-8 (ajouté par certains éditeurs) : sauté.
	if bytes.size() >= 3 and bytes[0] == 0xEF and bytes[1] == 0xBB and bytes[2] == 0xBF:
		bytes = bytes.slice(3)
	# Un octet de contrôle : ce n'est pas du texte, tout est par défaut.
	for code in bytes:
		if code < 9 or (code > 13 and code < 32) or code == 127:
			return null
	# Un caractère par octet, accents compris, quel que soit l'encodage ; `_bytes_of` rend les mêmes.
	return bytes.get_string_from_ascii()


## L'inverse de `_text_of` : un octet par caractère (`to_ascii_buffer` refuse ceux après 127).
static func _bytes_of(text: String) -> PackedByteArray:
	var bytes := PackedByteArray()
	bytes.resize(text.length())
	for i in text.length():
		bytes[i] = text.unicode_at(i)
	return bytes


## Une ligne que cette version écrit : vide, commentaire, `[section]`, `nom=nombre`,
## `nom=true|false` ou `nom="texte"`.
const _LINE := '^\\s*(;.*|\\[[a-z_]+\\]|[a-z_]+\\s*=\\s*(-?[0-9]+(\\.[0-9]+)?|true|false|"[^"\\\\]*"))?\\s*$'


## Vrai si `text` ne contient que des lignes que ce fichier écrit.
static func looks_valid(text: String) -> bool:
	var line_ok := RegEx.create_from_string(_LINE)
	for line in text.split("\n"):
		if line_ok.search(line) == null:
			return false
	return true


## Le texte du fichier, ligne par ligne. Seules les valeurs d'un type que cette version écrit se
## lisent (`read`). Le reste (sections et noms inconnus, listes, valeurs sur plusieurs lignes,
## commentaires) est gardé tel quel sans être interprété. Une ligne abîmée (titre ou valeur jamais
## refermés, ligne sans « = ») est laissée de côté : elle disparaît à la prochaine écriture. Après
## un titre abîmé, les lignes suivantes aussi, jusqu'au prochain titre : elles iraient sinon dans la
## section précédente.
class Lines:
	const _TITLE := '^\\s*\\[((?:\\\\.|[^\\\\\\[\\]])+)\\]\\s*(;.*)?$'
	const _NAME := '^\\s*("(?:\\\\.|[^"\\\\])*"|[^"=;\\[\\s][^"=]*?)\\s*=\\s*'
	const _VALUE := '^(-?[0-9]+(\\.[0-9]+)?|true|false|"[^"\\\\]*")$'

	## [texte, section, nom, valeur] : sans nom, un titre, un commentaire ou une ligne vide. Le texte
	## d'une valeur sur plusieurs lignes les contient toutes.
	var items: Array[Array] = []
	## Vrai si des lignes abîmées ont été laissées de côté.
	var damaged := false

	static func parse(text: String) -> Lines:
		var out := Lines.new()
		var title := RegEx.create_from_string(_TITLE)
		var name := RegEx.create_from_string(_NAME)
		var section := ""
		var skipping := false
		var at := 0
		while at < text.length():
			var end := text.find("\n", at)
			if end < 0:
				end = text.length()
			var line := text.substr(at, end - at)
			var bare := line.strip_edges()
			if bare.is_empty() or bare.begins_with(";"):
				out.items.append([line, section, "", ""])
			elif bare.begins_with("["):
				var found := title.search(line)
				skipping = found == null
				if skipping:
					out.damaged = true
				else:
					section = found.get_string(1)
					out.items.append([line, section, "", ""])
			else:
				var found := name.search(line)
				var stop := -1 if found == null else _end_of_value(text, at + found.get_end())
				if stop >= 0:
					end = stop
				if stop < 0 or skipping:
					out.damaged = true
				else:
					var from := at + found.get_end()
					out.items.append([text.substr(at, end - at), section, found.get_string(1),
							text.substr(from, end - from).strip_edges()])
			at = end + 1
		return out

	## La fin de la dernière ligne de la valeur qui commence en `at`, ou -1 si elle est vide, jamais
	## refermée, ou suivie d'autre chose qu'un commentaire.
	static func _end_of_value(text: String, at: int) -> int:
		var depth := 0
		var quoted := false
		var closed := false
		var word := ""
		var i := at
		while i < text.length():
			var c := text[i]
			if quoted:
				if c == "\\":
					i += 1
				elif c == "\"":
					quoted = false
					closed = depth == 0
			elif c == "\"":
				if depth == 0 and (closed or word not in ["", "&", "^"]):
					return -1
				quoted = true
			elif c in "([{":
				depth += 1
			elif c in ")]}":
				depth -= 1
				if depth < 0:
					return -1
				closed = depth == 0
			elif depth == 0 and c == "\n":
				break
			elif depth == 0 and c == ";":
				var end := text.find("\n", i)
				i = text.length() if end < 0 else end
				break
			elif depth == 0 and c not in " \t\r":
				if closed:
					return -1
				word += c
			i += 1
		if quoted or depth > 0 or (word.is_empty() and not closed):
			return -1
		return mini(i, text.length())

	## La dernière ligne de `name` : comme pour ConfigFile, c'est elle qui compte. -1 sans.
	func _find(section: String, name: String) -> int:
		for i in range(items.size() - 1, -1, -1):
			if items[i][1] == section and items[i][2] == name:
				return i
		return -1

	func has(section: String, name: String) -> bool:
		return _find(section, name) >= 0

	## La valeur, ou null si la ligne manque ou si cette version ne la comprend pas.
	func read(section: String, name: String) -> Variant:
		var i := _find(section, name)
		if i < 0 or RegEx.create_from_string(_VALUE).search(items[i][3]) == null:
			return null
		return str_to_var(items[i][3])

	## Change la ligne de `name`, ou l'ajoute à la fin de sa section. La même valeur ne change rien.
	func put(section: String, name: String, value) -> void:
		var written := var_to_str(value)
		var line := [name + "=" + written, section, name, written]
		var i := _find(section, name)
		if i >= 0:
			if items[i][3] != written:
				if items[i][0].ends_with("\r"):
					line[0] += "\r"
				items[i] = line
			return
		for j in items.size():
			if items[j][1] == section and (not items[j][2].is_empty() or items[j][0].strip_edges().begins_with("[")):
				i = j
		if i < 0:
			if not items.is_empty() and not items[-1][0].strip_edges().is_empty():
				items.append(["", section, "", ""])
			items.append(["[%s]" % section, section, "", ""])
			items.append(["", section, "", ""])
			i = items.size() - 1
		elif items[i][2].is_empty() and i + 1 < items.size() and items[i + 1][0].strip_edges().is_empty():
			i += 1
		items.insert(i + 1, line)

	func text() -> String:
		var out := PackedStringArray()
		for item in items:
			out.append(item[0])
		return "" if out.is_empty() else "\n".join(out) + "\n"


## Écrit le fichier : ce qui est sur disque, avec les changements de cette fenêtre par-dessus. Ce
## que le disque n'a pas (fichier absent ou abîmé, ligne perdue) vient de la mémoire. Faux si les
## écritures sont coupées ou si l'écriture échoue (les changements restent à écrire, le jeu
## continue). Un fichier d'une version plus récente du jeu garde son numéro de version, et ses
## valeurs telles quelles tant que le joueur ne les change pas ici.
func save_file() -> bool:
	if not writes_enabled:
		return false
	_catch_up()
	var file := _disk_file()
	if file == null:
		return false
	var newer := _is_newer(file)
	if not newer:
		file.put("file", "version", FILE_VERSION)
	for key in FIELDS:
		var field: Array = FIELDS[key]
		var value = _stored[key]
		if value is Vector2i:
			value = "%dx%d" % [value.x, value.y]
		_put(file, newer, field[0], field[1], key, value)
	for device in Touches.ACTIONS:
		var table := _keys_to_write(file, device, newer)
		for action in table:
			file.put(device, action, table[action])
	for entry in [["game", &"language", _language], ["game", &"steam_language", _noted_steam],
			["steam", &"duel_peer", _duel_peer], ["steam", &"group_ids", _group_ids],
			["steam", &"duel_arena", _duel_arena], ["steam", &"group_arena", _group_arena],
			["solo", SOLO_ARENA_NAMES[1], _solo_arenas[1]], ["solo", SOLO_ARENA_NAMES[2], _solo_arenas[2]]]:
		if not entry[2].is_empty():
			_put(file, newer, entry[0], entry[1], entry[1], entry[2])
	_put(file, newer, Touches.GAMEPAD, "move", &"move", _move)
	_put(file, newer, Touches.GAMEPAD, "dead_zone", &"dead_zone", _dead_zone)
	if not _replace_file(file):
		return false
	_pending.clear()
	return true


## Une écriture ratée est retentée quand le joueur revient dans la fenêtre (il a pu faire de la
## place ou fermer un autre programme), au retour d'une partie et à la fermeture du jeu, une fois à
## chaque fois. Un autre changement la retente aussi.
func _retry_failed_write() -> void:
	_catch_up()
	if not _pending.is_empty():
		save_file()


func _notification(what: int) -> void:
	if what == NOTIFICATION_APPLICATION_FOCUS_IN:
		_retry_failed_write()


## Écrit `file` à côté, le relit, puis le met à la place du fichier : un jeu arrêté en pleine
## écriture ou un disque plein ne laisse jamais un fichier à moitié écrit (`ConfigFile.save` vide
## d'abord le fichier, et rend OK même sur un disque plein).
func _replace_file(file: Lines) -> bool:
	var bytes := _bytes_of(file.text())
	var beside := path + BESIDE
	var target: FileAccess = open_file.call(beside, FileAccess.WRITE)
	if target == null:
		return false
	target.store_buffer(bytes)
	target.close()
	if FileAccess.get_file_as_bytes(beside) == bytes and _swap(beside):
		return true
	DirAccess.remove_absolute(beside)
	return false


## Met `beside` à la place du fichier. Un renommage de Godot sous Windows efface d'abord le fichier
## qui porte déjà ce nom : l'ancien est donc mis de côté, jamais effacé avant que le nouveau soit en
## place. Un fichier que le joueur a mis en lecture seule reste le sien.
func _swap(beside: String) -> bool:
	if not FileAccess.file_exists(path):
		return rename_file.call(beside, path)
	var aside := path + ASIDE
	if FileAccess.get_read_only_attribute(path) or not rename_file.call(path, aside):
		return false
	if rename_file.call(beside, path):
		DirAccess.remove_absolute(aside)
		return true
	rename_file.call(aside, path)
	return false


## Un remplacement arrêté au milieu laisse l'ancien fichier de côté : il reprend sa place si le
## nouveau n'est pas arrivé, il est effacé sinon. Le fichier écrit à côté n'est jamais cru : rien ne
## dit qu'il est entier, ni que le joueur n'a pas supprimé le vrai exprès. Faux si l'ancien ne peut
## pas reprendre sa place pour l'instant (il ne faut alors ni lire ni écrire).
func _finish_replacing() -> bool:
	var aside := path + ASIDE
	if not FileAccess.file_exists(aside):
		return true
	if FileAccess.file_exists(path):
		DirAccess.remove_absolute(aside)
		return true
	return rename_file.call(aside, path)


## Vrai pour un fichier écrit par une version du jeu qui a changé le sens d'une clé.
static func _is_newer(file: Lines) -> bool:
	var version = file.read("file", "version")
	if version == null:
		return file.has("file", "version")
	return _is_number(version) and version > FILE_VERSION


## Pose `mine` si cette fenêtre a changé `id` ou si le disque ne l'a pas. Sinon la ligne du disque
## reste. Dans un fichier d'une version plus récente, rien d'autre que les changements n'est ajouté.
func _put(file: Lines, newer: bool, section: String, name: String, id: StringName, mine) -> void:
	if _pending.has(id) or not (newer or file.has(section, name)):
		file.put(section, name, mine)


func _key_id(device: String, action: StringName) -> StringName:
	return StringName("%s/%s" % [device, action])


## Les touches à écrire : celles que le joueur a changées ici, et celles que le disque n'a pas (sauf
## dans un fichier plus récent). Les autres lignes du disque restent, même refusées par cette
## version. Une seule exception : une action dont la touche du disque vient d'être écrite pour une
## autre action la cède, et reçoit celle qu'elle a dans cette fenêtre.
func _keys_to_write(file: Lines, device: String, newer: bool) -> Dictionary:
	var mine: Dictionary = _bindings[device]
	var out := {}
	for action in Touches.ACTIONS[device]:
		if _pending.has(_key_id(device, action)) or not (newer or file.has(device, action)):
			out[action] = mine[action]
	_give_up_taken_keys(device, func(action): return file.read(device, action), mine, out)
	return out


## Ajoute à `out` (les touches prises) celles de `mine` pour chaque autre action dont la touche, rendue
## par `current`, y est déjà.
func _give_up_taken_keys(device: String, current: Callable, mine: Dictionary, out: Dictionary) -> void:
	var settled := false
	while not settled:
		settled = true
		for action in Touches.ACTIONS[device]:
			if not out.has(action) and current.call(action) in out.values():
				out[action] = mine[action]
				settled = false


## `raw` ramené à une valeur permise de `key`, ou à sa valeur par défaut.
func sanitize(key: StringName, raw) -> Variant:
	var default = FIELDS[key][2]
	match key:
		&"volume_master", &"volume_music", &"volume_effects", &"volume_announcer":
			return int(raw) if _is_number(raw) and raw >= 0 and raw <= 100 else default
		&"fullscreen", &"vsync", &"show_fps", &"show_ping":
			return raw if raw is bool else default
		&"fps_limit":
			return int(raw) if _is_number(raw) and int(raw) in FPS_LIMITS else default
		&"resolution":
			if raw is Vector2i:
				return raw if _plausible(raw) else default
			if raw is String:
				var parts: PackedStringArray = raw.split("x")
				if parts.size() == 2 and parts[0].is_valid_int() and parts[1].is_valid_int():
					var size := Vector2i(int(parts[0]), int(parts[1]))
					return size if _plausible(size) else default
			return default
	return default


static func _is_number(raw) -> bool:
	return (raw is int) or (raw is float and is_finite(raw))


static func _plausible(size: Vector2i) -> bool:
	return size.x >= 640 and size.y >= 360 and size.x <= 7680 and size.y <= 4320


## --- Valeurs ---

func get_value(key: StringName) -> Variant:
	return _values[key]


## Pose une valeur (ramenée aux bornes), l'applique, l'enregistre, la signale. Sans effet si elle
## ne change pas.
func set_value(key: StringName, raw) -> void:
	_catch_up()
	var value = sanitize(key, raw)
	# Une taille choisie s'applique aussi quand la fenêtre ne suivait pas encore l'option.
	if _values.get(key) == value and not _imposed.has(key) and (key != &"resolution" or _window_free):
		return
	_values[key] = value
	_stored[key] = value
	_imposed.erase(key)
	_pending[key] = true
	if key == &"fullscreen" or key == &"resolution":
		_window_free = true
	apply(key)
	save_file()
	changed.emit(key)


## --- Langue (spec 008, critère 39) ---

## La langue des textes : le choix du joueur, sinon la langue de Steam notée lors d'une partie
## précédente, sinon celle du système (voir `MenuText.language_for`).
func language() -> String:
	return MenuText.language_for(_detected, _language)


## Lit la langue de Steam (au retour d'une partie et à la fermeture du jeu) et la note si elle a
## changé. Ni appliquée ni signalée : elle servira au prochain lancement. Aux mêmes moments, une
## écriture ratée est retentée.
func remember_steam_language() -> void:
	_retry_failed_write()
	var code := _language_code(steam_language.call())
	if code.is_empty() or code == _noted_steam or not writes_enabled:
		return
	if _write_noted_steam(code):
		_noted_steam = code


## Relit le fichier sur disque (une autre fenêtre du jeu a pu le changer depuis le lancement) et n'y
## change que `game/steam_language`. Un fichier qui existe sans être lisible en entier n'est pas
## touché ; un fichier absent est créé avec cette seule clé. Faux si le fichier ne la porte pas.
func _write_noted_steam(code: String) -> bool:
	var file := _disk_file()
	if file == null or file.damaged:
		return false
	if _language_code(file.read("game", "steam_language")) == code:
		return true
	file.put("game", "steam_language", code)
	return _replace_file(file)


## `raw` si c'est une de nos langues, "" sinon.
static func _language_code(raw) -> String:
	return raw if raw is String and raw in MenuText.LANGUAGES else ""


func _exit_tree() -> void:
	_closing = true
	remember_steam_language()


## Le choix du joueur ("fr", "en" ou "es") : appliqué à chaud, enregistré, signalé. Un autre code
## est ignoré.
func set_language(code: String) -> void:
	_catch_up()
	if code not in MenuText.LANGUAGES or code == _language:
		return
	_language = code
	_pending[&"language"] = true
	_apply_language()
	save_file()
	changed.emit(&"language")


func _apply_language() -> void:
	MenuText.set_language(language())


## --- Identifiants Steam (spec 008, critère 47) ---

func duel_peer() -> String:
	return _duel_peer


func group_ids() -> String:
	return _group_ids


## L'adversaire d'un duel que le pont a accepté. Une saisie qui ne se relirait pas est ignorée.
func remember_duel_peer(text: String) -> void:
	var entry := _steam_entry(text, DUEL_PEER_MAX)
	if not entry.is_empty():
		_duel_peer = entry
		_pending[&"duel_peer"] = true
		save_file()


## La liste d'un groupe que le pont a acceptée. Même règle que `remember_duel_peer`.
func remember_group_ids(text: String) -> void:
	var entry := _steam_entry(text, GROUP_IDS_MAX)
	if not entry.is_empty():
		_group_ids = entry
		_pending[&"group_ids"] = true
		save_file()


## --- Arènes des parties Steam (spec 016) ---

func duel_arena() -> String:
	return DUEL_ARENAS[0] if _duel_arena.is_empty() else _duel_arena


func group_arena() -> String:
	return GROUP_ARENAS[0] if _group_arena.is_empty() else _group_arena


## L'arène d'un duel que le pont a accepté. Une valeur inconnue est ignorée.
func remember_duel_arena(value: String) -> void:
	if value in DUEL_ARENAS:
		_duel_arena = value
		_pending[&"duel_arena"] = true
		save_file()


## L'arène d'un groupe que le pont a accepté. Même règle que `remember_duel_arena`.
func remember_group_arena(value: String) -> void:
	if value in GROUP_ARENAS:
		_group_arena = value
		_pending[&"group_arena"] = true
		save_file()


## --- Arènes de l'écran SOLO (spec 016, critère 19) ---

## Le choix d'arène du jeu local `game` (1 Sabre, 2 Last Stand) : `Launch.RANDOM_ARENA` ou un nom.
func solo_arena(game: int) -> String:
	return Launch.FLAT_ARENA if _solo_arenas[game].is_empty() else _solo_arenas[game]


## Le choix affiché, enregistré tout de suite, comme une option. Une valeur inconnue est ignorée.
func remember_solo_arena(game: int, value: String) -> void:
	if value in Launch.local_arenas(game) and value != _solo_arenas[game]:
		_solo_arenas[game] = value
		_pending[SOLO_ARENA_NAMES[game]] = true
		save_file()


## `raw` si c'est une des `arenas`, "" sinon (lu alors comme l'arène plate).
static func _arena_entry(raw, arenas: PackedStringArray) -> String:
	return raw if raw is String and raw in arenas else ""


## `raw`, chaque blanc devenu une espace simple et sans les espaces autour, s'il n'a que les
## caractères d'identifiants (chiffres, « + », virgules, espaces) et tient dans `max_length`, ""
## sinon. Le pont seul juge de la valeur.
static func _steam_entry(raw, max_length: int) -> String:
	if not raw is String:
		return ""
	var spaced := ""
	for i in raw.length():
		spaced += " " if raw.unicode_at(i) in BLANKS else raw[i]
	var text := spaced.strip_edges()
	if text.length() > max_length:
		return ""
	for i in text.length():
		if text[i] not in "0123456789+, ":
			return ""
	return text


## --- Touches (ADR 0020) ---

## La table d'un périphérique (action -> liaison), une copie.
func bindings(device: String) -> Dictionary:
	return (_bindings[device] as Dictionary).duplicate()


func binding_of(device: String, action: StringName) -> String:
	return _bindings[device].get(action, "")


func move() -> String:
	return _move


func dead_zone() -> int:
	return _dead_zone


## Donne `binding` à `action` avec les règles de `Touches.swap`, dont le dictionnaire est rendu.
## La table change seulement si `ok`.
func set_binding(device: String, action: StringName, binding: String) -> Dictionary:
	_catch_up()
	var result := Touches.swap(device, _bindings[device], action, binding)
	if result["ok"] and result["table"] != _bindings[device]:
		for name in Touches.ACTIONS[device]:
			if result["table"][name] != _bindings[device][name]:
				_pending[_key_id(device, name)] = true
		_bindings[device] = result["table"]
		save_file()
		changed.emit(&"bindings")
	return result


func set_move(raw) -> void:
	_catch_up()
	var value := Touches.sanitize_move(raw)
	if value != _move:
		_move = value
		_pending[&"move"] = true
		save_file()
		changed.emit(&"move")


func set_dead_zone(raw) -> void:
	_catch_up()
	var value := Touches.sanitize_dead_zone(raw)
	if value != _dead_zone:
		_dead_zone = value
		_pending[&"dead_zone"] = true
		save_file()
		changed.emit(&"dead_zone")


## « TOUT RÉINITIALISER » de la page TOUCHES : les deux périphériques, le déplacement et la zone
## morte. Le RÉINITIALISER de la liste des options (`reset_all`) n'y touche pas.
func reset_controls() -> void:
	_reset_controls_values()
	for device in Touches.ACTIONS:
		for action in Touches.ACTIONS[device]:
			_pending[_key_id(device, action)] = true
	_pending[&"move"] = true
	_pending[&"dead_zone"] = true
	save_file()
	for key in [&"bindings", &"move", &"dead_zone"]:
		changed.emit(key)


## Remet toutes les valeurs par défaut, les applique et les enregistre. Pas les touches.
func reset_all() -> void:
	_window_free = true
	_imposed.clear()
	for key in FIELDS:
		_values[key] = FIELDS[key][2]
	_stored = _values.duplicate()
	for key in FIELDS:
		_pending[key] = true
	apply_all()
	save_file()
	for key in FIELDS:
		changed.emit(key)


## F11 (main.gd ou MenuRoot) : change le plein écran ; l'option suit, et s'enregistre.
func toggle_fullscreen() -> void:
	set_value(&"fullscreen", not _values[&"fullscreen"])


## Les tailles de fenêtre qui tiennent sur l'écran, de la plus petite à la plus grande. Jamais
## vide : la plus petite taille proposée reste là si rien ne tient.
func resolution_options() -> Array[Vector2i]:
	var room := _screen_room()
	var out: Array[Vector2i] = []
	for size: Vector2i in RESOLUTIONS:
		if size.x + decoration.x <= room.x and size.y + decoration.y <= room.y:
			out.append(size)
	if out.is_empty():
		out.append(RESOLUTIONS[0])
	return out


## La taille réellement donnée à la fenêtre et montrée par l'écran des options : celle du joueur
## si elle tient à l'écran, sinon la plus grande proposée qui ne la dépasse pas. Le choix du
## joueur reste dans le fichier.
func effective_resolution() -> Vector2i:
	var wanted: Vector2i = _values[&"resolution"]
	var options := resolution_options()
	if options.has(wanted):
		return wanted
	var best := options[0]
	for size in options:
		if size.x <= wanted.x and size.y <= wanted.y:
			best = size
	return best


## La taille montrée par la ligne Résolution : la vraie taille de la fenêtre quand elle ne suit
## pas l'option (`--windowed`, `--resolution`). Affichage seulement, jamais enregistrée.
func shown_resolution() -> Vector2i:
	if not _window_free:
		var real := window_size_override
		if real == Vector2i.ZERO and video_enabled:
			real = get_window().size
		if real != Vector2i.ZERO:
			return real
	return effective_resolution()


func _screen_room() -> Vector2i:
	if screen_size_override != Vector2i.ZERO:
		return screen_size_override
	if DisplayServer.get_name() == "headless":
		return Vector2i(1920, 1080)
	var window := get_window()
	var screen := window.current_screen if window != null else DisplayServer.get_primary_screen()
	return DisplayServer.screen_get_usable_rect(screen).size


## --- Application ---

func apply_all() -> void:
	for key in FIELDS:
		apply(key)


func apply(key: StringName) -> void:
	if BUSES.has(key):
		_apply_volume(BUSES[key], _values[key])
		return
	if not video_enabled or _imposed.has(key):
		return
	match key:
		&"fullscreen", &"resolution":
			_apply_window()
		&"vsync":
			DisplayServer.window_set_vsync_mode(
					DisplayServer.VSYNC_ENABLED if _values[key] else DisplayServer.VSYNC_DISABLED)
		&"fps_limit":
			Engine.max_fps = _values[key]


## 100 % = 0 dB (le jeu d'avant), 0 % = bus coupé.
func _apply_volume(bus_name: StringName, percent: int) -> void:
	var bus := AudioServer.get_bus_index(bus_name)
	if bus < 0:
		return
	AudioServer.set_bus_mute(bus, percent <= 0)
	AudioServer.set_bus_volume_db(bus, linear_to_db(percent / 100.0) if percent > 0 else 0.0)


## Le volume d'un bus en dB et s'il est coupé (pour les tests).
func bus_state(key: StringName) -> Dictionary:
	var bus := AudioServer.get_bus_index(BUSES[key])
	return {"db": AudioServer.get_bus_volume_db(bus), "mute": AudioServer.is_bus_mute(bus)}


func _apply_window() -> void:
	if not _window_free:
		return
	var window := get_window()
	if window == null:
		return
	if _values[&"fullscreen"]:
		if window.mode != Window.MODE_FULLSCREEN:
			window.mode = Window.MODE_FULLSCREEN
		return
	if window.mode != Window.MODE_WINDOWED:
		window.mode = Window.MODE_WINDOWED
	window.size = effective_resolution()
	_fit_window()


## Met la fenêtre à la taille choisie, la barre de titre comprise dans l'écran utilisable, et la
## centre. La barre n'existe qu'une fois la fenêtre en mode fenêtre : on attend une image pour la
## mesurer, puis on ajuste.
func _fit_window() -> void:
	await get_tree().process_frame
	var window := get_window()
	if window == null or window.mode != Window.MODE_WINDOWED or _values[&"fullscreen"]:
		return
	var measured := window.get_size_with_decorations() - window.size
	if measured != Vector2i.ZERO:
		decoration = measured
	var usable := DisplayServer.screen_get_usable_rect(window.current_screen)
	var size := effective_resolution()
	window.size = Vector2i(mini(size.x, usable.size.x - decoration.x), mini(size.y, usable.size.y - decoration.y))
	var outer := window.size + decoration
	# `position` est le coin de la zone de jeu : la barre et la bordure sont au-dessus et à gauche.
	var frame := window.position - window.get_position_with_decorations()
	window.position = usable.position + (usable.size - outer) / 2 + frame

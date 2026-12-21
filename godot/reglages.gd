extends Node
## Réglages du joueur (spec 008, tâche 18, première tranche : Son et Image). Autoload : il est lu
## au démarrage avec ou sans menus. Aucune règle de jeu ici : seulement les bus audio, la fenêtre
## et la limite d'images. La simulation reste à 60 pas par seconde quoi qu'il arrive (elle
## accumule le temps écoulé, voir `host.rs`).
##
## Stockage : un `ConfigFile` dans `user://settings.cfg`. Fichier absent, abîmé ou valeur hors
## bornes : valeur par défaut, sans plantage. Les valeurs par défaut donnent le jeu d'avant les
## options (volumes à 100 %, plein écran fenêtré, synchronisation verticale, pas de limite).
## En `--headless` rien ne touche à la fenêtre et rien ne s'écrit.

const DEFAULT_PATH := "user://settings.cfg"

## Une valeur a changé (menu, F11, réinitialisation).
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

var _values := {}


func _ready() -> void:
	var headless := DisplayServer.get_name() == "headless"
	writes_enabled = not headless
	video_enabled = not headless
	# Un argument de lancement qui décide de la fenêtre gagne sur l'option enregistrée : un jeu
	# lancé avec `--windowed` n'est pas remis en plein écran.
	var overridden := launch_decides_window(OS.get_cmdline_args())
	var had_file := FileAccess.file_exists(path)
	load_file()
	_window_free = had_file and not overridden
	if video_enabled and overridden:
		# L'option montre ce qui est vrai : l'état réel de la fenêtre.
		_values[&"fullscreen"] = get_window().mode in [Window.MODE_FULLSCREEN, Window.MODE_EXCLUSIVE_FULLSCREEN]
	apply_all()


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
	writes_enabled = true
	video_enabled = false
	_window_free = false
	reset_values()


## Remet les valeurs par défaut en mémoire et les applique (sans rien écrire).
func reset_values() -> void:
	_values.clear()
	for key in FIELDS:
		_values[key] = FIELDS[key][2]
	apply_all()


## Lit le fichier. Un fichier absent ou abîmé laisse les valeurs par défaut ; une valeur hors
## bornes ou d'un mauvais type revient à la sienne.
func load_file() -> void:
	_values.clear()
	for key in FIELDS:
		_values[key] = FIELDS[key][2]
	var file := ConfigFile.new()
	if file.load(path) != OK:
		return
	for key in FIELDS:
		var field: Array = FIELDS[key]
		if file.has_section_key(field[0], field[1]):
			_values[key] = sanitize(key, file.get_value(field[0], field[1], field[2]))


## Écrit le fichier. Faux si les écritures sont coupées ou si l'écriture échoue (rien d'autre :
## le jeu continue).
func save_file() -> bool:
	if not writes_enabled:
		return false
	var file := ConfigFile.new()
	for key in FIELDS:
		var field: Array = FIELDS[key]
		var value = _values[key]
		if value is Vector2i:
			value = "%dx%d" % [value.x, value.y]
		file.set_value(field[0], field[1], value)
	return file.save(path) == OK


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
	var value = sanitize(key, raw)
	if _values.get(key) == value:
		return
	_values[key] = value
	if key == &"fullscreen" or key == &"resolution":
		_window_free = true
	apply(key)
	save_file()
	changed.emit(key)


## Remet toutes les valeurs par défaut, les applique et les enregistre.
func reset_all() -> void:
	_window_free = true
	for key in FIELDS:
		_values[key] = FIELDS[key][2]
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
		if size.x <= room.x and size.y <= room.y:
			out.append(size)
	if out.is_empty():
		out.append(RESOLUTIONS[0])
	return out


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
	if not video_enabled:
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
	var size: Vector2i = _values[&"resolution"]
	var room := _screen_room()
	window.size = Vector2i(mini(size.x, room.x), mini(size.y, room.y))
	var screen := window.current_screen
	var usable := DisplayServer.screen_get_usable_rect(screen)
	window.position = usable.position + (usable.size - window.size) / 2


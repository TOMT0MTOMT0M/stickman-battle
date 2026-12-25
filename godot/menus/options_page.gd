extends "res://menus/menu_dev_screen.gd"
## An options page (spec 008, task 18): a list of rows, one per setting of `Reglages`, whose keys
## the scene gives in `keys` (so the sound page and the image page are two scenes of one script).
## Up and Down change the row, Left and Right change the value (a list of choices loops, a volume
## stops at 0 and 100), Enter and A step forward, the mouse clicks or drags. Everything applies at
## once (the setting writes itself). The page decides nothing: `Reglages` validates, applies and
## saves.

const MenuOptionRow := preload("res://menus/menu_option_row.gd")

## Settings of the page, in order: keys of `Reglages.FIELDS`. Set in the scene.
@export var keys: PackedStringArray = []

## Settings that are shown as a bar.
const SLIDERS := [&"volume_master", &"volume_music", &"volume_effects", &"volume_announcer"]

var _settings: Node
## setting key -> row.
var rows := {}


func _ready() -> void:
	_settings = get_node_or_null(^"/root/Reglages")
	for key in keys:
		var row := MenuOptionRow.new()
		row.name = String(key).to_pascal_case()
		row.custom_minimum_size = Vector2(0, 76)
		row.alignment = HORIZONTAL_ALIGNMENT_LEFT
		row.text = _label(StringName(key))
		row.kind = MenuOptionRow.KIND_SLIDER if StringName(key) in SLIDERS else MenuOptionRow.KIND_CHOICE
		row.stepped.connect(_on_stepped.bind(StringName(key)))
		row.picked.connect(_on_picked.bind(StringName(key)))
		row.pressed.connect(_on_pressed.bind(StringName(key)))
		$List.add_child(row)
		rows[StringName(key)] = row
	super()
	_veil_over_game(MenuTheme.VEIL_DENSE)
	if _settings != null:
		_settings.changed.connect(func(_key): refresh())
	refresh()


## The labels and values are written by code: written again when the language changes.
func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		for key in rows:
			rows[key].text = _label(key)
		refresh()


## The label of a row, translated (the keys are written out so the sweep of menu_text_test.gd
## sees them).
func _label(key: StringName) -> String:
	match key:
		&"volume_master": return tr(&"OPT_VOLUME_MASTER")
		&"volume_music": return tr(&"OPT_VOLUME_MUSIC")
		&"volume_effects": return tr(&"OPT_VOLUME_EFFECTS")
		&"volume_announcer": return tr(&"OPT_VOLUME_ANNOUNCER")
		&"fullscreen": return tr(&"OPT_FULLSCREEN")
		&"resolution": return tr(&"OPT_RESOLUTION")
		&"vsync": return tr(&"OPT_VSYNC")
		&"fps_limit": return tr(&"OPT_FPS_LIMIT")
		&"show_fps": return tr(&"OPT_SHOW_FPS")
		&"show_ping": return tr(&"OPT_SHOW_PING")
	return String(key)


func help_actions() -> Array:
	return [&"choose", &"change", &"back"]


## Draws every row from the settings.
func refresh() -> void:
	if _settings == null:
		return
	for key in rows:
		var row: Control = rows[key]
		var value = _settings.get_value(key)
		match key:
			&"volume_master", &"volume_music", &"volume_effects", &"volume_announcer":
				row.show_value("%d %%" % value, value / 100.0)
			&"fullscreen", &"vsync", &"show_fps", &"show_ping":
				row.show_value(tr(&"OPT_ON") if value else tr(&"OPT_OFF"))
			&"resolution":
				var shown: Vector2i = _settings.shown_resolution()
				row.show_value("%d x %d" % [shown.x, shown.y])
				# Only a window has a size: greyed (and unchanged) in full screen.
				row.greyed = _settings.get_value(&"fullscreen")
			&"fps_limit":
				row.show_value(tr(&"OPT_FPS_NONE") if value == 0 else "%d" % value)


## The value that follows `key` in `direction`, from what the setting holds now.
func next_value(key: StringName, direction: int) -> Variant:
	var value = _settings.get_value(key)
	if key == &"resolution":
		# From the size the row shows.
		value = _settings.shown_resolution()
	match key:
		&"volume_master", &"volume_music", &"volume_effects", &"volume_announcer":
			return clampi(value + direction * _settings.VOLUME_STEP, 0, 100)
		&"fullscreen", &"vsync", &"show_fps", &"show_ping":
			return not value
		&"fps_limit":
			return _loop(_settings.FPS_LIMITS, value, direction)
		&"resolution":
			if _settings.get_value(&"fullscreen"):
				return _settings.get_value(key)
			return _loop(_settings.resolution_options(), value, direction)
	return value


## The element after (or before) `current` in `list`, looping (`current` is in the list).
static func _loop(list: Array, current, direction: int) -> Variant:
	return list[posmod(maxi(list.find(current), 0) + direction, list.size())]


func _on_stepped(direction: int, key: StringName) -> void:
	_change(key, next_value(key, direction))


## Enter, A, a click: forward (a slider has nothing to press).
func _on_pressed(key: StringName) -> void:
	if key not in SLIDERS:
		_change(key, next_value(key, 1))


func _on_picked(fraction: float, key: StringName) -> void:
	_change(key, int(roundf(fraction * 100.0 / _settings.VOLUME_STEP)) * _settings.VOLUME_STEP)


func _change(key: StringName, value) -> void:
	if _settings == null:
		return
	var before = _settings.get_value(key)
	_settings.set_value(key, value)
	# The effects volume speaks for itself: a short menu sound at the new level.
	if key == &"volume_effects" and _settings.get_value(key) != before and menu != null \
			and menu.has_method("play_sound"):
		menu.play_sound(&"move")

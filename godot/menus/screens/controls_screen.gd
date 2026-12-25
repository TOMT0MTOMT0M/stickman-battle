extends "res://menus/menu_dev_screen.gd"
## The TOUCHES page (spec 008, tasks 28 and 29; ADR 0020, points 4 to 6): one row per action, for
## the LAST device used (keyboard and mouse, or gamepad, never both on one screen), then, for the
## gamepad, the move choice and the dead zone, then "reset everything". A row pressed starts the
## capture of its new key; a key already used swaps the two, and a line says so. The page decides
## nothing: `Reglages` and `touches.gd` do.

const MenuOptionRow := preload("res://menus/menu_option_row.gd")
const KeyCapture := preload("res://menus/key_capture.gd")
const Touches := preload("res://touches.gd")
const NomTouche := preload("res://nom_touche.gd")

## Rows are smaller than on the other menu screens: ten of them and a message line must fit.
const ROW_HEIGHT := 60.0
const ROW_SIZE := 36
const ROW_SIZE_SELECTED := 42

## Row ids, in the order of the page. An action shows on the devices whose table has it.
const ROWS := [&"left", &"right", &"up", &"down", &"jump", &"action", &"defense", &"parry",
		&"pause"]

var _settings: Node
var _source: Node
var _capture: Node
## row id -> control (the actions, then &"reset").
var rows := {}
## The action being captured, or &"".
var capturing := &""
## The gamepad that was last used: its name says Xbox or PlayStation.
var _pad := 0


func _ready() -> void:
	_settings = get_node_or_null(^"/root/Reglages")
	_source = menu.get_node_or_null(^"InputSource") if menu != null else null
	for id in ROWS:
		var row := _add_row(id, MenuOptionRow.KIND_BINDING)
		row.pressed.connect(_start_capture.bind(id))
	# Gamepad only (task 29): the move and the dead zone.
	var move := _add_row(&"move", MenuOptionRow.KIND_CHOICE)
	move.stepped.connect(func(_direction): _toggle_move())
	move.pressed.connect(_toggle_move)
	var dead := _add_row(&"dead_zone", MenuOptionRow.KIND_SLIDER)
	dead.stepped.connect(func(direction): _set_dead_zone(_settings.dead_zone() + direction * Touches.DEAD_ZONE_STEP))
	dead.picked.connect(_pick_dead_zone)
	var reset := Button.new()
	reset.name = "Reset"
	reset.custom_minimum_size = Vector2(0, ROW_HEIGHT)
	reset.alignment = HORIZONTAL_ALIGNMENT_LEFT
	reset.text = tr(&"CTL_RESET")
	reset.pressed.connect(_reset_controls)
	$List.add_child(reset)
	rows[&"reset"] = reset
	super()
	_veil_over_game()
	var veil := get_node_or_null(^"Veil") as ColorRect
	if veil != null:
		# Full: the list is too dense to be read over the platforms. The in-game menu and the other
		# pages keep showing the game.
		veil.color = MenuTheme.BACKGROUND
	_capture = KeyCapture.new()
	_capture.name = "KeyCapture"
	# The last child of the menu root: it sees every event first (see key_capture.gd).
	(menu if menu is Node else self).add_child(_capture)
	_capture.done.connect(_on_captured)
	_capture.refused.connect(_on_refused)
	var pads := Input.get_connected_joypads()
	if not pads.is_empty():
		_pad = pads[0]
	if _source != null:
		_source.changed.connect(_on_device_changed)
	if _settings != null:
		_settings.changed.connect(_on_setting_changed)
	refresh()


## The rows, the subtitle and the values are written by code: written again when the language
## changes. A message of the previous language goes away.
func _notification(what: int) -> void:
	if what != NOTIFICATION_TRANSLATION_CHANGED or not is_node_ready():
		return
	for id in rows:
		rows[id].text = tr(&"CTL_RESET") if id == &"reset" else _label(id)
	_show_message("")
	refresh()


func _exit_tree() -> void:
	if is_instance_valid(_capture):
		_capture.queue_free()


func _add_row(id: StringName, kind: StringName) -> Button:
	var row := MenuOptionRow.new()
	row.name = String(id).to_pascal_case()
	row.custom_minimum_size = Vector2(0, ROW_HEIGHT)
	row.alignment = HORIZONTAL_ALIGNMENT_LEFT
	row.text = _label(id)
	row.kind = kind
	$List.add_child(row)
	rows[id] = row
	return row


## Same recipe as the other screens, in smaller sizes (connected after it: these win).
func _style_button(button: Button, bold: Font) -> void:
	super(button, bold)
	button.add_theme_font_size_override("font_size", ROW_SIZE)
	button.focus_entered.connect(func(): button.add_theme_font_size_override("font_size", ROW_SIZE_SELECTED))
	button.focus_exited.connect(func(): button.add_theme_font_size_override("font_size", ROW_SIZE))


## The label of a row, translated (the keys are written out so the sweep of menu_text_test.gd
## sees them).
func _label(id: StringName) -> String:
	match id:
		&"left": return tr(&"CTL_LEFT")
		&"right": return tr(&"CTL_RIGHT")
		&"up": return tr(&"CTL_UP")
		&"down": return tr(&"CTL_DOWN")
		&"jump": return tr(&"CTL_JUMP")
		&"action": return tr(&"CTL_ACTION")
		&"defense": return tr(&"CTL_DASH")
		&"parry": return tr(&"CTL_PARRY")
		&"pause": return tr(&"CTL_PAUSE")
		&"move": return tr(&"CTL_MOVE")
		&"dead_zone": return tr(&"CTL_DEAD_ZONE")
	return String(id)


## The device whose keys are shown: the last one used.
func device() -> String:
	return Touches.GAMEPAD if _source != null and _source.last == &"gamepad" else Touches.KEYBOARD


func help_actions() -> Array:
	if capturing != &"":
		# Confirm and back are not true during a capture: the message line says how to leave.
		return []
	if device() == Touches.GAMEPAD:
		return [&"choose", &"change", &"confirm", &"back"]
	return [&"choose", &"confirm", &"back"]


func _playstation() -> bool:
	return NomTouche.is_playstation(Input.get_joy_name(_pad))


func _name(binding: String) -> String:
	return NomTouche.name_of(binding, _playstation())


func _input(event: InputEvent) -> void:
	if (event is InputEventJoypadButton or event is InputEventJoypadMotion) and event.device != _pad \
			and capturing == &"":
		_pad = event.device
		refresh.call_deferred()


func _on_device_changed(_device: StringName) -> void:
	_show_message("")
	refresh()


func _on_setting_changed(_key: StringName) -> void:
	refresh()


## Shows the rows of the device and draws their values.
func refresh() -> void:
	if _settings == null:
		return
	var shown := device()
	var table: Dictionary = _settings.bindings(shown)
	var focused := get_viewport().gui_get_focus_owner()
	for id in ROWS:
		var row: Control = rows[id]
		row.visible = table.has(id)
		if not row.visible:
			continue
		if id == capturing:
			row.show_value(tr(&"CTL_PRESS_BUTTON") if shown == Touches.GAMEPAD else tr(&"CTL_PRESS_KEY"))
		else:
			row.show_value(_name(table[id]))
	var pad := shown == Touches.GAMEPAD
	rows[&"move"].visible = pad
	rows[&"dead_zone"].visible = pad
	rows[&"move"].show_value(tr(&"CTL_MOVE_DPAD") if _settings.move() == "dpad" else tr(&"CTL_MOVE_STICK"))
	var dead: int = _settings.dead_zone()
	rows[&"dead_zone"].show_value("%d %%" % dead,
			float(dead - Touches.DEAD_ZONE_MIN) / (Touches.DEAD_ZONE_MAX - Touches.DEAD_ZONE_MIN))
	$Sub.text = tr(&"CTL_SUB_GAMEPAD") if shown == Touches.GAMEPAD else tr(&"CTL_SUB_KEYBOARD")
	# A row of the other device had the focus: the first row of this one.
	if focused != null and is_ancestor_of(focused) and not focused.is_visible_in_tree():
		initial_focus().grab_focus()


func _start_capture(id: StringName) -> void:
	if _settings == null or capturing != &"":
		return
	capturing = id
	var shown := device()
	_capture.start(shown, id)
	# Only the key of the device the page shows (both still work): never the two on one screen.
	var origin := _name(Touches.DEFAULTS[shown][&"pause"])
	var line := tr(&"CTL_WAIT")
	if id == &"pause":
		line = tr(&"CTL_WAIT_PAUSE_GAMEPAD") if shown == Touches.GAMEPAD else tr(&"CTL_WAIT_PAUSE")
	elif shown == Touches.GAMEPAD:
		line = tr(&"CTL_WAIT_GAMEPAD")
	_show_message(line % [_label(id), origin])
	refresh()
	_refresh_help()


func _on_captured(binding: String) -> void:
	var id := capturing
	if id == &"":
		return
	var shown: String = _capture.device
	capturing = &""
	_show_message("")
	if binding.is_empty():
		_sound(&"back")
	else:
		var before: String = _settings.binding_of(shown, id)
		var result: Dictionary = _settings.set_binding(shown, id, binding)
		if result["ok"]:
			_sound(&"confirm")
			if result["other"] != &"":
				_show_message(tr(&"CTL_SWAPPED") % [_label(id), _name(binding), _label(result["other"]), _name(before)])
		else:
			_refuse(result["reason"], binding, id, result["other"])
	refresh()
	_refresh_help()


func _on_refused(reason: StringName, binding: String) -> void:
	_refuse(reason, binding, capturing, &"")


func _refuse(reason: StringName, binding: String, id: StringName, holder: StringName) -> void:
	var text := ""
	match reason:
		Touches.HELD:
			var pause_key: String = _settings.binding_of(_capture.device, &"pause")
			text = tr(&"CTL_HELD") % [_label(id), _name(binding), _label(holder), _name(pause_key)]
		Touches.WHEEL:
			text = tr(&"CTL_REFUSED_WHEEL")
		Touches.NO_POSITION:
			text = tr(&"CTL_REFUSED_UNKNOWN")
		Touches.RESTART:
			text = tr(&"CTL_REFUSED_RESTART") % _name(binding)
		_:
			text = tr(&"CTL_REFUSED_RESERVED") % _name(binding)
	_show_message(text)
	if menu != null and menu.has_method("refused"):
		menu.refused()


func _toggle_move() -> void:
	if _settings != null:
		_settings.set_move(Touches.MOVES[1 - Touches.MOVES.find(_settings.move())])
		_sound(&"move")


## Stops at both ends.
func _set_dead_zone(percent: int) -> void:
	if _settings != null:
		_settings.set_dead_zone(clampi(percent, Touches.DEAD_ZONE_MIN, Touches.DEAD_ZONE_MAX))


func _pick_dead_zone(fraction: float) -> void:
	var span := Touches.DEAD_ZONE_MAX - Touches.DEAD_ZONE_MIN
	_set_dead_zone(Touches.DEAD_ZONE_MIN + int(roundf(fraction * span / Touches.DEAD_ZONE_STEP)) * Touches.DEAD_ZONE_STEP)


func _reset_controls() -> void:
	if _settings != null:
		_settings.reset_controls()
	_show_message(tr(&"CTL_RESET_DONE"))


func _sound(sound: StringName) -> void:
	if menu != null and menu.has_method("play_sound"):
		menu.play_sound(sound)


## The help bar reads `help_actions` again.
func _refresh_help() -> void:
	if menu == null or not menu.has_method("ui_root"):
		return
	var bar: Node = menu.ui_root().get_node_or_null(^"HelpBar")
	if bar != null:
		bar.refresh()

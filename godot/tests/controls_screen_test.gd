extends SceneTree
## La page TOUCHES (spec 008, tâches 28 et 29 ; ADR 0020, points 4 à 6), avec de vrais événements.
## Jamais le vrai `settings.cfg`. Run: godot --headless --path godot --script res://tests/controls_screen_test.gd

const MenuRootScene := preload("res://menus/menu_root.tscn")
const Touches := preload("res://touches.gd")
const TEST_PATH := "user://test_controls_screen.cfg"

var failures := 0
var settings: Node
var menu: Node
var page: Control


func _init() -> void:
	await process_frame
	root.size = Vector2i(1152, 648)
	settings = root.get_node("Reglages")
	settings.use_test_path(TEST_PATH)
	DirAccess.remove_absolute(TEST_PATH)
	menu = MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	menu.push(&"options")
	await process_frame
	menu.stack().top().get_node("List/Controls").grab_focus()
	await _key(KEY_ENTER)
	page = menu.stack().top()
	_check(page.screen_id == &"options_controls", "the TOUCHES entry opens the page")
	await _rows_follow_the_device()
	await _capture_and_swap()
	await _refusals()
	await _move_and_dead_zone()
	await _reset_all()
	await _with_the_mouse()
	await _leaving()
	root.remove_child(menu)
	menu.free()
	await process_frame
	DirAccess.remove_absolute(TEST_PATH)
	if failures == 0:
		print("controls screen ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


func _send(event: InputEvent) -> void:
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func _key(code: int) -> void:
	for down in [true, false]:
		var event := InputEventKey.new()
		event.physical_keycode = code
		event.keycode = code
		event.pressed = down
		_send(event)
	await process_frame


func _pad(button: int) -> void:
	for down in [true, false]:
		var event := InputEventJoypadButton.new()
		event.button_index = button
		event.pressed = down
		_send(event)
	await process_frame


func _shown() -> Array:
	var out: Array = []
	for row in page.get_node("List").get_children():
		if row.visible:
			out.append(String(row.name))
	return out


func _message() -> String:
	var label: Label = page.get_node("Message")
	return label.text if label.visible else ""


func _focus() -> Control:
	return root.gui_get_focus_owner()


func _value(id: StringName) -> String:
	return page.rows[id].value_label


const KEYBOARD_ROWS := ["Left", "Right", "Up", "Down", "Jump", "Action", "Defense", "Parry", "Pause", "Reset"]


func _rows_follow_the_device() -> void:
	_check(_shown() == KEYBOARD_ROWS, "keyboard rows: %s" % [_shown()])
	_check(_value(&"jump") == "ESPACE" and _value(&"parry") == "CLIC DROIT" and _value(&"pause") == "ÉCHAP", "names of the keys")
	page.rows[&"left"].grab_focus()
	# A gamepad: the whole page changes, and the focus is not left on a hidden row.
	await _pad(JOY_BUTTON_DPAD_DOWN)
	_check(not _shown().has("Left") and _shown().has("Jump") and _shown().has("Reset"), "gamepad rows: %s" % [_shown()])
	_check(_focus() != null and _focus().is_visible_in_tree(), "the focus is on a visible row")
	_check(_value(&"jump") == "A" and _value(&"defense") == "RT" and _value(&"pause") == "START", "names of the buttons")
	await _key(KEY_DOWN)
	_check(_shown() == KEYBOARD_ROWS, "back to the keyboard")
	for name in ["Restart", "Sensitivity"]:
		_check(page.get_node_or_null("List/" + name) == null, "no %s row" % name)


func _capture_and_swap() -> void:
	page.rows[&"jump"].grab_focus()
	await _key(KEY_ENTER)
	_check(page.capturing == &"jump", "Enter on the row starts the capture")
	_check(_value(&"jump") == "APPUIE SUR UNE TOUCHE" and _message().contains("ÉCHAP"), "the row and the line say what to do: %s" % _message())
	_check(menu.get_node("Layer/UiRoot/HelpBar").shown.is_empty(), "no help bar during the capture")
	await _key(KEY_E)
	_check(page.capturing == &"" and settings.binding_of("keyboard", &"jump") == "key:69" and _value(&"jump") == "E", "jump is on E")
	_check(_message().is_empty(), "a free key: no line (%s)" % _message())
	_check(not menu.get_node("Layer/UiRoot/HelpBar").shown.is_empty(), "the help bar is back")
	_check(_focus() == page.rows[&"jump"], "the focus stays on the row")
	# A key already used: the two swap and a line says so.
	page.rows[&"parry"].grab_focus()
	await _key(KEY_ENTER)
	await _key(KEY_E)
	_check(settings.binding_of("keyboard", &"parry") == "key:69" and settings.binding_of("keyboard", &"jump") == "mouse:2", "swap")
	_check(_message() == "PARER a pris E, SAUTER a pris CLIC DROIT.", "the swap line: %s" % _message())
	# Escape cancels, nothing changes, the page stays.
	await _key(KEY_ENTER)
	await _key(KEY_ESCAPE)
	_check(page.capturing == &"" and settings.binding_of("keyboard", &"parry") == "key:69", "Escape cancels")
	_check(menu.stack().top() == page, "and the page stays")
	# Gamepad.
	await _pad(JOY_BUTTON_DPAD_DOWN)
	page.rows[&"parry"].grab_focus()
	await _pad(JOY_BUTTON_A)
	_check(page.capturing == &"parry" and _value(&"parry") == "APPUIE SUR UN BOUTON", "A starts the capture")
	await _pad(JOY_BUTTON_A)
	_check(settings.binding_of("gamepad", &"parry") == "button:0" and settings.binding_of("gamepad", &"jump") == "button:1", "gamepad swap")
	_check(_message() == "PARER a pris A, SAUTER a pris B.", "the gamepad swap line: %s" % _message())


func _refusals() -> void:
	await _key(KEY_DOWN)
	page.rows[&"jump"].grab_focus()
	await _key(KEY_ENTER)
	await _key(KEY_F5)
	_check(page.capturing == &"jump" and _message() == "F5 est réservée. Essaie une autre touche.", "reserved: %s" % _message())
	await _key(KEY_ESCAPE)
	# The exception to the swap: Pause on Escape cannot take a used key.
	page.rows[&"pause"].grab_focus()
	await _key(KEY_ENTER)
	await _key(KEY_A)
	_check(settings.binding_of("keyboard", &"pause") == "key:%d" % KEY_ESCAPE and settings.binding_of("keyboard", &"left") == "key:65",
			"nothing changes")
	_check(_message() == "PAUSE ne peut pas prendre A : GAUCHE l'utilise, et ÉCHAP reste réservée au menu.", "held: %s" % _message())


# Task 29: gamepad only; 10 to 60 by 5, stops at both ends; the move is one of two.
func _move_and_dead_zone() -> void:
	await _key(KEY_DOWN)
	_check(not page.rows[&"move"].visible and not page.rows[&"dead_zone"].visible, "not on the keyboard page")
	await _pad(JOY_BUTTON_DPAD_DOWN)
	_check(page.rows[&"move"].visible and page.rows[&"dead_zone"].visible, "on the gamepad page")
	page.rows[&"move"].grab_focus()
	_check(_value(&"move") == "STICK GAUCHE", "the left stick")
	await _pad(JOY_BUTTON_DPAD_RIGHT)
	_check(settings.move() == "dpad" and _value(&"move") == "CROIX", "Right: the d-pad")
	await _pad(JOY_BUTTON_A)
	_check(settings.move() == "left_stick", "A: back to the stick")
	page.rows[&"dead_zone"].grab_focus()
	_check(_value(&"dead_zone") == "25 %", "25 %")
	await _pad(JOY_BUTTON_DPAD_RIGHT)
	_check(settings.dead_zone() == 30 and _value(&"dead_zone") == "30 %", "by 5")
	for i in 12:
		await _pad(JOY_BUTTON_DPAD_RIGHT)
	_check(settings.dead_zone() == 60, "stops at 60")
	for i in 14:
		await _pad(JOY_BUTTON_DPAD_LEFT)
	_check(settings.dead_zone() == 10, "stops at 10")


func _reset_all() -> void:
	settings.set_dead_zone(40)
	page.rows[&"reset"].grab_focus()
	await _key(KEY_ENTER)
	_check(settings.bindings("keyboard") == Touches.defaults("keyboard") and settings.bindings("gamepad") == Touches.defaults("gamepad")
			and settings.dead_zone() == 25, "TOUT RÉINITIALISER: both devices and the dead zone")
	_check(_value(&"jump") == "ESPACE" and _message().contains("origine"), "the page shows it: %s" % _message())


func _to_window(point: Vector2) -> Vector2:
	return root.get_final_transform() * point


func _hover(control: Control) -> void:
	var event := InputEventMouseMotion.new()
	event.position = _to_window(control.get_global_rect().get_center())
	event.global_position = event.position
	event.relative = Vector2(20, 20)
	_send(event)
	await process_frame


func _click(control: Control, button := MOUSE_BUTTON_LEFT) -> void:
	await _hover(control)
	for down in [true, false]:
		var event := InputEventMouseButton.new()
		event.position = _to_window(control.get_global_rect().get_center())
		event.global_position = event.position
		event.button_index = button
		event.pressed = down
		event.button_mask = (1 << (button - 1)) if down else 0
		_send(event)
	await process_frame


# Task 28, the mouse alone: hover, a click on a row, a mouse button captured, the reset clicked.
func _with_the_mouse() -> void:
	# From the gamepad page: the first motion brings the keyboard and mouse page.
	await _pad(JOY_BUTTON_DPAD_DOWN)
	await _hover(page.rows[&"jump"])
	_check(_shown() == KEYBOARD_ROWS, "the mouse shows the keyboard page")
	await process_frame
	for id in [&"left", &"parry", &"jump", &"reset"]:
		await _hover(page.rows[id])
		_check(_focus() == page.rows[id], "hover gives the focus to %s" % id)
	await _click(page.rows[&"jump"])
	_check(page.capturing == &"jump", "a click on the row starts the capture, not captured itself")
	_check(settings.binding_of("keyboard", &"jump") == "key:32", "nothing bound by the validating click")
	await _click(page.rows[&"jump"], MOUSE_BUTTON_MIDDLE)
	_check(page.capturing == &"" and settings.binding_of("keyboard", &"jump") == "mouse:3", "the middle click is captured")
	await _click(page.rows[&"action"])
	await _click(page.rows[&"action"], MOUSE_BUTTON_RIGHT)
	_check(settings.binding_of("keyboard", &"action") == "mouse:2" and settings.binding_of("keyboard", &"parry") == "mouse:1",
			"a right click is captured and swapped")
	_check(menu.stack().top() == page, "and the page stays")
	await _click(page.rows[&"reset"])
	_check(settings.bindings("keyboard") == Touches.defaults("keyboard"), "a click on TOUT RÉINITIALISER")


func _leaving() -> void:
	page.rows[&"jump"].grab_focus()
	await _key(KEY_ENTER)
	menu.stack().reset()
	await process_frame
	await process_frame
	_check(menu.get_node_or_null("KeyCapture") == null, "closing the page ends the capture")

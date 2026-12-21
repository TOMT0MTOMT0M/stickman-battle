extends SceneTree
## Les touches dans une partie (spec 008, tâche 26 ; ADR 0020, points 3 et 5) : la table est donnée
## au lecteur au départ et quand les touches changent, jamais autrement ; Pause est lue par le
## MenuRoot, Échap et Start restent actifs. Jamais le vrai `settings.cfg`.
## Run: godot --headless --path godot --script res://tests/controls_game_test.gd

const MenuRootScene := preload("res://menus/menu_root.tscn")
const Launch := preload("res://launch.gd")
const KeyCapture := preload("res://menus/key_capture.gd")
const TEST_PATH := "user://test_controls_game.cfg"

var failures := 0
var settings: Node
var menu: Node
var reader: Node


func _init() -> void:
	await process_frame
	root.size = Vector2i(1152, 648)
	settings = root.get_node("Reglages")
	settings.use_test_path(TEST_PATH)
	DirAccess.remove_absolute(TEST_PATH)
	# Set before the game: given to the reader at its start.
	settings.set_binding("keyboard", &"jump", "key:%d" % KEY_E)
	menu = MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	var display := SimDisplay.new()
	var result: Dictionary = Launch.sandbox(display, 0)
	menu.start_game(display, result)
	await process_frame
	reader = menu.game.get_node("InputReader")
	reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
	menu.game.silence()
	await _remapped_keys_are_read()
	await _only_key_changes_release()
	await _pause_key()
	await _pause_on_a_menu_key()
	await _pause_on_gamepad()
	await _a_trigger_held_through_the_menu()
	await _pause_trigger_is_never_stale()
	menu.leave_game()
	root.remove_child(menu)
	menu.free()
	for i in 6:
		await process_frame
	settings.reset_controls()
	DirAccess.remove_absolute(TEST_PATH)
	if failures == 0:
		print("controls game ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


func _send(event: InputEvent) -> void:
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func _key(code: int, pressed: bool, echo := false) -> void:
	var event := InputEventKey.new()
	event.physical_keycode = code
	event.keycode = code
	event.pressed = pressed
	event.echo = echo
	_send(event)


func _tap(code: int) -> void:
	_key(code, true)
	_key(code, false)
	await process_frame


func _button(index: int) -> void:
	for down in [true, false]:
		var event := InputEventJoypadButton.new()
		event.button_index = index
		event.pressed = down
		_send(event)
	await process_frame


func _trigger(axis: int, value: float) -> void:
	var event := InputEventJoypadMotion.new()
	event.axis = axis
	event.axis_value = value
	_send(event)
	await process_frame


func _mouse(index: int) -> void:
	for down in [true, false]:
		var event := InputEventMouseButton.new()
		event.button_index = index
		event.pressed = down
		event.position = Vector2(400, 300)
		_send(event)
	await process_frame


func _ids() -> Array:
	return menu.stack().ids()


func _held(name: String) -> bool:
	return reader.take_step()[name + "_held"]


func _remapped_keys_are_read() -> void:
	_key(KEY_E, true)
	_check(_held("jump"), "E jumps")
	_key(KEY_E, false)
	_key(KEY_SPACE, true)
	_check(not _held("jump"), "Space no longer does")
	_key(KEY_SPACE, false)


# set_bindings releases everything: it must only be called when the keys change.
func _only_key_changes_release() -> void:
	_key(KEY_E, true)
	_check(_held("jump"), "held")
	settings.set_value(&"volume_music", 40)
	_check(_held("jump"), "a volume changed: still held")
	settings.set_value(&"show_fps", true)
	settings.toggle_fullscreen()
	_check(_held("jump"), "F11's setting changed: still held")
	settings.set_binding("keyboard", &"jump", "key:%d" % KEY_E)
	_check(_held("jump"), "the same key given again: still held")
	settings.set_dead_zone(settings.dead_zone())
	_check(_held("jump"), "the same dead zone: still held")
	settings.reset_all()
	_check(_held("jump"), "the reset of the options: still held")
	settings.set_binding("keyboard", &"parry", "key:%d" % KEY_F)
	_check(not _held("jump"), "another key bound: everything is released")
	_key(KEY_E, false)
	_key(KEY_E, true)
	_check(_held("jump"), "a new press works")
	_key(KEY_E, false)
	await process_frame


func _pause_key() -> void:
	settings.set_binding("keyboard", &"pause", "key:%d" % KEY_P)
	_check(_ids().is_empty(), "no menu before")
	_key(KEY_P, true)
	_key(KEY_P, true, true)
	await process_frame
	_check(_ids() == [&"in_game"], "P opens the menu, once (%s)" % [_ids()])
	_key(KEY_P, false)
	await _tap(KEY_P)
	_check(_ids().is_empty(), "P closes it")
	await _tap(KEY_ESCAPE)
	_check(_ids() == [&"in_game"], "Escape still opens it")
	await _tap(KEY_ESCAPE)
	_check(_ids().is_empty(), "and closes it")
	settings.set_binding("keyboard", &"pause", "mouse:%d" % MOUSE_BUTTON_MIDDLE)
	await _mouse(MOUSE_BUTTON_MIDDLE)
	_check(_ids() == [&"in_game"], "the middle click opens it (%s)" % [_ids()])
	await _mouse(MOUSE_BUTTON_MIDDLE)
	_check(_ids().is_empty(), "and closes it")


# Pause on a key of the menus: it opens, and inside the menu the key keeps its menu meaning.
func _pause_on_a_menu_key() -> void:
	settings.set_binding("keyboard", &"pause", "key:%d" % KEY_DOWN)
	await _tap(KEY_DOWN)
	_check(_ids() == [&"in_game"], "the arrow opens the menu")
	var first := root.gui_get_focus_owner()
	await _tap(KEY_DOWN)
	_check(_ids() == [&"in_game"] and root.gui_get_focus_owner() != first, "in the menu the arrow moves the focus")
	await _tap(KEY_ESCAPE)
	_check(_ids().is_empty(), "Escape closes")
	settings.reset_controls()


func _pause_on_gamepad() -> void:
	settings.set_binding("gamepad", &"pause", "axis:%d" % JOY_AXIS_TRIGGER_LEFT)
	await _trigger(JOY_AXIS_TRIGGER_LEFT, 0.4)
	_check(_ids().is_empty(), "below 0.5: nothing")
	await _trigger(JOY_AXIS_TRIGGER_LEFT, 0.7)
	await _trigger(JOY_AXIS_TRIGGER_LEFT, 0.9)
	await _trigger(JOY_AXIS_TRIGGER_LEFT, 1.0)
	_check(_ids() == [&"in_game"], "one pull opens once (%s)" % [_ids()])
	await _trigger(JOY_AXIS_TRIGGER_LEFT, 0.0)
	_check(_ids() == [&"in_game"], "releasing changes nothing")
	await _trigger(JOY_AXIS_TRIGGER_LEFT, 1.0)
	_check(_ids().is_empty(), "the next pull closes")
	await _trigger(JOY_AXIS_TRIGGER_LEFT, 0.0)
	await _button(JOY_BUTTON_START)
	_check(_ids() == [&"in_game"], "Start still opens it")
	await _button(JOY_BUTTON_START)
	_check(_ids().is_empty(), "and closes it")
	# Pause on A (after a free button): in the menu A validates, it does not just close.
	settings.set_binding("gamepad", &"pause", "button:%d" % JOY_BUTTON_LEFT_SHOULDER)
	settings.set_binding("gamepad", &"pause", "button:%d" % JOY_BUTTON_A)
	await _button(JOY_BUTTON_A)
	_check(_ids() == [&"in_game"], "A opens the menu")
	menu.stack().top().get_node("List/Options").grab_focus()
	await _button(JOY_BUTTON_A)
	_check(_ids() == [&"in_game", &"options"], "A validates in the menu (%s)" % [_ids()])
	menu.stack().reset()
	settings.reset_controls()


# A trigger still held when the menu closes is not a new press (held before, or pulled inside).
func _a_trigger_held_through_the_menu() -> void:
	var rt := JOY_AXIS_TRIGGER_RIGHT
	for pulled_before in [true, false]:
		if pulled_before:
			await _trigger(rt, 1.0)
		await _tap(KEY_ESCAPE)
		if not pulled_before:
			await _trigger(rt, 1.0)
		await _tap(KEY_ESCAPE)
		reader.take_step()
		_send_trigger(rt, 0.95)
		var step: Dictionary = reader.take_step()
		_check(not step["defense_pressed"] and not step["defense_held"], "held through the menu: no new dash (%s)" % pulled_before)
		_send_trigger(rt, 0.0)
		_send_trigger(rt, 1.0)
		_check(reader.take_step()["defense_pressed"], "a new pull dashes")
		await _trigger(rt, 0.0)


func _send_trigger(axis: int, value: float) -> void:
	var event := InputEventJoypadMotion.new()
	event.axis = axis
	event.axis_value = value
	_send(event)


# The Pause trigger released while a capture ate its events, or a pad unplugged while it was
# pulled: the next pull still counts.
func _pause_trigger_is_never_stale() -> void:
	var lt := JOY_AXIS_TRIGGER_LEFT
	settings.set_binding("gamepad", &"pause", "axis:%d" % lt)
	await _trigger(lt, 1.0)
	_check(_ids() == [&"in_game"], "the pull opens")
	var capture: Node = KeyCapture.new()
	menu.add_child(capture)
	capture.start("keyboard", &"jump")
	await _trigger(lt, 0.0)
	capture.cancel()
	menu.remove_child(capture)
	capture.free()
	await _tap(KEY_ESCAPE)
	_check(_ids().is_empty(), "closed")
	await _trigger(lt, 1.0)
	_check(_ids() == [&"in_game"], "released during a capture: the next pull opens (%s)" % [_ids()])
	await _tap(KEY_ESCAPE)
	# Unplugged while pulled: no release event ever comes.
	Input.joy_connection_changed.emit(0, false)
	await _trigger(lt, 1.0)
	_check(_ids() == [&"in_game"], "after unplugging, the next pull opens (%s)" % [_ids()])
	await _trigger(lt, 0.0)
	await _tap(KEY_ESCAPE)
	settings.reset_controls()

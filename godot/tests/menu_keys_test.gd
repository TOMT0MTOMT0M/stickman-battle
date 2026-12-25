extends SceneTree
## End of the menu navigation (spec 008, criteria 6 to 9; Hugo, answers 55 and 56), with real events:
## quitting from the title screen, ZQSD by physical position, the hidden cursor and the hover.
## The program is never closed: `quit_call` of MenuRoot is replaced. No display, no real duration.
## Run: godot --headless --path godot --script res://tests/menu_keys_test.gd

const MenuRootScene := preload("res://menus/menu_root.tscn")
const InputSource := preload("res://menus/input_source.gd")

## Counts the close requests it receives, like main.gd which writes its report on one.
const PROBE := "extends Node\nvar closes := 0\nfunc _notification(what):\n\tif what == NOTIFICATION_WM_CLOSE_REQUEST:\n\t\tcloses += 1\n"

var failures := 0
var quits := 0


func _init() -> void:
	await process_frame
	root.size = Vector2i(1152, 648)
	await process_frame
	await _quit_from_the_title()
	await _letters_walk_the_lists()
	await _letters_type_in_a_field()
	await _letters_stay_capturable()
	await _held_letters()
	await _cursor_and_hover()
	if failures == 0:
		print("menu keys ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


func _send(event: InputEvent) -> void:
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func _key_event(code: Key, down: bool, echo := false, unicode := 0) -> void:
	var e := InputEventKey.new()
	e.keycode = code
	e.physical_keycode = code
	e.unicode = unicode
	e.pressed = down
	e.echo = echo
	_send(e)


func _key(code: Key, unicode := 0) -> void:
	_key_event(code, true, false, unicode)
	_key_event(code, false)
	await process_frame


func _pad_event(button: JoyButton, down: bool) -> void:
	var e := InputEventJoypadButton.new()
	e.button_index = button
	e.pressed = down
	_send(e)


func _pad(button: JoyButton) -> void:
	_pad_event(button, true)
	_pad_event(button, false)
	await process_frame


## `at` is a point of the 1920 x 1080 interface, `relative` the movement in the same units.
func _motion(at: Vector2, relative := Vector2(20.0, 20.0)) -> void:
	var e := InputEventMouseMotion.new()
	e.position = root.get_final_transform() * at
	e.global_position = e.position
	e.relative = relative * root.get_final_transform().get_scale()
	_send(e)
	await process_frame


func _button(at: Vector2, button: MouseButton) -> void:
	for down in [true, false]:
		var e := InputEventMouseButton.new()
		e.position = root.get_final_transform() * at
		e.global_position = e.position
		e.button_index = button
		e.pressed = down
		_send(e)
	await process_frame
	await process_frame


func _open(screens: Array = []) -> Node:
	var menu := MenuRootScene.instantiate()
	menu.quit_call = func(): quits += 1
	root.add_child(menu)
	await process_frame
	for id in screens:
		menu.push(id)
		await process_frame
	menu.finish_transitions()
	await process_frame
	return menu


func _close(menu: Node) -> void:
	root.remove_child(menu)
	menu.free()
	await process_frame


func _focus() -> Control:
	return root.gui_get_focus_owner()


func _at(menu: Node, path: String) -> Control:
	return menu.stack().top().get_node(path)


# --- criterion 6: back on the title screen ---

func _quit_from_the_title() -> void:
	var probe := Node.new()
	var script := GDScript.new()
	script.source_code = PROBE
	script.reload()
	probe.set_script(script)
	root.add_child(probe)
	var menu := await _open()
	var stack: Node = menu.stack()
	for way in ["escape", "pad_b", "right click"]:
		match way:
			"escape":
				_key_event(KEY_ESCAPE, true)
			"pad_b":
				_pad_event(JOY_BUTTON_B, true)
			_:
				await _button(Vector2(1900.0, 540.0), MOUSE_BUTTON_RIGHT)
		await process_frame
		_check(stack.ids() == [&"title", &"quit_game"], "%s asks to quit (%s)" % [way, stack.ids()])
		_check(_focus() == _at(menu, "List/Stay"), "%s: the focus is on staying" % way)
		# The press that opened the question, held: its echoes and its release do nothing.
		if way == "escape":
			_key_event(KEY_ESCAPE, true, true)
			_key_event(KEY_ESCAPE, true, true)
			await process_frame
			_check(stack.depth() == 2, "a held Escape neither closes nor validates")
			_key_event(KEY_ESCAPE, false)
		elif way == "pad_b":
			_pad_event(JOY_BUTTON_B, false)
		await process_frame
		_check(stack.depth() == 2 and quits == 0, "%s: the release does nothing" % way)
		# Cancel by back.
		await _key(KEY_ESCAPE)
		_check(stack.ids() == [&"title"] and quits == 0, "%s then Escape: the title again, not 'any key' (%s)" % [way, stack.ids()])
	# Cancel by the "stay" choice, with each device.
	for way in ["enter", "pad_a", "click"]:
		await _key(KEY_ESCAPE)
		var stay := _at(menu, "List/Stay")
		match way:
			"enter":
				await _key(KEY_ENTER)
			"pad_a":
				await _pad(JOY_BUTTON_A)
			_:
				await _button(stay.get_global_rect().get_center(), MOUSE_BUTTON_LEFT)
		_check(stack.ids() == [&"title"] and quits == 0, "stay by %s: the title again (%s)" % [way, stack.ids()])
	# A validation held since before the question opened validates nothing in it.
	await _key(KEY_ESCAPE)
	_key_event(KEY_ENTER, true, true)
	_key_event(KEY_ENTER, false)
	await process_frame
	_check(stack.depth() == 2 and quits == 0 and probe.closes == 0, "a held Enter validates nothing")
	# The confirmed choice closes, by the way of a window close.
	await _key(KEY_DOWN)
	_check(_focus() == _at(menu, "List/Quit"), "down goes to the quit choice")
	await _key(KEY_ENTER)
	_check(quits == 1, "confirming closes the game once (%d)" % quits)
	_check(probe.closes == 1, "every node gets the close request first (%d)" % probe.closes)
	await _close(menu)
	root.remove_child(probe)
	probe.free()


# --- criterion 9: ZQSD by physical position ---

func _letters_walk_the_lists() -> void:
	var menu := await _open([&"main_menu"])
	for action in InputSource.LETTER_BINDINGS:
		var code: Key = InputSource.LETTER_BINDINGS[action]
		var count := InputMap.action_get_events(action).filter(
				func(e): return e is InputEventKey and e.physical_keycode == code).size()
		_check(count == 1, "%s is bound once to %s, even after several menus (%d)" % [code, action, count])
	var entries := _at(menu, "List").get_children()
	_check(_focus() == entries[0], "the first entry has the focus")
	for i in entries.size():
		await _key(KEY_S)
		_check(_focus() == entries[(i + 1) % entries.size()], "S goes one entry down and loops (%d)" % i)
	await _key(KEY_W)
	_check(_focus() == entries[-1], "W goes up and loops")
	# A French keyboard: the same physical key, whatever letter it types.
	var e := InputEventKey.new()
	e.physical_keycode = KEY_W
	e.keycode = KEY_Z
	e.unicode = "z".unicode_at(0)
	e.pressed = true
	_send(e)
	await process_frame
	_check(_focus() == entries[-2], "the key labelled Z of AZERTY goes up once")
	_check(menu.get_node("InputSource").last == &"keyboard_mouse", "a letter is a keyboard press")
	await _close(menu)
	# Left and right change a value.
	menu = await _open([&"options", &"options_sound"])
	var settings := root.get_node_or_null(^"Reglages")
	if settings != null:
		var before = settings.get_value(&"volume_master")
		var first: Key = KEY_A if before > 0 else KEY_D
		await _key(first)
		_check(settings.get_value(&"volume_master") != before, "A and D change a value")
		await _key(KEY_D if first == KEY_A else KEY_A)
		_check(settings.get_value(&"volume_master") == before, "and back")
	await _close(menu)


func _letters_type_in_a_field() -> void:
	for id in [&"duel_steam", &"room_udp", &"room_steam"]:
		var menu := await _open([&"main_menu", &"launch", id])
		var screen: Control = menu.stack().top()
		var fields := screen.find_children("*", "LineEdit", true, false)
		_check(not fields.is_empty(), "%s has text fields" % id)
		for field: LineEdit in fields:
			field.grab_focus()
			field.text = ""
			await process_frame
			# Physical W, A, S, D, with the letters an AZERTY keyboard types there, then QWERTY.
			var codes := [KEY_W, KEY_A, KEY_S, KEY_D]
			for letters in ["zqsd", "wasd"]:
				for i in 4:
					await _key(codes[i], letters.unicode_at(i))
			_check(field.text == "zqsdwasd", "%s/%s: the letters are typed (%s)" % [id, field.name, field.text])
			_check(_focus() == field, "%s/%s: the focus does not leave the field" % [id, field.name])
			_check(menu.stack().ids()[-1] == id, "%s: still on the screen" % id)
			# Reached with the arrows, the field is selected but not edited yet: same result.
			await _key(KEY_DOWN)
			await _key(KEY_UP)
			_check(_focus() == field and not field.is_editing(), "%s/%s: back with the arrows" % [id, field.name])
			field.text = ""
			for i in 4:
				await _key(codes[i], "zqsd".unicode_at(i))
			_check(field.text == "zqsd" and _focus() == field, "%s/%s: typed after the arrows (%s)" % [id, field.name, field.text])
		await _close(menu)


func _letters_stay_capturable() -> void:
	var settings := root.get_node_or_null(^"Reglages")
	if settings == null:
		_check(false, "the settings autoload exists")
		return
	var menu := await _open([&"options", &"options_controls"])
	var page: Control = menu.stack().top()
	for code in [KEY_W, KEY_A, KEY_S, KEY_D]:
		var row: Control = page.rows[&"jump"]
		row.grab_focus()
		await process_frame
		await _key(KEY_ENTER)
		await process_frame
		_check(page.capturing == &"jump", "%d: the capture started" % code)
		await _key(code)
		_check(page.capturing == &"", "%d ends the capture" % code)
		_check(settings.binding_of("keyboard", &"jump") == "key:%d" % code,
				"%d is captured (%s)" % [code, settings.binding_of("keyboard", &"jump")])
		_check(_focus() == row, "%d: the capture does not move the focus" % code)
	settings.reset_controls()
	await _close(menu)


# --- criterion 8: held letters and arrows (real echoes) ---

func _echoes(code: Key, count: int, unicode := 0) -> void:
	for i in count:
		_key_event(code, true, true, unicode)
		await process_frame


func _held_letters() -> void:
	# A letter held to scroll walks into a field: nothing is written, nothing is edited.
	for id in [&"duel_steam", &"room_udp", &"room_steam"]:
		var menu := await _open([&"main_menu", &"launch", id])
		var screen: Control = menu.stack().top()
		var field: LineEdit
		for code in [KEY_S, KEY_W]:
			var letter: String = "s" if code == KEY_S else "z"
			var side := SIDE_BOTTOM if code == KEY_S else SIDE_TOP
			# A button whose neighbour in that direction is a field.
			var from: Control = null
			for button: Button in screen.find_children("*", "Button", true, false):
				button.grab_focus()
				await _key(KEY_DOWN)
				await _key(KEY_UP)
				var next := button.find_valid_focus_neighbor(side)
				if next is LineEdit:
					from = button
					field = next
					break
			_check(from != null, "%s: a button leads to a field going %s" % [id, letter])
			if from == null:
				continue
			from.grab_focus()
			await process_frame
			field.text = ""
			_key_event(code, true, false, letter.unicode_at(0))
			await process_frame
			_check(_focus() == field, "%s: %s walks into the field" % [id, letter])
			await _echoes(code, 1, letter.unicode_at(0))
			_check(field.text.is_empty(), "%s: a held %s writes nothing (%s)" % [id, letter, field.text])
			_check(not field.is_editing(), "%s: a held %s does not start the edition" % [id, letter])
			await _echoes(code, 3, letter.unicode_at(0))
			_check(field.text.is_empty(), "%s: still nothing after more echoes (%s)" % [id, field.text])
			_key_event(code, false)
			await process_frame
		# During a real edition a held letter repeats.
		field.grab_focus()
		field.edit()
		field.text = ""
		_key_event(KEY_S, true, false, "s".unicode_at(0))
		await _echoes(KEY_S, 3, "s".unicode_at(0))
		_key_event(KEY_S, false)
		_check(field.text == "ssss" and _focus() == field, "%s: a held letter repeats in an edition (%s)" % [id, field.text])
		await _close(menu)
	# A captured key still held: its echoes do not leave the row.
	var settings := root.get_node_or_null(^"Reglages")
	var menu := await _open([&"options", &"options_controls"])
	var row: Control = menu.stack().top().rows[&"jump"]
	for code in [KEY_S, KEY_W, KEY_DOWN, KEY_UP]:
		row.grab_focus()
		await process_frame
		await _key(KEY_ENTER)
		await process_frame
		_key_event(code, true)
		await process_frame
		await _echoes(code, 3)
		_check(_focus() == row, "%d captured and held: the focus stays on the row" % code)
		_key_event(code, false)
		await process_frame
		await _key(code)
		_check(_focus() != row, "%d released: it navigates again" % code)
	settings.reset_controls()
	await _close(menu)


# --- criterion 9 (answer 56): the cursor and the hover ---

func _cursor_and_hover() -> void:
	var menu := await _open([&"main_menu"])
	var source: Node = menu.get_node("InputSource")
	var entries := _at(menu, "List").get_children()
	var over: Control = entries[3]
	var center: Vector2 = over.get_global_rect().get_center()
	_check(not source.cursor_hidden, "the cursor shows before any press")
	await _motion(center)
	_check(_focus() == over, "the mouse over an entry selects it")
	# A key hides the cursor; the resting pointer takes nothing back.
	await _key(KEY_DOWN)
	_check(source.cursor_hidden, "a key hides the cursor")
	_check(_focus() == entries[4], "and moves the focus")
	await _motion(center, Vector2.ZERO)
	await _motion(center, Vector2(1.0, 0.0))
	_check(source.cursor_hidden and _focus() == entries[4], "a still or sub-pixel mouse changes nothing")
	menu.push(&"coming_soon")
	await process_frame
	menu.pop()
	menu.finish_transitions()  # the motions below aim at where the entries are
	await process_frame
	await process_frame
	_check(_focus() == entries[4], "a screen that reopens under a hidden cursor keeps its focus")
	await _motion(center)
	_check(not source.cursor_hidden and _focus() == over, "a real motion brings the cursor back and selects")
	# The mouse, then an arrow in the same frame: the arrow keeps the focus.
	entries[0].grab_focus()
	var motion := InputEventMouseMotion.new()
	motion.position = root.get_final_transform() * center
	motion.global_position = motion.position
	motion.relative = Vector2(20.0, 20.0)
	_send(motion)
	_key_event(KEY_DOWN, true)
	_key_event(KEY_DOWN, false)
	await process_frame
	await process_frame
	_check(source.cursor_hidden and _focus() != over, "a key after the motion, same frame: the hover takes nothing")
	await _motion(center)
	await _pad(JOY_BUTTON_DPAD_UP)
	_check(source.cursor_hidden, "a gamepad button hides the cursor")
	await _button(Vector2(1900.0, 20.0), MOUSE_BUTTON_LEFT)
	_check(not source.cursor_hidden, "a click brings it back")
	var stick := InputEventJoypadMotion.new()
	stick.axis = JOY_AXIS_LEFT_Y
	stick.axis_value = 0.2
	_send(stick)
	_check(not source.cursor_hidden, "stick drift hides nothing")
	await _key(KEY_DOWN)
	# Leaving the menus for a game: the cursor behaves as before, whatever is pressed.
	menu.stack().reset()
	await process_frame
	_check(not source.cursor_hidden, "no menu: the cursor is visible")
	await _key(KEY_DOWN)
	_check(not source.cursor_hidden, "no menu: a key does not hide it")
	menu.push(&"title")
	_check(source.cursor_hidden, "a menu opened after a key hides it again")
	await _close(menu)

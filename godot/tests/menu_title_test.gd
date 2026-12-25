extends SceneTree
## Title screen and main menu (spec 008 tasks 15 and 16): any key opens the main menu once, every
## entry opens the right screen and back puts the focus on the entry it came from, the selected
## entry is bigger than the others, the mouse selects, back goes to the title screen, back on the
## title asks to quit. No display,
## no real duration. Run: godot --headless --path godot --script res://tests/menu_title_test.gd

const MenuScreens := preload("res://menus/menu_screens.gd")
const MenuRootScene := preload("res://menus/menu_root.tscn")
const MainMenu := preload("res://menus/screens/main_menu_screen.gd")
const InputSourceScript := preload("res://menus/input_source.gd")

var failures := 0


func _init() -> void:
	await process_frame
	await _any_key_opens_once()
	await _entries_open_their_screen()
	await _selection_is_bigger()
	await _mouse_selects()
	await _back_to_title()
	if failures == 0:
		print("menu title ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


func _send(event: InputEvent) -> void:
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func _key(code: Key, down: bool, echo := false) -> void:
	var e := InputEventKey.new()
	e.keycode = code
	e.physical_keycode = code
	e.pressed = down
	e.echo = echo
	_send(e)


func _action(name: StringName, down: bool) -> void:
	var e := InputEventAction.new()
	e.action = name
	e.pressed = down
	_send(e)


func _open_menu() -> Node:
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	return menu


func _close_menu(menu: Node) -> void:
	root.remove_child(menu)
	menu.free()
	await process_frame


func _focus() -> Control:
	return root.gui_get_focus_owner()


## Title screen: a key, a gamepad button or a click opens the main menu once; echoes of a key held
## since before do not; back asks to quit and is not "any key".
func _any_key_opens_once() -> void:
	for kind in ["key", "joypad", "mouse"]:
		var menu := await _open_menu()
		var stack: Node = menu.stack()
		_check(stack.ids() == [&"title"], "the menu opens on the title screen")
		# A key held since before the screen opened sends only echoes.
		_key(KEY_A, true, true)
		_key(KEY_A, true, true)
		await process_frame
		_check(stack.depth() == 1, "echoes of a held key open nothing")
		await _pad_tap(JOY_BUTTON_B)
		_check(stack.ids() == [&"title", &"quit_game"], "back on the title screen asks to quit (%s)" % [stack.ids()])
		await _pad_tap(JOY_BUTTON_B)
		_check(stack.ids() == [&"title"], "back again returns to the title screen")
		_key(KEY_ESCAPE, true)
		_key(KEY_ESCAPE, false)
		await process_frame
		_check(stack.ids() == [&"title", &"quit_game"], "the back key is not 'any key' (%s)" % [stack.ids()])
		_key(KEY_ESCAPE, true)
		_key(KEY_ESCAPE, false)
		await process_frame
		match kind:
			"key":
				_key(KEY_ENTER, true)
				_key(KEY_ENTER, true, true)
				_key(KEY_ENTER, false)
			"joypad":
				var j := InputEventJoypadButton.new()
				j.button_index = JOY_BUTTON_A
				j.pressed = true
				_send(j)
				var up := InputEventJoypadButton.new()
				up.button_index = JOY_BUTTON_A
				up.pressed = false
				_send(up)
			"mouse":
				var m := InputEventMouseButton.new()
				m.button_index = MOUSE_BUTTON_LEFT
				m.pressed = true
				m.position = Vector2(300, 300)
				_send(m)
		await process_frame
		_check(stack.ids() == [&"title", &"main_menu"], "%s: any press opens the main menu once (%s)" % [kind, stack.ids()])
		# The same press did not validate anything in the main menu.
		_check(stack.top().get_node("List/Online") == _focus(), "%s: the first entry has the focus" % kind)
		_check(stack.depth() == 2, "%s: still on the main menu" % kind)
		await _close_menu(menu)


func _main_menu() -> Array:
	var menu := await _open_menu()
	menu.push(&"main_menu")
	await process_frame
	return [menu, menu.stack().top()]


func _tap(name: StringName) -> void:
	_action(name, true)
	_action(name, false)
	await process_frame


## Each entry opens the right screen with its section; back brings the focus back to it.
func _entries_open_their_screen() -> void:
	var made := await _main_menu()
	var menu: Node = made[0]
	var screen: Control = made[1]
	var stack: Node = menu.stack()
	var list: Control = screen.get_node("List")
	_check(list.get_child_count() == MainMenu.ENTRIES.size(), "five entries")
	for button: Button in list.get_children():
		button.grab_focus()
		await process_frame
		await _pad_tap(JOY_BUTTON_A)
		var expected: Array = MainMenu.ENTRIES[button.name]
		_check(stack.ids()[-1] == expected[0], "%s opens %s (%s)" % [button.name, expected[0], stack.ids()])
		if expected[0] == &"coming_soon":
			_check(stack.top().section == expected[1]["section"], "%s: the section is passed on" % button.name)
			_check(_focus() == stack.top().get_node("Box/Back"), "%s: Back has the focus" % button.name)
		await _pad_tap(JOY_BUTTON_B)
		_check(stack.ids() == [&"title", &"main_menu"], "%s: back returns to the main menu" % button.name)
		_check(_focus() == button, "%s: the focus is back on the entry" % button.name)
	await _close_menu(menu)


func _size(button: Button) -> int:
	return button.get_theme_font_size("font_size")


## The selected entry is bigger than the others, and the rows do not move with the focus.
func _selection_is_bigger() -> void:
	var made := await _main_menu()
	var menu: Node = made[0]
	var list: Control = made[1].get_node("List")
	var buttons := list.get_children()
	await process_frame  # containers sort their children at the end of the frame
	var tops := []
	for b: Button in buttons:
		tops.append(b.position.y)
	for selected: Button in buttons:
		selected.grab_focus()
		await process_frame
		for b: Button in buttons:
			if b == selected:
				_check(_size(b) == MainMenu.SIZE_SELECTED, "%s: selected size" % b.name)
			else:
				_check(_size(b) < _size(selected), "%s is smaller than the selection %s" % [b.name, selected.name])
		for i in buttons.size():
			_check(is_equal_approx(buttons[i].position.y, tops[i]), "row %d does not move with the focus" % i)
	# All entries are inside the 1920 x 1080 zone.
	for b: Button in buttons:
		var rect := b.get_global_rect()
		rect.position -= menu.ui_root().get_global_rect().position
		_check(Rect2(0, 0, 1920, 1080).encloses(rect), "%s is inside the zone (%s)" % [b.name, rect])
	await _close_menu(menu)


## The mouse over an entry selects it.
func _mouse_selects() -> void:
	root.size = Vector2i(1152, 648)
	await process_frame
	var made := await _main_menu()
	var menu: Node = made[0]
	var button: Button = made[1].get_node("List/Pass")
	var motion := InputEventMouseMotion.new()
	motion.position = root.get_final_transform() * button.get_global_rect().get_center()
	motion.global_position = motion.position
	motion.relative = Vector2(20.0, 20.0)
	_send(motion)
	await process_frame
	_check(_focus() == button, "the mouse over an entry gives it the focus")
	_check(_size(button) == MainMenu.SIZE_SELECTED, "the entry under the mouse looks selected")
	await _close_menu(menu)


func _back_to_title() -> void:
	var made := await _main_menu()
	var menu: Node = made[0]
	await _pad_tap(JOY_BUTTON_B)
	_check(menu.stack().ids() == [&"title"], "back on the main menu returns to the title screen")
	await _pad_tap(JOY_BUTTON_B)
	_check(menu.stack().ids() == [&"title", &"quit_game"], "back on the title screen asks to quit")
	await _close_menu(menu)


## A real gamepad button (the menus bind A and B to ui_accept and ui_cancel at runtime).
func _pad_tap(button: JoyButton) -> void:
	InputSourceScript.bind_gamepad_actions()
	for down in [true, false]:
		var e := InputEventJoypadButton.new()
		e.button_index = button
		e.pressed = down
		Input.parse_input_event(e)
		Input.flush_buffered_events()
	await process_frame

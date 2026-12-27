extends SceneTree
## Spec 008 task 5: gamepad bindings of the menu actions, last device, shared help bar. Real
## events only (InputEventJoypadButton, JoypadMotion, Key, MouseMotion), never InputEventAction.
## No display, no real duration. Run: godot --headless --path godot --script res://tests/menu_input_test.gd

const MenuRootScene := preload("res://menus/menu_root.tscn")
const InputSource := preload("res://menus/input_source.gd")
const HelpBar := preload("res://menus/menu_help_bar.gd")
const MenuText := preload("res://menus/menu_text.gd")
const MenuScreens := preload("res://menus/menu_screens.gd")

const PAD_TEXTS := ["A", "B", "Croix haut/bas"]

var failures := 0
var _widest := 0.0


func _init() -> void:
	await process_frame
	await _bindings_once()
	await _gamepad_only_journey()
	await _keyboard_only_journey()
	await _device_switch_and_bar()
	await _noise_does_not_switch()
	await _forms_help()
	await _names_match_input_map()
	await _one_key_one_word()
	if failures == 0:
		print("menu input ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


# --- real events ---

func _send(event: InputEvent) -> void:
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func _pad(button: JoyButton) -> void:
	for down in [true, false]:
		var e := InputEventJoypadButton.new()
		e.button_index = button
		e.pressed = down
		_send(e)
	await process_frame


func _axis(axis: JoyAxis, value: float) -> void:
	var e := InputEventJoypadMotion.new()
	e.axis = axis
	e.axis_value = value
	_send(e)
	await process_frame


func _key(code: Key) -> void:
	for down in [true, false]:
		var e := InputEventKey.new()
		e.keycode = code
		e.physical_keycode = code
		e.pressed = down
		_send(e)
	await process_frame


func _mouse(relative: Vector2) -> void:
	var e := InputEventMouseMotion.new()
	e.position = Vector2(1900, 1070)
	e.global_position = e.position
	# Godot hands the event to the nodes in viewport units: send the window's pixels that give
	# `relative` there.
	e.relative = relative * root.get_final_transform().get_scale()
	_send(e)
	await process_frame


func _open() -> Node:
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	return menu


func _close(menu: Node) -> void:
	root.remove_child(menu)
	menu.free()
	await process_frame


func _focus() -> Control:
	return root.gui_get_focus_owner()


func _source(menu: Node) -> Node:
	return menu.get_node("InputSource")


func _bar(menu: Node) -> Node:
	return menu.ui_root().get_node("HelpBar")


func _keys_shown(menu: Node) -> Array:
	var out := []
	for pair in _bar(menu).shown:
		out.append(pair[0])
	return out


func _count(action: StringName, button: JoyButton) -> int:
	var n := 0
	for e in InputMap.action_get_events(action):
		if e is InputEventJoypadButton and e.button_index == button:
			n += 1
	return n


# --- tests ---

func _bindings_once() -> void:
	var first := await _open()
	_check(_count(&"ui_accept", JOY_BUTTON_A) == 1, "A is bound to ui_accept once")
	_check(_count(&"ui_cancel", JOY_BUTTON_B) == 1, "B is bound to ui_cancel once")
	await _close(first)
	var second := await _open()
	var third := await _open()
	_check(_count(&"ui_accept", JOY_BUTTON_A) == 1, "A not doubled after reopening")
	_check(_count(&"ui_cancel", JOY_BUTTON_B) == 1, "B not doubled after reopening")
	_check(InputSource.bind_gamepad_actions() == 0, "a third call adds nothing")
	await _close(second)
	await _close(third)
	# The D-pad and the left stick were already bound by Godot.
	for pair in [[&"ui_up", JOY_BUTTON_DPAD_UP], [&"ui_down", JOY_BUTTON_DPAD_DOWN], [&"ui_left", JOY_BUTTON_DPAD_LEFT], [&"ui_right", JOY_BUTTON_DPAD_RIGHT]]:
		_check(_count(pair[0], pair[1]) == 1, "%s has its D-pad button" % pair[0])
	_check(InputMap.action_get_deadzone(&"ui_down") >= 0.5, "stick dead zone is at least 0.5")


func _gamepad_only_journey() -> void:
	var menu := await _open()
	var stack: Node = menu.stack()
	await _pad(JOY_BUTTON_A)
	_check(stack.ids() == [&"title", &"main_menu"], "A on the title opens the main menu (%s)" % [stack.ids()])
	_check(_source(menu).last == &"gamepad", "the title press already switched to the gamepad")
	_check(_keys_shown(menu) == ["A", "B"], "main menu bar shows A and B (%s)" % [_keys_shown(menu)])
	var first := _focus()
	await _pad(JOY_BUTTON_DPAD_DOWN)
	_check(_focus() != first and _focus() != null, "D-pad down moves the focus")
	await _pad(JOY_BUTTON_DPAD_UP)
	_check(_focus() == first, "D-pad up moves back")
	await _axis(JOY_AXIS_LEFT_Y, 0.3)
	_check(_focus() == first, "a stick under the dead zone moves nothing")
	await _axis(JOY_AXIS_LEFT_Y, 1.0)
	await _axis(JOY_AXIS_LEFT_Y, 0.0)
	_check(_focus() != first, "the left stick moves the focus")
	await _axis(JOY_AXIS_LEFT_Y, -1.0)
	await _axis(JOY_AXIS_LEFT_Y, 0.0)
	_check(_focus() == first, "the left stick moves back")
	await _pad(JOY_BUTTON_A)
	_check(stack.ids() == [&"title", &"main_menu", &"launch"], "A validates an entry (%s)" % [stack.ids()])
	await _pad(JOY_BUTTON_B)
	_check(stack.ids() == [&"title", &"main_menu"], "B goes back to the main menu")
	await _pad(JOY_BUTTON_B)
	_check(stack.ids() == [&"title"], "B goes back to the title")
	await _pad(JOY_BUTTON_B)
	_check(stack.ids() == [&"title", &"quit_game"], "B on the title asks to quit")
	await _close(menu)


func _keyboard_only_journey() -> void:
	var menu := await _open()
	var stack: Node = menu.stack()
	await _key(KEY_ENTER)
	_check(stack.ids() == [&"title", &"main_menu"], "a key on the title opens the main menu")
	_check(_source(menu).last == &"keyboard_mouse", "keyboard is the device")
	_check(_keys_shown(menu) == ["Entrée", "Échap"], "main menu bar shows Entrée and Échap (%s)" % [_keys_shown(menu)])
	var first := _focus()
	await _key(KEY_DOWN)
	_check(_focus() != first, "Down moves the focus")
	await _key(KEY_UP)
	await _key(KEY_ENTER)
	_check(stack.ids() == [&"title", &"main_menu", &"launch"], "Enter validates an entry")
	await _key(KEY_ESCAPE)
	_check(stack.ids() == [&"title", &"main_menu"], "Escape goes back")
	await _key(KEY_ESCAPE)
	_check(stack.ids() == [&"title"], "Escape goes back to the title")
	await _close(menu)


func _device_switch_and_bar() -> void:
	var menu := await _open()
	var source := _source(menu)
	var bar := _bar(menu)
	var changes := []
	source.changed.connect(func(device): changes.append(device))
	_check(source.last == &"keyboard_mouse", "initial device is keyboard and mouse")
	_check(not bar.visible, "the bar is hidden on the title screen")
	menu.push(&"main_menu")
	await process_frame
	_check(bar.visible and _keys_shown(menu) == ["Entrée", "Échap"], "keyboard bar")
	await _pad(JOY_BUTTON_DPAD_DOWN)
	_check(changes == [&"gamepad"], "one change to the gamepad (%s)" % [changes])
	_check(_keys_shown(menu) == ["A", "B"], "the bar switched to the gamepad")
	_check(_mixed(bar) == false, "no keyboard name on the gamepad bar")
	await _axis(JOY_AXIS_LEFT_X, 0.9)
	await _axis(JOY_AXIS_LEFT_X, 0.0)
	_check(changes == [&"gamepad"], "same device: no new signal")
	await _mouse(Vector2(8, 0))
	_check(changes == [&"gamepad", &"keyboard_mouse"], "a real mouse move switches back")
	_check(_keys_shown(menu) == ["Entrée", "Échap"], "the bar is on the keyboard again")
	_check(_mixed(bar) == false, "no gamepad name on the keyboard bar")
	await _key(KEY_SHIFT)
	await _pad(JOY_BUTTON_X)
	_check(source.last == &"gamepad", "a gamepad button switches")
	var cap: Node = bar.find_children("*", "Control", true, false).filter(func(n): return n.has_method("is_round"))[0]
	_check(cap.is_round(), "the gamepad A is a disc drawn by code")
	# Two devices in the same frame: the last event wins (criterion 11).
	await _both_in_one_frame(true)
	_check(source.last == &"keyboard_mouse", "gamepad then keyboard in one frame: keyboard wins")
	_check(_keys_shown(menu) == ["Entrée", "Échap"] and not _mixed(bar), "the bar follows the last event")
	await _both_in_one_frame(false)
	_check(source.last == &"gamepad", "keyboard then gamepad in one frame: gamepad wins")
	_check(_keys_shown(menu) == ["A", "B"] and not _mixed(bar), "the bar follows the last event again")
	await _close(menu)


## Sends a gamepad press and a key press before the same frame, in the given order.
func _both_in_one_frame(gamepad_first: bool) -> void:
	for down in [true, false]:
		var pad := InputEventJoypadButton.new()
		pad.button_index = JOY_BUTTON_X
		pad.pressed = down
		var key := InputEventKey.new()
		key.keycode = KEY_SHIFT
		key.physical_keycode = KEY_SHIFT
		key.pressed = down
		var events: Array = [pad, key] if gamepad_first else [key, pad]
		for event in events:
			_send(event)
	await process_frame


## True if the bar mixes the two devices' names.
func _mixed(bar: Node) -> bool:
	var pad := 0
	var kb := 0
	for pair in bar.shown:
		if pair[0] in PAD_TEXTS:
			pad += 1
		else:
			kb += 1
	return pad > 0 and kb > 0


func _noise_does_not_switch() -> void:
	var menu := await _open()
	menu.push(&"main_menu")
	await process_frame
	var source := _source(menu)
	var changes := []
	source.changed.connect(func(device): changes.append(device))
	await _axis(JOY_AXIS_LEFT_X, 0.3)
	await _axis(JOY_AXIS_LEFT_X, -0.49)
	await _axis(JOY_AXIS_RIGHT_Y, 0.2)
	await _axis(JOY_AXIS_TRIGGER_LEFT, -1.0)
	await _axis(JOY_AXIS_LEFT_X, 0.0)
	_check(changes.is_empty() and source.last == &"keyboard_mouse", "axis noise does not switch to the gamepad (%s)" % [changes])
	var e := InputEventAction.new()
	e.action = &"ui_down"
	e.pressed = true
	_send(e)
	await process_frame
	_check(changes.is_empty(), "a synthetic action proves nothing")
	await _pad(JOY_BUTTON_A)
	_check(source.last == &"gamepad", "a button does switch")
	await _mouse(Vector2.ZERO)
	await _mouse(Vector2(1, 0))
	await _mouse(Vector2(0.5, 1))
	_check(source.last == &"gamepad", "zero and sub-pixel mouse motion do not switch to the mouse")
	await _mouse(Vector2(0, -3))
	_check(source.last == &"keyboard_mouse", "a 3 px mouse move does")
	var key_up := InputEventKey.new()
	key_up.keycode = KEY_A
	key_up.pressed = false
	await _pad(JOY_BUTTON_A)
	_send(key_up)
	await process_frame
	_check(source.last == &"gamepad", "a key release proves nothing")
	await _close(menu)


func _forms_help() -> void:
	var menu := await _open()
	var bar := _bar(menu)
	menu.push(&"main_menu")
	menu.push(&"launch")
	await process_frame
	_check(_keys_shown(menu) == ["Haut/Bas", "Entrée", "Échap"], "launch bar, keyboard (%s)" % [_keys_shown(menu)])
	menu.push(&"room_udp")
	await process_frame
	_check(_keys_shown(menu) == ["Haut/Bas", "Entrée", "Ctrl+V", "Échap"], "form bar, keyboard (%s)" % [_keys_shown(menu)])
	await _pad(JOY_BUTTON_DPAD_UP)
	_check(_keys_shown(menu) == ["Croix haut/bas", "A", "B"], "form bar, gamepad (%s)" % [_keys_shown(menu)])
	menu.pop()
	await process_frame
	_check(_keys_shown(menu) == ["Croix haut/bas", "A", "B"], "launch bar, gamepad (%s)" % [_keys_shown(menu)])
	_check(bar.get_parent() == menu.ui_root(), "one bar, on the UI root")
	_check(menu.find_children("Help", "Label", true, false).is_empty(), "no per-screen help line is left")
	await _close(menu)


## The names shown are the real bindings: each declared event is in the InputMap, and its name is
## the catalogue text.
func _names_match_input_map() -> void:
	var menu := await _open()
	for id in HelpBar.ACTIONS:
		var spec: Dictionary = HelpBar.ACTIONS[id]
		for device in ["keyboard", "gamepad"]:
			var glyph = spec[device]
			if glyph == null:
				continue
			_check(MenuText.has_key(glyph["name"]) and MenuText.has_key(spec["label"]), "%s/%s keys exist" % [id, device])
			var action: StringName = glyph["action"]
			if action == &"":
				continue  # Ctrl+V is the text field's own shortcut, not an InputMap action
			var found := false
			for e in InputMap.action_get_events(action):
				if device == "keyboard" and e is InputEventKey and (e.keycode == glyph["key"] or e.physical_keycode == glyph["key"]):
					found = true
				if device == "gamepad" and e is InputEventJoypadButton and e.button_index == glyph["button"]:
					found = true
			_check(found, "%s shown for %s (%s) is bound in %s" % [id, device, tr(glyph["name"]), action])
	var catalogue := MenuText.catalogue()
	_check(catalogue.get_message(&"HELP_KEY_ENTER") == "Entrée" and catalogue.get_message(&"HELP_KEY_ESCAPE") == "Échap", "key names")
	_check(catalogue.get_message(&"HELP_PAD_A") == "A" and catalogue.get_message(&"HELP_PAD_B") == "B", "pad names")
	_check(catalogue.get_message(&"HELP_CONFIRM") == "VALIDER" and catalogue.get_message(&"HELP_BACK") == "RETOUR", "guide labels")
	await _close(menu)


## The top screen, on a device: no key shown for two words, and the bar fits its width.
func _check_keys(menu: Node, at: String) -> void:
	var bar := _bar(menu)
	for device in [&"keyboard", &"gamepad"]:
		_source(menu).last = device
		for code in ["fr", "en", "es"]:
			TranslationServer.set_locale(code)
			bar.refresh()
			var words := {}
			for pair in bar.shown:
				_check(not words.has(pair[0]), "%s, %s, %s: %s shown for %s and %s" % [at, device, code,
						pair[0], words.get(pair[0]), pair[1]])
				words[pair[0]] = pair[1]
			var width: float = bar.get_combined_minimum_size().x
			_widest = maxf(_widest, width)
			_check(width <= 1720.0, "%s, %s, %s: the bar is %d px wide" % [at, device, code, width])


## The words of the bar for A of the gamepad, once `control` is selected.
func _pad_word(menu: Node, control: Control) -> Array:
	TranslationServer.set_locale("fr")
	_source(menu).last = &"gamepad"
	control.grab_focus()
	_bar(menu).refresh()
	return _bar(menu).shown.filter(func(pair): return pair[0] == "A").map(func(pair): return pair[1])


## Two actions of one bar never show the same key: every screen, both devices, three languages.
func _one_key_one_word() -> void:
	var locale := TranslationServer.get_locale()
	var menu := await _open()
	for id in MenuScreens.LIST:
		var screen: Node = menu.stack().top() if id == MenuScreens.ROOT else menu.push(id)
		await process_frame
		_check_keys(menu, str(id))
		if screen.has_method("_entry_field") and screen._entry_field() != null:
			# Filled or not, A pastes on the field and confirms on Launch, even right after a paste.
			var field: LineEdit = screen._entry_field()
			_check(_pad_word(menu, field) == ["COLLER"], "%s: on the empty field, A pastes" % id)
			screen.clipboard_source = func() -> String: return "76561197960287930"
			await _pad(JOY_BUTTON_A)
			_check(field.text == "76561197960287930", "%s: A pasted (%s)" % [id, field.text])
			_check(_pad_word(menu, field) == ["COLLER"], "%s: on the filled field, A still pastes" % id)
			_check_keys(menu, "%s, filled field" % id)
			_check(_pad_word(menu, screen.get_node("Form/Launch")) == ["VALIDER"], "%s: on Launch, A confirms" % id)
			_check_keys(menu, "%s filled" % id)
		if id != MenuScreens.ROOT:
			menu.pop()
			await process_frame
	print("menu input: the widest help bar is %d px of 1720" % _widest)
	TranslationServer.set_locale(locale)
	await _close(menu)

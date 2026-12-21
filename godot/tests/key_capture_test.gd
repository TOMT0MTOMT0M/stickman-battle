extends SceneTree
## Capture d'une touche (ADR 0020, point 6 ; spec 008, tâche 27) : une vérification par ligne du
## tableau, avec de VRAIS événements, le MenuRoot ouvert en dessous.
## Run: godot --headless --path godot --script res://tests/key_capture_test.gd

const KeyCapture := preload("res://menus/key_capture.gd")
const Touches := preload("res://touches.gd")
const MenuRootScene := preload("res://menus/menu_root.tscn")

var failures := 0
var menu: Node
var capture: Node
## Ce que la capture a dit depuis le dernier `_begin`.
var results: Array = []
var refusals: Array = []


func _init() -> void:
	await process_frame
	root.size = Vector2i(1152, 648)
	menu = MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	capture = KeyCapture.new()
	menu.add_child(capture)
	capture.done.connect(func(binding): results.append(binding))
	capture.refused.connect(func(reason, _binding): refusals.append(reason))
	await _start_waits_for_release()
	await _a_held_stick_blocks_nothing()
	await _other_device_is_ignored()
	await _cancel()
	await _pause_row()
	await _triggers()
	await _sticks_and_dpad()
	await _clicks()
	await _wheel_and_reserved()
	await _timeout_and_losses()
	await _nothing_goes_through()
	root.remove_child(menu)
	menu.free()
	await process_frame
	if failures == 0:
		print("key capture ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


func _send(event: InputEvent) -> void:
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func _key(code: int, pressed := true, echo := false) -> void:
	var event := InputEventKey.new()
	event.physical_keycode = code
	event.keycode = code
	event.pressed = pressed
	event.echo = echo
	_send(event)


func _tap(code: int) -> void:
	_key(code)
	_key(code, false)
	await process_frame


func _button(index: int, pressed := true) -> void:
	var event := InputEventJoypadButton.new()
	event.button_index = index
	event.pressed = pressed
	_send(event)


func _press(index: int) -> void:
	_button(index)
	_button(index, false)
	await process_frame


func _axis(axis: int, value: float) -> void:
	var event := InputEventJoypadMotion.new()
	event.axis = axis
	event.axis_value = value
	_send(event)
	await process_frame


func _mouse(index: int, pressed := true) -> void:
	var event := InputEventMouseButton.new()
	event.button_index = index
	event.pressed = pressed
	event.position = Vector2(500, 300)
	_send(event)


func _click(index: int) -> void:
	_mouse(index)
	_mouse(index, false)
	await process_frame


func _begin(device: String, action: StringName) -> void:
	results.clear()
	refusals.clear()
	capture.start(device, action)


func _expect(binding: String, what: String) -> void:
	_check(results == [binding], "%s: %s (got %s)" % [what, binding if binding else "cancelled", results])
	_check(not capture.active, "%s: the capture is over" % what)


func _still_listening(what: String) -> void:
	_check(results.is_empty() and capture.active, "%s: still listening (%s)" % [what, results])


# Début : on attend que tout soit relâché.
func _start_waits_for_release() -> void:
	_key(KEY_ENTER)
	_begin("keyboard", &"jump")
	_check(capture.waiting, "a held key: waiting")
	_key(KEY_ENTER, true, true)
	_key(KEY_E)
	await process_frame
	_still_listening("pressed while another is held")
	_key(KEY_E, false)
	_key(KEY_ENTER, false)
	await process_frame
	_still_listening("release")
	_check(not capture.waiting, "everything released: listening")
	_key(KEY_E, true, true)
	_still_listening("an echo")
	await _tap(KEY_E)
	_expect("key:%d" % KEY_E, "the next press")


# Un stick tenu (ou qui dérive) au-delà de 0,5, ou une autre touche tenue : la capture n'attend
# pas. Seul ce qui valide une ligne est attendu (A, Entrée, clic).
func _a_held_stick_blocks_nothing() -> void:
	await _axis(JOY_AXIS_LEFT_X, 1.0)
	_key(KEY_M)
	_check(Input.is_anything_pressed(), "something is held")
	_begin("keyboard", &"jump")
	_check(not capture.waiting, "a held stick and another key: no waiting")
	await _tap(KEY_E)
	_expect("key:%d" % KEY_E, "a key with the stick held")
	_begin("gamepad", &"jump")
	await _press(JOY_BUTTON_X)
	_expect("button:2", "a button with the stick held")
	_key(KEY_M, false)
	await _axis(JOY_AXIS_LEFT_X, 0.0)
	# What validates is waited for, and not taken.
	_button(JOY_BUTTON_A)
	_begin("gamepad", &"jump")
	_check(capture.waiting, "A held: waiting")
	_button(JOY_BUTTON_A, false)
	await process_frame
	_still_listening("A released")
	capture.cancel()
	_mouse(MOUSE_BUTTON_LEFT)
	_begin("keyboard", &"jump")
	_check(capture.waiting, "a click held: waiting")
	_mouse(MOUSE_BUTTON_LEFT, false)
	await process_frame
	_still_listening("click released")
	capture.cancel()


# Périphérique : celui qui a ouvert la capture ; l'autre est ignoré.
func _other_device_is_ignored() -> void:
	_begin("keyboard", &"jump")
	await _press(JOY_BUTTON_A)
	await _axis(JOY_AXIS_TRIGGER_RIGHT, 1.0)
	await _axis(JOY_AXIS_TRIGGER_RIGHT, 0.0)
	_still_listening("gamepad during a keyboard capture")
	await _tap(KEY_F)
	_expect("key:%d" % KEY_F, "then a key")
	_begin("gamepad", &"jump")
	await _tap(KEY_E)
	await _click(MOUSE_BUTTON_LEFT)
	_still_listening("keyboard and mouse during a gamepad capture")
	await _press(JOY_BUTTON_X)
	_expect("button:2", "then a button")


# Annuler : Échap ou Start.
func _cancel() -> void:
	for device in ["keyboard", "gamepad"]:
		_begin(device, &"jump")
		await _tap(KEY_ESCAPE)
		_expect("", "%s: Escape cancels" % device)
		_begin(device, &"jump")
		await _press(JOY_BUTTON_START)
		_expect("", "%s: Start cancels" % device)


# Ligne Pause : Échap ou Start lui rendent sa touche par défaut.
func _pause_row() -> void:
	_begin("keyboard", &"pause")
	await _tap(KEY_ESCAPE)
	_expect("key:%d" % KEY_ESCAPE, "Pause: Escape gives its default back")
	_begin("gamepad", &"pause")
	await _press(JOY_BUTTON_START)
	_expect("button:6", "Pause: Start gives its default back")
	_begin("keyboard", &"pause")
	await _tap(KEY_P)
	_expect("key:%d" % KEY_P, "Pause takes another key")


# Gâchettes : au-delà de 0,5, après être repassées au repos.
func _triggers() -> void:
	_begin("gamepad", &"jump")
	await _axis(JOY_AXIS_TRIGGER_LEFT, 0.3)
	await _axis(JOY_AXIS_TRIGGER_LEFT, 0.49)
	_still_listening("a trigger below 0.5")
	await _axis(JOY_AXIS_TRIGGER_LEFT, 0.8)
	_expect("axis:4", "the left trigger beyond 0.5")
	await _axis(JOY_AXIS_TRIGGER_LEFT, 0.0)
	await _axis(JOY_AXIS_TRIGGER_RIGHT, 1.0)
	_begin("gamepad", &"jump")
	await _axis(JOY_AXIS_TRIGGER_RIGHT, 0.9)
	_still_listening("a trigger held since before")
	await _axis(JOY_AXIS_TRIGGER_RIGHT, 0.0)
	await _axis(JOY_AXIS_TRIGGER_RIGHT, 1.0)
	_expect("axis:5", "after the trigger came back to rest")
	await _axis(JOY_AXIS_TRIGGER_RIGHT, 0.0)


# Sticks et croix : ignorés.
func _sticks_and_dpad() -> void:
	_begin("gamepad", &"jump")
	for axis in [JOY_AXIS_LEFT_X, JOY_AXIS_LEFT_Y, JOY_AXIS_RIGHT_X, JOY_AXIS_RIGHT_Y]:
		await _axis(axis, 1.0)
		await _axis(axis, 0.0)
	for index in [JOY_BUTTON_DPAD_UP, JOY_BUTTON_DPAD_DOWN, JOY_BUTTON_DPAD_LEFT, JOY_BUTTON_DPAD_RIGHT]:
		await _press(index)
	_still_listening("sticks and d-pad")
	_check(refusals.is_empty(), "ignored without a refusal")
	await _press(JOY_BUTTON_LEFT_SHOULDER)
	_expect("button:9", "then a shoulder button")


# Clics : gauche, droit, milieu, latéraux acceptés ; le clic droit ne ferme rien.
func _clicks() -> void:
	menu.push(&"options")
	await process_frame
	var before: Array = menu.stack().ids()
	for index in [MOUSE_BUTTON_LEFT, MOUSE_BUTTON_RIGHT, MOUSE_BUTTON_MIDDLE, MOUSE_BUTTON_XBUTTON1, MOUSE_BUTTON_XBUTTON2]:
		_begin("keyboard", &"action")
		await _click(index)
		_expect("mouse:%d" % index, "click %d" % index)
	await process_frame
	_check(menu.stack().ids() == before, "a captured right click does not close the page (%s)" % [menu.stack().ids()])
	menu.pop()
	await process_frame


# Molette refusée, touches réservées et sans position : une raison, la capture continue.
func _wheel_and_reserved() -> void:
	_begin("keyboard", &"jump")
	await _click(MOUSE_BUTTON_WHEEL_UP)
	await _click(MOUSE_BUTTON_WHEEL_DOWN)
	_check(refusals == [Touches.WHEEL, Touches.WHEEL], "the wheel is refused (%s)" % [refusals])
	refusals.clear()
	for code in [KEY_F1, KEY_F11, KEY_F12, KEY_TAB, KEY_ALT, KEY_META, KEY_CAPSLOCK, KEY_NUMLOCK, KEY_SCROLLLOCK, KEY_PRINT]:
		await _tap(code)
	_check(refusals.size() == 10 and refusals.all(func(r): return r == Touches.RESERVED), "reserved keys (%s)" % [refusals])
	refusals.clear()
	_key(0)
	_check(refusals == [Touches.NO_POSITION], "a key without a physical position (%s)" % [refusals])
	refusals.clear()
	await _tap(KEY_R)
	_check(refusals == [Touches.RESTART], "R is kept for Restart")
	_still_listening("after the refusals")
	await _tap(KEY_E)
	_expect("key:%d" % KEY_E, "then a key")
	_begin("gamepad", &"jump")
	await _press(JOY_BUTTON_GUIDE)
	await _press(JOY_BUTTON_Y)
	_check(refusals == [Touches.RESERVED, Touches.RESTART], "guide and Y are refused (%s)" % [refusals])
	_still_listening("after the gamepad refusals")
	capture.cancel()


# 5 s sans appui, manette débranchée, fenêtre qui perd le focus : annulation.
func _timeout_and_losses() -> void:
	_begin("keyboard", &"jump")
	capture._process(4.0)
	_still_listening("after 4 s")
	await _tap(KEY_F1)
	capture._process(4.0)
	_still_listening("a press starts the 5 s again")
	capture._process(1.5)
	_expect("", "5 s without a press")
	_begin("gamepad", &"jump")
	Input.joy_connection_changed.emit(0, false)
	_expect("", "the gamepad is unplugged")
	_begin("keyboard", &"jump")
	Input.joy_connection_changed.emit(0, false)
	_still_listening("a gamepad unplugged during a keyboard capture")
	capture.notification(Node.NOTIFICATION_APPLICATION_FOCUS_OUT)
	_expect("", "the window loses the focus")
	_begin("keyboard", &"jump")
	capture.notification(Node.NOTIFICATION_WM_WINDOW_FOCUS_OUT)
	_expect("", "the window loses the focus (window)")


# L'événement capturé est consommé avant MenuRoot : F11 ne change pas l'affichage, le périphérique
# de la barre d'aide ne change pas, rien ne navigue.
func _nothing_goes_through() -> void:
	var settings: Node = root.get_node("Reglages")
	var full: bool = settings.get_value(&"fullscreen")
	var source: Node = menu.get_node("InputSource")
	await _tap(KEY_DOWN)
	_check(source.last == &"keyboard_mouse", "keyboard before")
	_begin("keyboard", &"jump")
	await _tap(KEY_F11)
	_check(settings.get_value(&"fullscreen") == full, "F11 does not change the display during a capture")
	_check(refusals == [Touches.RESERVED], "F11 is refused")
	await _press(JOY_BUTTON_A)
	_check(source.last == &"keyboard_mouse", "the other device does not switch the page")
	capture.cancel()
	await _tap(KEY_F11)
	_check(settings.get_value(&"fullscreen") != full, "after the capture F11 works again")
	settings.set_value(&"fullscreen", full)

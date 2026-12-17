extends SceneTree
## Vérifie la chaîne d'entrée complète : vrais événements injectés par Input.parse_input_event,
## reçus par InputReader (Rust), rendus par take_step(). Critères 40 et 41 de la spec 001.
## Les notifications de focus et le signal de débranchement sont émis à la main (limite de la
## machine sans fenêtre ni manette).

var reader: Object
var failures := 0


func _init() -> void:
	if not ClassDB.class_exists(&"InputReader"):
		printerr("InputReader missing")
		quit(1)
		return
	reader = ClassDB.instantiate(&"InputReader")
	root.add_child(reader)
	await process_frame
	await _run()
	if failures == 0:
		print("input reader ok")
	quit(1 if failures > 0 else 0)


# --- injection ---

func _key(physical: Key, down: bool, echo := false) -> void:
	var e := InputEventKey.new()
	e.physical_keycode = physical
	e.pressed = down
	e.echo = echo
	Input.parse_input_event(e)


func _mouse(index: MouseButton, down: bool) -> void:
	var e := InputEventMouseButton.new()
	e.button_index = index
	e.pressed = down
	Input.parse_input_event(e)


func _pad(index: JoyButton, down: bool) -> void:
	var e := InputEventJoypadButton.new()
	e.button_index = index
	e.pressed = down
	Input.parse_input_event(e)


func _axis(axis: JoyAxis, value: float) -> void:
	var e := InputEventJoypadMotion.new()
	e.axis = axis
	e.axis_value = value
	Input.parse_input_event(e)


func _stick(x: float, y: float) -> void:
	_axis(JOY_AXIS_LEFT_X, x)
	_axis(JOY_AXIS_LEFT_Y, y)


## Les événements sont remis à la boucle principale : une image les livre.
func _step() -> Dictionary:
	await process_frame
	return reader.take_step()


func _expect(name: String, got: Dictionary, want: Dictionary) -> void:
	for k in want:
		if got.get(k) != want[k]:
			printerr("FAIL ", name, ": ", k, " = ", got.get(k), ", expected ", want[k], " (", got, ")")
			failures += 1
			return


func _clear() -> void:
	reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_OUT)
	await process_frame
	reader.take_step()


# --- cas ---

func _run() -> void:
	# Clavier : ZQSD par position physique (KEY_W/A/S/D = Z/Q/S/D en AZERTY).
	_key(KEY_A, true)
	_key(KEY_W, true)
	_expect("A+W", await _step(), {"h": -1, "v": -1})
	_key(KEY_A, false)
	_key(KEY_W, false)
	_key(KEY_D, true)
	_key(KEY_S, true)
	_expect("D+S", await _step(), {"h": 1, "v": 1})
	_key(KEY_D, false)
	_key(KEY_S, false)
	_expect("released", await _step(), {"h": 0, "v": 0})

	# La touche liée à la lettre (et non à la position) ne compte pas.
	var logical := InputEventKey.new()
	logical.keycode = KEY_W
	logical.physical_keycode = KEY_UNKNOWN
	logical.pressed = true
	Input.parse_input_event(logical)
	_expect("logical only ignored", await _step(), {"v": 0})
	logical.pressed = false
	Input.parse_input_event(logical)
	await _step()

	# Espace : appui, maintien, et la répétition automatique n'est pas un appui.
	_key(KEY_SPACE, true)
	_expect("space press", await _step(), {"jump_pressed": true, "jump_held": true})
	_key(KEY_SPACE, true, true)
	_expect("space echo", await _step(), {"jump_pressed": false, "jump_held": true})
	_key(KEY_SPACE, false)
	_expect("space release", await _step(), {"jump_pressed": false, "jump_held": false})

	# Appui pressé et relâché entre deux pas : gardé pour le pas suivant.
	_key(KEY_SPACE, true)
	_key(KEY_SPACE, false)
	_expect("short tap", await _step(), {"jump_pressed": true, "jump_held": false})
	_expect("short tap consumed", await _step(), {"jump_pressed": false, "jump_held": false})

	# Plusieurs pas rattrapés dans une image : seul le premier reçoit pressed.
	_mouse(MOUSE_BUTTON_LEFT, true)
	await process_frame
	_expect("catch-up 1", reader.take_step(), {"action_pressed": true, "action_held": true})
	_expect("catch-up 2", reader.take_step(), {"action_pressed": false, "action_held": true})
	_expect("catch-up 3", reader.take_step(), {"action_pressed": false, "action_held": true})
	_mouse(MOUSE_BUTTON_LEFT, false)
	await _step()

	# Défense : clic droit et Maj sont deux liaisons du même bouton.
	_mouse(MOUSE_BUTTON_RIGHT, true)
	_key(KEY_SHIFT, true)
	_expect("defense both", await _step(), {"defense_pressed": true, "defense_held": true})
	_mouse(MOUSE_BUTTON_RIGHT, false)
	_expect("defense keeps shift", await _step(), {"defense_pressed": false, "defense_held": true})
	_key(KEY_SHIFT, false)
	_expect("defense released", await _step(), {"defense_held": false})
	_key(KEY_SHIFT, true)
	_mouse(MOUSE_BUTTON_RIGHT, true)
	await _step()
	_key(KEY_SHIFT, false)
	_expect("defense keeps right click", await _step(), {"defense_pressed": false, "defense_held": true})
	_mouse(MOUSE_BUTTON_RIGHT, false)
	await _step()

	# Directions opposées : la dernière pressée gagne, l'autre reprend au relâchement.
	_key(KEY_A, true)
	_key(KEY_D, true)
	_expect("opposites", await _step(), {"h": 1})
	_key(KEY_D, false)
	_expect("other resumes", await _step(), {"h": -1})
	_key(KEY_A, false)
	await _step()

	# Manette : boutons.
	_pad(JOY_BUTTON_A, true)
	_pad(JOY_BUTTON_X, true)
	_pad(JOY_BUTTON_B, true)
	_expect("pad buttons", await _step(), {"jump_pressed": true, "jump_held": true, "action_held": true, "defense_held": true})
	_pad(JOY_BUTTON_A, false)
	_pad(JOY_BUTTON_X, false)
	_pad(JOY_BUTTON_B, false)
	_expect("pad released", await _step(), {"jump_held": false, "action_held": false, "defense_held": false})

	# Gâchette droite : un axe, vu comme un bouton de défense.
	_axis(JOY_AXIS_TRIGGER_RIGHT, 0.9)
	_expect("trigger down", await _step(), {"defense_pressed": true, "defense_held": true})
	_axis(JOY_AXIS_TRIGGER_RIGHT, 0.2)
	_expect("trigger up", await _step(), {"defense_held": false})

	# Stick : 8 directions, zone morte circulaire, aucune vitesse analogique.
	_stick(1.0, 0.0)
	_expect("stick right", await _step(), {"h": 1, "v": 0})
	_stick(0.3, 0.0)
	_expect("stick weak right", await _step(), {"h": 1, "v": 0})
	_stick(0.2, 0.0)
	_expect("stick dead zone", await _step(), {"h": 0, "v": 0})
	_stick(0.17, 0.17)
	_expect("stick dead zone diagonal", await _step(), {"h": 0, "v": 0})
	_stick(-0.8, -0.8)
	_expect("stick up-left", await _step(), {"h": -1, "v": -1})
	_stick(0.0, 1.0)
	_expect("stick down", await _step(), {"h": 0, "v": 1})
	_stick(1.0, 0.3)
	_expect("stick sector right", await _step(), {"h": 1, "v": 0})
	_stick(0.0, 0.0)
	await _step()

	# Critère 41 : même suite de commandes, mêmes entrées au clavier et à la manette.
	var keyboard := await _scripted(false)
	var gamepad := await _scripted(true)
	if keyboard != gamepad:
		printerr("FAIL criterion 41: keyboard ", keyboard, " != gamepad ", gamepad)
		failures += 1

	# Perte du focus : tout repasse à faux, appui en attente compris.
	_key(KEY_D, true)
	_key(KEY_SPACE, true)
	_stick(0.0, -1.0)
	await _step()
	_mouse(MOUSE_BUTTON_LEFT, true)
	_mouse(MOUSE_BUTTON_LEFT, false)
	await process_frame
	reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_OUT)
	_expect("focus lost", reader.take_step(), {"h": 0, "v": 0, "jump_held": false, "action_pressed": false, "action_held": false})
	reader.notification(Node.NOTIFICATION_WM_WINDOW_FOCUS_OUT)
	_key(KEY_SPACE, true)
	_expect("press after focus", await _step(), {"jump_pressed": true})
	await _clear()

	# Manette débranchée : la manette est relâchée, le clavier garde son état.
	_key(KEY_D, true)
	_pad(JOY_BUTTON_A, true)
	_stick(-1.0, 0.0)
	await _step()
	_pad(JOY_BUTTON_X, true)
	_pad(JOY_BUTTON_X, false)
	await process_frame
	Input.joy_connection_changed.emit(0, false)
	_expect("gamepad lost", reader.take_step(), {"h": 1, "jump_held": false, "action_pressed": false})
	await _clear()


## Une suite de commandes identique, jouée avec les périphériques du clavier ou de la manette.
func _scripted(use_pad: bool) -> Array:
	var out: Array = []
	var dirs := {
		"right": [KEY_D, 1.0, 0.0], "up_left": [KEY_A, -1.0, -1.0], "none": [KEY_UNKNOWN, 0.0, 0.0],
		"down": [KEY_S, 0.0, 1.0],
	}
	var plan := ["right", "J", "S", "up_left", "D", "S", "none", "A", "S", "down", "S", "none", "S"]
	var held_keys: Array = []
	for cmd in plan:
		match cmd:
			"J":
				if use_pad:
					_pad(JOY_BUTTON_A, true)
				else:
					_key(KEY_SPACE, true)
			"D":
				if use_pad:
					_pad(JOY_BUTTON_B, true)
					_pad(JOY_BUTTON_B, false)
				else:
					_key(KEY_SHIFT, true)
					_key(KEY_SHIFT, false)
			"A":
				if use_pad:
					_pad(JOY_BUTTON_A, false)
					_pad(JOY_BUTTON_X, true)
				else:
					_key(KEY_SPACE, false)
					_mouse(MOUSE_BUTTON_LEFT, true)
			"S":
				out.append(await _step())
			_:
				var d: Array = dirs[cmd]
				if use_pad:
					_stick(d[1], d[2])
				else:
					for k in held_keys:
						_key(k, false)
					held_keys.clear()
					if cmd == "up_left":
						_key(KEY_A, true)
						_key(KEY_W, true)
						held_keys.append_array([KEY_A, KEY_W])
					elif d[0] != KEY_UNKNOWN:
						_key(d[0], true)
						held_keys.append(d[0])
	# Remise à zéro pour le cas suivant.
	for k in held_keys:
		_key(k, false)
	_key(KEY_SPACE, false)
	_mouse(MOUSE_BUTTON_LEFT, false)
	_pad(JOY_BUTTON_X, false)
	_pad(JOY_BUTTON_A, false)
	_stick(0.0, 0.0)
	await _step()
	return out

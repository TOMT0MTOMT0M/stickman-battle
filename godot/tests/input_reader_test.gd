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

func _key(physical: Key, down: bool, echo := false, location := KEY_LOCATION_UNSPECIFIED) -> void:
	var e := InputEventKey.new()
	e.physical_keycode = physical
	e.pressed = down
	e.echo = echo
	e.location = location
	Input.parse_input_event(e)


func _mouse(index: MouseButton, down: bool) -> void:
	var e := InputEventMouseButton.new()
	e.button_index = index
	e.pressed = down
	Input.parse_input_event(e)


func _pad(index: JoyButton, down: bool, device := 0) -> void:
	var e := InputEventJoypadButton.new()
	e.device = device
	e.button_index = index
	e.pressed = down
	Input.parse_input_event(e)


func _axis(axis: JoyAxis, value: float, device := 0) -> void:
	var e := InputEventJoypadMotion.new()
	e.device = device
	e.axis = axis
	e.axis_value = value
	Input.parse_input_event(e)


func _stick(x: float, y: float, device := 0) -> void:
	_axis(JOY_AXIS_LEFT_X, x, device)
	_axis(JOY_AXIS_LEFT_Y, y, device)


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
	reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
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

	# Parade : clic droit seul ; dash : Maj seul (deux commandes, deux boutons).
	_mouse(MOUSE_BUTTON_RIGHT, true)
	_expect("parry right click", await _step(), {"parry_pressed": true, "parry_held": true, "defense_held": false})
	_expect("parry held is not pressed", await _step(), {"parry_pressed": false, "parry_held": true})
	_mouse(MOUSE_BUTTON_RIGHT, false)
	_expect("parry released", await _step(), {"parry_held": false})
	_key(KEY_SHIFT, true)
	_expect("dash shift", await _step(), {"defense_pressed": true, "defense_held": true, "parry_held": false})
	_key(KEY_SHIFT, false)
	_expect("dash released", await _step(), {"defense_held": false})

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
	_expect("pad buttons", await _step(), {"jump_pressed": true, "jump_held": true, "action_held": true, "parry_pressed": true, "parry_held": true, "defense_held": false})
	_pad(JOY_BUTTON_A, false)
	_pad(JOY_BUTTON_X, false)
	_pad(JOY_BUTTON_B, false)
	_expect("pad released", await _step(), {"jump_held": false, "action_held": false, "parry_held": false})

	# Gâchette droite : un axe, vu comme un bouton de dash.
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

	# Deux Maj tenues, un seul relâchement signalé (Windows) : le dash ne reste pas bloqué.
	_key(KEY_SHIFT, true, false, KEY_LOCATION_LEFT)
	_key(KEY_SHIFT, true, false, KEY_LOCATION_RIGHT)
	_expect("both shifts", await _step(), {"defense_pressed": true, "defense_held": true})
	_key(KEY_SHIFT, false, false, KEY_LOCATION_RIGHT)
	_expect("both shifts released", await _step(), {"defense_held": false})
	_key(KEY_SHIFT, true, false, KEY_LOCATION_RIGHT)
	_expect("shift works again", await _step(), {"defense_pressed": true, "defense_held": true})
	_key(KEY_SHIFT, false, false, KEY_LOCATION_RIGHT)
	await _step()

	# Un stick à deux axes : (0 ; -0,3) puis (0,4 ; 1), X avant Y, ne crée pas de Droite.
	_stick(0.0, -0.3)
	_expect("stick weak up", await _step(), {"h": 0, "v": -1})
	_axis(JOY_AXIS_LEFT_X, 0.4)
	_axis(JOY_AXIS_LEFT_Y, 1.0)
	_expect("no stray direction", await _step(), {"h": 0, "v": 1})
	_expect("no stray direction later", await _step(), {"h": 0, "v": 1})
	_stick(0.0, 0.0)
	await _step()

	# Un coup de stick étalé sur plusieurs images entre deux pas reste gardé.
	_stick(1.0, 0.0)
	await process_frame
	await process_frame
	_stick(0.0, 0.0)
	_expect("stick flick kept", await _step(), {"h": 1})
	_expect("stick flick consumed", await _step(), {"h": 0})

	# Critère 41 : même suite de commandes, mêmes entrées, comparées à des valeurs fixes.
	var expected := [
		_si(0, 0, "", "", ""),
		_si(1, 0, "", "", ""),
		_si(1, 0, "PH", "", ""),
		_si(1, 0, "H", "", ""),
		_si(1, -1, "", "", "P"),
		_si(-1, 0, "", "PH", ""),
		_si(0, 0, "", "H", ""),
		_si(-1, 1, "", "", ""),
	]
	var keyboard := await _scripted(false)
	var gamepad := await _scripted(true)
	if keyboard.size() != expected.size() or gamepad.size() != expected.size():
		printerr("FAIL criterion 41: sizes ", keyboard.size(), " / ", gamepad.size())
		failures += 1
	else:
		for i in expected.size():
			_expect("criterion 41 keyboard step %d" % i, keyboard[i], expected[i])
			_expect("criterion 41 gamepad step %d" % i, gamepad[i], expected[i])

	# Spec 006, critère 36 : les trois coups, la charge tenue et la parade de Last Stand, aux mêmes
	# pas au clavier-souris et à la manette. (h, v, action, parade) de chaque pas.
	var fight := ["action_down", "step", "action_up", "step",
			"up", "action_down", "step", "action_up", "step",
			"down", "action_down", "step", "action_up", "step",
			"neutral", "action_down", "step", "step", "step", "right", "step", "action_up", "step",
			"neutral", "parry_down", "step", "step", "parry_up", "step"]
	var wanted := [
		[0, 0, "PH", ""], [0, 0, "", ""],
		[0, -1, "PH", ""], [0, -1, "", ""],
		[0, 1, "PH", ""], [0, 1, "", ""],
		[0, 0, "PH", ""], [0, 0, "H", ""], [0, 0, "H", ""], [1, 0, "H", ""], [1, 0, "", ""],
		[0, 0, "", "PH"], [0, 0, "", "H"], [0, 0, "", ""],
	]
	for use_pad in [false, true]:
		var device := "gamepad" if use_pad else "keyboard"
		var read := await _scripted(use_pad, fight)
		if read.size() != wanted.size():
			printerr("FAIL last stand commands: size ", read.size(), " on ", device)
			failures += 1
			continue
		for i in wanted.size():
			var want := _si(wanted[i][0], wanted[i][1], "", wanted[i][2], "")
			want["parry_pressed"] = wanted[i][3].contains("P")
			want["parry_held"] = wanted[i][3].contains("H")
			_expect("last stand %s step %d" % [device, i], read[i], want)

	# Perte du focus : tout repasse à faux, appui en attente compris, et plus rien n'est lu
	# jusqu'au retour du focus.
	_key(KEY_D, true)
	_key(KEY_SPACE, true)
	_stick(0.0, -1.0)
	await _step()
	_mouse(MOUSE_BUTTON_LEFT, true)
	_mouse(MOUSE_BUTTON_LEFT, false)
	await process_frame
	reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_OUT)
	_expect("focus lost", reader.take_step(), _all_false())
	_pad(JOY_BUTTON_A, true)
	_stick(1.0, 0.0)
	_key(KEY_W, true)
	_expect("events ignored without focus", await _step(), _all_false())
	_expect("events still ignored", await _step(), _all_false())
	reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
	_pad(JOY_BUTTON_A, false)
	_stick(0.0, 0.0)
	_key(KEY_W, false)
	await _step()
	_pad(JOY_BUTTON_A, true)
	_expect("press after focus", await _step(), {"jump_pressed": true, "jump_held": true, "h": 0, "v": 0})
	await _clear()

	# WM_WINDOW_FOCUS_OUT seule, entrées tenues et appuis en attente.
	_key(KEY_A, true)
	_key(KEY_SPACE, true)
	_pad(JOY_BUTTON_X, true)
	_stick(0.0, 1.0)
	await _step()
	_mouse(MOUSE_BUTTON_RIGHT, true)
	_mouse(MOUSE_BUTTON_RIGHT, false)
	await process_frame
	reader.notification(Node.NOTIFICATION_WM_WINDOW_FOCUS_OUT)
	_expect("window focus lost", reader.take_step(), _all_false())
	_expect("window focus still lost", await _step(), _all_false())
	reader.notification(Node.NOTIFICATION_WM_WINDOW_FOCUS_IN)
	_key(KEY_SPACE, true)
	_expect("window focus back", await _step(), {"jump_pressed": true, "jump_held": true})
	await _clear()

	# Manette active débranchée : tout est relâché, clavier compris ; une touche restée
	# enfoncée demande un nouvel appui.
	_key(KEY_D, true)
	_key(KEY_SPACE, true)
	_pad(JOY_BUTTON_A, true)
	_stick(-1.0, 0.0)
	await _step()
	_pad(JOY_BUTTON_X, true)
	_pad(JOY_BUTTON_X, false)
	await process_frame
	Input.joy_connection_changed.emit(0, false)
	_expect("active gamepad lost", reader.take_step(), _all_false())
	_expect("keyboard released too", await _step(), _all_false())
	_key(KEY_SPACE, false)
	_key(KEY_SPACE, true)
	_expect("new press needed", await _step(), {"jump_pressed": true, "h": 0})
	await _clear()

	# Plusieurs manettes : une seule est suivie.
	_stick(1.0, 0.0, 0)
	_expect("pad 0 active", await _step(), {"h": 1})
	_stick(0.0, 0.0, 1)
	_expect("pad 1 at rest does not overwrite", await _step(), {"h": 1})
	_pad(JOY_BUTTON_X, true, 1)
	_expect("pad 1 ignored while 0 is deflected", await _step(), {"action_held": false, "h": 1})
	_pad(JOY_BUTTON_X, false, 1)
	_stick(0.0, 0.0, 0)
	await _step()
	_pad(JOY_BUTTON_X, true, 1)
	_expect("pad 1 takes over at rest", await _step(), {"action_pressed": true, "action_held": true})
	Input.joy_connection_changed.emit(0, false)
	_expect("inactive pad unplugged changes nothing", await _step(), {"action_held": true})
	Input.joy_connection_changed.emit(1, false)
	_expect("active pad unplugged", await _step(), _all_false())
	await _clear()

	await _held_when_the_window_comes_back()
	await _click_that_brings_the_window_back()
	await _remapping()


## Le joueur quitte la fenêtre et revient, une gâchette, un bouton ou une touche tenus : ce n'est
## pas un nouvel appui. Le suivant, si.
func _held_when_the_window_comes_back() -> void:
	var rt := JOY_AXIS_TRIGGER_RIGHT
	for notes in [[Node.NOTIFICATION_APPLICATION_FOCUS_OUT, Node.NOTIFICATION_APPLICATION_FOCUS_IN],
			[Node.NOTIFICATION_WM_WINDOW_FOCUS_OUT, Node.NOTIFICATION_WM_WINDOW_FOCUS_IN]]:
		for pulled_before in [true, false]:
			var name := "trigger pulled %s leaving" % ("before" if pulled_before else "after")
			if pulled_before:
				_axis(rt, 1.0)
				_expect(name + ": premise", await _step(), {"defense_pressed": true})
			reader.notification(notes[0])
			if not pulled_before:
				_axis(rt, 1.0)
				await _step()
			reader.notification(notes[1])
			_expect(name + ": back", await _step(), _all_false())
			_axis(rt, 0.95)
			_expect(name + ": a quiver", await _step(), _all_false())
			# Une seconde notification de retour ne retient pas un appui en cours.
			_axis(rt, 0.0)
			_axis(rt, 1.0)
			_expect(name + ": a new pull", await _step(), {"defense_pressed": true, "defense_held": true})
			reader.notification(notes[1])
			_expect(name + ": still held", await _step(), {"defense_pressed": false, "defense_held": true})
			_axis(rt, 0.0)
			_expect(name + ": let go", await _step(), {"defense_held": false})

	# Relâchée pendant l'absence : l'appui suivant compte, même sans passer sous le seuil avant.
	_axis(rt, 1.0)
	await _step()
	reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_OUT)
	_axis(rt, 0.0)
	await _step()
	reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
	_axis(rt, 1.0)
	_expect("released while away", await _step(), {"defense_pressed": true})
	_axis(rt, 0.0)
	await _step()

	# Fenêtre revenue pendant un menu, gâchette relâchée dans le menu : rien n'est retenu à tort.
	reader.set_suspended(true)
	reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_OUT)
	_axis(rt, 1.0)
	await _step()
	reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
	_axis(rt, 0.0)
	await _step()
	reader.set_suspended(false)
	_axis(rt, 1.0)
	_expect("released in the menu", await _step(), {"defense_pressed": true})
	_axis(rt, 0.0)
	await _step()

	# Menu fermé fenêtre absente, gâchette tirée puis relâchée avant le retour : pareil.
	reader.set_suspended(true)
	reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_OUT)
	_axis(rt, 1.0)
	await _step()
	reader.set_suspended(false)
	_axis(rt, 0.0)
	await _step()
	reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
	_axis(rt, 1.0)
	_expect("menu closed while away", await _step(), {"defense_pressed": true})
	_axis(rt, 0.0)
	await _step()

	# Bouton, clic et touche tenus : Godot n'envoie rien pour les deux premiers, et la répétition du
	# clavier porte `echo`. Seul un nouvel appui compte.
	_pad(JOY_BUTTON_A, true)
	_mouse(MOUSE_BUTTON_LEFT, true)
	_key(KEY_SHIFT, true)
	await _step()
	reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_OUT)
	reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
	_key(KEY_SHIFT, true, true)
	_expect("held button, click and key", await _step(), _all_false())
	_pad(JOY_BUTTON_A, false)
	_mouse(MOUSE_BUTTON_LEFT, false)
	_key(KEY_SHIFT, false)
	_expect("released, no press", await _step(), _all_false())
	_pad(JOY_BUTTON_A, true)
	_mouse(MOUSE_BUTTON_LEFT, true)
	_key(KEY_SHIFT, true)
	_expect("pressed again", await _step(), {"jump_pressed": true, "action_pressed": true, "defense_pressed": true})
	_pad(JOY_BUTTON_A, false)
	_mouse(MOUSE_BUTTON_LEFT, false)
	_key(KEY_SHIFT, false)
	await _clear()


## Sous Windows, le clic qui ramène dans la fenêtre arrive juste après le retour du focus, dans la
## même image : il ne fait rien en jeu. Le suivant, si.
func _click_that_brings_the_window_back() -> void:
	for notes in [[Node.NOTIFICATION_APPLICATION_FOCUS_OUT, Node.NOTIFICATION_APPLICATION_FOCUS_IN],
			[Node.NOTIFICATION_WM_WINDOW_FOCUS_OUT, Node.NOTIFICATION_WM_WINDOW_FOCUS_IN]]:
		for button in [[MOUSE_BUTTON_LEFT, "action"], [MOUSE_BUTTON_RIGHT, "parry"]]:
			reader.notification(notes[0])
			await _step()
			reader.notification(notes[1])
			_mouse(button[0], true)
			Input.flush_buffered_events()
			_expect("click back", reader.take_step(), _all_false())
			_expect("click back, held", await _step(), _all_false())
			_mouse(button[0], false)
			_expect("click back, let go", await _step(), _all_false())
			_mouse(button[0], true)
			_expect("next click", await _step(), {button[1] + "_pressed": true, button[1] + "_held": true})
			# Une seconde notification de retour, fenêtre déjà là, n'avale rien.
			_mouse(button[0], false)
			await _step()
			reader.notification(notes[1])
			_mouse(button[0], true)
			Input.flush_buffered_events()
			_expect("click without leaving", reader.take_step(), {button[1] + "_pressed": true})
			_mouse(button[0], false)
			await _step()

	# Revenue autrement (Alt-Tab) : le premier clic, une image plus tard, compte. Une touche ou un
	# bouton de manette appuyé dans l'image du retour aussi : ils ne ramènent pas la fenêtre.
	reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_OUT)
	reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
	_key(KEY_SPACE, true)
	Input.flush_buffered_events()
	_expect("key of the same frame", reader.take_step(), {"jump_pressed": true})
	await _step()
	_mouse(MOUSE_BUTTON_LEFT, true)
	_expect("first click later", await _step(), {"action_pressed": true})
	_key(KEY_SPACE, false)
	_mouse(MOUSE_BUTTON_LEFT, false)
	await _clear()


# --- touches et zone morte réglables (ADR 0020, spec 008, tâche 22) ---

const KEYBOARD := {
	"left": "key:65", "right": "key:68", "up": "key:87", "down": "key:83", "jump": "key:32",
	"action": "mouse:1", "defense": "key:4194325", "parry": "mouse:2",
}
const GAMEPAD := {
	"jump": "button:0", "action": "button:2", "defense": "axis:5", "parry": "button:1",
	"move": "left_stick",
}
const OTHER_KEYBOARD := {
	"left": "key:74", "right": "key:76", "up": "key:73", "down": "key:75", "jump": "mouse:2",
	"action": "key:69", "defense": "mouse:8", "parry": "key:70", "pause": "key:4194305",
}
const OTHER_GAMEPAD := {
	"jump": "axis:4", "action": "button:10", "defense": "button:9", "parry": "button:3",
	"move": "dpad", "pause": "button:6",
}


func _check(name: String, ok: bool) -> void:
	if not ok:
		printerr("FAIL ", name)
		failures += 1


func _with(table: Dictionary, action: String, value: Variant) -> Dictionary:
	var out := table.duplicate()
	out[action] = value
	return out


func _remapping() -> void:
	# Les nombres de la table par défaut sont ceux de Godot.
	_check("default numbers", KEY_A == 65 and KEY_D == 68 and KEY_W == 87 and KEY_S == 83
			and KEY_SPACE == 32 and KEY_SHIFT == 4194325 and MOUSE_BUTTON_LEFT == 1
			and MOUSE_BUTTON_RIGHT == 2 and JOY_BUTTON_X == 2 and JOY_AXIS_TRIGGER_RIGHT == 5)

	# Une table refusée ne change rien et ne relâche rien.
	_key(KEY_SPACE, true)
	await _step()
	for bad in [
		["empty", {}, {}],
		["missing action", {"jump": "key:32"}, GAMEPAD],
		["wheel", _with(KEYBOARD, "jump", "mouse:4"), GAMEPAD],
		["duplicate", _with(OTHER_KEYBOARD, "action", "mouse:2"), OTHER_GAMEPAD],
		["not a text", _with(OTHER_KEYBOARD, "jump", 32), OTHER_GAMEPAD],
		["unknown action", _with(OTHER_KEYBOARD, "jmup", "key:80"), OTHER_GAMEPAD],
		["bad gamepad", OTHER_KEYBOARD, _with(OTHER_GAMEPAD, "move", "right_stick")],
	]:
		_check("refused: " + bad[0], not reader.set_bindings(bad[1], bad[2]))
		_expect("kept after " + bad[0], await _step(), {"jump_held": true})
	_key(KEY_SPACE, false)
	await _step()

	# La table par défaut écrite en toutes lettres est acceptée, et joue comme sans appel.
	_check("default table", reader.set_bindings(KEYBOARD, GAMEPAD))
	_key(KEY_D, true)
	_key(KEY_SPACE, true)
	_expect("default table plays", await _step(), {"h": 1, "jump_pressed": true})

	# Touche tenue pendant un changement : relâchée. StringName accepté.
	_check("other table", reader.set_bindings(OTHER_KEYBOARD, _with(OTHER_GAMEPAD, "move", &"dpad")))
	_expect("held key released", await _step(), _all_false())
	_key(KEY_D, false)
	_key(KEY_SPACE, false)
	_key(KEY_D, true)
	_key(KEY_SPACE, true)
	_expect("old keys are dead", await _step(), _all_false())
	_key(KEY_D, false)
	_key(KEY_SPACE, false)

	# Nouvelles touches, clavier-souris.
	_key(KEY_L, true)
	_key(KEY_I, true)
	_mouse(MOUSE_BUTTON_RIGHT, true)
	_key(KEY_E, true)
	_mouse(MOUSE_BUTTON_XBUTTON1, true)
	_key(KEY_F, true)
	_expect("remapped keys", await _step(), {
		"h": 1, "v": -1, "jump_pressed": true, "action_held": true, "defense_held": true,
		"parry_held": true,
	})
	for k in [KEY_L, KEY_I, KEY_E, KEY_F]:
		_key(k, false)
	_mouse(MOUSE_BUTTON_RIGHT, false)
	_mouse(MOUSE_BUTTON_XBUTTON1, false)
	await _clear()

	# Nouvelles touches, manette : croix, gâchette gauche, boutons ; stick et droite muets.
	_stick(1.0, 0.0)
	_axis(JOY_AXIS_TRIGGER_RIGHT, 1.0)
	_pad(JOY_BUTTON_A, true)
	_expect("old pad bindings are dead", await _step(), _all_false())
	_pad(JOY_BUTTON_A, false)
	_pad(JOY_BUTTON_DPAD_LEFT, true)
	_pad(JOY_BUTTON_DPAD_DOWN, true)
	_axis(JOY_AXIS_TRIGGER_LEFT, 0.5)
	_expect("dpad and threshold", await _step(), {"h": -1, "v": 1, "jump_held": false})
	_axis(JOY_AXIS_TRIGGER_LEFT, 0.6)
	_pad(JOY_BUTTON_RIGHT_SHOULDER, true)
	_pad(JOY_BUTTON_LEFT_SHOULDER, true)
	_pad(JOY_BUTTON_Y, true)
	_expect("remapped pad", await _step(), {
		"h": -1, "v": 1, "jump_pressed": true, "action_held": true, "defense_held": true,
		"parry_held": true,
	})
	# Changement de manette : la nouvelle joue avec la même table.
	Input.joy_connection_changed.emit(0, false)
	_expect("remapped pad unplugged", await _step(), _all_false())
	_pad(JOY_BUTTON_RIGHT_SHOULDER, true, 1)
	_expect("second pad, same table", await _step(), {"action_pressed": true})
	Input.joy_connection_changed.emit(1, false)
	_axis(JOY_AXIS_TRIGGER_LEFT, 0.0)
	await _clear()

	# Gâchette tenue pendant un changement : il faut la relâcher avant un nouvel appui.
	_check("back to default", reader.set_bindings(KEYBOARD, GAMEPAD))
	_axis(JOY_AXIS_TRIGGER_RIGHT, 1.0)
	await _step()
	reader.set_bindings(KEYBOARD, GAMEPAD)
	_axis(JOY_AXIS_TRIGGER_RIGHT, 0.9)
	_expect("held trigger stays released", await _step(), _all_false())
	_axis(JOY_AXIS_TRIGGER_RIGHT, 0.0)
	_axis(JOY_AXIS_TRIGGER_RIGHT, 0.9)
	_expect("trigger after rest", await _step(), {"defense_pressed": true})
	_axis(JOY_AXIS_TRIGGER_RIGHT, 0.0)
	await _clear()

	# Zone morte : bornes 10 et 60, valeurs hors bornes ramenées, changement qui relâche.
	_key(KEY_SPACE, true)
	await _step()
	reader.set_dead_zone(25)
	_expect("same dead zone", await _step(), {"jump_held": true})
	reader.set_dead_zone(10)
	_expect("new dead zone releases", await _step(), _all_false())
	_key(KEY_SPACE, false)
	for bounds in [[0, 0.09, 0.11], [100, 0.59, 0.61]]:
		reader.set_dead_zone(bounds[0])
		_stick(bounds[1], 0.0)
		_expect("under dead zone %d" % bounds[0], await _step(), {"h": 0})
		_stick(bounds[2], 0.0)
		_expect("over dead zone %d" % bounds[0], await _step(), {"h": 1})
		_stick(0.0, 0.0)
		await _clear()
	reader.set_dead_zone(25)


func _all_false() -> Dictionary:
	return {
		"h": 0, "v": 0, "jump_pressed": false, "jump_held": false, "action_pressed": false,
		"action_held": false, "defense_pressed": false, "defense_held": false,
		"parry_pressed": false, "parry_held": false,
	}


## Entrée attendue : "P" = pressed, "H" = held, "PH" = les deux.
func _si(h: int, v: int, jump: String, action: String, defense: String) -> Dictionary:
	return {
		"h": h, "v": v,
		"jump_pressed": jump.contains("P"), "jump_held": jump.contains("H"),
		"action_pressed": action.contains("P"), "action_held": action.contains("H"),
		"defense_pressed": defense.contains("P"), "defense_held": defense.contains("H"),
	}


## Touches [gauche, droite, haut, bas] et position du stick de chaque mouvement, écrites à la main.
const MOVES := {
	"neutral": [[], 0.0, 0.0],
	"right": [[KEY_D], 1.0, 0.0],
	"left": [[KEY_A], -1.0, 0.0],
	"up": [[KEY_W], 0.0, -1.0],
	"down": [[KEY_S], 0.0, 1.0],
	"up_right": [[KEY_D, KEY_W], 0.8, -0.8],
	"down_left": [[KEY_A, KEY_S], -0.7, 0.7],
}


## La suite du critère 41.
const PLAN := [
	"step", "right", "step", "jump_down", "step", "step", "jump_up", "up_right",
	"defense_down", "defense_up", "step", "left", "neutral", "action_down", "step", "step",
	"down_left", "action_up", "step",
]


## Même suite de commandes que le test Rust, jouée au clavier ou à la manette. Chaque commande
## dure une image ; "step" lit un pas.
func _scripted(use_pad: bool, plan := PLAN) -> Array:
	var out: Array = []
	var held: Array = []
	for cmd in plan:
		if cmd == "step":
			out.append(reader.take_step())
			continue
		if MOVES.has(cmd):
			var m: Array = MOVES[cmd]
			if use_pad:
				_stick(m[1], m[2])
			else:
				for k in held:
					_key(k, false)
				held = m[0].duplicate()
				for k in held:
					_key(k, true)
		else:
			match cmd:
				"jump_down":
					_key(KEY_SPACE, true) if not use_pad else _pad(JOY_BUTTON_A, true)
				"jump_up":
					_key(KEY_SPACE, false) if not use_pad else _pad(JOY_BUTTON_A, false)
				"action_down":
					_mouse(MOUSE_BUTTON_LEFT, true) if not use_pad else _pad(JOY_BUTTON_X, true)
				"action_up":
					_mouse(MOUSE_BUTTON_LEFT, false) if not use_pad else _pad(JOY_BUTTON_X, false)
				"parry_down":
					_mouse(MOUSE_BUTTON_RIGHT, true) if not use_pad else _pad(JOY_BUTTON_B, true)
				"parry_up":
					_mouse(MOUSE_BUTTON_RIGHT, false) if not use_pad else _pad(JOY_BUTTON_B, false)
				"defense_down":
					_key(KEY_SHIFT, true) if not use_pad else _axis(JOY_AXIS_TRIGGER_RIGHT, 1.0)
				"defense_up":
					_key(KEY_SHIFT, false) if not use_pad else _axis(JOY_AXIS_TRIGGER_RIGHT, 0.0)
		await process_frame
	# Remise à zéro pour la suite.
	for k in held:
		_key(k, false)
	_mouse(MOUSE_BUTTON_LEFT, false)
	_pad(JOY_BUTTON_X, false)
	_stick(0.0, 0.0)
	await _step()
	return out

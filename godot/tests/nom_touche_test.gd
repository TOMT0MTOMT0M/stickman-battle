extends SceneTree
## Nom d'une liaison (ADR 0020, point 7 ; spec 008, tâche 25). Sans affichage : la lettre QWERTY de
## la position, aucune erreur (la fonction du clavier n'existe pas en `--headless`).
## Run: godot --headless --path godot --script res://tests/nom_touche_test.gd

const NomTouche := preload("res://nom_touche.gd")
const Touches := preload("res://touches.gd")

var failures := 0


func _init() -> void:
	await process_frame
	_check(NomTouche.label_of(KEY_A) == KEY_A, "headless: the position, no call to the display")
	_expect("key:%d" % KEY_A, "A")
	_expect("key:%d" % KEY_SPACE, "ESPACE")
	_expect("key:%d" % KEY_SHIFT, "MAJ")
	_expect("key:%d" % KEY_ESCAPE, "ÉCHAP")
	_expect("key:%d" % KEY_UP, "FLÈCHE HAUT")
	_expect("key:%d" % KEY_KP_7, "PAVÉ 7")
	_expect("mouse:1", "CLIC GAUCHE")
	_expect("mouse:2", "CLIC DROIT")
	_expect("mouse:9", "SOURIS 5")
	_expect("button:0", "A")
	_expect("button:6", "START")
	_expect("axis:5", "RT")
	_check(NomTouche.name_of("button:0", true) == "CROIX", "PlayStation cross")
	_check(NomTouche.name_of("axis:5", true) == "R2", "PlayStation right trigger")
	# What the player's keyboard writes at a position (AZERTY): the letter of the label.
	_check(NomTouche.key_name(KEY_A, KEY_Q) == "Q", "the label of an AZERTY keyboard")
	_check(NomTouche.key_name(KEY_SEMICOLON, 0x6D) == "M", "a lower case label is shown in capitals")
	_check(NomTouche.key_name(KEY_QUOTELEFT, 0xB2) == "²", "a symbol key")
	for name in ["Sony DualSense", "PS4 Controller", "PLAYSTATION(R)3 Controller"]:
		_check(NomTouche.is_playstation(name), "%s is a PlayStation pad" % name)
	for name in ["Xbox Series Controller", "XInput Gamepad", ""]:
		_check(not NomTouche.is_playstation(name), "%s is not a PlayStation pad" % name)
	# No empty name, whatever the binding.
	for code in range(32, 127) + [KEY_F13, KEY_HELP, KEY_BACK, KEY_HYPER, 0x3FFFFF, 123456]:
		_check(not NomTouche.name_of("key:%d" % code).is_empty(), "key %d has a name" % code)
	for code in range(1, 12):
		_check(not NomTouche.name_of("mouse:%d" % code).is_empty(), "mouse %d has a name" % code)
	for code in range(0, JOY_BUTTON_SDL_MAX):
		_check(not NomTouche.name_of("button:%d" % code).is_empty() and not NomTouche.name_of("button:%d" % code, true).is_empty(),
				"button %d has a name" % code)
	_check(not NomTouche.name_of("nonsense").is_empty(), "an unreadable binding still has a name")
	for device in Touches.ACTIONS:
		for action in Touches.ACTIONS[device]:
			var name := NomTouche.name_of(Touches.DEFAULTS[device][action])
			_check(not name.is_empty() and not name.begins_with("BIND_"), "default of %s is translated (%s)" % [action, name])
	if failures == 0:
		print("nom touche ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


func _expect(binding: String, expected: String) -> void:
	var got := NomTouche.name_of(binding)
	_check(got == expected, "%s is %s (got %s)" % [binding, expected, got])

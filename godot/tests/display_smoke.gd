extends SceneTree
## Vérifie la bascule de la boîte par F1 (événements réels, écho ignoré) et les refus de
## SimDisplay.start. Les refus ne doivent écrire ni ERROR ni WARNING (le script de CI échoue sinon).

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("display smoke failed: ", what)
		_failed = true


func _key(echo: bool, pressed: bool = true) -> void:
	var ev := InputEventKey.new()
	ev.physical_keycode = KEY_F1
	ev.keycode = KEY_F1
	ev.pressed = pressed
	ev.echo = echo
	Input.parse_input_event(ev)
	Input.flush_buffered_events()


func _run() -> void:
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	_check(main._show_box == false, "box hidden at start")
	_key(false)
	_check(main._show_box == true, "first F1 press shows the box")
	_key(true)
	_check(main._show_box == true, "F1 echo is ignored")
	_key(false, false)
	_check(main._show_box == true, "F1 release changes nothing")
	_key(false)
	_check(main._show_box == false, "second F1 press hides the box")

	var sim := SimDisplay.new()
	_check(not sim.start(0, 1, 0), "0 players refused")
	_check(not sim.start(9, 1, 0), "9 players refused")
	_check(not sim.start(1, 1, 7), "unknown arena refused")
	_check(sim.player_count() == 0, "no game after refusals")
	_check(sim.start(8, 1, 0), "8 players accepted")
	_check(sim.player_count() == 8, "8 players created")

	if _failed:
		quit(1)
	else:
		print("display ok")
		quit(0)

extends SceneTree
## Panique provoquée exprès (tâche 11, ADR 0002) : la boucle s'arrête, le message d'erreur est à
## l'écran, plus aucun pas ne part, aucune entrée ni F2 ne relance rien. La panique écrit une ligne
## ERROR attendue dans la sortie : godot-smoke.sh la laisse passer pour ce script seulement, et
## uniquement si elle porte le texte « the simulation panicked » (voir run_expecting_panic).

const STEP := 1.0 / 60.0

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("panic test failed: ", what)
		_failed = true


func _key(code: Key, down: bool) -> void:
	var ev := InputEventKey.new()
	ev.physical_keycode = code
	ev.keycode = code
	ev.pressed = down
	Input.parse_input_event(ev)
	Input.flush_buffered_events()


func _start_button() -> void:
	for down in [true, false]:
		var ev := InputEventJoypadButton.new()
		ev.button_index = JOY_BUTTON_START
		ev.pressed = down
		Input.parse_input_event(ev)
		Input.flush_buffered_events()


func _frame(main: Node, delta: float = STEP) -> void:
	main._process(delta)
	await process_frame


func _run() -> void:
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	main.set_process(false)
	var sim: SimDisplay = main._sim
	main.get_node("InputReader").notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)

	_key(KEY_D, true)
	for i in 20:
		await _frame(main)
	var feet := sim.player_feet_px(0)
	var steps := sim.step_count()
	_check(steps == 20 and feet.x > 300.0, "the game runs before the panic")
	_check(sim.failure_message() == "" and not main._crashed and not main._error_label.visible,
			"no error before the panic")

	# Échap et Start ne ferment le jeu que sur l'écran d'erreur.
	var quits := [0]
	main.quit_call = func(): quits[0] += 1
	_key(KEY_ESCAPE, true)
	_key(KEY_ESCAPE, false)
	_start_button()
	_check(quits[0] == 0, "Escape and Start do not quit a running game")

	# La panique : le prochain pas fait paniquer la simulation par le chemin gardé normal.
	sim.debug_provoke_panic()
	await _frame(main)
	_check(main._crashed, "the loop is stopped")
	_check(sim.failure_message() != "", "the message is kept")
	_check(main._error_label.visible, "the error is on screen")
	_check(sim.failure_message() in main._error_label.text, "the screen shows the panic message")
	_check(sim.player_count() == 0 and sim.step_count() == 0,
			"no game left, no half-computed state: %d players, step %d" % [sim.player_count(), sim.step_count()])
	_check(not sim.update(STEP, main.get_node("InputReader")), "the next update does nothing and says so")
	_check(sim.player_pose(0) == -1 and sim.player_skeleton(0).is_empty(), "nothing to draw")

	# Rien ne repart : ni le temps, ni les entrées, ni F2.
	_key(KEY_SPACE, true)
	_key(KEY_F2, true)
	_key(KEY_F2, false)
	for i in 30:
		await _frame(main, 0.5)
	_check(sim.player_count() == 0 and sim.step_count() == 0, "still no game after 30 more frames")
	_check(main._arena == 0, "F2 does not restart a game after a crash")
	# F4 non plus, ni les appels du pont eux-mêmes (le refus vient de Host, pas du script).
	_key(KEY_F4, true)
	_key(KEY_F4, false)
	await _frame(main)
	_check(sim.player_count() == 0 and sim.game_id() == -1, "F4 does not start a sabre after a crash")
	var refused_f2 := sim.switch_arena()
	var refused_f4 := sim.toggle_sabre()
	_check(not refused_f2["ok"] and not refused_f4["ok"], "the bridge refuses F2 and F4 itself")
	_check("relance" in refused_f4["message"] and sim.player_count() == 0, "with a message, and no game")
	_check(main._error_label.visible, "the message stays")
	_check("Échap" in main._error_label.text and quits[0] == 0, "the screen says how to quit")
	_key(KEY_ESCAPE, true)
	_key(KEY_ESCAPE, false)
	_check(quits[0] == 1, "Escape quits, once")
	_start_button()
	_check(quits[0] == 2, "Start quits, once")
	# Lancée par le menu, c'est sa carte qui ferme le jeu.
	main._adopted = true
	_key(KEY_ESCAPE, true)
	_key(KEY_ESCAPE, false)
	_check(quits[0] == 2, "under the menu, its card decides")

	# Départ refusé : pas de partie, l'écran d'erreur ne reste pas vide.
	var bare: Node = load("res://main.tscn").instantiate()
	root.add_child(bare)
	await process_frame
	bare.set_process(false)
	bare._sim = SimDisplay.new()
	await _frame(bare)
	_check(bare._crashed and bare._error_label.visible, "no game: the loop is stopped")
	_check(bare._error_label.text.contains("no game is running"), "the message is never empty: %s" % bare._error_label.text)

	if _failed:
		quit(1)
	else:
		print("panic ok")
		quit(0)

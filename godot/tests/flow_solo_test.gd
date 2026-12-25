extends SceneTree
## Spec 007, tâches 15 et 16 : Flow en solo sur le parcours de test. Compte à rebours, chrono,
## mort dans les piques et relance, arrivée avec des entrées scriptées, Recommencer au clavier et à
## la manette, pause, et lancement depuis le menu. Aucun temps n'est calculé ici.

const STEP := 1.0 / 60.0
## Positions (px) où le script appuie sur saut : le trou aux piques, le bloc bas, le second trou.
const JUMPS := [760.0, 1040.0, 1470.0]

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("flow solo test failed: ", what)
		_failed = true


func _frame(flow: Node) -> void:
	flow._process(STEP * 1.0001)


func _frames(flow: Node, count: int) -> void:
	for i in count:
		_frame(flow)


func _send(event: InputEvent) -> void:
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func _key(code: Key) -> void:
	for down in [true, false]:
		var event := InputEventKey.new()
		event.physical_keycode = code
		event.keycode = code
		event.pressed = down
		_send(event)


func _pad(button: JoyButton) -> void:
	for down in [true, false]:
		var event := InputEventJoypadButton.new()
		event.button_index = button
		event.pressed = down
		_send(event)


## Court à droite et saute aux positions de JUMPS (double saut au sommet). Rend la phase où
## l'essai s'arrête.
func _scripted_run(flow: Node) -> String:
	var next := 0
	var held := 0
	for i in 900:
		var x: float = flow.sim.player_feet_px().x
		var jump := 0
		if next < JUMPS.size() and x >= JUMPS[next]:
			jump = 2
			next += 1
			held = 1
		elif held > 0:
			held += 1
			jump = 2 if held == 16 else 1
			if held > 30:
				held = 0
				jump = 0
		flow.sim.test_set_input(1, 0, jump, 0)
		_frame(flow)
		if flow.sim.phase_name() != "running":
			break
	return flow.sim.phase_name()


func _run() -> void:
	var flow: Node = load("res://flow.tscn").instantiate()
	root.add_child(flow)
	await process_frame
	flow.set_process(false)
	var sim: FlowDisplay = flow.sim
	_check(sim.phase_name() == "countdown" and sim.hud("R")["countdown"] == "3", "countdown from 3")
	_check(sim.frame_px() == Rect2(0, 0, 2400, 897), "the frame of the course (%s)" % sim.frame_px())
	_check(not sim.solids_px().is_empty() and not sim.spike_teeth_px().is_empty(), "blocks and spikes")
	_check(sim.finish_line_px()[0].x == 2300.0, "the finish line")
	sim.test_set_input(1, 0, 0, 0)
	var start: Vector2 = sim.player_feet_px()
	_key(KEY_R)
	_frames(flow, 179)
	_check(sim.player_feet_px() == start and sim.step_count() == 0 and sim.hud("R")["countdown"] == "1",
			"frozen until the Go")
	_frames(flow, 1)
	_check(sim.phase_name() == "running" and sim.attempt_count() == 0, "R does nothing in the countdown")
	_frames(flow, 60)
	_check(sim.hud("R")["clock"] == "0:01,000", "the clock (%s)" % sim.hud("R")["clock"])
	_check(flow._camera.position.x > flow._bands.zone_size().x / flow._zoom / 2.0 - 1.0, "the camera is in the frame")

	# Walking on: the spikes, then a new attempt without a countdown.
	for i in 900:
		if sim.phase_name() != "running":
			break
		_frame(flow)
	_check(sim.phase_name() == "restarting", "dead in the hole (%s)" % sim.phase_name())
	_frame(flow)
	var dead_at: Vector2 = sim.player_feet_px()
	flow._process(STEP * 0.4)
	_check(sim.player_feet_px() == dead_at, "a dead runner does not shake")
	sim.test_set_input(0, 0, 0, 0)
	_frames(flow, 20)
	_check(sim.phase_name() == "ready" and sim.attempt_count() == 1, "ready for the next one")
	_check(sim.player_feet_px() == start and sim.hud("R")["clock"] == "0:00,000", "at the start, clock at 0")

	# To the finish line.
	var reached := _scripted_run(flow)
	_check(reached == "finished", "the finish line is reached (%s at %s)" % [reached, sim.player_feet_px()])
	_check(sim.splits_ms().size() == 3, "three gates (%s)" % sim.splits_ms())
	var hud: Dictionary = sim.hud(flow._hud.restart_keys)
	_check(hud["banner"] == "ARRIVÉE" and hud["final_time"] == hud["clock"]
			and hud["reminder"].contains("R"), "the final time and the reminder (%s)" % hud)
	_frames(flow, 120)
	_check(sim.phase_name() == "finished" and sim.hud("R")["clock"] == hud["clock"], "it waits, the time is kept")
	_check(flow.launches.get(&"saut", 0) >= 1, "the movement sounds (%s)" % flow.launches)

	# Restart on the keyboard, then on the gamepad.
	sim.test_set_input(0, 0, 0, 0)
	_key(KEY_R)
	_frames(flow, 25)
	_check(sim.phase_name() == "ready" and sim.attempt_count() == 2, "R restarts (%s)" % sim.phase_name())
	sim.test_set_input(1, 0, 0, 0)
	_frames(flow, 10)
	_pad(JOY_BUTTON_Y)
	_frames(flow, 1)
	_check(sim.phase_name() == "restarting", "Y restarts (%s)" % sim.phase_name())

	# Pause: nothing moves.
	_frames(flow, 30)
	var steps := sim.step_count()
	sim.set_menu_open(true)
	_frames(flow, 30)
	_check(sim.step_count() == steps, "an open menu stops the clock")
	sim.set_menu_open(false)
	flow.silence()
	for i in 40:
		await process_frame
	root.remove_child(flow)
	flow.free()

	# From the menu: the button of JOUER EN LIGNE, then back.
	var menu: Node = load("res://menus/menu_root.tscn").instantiate()
	root.add_child(menu)
	await process_frame
	var screen: Control = menu.push(&"launch")
	await process_frame
	var button: Button = screen.get_node("List/Flow")
	_check(button.text == "LAUNCH_FLOW", "the button of the launch screen")
	button.pressed.emit()
	menu.finish_transitions()
	await process_frame
	_check(menu.game != null and menu.sim is FlowDisplay and menu.stack().is_empty(), "Flow runs from the menu")
	menu.game.silence()
	menu.leave_game()
	for i in 40:
		await process_frame
	_check(menu.game == null and menu.stack().ids() == [&"title"], "back to the menu")
	root.remove_child(menu)
	menu.free()
	if not _failed:
		print("flow solo test ok")
	quit(1 if _failed else 0)

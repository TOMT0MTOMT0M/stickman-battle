extends SceneTree
## Spec 007, tâches 15 et 16 : Flow en solo sur le parcours de test. Compte à rebours, chrono,
## mort dans les piques et relance, arrivée avec des entrées scriptées, Recommencer au clavier et à
## la manette, focus, touches remappées, record local, éclatement, pause, F9, menu de partie et
## lancement depuis l'écran Solo. La
## panique est dans flow_panic_test.gd, `--flow` dans flow_argument_test.gd. Aucun temps n'est
## calculé ici.

const NomTouche := preload("res://nom_touche.gd")
const Build := preload("res://build.gd")
const Flow := preload("res://flow.gd")
const STEP := 1.0 / 60.0
## Positions (px) où le script appuie sur saut : le trou aux piques, le bloc bas, le second trou.
const JUMPS := [760.0, 1040.0, 1470.0]

var _failed := false
## Le record du test, à part : aucun test n'écrit dans le dossier du joueur.
var _records := OS.get_temp_dir().path_join("sb-flow-solo-test-%d" % OS.get_process_id())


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


func _trigger(axis: JoyAxis, value: float) -> void:
	var event := InputEventJoypadMotion.new()
	event.axis = axis
	event.axis_value = value
	_send(event)


## Court à droite depuis l'attente du premier mouvement, jusqu'à un essai en cours.
func _start_running(flow: Node) -> void:
	for i in 60:
		if flow.sim.phase_name() == "ready":
			break
		_frame(flow)
	flow.sim.test_set_input(1, 0, 0, 0)
	_frames(flow, 5)
	_check(flow.sim.phase_name() == "running", "running (%s)" % flow.sim.phase_name())


## L'appui `press` fait-il recommencer un essai en cours ?
func _restarts(flow: Node, press: Callable) -> bool:
	_start_running(flow)
	press.call()
	_frames(flow, 1)
	return flow.sim.phase_name() == "restarting"


## Hors focus, ni la touche ni le bouton : la règle d'InputReader.
func _focus_rule(flow: Node) -> void:
	for lost in [Node.NOTIFICATION_APPLICATION_FOCUS_OUT, Node.NOTIFICATION_WM_WINDOW_FOCUS_OUT]:
		flow.notification(lost)
		_check(not _restarts(flow, _pad.bind(JOY_BUTTON_Y)), "Y out of focus keeps the run")
		_check(not _restarts(flow, _key.bind(KEY_R)), "R out of focus keeps the run")
		flow.notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
		_check(_restarts(flow, _pad.bind(JOY_BUTTON_Y)), "Y restarts once the focus is back")


## Le rappel ne nomme que la touche du dernier appareil utilisé, avec le nom de la manette.
func _device_reminder(flow: Node) -> void:
	flow.joy_name = func(device: int) -> String: return "DualSense" if device == 1 else "Xbox"
	for case in [[1, "△"], [0, "Y"]]:
		var event := InputEventJoypadButton.new()
		event.device = case[0]
		event.button_index = JOY_BUTTON_A
		event.pressed = true
		_send(event)
		var expected: String = case[1].replace("△", NomTouche.name_of("button:3", true))
		_check(flow._hud.restart_key == expected, "reminder for pad %d: %s" % [case[0], flow._hud.restart_key])
	# Un stick au repos qui bruite ne change rien ; une touche, si.
	_trigger(JOY_AXIS_LEFT_X, 0.1)
	_check(flow._hud.restart_key == "Y", "a resting stick (%s)" % flow._hud.restart_key)
	_key(KEY_SHIFT)
	_check(flow._hud.restart_key == "R", "the keyboard again (%s)" % flow._hud.restart_key)


## Recommencer remappé dans les réglages : la nouvelle touche, le bouton, la gâchette.
func _remapped(flow: Node) -> void:
	var settings: Node = root.get_node(^"/root/Reglages")
	settings.set_binding("keyboard", &"restart", "key:%d" % KEY_T)
	settings.set_binding("gamepad", &"restart", "button:%d" % JOY_BUTTON_LEFT_SHOULDER)
	_check(not _restarts(flow, _key.bind(KEY_R)), "R does nothing once remapped")
	_check(_restarts(flow, _key.bind(KEY_T)), "the new key restarts")
	_check(not _restarts(flow, _pad.bind(JOY_BUTTON_Y)), "Y does nothing once remapped")
	_check(_restarts(flow, _pad.bind(JOY_BUTTON_LEFT_SHOULDER)), "the new button restarts")
	settings.set_binding("gamepad", &"restart", "axis:%d" % JOY_AXIS_TRIGGER_LEFT)
	_check(_restarts(flow, _trigger.bind(JOY_AXIS_TRIGGER_LEFT, 0.9)), "the trigger restarts")
	# Toujours tirée : pas un second appui.
	_check(not _restarts(flow, _trigger.bind(JOY_AXIS_TRIGGER_LEFT, 1.0)), "a held trigger restarts once")
	_trigger(JOY_AXIS_TRIGGER_LEFT, 0.0)
	settings.reset_controls()


## F9 hors du menu (Flow, partie, Flow), puis depuis une partie du menu ; Échap et Start y ouvrent
## le menu de partie.
func _f9_and_game_menu() -> void:
	change_scene_to_file("res://flow.tscn")
	for expected in ["res://main.gd", "res://flow.gd"]:
		for i in 3:
			await process_frame
		_key(KEY_F9)
		for i in 3:
			await process_frame
		var scene := current_scene
		_check(scene != null and scene.get_script().resource_path == expected, "F9 opens %s" % expected)
		if scene != null:
			scene.silence()
	unload_current_scene()
	for i in 3:
		await process_frame

	var menu: Node = load("res://menus/menu_root.tscn").instantiate()
	root.add_child(menu)
	await process_frame
	var display := SimDisplay.new()
	_check(display.start(1, 1, 0), "a sandbox game")
	menu.start_game(display, {"ok": true, "message": ""})
	display = null
	await process_frame
	menu.game.silence()
	_key(KEY_F9)
	for i in 3:
		await process_frame
	_check(menu.sim is FlowDisplay and menu.stack().is_empty(), "F9 from a game of the menu opens Flow")
	for press: Callable in [_key.bind(KEY_ESCAPE), _pad.bind(JOY_BUTTON_START)]:
		press.call()
		await process_frame
		menu.finish_transitions()
		_check(menu.stack().ids() == [&"in_game"] and menu.sim.is_paused(), "the game menu opens and pauses")
		press.call()
		await process_frame
		menu.finish_transitions()
		_check(menu.stack().is_empty() and not menu.sim.is_paused(), "and closes")
	menu.game.silence()
	_key(KEY_F9)
	for i in 40:
		await process_frame
	_check(menu.game == null and menu.stack().ids() == [&"title"], "F9 in Flow gives the menu back")
	root.remove_child(menu)
	menu.free()


## F9 est une touche de développement : rien dans le jeu exporté.
func _exported_f9() -> void:
	var exported := Build.exported
	Build.exported = true
	change_scene_to_file("res://flow.tscn")
	for i in 3:
		await process_frame
	_key(KEY_F9)
	for i in 3:
		await process_frame
	_check(current_scene != null and current_scene.get_script() == Flow, "F9 does nothing in the export")
	current_scene.silence()
	unload_current_scene()
	for i in 40:
		await process_frame
	Build.exported = exported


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
	Flow.records_dir = _records
	var flow: Node = load("res://flow.tscn").instantiate()
	root.add_child(flow)
	await process_frame
	flow.set_process(false)
	# Sans affichage la fenêtre n'a pas le focus.
	flow.notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
	var sim: FlowDisplay = flow.sim
	_check(sim.phase_name() == "countdown" and sim.hud()["countdown"] == "3", "countdown from 3")
	_check(sim.frame_px() == Rect2(0, 0, 2400, 897), "the frame of the course (%s)" % sim.frame_px())
	_check(not sim.solids_px().is_empty() and not sim.spike_teeth_px().is_empty(), "blocks and spikes")
	_check(sim.finish_line_px()[0].x == 2300.0, "the finish line")
	sim.test_set_input(1, 0, 0, 0)
	var start: Vector2 = sim.player_feet_px()
	_key(KEY_R)
	_frames(flow, 179)
	_check(sim.player_feet_px() == start and sim.step_count() == 0 and sim.hud()["countdown"] == "1",
			"frozen until the Go")
	_frames(flow, 1)
	_check(sim.phase_name() == "running" and sim.attempt_count() == 0, "R does nothing in the countdown")
	_frames(flow, 60)
	_check(sim.hud()["clock"] == "0:01,000", "the clock (%s)" % sim.hud()["clock"])
	_check(flow._camera.position.x > flow._bands.zone_size().x / flow._zoom / 2.0 - 1.0, "the camera is in the frame")

	# Walking on: the spikes, then a new attempt without a countdown.
	for i in 900:
		if sim.phase_name() != "running":
			break
		_frame(flow)
	_check(sim.phase_name() == "restarting", "dead in the hole (%s)" % sim.phase_name())
	_check(sim.player_spiked() and not sim.player_burst().get("lines", []).is_empty(),
			"the stickman bursts on the spikes")
	_frame(flow)
	var dead_at: Vector2 = sim.player_feet_px()
	flow._process(STEP * 0.4)
	_check(sim.player_feet_px() == dead_at, "a dead runner does not shake")
	sim.test_set_input(0, 0, 0, 0)
	_frames(flow, 20)
	_check(sim.phase_name() == "ready" and sim.attempt_count() == 1, "ready for the next one")
	_check(not sim.player_spiked() and sim.player_burst().is_empty(), "the burst is over")
	_check(sim.player_feet_px() == start and sim.hud()["clock"] == "0:00,000", "at the start, clock at 0")

	# To the finish line.
	var reached := _scripted_run(flow)
	_check(reached == "finished", "the finish line is reached (%s at %s)" % [reached, sim.player_feet_px()])
	_check(sim.splits_ms().size() == 3, "three gates (%s)" % sim.splits_ms())
	var texts: Dictionary = flow._hud.texts()
	var time: String = texts["final_time"]
	_check(texts["banner"] == flow.tr(&"FLOW_FINISH") and not time.is_empty() and texts["clock"] == "",
			"the time is written once (%s)" % texts)
	_check(texts["reminder"] == flow.tr(&"FLOW_RESTART_HINT") % "R", "the reminder (%s)" % texts)
	_check(texts["record"] == flow.tr(&"FLOW_NEW_RECORD"), "the first run is a record (%s)" % texts)
	_check(FileAccess.file_exists(_records.path_join("parkour-255.rec")), "the record is written")
	_frames(flow, 120)
	_check(sim.phase_name() == "finished" and flow._hud.texts()["final_time"] == time, "it waits, the time is kept")
	_check(flow.launches.get(&"saut", 0) >= 1, "the movement sounds (%s)" % flow.launches)

	# The same run again: the record is read under the time, or beaten if this run was faster.
	sim.test_set_input(0, 0, 0, 0)
	_key(KEY_R)
	_frames(flow, 25)
	_check(_scripted_run(flow) == "finished", "the same run again")
	texts = flow._hud.texts()
	# Times "m:ss,mmm" of one digit of minutes compare as texts. No bet on the exact step.
	var expected: String = flow.tr(&"FLOW_NEW_RECORD") if texts["final_time"] < time \
			else flow.tr(&"FLOW_RECORD") % time
	_check(texts["record"] == expected, "the record under the time (%s)" % texts)

	# Restart on the keyboard, then on the gamepad.
	sim.test_set_input(0, 0, 0, 0)
	_key(KEY_R)
	_frames(flow, 25)
	_check(sim.phase_name() == "ready" and sim.attempt_count() == 3, "R restarts (%s)" % sim.phase_name())
	sim.test_set_input(1, 0, 0, 0)
	_frames(flow, 10)
	_pad(JOY_BUTTON_Y)
	_frames(flow, 1)
	_check(sim.phase_name() == "restarting", "Y restarts (%s)" % sim.phase_name())

	_focus_rule(flow)
	_device_reminder(flow)
	_remapped(flow)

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

	# From the menu: the Solo screen, then back to it by "change game", then to the title.
	var menu: Node = load("res://menus/menu_root.tscn").instantiate()
	root.add_child(menu)
	await process_frame
	menu.push(&"main_menu")
	var screen: Control = menu.push(&"solo")
	await process_frame
	var button: Button = screen.get_node("List/Flow")
	_check(button.text == "SOLO_FLOW", "the button of the Solo screen")
	for quit: Callable in [menu.change_game, menu.leave_game]:
		if menu.stack().is_empty() or menu.stack().ids()[-1] != &"solo":
			_check(false, "on the Solo screen (%s)" % [menu.stack().ids()])
			break
		menu.stack().top().get_node("List/Flow").pressed.emit()
		menu.finish_transitions()
		await process_frame
		_check(menu.game != null and menu.sim is FlowDisplay and menu.stack().is_empty(), "Flow runs from the menu")
		menu.game.silence()
		quit.call()
		for i in 40:
			await process_frame
	_check(menu.game == null and menu.stack().ids() == [&"title"], "back to the menu")

	# The reminder names the last device of the menus: the gamepad, then the mouse (a motion).
	_pad(JOY_BUTTON_DPAD_DOWN)
	var flow_pad: Node = menu.start_flow()
	_check(not flow_pad.keys_last, "launched with the gamepad")
	flow_pad.silence()
	menu.leave_game()
	for i in 40:
		await process_frame
	var motion := InputEventMouseMotion.new()
	motion.relative = Vector2(20.0, 0.0)
	_send(motion)
	var flow_mouse: Node = menu.start_flow()
	_check(flow_mouse.keys_last, "launched with the mouse")
	flow_mouse.silence()
	menu.leave_game()
	for i in 40:
		await process_frame
	root.remove_child(menu)
	menu.free()
	await _f9_and_game_menu()
	await _exported_f9()
	for file in DirAccess.get_files_at(_records):
		DirAccess.remove_absolute(_records.path_join(file))
	DirAccess.remove_absolute(_records)
	if not _failed:
		print("flow solo test ok")
	quit(1 if _failed else 0)

extends SceneTree
## Spec 008, critère 32, dans Flow lancé par le menu : après une panique de la simulation, ni F9 ni
## Recommencer ne relancent quoi que ce soit, ni Échap ni Start n'ouvrent le menu de partie : la carte
## de la panique s'ouvre, et ferme le jeu. Un record en attente d'écriture est encore écrit. La panique
## écrit les deux lignes ERROR attendues par le script de CI.

const Flow := preload("res://flow.gd")
const STEP := 1.0 / 60.0
const COURSE_FILE := "parkour-255"

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("flow panic test failed: ", what)
		_failed = true


func _key(code: Key) -> void:
	for down in [true, false]:
		var event := InputEventKey.new()
		event.physical_keycode = code
		event.keycode = code
		event.pressed = down
		Input.parse_input_event(event)
		Input.flush_buffered_events()


func _start_button() -> void:
	for down in [true, false]:
		var event := InputEventJoypadButton.new()
		event.button_index = JOY_BUTTON_START
		event.pressed = down
		Input.parse_input_event(event)
		Input.flush_buffered_events()


## Échap ferme le jeu, Start ne fait rien : la carte reste seule.
func _only_the_card(menu: Node, flow: Node, when: String) -> void:
	for press: Callable in [_key.bind(KEY_ESCAPE), _start_button]:
		press.call()
		await process_frame
		_check(menu.stack().ids() == [&"game_over"] and menu.game == flow, "only the card %s (%s)" % [when, menu.stack().ids()])


## Une arrivée avec les entrées de flow_solo_test.gd (double saut à trois endroits).
func _finish(flow: Node) -> void:
	for i in 180:
		flow._process(STEP)
	var jumps := [760.0, 1040.0, 1470.0]
	var held := 0
	for i in 900:
		if held == 0 and not jumps.is_empty() and flow.sim.player_feet_px().x >= jumps[0]:
			jumps.pop_front()
			held = 1
		var jump := 0
		if held > 0:
			jump = 2 if held in [1, 16] else 1
			held = held + 1 if held < 30 else 0
		flow.sim.test_set_input(1, 0, jump, 0)
		flow._process(STEP)
		if flow.sim.phase_name() != "running":
			return


func _run() -> void:
	# Aucun test n'écrit dans le dossier du joueur.
	Flow.records_dir = OS.get_temp_dir().path_join("sb-flow-panic-test-%d" % OS.get_process_id())
	var record: String = Flow.records_dir.path_join(COURSE_FILE + ".rec")
	# Un dossier à la place du fichier temporaire : le record ne peut pas encore s'écrire.
	var blocked: String = Flow.records_dir.path_join(COURSE_FILE + ".%d.tmp" % OS.get_process_id())
	DirAccess.make_dir_recursive_absolute(blocked)
	var menu: Node = load("res://menus/menu_root.tscn").instantiate()
	root.add_child(menu)
	var quits := [0]
	menu.quit_call = func(): quits[0] += 1
	await process_frame
	var flow: Node = menu.start_flow()
	var closed := [0]
	flow.closed.connect(func(): closed[0] += 1)
	await process_frame
	flow.set_process(false)
	flow.notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
	_finish(flow)
	_check(flow.sim.phase_name() == "finished" and not FileAccess.file_exists(record), "a record waits (%s)" % flow.sim.phase_name())
	flow.sim.debug_provoke_panic()
	flow._process(0.02)
	_check(flow._crashed and not flow.sim.failure_message().is_empty(), "the game is stopped")
	_key(KEY_ESCAPE)
	_check(menu.stack().is_empty(), "Escape in the frame of the panic")
	_key(KEY_F9)
	_key(KEY_R)
	for i in 3:
		flow._process(0.02)
		await process_frame
	_check(closed[0] == 0, "F9 does nothing after a panic")
	_check(flow.sim.phase_name() == "" and flow.sim.attempt_count() == 0, "nothing restarts")
	_check(menu.stack().ids() == [&"game_over"], "the card opens (%s)" % [menu.stack().ids()])
	if menu.stack().ids() == [&"game_over"]:
		var card: Control = menu.stack().top()
		var message: Label = card.get_node("Card/Box/Message")
		_check(card.panic and message.is_visible_in_tree() and message.text == tr(&"GAME_OVER_PANIC_TEXT")
				and card.get_node("Card/Box/Back").text == tr(&"GAME_OVER_QUIT"), "the card of a panic (%s)" % message.text)
		_check(not flow._error_label.is_visible_in_tree(), "one message, not two")
		card.guard = 0.0
	await _only_the_card(menu, flow, "after a panic")
	_check(quits[0] == 1, "Escape closes the game (%d)" % quits[0])
	# Hors du menu non plus : la scène ne change pas.
	flow.adopted = false
	_key(KEY_F9)
	for i in 3:
		await process_frame
	_check(current_scene == null and flow.is_inside_tree(), "F9 changes no scene")
	flow.silence()
	for i in 40:
		await process_frame
	root.remove_child(menu)
	# Quitter libère les scènes : c'est la dernière tentative d'écrire le record.
	DirAccess.remove_absolute(blocked)
	flow = null
	menu.free()
	_check(FileAccess.file_exists(record), "the record that waited is written when the game closes")
	DirAccess.remove_absolute(record)
	DirAccess.remove_absolute(Flow.records_dir)
	if not _failed:
		print("flow panic test ok")
	quit(1 if _failed else 0)

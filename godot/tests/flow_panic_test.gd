extends SceneTree
## Spec 008, critère 32, dans Flow lancé par le menu : après une panique de la simulation, ni F9 ni
## Recommencer ne relancent quoi que ce soit, ni Échap ni Start n'ouvrent le menu de partie. La panique écrit les deux lignes ERROR attendues par le script de CI.

const Flow := preload("res://flow.gd")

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


func _no_menu(menu: Node, flow: Node, when: String) -> void:
	for press: Callable in [_key.bind(KEY_ESCAPE), _start_button]:
		press.call()
		await process_frame
		_check(menu.stack().is_empty() and menu.game == flow, "no menu %s (%s)" % [when, menu.stack().ids()])


func _run() -> void:
	# Aucun test n'écrit dans le dossier du joueur.
	Flow.records_dir = OS.get_temp_dir().path_join("sb-flow-panic-test")
	var menu: Node = load("res://menus/menu_root.tscn").instantiate()
	root.add_child(menu)
	await process_frame
	var flow: Node = menu.start_flow()
	var closed := [0]
	flow.closed.connect(func(): closed[0] += 1)
	await process_frame
	flow.set_process(false)
	flow.notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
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
	await _no_menu(menu, flow, "after a panic")
	_check(flow._error_label.visible, "the error stays on the screen")
	# Hors du menu non plus : la scène ne change pas.
	flow.adopted = false
	_key(KEY_F9)
	for i in 3:
		await process_frame
	_check(current_scene == null and flow.is_inside_tree(), "F9 keeps the error screen")
	flow.silence()
	for i in 40:
		await process_frame
	root.remove_child(menu)
	menu.free()
	if not _failed:
		print("flow panic test ok")
	quit(1 if _failed else 0)

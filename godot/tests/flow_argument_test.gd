extends SceneTree
## `--flow` (après `--`) : la scène principale ouvre Flow, une seule fois, et F9 rend la partie.
##   godot --headless --path godot --script res://tests/flow_argument_test.gd -- --flow

const Flow := preload("res://flow.gd")

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("flow argument test failed: ", what)
		_failed = true


func _scene_is(script: String, what: String) -> void:
	for i in 5:
		await process_frame
	var scene := current_scene
	_check(scene != null and scene.get_script().resource_path == script, what)
	if scene != null:
		scene.silence()


func _run() -> void:
	_check("--flow" in OS.get_cmdline_user_args(), "run it with -- --flow")
	# Aucun test n'écrit dans le dossier du joueur.
	Flow.records_dir = OS.get_temp_dir().path_join("sb-flow-argument-test")
	await process_frame
	change_scene_to_file("res://main.tscn")
	await _scene_is("res://flow.gd", "--flow opens Flow")
	var test := FlowDisplay.new()
	test.start(FlowDisplay.test_course(), "")
	_check(current_scene.sim.frame_px() == test.frame_px(), "--flow runs the test course")
	for down in [true, false]:
		var event := InputEventKey.new()
		event.physical_keycode = KEY_F9
		event.keycode = KEY_F9
		event.pressed = down
		Input.parse_input_event(event)
		Input.flush_buffered_events()
	await _scene_is("res://main.gd", "F9 gives the game back, without opening Flow again")
	for i in 40:
		await process_frame
	unload_current_scene()
	await process_frame
	if not _failed:
		print("flow argument test ok")
	quit(1 if _failed else 0)

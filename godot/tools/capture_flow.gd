extends Node
## Dev tool (spec 007, tasks 15 to 17): PNG of the Solo screen and of Flow (countdown, run with
## spikes, death, finish with a first, a beaten and a kept record, keyboard and gamepad reminder),
## in a real window (never --headless). The run is driven by scripted inputs. The window is left
## where the capture script puts it: never moved, resized or focused here.
##   bash scripts/dev/capture-fenetre.sh -- res://tools/capture_flow.tscn -- --out=<folder>

const FlowScene := preload("res://flow.tscn")
const FlowScript := preload("res://flow.gd")
const MenuRootScene := preload("res://menus/menu_root.tscn")
const STEP := 1.0 / 60.0
## Where a slow run stops for a moment (px), on the flat ground before the first pit.
const PAUSE_AT := 300.0
## Where the script presses jump (px): the pit of spikes, the low block, the second pit.
const JUMPS := [760.0, 1040.0, 1470.0]

var _out := ""
var _flow: Node


func _ready() -> void:
	if DisplayServer.get_name() == "headless":
		printerr("capture_flow: needs a window, do not run it with --headless.")
		get_tree().quit(2)
		return
	for a in OS.get_cmdline_user_args():
		if a.begins_with("--out="):
			_out = a.substr(6)
	if _out.is_empty():
		_out = ProjectSettings.globalize_path("res://../target/captures-flow")
	DirAccess.make_dir_recursive_absolute(_out)
	# Le record des captures ne va pas dans le dossier du joueur.
	FlowScript.records_dir = _out.path_join("records")
	await _run()
	get_tree().quit()


func _run() -> void:
	await _solo_screen()
	# A record left by an earlier capture would change what the finishes say.
	var records := FlowScript.records_dir
	for file in DirAccess.get_files_at(records):
		DirAccess.remove_absolute(records.path_join(file))
	_flow = FlowScene.instantiate()
	add_child(_flow)
	_flow.set_process(false)
	var sim: FlowDisplay = _flow.sim
	await _steps(30)
	await _save("2-countdown")
	await _steps(150)
	# Walks right: the spikes come into view, then the death.
	sim.test_set_input(1, 0, 0, 0)
	while sim.player_feet_px().x < 640.0 and sim.phase_name() == "running":
		await _steps(1)
	await _save("3-run-spikes")
	while sim.phase_name() == "running":
		await _steps(1)
	await _steps(4)
	await _save("4-death-burst")
	await _steps(4)
	await _save("5-death-burst-later")
	sim.test_set_input(0, 0, 0, 0)
	await _steps(20)
	await _save("6-ready")
	# A slow run (first record), a faster one (beaten), a slow one again (kept).
	await _finish(30, "7-finish-first-record")
	await _restart()
	await _finish(0, "8-finish-record-beaten")
	_device(true)
	await _save("9-finish-record-beaten-gamepad")
	await _restart()
	_device(false)
	await _finish(30, "10-finish-record-kept")
	_device(true)
	await _save("11-finish-record-kept-gamepad")
	_flow.silence()


func _solo_screen() -> void:
	var menu: Node = MenuRootScene.instantiate()
	add_child(menu)
	await get_tree().process_frame
	menu.push(&"main_menu")
	menu.push(&"solo")
	menu.finish_transitions()
	for i in 3:
		await get_tree().process_frame
	await _save("1-solo-screen")
	remove_child(menu)
	menu.free()


## The reminder of the gamepad or of the keyboard: a press the flow scene alone sees.
func _device(gamepad: bool) -> void:
	var event: InputEvent
	if gamepad:
		event = InputEventJoypadButton.new()
		event.button_index = JOY_BUTTON_A
	else:
		event = InputEventKey.new()
		event.physical_keycode = KEY_SHIFT
	event.pressed = true
	_flow._follow_device(event)
	_flow._hud.queue_redraw()


func _restart() -> void:
	_flow.sim.test_set_input(0, 0, 0, 0)
	_flow.sim.request_restart()
	await _steps(30)


## Runs to the finish line, standing still `pause` steps on the way.
func _finish(pause: int, shot: String) -> void:
	var sim: FlowDisplay = _flow.sim
	var next := 0
	var held := 0
	var waited := 0
	for i in 900:
		var x: float = sim.player_feet_px().x
		if waited < pause and x >= PAUSE_AT:
			waited += 1
			sim.test_set_input(0, 0, 0, 0)
			await _steps(1)
			continue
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
		sim.test_set_input(1, 0, jump, 0)
		await _steps(1)
		if sim.phase_name() != "running":
			break
	sim.test_set_input(0, 0, 0, 0)
	await _steps(60)
	print("capture_flow: %s: phase %s, %s" % [shot, sim.phase_name(), _flow._hud.texts()])
	await _save(shot)


func _steps(count: int) -> void:
	for i in count:
		_flow._process(STEP * 1.0001)
	await get_tree().process_frame


func _save(name: String) -> void:
	for i in 3:
		await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(_out.path_join(name + ".png"))

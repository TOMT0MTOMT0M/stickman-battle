extends Node
## Dev tool (spec 007, tasks 15 to 17): PNG of the Solo screen (keyboard and gamepad) and of Flow
## (countdown, run with spikes, death, jumps, ghost and gaps, finish with a first, a beaten and a
## kept record, keyboard and gamepad help, medals, messages about a damaged and an unwritten record),
## in a real window (never --headless). The run is driven by scripted inputs. The window is left
## where the capture script puts it: never moved, resized or focused here.
##   bash scripts/dev/capture-fenetre.sh -- res://tools/capture_flow.tscn -- --out=<folder>
## `--short`: only a run with its ghost and the fullest finish, to look at another window size
## (`--taille 1280x720` before the first `--`).
## `--solo-only`: the pictures of the Solo screen alone.

const FlowScene := preload("res://flow.tscn")
const FlowScript := preload("res://flow.gd")
const MenuRootScene := preload("res://menus/menu_root.tscn")
const STEP := 1.0 / 60.0
## Where a slow run stops for a moment (px), on the flat ground before the first pit.
const PAUSE_AT := 300.0
## Where the script presses jump (px): the pit of spikes, the low block, the second pit.
const JUMPS := [760.0, 1040.0, 1470.0]
## Pictures taken on the way of the first run that finishes (px -> name).
const JUMP_SHOTS := {860.0: "12-first-run-no-ghost", 1230.0: "13-jump-middle", 1570.0: "14-jump-last-pit",
		1850.0: "15-one-second-before-the-finish"}
## MADE UP, for the pictures only: no course has a creator time yet. The rows that the bridge gives
## for a creator time of 0:03,800 and a record of 0:04,108.
const MEDALS := [
	{"key": "FLOW_MEDAL_CREATOR", "time": "0:03,800", "reached": false},
	{"key": "FLOW_MEDAL_GOLD", "time": "0:04,180", "reached": true},
	{"key": "FLOW_MEDAL_SILVER", "time": "0:04,750", "reached": true},
	{"key": "FLOW_MEDAL_BRONZE", "time": "0:05,700", "reached": true},
]

var _out := ""
var _short := false
var _flow: Node


func _ready() -> void:
	if DisplayServer.get_name() == "headless":
		printerr("capture_flow: needs a window, do not run it with --headless.")
		get_tree().quit(2)
		return
	for a in OS.get_cmdline_user_args():
		if a.begins_with("--out="):
			_out = a.substr(6)
		_short = _short or a == "--short"
	if _out.is_empty():
		_out = ProjectSettings.globalize_path("res://../target/captures-flow")
	DirAccess.make_dir_recursive_absolute(_out)
	if "--solo-only" in OS.get_cmdline_user_args():
		await _solo_screen()
		get_tree().quit()
		return
	DirAccess.make_dir_recursive_absolute(_out.path_join("records"))
	# Le record des captures ne va pas dans le dossier du joueur.
	FlowScript.records_dir = _out.path_join("records")
	await _run()
	get_tree().quit()


func _run() -> void:
	if not _short:
		await _solo_screen()
	# A record left by an earlier capture would change what the finishes say.
	var records := FlowScript.records_dir
	for file in DirAccess.get_files_at(records):
		DirAccess.remove_absolute(records.path_join(file))
	_open_flow()
	if _short:
		await _steps(180)
		await _finish(30, "")
		await _restart()
		await _finish(0, "02-finish", {1100.0: "01-run"})
		await _medals("03-finish-with-medals")
		await _close_flow()
		return
	var sim: FlowDisplay = _flow.sim
	await _steps(30)
	await _save("07-countdown")
	await _steps(150)
	# Walks right: the spikes come into view, then the death.
	sim.test_set_input(1, 0, 0, 0)
	while sim.player_feet_px().x < 640.0 and sim.phase_name() == "running":
		await _steps(1)
	await _save("08-run-spikes")
	while sim.phase_name() == "running":
		await _steps(1)
	await _steps(4)
	await _save("09-death-burst")
	await _steps(4)
	await _save("10-death-burst-later")
	sim.test_set_input(0, 0, 0, 0)
	await _steps(20)
	await _save("11-ready")
	# A slow run (first record), a faster one (beaten), a slow one again (kept).
	await _finish(30, "16-finish-first-record", JUMP_SHOTS)
	await _restart()
	await _save("17-ready-over-the-ghost")
	await _finish(0, "21-finish-record-beaten", {900.0: "19-ghost-behind"}, "18-gap-ahead",
			"20-ghost-finishing-behind")
	_device(true)
	await _save("22-finish-record-beaten-gamepad")
	await _medals("23-finish-with-medals")
	await _restart()
	_device(false)
	await _finish(30, "27-finish-record-kept", {900.0: "24-ghost-ahead", 2150.0: "26-ghost-arrived"},
			"25-gap-behind")
	await _restart()
	await _finish(4, "", {700.0: "28-ghost-over-the-player", 1300.0: "29-ghost-over-the-player-jump"})
	await _close_flow()
	# A damaged record file: said before the start.
	var file := FileAccess.open(records.path_join("parkour-255.rec"), FileAccess.WRITE)
	file.store_string("not a record\n")
	file.close()
	_open_flow()
	await _steps(30)
	await _save("30-record-damaged")
	# A folder in the place of the temporary file: the record cannot be written.
	var blocked := records.path_join("parkour-255.%d.tmp" % OS.get_process_id())
	DirAccess.make_dir_absolute(blocked)
	await _steps(150)
	await _finish(10, "31-finish-record-not-saved")
	await _restart()
	await _finish(40, "32-finish-record-kept-not-saved")
	DirAccess.remove_absolute(blocked)
	await _close_flow()


func _open_flow() -> void:
	_flow = FlowScene.instantiate()
	# As from the menus: the help names the key of the menu.
	_flow.adopted = true
	add_child(_flow)
	_flow.set_process(false)


## The sounds are let go of before the end of the program: nothing is reported as leaked.
func _close_flow() -> void:
	_flow.silence()
	for i in 10:
		await get_tree().process_frame
	remove_child(_flow)
	_flow.free()


func _solo_screen() -> void:
	var menu: Node = MenuRootScene.instantiate()
	add_child(menu)
	await get_tree().process_frame
	menu.push(&"main_menu")
	# Today's list, then a longer one, as when the three courses are there.
	menu.push(&"solo")
	await _solo_shot(menu, "01-solo-screen", "Flow", false)
	await _solo_shot(menu, "02-solo-one-course-selected", "Course", false)
	await _solo_shot(menu, "03-solo-screen-gamepad", "Flow", true)
	menu.pop()
	menu.flow_course = 2
	menu.push(&"solo", {"courses": [1, 2, 3]})
	await _solo_shot(menu, "04-solo-courses", "Flow", false)
	await _solo_shot(menu, "05-solo-courses-selected", "Course", false)
	await _solo_shot(menu, "06-solo-courses-selected-gamepad", "Course", true)
	remove_child(menu)
	menu.free()


func _solo_shot(menu: Node, shot: String, entry: String, gamepad: bool) -> void:
	menu.finish_transitions()
	menu.stack().top().get_node("List/" + entry).grab_focus()
	# A press that moves nothing: only the help bar changes.
	var event: InputEvent = InputEventJoypadButton.new() if gamepad else InputEventKey.new()
	if gamepad:
		event.button_index = JOY_BUTTON_BACK
	else:
		event.physical_keycode = KEY_SHIFT
	event.pressed = true
	Input.parse_input_event(event)
	for i in 3:
		await get_tree().process_frame
	await _save(shot)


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
	_flow._hud.update()


## The medals of MEDALS over what is on the screen, until the next step.
func _medals(shot: String) -> void:
	_flow._splits_hud.values = {"gap": "\u22120,50 s", "gap_behind": false, "medals": MEDALS}
	_flow._splits_hud.queue_redraw()
	await _save(shot)


func _restart() -> void:
	_flow.sim.test_set_input(0, 0, 0, 0)
	_flow.sim.request_restart()
	await _steps(30)


## Runs to the finish line, standing still `pause` steps on the way. `gap_shot`: the name of a
## picture at the first gap shown. `after_shot`: that of one just after the finish.
func _finish(pause: int, shot: String, on_the_way := {}, gap_shot := "", after_shot := "") -> void:
	var shots: Dictionary = on_the_way.duplicate()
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
		if not shots.is_empty() and x >= shots.keys()[0]:
			await _save(shots[shots.keys()[0]])
			shots.erase(shots.keys()[0])
		if not gap_shot.is_empty() and sim.splits_hud()["gap"] != "":
			await _steps(10)
			await _save(gap_shot)
			gap_shot = ""
		if sim.phase_name() != "running":
			break
	sim.test_set_input(0, 0, 0, 0)
	await _steps(12)
	if not after_shot.is_empty():
		await _save(after_shot)
	await _steps(48)
	if shot.is_empty():
		return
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

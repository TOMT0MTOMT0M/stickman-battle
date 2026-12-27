extends Node
## Dev tool (spec 007): PNG of the courses of the Solo screen, in a real window (never --headless).
## The courses are chosen and launched in the real menu, then run by the routes of the simulation
## tests (tests/flow_route.gd): the safe one, then the fast one against its ghost. Nothing on the
## screen is made up. `sheets/`: one small picture per second of each run, to follow the camera.
##   bash scripts/dev/capture-fenetre.sh -- res://tools/capture_flow_courses.tscn -- --out=<folder>

const FlowScript := preload("res://flow.gd")
const MenuRootScene := preload("res://menus/menu_root.tscn")
const Route := preload("res://tests/flow_route.gd")
## As in tests/flow_courses_test.gd: exactly one step per call.
const STEP := 1.000001 / 60.0
const SMALL := Vector2i(480, 270)
const COLUMNS := 6
## Pictures of each run: name -> [x, highest y] in px of the simulation; taken once the feet are
## past x, and above y where there is one.
const SHOTS := {
	"1-safe": {"middle-pillars": [5400, INF], "valley": [8200, INF]},
	"1-fast": {"fast-over-the-valley": [7900, INF]},
	"2-safe": {"middle-low-passage": [6350, INF], "valley": [9900, INF]},
	"2-fast": {"fast-over-the-valley": [9300, INF]},
	"3-safe": {"tower-halfway": [5650, 300], "tower-top": [6150, -555], "high-valley": [8350, INF],
			"way-down": [11400, INF], "middle-pillars": [13500, INF]},
	"3-fast": {"fast-chimney": [6300, 200], "fast-tower-top": [6700, INF], "fast-well": [11800, INF]},
}

var _out := ""
var _menu: Node
var _count := 0


func _ready() -> void:
	if DisplayServer.get_name() == "headless":
		printerr("capture_flow_courses: needs a window, do not run it with --headless.")
		get_tree().quit(2)
		return
	for a in OS.get_cmdline_user_args():
		if a.begins_with("--out="):
			_out = a.substr(6)
	if _out.is_empty():
		_out = ProjectSettings.globalize_path("res://../target/captures-flow-courses")
	# Le record des captures ne va pas dans le dossier du joueur, et repart de zéro.
	FlowScript.records_dir = _out.path_join("records")
	DirAccess.make_dir_recursive_absolute(FlowScript.records_dir)
	DirAccess.make_dir_recursive_absolute(_out.path_join("sheets"))
	for file in DirAccess.get_files_at(FlowScript.records_dir):
		DirAccess.remove_absolute(FlowScript.records_dir.path_join(file))
	await _run()
	get_tree().quit()


func _run() -> void:
	_menu = MenuRootScene.instantiate()
	add_child(_menu)
	await get_tree().process_frame
	_menu.push(&"main_menu")
	_menu.push(&"solo")
	for course in FlowDisplay.playable_courses():
		await _choose(course)
		await _save("solo-course-%d" % course)
	for course in FlowDisplay.playable_courses():
		await _choose(course)
		await _key(KEY_UP)
		await _key(KEY_ENTER)
		_menu.finish_transitions()
		await get_tree().process_frame
		var flow: Node = _menu.game
		flow.set_process(false)
		_steps(flow, 30)
		await _save("course-%d-start" % course)
		while flow.sim.phase_name() == "countdown":
			_steps(flow, 1)
		await _race(flow, course, "safe")
		await _save("course-%d-finish-first" % course)
		flow.sim.request_restart()
		_steps(flow, 30)
		await _race(flow, course, "fast")
		await _save("course-%d-finish-beaten" % course)
		flow.silence()
		_menu.change_game()
		_menu.finish_transitions()
		for i in 10:
			await get_tree().process_frame
	remove_child(_menu)
	_menu.free()


## The row of the course, on `course`, with the arrows.
func _choose(course: int) -> void:
	_menu.finish_transitions()
	_menu.stack().top().get_node("List/Flow").grab_focus()
	await _key(KEY_DOWN)
	for i in FlowDisplay.playable_courses().size():
		if _menu.flow_course != course:
			await _key(KEY_RIGHT)


func _race(flow: Node, course: int, kind: String) -> void:
	var sim: FlowDisplay = flow.sim
	var route := Route.new(course, kind)
	var shots: Dictionary = SHOTS["%d-%s" % [course, kind]].duplicate()
	var frames: Array[Image] = []
	for i in 60 * 60:
		route.press(sim)
		_steps(flow, 1)
		if i % 60 == 0:
			var small := await _picture()
			small.resize(SMALL.x, SMALL.y, Image.INTERPOLATE_LANCZOS)
			frames.append(small)
		var feet := sim.player_feet_px()
		if not shots.is_empty():
			var name: String = shots.keys()[0]
			if feet.x >= shots[name][0] and feet.y <= shots[name][1]:
				await _save("course-%d-%s" % [course, name])
				shots.erase(name)
		if sim.phase_name() not in ["running", "ready"]:
			break
	sim.test_set_input(0, 0, 0, 0)
	_steps(flow, 12)
	print("capture_flow_courses: %d %s: %s, gates %s, %s, shots left %s" % [course, kind, sim.phase_name(),
			sim.splits_ms(), flow._hud.texts(), shots.keys()])
	var rows := ceili(float(frames.size()) / COLUMNS)
	var sheet := Image.create(SMALL.x * COLUMNS, SMALL.y * rows, false, frames[0].get_format())
	for i in frames.size():
		sheet.blit_rect(frames[i], Rect2i(Vector2i.ZERO, SMALL), Vector2i(i % COLUMNS, i / COLUMNS) * SMALL)
	sheet.save_png(_out.path_join("sheets/course-%d-%s.png" % [course, kind]))


func _steps(flow: Node, count: int) -> void:
	for i in count:
		flow._process(STEP)


func _key(code: Key) -> void:
	for down in [true, false]:
		var event := InputEventKey.new()
		event.physical_keycode = code
		event.keycode = code
		event.pressed = down
		Input.parse_input_event(event)
		Input.flush_buffered_events()
	await get_tree().process_frame


func _picture() -> Image:
	for i in 2:
		await RenderingServer.frame_post_draw
	return get_viewport().get_texture().get_image()


func _save(name: String) -> void:
	await get_tree().process_frame
	_count += 1
	var picture := await _picture()
	picture.save_png(_out.path_join("%02d-%s.png" % [_count, name]))

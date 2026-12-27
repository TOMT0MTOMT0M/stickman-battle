extends SceneTree
## Spec 007, the three provisional courses from the Solo screen: each is chosen and launched with
## real keys, run to its finish line by the routes of the simulation tests, then restarted. The
## record and the ghost belong to one course, also after leaving it and coming back. No display, no
## real duration, and a folder of its own for the records.
## Run: godot --headless --path godot --script res://tests/flow_courses_test.gd

const Flow := preload("res://flow.gd")
const Route := preload("res://tests/flow_route.gd")
## One step per frame. So small an excess never adds up to one more step here.
const STEP := 1.000001 / 60.0
const COURSES := [1, 2, 3]
const GATES := {1: 4, 2: 4, 3: 5}
const MAX_STEPS := 60 * 60

var _failed := false
var _records := OS.get_temp_dir().path_join("sb-flow-courses-test-%d" % OS.get_process_id())
var _menu: Node


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("flow courses test failed: ", what)
		_failed = true


func _key(code: Key) -> void:
	for down in [true, false]:
		var event := InputEventKey.new()
		event.physical_keycode = code
		event.keycode = code
		event.pressed = down
		Input.parse_input_event(event)
		Input.flush_buffered_events()
	await process_frame


## From the open Solo screen, with the arrows and Enter: `course` runs, stopped at the "Go".
func _launch(course: int) -> Node:
	var screen: Control = _menu.stack().top()
	var row: Button = screen.get_node("List/Course")
	screen.get_node("List/Flow").grab_focus()
	await _key(KEY_DOWN)
	for i in COURSES.size():
		if _menu.flow_course == course:
			break
		await _key(KEY_RIGHT)
	_check(row.value_label == screen.tr("SOLO_COURSE_%d" % course), "%d: its name (%s)" % [course, row.value_label])
	await _key(KEY_UP)
	await _key(KEY_ENTER)
	_menu.finish_transitions()
	await process_frame
	var flow: Node = _menu.game
	if flow == null:
		_check(false, "%d: Flow does not run" % course)
		return null
	flow.set_process(false)
	flow.notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
	_check(flow.course == course, "%d: the course chosen runs (%d)" % [course, flow.course])
	# What a display started on this number shows, and nothing else does.
	var alone := FlowDisplay.new()
	alone.start(course, "")
	_check(flow.sim.frame_px() == alone.frame_px() and flow.sim.finish_line_px() == alone.finish_line_px(),
			"%d: the frame and the finish line of the course" % course)
	while flow.sim.phase_name() == "countdown":
		flow._process(STEP)
	return flow


## Runs a route until the run stops. `shadow`: the ghost must be on the player at every step.
## Returns the gaps shown.
func _race(flow: Node, course: int, kind: String, shadow := false) -> Array:
	var sim: FlowDisplay = flow.sim
	var route := Route.new(course, kind)
	var gaps := []
	var apart := 0
	for i in MAX_STEPS:
		route.press(sim)
		flow._process(STEP)
		var gap: String = sim.splits_hud()["gap"]
		if not gap.is_empty() and (gaps.is_empty() or gaps[-1] != gap):
			gaps.append(gap)
		if shadow and sim.ghost_skeleton().get("head") != sim.player_skeleton()["head"]:
			apart += 1
		if sim.phase_name() not in ["running", "ready"]:
			break
	var at := "%d, %s" % [course, kind]
	_check(sim.phase_name() == "finished", "%s: the finish line (%s at %s, %d cues left)"
			% [at, sim.phase_name(), sim.player_feet_px(), route.cues_left()])
	_check(sim.splits_ms().size() == GATES[course], "%s: every gate (%s)" % [at, sim.splits_ms()])
	_check(not shadow or apart == 0, "%s: the ghost is away from the same run on %d steps" % [at, apart])
	sim.test_set_input(0, 0, 0, 0)
	return gaps


func _to_solo() -> void:
	_menu.game.silence()
	_menu.change_game()
	_menu.finish_transitions()
	for i in 40:
		await process_frame
	_check(_menu.game == null and _menu.stack().ids()[-1] == &"solo", "back on the Solo screen")


func _run() -> void:
	Flow.records_dir = _records
	_check(Array(FlowDisplay.playable_courses()) == COURSES, "the courses of the Solo screen")
	_menu = load("res://menus/menu_root.tscn").instantiate()
	root.add_child(_menu)
	await process_frame
	_menu.push(&"main_menu")
	_menu.push(&"solo")
	_menu.finish_transitions()
	await process_frame
	_check(_menu.flow_course == 1, "the first course at the start")

	# First visit of each: nothing from the course before. The safe route, then the fast one.
	var best := {}
	for course in COURSES:
		var flow: Node = await _launch(course)
		if flow == null:
			break
		var sim: FlowDisplay = flow.sim
		_check(not FileAccess.file_exists(_file(course)), "%d: no record yet" % course)
		_check(sim.ghost_skeleton().is_empty(), "%d: no ghost of another course" % course)
		_check(_race(flow, course, "safe").is_empty(), "%d: no gap without a record" % course)
		var texts: Dictionary = flow._hud.texts()
		var safe: String = texts["final_time"]
		_check(texts["record"] == flow.tr(&"FLOW_NEW_RECORD"), "%d: a first record (%s)" % [course, texts])
		await _restart(flow)
		_check(flow._ghost.visible, "%d: the ghost waits at the start" % course)
		var gaps := _race(flow, course, "fast")
		_check(not gaps.is_empty() and gaps.all(func(gap: String) -> bool: return gap.begins_with("\u2212")),
				"%d: ahead of the safe route (%s)" % [course, gaps])
		texts = flow._hud.texts()
		best[course] = texts["final_time"]
		_check(texts["record"] == flow.tr(&"FLOW_NEW_RECORD_OVER") % safe, "%d: beaten (%s)" % [course, texts])
		print("flow courses: %d, safe %s, fast %s, gaps %s" % [course, safe, best[course], gaps])
		await _to_solo()
		_check(_menu.flow_course == course, "%d: still chosen on the Solo screen" % course)

	# Second visit: the same run again. Its ghost is on the player from end to end, so it is the
	# ghost of this course, and the time read under the finish is the one of this course.
	for course in best:
		var flow: Node = await _launch(course)
		if flow == null:
			break
		_check(flow._ghost.visible, "%d: its ghost after coming back" % course)
		var gaps := _race(flow, course, "fast", true)
		_check(gaps == ["0,00 s"], "%d: level with its own record (%s)" % [course, gaps])
		var texts: Dictionary = flow._hud.texts()
		_check(texts["final_time"] == best[course] and texts["record"] == flow.tr(&"FLOW_RECORD") % best[course],
				"%d: its own record (%s)" % [course, texts])
		await _to_solo()

	root.remove_child(_menu)
	_menu.free()
	for file in DirAccess.get_files_at(_records):
		DirAccess.remove_absolute(_records.path_join(file))
	DirAccess.remove_absolute(_records)
	if not _failed:
		print("flow courses test ok")
	quit(1 if _failed else 0)


func _file(course: int) -> String:
	return _records.path_join("parkour-%d.rec" % course)


func _restart(flow: Node) -> void:
	await _key(KEY_R)
	for i in 60:
		flow._process(STEP)
		if flow.sim.phase_name() == "ready":
			return
	_check(false, "R restarts (%s)" % flow.sim.phase_name())

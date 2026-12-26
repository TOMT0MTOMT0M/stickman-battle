extends Node
## Dev tool (spec 007, tasks 15 and 16): PNG of Flow (countdown, run with spikes, death, finish),
## in a real window (never --headless). The run is driven by scripted inputs. The window is left
## where the capture script puts it: never moved, resized or focused here.
##   bash scripts/dev/capture-fenetre.sh -- res://tools/capture_flow.tscn -- --out=<folder>

const FlowScene := preload("res://flow.tscn")
const FlowScript := preload("res://flow.gd")
const STEP := 1.0 / 60.0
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
	_flow = FlowScene.instantiate()
	add_child(_flow)
	_flow.set_process(false)
	var sim: FlowDisplay = _flow.sim
	await _steps(30)
	await _save("1-countdown")
	await _steps(150)
	# Walks right: the spikes come into view, then the death.
	sim.test_set_input(1, 0, 0, 0)
	while sim.player_feet_px().x < 640.0 and sim.phase_name() == "running":
		await _steps(1)
	await _save("2-run-spikes")
	while sim.phase_name() == "running":
		await _steps(1)
	await _steps(5)
	await _save("3-death")
	sim.test_set_input(0, 0, 0, 0)
	await _steps(20)
	await _save("4-ready")
	var next := 0
	var held := 0
	var shots := {1100.0: "5-run-middle", 1850.0: "6-run-end"}
	for i in 900:
		var x: float = sim.player_feet_px().x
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
		for at: float in shots.keys():
			if x >= at:
				await _save(shots[at])
				shots.erase(at)
		if sim.phase_name() != "running":
			break
	sim.test_set_input(0, 0, 0, 0)
	await _steps(60)
	print("capture_flow: phase %s" % sim.phase_name())
	await _save("7-finish")
	_flow.silence()


func _steps(count: int) -> void:
	for i in count:
		_flow._process(STEP * 1.0001)
	await get_tree().process_frame


func _save(name: String) -> void:
	for i in 3:
		await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(_out.path_join(name + ".png"))

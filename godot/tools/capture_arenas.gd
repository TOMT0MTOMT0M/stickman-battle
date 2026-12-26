extends SceneTree
## Dev tool (spec 016, task 3a): pictures of the two new arenas, at the start and while they
## change. The game is the real scene, opened like `--arena=<name>`; idle players, the steps are
## played faster than real time. Only through the capture door (scripts/dev/CAPTURES.md):
##   bash scripts/dev/capture-fenetre.sh -- --script res://tools/capture_arenas.gd -- --out=<folder>
## With --replay=<folder of a Last Stand replay on the roof>, one more picture, `toit-8-fin`:
## the end of that round (a second after the winner text).

const STEP := 1.0 / 60.0
## [file, arena, step of the picture]. Sabre: the walls start at step 1800 and take 600 steps.
## Last Stand: a shrink every 600 steps, announced 60 steps before.
const SHOTS := [
	["corniches-depart", "ledges", 30],
	["corniches-murs-debut", "ledges", 1950],
	["corniches-murs-avances", "ledges", 2160],
	["toit-8-depart", "hanging_roof", 30],
	["toit-8-annonce-avant-10s", "hanging_roof", 570],
	["toit-8-annonce-avant-50s", "hanging_roof", 2970],
]


func _init() -> void:
	_run()


func _run() -> void:
	var out := ""
	var replay := ""
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--out="):
			out = arg.substr("--out=".length())
		elif arg.begins_with("--replay="):
			replay = arg.substr("--replay=".length())
	if out.is_empty() or DirAccess.make_dir_recursive_absolute(out) != OK:
		printerr("capture_arenas: --out=<folder> is missing or cannot be created")
		quit(1)
		return
	var failed := false
	for shot in SHOTS:
		var main: Node = load("res://main.tscn").instantiate()
		root.add_child(main)
		await process_frame
		main.set_process(false)
		main.silence()
		main._start_arena_from_arguments(PackedStringArray(["--arena=" + shot[1]]))
		var sim: SimDisplay = main._sim
		var guard := 0
		while sim.step_count() < shot[2] and guard < 2000:
			main._process(STEP * mini(5, shot[2] - sim.step_count()))
			await process_frame
			guard += 1
		await RenderingServer.frame_post_draw
		var path: String = "%s/%s.png" % [out, shot[0]]
		if root.get_texture().get_image().save_png(path) == OK:
			print("capture_arenas: %s at step %d" % [path, sim.step_count()])
		else:
			printerr("capture_arenas: cannot write ", path)
			failed = true
		main.queue_free()
		await process_frame
	if not replay.is_empty():
		failed = not await _end_of_round(replay, out + "/toit-8-fin.png") or failed
	quit(1 if failed else 0)


func _end_of_round(replay: String, path: String) -> bool:
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	main.set_process(false)
	main.silence()
	var sim: SimDisplay = main._sim
	var opened: Dictionary = sim.toggle_playback(replay)
	if not opened["ok"]:
		printerr("capture_arenas: ", opened["message"])
		return false
	var after := 0
	while sim.is_playing_back() and after < 60:
		main._process(STEP)
		await process_frame
		if not str(sim.last_stand_hud().get("banner", "")).is_empty():
			after += 1
	# The playback texts are not part of a round.
	main._banner_label.visible = false
	main._notice_label.visible = false
	await RenderingServer.frame_post_draw
	var ok := after == 60 and root.get_texture().get_image().save_png(path) == OK
	print("capture_arenas: %s at step %d, ok %s" % [path, sim.step_count(), ok])
	main.queue_free()
	await process_frame
	return ok

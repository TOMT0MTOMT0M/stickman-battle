extends SceneTree
## Dev tool (spec 016): pictures of the end of a local Sabre match, played by scripted inputs in the
## real scene, faster than real time. Only through the capture door (scripts/dev/CAPTURES.md):
##   bash scripts/dev/capture-fenetre.sh --duree 150 -- --script res://tools/capture_sabre_end.gd -- --out=<folder>
## Three pictures, a second after the end:
##   plate-fin            flat arena, J1 wins on the floor
##   corniches-fin        Les Corniches, J1 wins standing on the beam, walls still open
##   corniches-fin-murs   the same, walls closed
## `--shots=<name>,<name>` takes only these.

const Launch := preload("res://launch.gd")
const BeamWin := preload("res://tests/sabre_beam_win.gd")
const STEP := 1.0 / 60.0
const SHOTS := ["plate-fin", "corniches-fin", "corniches-fin-murs"]
const MAX_STEPS := 20000


func _init() -> void:
	_run()


func _run() -> void:
	var out := ""
	var shots := PackedStringArray(SHOTS)
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--out="):
			out = arg.substr("--out=".length())
		elif arg.begins_with("--shots="):
			shots = arg.substr("--shots=".length()).split(",")
	if out.is_empty() or DirAccess.make_dir_recursive_absolute(out) != OK:
		printerr("capture_sabre_end: --out=<folder> is missing or cannot be created")
		quit(1)
		return
	var failed := false
	for shot in shots:
		if shot not in SHOTS:
			printerr("capture_sabre_end: unknown picture ", shot)
			failed = true
			continue
		failed = not await _shot(shot, "%s/%s.png" % [out, shot]) or failed
	quit(1 if failed else 0)


func _shot(shot: String, path: String) -> bool:
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	main.set_process(false)
	main.silence()
	var sim: SimDisplay = main._sim
	var flat := shot == "plate-fin"
	var result := Launch.sabre_local(sim) if flat else Launch.arena_local(sim, "ledges", false)
	main._after_new_game()
	var win := BeamWin.new()
	if shot == "corniches-fin":
		# Two late touches: the walls have no time to move.
		win.touches = [1650, 2150]
	for i in MAX_STEPS:
		if sim.match_over():
			break
		if flat:
			_attack(sim, i)
		else:
			win.play(sim)
		main._process(STEP)
		if i % 60 == 0:
			await process_frame
	var ended := sim.match_over()
	sim.test_set_input(0, 0, 0, 0)
	for i in 60:
		main._process(STEP)
	main.hide_notice()
	await process_frame
	await RenderingServer.frame_post_draw
	var ok: bool = result["ok"] and ended and root.get_texture().get_image().save_png(path) == OK
	print("capture_sabre_end: %s, ok %s" % [path, ok])
	main.queue_free()
	await process_frame
	return ok


## J1 walks to J2 and strikes every 30 steps; J2 does nothing.
func _attack(sim: SimDisplay, step: int) -> void:
	var gap := sim.player_feet_px(1).x - sim.player_feet_px(0).x
	var near := absf(gap) <= 60.0
	sim.test_set_input(0 if near else int(signf(gap)), 0, 0, 0)
	sim.test_set_action(2 if near and step % 30 == 0 else 0)

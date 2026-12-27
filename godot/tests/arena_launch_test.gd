extends SceneTree
## Spec 016, tâche 3a : `--arena=<nom>` ouvre en local Les Corniches (Sabre) ou Le Toit suspendu
## (Last Stand) ; les solides et les sols dessinés viennent du pont. Un refus ne laisse que son
## message à l'écran, et aucune partie nouvelle ne démarre.

const STEP := 1.0 / 60.0

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("arena launch test failed: ", what)
		_failed = true


## Une scène de jeu neuve, puis la lecture des arguments `args` comme au lancement.
func _launch(args: Array) -> Node:
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	main.set_process(false)
	main.silence()
	var taken: bool = main._start_arena_from_arguments(PackedStringArray(args))
	_check(taken == not args.is_empty(), "%s: taken %s" % [args, taken])
	return main


func _close(main: Node) -> void:
	main.queue_free()
	await process_frame


## Avance la partie de `main` jusqu'au pas `step`.
func _until(main: Node, step: int) -> void:
	var sim: SimDisplay = main._sim
	var guard := 0
	while sim.step_count() < step and guard < 2000:
		main._process(STEP * mini(5, step - sim.step_count()))
		await process_frame
		guard += 1
	_check(sim.step_count() == step, "step %d reached (%d)" % [step, sim.step_count()])


## F5 puis F6 : la relecture montre l'arène jouée, et la partie d'après aussi.
func _replay_keeps_the_arena(main: Node, what: String) -> void:
	var sim: SimDisplay = main._sim
	var dir := ProjectSettings.globalize_path("user://arena_launch_%d" % OS.get_process_id())
	var saved := sim.save_recording(dir)
	_check(saved["ok"], "%s: the replay is written: %s" % [what, saved["message"]])
	_check(sim.toggle_playback(dir)["ok"] and sim.is_playing_back(), "%s: the replay opens" % what)
	main._process(STEP * 5.0)
	_check(sim.arena_number() == 1, "%s: the arena of the replay" % what)
	_check(sim.toggle_playback(dir)["ok"] and not sim.is_playing_back(), "%s: F6 again" % what)
	main._process(STEP)
	_check(sim.arena_number() == 1, "%s: the arena of the next game" % what)
	for file in DirAccess.get_files_at(dir):
		DirAccess.remove_absolute(dir.path_join(file))
	DirAccess.remove_absolute(dir)


## Le Toit suspendu jusqu'après le dernier palier : bandes, toit qui fond puis disparaît.
func _play_the_roof() -> void:
	var main: Node = await _launch(["--arena=hanging_roof"])
	var sim: SimDisplay = main._sim
	# [pas, sols, largeur du toit, bandes]
	for at in [[570, 2, 420.0, 4], [601, 2, 336.0, 0], [2401, 2, 84.0, 0], [2970, 2, 84.0, 4],
			[3001, 1, 0.0, 0]]:
		await _until(main, at[0])
		var shown: Dictionary = sim.last_stand_platform()
		var floors: Array = shown["floors"]
		_check(floors.size() == at[1], "roof, step %d: %d floors (%s)" % [at[0], at[1], floors])
		if floors.size() == 2:
			_check(is_equal_approx(floors[1].size.x, at[2]), "roof, step %d: the roof %s" % [at[0], floors[1]])
		_check(shown["bands"].size() == at[3], "roof, step %d: bands %s" % [at[0], shown["bands"]])
	_replay_keeps_the_arena(main, "roof")
	await _close(main)


## Les Corniches jusqu'aux murs fermés : les corniches ne bougent pas, les murs oui.
func _play_the_ledges() -> void:
	var main: Node = await _launch(["--arena=ledges"])
	await _until(main, 2500)
	var solids: Array = main._sim.solids_px()
	_check(solids.size() == 7 and solids[0].end.x == 456.0 and solids[1].position.x == 856.0,
			"ledges: the walls are closed (%s)" % [solids])
	_check(solids[4] == Rect2(16, 440, 200, 16), "ledges: the ledge has not moved (%s)" % [solids])
	_replay_keeps_the_arena(main, "ledges")
	await _close(main)


func _run() -> void:
	var main: Node = await _launch([])
	_check(main._sim.game_id() == 0 and not main._notice_label.visible, "nothing without --arena")
	_check(main._sim.arena_number() == 0, "the sandbox: arena 0")
	await _close(main)

	main = await _launch(["--arena=ledges"])
	_check(main._sim.game_id() == 1 and main._sim.arena_number() == 1, "ledges: the Sabre")
	_check(main._solids.size() == 7, "ledges: four sides and three inner solids (%s)" % [main._solids])
	_check(main._solids.slice(4) == [Rect2(16, 440, 200, 16), Rect2(1096, 440, 200, 16),
			Rect2(556, 280, 200, 16)], "ledges: the inner solids (%s)" % [main._solids])
	_check("Les Corniches" in main._notice_label.text, "ledges: the notice")
	await _close(main)

	main = await _launch(["--arena=hanging_roof"])
	_check(main._sim.game_id() == 2 and main._sim.player_count() == 8, "roof: Last Stand of 8")
	_check(main._sim.arena_number() == 1, "roof: the arena number")
	var shown: Dictionary = main._sim.last_stand_platform()
	_check(shown["floors"] == [Rect2(138, 560, 1400, 16), Rect2(628, 380, 420, 16)],
			"roof: the floors (%s)" % [shown["floors"]])
	_check(shown["bands"].is_empty(), "roof: no band at the start")
	_check("Le Toit suspendu" in main._notice_label.text, "roof: the notice")
	await _close(main)

	# Chaque refus : l'écran de refus avec son message, et aucune autre partie.
	for refusal in [[["--arena"], "sans nom"], [["--arena="], "sans nom"],
			[["--arena=roof"], "arène inconnue"], [["--arena=flat"], "rien à choisir"],
			[["--arena=ledges", "--duel=udp"], "jeu local"],
			[["--arena=ledges", "--room=udp"], "jeu local"]]:
		var args: Array = refusal[0]
		main = await _launch(args)
		_check(main._sim.game_id() == 0 and main._sim.online_status() == "offline", "%s: the sandbox" % [args])
		_check(main._refused and main._error_label.visible
				and refusal[1] in main._error_label.text,
				"%s: the message (%s)" % [args, main._error_label.text])
		await _close(main)

	await _play_the_roof()
	await _play_the_ledges()

	var script: GDScript = load("res://main.gd")
	_check(script._wants_menu(PackedStringArray(["--menu"])), "--menu alone opens the menu")
	for arg in ["--arena=ledges", "--arena", "--arena=nothing"]:
		_check(not script._wants_menu(PackedStringArray(["--menu", arg])),
				"no menu over %s" % arg)

	quit(1 if _failed else 0)

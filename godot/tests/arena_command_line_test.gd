extends SceneTree
## Spec 016, tâche 3a : le vrai `_ready` de main.gd lit la ligne de commande. Lancer avec
## `--arena=ledges` après `--`, seul ou avec `--duel=udp`, qui est alors refusé ; ou avec
## `--arena=random`, seul (Sabre) ou avec `--last-stand-players=3` (voir scripts/ci/godot-smoke.sh).

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("arena command line test failed: ", what)
		_failed = true


func _run() -> void:
	await process_frame
	var args := OS.get_cmdline_user_args()
	var random := "--arena=random" in args
	_check(random or "--arena=ledges" in args, "run with --arena=<name> after --: %s" % [args])
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	main.silence()
	for i in 10:
		await process_frame
	var sim: SimDisplay = main._sim
	if "--duel=udp" in args:
		_check(main._refused and "jeu local" in main._error_label.text,
				"--duel is refused: %s" % main._error_label.text)
		_check(sim.game_id() == 0 and sim.online_status() == "offline", "no game is started")
	elif random:
		var last_stand := "--last-stand-players=3" in args
		_check(sim.game_id() == (2 if last_stand else 1) and sim.player_count() == (3 if last_stand else 2),
				"the game: %d, %d players" % [sim.game_id(), sim.player_count()])
		_check(sim.arena_choice() == "random" and sim.arena_name() in SimDisplay.arena_names(sim.game_id()),
				"an arena is drawn (%s)" % sim.arena_name())
		_check(not main._refused and "(au hasard)" in main._notice_label.text,
				"the notice: %s" % main._notice_label.text)
	else:
		_check(sim.game_id() == 1 and sim.arena_number() == 1, "Les Corniches are played")
		_check(sim.solids_px().size() == 7 and not main._refused, "the inner solids are there")
	main.queue_free()
	for i in 30:
		await process_frame
	if _failed:
		quit(1)
	else:
		print("arena command line ok")
		quit(0)

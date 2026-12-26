extends SceneTree
## Spec 016, tâche 3a : `--arena=<nom>` ouvre en local Les Corniches (Sabre) ou Le Toit suspendu
## (Last Stand) ; les solides et les sols dessinés viennent du pont. Un refus ne laisse que son
## message à l'écran, et aucune partie nouvelle ne démarre.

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

	var script: GDScript = load("res://main.gd")
	_check(script._wants_menu(PackedStringArray(["--menu"])), "--menu alone opens the menu")
	for arg in ["--arena=ledges", "--arena", "--arena=nothing"]:
		_check(not script._wants_menu(PackedStringArray(["--menu", arg])),
				"no menu over %s" % arg)

	quit(1 if _failed else 0)

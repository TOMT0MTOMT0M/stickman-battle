extends SceneTree
## Tâche 16 (spec 003, critère 55) : `--duel=steam` lu par main.gd, sans jamais initialiser Steam.
##
## - Binaire sans la feature `steam` (celui de `cargo build`, celui de la CI) : `--duel=steam`,
##   avec ou sans `--peer`, est refusé avec le message du pont, seul à l'écran (critère 59).
## - Binaire avec la feature : seuls les refus d'avant Steam sont essayés (identifiant illisible ou
##   qui n'est pas celui d'un joueur). Un identifiant valable
##   initialiserait Steam : jamais dans ce test.

const Launch := preload("res://launch.gd")

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("duel steam test failed: ", what)
		_failed = true


func _run() -> void:
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	main.set_process(false)
	var sim: SimDisplay = main._sim
	var epoch := sim.view_epoch()
	var peers := ["abc", "42"]
	if not SimDisplay.steam_build():
		peers = ["", "76561197960265729", "abc"]
	for peer: String in peers:
		# Each case starts from a screen with no refusal.
		main._refused = false
		main._hud.visible = true
		main._error_label.visible = false
		var args := PackedStringArray(["--duel=steam"])
		if not peer.is_empty():
			args.append("--peer=" + peer)
		# Without the feature, a lone `--duel=steam` is refused too.
		var expected: Dictionary = Launch.duel_steam(SimDisplay.new(), peer)
		_check(not expected["ok"], "%s: the bridge refuses" % peer)
		var started: bool = main._start_duel_from_arguments(args)
		var steps := sim.step_count()
		main._process(1.0 / 60.0)
		await process_frame
		_check(not started, "%s: no duel is started" % peer)
		_check(sim.online_status() == "offline" and sim.view_epoch() == epoch, "%s: offline" % peer)
		_check(sim.step_count() == steps, "%s: the simulation does not run" % peer)
		var text: String = main._error_label.text
		_check(main._error_label.visible and text == "Duel refusé : " + expected["message"],
				"%s: the message says why: %s" % [peer, text])
		_check(not main._hud.visible, "%s: nothing of the game is shown" % peer)
	_check(SimDisplay.steam_language() == "", "Steam was never opened: no Steam language")
	if _failed:
		quit(1)
	else:
		print("duel steam ok (steam build: %s)" % SimDisplay.steam_build())
		quit(0)

extends SceneTree
## Tâche 16 (spec 003, critère 55) : `--duel=steam` lu par main.gd, sans jamais initialiser Steam.
##
## - Binaire sans la feature `steam` (celui de `cargo build`, celui de la CI) : `--duel=steam`,
##   avec ou sans `--peer`, est refusé avec le message qui dit comment compiler, et le jeu local
##   continue.
## - Binaire avec la feature : seuls les refus d'avant Steam sont essayés (identifiant illisible ou
##   qui n'est pas celui d'un joueur) ; le jeu local continue. Un identifiant valable
##   initialiserait Steam : jamais dans ce test.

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
	var sim: SimDisplay = main._sim
	var epoch := sim.view_epoch()
	var cases := [
		["unreadable", ["--duel=steam", "--peer=abc"], "illisible"],
		["not a player", ["--duel=steam", "--peer=42"], "ce n'est pas l'identifiant"],
	]
	if not SimDisplay.steam_build():
		cases = [
			["no peer", ["--duel=steam"], "compilé sans Steam"],
			["empty peer", ["--duel=steam", "--peer="], "compilé sans Steam"],
			["a peer", ["--duel=steam", "--peer=76561197960265729"], "compilé sans Steam"],
			["unreadable", ["--duel=steam", "--peer=abc"], "compilé sans Steam"],
		]
	for case in cases:
		main._notice_label.visible = false
		var started: bool = main._start_duel_from_arguments(PackedStringArray(case[1]))
		_check(not started, "%s: no duel is started" % case[0])
		_check(sim.online_status() == "offline", "%s: offline" % case[0])
		_check(sim.view_epoch() == epoch and sim.player_count() > 0, "%s: the local game stays" % case[0])
		var text: String = main._notice_label.text
		_check(main._notice_label.visible and text.begins_with("Duel refusé") and case[2] in text,
				"%s: the message says why: %s" % [case[0], text])
		_check(not main._steam_label.visible, "%s: no Steam identifier is shown" % case[0])
		await process_frame
	_check(SimDisplay.steam_language() == "", "Steam was never opened: no Steam language")
	if _failed:
		quit(1)
	else:
		print("duel steam ok (steam build: %s)" % SimDisplay.steam_build())
		quit(0)

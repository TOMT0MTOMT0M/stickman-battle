extends SceneTree
## Spec 016, critère 18 : du nom d'une arène au numéro que le pont attend, pour chaque jeu en ligne.
## Steam n'est jamais ouvert.
## Run: godot --headless --path godot --script res://tests/arena_number_test.gd

const ArenaNumber := preload("res://arena_number.gd")

var _failed := false


func _init() -> void:
	for entry in [[ArenaNumber.DUEL, "flat", 0], [ArenaNumber.DUEL, "ledges", 1],
			[ArenaNumber.GROUP, "flat", 0], [ArenaNumber.GROUP, "hanging_roof", 1],
			# An arena of the other game, then names no game has.
			[ArenaNumber.DUEL, "hanging_roof", -1], [ArenaNumber.GROUP, "ledges", -1],
			[ArenaNumber.DUEL, "", -1], [ArenaNumber.GROUP, "moon", -1], [ArenaNumber.DUEL, "Flat", -1]]:
		var number := ArenaNumber.of(entry[0], entry[1])
		_check(number == entry[2], "%s: %d expected, %d given" % [entry[1], entry[2], number])
	# The bridge takes the number, and can leave it out. Without the feature it refuses before Steam.
	if not SimDisplay.steam_build():
		var sim := SimDisplay.new()
		for entry in [[sim.start_duel_steam(""), 0], [sim.start_duel_steam("", 1), 1],
				[sim.start_room_steam("", ""), 0], [sim.start_room_steam("", "", "", 1), 1]]:
			var result: Dictionary = entry[0]
			_check(not result["ok"] and result["asked_arena"] == entry[1] and result["arena"] == -1,
					"arena %d: %s" % [entry[1], result])
			_check(not "arène" in result["message"], "arena %d exists: %s" % [entry[1], result])
		# A number the game does not have reaches the launch: the refusal names the arena, not Steam.
		for result: Dictionary in [sim.start_duel_steam("", 2), sim.start_room_steam("", "", "", 2)]:
			_check(result["message"].begins_with("cette arène n'existe pas"), "unknown number: %s" % result)
	if _failed:
		quit(1)
	else:
		print("arena number ok")
		quit(0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("arena number test failed: ", what)
		_failed = true

extends SceneTree
## Spec 016, criterion 19: the arena of a local game, chosen or drawn at random. The names of the
## bridge, both games launched on each choice, a random game played back on its arena, the rematch of
## the menus (a chosen arena returns, "at random" draws again), and `random` refused online.
## Run: godot --headless --path godot --script res://tests/arena_choice_test.gd

const Launch := preload("res://launch.gd")
const ArenaNumber := preload("res://arena_number.gd")
const Reglages := preload("res://reglages.gd")
const MenuRootScene := preload("res://menus/menu_root.tscn")

const STEP := 1.0 / 60.0
const SABRE := 1
const LAST_STAND := 2

var _failed := false
var _parts := 0


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("arena choice test failed: ", what)
		_failed = true


func _run() -> void:
	await process_frame
	_one_list()
	_every_choice_starts()
	_a_random_game_plays_back()
	_never_online()
	await _rematches()
	_check(_parts == 5, "every part ran to its end (%d of 5)" % _parts)
	if _failed:
		quit(1)
	else:
		print("arena choice ok")
		quit(0)


## The names of the bridge are those of the online screens and of the settings file, same numbers.
func _one_list() -> void:
	for entry in [[SABRE, ArenaNumber.DUEL, Reglages.DUEL_ARENAS, "ledges"],
			[LAST_STAND, ArenaNumber.GROUP, Reglages.GROUP_ARENAS, "hanging_roof"]]:
		var names := SimDisplay.arena_names(entry[0])
		_check(names.size() >= 2 and names[0] == Launch.FLAT_ARENA and entry[3] in names,
				"the names of game %d: %s" % [entry[0], names])
		_check(names == PackedStringArray(entry[1].keys()) and names == PackedStringArray(entry[2]),
				"game %d: one list (%s, %s, %s)" % [entry[0], names, entry[1], entry[2]])
		var offered := Launch.local_arenas(entry[0])
		_check(offered[0] == Launch.RANDOM_ARENA and offered.slice(1) == names,
				"game %d: at random first (%s)" % [entry[0], offered])
	_check(SimDisplay.arena_names(0).is_empty() and SimDisplay.arena_names(-1).is_empty(),
			"no arena to choose elsewhere")
	_parts += 1


func _every_choice_starts() -> void:
	for game: int in [SABRE, LAST_STAND]:
		var players := 2 if game == SABRE else 5
		var names := SimDisplay.arena_names(game)
		for choice in Launch.local_arenas(game):
			var what := "game %d, %s" % [game, choice]
			var sim := SimDisplay.new()
			_check(sim.arena_name() == "" and sim.arena_choice() == "", "%s: nothing before" % what)
			var result := Launch.game_local(sim, game, choice, players)
			_check(Launch.started(result) and not str(result["message"]).is_empty(), "%s: %s" % [what, result])
			_check(sim.game_id() == game and sim.player_count() == players, "%s: the game" % what)
			_check(sim.arena_choice() == choice, "%s: the choice (%s)" % [what, sim.arena_choice()])
			_check(names.find(sim.arena_name()) == sim.arena_number(), "%s: the arena (%s)" % [what, sim.arena_name()])
			_check(choice == Launch.RANDOM_ARENA or sim.arena_name() == choice, "%s: the chosen one" % what)
		# A name of nothing, then one of the other game: the names are in the refusal.
		var other: String = SimDisplay.arena_names(LAST_STAND if game == SABRE else SABRE)[1]
		for wrong: String in ["moon", other]:
			var sim := SimDisplay.new()
			var refused := Launch.game_local(sim, game, wrong, players)
			_check(not refused["ok"] and sim.game_id() == -1, "game %d, %s: refused" % [game, wrong])
			for possible in Launch.local_arenas(game):
				_check(possible in refused["message"], "%s is named: %s" % [possible, refused["message"]])
	_parts += 1


## F5 then F6: the replay of a random game holds the arena that was played.
func _a_random_game_plays_back() -> void:
	for game: int in [SABRE, LAST_STAND]:
		var sim := SimDisplay.new()
		Launch.game_local(sim, game, Launch.RANDOM_ARENA, 3)
		var arena := sim.arena_name()
		for i in 60:
			sim.update(STEP, null)
		var dir := ProjectSettings.globalize_path("user://arena_choice_%d_%d" % [OS.get_process_id(), game])
		var saved := sim.save_recording(dir)
		_check(saved["ok"], "game %d: the replay is written: %s" % [game, saved["message"]])
		var reader := SimDisplay.new()
		reader.start(1, 1, 0)
		_check(reader.toggle_playback(dir)["ok"] and reader.is_playing_back(), "game %d: it opens" % game)
		_check(reader.game_id() == game and reader.arena_name() == arena and reader.arena_choice() == arena,
				"game %d: played back on %s (%s, %s)" % [game, arena, reader.arena_name(), reader.arena_choice()])
		reader.toggle_playback(dir)
		for file in DirAccess.get_files_at(dir):
			DirAccess.remove_absolute(dir.path_join(file))
		DirAccess.remove_absolute(dir)
	_parts += 1


## `random` online is refused before the bridge, hence before Steam; so is its reserved number, 15.
func _never_online() -> void:
	var sim := SimDisplay.new()
	for result: Dictionary in [Launch.duel_steam(sim, "", Launch.RANDOM_ARENA),
			Launch.room_steam(sim, "", "", "", Launch.RANDOM_ARENA)]:
		_check(not result["ok"] and "en local seulement" in result["message"], "random online: %s" % result)
	for result: Dictionary in [sim.start_duel_steam("", 15), sim.start_room_steam("", "", "", 15)]:
		_check(not result["ok"] and result["message"].begins_with("cette arène n'existe pas"), "15: %s" % result)
	_check(sim.game_id() == -1, "nothing started")
	_parts += 1


## The rematch of MenuRoot, on real games.
func _rematches() -> void:
	for game: int in [SABRE, LAST_STAND]:
		var players := 2 if game == SABRE else 3
		for choice in Launch.local_arenas(game):
			var what := "rematch, game %d, %s" % [game, choice]
			var menu := MenuRootScene.instantiate()
			root.add_child(menu)
			await process_frame
			var display := SimDisplay.new()
			var result := Launch.game_local(display, game, choice, players)
			menu.start_game(display, result)
			display = null
			await process_frame
			var first: String = menu.sim.arena_name()
			var changed := false
			# Two arenas at least: forty draws all alike are one chance in a million of millions.
			for i in 40 if choice == Launch.RANDOM_ARENA else 3:
				var before: Object = menu.sim
				menu.rematch()
				menu.finish_transitions()
				await process_frame
				_check(menu.sim != before and menu.sim.game_id() == game
						and menu.sim.player_count() == players, "%s: a new game" % what)
				_check(menu.sim.arena_choice() == choice, "%s: the choice is kept (%s)" % [what, menu.sim.arena_choice()])
				changed = menu.sim.arena_name() != first
				if changed:
					break
			_check(changed == (choice == Launch.RANDOM_ARENA), "%s: from %s to %s" % [what, first, menu.sim.arena_name()])
			root.remove_child(menu)
			menu.free()
			for i in 30:
				await process_frame
				OS.delay_msec(5)
	_parts += 1

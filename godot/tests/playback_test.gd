extends SceneTree
## Tâche 8b (spec 002, critères 23 et 24) : F6 rejoue le dernier replay enregistré. La scène
## principale tourne sans affichage, dans un dossier de replays à ce test (main.replay_dir) : rien
## ne dépend des replays de l'utilisateur et rien n'est laissé derrière. Vérifie : F6 sur un dossier
## vide (message, la partie continue) ; une partie jouée avec des entrées, F5 deux fois (F6 prend le
## DERNIER fichier), F2 pour être dans l'autre arène ; F6 : la relecture refait les mêmes positions
## pas à pas, l'arène affichée est celle du replay, les contrôles injectés ne changent rien, F5 et
## F2 sont refusés pendant la relecture, un texte l'indique ; à la fin une partie neuve repart dans
## l'arène d'avant ; F6 pendant une relecture l'arrête ; un fichier abîmé donne un message et la
## partie continue. Aucun calcul ni lecture de bits de replay ici : tout passe par le pont.

const UdpPorts := preload("res://tests/udp_ports.gd")
const STEP := 1.0 / 60.0

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("playback test failed: ", what)
		_failed = true


func _key(code: Key) -> void:
	for down in [true, false]:
		var ev := InputEventKey.new()
		ev.physical_keycode = code
		ev.keycode = code
		ev.pressed = down
		Input.parse_input_event(ev)
		Input.flush_buffered_events()


func _frame(main: Node, delta: float = STEP) -> void:
	main._process(delta)
	await process_frame


func _clean(dir: String) -> void:
	if not DirAccess.dir_exists_absolute(dir):
		return
	for file in DirAccess.get_files_at(dir):
		DirAccess.remove_absolute(dir.path_join(file))
	DirAccess.remove_absolute(dir)


## F6 après le départ de l'autre joueur : l'hôte n'a plus ni partie locale ni partie en ligne, et la
## relecture tourne jusqu'à sa fin.
func _after_the_other_left(main: Node) -> void:
	var sim: SimDisplay = main._sim
	var other := SimDisplay.new()
	var ports := UdpPorts.new()
	var pair := ports.take(2)
	var addrs := ["127.0.0.1:%d" % pair[0], "127.0.0.1:%d" % pair[1]]
	_check(sim.start_duel_udp("0", addrs[0], addrs[1])["ok"] and other.start_duel_udp("1", addrs[1], addrs[0])["ok"],
			"both hosts launch")
	for i in 3000:
		await _frame(main)
		other.update(STEP, null)
		if sim.step_count() > 20:
			break
		OS.delay_msec(2)
	_check(sim.online_status() == "running" and sim.step_count() > 20, "the duel runs")
	other = null
	sim.test_expire_the_others()
	_check(sim.online_status() == "disconnected", "the other left: %s" % sim.online_status())
	_key(KEY_F6)
	_check(sim.is_playing_back() and sim.online_status() == "offline", "F6 plays: %s" % main._last_playback)
	for i in 10:
		await _frame(main)
	_check(sim.step_count() == 10 and not main._crashed and not main._error_label.visible,
			"the playback runs, no error screen (step %d)" % sim.step_count())
	for i in 2000:
		if not sim.is_playing_back():
			break
		await _frame(main)
	await _frame(main)
	_check(not sim.is_playing_back() and not main._crashed and sim.player_count() > 0, "then a new game runs")


func _run() -> void:
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	main.set_process(false)
	var sim: SimDisplay = main._sim
	var dir := ProjectSettings.globalize_path("user://test-playback-8b")
	_clean(dir)
	main.replay_dir = dir

	# Dossier absent : un message, la partie continue.
	sim.test_set_input(1, 0, 0, 0)
	for i in 10:
		await _frame(main)
	_key(KEY_F6)
	_check(not main._last_playback["ok"] and "Aucun replay" in main._last_playback["message"],
			"F6 without a replay gives a message: %s" % main._last_playback)
	_check(not sim.is_playing_back() and sim.step_count() == 10, "the game goes on")
	_check(main._notice_label.visible, "the message is on screen")
	# Dossier vide : pareil.
	DirAccess.make_dir_recursive_absolute(dir)
	_key(KEY_F6)
	_check(not main._last_playback["ok"] and not sim.is_playing_back(), "an empty folder is a message too")
	await _frame(main)
	_check(sim.step_count() == 11, "still playing after the empty folder")

	# Une partie neuve, jouée avec des entrées : course, saut, dash. Positions de chaque pas.
	_key(KEY_F2)
	_key(KEY_F2)
	_check(sim.step_count() == 0 and main._arena == 0, "a new game in the arena")
	var arena_frame: Rect2 = main._frame
	var course: Array[Vector2] = []
	var plan := [[120, 1, 0, 0], [1, 1, 2, 0], [29, 1, 1, 0], [1, 1, 0, 2], [49, 0, 0, 0]]
	for part in plan:
		sim.test_set_input(part[1], 0, part[2], part[3])
		for i in part[0]:
			await _frame(main)
			course.append(sim.player_feet_px(0))
	_check(sim.step_count() == 200 and course.size() == 200, "200 steps played: %d" % sim.step_count())
	_key(KEY_F5)
	var first: String = main._last_save.get("path", "")
	_check(main._last_save.get("ok", false), "first F5: %s" % main._last_save)
	# 40 pas de plus, puis un second F5 : le dernier fichier est le plus long.
	sim.test_set_input(-1, 0, 0, 0)
	for i in 40:
		await _frame(main)
		course.append(sim.player_feet_px(0))
	_key(KEY_F5)
	var second: String = main._last_save.get("path", "")
	_check(second != "" and second != first and second.get_file() > first.get_file(),
			"the second file sorts after the first: %s %s" % [first, second])
	_check(course.size() == 240, "240 steps in the course")
	var files_before := DirAccess.get_files_at(dir).size()
	_check(files_before == 2, "two replays in the test folder: %d" % files_before)

	# F2 : on est dans la piste, une autre arène que celle du replay.
	_key(KEY_F2)
	_check(main._arena == 1 and sim.step_count() == 0, "the track, a new game")
	var track_frame: Rect2 = main._frame
	_check(track_frame != arena_frame, "the two arenas differ")
	for i in 7:
		await _frame(main)
	_check(sim.step_count() == 7, "7 steps on the track")

	# F6 : relecture du DERNIER fichier (240 pas), dans l'arène du replay.
	_key(KEY_F6)
	_check(main._last_playback["ok"], "F6 started: %s" % main._last_playback)
	_check(sim.is_playing_back() and second.get_file() in main._last_playback["message"],
			"it plays the last file: %s" % main._last_playback["message"])
	_check(sim.step_count() == 0, "the playback starts at step 0")
	_check(main._frame == arena_frame, "the displayed arena is the replay's, not the track")
	_check(main._notice_label.visible, "a message tells it started")

	# Les contrôles du joueur sont ignorés : on en injecte pendant toute la relecture.
	sim.test_set_input(-1, 0, 2, 2)
	var redone: Array[Vector2] = []
	for i in 239:
		await _frame(main)
		redone.append(sim.player_feet_px(0))
		_check(sim.is_playing_back(), "still playing at step %d" % sim.step_count())
		if i == 5:
			_check(main._banner_label.visible and "RELECTURE" in main._banner_label.text
					and "contrôles sont ignorés" in main._banner_label.text,
					"the text says it is a playback: %s" % main._banner_label.text)
			# F5 : rien n'est écrit. F2 : ignoré.
			_key(KEY_F5)
			_check(not main._last_save["ok"] and "relecture" in main._last_save["message"],
					"F5 during a playback: %s" % main._last_save)
			_check(DirAccess.get_files_at(dir).size() == files_before, "nothing written")
			_key(KEY_F2)
			_check(sim.is_playing_back() and main._arena == 1 and main._frame == arena_frame,
					"F2 is ignored during a playback")
	_check(sim.step_count() == 239, "239 steps redone: %d" % sim.step_count())
	var same := redone.size() == 239
	for i in redone.size():
		if not redone[i].is_equal_approx(course[i]):
			same = false
			printerr("step ", i + 1, ": ", redone[i], " instead of ", course[i])
			break
	_check(same, "the stickman redoes the same course, step by step")
	# Le dernier pas : la relecture finit, une partie neuve repart dans la piste (arène d'avant).
	await _frame(main)
	_check(not sim.is_playing_back(), "the playback is over")
	_check(sim.step_count() == 0 and sim.recorded_steps() == 0, "a new game, a new recording")
	_check(main._arena == 1 and main._frame == track_frame, "back in the arena of before")
	_check(not main._banner_label.visible, "the playback text is gone")
	_check("terminée" in main._notice_label.text, "a message says it is over: %s" % main._notice_label.text)
	# La partie neuve répond aux contrôles (ici l'entrée imposée : course à droite).
	sim.test_set_input(1, 0, 0, 0)
	var x0 := sim.player_feet_px(0).x
	for i in 30:
		await _frame(main)
	_check(sim.step_count() == 30 and sim.player_feet_px(0).x > x0, "the new game answers the controls")
	_check(DirAccess.get_files_at(dir).size() == files_before, "the playback wrote nothing")

	# F6 pendant une relecture l'arrête : partie neuve.
	_key(KEY_F6)
	_check(sim.is_playing_back(), "second playback")
	for i in 30:
		await _frame(main)
	_check(sim.step_count() == 30, "30 steps into it")
	_key(KEY_F6)
	_check(not sim.is_playing_back() and sim.step_count() == 0 and sim.recorded_steps() == 0,
			"F6 stops the playback on a new game")
	_check(main._frame == track_frame, "the track again")

	# Fichier abîmé, le dernier de la liste : un message en clair, la partie continue.
	var bad := FileAccess.open(dir.path_join("replay-99991231-235959.sbr"), FileAccess.WRITE)
	bad.store_string("this is not a replay")
	bad.close()
	for i in 12:
		await _frame(main)
	_key(KEY_F6)
	_check(not main._last_playback["ok"] and "Relecture impossible" in main._last_playback["message"],
			"a damaged file is a message: %s" % main._last_playback)
	_check(not sim.is_playing_back() and sim.step_count() == 12, "the game was not lost")
	await _frame(main)
	_check(sim.step_count() == 13, "and it goes on")

	DirAccess.remove_absolute(dir.path_join("replay-99991231-235959.sbr"))
	await _after_the_other_left(main)

	_clean(dir)
	_check(not DirAccess.dir_exists_absolute(dir), "nothing left behind")
	# No sound left playing at exit (a stream still in use is reported as a lost resource).
	main.silence()
	for i in 40:
		await process_frame
	if _failed:
		quit(1)
	else:
		print("playback ok")
		quit(0)

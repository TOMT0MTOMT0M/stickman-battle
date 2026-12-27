extends SceneTree
## Tâche 8a (spec 002, critères 22 et 24) : F5 écrit la partie en cours, depuis son début, dans un
## fichier .sbr. La scène principale tourne sans affichage : des entrées imposées pendant quelques
## secondes, F5, puis le fichier doit exister, se relire en exactement le replay enregistré par le
## pont et passer la vérification de replay-check (sim.check_replay_file). Vérifie aussi :
## F2 repart d'un enregistrement vide ; une écriture refusée donne un message sans rien planter ;
## après une panique (provoquée : godot-smoke.sh filtre ses deux lignes d'erreur attendues, comme
## pour panic_test.gd) F5 n'écrit rien. Le fichier de test est effacé à la fin. Aucun calcul ni
## lecture de bits de replay ici : tout passe par le pont.

const STEP := 1.0 / 60.0

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("recording test failed: ", what)
		_failed = true


func _key(code: Key, down: bool) -> void:
	var ev := InputEventKey.new()
	ev.physical_keycode = code
	ev.keycode = code
	ev.pressed = down
	Input.parse_input_event(ev)
	Input.flush_buffered_events()


func _frame(main: Node, delta: float = STEP) -> void:
	main._process(delta)
	await process_frame


func _run() -> void:
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	main.set_process(false)
	var sim: SimDisplay = main._sim
	var dir := ProjectSettings.globalize_path(main.REPLAY_DIR)

	# Quelques secondes d'entrées : course à droite, un saut, un dash.
	_check(sim.recorded_steps() == 0, "nothing recorded before the first step")
	sim.test_set_input(1, 0, 0, 0)
	for i in 120:
		await _frame(main)
	sim.test_set_input(1, 0, 2, 0)
	await _frame(main)
	sim.test_set_input(1, 0, 1, 0)
	for i in 29:
		await _frame(main)
	sim.test_set_input(1, 0, 0, 2)
	await _frame(main)
	sim.test_set_input(1, 0, 0, 0)
	for i in 60:
		await _frame(main)
	var steps := sim.step_count()
	_check(steps == 211, "211 steps were played: %d" % steps)
	_check(sim.recorded_steps() == steps, "every step is recorded: %d" % sim.recorded_steps())

	# F5, lu comme touche physique.
	_key(KEY_F5, true)
	_key(KEY_F5, false)
	var saved: Dictionary = main._last_save
	_check(saved.get("ok", false), "F5 saved: %s" % saved.get("message", "no result"))
	var path: String = saved.get("path", "")
	_check(path.begins_with(dir) and path.ends_with(".sbr"), "the file is in user://replays: %s" % path)
	_check(FileAccess.file_exists(path), "the file exists")
	_check(path in saved.get("message", ""), "the message gives the path")
	# On screen: the folder with %APPDATA% and the file name, never the user's own folder.
	var shown: String = main._notice_label.text
	_check(main._notice_label.visible and "%APPDATA%\\" in shown and path.get_file() in shown
			and not OS.get_environment("APPDATA").replace("\\", "/") in shown.replace("\\", "/"),
			"the folder and the file are on screen: %s" % shown)
	_check(sim.file_matches_recording(path), "the file reads back as the recorded replay")
	var report := sim.check_replay_file(path)
	_check(report["identical"], "the file passes the replay check: %s" % report["text"])
	_check(sim.recorded_steps() == steps, "recording goes on after F5")

	# Une seconde de plus puis un second F5 : un autre fichier, le premier n'est pas touché.
	for i in 60:
		await _frame(main)
	_key(KEY_F5, true)
	_key(KEY_F5, false)
	var second: String = main._last_save.get("path", "")
	_check(second != "" and second != path, "a second file: %s" % second)
	_check(sim.check_replay_file(second)["identical"], "the second file passes the check")
	_check(sim.check_replay_file(path)["identical"], "the first file still passes the check")

	# F2 : l'enregistrement repart de zéro avec la nouvelle partie.
	_key(KEY_F2, true)
	_key(KEY_F2, false)
	_check(sim.recorded_steps() == 0, "a new game starts a new recording")
	_check(not sim.file_matches_recording(path), "the old file is not the new game's recording")
	for i in 30:
		await _frame(main)
	_check(sim.recorded_steps() == 30, "the new recording counts from 0: %d" % sim.recorded_steps())
	# F5 dans la nouvelle partie : le fichier est bien celui de la nouvelle arène, et il se
	# rejoue à l'identique (un en-tête resté sur l'ancienne arène divergerait).
	_key(KEY_F5, true)
	_key(KEY_F5, false)
	var third: String = main._last_save.get("path", "")
	_check(third != "" and third != second, "a file for the new game: %s" % third)
	_check(sim.file_matches_recording(third), "the file holds the new game's recording")
	var third_check: Dictionary = sim.check_replay_file(third)
	_check(third_check["identical"], "the new game's file passes the check: %s" % third_check)
	_check("piste de test" in third_check["text"], "the new game's file names the track: %s" % third_check)

	# Écriture refusée (le « dossier » est un fichier) : un message, le jeu continue.
	var blocker := dir.path_join("not_a_folder")
	var f := FileAccess.open(blocker, FileAccess.WRITE)
	f.store_string("x")
	f.close()
	var refused := sim.save_recording(blocker)
	_check(not refused["ok"] and refused["message"] != "" and refused["path"] == "",
			"a refused write gives a message: %s" % refused)
	await _frame(main)
	_check(sim.recorded_steps() == 31 and not main._crashed, "the game goes on after a refused write")

	# Après une panique de la simulation : rien n'est écrit, un message le dit.
	var before := DirAccess.get_files_at(dir).size()
	sim.debug_provoke_panic()
	await _frame(main)
	_check(main._crashed, "the simulation panicked")
	_key(KEY_F5, true)
	_key(KEY_F5, false)
	_check(not main._last_save["ok"] and main._last_save["message"] != "", "no write after a panic")
	_check(DirAccess.get_files_at(dir).size() == before, "no file after a panic")

	# Ménage : on ne laisse rien dans le dossier de l'utilisateur.
	for file in [path, second, third, blocker]:
		DirAccess.remove_absolute(file)
	DirAccess.remove_absolute(dir)

	# No sound left playing at exit (a stream still in use is reported as a lost resource).
	main.silence()
	for i in 40:
		await process_frame

	if _failed:
		quit(1)
	else:
		print("recording ok")
		quit(0)

extends SceneTree
## Tâche 10 (spec 003, critère 42) : F4 lance un Sabre local, F4 de nouveau revient au bac à
## sable. Au Sabre : l'arène vient du pont (cadre et solides lus, rien de recopié ici), les deux
## joueurs existent avec leurs vues, seul le joueur 1 reçoit l'entrée, F2 est refusé avec un
## message, F5 écrit un replay qui passe `replay-check` et F6 le rejoue. Dans le bac à sable,
## F2 marche comme avant. Les couleurs viennent du pont (cyan et bleu, ADR 0005). Aucun calcul
## ici : tout est lu dans SimDisplay. Tourne dans un dossier de replays à ce test.

const STEP := 1.0 / 60.0

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("sabre local test failed: ", what)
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


func _run() -> void:
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	main.set_process(false)
	var sim: SimDisplay = main._sim
	var dir := ProjectSettings.globalize_path("user://test-sabre-local-10")
	_clean(dir)
	main.replay_dir = dir

	# Départ : bac à sable (jeu 0), un joueur, pas de vue de Sabre.
	_check(sim.game_id() == 0 and sim.player_count() == 1, "starts in the sandbox")
	_check(sim.fighter_view(0).is_empty() and sim.match_view().is_empty(),
			"no sabre views in the sandbox")
	var sandbox_frame: Rect2 = main._frame

	# F4 : Sabre local. Cadre et solides relus, deux joueurs, couleurs de la palette.
	_key(KEY_F4)
	_check(sim.game_id() == 1 and sim.player_count() == 2, "F4 starts a local sabre")
	_check("Sabre" in main._notice_label.text, "a message says so: %s" % main._notice_label.text)
	_check(main._frame != sandbox_frame and main._frame.size.x > 0.0, "the sabre frame is read")
	_check(not main._solids.is_empty(), "the sabre solids are read")
	var zoom: float = SimDisplay.display_zoom()
	var visible: Vector2 = main._bands.zone_size() / zoom
	_check(main._frame.size.x <= visible.x and main._frame.size.y <= visible.y,
			"the whole arena fits on screen at the usual zoom")
	_check(SimDisplay.slot_color(0).is_equal_approx(Color("#22D3EE")), "player 1 is cyan")
	_check(SimDisplay.slot_color(1).is_equal_approx(Color("#3B82F6")), "player 2 is blue")
	var feet0: Vector2 = sim.player_feet_px(0)
	var feet1: Vector2 = sim.player_feet_px(1)
	_check(feet0.x < feet1.x and feet0.y == feet1.y, "two fighters, player 1 on the left")
	_check(main._frame.has_point(feet0) or main._frame.grow(1.0).has_point(feet0),
			"fighter 1 is in the frame")
	_check(not sim.player_skeleton(0).is_empty() and not sim.player_skeleton(1).is_empty(),
			"both skeletons are drawn")

	# Les vues du Sabre : début de manche.
	var f0 := sim.fighter_view(0)
	var f1 := sim.fighter_view(1)
	_check(f0["touches_left"] == 3 and f1["touches_left"] == 3, "3 touches each")
	_check(f0["dash_cooldown_max"] > 0 and f0["dash_cooldown_max"] == f1["dash_cooldown_max"],
			"dash_cooldown_max is read from the view")
	_check(sim.fighter_view(2).is_empty(), "no third fighter")
	var m := sim.match_view()
	_check(m["round"] == 1 and m["round_steps_left"] > 0, "round 1 at the start: %s" % m)
	_check(sim.player_recharge_fill(0) == 1.0, "the dash bar is full at the start")

	# Affichage (critère 43) : tout vient des vues, au début d'une manche neuve.
	var sk0 := sim.player_skeleton(0)
	var sk1 := sim.player_skeleton(1)
	_check(sk0.has("blade") and sk1.has("blade") and sk0["blade"].size() == 2,
			"each fighter holds a blade")
	_check(sk0["blade"][1].x > sk0["blade"][0].x and sk1["blade"][1].x < sk1["blade"][0].x,
			"the blades point where the fighters look")
	_check(sim.preview_skeleton(0, true, 0, -1, Vector2i.ZERO).get("blade") == null,
			"no blade outside the sabre views")
	var bar := sim.player_touch_bar(0)
	_check(bar["filled"].size() == 3 and bar["empty"].is_empty(), "3 full touch segments")
	_check(not sim.player_hit_flash(0) and not sim.player_hit_flash(1), "no flash before any touch")
	var hud := sim.sabre_hud()
	_check(hud["score_0"] == 0 and hud["score_1"] == 0 and hud["banner_slot"] == -1,
			"score 0-0: %s" % hud)
	_check(hud["clock"] == "0:45" and hud["round_text"] == "MANCHE 1", "round 1 clock: %s" % hud)
	_check(main._sabre_hud != null, "the HUD node exists")
	# Pas de rouge-orangé (danger) ni de jaune (objectif) dans les couleurs du Sabre : teinte hors
	# de 345 à 70 degrés, ou presque grise.
	for color: Color in [main.BLADE, main.HIT_FLASH, main.TOUCH_LOST, main._sabre_hud.TEXT,
			main._sabre_hud.DIM, SimDisplay.slot_color(0), SimDisplay.slot_color(1)]:
		var hue := color.h * 360.0
		_check(color.s < 0.15 or (hue > 70.0 and hue < 345.0),
				"color %s is not danger or objective" % color.to_html())

	# Le joueur 1 reçoit l'entrée, le joueur 2 rien.
	sim.test_set_input(1, 0, 0, 0)
	for i in 120:
		await _frame(main)
	_check(sim.step_count() == 120, "120 steps: %d" % sim.step_count())
	_check(sim.player_feet_px(0).x > feet0.x, "player 1 moved with the input")
	_check(sim.player_feet_px(1).x == feet1.x, "player 2 got the empty input")
	_check(sim.recorded_steps() == 120, "the sabre game is recorded")
	# The first round starts after the neutral phase (24 steps): one start sound, no end sound.
	_check(main._round_start_sounds_played == 1, "one start sound: %d" % main._round_start_sounds_played)
	_check(main._round_end_sounds_played == 0 and main._elimination_sounds_played == 0,
			"no end of round, no elimination yet")
	_check(main._round_start_player.stream.resource_path == main.ROUND_START_SOUND,
			"the start sound is the generated file")
	sim.test_clear_input()

	# F2 refusé au Sabre, avec un message ; la partie n'est pas touchée.
	var step_before := sim.step_count()
	_key(KEY_F2)
	_check(sim.game_id() == 1 and sim.step_count() == step_before, "F2 does not touch the sabre")
	_check("F2" in main._notice_label.text and main._notice_label.visible,
			"F2 is refused with a message: %s" % main._notice_label.text)

	# F5 : un replay du jeu 1 qui se rejoue à l'identique.
	_key(KEY_F5)
	var saved: Dictionary = main._last_save
	_check(saved.get("ok", false), "F5 saved: %s" % saved.get("message", "no result"))
	var path: String = saved.get("path", "")
	_check(sim.file_matches_recording(path), "the file holds the recording")
	var report := sim.check_replay_file(path)
	_check(report["identical"], "the sabre replay passes the check: %s" % report["text"])

	# F6 : la relecture montre le Sabre, F4 y est ignoré, la fin remet un Sabre neuf.
	_key(KEY_F6)
	_check(sim.is_playing_back() and sim.game_id() == 1 and sim.player_count() == 2,
			"F6 plays the sabre back")
	_key(KEY_F4)
	_check(sim.is_playing_back() and "F4" in main._notice_label.text, "F4 is ignored in a playback")
	var guard := 0
	while sim.is_playing_back() and guard < 300:
		await _frame(main)
		guard += 1
	_check(not sim.is_playing_back(), "the playback is over")
	_check(sim.game_id() == 1 and sim.step_count() < 3, "a fresh sabre starts after it")

	# F4 : retour au bac à sable, dans l'arène d'avant ; F2 y marche comme avant.
	_key(KEY_F4)
	_check(sim.game_id() == 0 and sim.player_count() == 1, "F4 goes back to the sandbox")
	_check(main._frame == sandbox_frame and main._arena == 0, "the sandbox arena is back")
	_key(KEY_F2)
	_check(main._arena == 1 and sim.game_id() == 0, "F2 still switches the sandbox arena")
	_key(KEY_F4)
	_key(KEY_F4)
	_check(main._arena == 1 and sim.game_id() == 0, "F4 there and back keeps the track")

	# Same as game_loop_test.gd: no sound left playing at exit.
	main.silence()
	for i in 40:
		await _frame(main)
	_clean(dir)
	if _failed:
		quit(1)
	else:
		print("sabre local ok")
		quit(0)

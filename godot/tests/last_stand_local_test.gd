extends SceneTree
## Tâche 17 (spec 006) : F8 lance un Last Stand local, à 8 joueurs par défaut, et F8 de nouveau
## revient au bac à sable. Au Last Stand : cadre fixe de 1 676 x 943 px au zoom 110/96, plateforme
## et bande annoncée lues dans la vue à chaque image, huit couleurs de l'ADR 0005, un joueur
## éliminé n'est plus dessiné, temps puis « MORT SUBITE » au HUD, F2 refusé, F5 écrit un replay
## qui passe `replay-check` et F6 le rejoue. Sons provisoires : éliminations, rétrécissements, mort
## subite et coup ; aucun son propre au Sabre. Aucun calcul ici : tout est
## lu dans SimDisplay. Tourne dans un dossier de replays à ce test.

const STEP := 1.0 / 60.0
const PALETTE := ["#22D3EE", "#3B82F6", "#8B5CF6", "#EC4899", "#22C55E", "#0EA5A4", "#F98BC2",
		"#C4B5FD"]

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("last stand local test failed: ", what)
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


## Avance jusqu'au pas `step` (jusqu'à 5 pas par image).
func _until(main: Node, sim: SimDisplay, step: int) -> void:
	var guard := 0
	while sim.step_count() < step and guard < 2000:
		await _frame(main, STEP * 5.0)
		guard += 1


## Cadre et zoom de la scène : ceux du Last Stand (`last_stand`) ou ceux des autres jeux.
func _geometry(main: Node, last_stand: bool, what: String) -> void:
	var want_zoom := 110.0 / 96.0 if last_stand else SimDisplay.display_zoom()
	_check(last_stand == (main._frame == Rect2(0, 0, 1676, 943)), "%s: the frame (%s)" % [what, main._frame])
	_check(is_equal_approx(main._zoom, want_zoom) and is_equal_approx(main._camera.zoom.x, want_zoom),
			"%s: the zoom (%s)" % [what, main._zoom])


## Du Toit suspendu à l'arène plate et retour, puis un replay du Toit relu depuis l'arène plate :
## l'image est chaque fois celle de l'arène montrée.
func _change_arenas(main: Node, sim: SimDisplay, dir: String) -> void:
	if sim.game_id() == 2:
		sim.toggle_last_stand(8)
	for arena: String in ["hanging_roof", "flat", "hanging_roof"]:
		_start_arena(main, sim, arena)
		_arena_geometry(main, arena == "hanging_roof", "on " + arena)
	for i in 60:
		await _frame(main)
	_clean(dir)
	main._save_recording()
	_start_arena(main, sim, "flat")
	await _frame(main)
	_arena_geometry(main, false, "before the roof replay")
	main._toggle_playback()
	_check(sim.is_playing_back() and sim.arena_number() == 1, "the roof replay runs: %s" % main._last_playback)
	_arena_geometry(main, true, "in the roof replay, before its first frame")
	await _frame(main)
	_arena_geometry(main, true, "in the roof replay")
	await _finish_playback(main, sim, "roof")
	_arena_geometry(main, false, "back on the flat arena")


func _start_arena(main: Node, sim: SimDisplay, arena: String) -> void:
	var result := sim.start_arena(arena, 8, false) if arena != "flat" else sim.toggle_last_stand(8)
	if arena == "flat" and sim.game_id() != 2:
		result = sim.toggle_last_stand(8)
	main._after_new_game()
	_check(result["ok"] and sim.game_id() == 2 and sim.arena_number() == (0 if arena == "flat" else 1),
			"%s starts: %s" % [arena, result])


func _arena_geometry(main: Node, roof: bool, what: String) -> void:
	var frame := Rect2(-122, -82, 1920, 1080) if roof else Rect2(0, 0, 1676, 943)
	var zoom := 1.0 if roof else 110.0 / 96.0
	_check(main._frame == frame, "%s: the frame (%s)" % [what, main._frame])
	_check(is_equal_approx(main._zoom, zoom) and is_equal_approx(main._camera.zoom.x, zoom),
			"%s: the zoom (%s)" % [what, main._zoom])
	_check(main._camera.position.is_equal_approx(frame.get_center()),
			"%s: the camera (%s)" % [what, main._camera.position])


## Joue la relecture en cours jusqu'à sa fin.
func _finish_playback(main: Node, sim: SimDisplay, what: String) -> void:
	var guard := 0
	while sim.is_playing_back() and guard < 400:
		await _frame(main, STEP * 5.0)
		guard += 1
	_check(not sim.is_playing_back(), "%s: the playback is over" % what)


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
	var dir := ProjectSettings.globalize_path("user://test-last-stand-local-17")
	_clean(dir)
	main.replay_dir = dir

	_check(sim.game_id() == 0 and sim.last_stand_hud().is_empty()
			and sim.last_stand_platform().is_empty(), "the sandbox has no last stand views")
	_check(sim.player_drawn(0) and sim.game_zoom() == SimDisplay.display_zoom(),
			"the sandbox keeps its zoom")
	var sandbox_frame: Rect2 = main._frame

	# F8 : Last Stand local à 8 joueurs.
	_key(KEY_F8)
	_check(sim.game_id() == 2 and sim.player_count() == 8, "F8 starts a local last stand of 8")
	_check("Last Stand" in main._notice_label.text, "a message says so: %s" % main._notice_label.text)
	_check(main._frame == Rect2(0, 0, 1676, 943), "the frame is 1676 x 943: %s" % main._frame)
	_check(is_equal_approx(main._zoom, 110.0 / 96.0) and is_equal_approx(main._camera.zoom.x, main._zoom),
			"the zoom is 110/96")
	var visible: Vector2 = main._bands.zone_size() / main._zoom
	_check(visible.x >= main._frame.size.x - 1.0 and visible.y >= main._frame.size.y - 1.0,
			"the whole frame fits on screen: %s" % visible)
	_check(main._camera.position.is_equal_approx(main._frame.get_center()),
			"the camera stays on the middle of the frame: %s" % main._camera.position)
	_check(main._solids.is_empty(), "no solid in the arena: the platform is in the view")

	# Huit couleurs de l'ADR 0005, des squelettes sans lame ni pose de Sabre.
	for slot in 8:
		_check(SimDisplay.slot_color(slot).is_equal_approx(Color(PALETTE[slot])),
				"slot %d has its palette colour" % slot)
		var sk := sim.player_skeleton(slot)
		_check(not sk.is_empty() and not sk.has("blade"), "slot %d: a skeleton, no blade" % slot)
		_check(sim.player_drawn(slot), "slot %d is drawn" % slot)
		_check(sim.player_touch_bar(slot).is_empty(), "slot %d: no touch bar" % slot)
	_check(sim.fighter_view(0).is_empty() and sim.match_view().is_empty()
			and sim.sabre_hud().is_empty(), "no sabre view")
	# Pas de rouge-orangé (danger) ni de jaune (objectif) dans les couleurs de ce jeu, sauf la
	# bande annoncée (rouge-orangé à 30 %).
	for color: Color in [main._last_stand_hud.TEXT, main._last_stand_hud.DIM, main.SOLID,
			main.BACKGROUND] + PALETTE.map(func(h): return Color(h)):
		var hue := color.h * 360.0
		_check(color.s < 0.15 or (hue > 70.0 and hue < 345.0),
				"color %s is not danger or objective" % color.to_html())

	# Au départ : plateforme entière, aucune bande, 1:10, 8 joueurs en jeu.
	var start_platform := sim.last_stand_platform()
	var rect: Rect2 = start_platform["platform"]
	_check(rect.size == Vector2(1400, 16) and rect.position == Vector2(138, 560),
			"the platform at the start: %s" % rect)
	_check(start_platform["bands"].is_empty(), "no band at the start")
	var hud := sim.last_stand_hud()
	_check(hud["clock"] == "1:10" and hud["in_play"] == "8 joueurs en jeu"
			and hud["banner"] == "" and hud["ranking"].is_empty(), "hud at the start: %s" % hud)
	_check(main._last_stand_hud != null, "the HUD node exists")
	var feet_x := []
	for slot in 8:
		feet_x.append(sim.player_feet_px(slot).x)
	var distinct := {}
	for x in feet_x:
		distinct[x] = true
	_check(distinct.size() == 8, "eight players, eight places: %s" % [feet_x])

	# F2 est refusé, la partie n'est pas touchée.
	_key(KEY_F2)
	_check(sim.game_id() == 2 and "Last Stand" in main._notice_label.text, "F2 is refused")

	# Le joueur 1 reçoit l'entrée, les autres rien.
	var before := sim.player_feet_px(1)
	sim.test_set_input(1, 0, 0, 0)
	for i in 30:
		await _frame(main)
	sim.test_clear_input()
	_check(sim.player_feet_px(0).x != feet_x[0] and sim.player_feet_px(1) == before,
			"only player 1 got the input")

	# Annonce du premier palier : la bande est lue dans la vue, la plateforme encore entière.
	await _until(main, sim, 560)
	var announced := sim.last_stand_platform()
	_check(announced["platform"] == rect and announced["bands"].size() == 2,
			"announced: %s" % [announced])
	var band_color: Color = announced["band_color"]
	_check(is_equal_approx(band_color.a, 0.3)
			and Color(band_color, 1.0).is_equal_approx(Color8(0xFF, 0x5A, 0x1F)),
			"the band is the danger tint at 30 percent: %s" % band_color)
	_check(sim.last_stand_hud()["clock"] == "1:01", "the clock runs: %s" % sim.last_stand_hud())
	# Après le palier : plus étroite, sans bande, relue dans la vue (pas dans l'arène).
	await _until(main, sim, 610)
	var shrunk := sim.last_stand_platform()
	var small: Rect2 = shrunk["platform"]
	_check(small.size.x < rect.size.x and small.position.x > rect.position.x
			and small.end.x < rect.end.x, "the platform shrank: %s" % small)
	_check(shrunk["bands"].is_empty(), "no band right after the change")

	# F5 : un replay du jeu 2 qui se rejoue à l'identique.
	_key(KEY_F5)
	var saved: Dictionary = main._last_save
	_check(saved.get("ok", false), "F5 saved: %s" % saved.get("message", "no result"))
	var path: String = saved.get("path", "")
	_check(sim.file_matches_recording(path), "the file holds the recording")
	var report := sim.check_replay_file(path)
	_check(report["identical"], "the last stand replay passes the check: %s" % report["text"])

	# F6 : la relecture montre le Last Stand à 8, F8 y est ignoré, la fin remet un jeu neuf.
	_key(KEY_F6)
	_check(sim.is_playing_back() and sim.game_id() == 2 and sim.player_count() == 8,
			"F6 plays the last stand back: %s" % main._notice_label.text)
	_check(main._frame == Rect2(0, 0, 1676, 943) and is_equal_approx(main._zoom, 110.0 / 96.0),
			"the playback keeps the frame and the zoom")
	_key(KEY_F8)
	_check(sim.is_playing_back() and "F8" in main._notice_label.text, "F8 is ignored in a playback")
	var guard := 0
	while sim.is_playing_back() and guard < 400:
		await _frame(main, STEP * 5.0)
		guard += 1
	_check(not sim.is_playing_back(), "the playback is over")
	_check(sim.game_id() == 2 and sim.player_count() == 8 and sim.step_count() < 6,
			"a fresh last stand starts after it")

	# Mort subite : à 70 s avec plusieurs survivants (les joueurs immobiles tombent aux rétrécisse-
	# ments : il n'en reste que deux au centre), le HUD l'annonce à la place du temps.
	await _until(main, sim, 4190)
	hud = sim.last_stand_hud()
	_check(hud["clock"] == "0:01" and not hud["sudden_death"], "before 70 s: %s" % hud)
	while sim.step_count() < 4200:
		await _frame(main)
	hud = sim.last_stand_hud()
	_check(hud["clock"] == "MORT SUBITE" and hud["sudden_death"], "sudden death: %s" % hud)
	_check(hud["in_play"] == "2 joueurs en jeu", "two survivors: %s" % hud)

	# Personne n'a frappé : ni coup, ni touche, ni parade, ni son propre au Sabre.
	for key in [&"touche", &"parade", &"refus", &"fin_de_manche"]:
		_check(not main.launches.has(key), "no %s sound: %s" % [key, main.launches])
	for key in [&"coup", &"parade_ratee", &"etourdi", &"choc", &"victoire", &"voice:ko",
			&"voice:prets", &"voice:partez", &"voice:victoire"]:
		_check(main._sounds.played[key] == 0, "no %s sound: %s" % [key, main._sounds.played])
	_check(main._hit_sounds_played == 0 and main._round_start_sounds_played == 0,
			"no sabre sound counter moved")
	# Sons provisoires de la manche. Annonces : une avant F5, une dans la relecture, cinq dans la
	# manche neuve jusqu'à 70 s. Six joueurs immobiles sont tombés (un son par image).
	_check(main._sounds.played[&"retrecissement"] == 7,
			"one sound per announced shrink: %d" % main._sounds.played[&"retrecissement"])
	_check(main._sounds.played[&"voice:mort_subite"] == 1, "the sudden death is announced once")
	_check(main._elimination_sounds_played >= 1 and main._elimination_sounds_played <= 6
			and main.launches.get(&"elimination", 0) == main._elimination_sounds_played,
			"the eliminations are heard: %d" % main._elimination_sounds_played)

	# Un coup de J1 : un son, au moment où il touche, et pas un de plus pendant la récupération.
	_key(KEY_F8)
	_key(KEY_F8)
	_check(sim.game_id() == 2, "a new last stand")
	sim.test_set_input(0, 0, 0, 0)
	sim.test_set_action(2)
	for i in 40:
		await _frame(main)
		sim.test_set_action(0)
	sim.test_clear_input()
	_check(main._sounds.played[&"coup"] == 1, "one strike, one sound: %d" % main._sounds.played[&"coup"])

	# Un joueur éliminé n'est plus dessiné : le joueur 1 marche hors de la plateforme.
	_key(KEY_F8)
	_check(sim.game_id() == 0, "F8 goes back to the sandbox")
	_check(main._frame == sandbox_frame and main._arena == 0
			and is_equal_approx(main._zoom, SimDisplay.display_zoom()),
			"the sandbox frame and zoom are back")
	_key(KEY_F8)
	sim.test_set_input(1, 0, 0, 0)
	var fallen := false
	for i in 120:
		await _frame(main, STEP * 5.0)
		if not sim.player_drawn(0):
			fallen = true
			break
	sim.test_clear_input()
	_check(fallen, "player 1 walked off and is no longer drawn")
	# Un éliminé ne fait plus bouger aucun compteur de sons communs.
	for i in 3:
		await _frame(main)
	var sounds_before := [main.launches.duplicate(), main._jump_sounds_played,
			main._landing_sounds_played, main._dash_sounds_played, main._hit_sounds_played,
			main._parry_sounds_played, main._refusal_sounds_played]
	for i in 60:
		await _frame(main)
	var sounds_after := [main.launches.duplicate(), main._jump_sounds_played,
			main._landing_sounds_played, main._dash_sounds_played, main._hit_sounds_played,
			main._parry_sounds_played, main._refusal_sounds_played]
	_check(sounds_before == sounds_after, "no common sound after the elimination: %s" % [sounds_after])
	if fallen:
		_check(sim.player_drawn(1) and sim.last_stand_hud()["in_play"] == "7 joueurs en jeu",
				"the others stay: %s" % sim.last_stand_hud())
		_check(sim.player_count() == 8, "the player count does not change")

	# Retours de cadre et de zoom. F4 depuis le Last Stand : un Sabre, puis le bac à sable.
	_check(sim.game_id() == 2, "still in the last stand")
	_key(KEY_F4)
	_check(sim.game_id() == 1, "F4 from the last stand starts a sabre")
	await _frame(main)
	_geometry(main, false, "F4 sabre")
	_check(main._frame != sandbox_frame, "the sabre has its own frame")
	_key(KEY_F4)
	_check(sim.game_id() == 0, "F4 goes back to the sandbox")
	await _frame(main)
	_geometry(main, false, "F4 sandbox")
	_check(main._frame == sandbox_frame, "the same sandbox frame")
	# F5 d'un bac à sable, F8 : Last Stand, F6 rejoue le bac à sable depuis le Last Stand.
	for i in 20:
		await _frame(main)
	_key(KEY_F5)
	_key(KEY_F8)
	await _frame(main)
	_geometry(main, true, "F8 last stand")
	_key(KEY_F6)
	_check(sim.is_playing_back() and sim.game_id() == 0, "F6 plays the sandbox back from the last stand")
	await _frame(main)
	_geometry(main, false, "sandbox playback")
	await _finish_playback(main, sim, "sandbox playback")
	await _frame(main)
	_check(sim.game_id() == 2, "the end gives a fresh last stand (the last game started)")
	_geometry(main, true, "after the sandbox playback")
	# Et l'inverse : un replay de Last Stand, F8 vers le bac à sable, F6 le rejoue.
	for i in 20:
		await _frame(main)
	_key(KEY_F5)
	_key(KEY_F8)
	_check(sim.game_id() == 0, "F8 goes back to the sandbox")
	await _frame(main)
	_geometry(main, false, "sandbox before the last stand playback")
	_key(KEY_F6)
	_check(sim.is_playing_back() and sim.game_id() == 2, "F6 plays the last stand back from the sandbox")
	await _frame(main)
	_geometry(main, true, "last stand playback")
	await _finish_playback(main, sim, "last stand playback")
	await _frame(main)
	_check(sim.game_id() == 0, "the end gives a fresh sandbox")
	_geometry(main, false, "after the last stand playback")

	# Un autre nombre de joueurs, sans recompiler : 2, 3 et 5 ; hors de 2 à 8, refusé. La boucle
	# de main.gd tourne quelques images à chaque nombre, sons et animations compris.
	for players in [2, 3, 5]:
		if sim.game_id() != 0:
			sim.toggle_last_stand(players)
		var result := sim.toggle_last_stand(players)
		main._after_new_game()
		_check(result["ok"] and sim.player_count() == players and sim.game_id() == 2,
				"%d players: %s" % [players, result])
		sim.test_set_input(1, 0, 1, 0)
		for i in 40:
			await _frame(main)
		sim.test_clear_input()
		for i in 20:
			await _frame(main)
		_check(not main._crashed and sim.failure_message().is_empty(),
				"%d players: the loop of main.gd runs: %s" % [players, sim.failure_message()])
		_check(sim.step_count() >= 60,
				"%d players: steps and poses" % players)
		_geometry(main, true, "%d players" % players)
		for slot in players:
			_check(not sim.player_skeleton(slot).is_empty(), "%d players: skeleton %d" % [players, slot])
	# Flash blanc de la touche : J1 rejoint le joueur 2 et le frappe. Un seul pas, lui seul.
	if sim.game_id() != 0:
		sim.toggle_last_stand(2)
	sim.toggle_last_stand(2)
	main._after_new_game()
	sim.test_set_input(0, 0, 0, 0)
	await _frame(main)
	var way := 1 if sim.player_feet_px(1).x > sim.player_feet_px(0).x else -1
	sim.test_set_input(way, 0, 0, 0)
	for i in 600:
		if absf(sim.player_feet_px(1).x - sim.player_feet_px(0).x) <= 62.0:
			break
		await _frame(main)
	sim.test_set_input(0, 0, 0, 0)
	for i in 30:
		await _frame(main)
	_check(not sim.player_hit_flash(0) and not sim.player_hit_flash(1), "no flash before the hit")
	sim.test_set_action(2)
	var flashes := [{}, {}]
	for i in 30:
		await _frame(main)
		sim.test_set_action(0)
		for slot in 2:
			if sim.player_hit_flash(slot):
				flashes[slot][sim.step_count()] = true
	sim.test_clear_input()
	_check(flashes[0].is_empty() and flashes[1].size() == 1,
			"the hit player flashes for one step: %s" % [flashes])
	sim.toggle_last_stand(5)
	_check(sim.game_id() == 0, "back to the sandbox")
	var refused := sim.toggle_last_stand(9)
	_check(sim.game_id() == 0 and not refused["ok"] and not sim.toggle_last_stand(-3)["ok"],
			"refused: %s" % refused)
	var one := sim.toggle_last_stand(1)
	_check(not one["ok"] and sim.game_id() == 0, "1 player is refused: %s" % one)

	await _change_arenas(main, sim, dir)

	main.silence()
	for i in 40:
		await _frame(main)
	_clean(dir)
	if _failed:
		quit(1)
	else:
		print("last stand local ok")
		quit(0)

extends SceneTree
## Haut de l'écran (spec 016), en 16:9, 16:10 et 21:9.
##
## 1. Last Stand : le temps et « 8 joueurs en jeu » sur les lignes du score et de la manche du Sabre.
## 2. Un vrai double saut depuis le milieu du Toit suspendu : le joueur passe derrière ces textes,
##    qui s'effacent, puis reviennent.
## 3. Relecture (F6) au Sabre et au Last Stand, sur leurs deux arènes : son texte ne touche ni le
##    score, ni le temps, ni la vitesse, ni le cadre du Sabre.
## Lancer : godot --headless --path godot --script res://tests/top_texts_test.gd

const Launch := preload("res://launch.gd")
const LastStandHud := preload("res://last_stand_hud.gd")
const SabreHud := preload("res://sabre_hud.gd")
const RoofJump := preload("res://tests/roof_jump.gd")

const STEP := 1.0 / 60.0
const SIZES := [Vector2i(1920, 1080), Vector2i(1920, 1200), Vector2i(2560, 1080)]
const ARENAS := ["flat_sabre", "ledges", "flat_last_stand", "hanging_roof"]

var failures := 0
var sections_done := 0
var font: Font


func _init() -> void:
	_run()


func _run() -> void:
	await process_frame
	font = ThemeDB.fallback_font
	_same_lines()
	await _jump_over_the_texts()
	for arena: String in ARENAS:
		await _playback(arena)
	_check(sections_done == 6, "every part of the test ran to its end (%d of 6)" % sections_done)
	if failures == 0:
		print("top texts ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


func _open(arena: String) -> Node:
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	main.set_process(false)
	main.silence()
	var sim: SimDisplay = main._sim
	var result: Dictionary
	match arena:
		"flat_sabre":
			result = Launch.sabre_local(sim)
		"flat_last_stand":
			result = Launch.last_stand_local(sim, 8)
		_:
			result = Launch.arena_local(sim, arena, false)
	main._after_new_game()
	_check(result["ok"], "%s opens: %s" % [arena, result])
	return main


# --- 1 ---

func _same_lines() -> void:
	_check(LastStandHud.CLOCK_BASELINE == 56.0 and SabreHud.SCORE_BASELINE == 56.0,
			"the clock is on the line of the score (%s)" % LastStandHud.CLOCK_BASELINE)
	_check(LastStandHud.IN_PLAY_BASELINE == 90.0 and SabreHud.ROUND_BASELINE == 90.0,
			"the players left are on the line of the round (%s)" % LastStandHud.IN_PLAY_BASELINE)
	var place: Rect2 = LastStandHud.top_place(font, {"clock": "1:10", "in_play": "8 joueurs en jeu"}, 960.0)
	_check(place.position.y >= 12.0 and place.end.y <= 100.0 and place.size.x > 200.0,
			"both texts are whole at the top: %s" % place)
	sections_done += 1


# --- 2 ---

func _jump_over_the_texts() -> void:
	root.size = SIZES[0]
	var main: Node = await _open("hanging_roof")
	var sim: SimDisplay = main._sim
	var hud: Node2D = main._last_stand_hud
	main._process(STEP)
	await process_frame
	_check(hud.top_alpha == 1.0, "plain texts at the start: %s" % hud.top_alpha)
	var jump := RoofJump.new()
	var behind := 0
	var lowest := 1.0
	var highest := INF
	for i in 900:
		if jump.over:
			break
		jump.play(sim)
		main._process(STEP)
		await process_frame
		var place: Rect2 = LastStandHud.top_place(font, sim.last_stand_hud(), 960.0)
		var shown: Rect2 = main.get_global_transform_with_canvas() * sim.player_box_px(0)
		if jump.jumping:
			highest = minf(highest, shown.position.y)
		if shown.intersects(place):
			behind += 1
			_check(is_equal_approx(hud.top_alpha, LastStandHud.PASSING_ALPHA),
					"step %d: the texts fade over the player (%s)" % [sim.step_count(), hud.top_alpha])
		lowest = minf(lowest, hud.top_alpha)
	_check(jump.over and behind > 5, "the jump passes behind the texts: %d steps, over %s" % [behind, jump.over])
	_check(highest < 0.0, "the head leaves the screen: %s" % highest)
	_check(lowest == LastStandHud.PASSING_ALPHA and lowest <= 0.4, "the texts are faint: %s" % lowest)
	sim.test_set_input(0, 0, 0, 0)
	for i in 90:
		main._process(STEP)
		await process_frame
	_check(hud.top_alpha == 1.0, "plain again once back on the roof: %s" % hud.top_alpha)
	main.queue_free()
	await process_frame
	sections_done += 1


# --- 3 ---

func _line(text: String, size: int, cx: float, baseline: float) -> Rect2:
	var width := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, size).x
	return Rect2(cx - width / 2.0, baseline - font.get_ascent(size), width, font.get_height(size))


func _playback(arena: String) -> void:
	root.size = SIZES[0]
	var main: Node = await _open(arena)
	var sim: SimDisplay = main._sim
	main.replay_dir = ProjectSettings.globalize_path("user://test-top-texts")
	_clean(main.replay_dir)
	for i in 120:
		main._process(STEP)
	main._save_recording()
	main._toggle_playback()
	_check(sim.is_playing_back(), "%s: the playback runs: %s" % [arena, main._last_playback])
	var label: Label = main._banner_label
	for size: Vector2i in SIZES:
		root.size = size
		await process_frame
		main._process(STEP)
		await process_frame
		var what := "%s, %s" % [arena, size]
		var view := root.get_visible_rect()
		var cx := view.size.x / 2.0
		var place := label.get_global_rect()
		_check(label.visible and "RELECTURE" in label.text, "%s: the text is there" % what)
		_check(label.get_line_count() <= 2 and label.get_visible_line_count() == label.get_line_count(),
				"%s: two lines at most: %d" % [what, label.get_line_count()])
		_check(view.encloses(place), "%s: in the window: %s" % [what, place])
		_check(not place.intersects(main._speed_label.get_global_rect()), "%s: on the speed: %s" % [what, place])
		var others: Array[Rect2] = []
		if sim.game_id() == 1:
			others = [_line("5 - 5", SabreHud.SCORE_SIZE, cx, SabreHud.SCORE_BASELINE),
					_line("MANCHE 5   0:45", SabreHud.ROUND_SIZE, cx, SabreHud.ROUND_BASELINE)]
			var frame: Rect2 = main.get_global_transform_with_canvas() * main._frame
			_check(place.end.y < frame.position.y, "%s: above the frame (%s, %s)" % [what, place, frame])
		else:
			others = [_line("MORT SUBITE", LastStandHud.CLOCK_SIZE, cx, LastStandHud.CLOCK_BASELINE),
					_line("8 joueurs en jeu", LastStandHud.IN_PLAY_SIZE, cx, LastStandHud.IN_PLAY_BASELINE)]
		for other in others:
			_check(not place.intersects(other), "%s: on a text of the game (%s, %s)" % [what, place, other])
	_clean(main.replay_dir)
	main.queue_free()
	await process_frame
	sections_done += 1


func _clean(dir: String) -> void:
	if not DirAccess.dir_exists_absolute(dir):
		return
	for file in DirAccess.get_files_at(dir):
		DirAccess.remove_absolute(dir.path_join(file))
	DirAccess.remove_absolute(dir)

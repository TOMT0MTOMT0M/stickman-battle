extends SceneTree
## Haut de l'écran (spec 016), en 16:9, 16:10 et 21:9.
##
## 1. Last Stand : le temps et « 8 joueurs en jeu » sur les lignes du score et de la manche du Sabre.
## 2. Un vrai double saut depuis le milieu du Toit suspendu : le sommet, tête comprise, est à l'écran.
##    Ces textes sont dessinés derrière les joueurs, à la même place dans toutes les fenêtres.
## 3. Relecture (F6) au Sabre et au Last Stand, sur leurs deux arènes : son texte ne touche ni le
##    score, ni le temps, ni la vitesse, ni le cadre du Sabre, même arrêtée sur un écart.
## Lancer : godot --headless --path godot --script res://tests/top_texts_test.gd

const Launch := preload("res://launch.gd")
const LastStandHud := preload("res://last_stand_hud.gd")
const SabreHud := preload("res://sabre_hud.gd")
const Bands := preload("res://bands.gd")
const RoofJump := preload("res://tests/roof_jump.gd")

const STEP := 1.0 / 60.0
const SIZES := [Vector2i(1920, 1080), Vector2i(1920, 1200), Vector2i(2560, 1080)]
## Le plus long texte d'une relecture arrêtée (replaying.rs, `banner`).
const STOPPED := "RELECTURE ARRÊTÉE au pas 21600 : écart au point de contrôle 360. F6 : nouvelle partie."
const ARENAS := ["flat_sabre", "ledges", "flat_last_stand", "hanging_roof"]



## La vraie scène, qui note les textes dessinés dans le monde : leur place à l'écran, et s'ils
## passent avant le premier joueur (`_drawn_pose`, vidé par le test avant l'image).
class SpyMain:
	extends "res://main.gd"
	var texts := {}
	var before_players := true

	@warning_ignore("native_method_override")
	func draw_set_transform_matrix(xform: Transform2D) -> void:
		if not xform.is_equal_approx(Transform2D.IDENTITY):
			before_players = _drawn_pose.is_empty()
			texts["place"] = get_global_transform_with_canvas() * xform
		super(xform)

	@warning_ignore("native_method_override")
	func draw_string(font_used: Font, at: Vector2, text: String, alignment := HORIZONTAL_ALIGNMENT_LEFT,
			width := -1.0, size := 16, color := Color.WHITE, justification := 3, direction := 0,
			orientation := 0, oversampling := 0.0) -> void:
		texts[text] = at
		super(font_used, at, text, alignment, width, size, color, justification, direction,
				orientation, oversampling)


var failures := 0
var sections_done := 0
var font: Font


func _init() -> void:
	_run()


func _run() -> void:
	await process_frame
	font = ThemeDB.fallback_font
	_same_lines()
	await _whole_jump()
	await _behind_the_players()
	for arena: String in ARENAS:
		await _playback(arena)
	_check(sections_done == 7, "every part of the test ran to its end (%d of 7)" % sections_done)
	if failures == 0:
		print("top texts ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


func _open(arena: String, script: Script = null) -> Node:
	var main: Node = load("res://main.tscn").instantiate()
	if script != null:
		# Les nœuds des valeurs initiales n'ont pas encore de parent : changer de script les perdrait.
		for property in main.get_script().get_script_property_list():
			var value: Variant = main.get(property["name"])
			if value is Node and value.get_parent() == null:
				value.free()
		main.set_script(script)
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
	sections_done += 1


# --- 2 ---

func _whole_jump() -> void:
	for size: Vector2i in SIZES:
		root.size = size
		var main: Node = await _open("hanging_roof")
		var sim: SimDisplay = main._sim
		var jump := RoofJump.new()
		var highest := INF
		for i in 900:
			if jump.over:
				break
			jump.play(sim)
			main._process(STEP)
			await process_frame
			if not jump.jumping:
				continue
			var to_screen: Transform2D = main.get_global_transform_with_canvas()
			var skeleton := sim.player_skeleton(0)
			var head: Vector2 = skeleton["head"]
			highest = minf(highest, minf((to_screen * sim.player_box_px(0)).position.y,
					(to_screen * (head - Vector2(0.0, skeleton["head_radius"]))).y))
		# Ce qui dépasse de la zone de base est couvert par les bandes (bands.gd).
		var top: float = (root.get_visible_rect().size.y - Bands.zone_size().y) / 2.0
		_check(jump.over, "%s: the jump is played to its top" % size)
		_check(highest >= top + 2.0 and highest < top + 40.0,
				"%s: the head at the top of the jump, %s, is in the screen, from %s" % [size, highest, top])
		sim.test_clear_input()
		main.queue_free()
		await process_frame
	sections_done += 1


func _behind_the_players() -> void:
	for size: Vector2i in SIZES:
		root.size = size
		var main: Node = await _open("hanging_roof", SpyMain)
		main._drawn_pose.clear()
		main.texts.clear()
		main._process(STEP)
		await process_frame
		var cx := root.get_visible_rect().size.x / 2.0
		_check(main.before_players and main._drawn_pose.size() == 8, "%s: the texts come before the players" % size)
		_check(main.texts.get("place", Transform2D()).is_equal_approx(Transform2D.IDENTITY),
				"%s: the texts are drawn in screen px: %s" % [size, main.texts.get("place")])
		_check(main.texts.get("8 joueurs en jeu") == Vector2(cx - 200.0, 90.0),
				"%s: the place of the count: %s" % [size, main.texts])
		# Dans la bande du haut (16:10), et là seulement, la suite du texte est sur l'interface.
		var band: Control = main._last_stand_hud._in_band
		var margin := (root.get_visible_rect().size.y - Bands.zone_size().y) / 2.0
		_check(band.visible == (margin > 0.0) and band.clip_contents and is_equal_approx(band.size.y, margin),
				"%s: the part in the band: %s, for %s" % [size, band.size, margin])
		main.queue_free()
		await process_frame
	sections_done += 1


# --- 3 ---

func _line(text: String, size: int, cx: float, baseline: float) -> Rect2:
	var width := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, size).x
	return Rect2(cx - width / 2.0, baseline - font.get_ascent(size), width, font.get_height(size))


func _check_banner(main: Node, what: String) -> void:
	var label: Label = main._banner_label
	var view := root.get_visible_rect()
	var cx := view.size.x / 2.0
	var place := label.get_global_rect()
	_check(label.get_line_count() <= 2 and label.get_visible_line_count() == label.get_line_count(),
			"%s: two lines at most: %d" % [what, label.get_line_count()])
	_check(view.encloses(place), "%s: in the window: %s" % [what, place])
	_check(not place.intersects(main._speed_label.get_global_rect()), "%s: on the speed: %s" % [what, place])
	var others: Array[Rect2] = []
	if main._sim.game_id() == 1:
		others = [_line("5 - 5", SabreHud.SCORE_SIZE, cx, SabreHud.SCORE_BASELINE),
				_line("MANCHE 5   0:45", SabreHud.ROUND_SIZE, cx, SabreHud.ROUND_BASELINE)]
		var frame: Rect2 = main.get_global_transform_with_canvas() * main._frame
		_check(place.end.y < frame.position.y, "%s: above the frame (%s, %s)" % [what, place, frame])
	else:
		others = [_line("MORT SUBITE", LastStandHud.CLOCK_SIZE, cx, LastStandHud.CLOCK_BASELINE),
				_line("8 joueurs en jeu", LastStandHud.IN_PLAY_SIZE, cx, LastStandHud.IN_PLAY_BASELINE)]
	for other in others:
		_check(not place.intersects(other), "%s: on a text of the game (%s, %s)" % [what, place, other])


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
		_check(label.visible and "RELECTURE" in label.text, "%s: the text is there" % what)
		_check_banner(main, what)
		label.text = STOPPED
		await process_frame
		_check_banner(main, what + ", stopped")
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

extends SceneTree
## Les déplacements viennent de l'entrée imposée des tests (SimDisplay.test_set_input), jamais d'un
## trajet par défaut. Vérifie la bascule de la boîte par F1 et celle de l'arène par F2 (événements réels, écho
## ignoré), la caméra de la piste (critère 33) et les refus de SimDisplay.start. Les refus ne doivent écrire ni ERROR ni WARNING (le script de CI échoue sinon).

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("display smoke failed: ", what)
		_failed = true


func _key(echo: bool, pressed: bool = true, code: Key = KEY_F1) -> void:
	var ev := InputEventKey.new()
	ev.physical_keycode = code
	ev.keycode = code
	ev.pressed = pressed
	ev.echo = echo
	Input.parse_input_event(ev)
	Input.flush_buffered_events()


func _run() -> void:
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	_check(main._show_box == false, "box hidden at start")
	_key(false)
	_check(main._show_box == true, "first F1 press shows the box")
	_key(true)
	_check(main._show_box == true, "F1 echo is ignored")
	_key(false, false)
	_check(main._show_box == true, "F1 release changes nothing")
	_key(false)
	_check(main._show_box == false, "second F1 press hides the box")

	await _run_f2(main)

	var sim := SimDisplay.new()
	_check(not sim.start(0, 1, 0), "0 players refused")
	_check(not sim.start(9, 1, 0), "9 players refused")
	_check(not sim.start(1, 1, 7), "unknown arena refused")
	_check(sim.player_count() == 0, "no game after refusals")
	_check(sim.start(8, 1, 0), "8 players accepted")
	_check(sim.player_count() == 8, "8 players created")

	# No sound left playing at exit (a stream still in use is reported as a lost resource).
	main.silence()
	for i in 40:
		await _frame(main, 0.0)

	if _failed:
		quit(1)
	else:
		print("display ok")
		quit(0)


## Centre de la zone montrée, relu sur la transformation de canevas du viewport : c'est ce qui
## est vraiment appliqué au dessin.
func _camera_center_shown(main: Node) -> Vector2:
	var xf: Transform2D = main.get_viewport().get_canvas_transform()
	var center: Vector2 = main.get_viewport_rect().size / 2.0
	return xf.affine_inverse() * center


## Une image à la main : `main` ne tourne plus seul (voir _run_f2), donc `delta` fixe l'alpha.
func _frame(main: Node, delta: float) -> void:
	main._process(delta)
	await process_frame


func _run_f2(main: Node) -> void:
	var zoom: float = SimDisplay.display_zoom()
	var visible: Vector2 = main._bands.zone_size() / zoom
	var half := visible.x / 2.0
	_check(main._arena == 0, "starts on the test arena")
	var arena_frame: Rect2 = main._frame
	var arena_solids: Array[Rect2] = main._solids.duplicate()
	_check(not arena_solids.is_empty(), "arena has solids")
	# La seule attente fixe : l'arène de test tient dans la zone visible, la piste la dépasse.
	_check(arena_frame.size.x <= visible.x, "test arena is not wider than the visible zone")
	main._show_box = true

	_key(false, true, KEY_F2)
	_check(main._arena == 1, "F2 switches to the track")
	var track_frame: Rect2 = main._frame
	_check(track_frame.size.x > visible.x, "track is wider than the visible zone")
	_check(track_frame != arena_frame, "frame re-read after F2")
	_check(not main._solids.is_empty() and main._solids != arena_solids,
			"solids re-read after F2 (content differs from the arena's)")
	_check(main._show_box == true, "box display keeps its state across F2")
	_key(true, true, KEY_F2)
	_check(main._arena == 1, "F2 echo is ignored")
	_key(false, false, KEY_F2)
	_check(main._arena == 1, "F2 release changes nothing")

	# main ne se met plus à jour seul : le temps est piloté ici, l'alpha est donc connu.
	main.set_process(false)
	var sim: SimDisplay = main._sim
	# Entrée réservée aux tests : droite tenue, comme un joueur qui court jusqu'au bout.
	sim.test_set_input(1, 0, 0, 0)
	var center_y := track_frame.get_center().y
	await _frame(main, 0.0)
	var shown: Vector2 = _camera_center_shown(main)
	_check(absf(shown.x - (track_frame.position.x + half)) < 0.01,
			"camera blocked at the left end: %s" % shown.x)

	# 1,5 pas par image : l'alpha tombe entre 0 et 1 une image sur deux. La caméra vraiment
	# appliquée doit suivre la position AFFICHÉE du stickman, pas celle du dernier pas.
	var seen_middle := false
	var seen_right := false
	var mid_alpha_samples := 0
	var guard := 0
	while not seen_right and guard < 2000:
		guard += 1
		await _frame(main, 1.5 / 60.0)
		var alpha: float = sim.display_alpha()
		var feet: Vector2 = sim.player_feet_px(0)
		var cam: Vector2 = _camera_center_shown(main)
		var expected := clampf(feet.x, track_frame.position.x + half, track_frame.end.x - half)
		_check(absf(cam.x - expected) < 0.05,
				"camera %s vs expected %s (feet %s, alpha %s)" % [cam.x, expected, feet.x, alpha])
		_check(absf(cam.y - center_y) < 0.01, "camera stays vertically centered: %s" % cam.y)
		if alpha > 0.1 and alpha < 0.9:
			mid_alpha_samples += 1
		if feet.x > track_frame.position.x + half + 50.0 and feet.x < track_frame.end.x - half - 50.0:
			seen_middle = true
			_check(absf(cam.x - feet.x) < 0.05, "camera on the stickman far from the ends")
		if feet.x > track_frame.end.x - 20.0:
			seen_right = true
			_check(absf(cam.x - (track_frame.end.x - half)) < 0.05, "camera blocked at the right end")
	_check(seen_middle, "the run crosses the middle of the track")
	_check(seen_right, "the run reaches the right end")
	sim.test_clear_input()
	_check(mid_alpha_samples >= 20,
			"at least 20 samples with alpha strictly between two steps (got %d)" % mid_alpha_samples)

	_key(false, true, KEY_F2)
	_check(main._arena == 0, "F2 goes back to the test arena")
	_check(main._frame == arena_frame, "arena frame back")
	_check(main._solids == arena_solids, "arena solids back")
	await _frame(main, 0.0)
	var fixed: Vector2 = _camera_center_shown(main)
	_check(absf(fixed.x - arena_frame.get_center().x) < 0.01, "arena camera fixed on the frame center")
	_check(absf(fixed.y - arena_frame.get_center().y) < 0.01, "arena camera vertically centered")
	await _frame(main, 1.5 / 60.0)
	_check(absf(_camera_center_shown(main).x - fixed.x) < 0.01, "arena camera does not move")
	_check(main._show_box == true, "box display still kept after the way back")
	_check(RenderingServer.get_default_clear_color().is_equal_approx(main.BACKGROUND),
			"default_clear_color is #1E2230")
	_check(main._bands.color.is_equal_approx(main.BACKGROUND), "bands are painted in BACKGROUND")
	_check(main.BACKGROUND.to_html(false).to_upper() == "1E2230", "BACKGROUND is #1E2230")
	main._show_box = false
	main.set_process(true)

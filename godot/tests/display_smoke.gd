extends SceneTree
## Vérifie la bascule de la boîte par F1 et celle de l'arène par F2 (événements réels, écho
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

	if _failed:
		quit(1)
	else:
		print("display ok")
		quit(0)


## Centre de la caméra attendu par le pont pour l'état courant, et celui qui est vraiment affiché.
func _camera_center_shown(main: Node) -> Vector2:
	# Centre vu par le viewport : l'inverse de la transformation de canevas appliquée au dessin.
	var xf: Transform2D = main.get_viewport().get_canvas_transform()
	var center: Vector2 = main.get_viewport_rect().size / 2.0
	return xf.affine_inverse() * center


## Laisse passer une image entière : au retour, _process de main a tourné après le dernier
## changement d'état, donc caméra et stickman viennent du même alpha. (frame_post_draw ne part
## pas en --headless.)
func _settle() -> void:
	await process_frame
	await process_frame


func _run_f2(main: Node) -> void:
	var zoom: float = SimDisplay.display_zoom()
	var visible: Vector2 = main._bands.zone_size() / zoom
	_check(main._arena == 0, "starts on the test arena")
	var arena_frame: Rect2 = main._frame
	var arena_solids: int = main._solids.size()
	_check(is_equal_approx(arena_frame.size.x, 1417.0), "arena frame is 1417 px wide")
	main._show_box = true

	_key(false, true, KEY_F2)
	_check(main._arena == 1, "F2 switches to the track")
	_check(is_equal_approx(main._frame.size.x, 4000.0), "track frame is 4000 px wide")
	_check(main._frame != arena_frame, "frame re-read after F2")
	_check(main._solids.size() == 2 and arena_solids == 2, "solids re-read after F2")
	_check(main._show_box == true, "box display keeps its state across F2")
	_key(true, true, KEY_F2)
	_check(main._arena == 1, "F2 echo is ignored")
	_key(false, false, KEY_F2)
	_check(main._arena == 1, "F2 release changes nothing")

	# Caméra à la réapparition : bloquée au bout gauche.
	await _settle()
	var sim: SimDisplay = main._sim
	var half := visible.x / 2.0
	var shown: Vector2 = _camera_center_shown(main)
	_check(absf(shown.x - half) < 0.01, "camera blocked at the left end: %s" % shown.x)

	# Fait avancer la partie en plusieurs étapes et contrôle la caméra vraiment dessinée.
	var seen_middle := false
	var seen_right := false
	var guard := 0
	while not seen_right and guard < 600:
		guard += 1
		sim.update(1.0 / 12.0)
		await _settle()
		var feet: Vector2 = sim.player_feet_px(0)
		var cam: Vector2 = _camera_center_shown(main)
		var expected := clampf(feet.x, half, 4000.0 - half)
		# Les deux viennent du même alpha, dans la même image : écart nul (à la précision float).
		_check(absf(cam.x - expected) < 0.05, "camera %s vs expected %s (feet %s)" % [cam.x, expected, feet.x])
		_check(absf(cam.y - 398.5) < 0.01, "camera stays vertically centered: %s" % cam.y)
		if feet.x > half + 50.0 and feet.x < 4000.0 - half - 50.0:
			seen_middle = true
			_check(absf(cam.x - feet.x) < 0.05, "camera on the stickman far from the ends")
		if feet.x > 4000.0 - 20.0:
			seen_right = true
			_check(absf(cam.x - (4000.0 - half)) < 0.05, "camera blocked at the right end")
	_check(seen_middle, "scripted run crosses the middle of the track")
	_check(seen_right, "scripted run reaches the right end")

	_key(false, true, KEY_F2)
	_check(main._arena == 0, "F2 goes back to the test arena")
	_check(main._frame == arena_frame, "arena frame back")
	await _settle()
	var fixed: Vector2 = _camera_center_shown(main)
	_check(absf(fixed.x - arena_frame.get_center().x) < 0.01, "arena camera fixed on the frame center")
	_check(main._show_box == true, "box display still kept after the way back")
	_check(RenderingServer.get_default_clear_color().is_equal_approx(main.BACKGROUND), "band color is #1E2230")
	main._show_box = false

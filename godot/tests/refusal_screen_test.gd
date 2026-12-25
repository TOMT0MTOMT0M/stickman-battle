extends SceneTree
## Spec 003, critère 59 : une partie en ligne refusée au lancement. Le vrai `_ready` de main.gd lit
## la ligne de commande : lancer avec un argument de duel refusé et `--provoke-panic` après `--`
## (voir scripts/ci/godot-smoke.sh). Ni arène, ni HUD, ni partie qui avance : le message seul,
## lisible en entier en 16:9, 21:9 et 16:10, F1 à F8 ignorées, F11 gardée.

const PREFIX := "Duel refusé : "

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("refusal screen test failed: ", what)
		_failed = true


func _press(main: Node, code: Key) -> void:
	var event := InputEventKey.new()
	event.physical_keycode = code
	event.pressed = true
	main._input(event)


func _run() -> void:
	await process_frame
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	for i in 10:
		await process_frame
	var sim: SimDisplay = main._sim
	var label: Label = main._error_label
	_check(label.visible and label.text.begins_with(PREFIX), "the refusal is shown: %s" % label.text)
	_check(not main._hud.visible, "no HUD")
	_check(main._drawn_pose.is_empty(), "no stickman was drawn: %s" % [main._drawn_pose])
	_check(sim.step_count() == 0 and sim.failure_message() == "",
			"the simulation never ran, so no panic (step %d)" % sim.step_count())
	var music := root.get_node_or_null(^"Musique")
	_check(music != null and music.starts_by_track[&"combat"] == 0, "no combat music")

	var text := label.text
	var epoch := sim.view_epoch()
	var box: bool = main._show_box
	for code in [KEY_F1, KEY_F2, KEY_F3, KEY_F4, KEY_F5, KEY_F6, KEY_F7, KEY_F8]:
		_press(main, code)
	await process_frame
	_check(sim.view_epoch() == epoch and main._show_box == box and main._last_save.is_empty()
			and main._last_playback.is_empty() and label.text == text, "F1 to F8 are ignored")
	var settings := root.get_node(^"Reglages")
	var full: bool = settings.get_value(&"fullscreen")
	_press(main, KEY_F11)
	_check(settings.get_value(&"fullscreen") != full, "F11 still works")
	_press(main, KEY_F11)

	# A long message without and with spaces wraps inside the visible area.
	var long_text := PREFIX + "C:/dossier/" + "a".repeat(200) + " " + "message très long ".repeat(30)
	main._show_refusal(long_text)
	for size in [Vector2i(1920, 1080), Vector2i(2560, 1080), Vector2i(1920, 1200)]:
		root.size = size
		for i in 3:
			await process_frame
		var view := root.get_visible_rect()
		_check(view.encloses(label.get_global_rect()), "%s: the label is in view %s" % [size, label.get_global_rect()])
		_check(label.get_line_count() > 1 and label.get_visible_line_count() == label.get_line_count()
				and label.get_minimum_size().y <= label.size.y,
				"%s: the whole message is visible (%d lines)" % [size, label.get_line_count()])
	main.queue_free()
	for i in 3:
		await process_frame
	if _failed:
		quit(1)
	else:
		print("refusal screen ok")
		quit(0)

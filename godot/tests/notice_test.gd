extends SceneTree
## Place de la phrase d'information (`_show_notice`) : sous le cadre du Sabre, et entière dans
## l'écran dès sa première image, même quand elle est longue (F5 en ligne fait trois lignes).
## Run: godot --headless --path godot --script res://tests/notice_test.gd

const Launch := preload("res://launch.gd")

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("notice test failed: ", what)
		_failed = true


func _run() -> void:
	# After the first frame, or the headless window takes its own size back.
	await process_frame
	root.size = Vector2i(1920, 1080)
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	# The very first notice, before any layout.
	var label: Label = main._notice_label
	_expect(main, 3, "first notice, no frame drawn")
	await process_frame
	main.set_process(false)
	main.silence()
	Launch.sabre_local(main._sim)
	main._after_new_game()
	main._process(1.0 / 60.0)
	_check(main._sim.game_id() == 1, "the Sabre is shown")
	var frame_bottom: float = (root.canvas_transform * main._frame.end).y
	_check(frame_bottom > 900.0 and frame_bottom < 980.0, "the frame of the Sabre: %s" % frame_bottom)
	for lines in [1, 2, 3, 1]:
		_expect(main, lines, "%d lines" % lines)
		if lines < 3:
			_check(label.position.y > frame_bottom, "%d lines: below the frame (%s)" % [lines, frame_bottom])
		var before := label.position.y
		await process_frame
		await process_frame
		_check(label.position.y == before and label.get_line_count() == lines, "%d lines: it does not move" % lines)
	# Under a menu screen the place does not change, whatever the length.
	main.keys_enabled = false
	for lines in [1, 3]:
		main._show_notice(_text(label, lines))
		_check(label.position.y == 860.0, "under a menu screen: %s" % label.position.y)
	main.queue_free()
	await process_frame
	if _failed:
		quit(1)
	else:
		print("notice ok")
		quit(0)


## Shows a notice of `lines` lines and reads its place at once: 980 for one or two, higher for more,
## and never past the bottom of the screen.
func _expect(main: Node, lines: int, what: String) -> void:
	var label: Label = main._notice_label
	main._show_notice(_text(label, lines))
	var top := label.position.y
	var bottom := top + label.get_minimum_size().y
	_check(label.visible and label.get_line_count() == lines, "%s: %d lines" % [what, label.get_line_count()])
	_check(top == 980.0 if lines < 3 else top < 980.0, "%s: top %s" % [what, top])
	_check(bottom > top + 30.0 * lines and bottom <= 1064.0, "%s: from %s to %s" % [what, top, bottom])


## A text that the label itself wraps on `lines` lines.
func _text(label: Label, lines: int) -> String:
	var width := label.get_theme_font("font").get_string_size("0", HORIZONTAL_ALIGNMENT_LEFT, -1, 28).x
	return "0".repeat(int(1856.0 / width * (lines - 0.5)))

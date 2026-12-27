extends SceneTree
## Place de la phrase d'information (`_show_notice`) : sous le cadre du Sabre, et entière dans
## l'écran dès sa première image, même quand elle est longue (F5 en ligne fait trois lignes). En
## 16:10 elle descend avec le terrain. Sous un écran de menu, à la fin d'une manche sur Le Toit
## suspendu (classement sous la plateforme, spec 016), elle ne couvre ni le classement, ni l'écran.
## Run: godot --headless --path godot --script res://tests/notice_test.gd

const Launch := preload("res://launch.gd")
const LastStandHud := preload("res://last_stand_hud.gd")
const MenuRootScene := preload("res://menus/menu_root.tscn")

const STEP := 1.0 / 60.0
## The longest usual message: F5 in an online group.
const F5_MESSAGE := "Replay enregistré : %APPDATA%\\Godot\\app_userdata\\Stickman Battle\\replays\n" \
		+ "Fichier : replay-20261227-125334.sbr\n" \
		+ "Relevé écrit : %APPDATA%\\Godot\\app_userdata\\Stickman Battle\\replays\\" \
		+ "replay-20261227-125334.counters.txt"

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
	main.keys_enabled = true
	await _other_windows(main)
	main.queue_free()
	await process_frame
	# Seven: two columns, as with eight, and a round that ends with idle players.
	for players in [2, 7]:
		await _over_the_roof_ranking(players)
	if _failed:
		quit(1)
	else:
		print("notice ok")
		quit(0)


## The Sabre, flat then on Les Corniches, in 16:10 (the floor and the notice are 60 px lower), 21:9
## and 16:9 again (nothing moves). A notice already shown follows the window.
func _other_windows(main: Node) -> void:
	var sim: SimDisplay = main._sim
	for arena in ["flat", "ledges"]:
		if arena == "ledges":
			_check(sim.start_arena("ledges", 8, false)["ok"], "Les Corniches start")
			main._after_new_game()
		for window in [[Vector2i(1920, 1200), 60.0], [Vector2i(2560, 1080), 0.0], [Vector2i(1920, 1080), 0.0]]:
			var what := "%s, %s" % [arena, window[0]]
			main._show_notice(_text(main._notice_label, 1))
			root.size = window[0]
			await process_frame
			main._process(0.0)
			_check(main._notice_label.position.y == 980.0 + window[1], "%s: the shown notice follows (%s)"
					% [what, main._notice_label.position.y])
			var floor_bottom: float = (main._camera.get_canvas_transform() * main._frame.end).y
			_check(absf(floor_bottom - window[1] - 968.0) < 8.0, "%s: the floor (%s)" % [what, floor_bottom])
			for lines in [1, 2, 3]:
				_expect(main, lines, "%s, %d lines" % [what, lines], window[1])
				if lines < 3:
					_check(main._notice_label.position.y > floor_bottom, "%s, %d lines: below the floor" % [what, lines])


## The end of a round of `players` on Le Toit suspendu, with each screen that can be open over it.
func _over_the_roof_ranking(players: int) -> void:
	var menu: Node = MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	menu.set_process(false)
	var display := SimDisplay.new()
	menu.start_game(display, display.start_arena("hanging_roof", players, false))
	var game: Node = menu.game
	await process_frame
	game.set_process(false)
	game.silence()
	# J1 walks off; with more players the others wait for the end of the platform.
	display.test_set_input(-1, 0, 0, 0)
	for i in 30000:
		if display.match_over():
			break
		display.update(STEP, null)
	var hud := display.last_stand_hud()
	_check(display.match_over() and hud["ranking"].size() == players, "%d players: the round is over" % players)
	var label: Label = game._notice_label
	for size: Vector2i in [Vector2i(1920, 1080), Vector2i(1920, 1200), Vector2i(2560, 1080)]:
		root.size = size
		for screen: StringName in [&"", &"game_over", &"in_game", &"quit_confirm", &"result"]:
			var what := "%d players, %s, %s" % [players, size, "no screen" if screen.is_empty() else str(screen)]
			menu.stack().reset()
			if not screen.is_empty():
				menu.push(screen)
				menu.finish_transitions()
			for i in 3:
				await process_frame
			for text in ["0", F5_MESSAGE]:
				game._show_notice(text)
				await process_frame
				var place := label.get_global_rect()
				var view := root.get_visible_rect()
				_check(view.encloses(place), "%s: in the window (%s)" % [what, place])
				for line in LastStandHud.ranking_lines(ThemeDB.fallback_font, hud, view.size.x / 2.0,
						LastStandHud.ranking_top(display, view.size)):
					# What is written of the line, with room for the "that is you" mark.
					var written: Rect2 = line["rect"].grow_individual(-110.0, 0.0, 0.0, 0.0)
					_check(not place.intersects(written), "%s: the notice is on the line %s (%s, %s)"
							% [what, line["text"], place, written])
				for covered in _shown_controls(menu):
					_check(not place.intersects(covered[1]), "%s: the notice is on %s (%s, %s)"
							% [what, covered[0], place, covered[1]])
				# Three lines do not fit between the ranking and the bottom of the window.
				if screen in [&"", &"game_over"] and text == "0":
					_check(place.position.y > view.size.y / 2.0 + 400.0, "%s: at the bottom (%s)" % [what, place])
	root.size = Vector2i(1920, 1080)
	menu.leave_game()
	menu.queue_free()
	for i in 3:
		await process_frame


## [name, place] of what the open screen shows: its card, its list, its help bar.
func _shown_controls(menu: Node) -> Array:
	var out := []
	var top: Control = menu.stack().top()
	if top == null:
		return out
	for control: Control in [top.get_node_or_null("Card"), top.get_node_or_null("List"),
			menu.ui_root().get_node("HelpBar")]:
		if control != null and control.is_visible_in_tree():
			out.append([control.name, control.get_global_rect()])
	_check(not out.is_empty(), "the open screen is measured")
	return out


## Shows a notice of `lines` lines and reads its place at once: 980 for one or two, higher for more,
## and never past the bottom of the screen. `shift`: how much lower the floor is than in 16:9.
func _expect(main: Node, lines: int, what: String, shift := 0.0) -> void:
	var label: Label = main._notice_label
	main._show_notice(_text(label, lines))
	var top := label.position.y
	var bottom := top + label.get_minimum_size().y
	_check(label.visible and label.get_line_count() == lines, "%s: %d lines" % [what, label.get_line_count()])
	_check(top == 980.0 + shift if lines < 3 else top < 980.0 + shift, "%s: top %s" % [what, top])
	_check(bottom > top + 30.0 * lines and bottom <= 1064.0 + shift, "%s: from %s to %s" % [what, top, bottom])


## A text that the label itself wraps on `lines` lines.
func _text(label: Label, lines: int) -> String:
	var width := label.get_theme_font("font").get_string_size("0", HORIZONTAL_ALIGNMENT_LEFT, -1, 28).x
	return "0".repeat(int(1856.0 / width * (lines - 0.5)))

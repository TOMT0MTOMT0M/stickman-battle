extends SceneTree
## Details of the menus (spec 008, criteria 9, 14 to 21 and 29 to 31; style guide, common rules):
## the veil over a game covers the whole window, the capture message names one device only, the end
## card covers neither the HUD texts nor the stickmen, a greyed value stays readable. No display.
## Run: godot --headless --path godot --script res://tests/menu_details_test.gd

const MenuRootScene := preload("res://menus/menu_root.tscn")
const MenuTheme := preload("res://menus/menu_theme.gd")
const MenuText := preload("res://menus/menu_text.gd")
const Launch := preload("res://launch.gd")
const LastStandHud := preload("res://last_stand_hud.gd")
const SabreHud := preload("res://sabre_hud.gd")
const TEST_PATH := "user://test_menu_details.cfg"
## The last two are odd: 2561 wide puts the zone on half a unit.
const SIZES := [Vector2i(1920, 1080), Vector2i(1280, 800), Vector2i(2560, 1080), Vector2i(1281, 801),
		Vector2i(2561, 1080)]
## Least space between the end card and a text of the HUD, and where the card sits in the window.
const GAP := 24.0
const CARD_POSITION := Vector2(32, 90)
const CARD_BOTTOM := 210.0

var failures := 0
var sections_done := 0
var now := 0
var menu: Node


func _init() -> void:
	await process_frame
	root.size = SIZES[0]
	var settings := root.get_node("Reglages")
	settings.use_test_path(TEST_PATH)
	DirAccess.remove_absolute(TEST_PATH)
	menu = MenuRootScene.instantiate()
	root.add_child(menu)
	menu.transitions().clock = func(): return now
	await process_frame
	var display := SimDisplay.new()
	menu.start_game(display, Launch.sandbox(display, 0))
	display = null
	await process_frame
	await _veils()
	await _capture_messages()
	await _greyed_value()
	await _end_card()
	await _open_card()
	root.remove_child(menu)
	menu.free()
	await process_frame
	MenuText.set_language("")
	DirAccess.remove_absolute(TEST_PATH)
	# A script error stops a section without failing it: count them.
	_check(sections_done == 5, "every section ran to its end (%d of 5)" % sections_done)
	if failures == 0:
		print("menu details ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


func _resize(size: Vector2i) -> void:
	root.size = size
	await process_frame
	await process_frame


func _covers(screen: Control, label: String) -> void:
	var veil := screen.get_node_or_null(^"Veil") as ColorRect
	_check(veil != null, "%s: a veil" % label)
	if veil == null:
		return
	var rect := veil.get_global_rect()
	var window := screen.get_viewport_rect()
	# The whole window, and one unit more on each side of an axis where it is larger than the zone.
	var zone: Vector2 = menu.ui_root().size
	var bleed := Vector2(1.0 if window.size.x > zone.x + 0.01 else 0.0, 1.0 if window.size.y > zone.y + 0.01 else 0.0)
	var expected := window.grow_individual(bleed.x, bleed.y, bleed.x, bleed.y)
	_check(veil.is_visible_in_tree() and rect.position.distance_to(expected.position) < 0.01
			and rect.end.distance_to(expected.end) < 0.01,
			"%s: the veil covers the window (%s, expected %s)" % [label, rect, expected])


## Halfway through the slide of the top screen, then at rest.
func _slide(label: String) -> void:
	var screen: Control = menu.stack().top()
	now += 100_000
	menu.transitions().tick()
	_check(screen.offset_left != 0.0, "%s: sliding" % label)
	_covers(screen, "%s, sliding" % label)
	now += 1_000_000
	menu.transitions().tick()
	_check(screen.offset_left == 0.0, "%s: at its place" % label)
	_covers(screen, "%s, at rest" % label)
	# The content stays in the 16:9 zone.
	_check(screen.get_global_rect().is_equal_approx(menu.ui_root().get_global_rect()), "%s: the screen is the zone" % label)


func _veils() -> void:
	for size in SIZES:
		await _resize(size)
		var at := "%dx%d" % [size.x, size.y]
		menu.stack().reset()
		var in_game: Control = menu.push(&"in_game")
		await process_frame
		_covers(in_game, "%s in_game" % at)
		if size.x == 2561:
			var left: float = menu.ui_root().get_global_rect().position.x
			_check(absf(fposmod(left, 1.0) - 0.5) < 0.01, "%s: the zone is on half a unit (%s)" % [at, left])
		menu.push(&"quit_confirm")
		_slide("%s quit_confirm" % at)
		menu.pop()
		_slide("%s back to in_game" % at)
		menu.push(&"options")
		_slide("%s options" % at)
		for page in [&"options_sound", &"options_image", &"options_controls"]:
			menu.push(page)
			_slide("%s %s" % [at, page])
			var expected := MenuTheme.BACKGROUND if page == &"options_controls" else MenuTheme.VEIL_DENSE
			_check(menu.stack().top().get_node("Veil").color == expected, "%s %s: veil colour" % [at, page])
			menu.pop()
			_slide("%s back from %s" % [at, page])
	# A window resized while a screen is open.
	for size in SIZES:
		await _resize(size)
		_covers(menu.stack().top(), "resized to %s" % size)
	_check(menu.stack().top().get_node("Veil").color == MenuTheme.VEIL_DENSE, "options: the dense veil")
	# A window resized while a screen is hidden under another one, then back to it.
	await _resize(SIZES[0])
	menu.stack().reset()
	menu.push(&"in_game")
	menu.push(&"options")
	menu.push(&"options_image")
	menu.finish_transitions()
	for size in SIZES.slice(1):
		await _resize(size)
		menu.pop()
		_covers(menu.stack().top(), "hidden during the resize to %s, back" % size)
		_slide("%s back to a hidden page" % size)
		menu.push(&"options_image")
		menu.finish_transitions()
	await _resize(SIZES[0])
	menu.pop()
	menu.pop()
	menu.finish_transitions()
	_check(menu.stack().ids() == [&"in_game"], "back to the in-game menu")
	await _resize(SIZES[1])
	menu.push(&"quit_confirm")
	_check(menu.stack().top().get_node("Veil").color == MenuTheme.VEIL, "quit_confirm keeps the light veil")
	menu.pop()
	_check(menu.stack().top().get_node("Veil").color == MenuTheme.VEIL, "in_game keeps the light veil")
	menu.stack().reset()
	await _resize(SIZES[0])
	sections_done += 1


func _send(event: InputEvent) -> void:
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func _key(code: Key) -> void:
	for down in [true, false]:
		var event := InputEventKey.new()
		event.physical_keycode = code
		event.keycode = code
		event.pressed = down
		_send(event)
	await process_frame


func _pad(button: JoyButton) -> void:
	for down in [true, false]:
		var event := InputEventJoypadButton.new()
		event.button_index = button
		event.pressed = down
		_send(event)
	await process_frame


func _capture_messages() -> void:
	for code in ["fr", "en", "es"]:
		MenuText.set_language(code)
		menu.stack().reset()
		menu.push(&"in_game")
		var page: Control = menu.push(&"options_controls")
		menu.finish_transitions()
		await process_frame
		var escape := tr(&"BIND_ESCAPE")
		var start := tr(&"BIND_PAD_START")
		for id in [&"jump", &"pause"]:
			await _key(KEY_DOWN)
			page.rows[id].grab_focus()
			await _key(KEY_ENTER)
			_message(page, id, escape, start, "%s keyboard %s" % [code, id])
			await _key(KEY_ESCAPE)
			await _pad(JOY_BUTTON_DPAD_DOWN)
			page.rows[id].grab_focus()
			await _pad(JOY_BUTTON_A)
			_message(page, id, start, escape, "%s gamepad %s" % [code, id])
			await _pad(JOY_BUTTON_START)
			_check(page.capturing == &"", "%s %s: Start cancels" % [code, id])
		# The other device's key still cancels, though the message does not name it.
		page.rows[&"jump"].grab_focus()
		await _pad(JOY_BUTTON_A)
		await _key(KEY_ESCAPE)
		_check(page.capturing == &"", "%s: Escape cancels a gamepad capture" % code)
	MenuText.set_language("")
	menu.stack().reset()
	sections_done += 1


func _message(page: Control, id: StringName, named: String, other: String, label: String) -> void:
	_check(page.capturing == id, "%s: capturing" % label)
	var line: Label = page.get_node("Message")
	_check(line.visible and line.text.contains(named) and not line.text.contains(other),
			"%s: names %s only: %s" % [label, named, line.text])
	_check(not line.text.contains("%") and not line.text.begins_with("CTL_"), "%s: translated: %s" % [label, line.text])


func _greyed_value() -> void:
	menu.stack().reset()
	menu.push(&"in_game")
	var page: Control = menu.push(&"options_image")
	menu.finish_transitions()
	await process_frame
	var row: Control = page.rows[&"resolution"]
	_check(row.greyed, "full screen: the size row is greyed")
	_check(row._color() == MenuTheme.TEXT_DIM, "a greyed value is dim, not disabled")
	_check(not row.has_arrows(), "no triangles on the greyed size row")
	_check(page.rows[&"fullscreen"].has_arrows(), "triangles on a row that changes")
	row.grab_focus()
	_check(row._color() == MenuTheme.TEXT_DIM, "focused too")
	menu.stack().reset()
	sections_done += 1


## The card of the end of a game, against the texts of the HUD (they are placed from the top of the
## window) and the stickmen of the three local games, where they start, and of the Sabre at Les
## Corniches, where the winner text is higher (spec 016).
func _end_card() -> void:
	menu.leave_game()
	for game in ["sandbox", "sabre", "sabre ledges", "last stand"]:
		var display := SimDisplay.new()
		var result: Dictionary
		match game:
			"sandbox":
				result = Launch.sandbox(display, 0)
			"sabre":
				result = Launch.sabre_local(display)
			"sabre ledges":
				result = Launch.arena_local(display, "ledges", false)
			"last stand":
				result = Launch.last_stand_local(display, 8)
		menu.start_game(display, result)
		display = null
		for i in 30:
			await process_frame
		for size in SIZES:
			await _resize(size)
			for code in ["fr", "en", "es"]:
				MenuText.set_language(code)
				for error in [false, true]:
					menu.stack().reset()
					var screen: Control = menu.push(&"game_over", {"error": error})
					await process_frame
					await process_frame
					var rect: Rect2 = screen.get_node("Card").get_global_rect()
					var label := "%s %s %s error=%s" % [game, size, code, error]
					var window := screen.get_viewport_rect()
					_check(rect.position.is_equal_approx(window.position + CARD_POSITION), "%s: top left (%s)" % [label, rect])
					_check(rect.end.y - window.position.y <= CARD_BOTTOM, "%s: two short lines (%s)" % [label, rect])
					_check(window.encloses(rect), "%s: in the window (%s)" % [label, rect])
					var speed: Rect2 = menu.game._speed_label.get_global_rect()
					_check(not rect.intersects(speed), "%s: under the speed counter (%s, %s)" % [label, rect, speed])
					var text: Label = screen.get_node("Card/Box/Text")
					var back: Button = screen.get_node("Card/Box/Back")
					_check(rect.size.x <= maxf(text.get_combined_minimum_size().x, back.get_combined_minimum_size().x) + 40.0,
							"%s: just wide enough (%s)" % [label, rect.size.x])
					var hud := _hud_texts(window)
					for name: String in hud:
						# A real error has a message: the card is then in the middle (`_take_the_message`
						# of the screen), so this wider one never meets the winner text raised by an arena.
						if error and game == "sabre ledges" and name.begins_with("sabre end"):
							continue
						var other: Rect2 = hud[name]
						_check(not rect.grow(GAP - 0.5).intersects(other), "%s: %d px from %s (%s, %s)" % [label, GAP, name, rect, other])
					_check(screen.get_node_or_null(^"Veil") == null, "%s: no veil over the end of a game" % label)
					for slot in menu.sim.player_count():
						var body := _stickman(slot)
						_check(body.has_area() and not rect.intersects(body), "%s: player %d is visible (%s under %s)" % [label, slot, body, rect])
		MenuText.set_language("")
		await _resize(SIZES[0])
		menu.leave_game()
	sections_done += 1


## The card left open: it follows the window and the language; closed in the frame of a language
## change, nothing is written to the output (godot-smoke.sh fails on any ERROR line).
func _open_card() -> void:
	MenuText.set_language("es")
	menu.stack().reset()
	await _resize(SIZES[0])
	var screen: Control = menu.push(&"game_over", {"error": true})
	await process_frame
	var card: Control = screen.get_node("Card")
	for size in [SIZES[0], SIZES[2], SIZES[1]]:
		await _resize(size)
		var rect := card.get_global_rect()
		var window := screen.get_viewport_rect()
		_check(rect.position.distance_to(window.position + CARD_POSITION) < 0.01,
				"open card, %s: it follows the window (%s of %s)" % [size, rect, window])
	var wide := card.size.x
	MenuText.set_language("en")
	await process_frame
	await process_frame
	_check(card.size.x < wide, "open card: narrower in English (%s, %s in Spanish)" % [card.size.x, wide])
	MenuText.set_language("fr")
	menu.stack().reset()
	await process_frame
	await process_frame
	MenuText.set_language("")
	await _resize(SIZES[0])
	sections_done += 1


## The rectangle of one line of the HUD: `left`, `baseline`, `width` and alignment as given to
## `draw_string` by the HUD scripts.
func _line(text: String, size: int, left: float, baseline: float, width: float, align: int) -> Rect2:
	var font := ThemeDB.fallback_font
	var wide := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, size).x
	var x := left + (width - wide) * (0.5 if align == HORIZONTAL_ALIGNMENT_CENTER else 1.0)
	return Rect2(x, baseline - font.get_ascent(size), wide, font.get_height(size))


## The longest texts of the three HUD (the bridge writes them in French), where their scripts draw
## them: last_stand_hud.gd, sabre_hud.gd, online_hud.gd.
func _hud_texts(window: Rect2) -> Dictionary:
	var middle := window.get_center().x
	var right := window.end.x
	var centre := HORIZONTAL_ALIGNMENT_CENTER
	var to_right := HORIZONTAL_ALIGNMENT_RIGHT
	var texts := {
		"sudden death": _line("MORT SUBITE", LastStandHud.CLOCK_SIZE, middle - 300.0,
				LastStandHud.CLOCK_BASELINE, 600.0, centre),
		"players left": _line("8 joueurs en jeu", LastStandHud.IN_PLAY_SIZE, middle - 200.0,
				LastStandHud.IN_PLAY_BASELINE, 400.0, centre),
		"sabre round": _line("MANCHE 5   0:45", SabreHud.ROUND_SIZE, middle - 200.0,
				SabreHud.ROUND_BASELINE, 400.0, centre),
		"ping": _line("Ping max : 9999 ms", 30, right - 432.0, 44.0, 400.0, to_right),
		"ping warning": _line("Ping élevé : au-dessus de 150 ms, la partie risque de saccader.", 26,
				right - 832.0, 84.0, 800.0, to_right),
		"peers": _line("J8 : déconnecté", 22, right - 432.0, 176.0, 400.0, to_right),
		# The banner is wrapped in 1400 px around the middle: its whole width.
		"online banner": Rect2(middle - 700.0, 620.0 - ThemeDB.fallback_font.get_ascent(44), 1400.0, 200.0),
	}
	# The winner of the Sabre, over the arena shown; on the flat one outside the Sabre.
	var baseline := SabreHud.BANNER_BASELINE
	var gap := window.size.x
	if menu.sim.game_id() == 1:
		var solids: Array[Rect2] = SabreHud.shown_solids(menu.sim, window.size)
		baseline = SabreHud.banner_baseline(solids, middle, menu.sim.game_zoom())
		gap = solids[1].position.x - solids[0].end.x
	for player in [1, 2]:
		var winner := "JOUEUR %d GAGNE LE MATCH" % player
		texts["sabre end J%d" % player] = _line(winner,
				SabreHud.banner_size(ThemeDB.fallback_font, winner, gap, baseline), middle - 600.0,
				baseline, 1200.0, centre)
	# The ranking of 8 players: the whole place of each line, outline of the local player included.
	var ranking := range(8).map(func(i): return {"place": i + 1, "slot": i})
	for line in LastStandHud.ranking_lines(ThemeDB.fallback_font, {"ranking": ranking, "you": 7}, middle):
		texts["ranking %s" % line["text"]] = line["rect"]
	var banners := ["FIN DE MANCHE"]
	for player in range(1, 9):
		banners.append("JOUEUR %d GAGNE" % player)
	for banner in banners:
		texts[banner] = _line(banner, 84, middle - 600.0, LastStandHud.BANNER_Y, 1200.0, centre)
	return texts


## The rectangle of a stickman on the window, from the skeleton the game draws.
func _stickman(slot: int) -> Rect2:
	var skeleton: Dictionary = menu.sim.player_skeleton(slot)
	if skeleton.is_empty():
		return Rect2()
	var head: Vector2 = skeleton["head"]
	var radius: float = skeleton["head_radius"]
	var box := Rect2(head, Vector2.ZERO).grow(radius)
	for part in ["far", "body", "near"]:
		for line: PackedVector2Array in skeleton[part]:
			for point in line:
				box = box.expand(point)
	var to_window: Transform2D = menu.game.get_global_transform_with_canvas()
	return to_window * box

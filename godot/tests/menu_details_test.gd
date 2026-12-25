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
const TEST_PATH := "user://test_menu_details.cfg"
## The last one is odd on both sides.
const SIZES := [Vector2i(1920, 1080), Vector2i(1280, 800), Vector2i(2560, 1080), Vector2i(1281, 801)]
## Height of a capital, as a share of the font size (the fallback font, rounded up).
const CAPITAL := 0.73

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
	root.remove_child(menu)
	menu.free()
	await process_frame
	MenuText.set_language("")
	DirAccess.remove_absolute(TEST_PATH)
	# A script error stops a section without failing it: count them.
	_check(sections_done == 4, "every section ran to its end (%d of 4)" % sections_done)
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
	# The whole window, never less; at most one unit more on each side.
	_check(veil.is_visible_in_tree() and rect.grow(0.001).encloses(window)
			and window.grow(1.001).encloses(rect), "%s: the veil covers the window (%s of %s)" % [label, rect, window])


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
	for size in [SIZES[1], SIZES[2], SIZES[3]]:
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
## window) and the stickmen of the three local games, where they start.
func _end_card() -> void:
	var font := ThemeDB.fallback_font
	# Bottom of the top lines (score or clock, then round or players left, baseline 108).
	var top_lines := 108.0 + font.get_descent(30)
	# Top of the big text of the end of a Last Stand round (the highest of the middle texts).
	var banner: float = LastStandHud.BANNER_Y - CAPITAL * 84.0
	menu.leave_game()
	for game in ["sandbox", "sabre", "last stand"]:
		var display := SimDisplay.new()
		var result: Dictionary = Launch.sandbox(display, 0) if game == "sandbox" else (
				Launch.sabre_local(display) if game == "sabre" else Launch.last_stand_local(display, 8))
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
					_check(rect.position.y - window.position.y >= top_lines, "%s: under the top lines (%s)" % [label, rect])
					_check(rect.end.y - window.position.y <= banner, "%s: above the banner (%s, %s)" % [label, rect, banner])
					_check(rect.size.y <= 45.0, "%s: the card stays thin (%s)" % [label, rect.size.y])
					var zone: Rect2 = menu.ui_root().get_global_rect()
					_check(zone.grow(0.5).encloses(rect) and absf(rect.get_center().x - zone.get_center().x) <= 1.0,
							"%s: centred in the zone (%s)" % [label, rect])
					_check(screen.get_node_or_null(^"Veil") == null, "%s: no veil over the end of a game" % label)
					for slot in menu.sim.player_count():
						var body := _stickman(slot)
						_check(body.has_area() and not rect.intersects(body), "%s: player %d is visible (%s under %s)" % [label, slot, body, rect])
		MenuText.set_language("")
		await _resize(SIZES[0])
		menu.leave_game()
	sections_done += 1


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

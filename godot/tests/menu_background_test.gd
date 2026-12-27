extends SceneTree
## The grid behind the menus never crosses a text (spec 008, look of the menus): every screen, three
## window shapes, three languages, every selected control, and during a slide. Also: the grid is
## still there, it covers the whole window, and it stays discreet. No display.
## Run: godot --headless --path godot --script res://tests/menu_background_test.gd

const MenuRootScene := preload("res://menus/menu_root.tscn")
const MenuScreens := preload("res://menus/menu_screens.gd")
const MenuScreen := preload("res://menus/menu_screen.gd")
const MenuTheme := preload("res://menus/menu_theme.gd")
const MenuText := preload("res://menus/menu_text.gd")
const MenuOptionRow := preload("res://menus/menu_option_row.gd")
const MenuSettingRow := preload("res://menus/menu_setting_row.gd")
const MenuKeyCap := preload("res://menus/menu_key_cap.gd")
const MenuLogo := preload("res://menus/menu_logo.gd")
const Background := preload("res://menus/menu_background.gd")
const TEST_PATH := "user://test_menu_background.cfg"
## 16:9, 16:10, 21:9, and an odd size that puts the zone on half a unit.
const SIZES := [Vector2i(1920, 1080), Vector2i(1280, 800), Vector2i(2560, 1080), Vector2i(2561, 1080)]
## Least contrast of the plain gray text with what is behind it (WCAG AA), and most contrast of the
## grid with the background: beyond, it competes with the texts.
const TEXT_CONTRAST := 4.5
const GRID_CONTRAST := 1.35
## Least space between a text and a mark: the 30 px of the background, less its tolerance.
const MARK_SPACE := 25.0
## Windows of several stretches; the second has the shape of the first (nothing is resized).
const PIXEL_SIZES := [Vector2i(1920, 1080), Vector2i(1280, 720), Vector2i(1280, 800), Vector2i(1720, 720),
		Vector2i(1366, 768), Vector2i(2560, 1440)]
const LONG_MESSAGE := "Un message du pont assez long pour passer à la ligne, comme ceux des refus de lancement : il traverse presque tout l'écran, de la marge de gauche jusqu'à celle de droite, puis continue."

## The Solo screen again, with one course, then with several.
const SOLO_CASES := [[&"solo", {"courses": [1]}, "solo, 1 course"], [&"solo", {"courses": [1, 2, 3]}, "solo, 3 courses"]]

var failures := 0
var sections_done := 0
var texts_seen := 0
var now := 0
var menu: Node
var background: Control
## The grid as it was at the last real drawing of the background.
var drawn: Array[Rect2] = []


func _init() -> void:
	await process_frame
	root.size = SIZES[0]
	root.get_node("Reglages").use_test_path(TEST_PATH)
	DirAccess.remove_absolute(TEST_PATH)
	menu = MenuRootScene.instantiate()
	root.add_child(menu)
	menu.transitions().clock = func(): return now
	background = menu.get_node("Layer/Background")
	background.draw.connect(func(): drawn = background.dashes())
	_colours()
	await _every_screen()
	await _solo_values()
	await _slide()
	await _message()
	await _whole_pixels()
	await _open_screen()
	root.remove_child(menu)
	menu.free()
	await process_frame
	MenuText.set_language("")
	DirAccess.remove_absolute(TEST_PATH)
	# A script error stops a section without failing it: count them.
	_check(sections_done == 7, "every section ran to its end (%d of 7)" % sections_done)
	if failures == 0:
		print("menu background ok: %d texts" % texts_seen)
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		failures += 1
		if failures <= 40:
			printerr("FAIL ", what)


static func _luminance(c: Color) -> float:
	var l := c.srgb_to_linear()
	return 0.2126 * l.r + 0.7152 * l.g + 0.0722 * l.b


static func _contrast(a: Color, b: Color) -> float:
	var la := _luminance(a)
	var lb := _luminance(b)
	return (maxf(la, lb) + 0.05) / (minf(la, lb) + 0.05)


func _colours() -> void:
	var grid: Color = Background.grid_color()
	_check(_contrast(MenuTheme.TEXT_DIM, MenuTheme.BACKGROUND) >= TEXT_CONTRAST, "the gray text reads on the background")
	var contrast := _contrast(grid, MenuTheme.BACKGROUND)
	_check(contrast <= GRID_CONTRAST and contrast >= 1.1, "the grid is discreet but visible (%.2f)" % contrast)
	_check(_contrast(MenuTheme.BORDER, MenuTheme.BACKGROUND) > GRID_CONTRAST, "guard: the former gray is refused")
	sections_done += 1


## The boxes of the characters on screen, measured here and not with the code under test.
func _glyphs(control: Control, out: Array[Rect2]) -> void:
	if not control.is_visible_in_tree():
		return
	var at := control.global_position
	if control is Label:
		for i in control.get_total_character_count():
			var bounds: Rect2 = control.get_character_bounds(i)
			if bounds.has_area():
				out.append(Rect2(at + bounds.position, bounds.size))
	elif control is Button and not control.text.is_empty():
		var font_size: int = control.get_theme_font_size("font_size")
		var font: Font = control.get_theme_font("font")
		var shown := font.get_string_size(control.atr(control.text), HORIZONTAL_ALIGNMENT_LEFT, -1, font_size)
		var left: float = control.get_theme_stylebox("normal").get_margin(SIDE_LEFT)
		if control.alignment == HORIZONTAL_ALIGNMENT_CENTER:
			left = (control.size.x - shown.x) / 2.0
		# A setting row is written above an empty room.
		var height: float = control.size.y - (MenuSettingRow.SPACE_BELOW if control is MenuSettingRow else 0)
		out.append(Rect2(at + Vector2(left, (height - shown.y) / 2.0), shown))
		if control is MenuSettingRow:
			_setting_value(control, height / 2.0, out)
		elif control is MenuOptionRow and control.kind != MenuOptionRow.KIND_SLIDER:
			var value := MenuTheme.bold_font().get_string_size(control.value_label, HORIZONTAL_ALIGNMENT_LEFT,
					-1, MenuOptionRow.VALUE_SIZE)
			var middle: float = control.size.x - MenuOptionRow.MARGIN_RIGHT - MenuOptionRow.VALUE_WIDTH / 2.0
			value.x = minf(value.x, MenuOptionRow.VALUE_WIDTH - 80.0)
			out.append(Rect2(at + Vector2(middle, control.size.y / 2.0) - value / 2.0, value))
	elif control is MenuKeyCap or control is MenuLogo:
		out.append(control.get_global_rect())
	for child in control.get_children():
		if child is Control:
			_glyphs(child, out)


## The value of a setting row, on the left of the row, and its triangles.
func _setting_value(row: MenuSettingRow, middle: float, out: Array[Rect2]) -> void:
	var at := row.global_position + Vector2(MenuSettingRow.VALUE_LEFT, middle)
	var value := MenuTheme.bold_font().get_string_size(row.value_label, HORIZONTAL_ALIGNMENT_LEFT, -1,
			MenuSettingRow.NAME_SIZE)
	if not row.has_arrows():
		out.append(Rect2(at - Vector2(0.0, value.y / 2.0), value))
		return
	out.append(Rect2(at + Vector2(MenuSettingRow.VALUE_ROOM / 2.0, 0.0) - value / 2.0, value))
	var triangle := Vector2(MenuSettingRow.TRIANGLE, 2.0 * MenuSettingRow.TRIANGLE)
	for left in [0.0, MenuSettingRow.VALUE_ROOM - triangle.x]:
		out.append(Rect2(at + Vector2(left, -triangle.y / 2.0), triangle))


func _free_of_grid(label: String) -> void:
	var glyphs: Array[Rect2] = []
	_glyphs(menu.ui_root(), glyphs)
	texts_seen += glyphs.size()
	_check(not glyphs.is_empty(), "%s: a text" % label)
	var crossed := 0
	for dash in background.dashes():
		if glyphs.any(func(g: Rect2) -> bool: return g.intersects(dash)):
			crossed += 1
	_check(drawn == background.dashes(), "%s: the grid was drawn again" % label)
	_check(crossed == 0, "%s: %d dashes cross a text" % [label, crossed])
	for mark in background.marks():
		_check(not glyphs.any(func(g: Rect2) -> bool: return g.grow(MARK_SPACE).intersects(mark)),
				"%s: the mark at %s is too close to a text" % [label, mark.get_center()])
	_no_stray_dash(label)


## No short run of dashes between two holes; the runs that reach an edge of the window are free.
func _no_stray_dash(label: String) -> void:
	var lines := {}
	for dash: Rect2 in background.dashes():
		# As thick as a vertical line and on a column: a dash cut by the edge may be short.
		var column := dash.get_center().x - (background.size.x - Background.ZONE.x) / 2.0
		var vertical := dash.size.x < 4.0 and absf(column - roundf(column / 160.0) * 160.0) < 2.0
		var axis := Vector2.AXIS_Y if vertical else Vector2.AXIS_X
		var key := [axis, dash.position[1 - axis]]
		if not lines.has(key):
			lines[key] = []
		lines[key].append(Vector2(dash.position[axis], dash.end[axis]))
	for key in lines:
		var dashes: Array = lines[key]
		var length: float = background.size[key[0]]
		var from := 0
		for i in dashes.size():
			# The gap between two neighbours is one dash long; a hole is at least three.
			if i + 1 < dashes.size() and dashes[i + 1].x - dashes[i].y < 2.0 * Background.DASH:
				continue
			var at_edge: bool = dashes[from].x < 2.0 * Background.DASH or dashes[i].y > length - 2.0 * Background.DASH
			_check(at_edge or i - from + 1 >= 4, "%s: a stray run of %d dashes at %s on line %s"
					% [label, i - from + 1, dashes[from], key])
			from = i + 1


## Every line of the grid is as thick as the others and on whole pixels of the real window.
func _whole_pixels() -> void:
	menu.stack().reset()
	menu.push(&"main_menu")
	menu.finish_transitions()
	for size in PIXEL_SIZES:
		root.size = size
		await _settle()
		var pixels: Vector2 = Vector2(size) / background.get_viewport_rect().size
		var expected := ceilf(2.0 * pixels.x - 0.01)
		var off := 0
		var widths := {}
		var lengths := {}
		for dash: Rect2 in background.dashes():
			var on_screen := Rect2(dash.position * pixels, dash.size * pixels)
			if not on_screen.position.is_equal_approx(on_screen.position.round()) and \
					on_screen.position.distance_to(on_screen.position.round()) > 0.02:
				off += 1
			widths[roundi(minf(on_screen.size.x, on_screen.size.y) * 100.0)] = true
			var inside := background.get_viewport_rect().grow(-1.0).encloses(dash)
			if inside:
				lengths[roundi(maxf(on_screen.size.x, on_screen.size.y) * 100.0)] = true
		_check(off == 0, "%s: %d dashes off the pixels" % [size, off])
		_check(lengths.size() == 1, "%s: dashes of one length (%s)" % [size, lengths.keys()])
		_check(widths.has(roundi(expected * 100.0)) and widths.size() <= 2, "%s: lines of %d px (%s)" % [size, expected, widths.keys()])
	sections_done += 1


## The grid still fills the window: dashes near its four edges, and most of them drawn.
func _grid_is_there(label: String) -> void:
	var lines: Array[Rect2] = background.dashes()
	var texts: Array[Rect2] = background._texts
	background._texts = [] as Array[Rect2]
	var full: int = background.dashes().size()
	background._texts = texts
	_check(lines.size() > full * 0.5, "%s: %d dashes left of %d" % [label, lines.size(), full])
	var window := background.get_viewport_rect()
	_check(background.get_global_rect().is_equal_approx(window), "%s: the background is the window" % label)
	var box: Rect2 = lines[0]
	for dash in lines:
		box = box.merge(dash)
	var gap: float = maxf(Background.CELL.x, Background.CELL.y)
	_check(box.position.x < gap and box.position.y < gap and box.end.x > window.size.x - gap
			and box.end.y > window.size.y - gap, "%s: the grid reaches the edges (%s)" % [label, box])


func _settle() -> void:
	for i in 3:
		await process_frame


func _every_screen() -> void:
	for size in SIZES:
		root.size = size
		for language in ["fr", "en", "es"]:
			MenuText.set_language(language)
			var cases := SOLO_CASES.duplicate()
			for id in MenuScreens.LIST:
				cases.append([id, {}, id])
			for case in cases:
				menu.stack().reset()
				menu.push(case[0], case[1])
				menu.finish_transitions()
				await _settle()
				var label := "%dx%d %s %s" % [size.x, size.y, language, case[2]]
				_free_of_grid(label)
				_grid_is_there(label)
				if size != SIZES[0]:
					continue
				var grid: Array[Rect2] = background.dashes()
				for control in MenuScreen.focusables(menu.stack().top()):
					control.grab_focus()
					await _settle()
					_check(background.dashes() == grid, "%s: selecting %s changes the grid" % [label, control.name])
					_free_of_grid("%s, %s selected" % [label, control.name])
	sections_done += 1


## The course of the Solo screen: a change of value leaves the grid still, and nothing is cleared on
## the right of the row, where the other rows have their value.
func _solo_values() -> void:
	root.size = SIZES[0]
	for language in ["fr", "en", "es"]:
		MenuText.set_language(language)
		for case in SOLO_CASES:
			menu.stack().reset()
			menu.push(case[0], case[1])
			menu.finish_transitions()
			await _settle()
			var row: MenuSettingRow = menu.stack().top().get_node("List/Course")
			row.grab_focus()
			await _settle()
			var grid: Array[Rect2] = background.dashes()
			for course in case[1]["courses"]:
				row.stepped.emit(1)
				await _settle()
				_free_of_grid("%s %s, %s" % [language, case[2], row.value_label])
				_check(background.dashes() == grid, "%s %s: another value changes the grid" % [language, case[2]])
			var right := Rect2(row.global_position + Vector2(MenuSettingRow.VALUE_LEFT + MenuSettingRow.VALUE_ROOM
					+ 40.0, 0.0), Vector2(200.0, row.size.y))
			_check(not background.text_areas().any(func(area: Rect2) -> bool: return area.intersects(right)),
					"%s %s: no hole on the right of the value" % [language, case[2]])
	sections_done += 1


## A screen that slides in: the grid is at once the one of the screen at its place, and stays still.
func _slide() -> void:
	root.size = SIZES[0]
	MenuText.set_language("fr")
	menu.stack().reset()
	menu.push(&"main_menu")
	menu.finish_transitions()
	await _settle()
	menu.push(&"options")
	await _settle()
	var screen: Control = menu.stack().top()
	_check(screen.offset_left != 0.0, "the screen is sliding")
	var during: Array[Rect2] = background.dashes()
	now += 100_000
	await _settle()
	_check(screen.offset_left != 0.0, "the screen is still sliding")
	_check(background.dashes() == during, "the grid does not move during the slide")
	now += 1_000_000
	await _settle()
	_check(screen.offset_left == 0.0, "the screen is at its place")
	_check(background.dashes() == during, "the grid does not change when the slide ends")
	_free_of_grid("after the slide")
	sections_done += 1


## A message that appears on an open screen clears its place, and gives it back when it goes.
func _message() -> void:
	menu.stack().reset()
	menu.push(&"duel_steam")
	menu.finish_transitions()
	await _settle()
	var before: Array[Rect2] = background.dashes()
	var screen: Control = menu.stack().top()
	screen._show_message(LONG_MESSAGE)
	await _settle()
	_check(screen.get_node("Message").get_line_count() > 1, "the message has several lines")
	_check(background.dashes().size() < before.size(), "the message clears its place")
	_free_of_grid("duel_steam with a message")
	screen._show_message("")
	await _settle()
	_check(background.dashes() == before, "the grid comes back when the message goes")
	sections_done += 1


## The language, then the window, change while a screen is open.
func _open_screen() -> void:
	for id in [&"main_menu", &"options_controls", &"duel_steam"]:
		root.size = SIZES[0]
		MenuText.set_language("fr")
		menu.stack().reset()
		menu.push(id)
		menu.finish_transitions()
		await _settle()
		var french: Array[Rect2] = background.dashes()
		for language in ["en", "es", "fr"]:
			MenuText.set_language(language)
			await _settle()
			_free_of_grid("%s, language changed to %s" % [id, language])
			_check((background.dashes() == french) == (language == "fr"), "%s: the grid follows the texts in %s" % [id, language])
		for size in SIZES + PIXEL_SIZES:
			root.size = size
			await _settle()
			_free_of_grid("%s, window changed to %s" % [id, size])
	sections_done += 1

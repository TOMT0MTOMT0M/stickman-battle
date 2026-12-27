extends SceneTree
## The two Steam screens can be read (spec 008, criteria 9, 20 and 47; spec 006, group of 2 to 8):
## the group shows how many identifiers it holds and each one in full, the help bar says what the
## keys do on the focused control, and an empty field says what to put in it.
## No display and no Steam: nothing is launched here.
## Run: godot --headless --path godot --script res://tests/menu_steam_screens_test.gd

const MenuRootScene := preload("res://menus/menu_root.tscn")
const MenuText := preload("res://menus/menu_text.gd")
const MenuTheme := preload("res://menus/menu_theme.gd")
const TEST_PATH := "user://test_menu_steam_screens.cfg"
## Base size of the interface: the whole window in 16:9 (project.godot).
const ZONE := Rect2(0, 0, 1920, 1080)
## Entry field and its caption, per screen.
const FIELDS := {&"duel_steam": "Peer", &"room_steam": "Ids"}

var failures := 0
var sections_done := 0


func _init() -> void:
	await process_frame
	root.size = Vector2i(1920, 1080)
	var settings := root.get_node("Reglages")
	settings.use_test_path(TEST_PATH)
	DirAccess.remove_absolute(TEST_PATH)
	await _group_list()
	await _group_layout()
	await _help_bar()
	await _keys_do_what_the_bar_says()
	await _paste()
	await _empty_field()
	MenuText.set_language("")
	DirAccess.remove_absolute(TEST_PATH)
	# A script error stops a section without failing it: count them.
	_check(sections_done == 6, "every section ran to its end (%d of 6)" % sections_done)
	if failures == 0:
		print("menu steam screens ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


# --- helpers ---

## Made up identifiers of 17 digits, all different.
func _ids(count: int) -> PackedStringArray:
	var out := PackedStringArray()
	for i in count:
		out.append("765611900000%05d" % (10001 + i * 1111))
	return out


## [menu, screen], opened and at rest.
func _open(id: StringName) -> Array:
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	menu.push(id)
	menu.finish_transitions()
	await process_frame
	return [menu, menu.stack().top()]


func _close(menu: Node) -> void:
	root.remove_child(menu)
	menu.free()
	await process_frame


func _key(code: Key) -> void:
	for down in [true, false]:
		var event := InputEventKey.new()
		event.keycode = code
		event.physical_keycode = code
		event.pressed = down
		Input.parse_input_event(event)
		Input.flush_buffered_events()
	await process_frame


func _pad(button: JoyButton) -> void:
	for down in [true, false]:
		var event := InputEventJoypadButton.new()
		event.button_index = button
		event.pressed = down
		Input.parse_input_event(event)
		Input.flush_buffered_events()
	await process_frame


func _type(field: LineEdit, text: String) -> void:
	field.text = text
	await process_frame
	await process_frame


func _shown_ids(screen: Control) -> Array:
	return range(1, 9).map(func(number): return screen.get_node("Players/Line%d/Id" % number).text)


func _count(screen: Control) -> String:
	return screen.get_node("Players/Count").text


## The words of the bar for a key ("Entrée"), [] if the key is not shown.
func _words(menu: Node, key: String) -> Array:
	return menu.ui_root().get_node("HelpBar").shown.filter(func(pair): return pair[0] == key) \
			.map(func(pair): return pair[1])


# --- the group list ---

func _group_list() -> void:
	var form := await _open(&"room_steam")
	var screen: Control = form[1]
	var field: LineEdit = screen.get_node("Form/Ids")
	var none: Array = range(8).map(func(_i): return "—")
	_check(_shown_ids(screen) == none and _count(screen) == screen.tr(&"ROOM_STEAM_COUNT") % [0, 8],
			"an empty list: no player (%s)" % _count(screen))
	for count in [2, 8]:
		var ids := _ids(count)
		await _type(field, ",".join(ids))
		_check(_shown_ids(screen) == Array(ids) + none.slice(count), "%d identifiers, in the order of the list (%s)"
				% [count, _shown_ids(screen)])
		_check(_count(screen) == screen.tr(&"ROOM_STEAM_COUNT") % [count, 8], "%d are counted (%s)" % [count, _count(screen)])
	# Items as typed, not judged. An empty place is shown where it is, and counted as the bridge does.
	var blank := screen.tr(&"ROOM_STEAM_IDS_BLANK")
	_check(not blank.is_empty() and blank != "ROOM_STEAM_IDS_BLANK", "an empty place has its text")
	for case in [[" 12 , abc", ["12", "abc"]], ["12,,34", ["12", blank, "34"]], ["12,34,", ["12", "34", blank]],
			[",12", [blank, "12"]], ["12, ,34", ["12", blank, "34"]], [",", [blank, blank]], ["   ", []]]:
		await _type(field, case[0])
		var places: Array = case[1]
		_check(_shown_ids(screen) == places + none.slice(places.size()), "\"%s\": every place (%s)" % [case[0], _shown_ids(screen)])
		_check(_count(screen) == screen.tr(&"ROOM_STEAM_COUNT") % [places.size(), 8], "\"%s\": counted (%s)" % [case[0], _count(screen)])
		_check(field.text == case[0], "\"%s\": the field itself is never rewritten" % case[0])
	await _type(field, ",".join(_ids(9)))
	_check(_count(screen) == screen.tr(&"ROOM_STEAM_COUNT") % [9, 8], "one too many is counted (%s)" % _count(screen))
	# After the eighth place: the empty one with its number, else how many are too many.
	var extra: String = screen.tr(&"ROOM_STEAM_IDS_EXTRA") % 8
	var beyond: Control = screen.get_node("Players/Line9")
	for case in [[_ids(9), "+1", extra], [_ids(10), "+2", extra], [_ids(8) + PackedStringArray([""]), "9", blank],
			[_ids(9) + PackedStringArray([""]), "10", blank]]:
		await _type(field, ",".join(case[0]))
		_check(beyond.visible and beyond.get_node("Number").text == case[1] and beyond.get_node("Id").text == case[2],
				"%d places: the line after the last one (%s %s)" % [case[0].size(), beyond.get_node("Number").text, beyond.get_node("Id").text])
		_check(_shown_ids(screen) == Array(case[0]).slice(0, 8), "%d places: the first eight stay" % case[0].size())
	for text in ["", ",".join(_ids(8)), ",".join(_ids(7)) + ","]:
		await _type(field, text)
		_check(not beyond.visible, "\"%s\": no line after the last place" % text)
	await _close(form[0])

	# The remembered list is there from the first picture.
	var settings := root.get_node("Reglages")
	settings.remember_group_ids(",".join(_ids(3)))
	form = await _open(&"room_steam")
	_check(_shown_ids(form[1]).slice(0, 4) == Array(_ids(3)) + ["—"], "the remembered list is shown")
	await _close(form[0])
	DirAccess.remove_absolute(TEST_PATH)
	settings.use_test_path(TEST_PATH)
	sections_done += 1


## Eight identifiers in full, inside the window, over nothing else, in the three languages.
func _group_layout() -> void:
	for code in MenuText.LANGUAGES:
		MenuText.set_language(code)
		var form := await _open(&"room_steam")
		var screen: Control = form[1]
		# Every text the column can hold: identifiers, an empty place, and the line after the last one.
		var column: Control = screen.get_node("Players")
		for text in [",".join(_ids(8)), ",".join(_ids(7)) + ",", ",".join(_ids(8)) + ",", ",".join(_ids(10))]:
			await _type(screen.get_node("Form/Ids"), text)
			var box := column.get_global_rect()
			_check(box.size.x <= 510.0, "%s: no text widens the column (%s)" % [code, box.size.x])
			_check(ZONE.encloses(box), "%s: the column is in the window (%s)" % [code, box])
			for other in ["Form", "Sub", "Title", "Message"]:
				_check(not box.intersects(screen.get_node(other).get_global_rect()),
						"%s: the column is clear of %s (%s)" % [code, other, box])
			_check(not box.intersects(form[0].ui_root().get_node("HelpBar").get_global_rect()), "%s: clear of the bar" % code)
			var labels: Array = [column.get_node("Count")]
			for number in range(1, 10):
				if column.get_node("Line%d" % number).visible:
					labels.append(column.get_node("Line%d/Id" % number))
			for label in labels:
				_check(_text_width(label) <= label.size.x and box.encloses(label.get_global_rect()),
						"%s: \"%s\" is whole (%s of %s)" % [code, label.text, _text_width(label), label.size.x])
				_check(label.get_theme_font_size("font_size") >= 28, "%s: at least the size of the captions" % code)
		await _close(form[0])
	MenuText.set_language("")
	sections_done += 1


func _text_width(label: Label) -> float:
	return label.get_theme_font("font").get_string_size(label.text, HORIZONTAL_ALIGNMENT_LEFT, -1,
			label.get_theme_font_size("font_size")).x


# --- the help bar ---

func _help_bar() -> void:
	for id in FIELDS:
		var form := await _open(id)
		var menu: Node = form[0]
		var screen: Control = form[1]
		var field: LineEdit = screen.get_node("Form/%s" % FIELDS[id])
		for text in ["", "12"]:
			await _type(field, text)
			var at := "%s, \"%s\"" % [id, text]
			field.grab_focus()
			await _key(KEY_SHIFT)
			_check(_words(menu, "Entrée") == ["SUIVANT"] and _words(menu, "Ctrl+V") == ["COLLER"], "%s: on the field, Enter goes on" % at)
			await _key(KEY_ENTER)
			_check(root.gui_get_focus_owner() == screen.get_node("Form/Launch"), "%s: Enter went to Launch" % at)
			_check(_words(menu, "Entrée") == ["VALIDER"], "%s: on Launch, Enter validates (%s)" % [at, _words(menu, "Entrée")])
			for name in ["ShowId", "Back"]:
				screen.get_node("Form/%s" % name).grab_focus()
				_check(_words(menu, "Entrée") == ["VALIDER"] and _words(menu, "Ctrl+V").is_empty()
						and _words(menu, "Gauche/Droite").is_empty(), "%s: on %s, no paste and nothing to change" % [at, name])
			screen.get_node("Form/Arena").grab_focus()
			_check(_words(menu, "Gauche/Droite") == ["CHANGER"] and _words(menu, "Ctrl+V").is_empty(), "%s: on the arena" % at)
			# The gamepad: one word for A, never two.
			field.grab_focus()
			await _pad(JOY_BUTTON_LEFT_SHOULDER)
			_check(_words(menu, "A") == ["COLLER"], "%s: on the field, A pastes (%s)" % [at, _words(menu, "A")])
			await _pad(JOY_BUTTON_DPAD_DOWN)
			await _pad(JOY_BUTTON_DPAD_DOWN)
			_check(root.gui_get_focus_owner() == screen.get_node("Form/Launch") and _words(menu, "A") == ["VALIDER"],
					"%s: on Launch, A validates (%s)" % [at, _words(menu, "A")])
		await _close(menu)
	sections_done += 1


## A field reached with the arrows (Godot does not edit it then): Enter goes on.
func _keys_do_what_the_bar_says() -> void:
	for id in FIELDS:
		var form := await _open(id)
		var screen: Control = form[1]
		var field: LineEdit = screen.get_node("Form/%s" % FIELDS[id])
		await _reach_with_arrows(screen, field, id)
		await _key(KEY_ENTER)
		_check(root.gui_get_focus_owner() == screen.get_node("Form/Launch"), "%s: one Enter leaves the field" % id)
		await _close(form[0])
	sections_done += 1


# --- the paste ---

## `text` stands for the clipboard: the player's own is never read nor written.
func _clipboard(screen: Control, text: String) -> void:
	screen.clipboard_source = func(): return text


func _ctrl_v(echo := false) -> void:
	for down in [true, false]:
		var event := InputEventKey.new()
		event.keycode = KEY_V
		event.physical_keycode = KEY_V
		event.ctrl_pressed = true
		event.pressed = down
		event.echo = echo and down
		Input.parse_input_event(event)
		Input.flush_buffered_events()
	await process_frame


func _right_click(point: Vector2) -> void:
	for down in [true, false]:
		var event := InputEventMouseButton.new()
		event.button_index = MOUSE_BUTTON_RIGHT
		event.position = root.get_final_transform() * point
		event.global_position = event.position
		event.pressed = down
		Input.parse_input_event(event)
		Input.flush_buffered_events()
	await process_frame


func _paste() -> void:
	for id in FIELDS:
		var form := await _open(id)
		var screen: Control = form[1]
		var field: LineEdit = screen.get_node("Form/%s" % FIELDS[id])
		# Reached with the arrows, already filled: the new entry replaces the old one, once.
		field.text = "111"
		await _reach_with_arrows(screen, field, id)
		_clipboard(screen, "222")
		await _ctrl_v()
		_check(field.text == "222", "%s: Ctrl+V replaces the entry (%s)" % [id, field.text])
		await _ctrl_v(true)
		await _ctrl_v()
		_check(field.text == "222", "%s: held or pressed again, never twice (%s)" % [id, field.text])
		_clipboard(screen, "")
		await _ctrl_v()
		_check(field.text == "222", "%s: an empty clipboard erases nothing (%s)" % [id, field.text])
		# Being written: at the caret, over the selection, once even when held.
		_clipboard(screen, "9")
		field.edit()
		field.deselect()
		field.caret_column = 1
		await _ctrl_v()
		await _ctrl_v(true)
		# One identifier in the duel: the whole of it. In a group, a number never joins its neighbour.
		var group: bool = id == &"room_steam"
		_check(field.text == ("2,9,22" if group else "9"), "%s: at the caret, once (%s)" % [id, field.text])
		_check(field.is_editing(), "%s: still being written" % id)
		if group:
			field.select(2, 3)
			_clipboard(screen, "8")
			await _ctrl_v()
			_check(field.text == "2,8,22", "%s: over the selection (%s)" % [id, field.text])
		field.text = ""
		for friend in _ids(3):
			_clipboard(screen, friend + "\n")
			await _ctrl_v()
		_check(field.text == (",".join(_ids(3)) if group else _ids(3)[2]), "%s: friends one by one (%s)" % [id, field.text])
		if group:
			for case in [["1,", 2, "1,9"], ["1", 0, "9,1"], ["1,2", 2, "1,9,2"], ["1,2", 1, "1,9,2"], ["1 ", 2, "1 ,9"], ["", 0, "9"]]:
				field.text = case[0]
				field.caret_column = case[1]
				_clipboard(screen, "9")
				await _ctrl_v()
				_check(field.text == case[2], "\"%s\" at %d: \"%s\" (%s)" % [case[0], case[1], case[2], field.text])
		# The gamepad, and the Paste of the right click.
		_clipboard(screen, " 333\n")
		await _pad(JOY_BUTTON_A)
		_check(field.text == "333", "%s: A replaces the entry (%s)" % [id, field.text])
		_clipboard(screen, " \n")
		await _pad(JOY_BUTTON_A)
		_check(field.text == "333", "%s: A with a blank clipboard erases nothing (%s)" % [id, field.text])
		_clipboard(screen, "444")
		await _right_click(field.get_global_rect().get_center())
		_check(field.is_menu_visible(), "%s: the right click opens the menu of the field" % id)
		field.get_menu().id_pressed.emit(LineEdit.MENU_PASTE)
		_check(field.text == ("333,444" if group else "444"), "%s: the Paste of the right click, writing (%s)" % [id, field.text])
		field.get_menu().id_pressed.emit(LineEdit.MENU_CLEAR)
		field.get_menu().hide()
		_check(field.text == "", "%s: the rest of that menu still works (%s)" % [id, field.text])
		# The same Paste on a field reached with the arrows replaces the entry, like Ctrl+V.
		field.text = "111"
		await _reach_with_arrows(screen, field, id)
		await _right_click(field.get_global_rect().get_center())
		field.get_menu().id_pressed.emit(LineEdit.MENU_PASTE)
		field.get_menu().hide()
		_check(field.text == "444", "%s: the Paste of the right click, not writing (%s)" % [id, field.text])
		# Invisible characters go away, without cutting the number; a huge text is cut.
		for code in [0x200B, 0x200E, 0x200F, 0x202A, 0x202E, 0x2060, 0xFEFF]:
			_clipboard(screen, char(code) + "12" + char(code) + "34" + char(code))
			await _pad(JOY_BUTTON_A)
			_check(field.text == "1234", "%s: U+%04X is removed (%s)" % [id, code, field.text.c_escape()])
		_clipboard(screen, "7".repeat(5_000_000))
		await _pad(JOY_BUTTON_A)
		_check(field.text.length() == 1024, "%s: a huge text is cut (%d)" % [id, field.text.length()])
		await _close(form[0])

	# A list written another way: commas, on one line, and the right places.
	var form := await _open(&"room_steam")
	var screen: Control = form[1]
	var field: LineEdit = screen.get_node("Form/Ids")
	var ids := _ids(3)
	for separator in ["\n", "\r\n", "\n\n", " ", "\t", "\u00a0", ";", "; ", ",", ", ", ",\n"]:
		var what: String = separator.c_escape()
		for pad in [false, true]:
			field.text = "111"
			await _reach_with_arrows(screen, field, &"room_steam")
			_clipboard(screen, separator.join(ids) + "\n")
			if pad:
				await _pad(JOY_BUTTON_A)
			else:
				await _ctrl_v()
			await process_frame
			var at := "\"%s\", %s" % [what, "A" if pad else "Ctrl+V"]
			_check(field.text == ",".join(ids), "%s: one line, commas (%s)" % [at, field.text.c_escape()])
			_check(_shown_ids(screen).slice(0, 4) == Array(ids) + ["—"], "%s: the column (%s)" % [at, _shown_ids(screen)])
	_clipboard(screen, "%s,,%s" % [ids[0], ids[1]])
	await _pad(JOY_BUTTON_A)
	_check(field.text == "%s,,%s" % [ids[0], ids[1]], "a missing identifier is not hidden (%s)" % field.text)
	await _close(form[0])
	sections_done += 1


func _reach_with_arrows(screen: Control, field: LineEdit, id: StringName) -> void:
	screen.get_node("Form/ShowId").grab_focus()
	await _key(KEY_DOWN)
	_check(root.gui_get_focus_owner() == field and not field.is_editing(), "%s: reached with the arrows, not edited" % id)


# --- the empty field ---

func _empty_field() -> void:
	var keys := {&"duel_steam": [&"DUEL_STEAM_PEER_EMPTY", &"DUEL_STEAM_PEER_LABEL"],
			&"room_steam": [&"ROOM_STEAM_IDS_EMPTY", &"ROOM_STEAM_IDS_LABEL"]}
	for id in FIELDS:
		var form := await _open(id)
		var screen: Control = form[1]
		var field: LineEdit = screen.get_node("Form/%s" % FIELDS[id])
		var caption: Label = screen.get_node("Form/%sCaption" % FIELDS[id])
		for code in MenuText.LANGUAGES:
			MenuText.set_language(code)
			for blank in ["", "  "]:
				await _type(field, blank)
				_check(caption.text == screen.tr(keys[id][0]) and caption.text != String(keys[id][0]),
						"%s, %s: empty, what to put in it (%s)" % [id, code, caption.text])
			_check(caption.get_theme_color("font_color") == MenuTheme.TEXT, "%s: brighter than a caption" % id)
			_check(_text_width(caption) <= 1100.0, "%s, %s: on one line of the form (%s)" % [id, code, _text_width(caption)])
			await _type(field, "12")
			_check(caption.text == screen.tr(keys[id][1]), "%s, %s: filled, the plain caption (%s)" % [id, code, caption.text])
		await _close(form[0])
	MenuText.set_language("")
	sections_done += 1

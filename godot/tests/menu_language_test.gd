extends SceneTree
## Menu languages and the flag (spec 008, task 17, criterion 39; Hugo, answers 60 and 66, series 2,
## 36 and 40): the three catalogues, the change at once (screens already in the stack included), the
## saved choice, the detected language and the order at launch (choice, noted Steam language, system
## language), the flag with keyboard, gamepad and mouse, and no text cut
## or out of the window in the three languages at 1920 x 1080 and 1280 x 800.
## The real `user://settings.cfg` is never read for a check nor written (`use_test_path`).
## Run: godot --headless --path godot --script res://tests/menu_language_test.gd

const MenuRootScene := preload("res://menus/menu_root.tscn")
const MenuScreens := preload("res://menus/menu_screens.gd")
const MenuScreen := preload("res://menus/menu_screen.gd")
const MenuText := preload("res://menus/menu_text.gd")
const MenuOptionRow := preload("res://menus/menu_option_row.gd")
const MenuTheme := preload("res://menus/menu_theme.gd")
const InputSource := preload("res://menus/input_source.gd")
const Touches := preload("res://touches.gd")
const GameSounds := preload("res://game_sounds.gd")
const Reglages := preload("res://reglages.gd")
const FAKE_GAME_SIM := "extends RefCounted\nfunc online_status(): return \"offline\"\nfunc failure_message(): return \"\"\nfunc write_report_on_exit(): return {\"message\": \"\"}\n"
const FAKE_GAME := "extends Node\nvar keys_enabled := true\n"
const TEST_PATH := "user://settings_language_test.cfg"
const ENTRIES := ["Online", "Solo", "Profile", "Pass", "Options"]
const SIZES := [Vector2i(1920, 1080), Vector2i(1280, 800)]
const ZONE := Rect2(0, 0, 1920, 1080)
const FAKE_SIM := "extends RefCounted\nfunc can_pause(): return true\n"

var failures := 0
var sections_done := 0
var settings: Node
var _mouse_pos := Vector2(5.0, 5.0)


func _init() -> void:
	await process_frame
	settings = root.get_node_or_null("Reglages")
	_check(settings != null, "the Reglages autoload is loaded")
	if settings == null:
		quit(1)
		return
	var real_exists := FileAccess.file_exists(settings.DEFAULT_PATH)
	var real_time := FileAccess.get_modified_time(settings.DEFAULT_PATH) if real_exists else 0
	_check(TranslationServer.get_locale() == "fr", "without a choice the game starts in French (%s)" % TranslationServer.get_locale())
	settings.use_test_path(TEST_PATH)
	DirAccess.remove_absolute(TEST_PATH)
	root.size = SIZES[0]
	await process_frame

	_catalogues()
	_detected_language()
	_saved_choice()
	await _launch_order()
	await _changes_at_once()
	await _flag_navigation()
	await _flag_changes_the_language()
	await _nothing_cut()

	DirAccess.remove_absolute(TEST_PATH)
	_check(FileAccess.file_exists(settings.DEFAULT_PATH) == real_exists
			and (not real_exists or FileAccess.get_modified_time(settings.DEFAULT_PATH) == real_time),
			"the real settings file was not touched")
	_check(sections_done == 8, "every part of the test ran to its end (%d of 8)" % sections_done)
	if failures == 0:
		print("menu language ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


func _text(key: StringName, code: String) -> String:
	return String(MenuText.catalogue(code).get_message(key))


# --- the catalogues ---

func _specifiers(text: String) -> Array:
	var out: Array = []
	for found in RegEx.create_from_string("%[-+0-9.]*[a-zA-Z%]").search_all(text):
		out.append(found.get_string())
	return out


func _catalogues() -> void:
	var french := MenuText.keys("fr")
	var font := ThemeDB.fallback_font
	for code in MenuText.LANGUAGES:
		_check(MenuText.keys(code) == french, "%s has the keys of the French catalogue" % code)
		_check(MenuText.catalogue(code).locale == code, "%s says its language (%s)" % [code, MenuText.catalogue(code).locale])
		for key in french:
			if not MenuText.has_key(StringName(key), code):
				continue
			var text := _text(StringName(key), code)
			_check(not text.strip_edges().is_empty(), "%s: %s is not empty" % [code, key])
			# "100 %" is not a variable: only keys the code formats hold one.
			var wanted := _specifiers(_text(StringName(key), "fr").replace(" %,", ","))
			var got := _specifiers(text.replace(" %,", ","))
			if key != "OPT_SOUND_SUB":
				_check(got == wanted, "%s: %s holds %s, French holds %s" % [code, key, got, wanted])
			for i in text.length():
				var glyph := text.unicode_at(i)
				_check(glyph == 10 or font.has_char(glyph), "%s: %s: no glyph for %s" % [code, key, text[i]])
		for i in MenuText.NAMES[code].length():
			_check(font.has_char(MenuText.NAMES[code].unicode_at(i)), "%s: the name has every glyph" % code)
	# Nothing is validated by Hugo yet: every translated text is marked (series 2, 40).
	for code in ["en", "es"]:
		var marked := MenuText.provisional_keys(code)
		marked.sort()
		_check(marked == MenuText.keys(code), "%s: every text is marked PROVISOIRE (%d of %d)" % [code, marked.size(), french.size()])
	sections_done += 1


func _detected_language() -> void:
	for pair in [["fr", "fr"], ["es", "es"], ["en", "en"], ["es_ES", "es"], ["en-GB", "en"], ["de", "en"], ["zh_CN", "en"], ["", "fr"]]:
		_check(MenuText.language_for(pair[0], "") == pair[1],
				"detected \"%s\" gives %s, got %s" % [pair[0], pair[1], MenuText.language_for(pair[0], "")])
	_check(MenuText.language_for("de", "es") == "es" and MenuText.language_for("en", "fr") == "fr",
			"the choice of the player wins over the detection")
	_check(MenuText.language_for("es", "xx") == "es", "an unknown choice is no choice")
	_check(MenuText.next_language("fr") == "en" and MenuText.next_language("en") == "es"
			and MenuText.next_language("es") == "fr", "the flag order: French, English, Spanish, French")
	sections_done += 1


# --- the saved choice ---

func _write(text: String) -> void:
	var file := FileAccess.open(TEST_PATH, FileAccess.WRITE)
	file.store_string(text)
	file.close()


func _saved_choice() -> void:
	settings.reset_values()
	settings.save_file()
	_check(not "language" in FileAccess.get_file_as_string(TEST_PATH), "no choice, nothing written")
	settings.set_language("es")
	_check(settings.language() == "es" and TranslationServer.get_locale() == "es", "a choice applies at once")
	_check("language=\"es\"" in FileAccess.get_file_as_string(TEST_PATH), "the choice is saved")
	TranslationServer.set_locale("fr")
	settings.load_file()
	_check(settings.language() == "es" and TranslationServer.get_locale() == "es", "load_file restores the choice and sets the locale")
	_check(TranslationServer.translate(&"MAIN_ONLINE") == _text(&"MAIN_ONLINE", "es"), "that locale translates the keys to Spanish")
	settings.set_language("de")
	_check(settings.language() == "es", "an unknown code changes nothing")
	settings.reset_all()
	_check(settings.language() == "es", "RESET of the options keeps the language")
	settings.reset_controls()
	_check(settings.language() == "es", "resetting the keys keeps the language")
	for bad in ["[game]\nlanguage=\"de\"\n", "[game]\nlanguage=3\n", "[game]\n", ""]:
		_write(bad)
		settings.load_file()
		_check(settings.language() == "fr" and TranslationServer.get_locale() == "fr",
				"%s: French (%s)" % [bad.c_escape(), settings.language()])
	DirAccess.remove_absolute(TEST_PATH)
	settings.set_language("en")
	settings.load_file()
	_check(settings.language() == "en", "the choice survives a reload")
	_language_and_other_values()
	settings.reset_values()
	DirAccess.remove_absolute(TEST_PATH)
	sections_done += 1


## The language and the other settings never cost each other anything.
func _language_and_other_values() -> void:
	DirAccess.remove_absolute(TEST_PATH)
	settings.reset_values()
	var jump: String = settings.binding_of(Touches.KEYBOARD, &"jump")
	var other := "key:%d" % KEY_F
	_check(other != jump and settings.set_binding(Touches.KEYBOARD, &"jump", other)["ok"], "premise: jump takes another key")
	settings.set_value(&"volume_music", 40)
	settings.set_language("es")
	settings.load_file()
	_check(settings.language() == "es" and settings.get_value(&"volume_music") == 40
			and settings.binding_of(Touches.KEYBOARD, &"jump") == other,
			"after a language change and a reload, everything is kept (%s, %s, %s)" % [settings.language(),
			settings.get_value(&"volume_music"), settings.binding_of(Touches.KEYBOARD, &"jump")])
	var saved := FileAccess.get_file_as_string(TEST_PATH)
	_check("language=\"es\"" in saved, "premise: the file holds the language")
	_write(saved.replace("language=\"es\"", "language=\"de\""))
	settings.load_file()
	_check(settings.language() == "fr" and settings.get_value(&"volume_music") == 40
			and settings.binding_of(Touches.KEYBOARD, &"jump") == other,
			"an unknown language loses no other value (%s, %s, %s)" % [settings.language(),
			settings.get_value(&"volume_music"), settings.binding_of(Touches.KEYBOARD, &"jump")])


# --- the language at launch ---

## A launch: the file holds `choice` and `noted` ("" = no line), the system speaks `system`.
func _launch(choice: String, noted: String, system: String) -> void:
	var text := "[game]\n"
	if not choice.is_empty():
		text += "language=\"%s\"\n" % choice
	if not noted.is_empty():
		text += "steam_language=\"%s\"\n" % noted
	_write(text)
	settings.system_locale = func() -> String: return system
	settings.load_file()


func _expect(wanted: String, what: String) -> void:
	_check(settings.language() == wanted and TranslationServer.get_locale() == wanted
			and GameSounds.language() == wanted, "%s: %s expected, got %s (locale %s)" % [what, wanted,
			settings.language(), TranslationServer.get_locale()])


func _launch_order() -> void:
	var real_system: Callable = settings.system_locale
	var real_steam: Callable = settings.steam_language
	_check(real_system.call() == "", "headless: the system language of the PC is not read")
	_check(real_steam.call() == SimDisplay.steam_language() and real_steam.call() == "",
			"Steam was never opened: no Steam language")
	var source := FileAccess.get_file_as_string("res://reglages.gd")
	_check("func() -> String: return SimDisplay.steam_language()" in source, "the Steam language comes from the bridge")
	_check(Reglages.system_language_for("headless") == "", "headless: no system language")
	_check(Reglages.system_language_for("Windows") == OS.get_locale() and not OS.get_locale().is_empty(),
			"with a window: the language of the system")
	for case in [[["--path", "godot", "res://tools/capture_menus.tscn"], true], [["res://tools/measure.tscn"], true],
			[["tools/capture_run.tscn"], true], [[], false], [["--script", "res://tests/menu_language_test.gd"], false],
			[["--windowed"], false]]:
		_check(Reglages.runs_a_tool(PackedStringArray(case[0])) == case[1], "%s is a tool: %s" % case)
	settings.use_test_path(TEST_PATH)
	DirAccess.remove_absolute(TEST_PATH)

	# [choice of the player, noted Steam language, system language, wanted]
	for case in [
			["", "", "fr_FR", "fr"], ["", "", "fr-CA", "fr"], ["", "", "es_419", "es"],
			["", "", "en_US", "en"], ["", "", "de_DE", "en"], ["", "", "", "fr"],
			["", "es", "fr_FR", "es"], ["", "fr", "de_DE", "fr"], ["", "en", "es_ES", "en"],
			["es", "", "de_DE", "es"], ["fr", "en", "es_ES", "fr"], ["en", "es", "fr_FR", "en"],
			["de", "es", "fr_FR", "es"], ["de", "", "es_ES", "es"], ["", "de", "es_ES", "es"],
			["", "de", "it_IT", "en"]]:
		_launch(case[0], case[1], case[2])
		_expect(case[3], "choice \"%s\", Steam \"%s\", system \"%s\"" % [case[0], case[1], case[2]])
	# No file at all: the system.
	DirAccess.remove_absolute(TEST_PATH)
	settings.system_locale = func() -> String: return "es_ES"
	settings.load_file()
	_expect("es", "no file")
	_check(not FileAccess.file_exists(TEST_PATH), "a detected language writes nothing")
	_write("[game]\nsteam_language=3\n")
	settings.load_file()
	_expect("es", "a noted language of the wrong type is ignored")

	# Unknown or missing values are not noted.
	DirAccess.remove_absolute(TEST_PATH)
	for bad in ["", "de", 3, null]:
		settings.steam_language = func(): return bad
		settings.remember_steam_language()
		_check(not FileAccess.file_exists(TEST_PATH), "Steam says %s: nothing written" % [bad])

	# Noted during a session: nothing changes until the next launch, nothing else is lost.
	var jump: String = settings.binding_of(Touches.KEYBOARD, &"jump")
	var other := "key:%d" % KEY_F
	_check(other != jump and settings.set_binding(Touches.KEYBOARD, &"jump", other)["ok"], "premise: jump takes another key")
	settings.set_value(&"volume_music", 40)
	var heard: Array = []
	var on_changed := func(key): heard.append(key)
	settings.changed.connect(on_changed)
	settings.steam_language = func() -> String: return "en"
	settings.remember_steam_language()
	_check("steam_language=\"en\"" in FileAccess.get_file_as_string(TEST_PATH), "the Steam language is noted")
	_check(not "\nlanguage=" in FileAccess.get_file_as_string(TEST_PATH), "apart from the choice of the player")
	_expect("es", "noted during the session")
	_check(heard.is_empty(), "noting says nothing (%s)" % [heard])
	settings.changed.disconnect(on_changed)
	settings.reset_all()
	settings.reset_controls()
	_expect("es", "after RESET")
	_check("steam_language=\"en\"" in FileAccess.get_file_as_string(TEST_PATH), "RESET keeps the noted language")
	settings.set_value(&"volume_music", 40)
	settings.set_binding(Touches.KEYBOARD, &"jump", other)

	# The same value writes nothing.
	var marked := FileAccess.get_file_as_string(TEST_PATH) + "; untouched\n"
	_write(marked)
	settings.remember_steam_language()
	_check(FileAccess.get_file_as_string(TEST_PATH) == marked, "the same value writes nothing")

	# The next launch.
	settings.load_file()
	_expect("en", "the next launch")
	_check(settings.get_value(&"volume_music") == 40 and settings.binding_of(Touches.KEYBOARD, &"jump") == other,
			"noting the Steam language loses no other setting")

	# The choice of the player is never overwritten.
	settings.set_language("fr")
	settings.steam_language = func() -> String: return "es"
	settings.remember_steam_language()
	_expect("fr", "Steam says Spanish after a choice")
	settings.load_file()
	_expect("fr", "the next launch after a choice")
	var saved := FileAccess.get_file_as_string(TEST_PATH)
	_check("\nlanguage=\"fr\"" in saved and "steam_language=\"es\"" in saved, "both are kept")

	# Back from a game, the menu notes it.
	var menu := await _open([])
	var fake := GDScript.new()
	fake.source_code = FAKE_GAME_SIM
	fake.reload()
	var fake_game := GDScript.new()
	fake_game.source_code = FAKE_GAME
	fake_game.reload()
	menu.game = fake_game.new()
	menu._game_host.add_child(menu.game)
	menu.sim = fake.new()
	settings.steam_language = func() -> String: return "en"
	menu.leave_game()
	_check("steam_language=\"en\"" in FileAccess.get_file_as_string(TEST_PATH), "leaving a game notes it")
	await _close(menu)

	# When the game closes, the node leaves the tree.
	var closing: Node = Reglages.new()
	root.add_child(closing)
	closing.use_test_path(TEST_PATH)
	closing.load_file()
	closing.steam_language = func() -> String: return "es"
	root.remove_child(closing)
	closing.free()
	_check("steam_language=\"es\"" in FileAccess.get_file_as_string(TEST_PATH), "closing notes it")

	_written_by_another_window()
	_unreadable_file_kept()
	_failed_write_tried_again()
	_file_created_by_the_note()

	# Tools and tests stay in French on any PC: the captures without --lang too.
	settings.system_locale = func() -> String: return "es_ES"
	settings.use_test_path(TEST_PATH)
	_expect("fr", "a test file")
	MenuText.set_language("")
	_check(MenuText.language() == "fr", "a capture without --lang is in French")

	settings.system_locale = real_system
	settings.steam_language = real_steam
	DirAccess.remove_absolute(TEST_PATH)
	settings.reset_values()
	sections_done += 1


## A second window of the game changes the file after this one has read it.
func _written_by_another_window() -> void:
	DirAccess.remove_absolute(TEST_PATH)
	_launch("en", "", "fr_FR")
	var other: Node = Reglages.new()
	other.use_test_path(TEST_PATH)
	other.load_file()
	var key := "key:%d" % KEY_F
	_check(other.set_binding(Touches.KEYBOARD, &"jump", key)["ok"], "premise: jump takes another key")
	other.set_value(&"volume_music", 30)
	other.set_language("es")
	other.free()
	settings.steam_language = func() -> String: return "fr"
	settings.remember_steam_language()
	settings.load_file()
	_check(settings.language() == "es" and settings.get_value(&"volume_music") == 30
			and settings.binding_of(Touches.KEYBOARD, &"jump") == key,
			"the changes of the other window are kept (%s, %s, %s)" % [settings.language(),
			settings.get_value(&"volume_music"), settings.binding_of(Touches.KEYBOARD, &"jump")])
	_check("steam_language=\"fr\"" in FileAccess.get_file_as_string(TEST_PATH), "and the Steam language is noted")


## A file that exists but cannot be read in full stays byte for byte.
func _unreadable_file_kept() -> void:
	var zero := "[sound]\nmaster=40\n".to_ascii_buffer()
	zero.append(0)
	var utf16 := PackedByteArray([0xFF, 0xFE])
	utf16.append_array("[sound]\nmaster=40\n".to_utf16_buffer())
	for bytes: PackedByteArray in [zero, utf16, "[sound\nmaster=40\n".to_ascii_buffer(),
			"[sound]\nmaster=40\nmusic=\"3\n".to_ascii_buffer()]:
		var file := FileAccess.open(TEST_PATH, FileAccess.WRITE)
		file.store_buffer(bytes)
		file.close()
		settings.load_file()
		settings.steam_language = func() -> String: return "en"
		settings.remember_steam_language()
		_check(FileAccess.get_file_as_bytes(TEST_PATH) == bytes, "left as it is: %s" % bytes.hex_encode())


func _failed_write_tried_again() -> void:
	var folder := "user://language_test_missing"
	var inside := folder + "/settings.cfg"
	DirAccess.remove_absolute(inside)
	DirAccess.remove_absolute(folder)
	settings.use_test_path(inside)
	settings.steam_language = func() -> String: return "es"
	settings.remember_steam_language()
	_check(not FileAccess.file_exists(inside), "premise: the write fails")
	DirAccess.make_dir_absolute(folder)
	settings.remember_steam_language()
	_check("steam_language=\"es\"" in FileAccess.get_file_as_string(inside), "tried again at the next call")
	DirAccess.remove_absolute(inside)
	DirAccess.remove_absolute(folder)
	settings.use_test_path(TEST_PATH)


## Without a file, the note creates one with this key alone: the next launch, which now has a file,
## gets the same window, vsync and frame limit as without one.
func _file_created_by_the_note() -> void:
	DirAccess.remove_absolute(TEST_PATH)
	settings.use_test_path(TEST_PATH)
	settings.steam_language = func() -> String: return "en"
	settings.remember_steam_language()
	_check(FileAccess.get_file_as_string(TEST_PATH).strip_edges() == "[game]\n\nsteam_language=\"en\"", "that key alone")
	settings.load_file()
	for key in settings.FIELDS:
		_check(settings.get_value(key) == settings.FIELDS[key][2], "%s keeps its default" % key)
	_check(settings.get_value(&"fullscreen") == (int(ProjectSettings.get_setting("display/window/size/mode", 0)) >= Window.MODE_FULLSCREEN),
			"the default window is the window of the project")
	_check(settings.get_value(&"vsync") == (int(ProjectSettings.get_setting("display/window/vsync/vsync_mode", 1)) != 0),
			"the default vsync is that of the project")
	_check(settings.get_value(&"fps_limit") == int(ProjectSettings.get_setting("application/run/max_fps", 0)),
			"the default frame limit is that of the project")


# --- the change at once ---

func _open(ids: Array) -> Node:
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	for id in ids:
		menu.push(id)
		menu.finish_transitions()
		await process_frame
	return menu


func _close(menu: Node) -> void:
	root.remove_child(menu)
	menu.free()
	await process_frame


func _screen(menu: Node, id: StringName) -> Control:
	for child in menu.ui_root().get_children():
		if child.get("screen_id") == id:
			return child
	return null


func _shown(control: Control) -> String:
	return control.atr(control.get("text"))


func _bar_words(menu: Node) -> Array:
	var out: Array = []
	for pair in menu.ui_root().get_node("HelpBar").shown:
		out.append(pair[1])
	return out


func _changes_at_once() -> void:
	settings.reset_values()
	var menu := await _open([&"main_menu", &"options", &"options_controls"])
	var main := _screen(menu, &"main_menu")
	var options := _screen(menu, &"options")
	var controls := _screen(menu, &"options_controls")
	for code in ["en", "es", "fr"]:
		settings.set_language(code)
		await process_frame
		_check(_shown(main.get_node("List/Online")) == _text(&"MAIN_ONLINE", code), "%s: a screen deep in the stack" % code)
		_check(_shown(main.get_node("Card/Row/Name")) == _text(&"MAIN_CARD_NAME", code), "%s: the card" % code)
		_check(_shown(options.get_node("List/Sound")) == _text(&"OPT_SOUND", code), "%s: the screen below" % code)
		_check(controls.rows[&"jump"].text == _text(&"CTL_JUMP", code), "%s: a row written by code" % code)
		_check(controls.rows[&"reset"].text == _text(&"CTL_RESET", code), "%s: the reset row" % code)
		_check(controls.get_node("Sub").text == _text(&"CTL_SUB_KEYBOARD", code), "%s: the subtitle written by code" % code)
		_check(controls.rows[&"jump"].value_label == _text(&"BIND_SPACE", code), "%s: a computed key name (%s)" % [code, controls.rows[&"jump"].value_label])
		_check(_bar_words(menu).has(_text(&"HELP_BACK", code)), "%s: the help bar (%s)" % [code, _bar_words(menu)])
	await _close(menu)

	menu = await _open([&"main_menu", &"options", &"options_image"])
	var image := _screen(menu, &"options_image")
	for code in ["es", "en"]:
		settings.set_language(code)
		await process_frame
		_check(image.rows[&"vsync"].text == _text(&"OPT_VSYNC", code), "%s: an option row" % code)
		_check(image.rows[&"vsync"].value_label == _text(&"OPT_ON", code), "%s: an option value" % code)
		_check(image.rows[&"fps_limit"].value_label == _text(&"OPT_FPS_NONE", code), "%s: the no limit value" % code)
	await _close(menu)

	settings.reset_values()
	menu = await _open([])
	var fake := GDScript.new()
	fake.source_code = FAKE_SIM
	fake.reload()
	menu.sim = fake.new()
	menu.push(&"in_game")
	menu.push(&"game_over", {"error": true})
	menu.push(&"duel_steam")
	menu.stack().top()._after_attempt({"steam_id": "76561190000000000"})
	menu.push(&"title")
	await process_frame
	settings.set_language("es")
	await process_frame
	_check(_screen(menu, &"in_game").get_node("Sub").text == _text(&"IN_GAME_PAUSED", "es"), "the paused subtitle")
	_check(_screen(menu, &"game_over").get_node("Card/Box/Text").text == _text(&"GAME_OVER_STOPPED_TEXT", "es"), "the stopped text")
	var duel := _screen(menu, &"duel_steam")
	_check(duel.get_node("Form/OwnId").text == _text(&"STEAM_OWN_ID", "es") % "76561190000000000", "the Steam identifier line")
	_check(duel.get_node("Form/ShowId").text == _text(&"STEAM_COPY_ID", "es"), "the copy button")
	menu.sim = null
	await _close(menu)
	settings.reset_values()
	sections_done += 1


# --- the flag ---

func _send(event: InputEvent) -> void:
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func _key(code: Key) -> void:
	for down in [true, false]:
		var e := InputEventKey.new()
		e.keycode = code
		e.physical_keycode = code
		e.pressed = down
		_send(e)
	await process_frame


func _pad(button: JoyButton) -> void:
	for down in [true, false]:
		var e := InputEventJoypadButton.new()
		e.button_index = button
		e.pressed = down
		_send(e)
	await process_frame


func _mouse_move(to: Vector2) -> void:
	var e := InputEventMouseMotion.new()
	e.position = root.get_final_transform() * to
	e.global_position = e.position
	e.relative = (to - _mouse_pos) * root.get_final_transform().get_scale()
	_mouse_pos = to
	_send(e)
	await process_frame


func _click(to: Vector2) -> void:
	await _mouse_move(to)
	for down in [true, false]:
		var e := InputEventMouseButton.new()
		e.position = root.get_final_transform() * to
		e.global_position = e.position
		e.button_index = MOUSE_BUTTON_LEFT
		e.pressed = down
		e.button_mask = MOUSE_BUTTON_MASK_LEFT if down else 0
		_send(e)
	await process_frame


func _focus() -> Control:
	return root.gui_get_focus_owner()


func _focus_name() -> String:
	return "nothing" if _focus() == null else String(_focus().name)


func _flag_navigation() -> void:
	var menu := await _open([&"main_menu"])
	var screen: Control = menu.stack().top()
	var flag: Control = screen.get_node("Flag")
	_check(_focus() == screen.get_node("List/Online"), "PLAY ONLINE keeps the initial focus")
	_check(not flag.name_label.visible, "no language name while the flag is not selected")
	var moves := {
		"arrows": [func(): await _key(KEY_RIGHT), func(): await _key(KEY_LEFT), func(): await _key(KEY_DOWN), func(): await _key(KEY_UP)],
		"zqsd": [func(): await _key(KEY_D), func(): await _key(KEY_A), func(): await _key(KEY_S), func(): await _key(KEY_W)],
		"gamepad": [func(): await _pad(JOY_BUTTON_DPAD_RIGHT), func(): await _pad(JOY_BUTTON_DPAD_LEFT),
				func(): await _pad(JOY_BUTTON_DPAD_DOWN), func(): await _pad(JOY_BUTTON_DPAD_UP)],
	}
	for kind in moves:
		var right: Callable = moves[kind][0]
		var left: Callable = moves[kind][1]
		var down: Callable = moves[kind][2]
		var up: Callable = moves[kind][3]
		for name in ENTRIES:
			var entry: Control = screen.get_node("List/" + name)
			for back in [left, down]:
				entry.grab_focus()
				await right.call()
				_check(_focus() == flag, "%s: right from %s reaches the flag (%s)" % [kind, name, _focus_name()])
				_check(flag.name_label.visible and flag.name_label.text == "Français", "%s: the name shows" % kind)
				await up.call()
				await right.call()
				_check(_focus() == flag, "%s: up and right stay on the flag" % kind)
				await back.call()
				_check(_focus() == entry, "%s: the way back returns to %s (%s)" % [kind, name, _focus_name()])
		# The five entries still wrap, without the flag.
		screen.get_node("List/Online").grab_focus()
		await up.call()
		_check(_focus() == screen.get_node("List/Options"), "%s: up from the first entry reaches the last" % kind)
		await down.call()
		_check(_focus() == screen.get_node("List/Online"), "%s: down from the last entry reaches the first" % kind)
	# Tab goes through the flag, after the last entry.
	screen.get_node("List/Options").grab_focus()
	await _key(KEY_TAB)
	_check(_focus() == flag, "Tab from the last entry reaches the flag (%s)" % _focus_name())
	await _key(KEY_TAB)
	_check(_focus() == screen.get_node("List/Online"), "Tab from the flag goes to the first entry (%s)" % _focus_name())
	await _close(menu)
	# Only the main menu has a flag (answer 66).
	for id in MenuScreens.LIST:
		var other: Control = load(MenuScreens.LIST[id]).instantiate()
		_check((other.get_node_or_null("Flag") != null) == (id == &"main_menu"), "%s: flag only on the main menu" % id)
		other.free()
	sections_done += 1


func _flag_changes_the_language() -> void:
	DirAccess.remove_absolute(TEST_PATH)
	settings.reset_values()
	var menu := await _open([&"main_menu"])
	var screen: Control = menu.stack().top()
	var flag: Control = screen.get_node("Flag")
	var heard: Array = []
	menu.sound_played.connect(func(sound): heard.append(sound))
	screen.get_node("List/Solo").grab_focus()
	await _key(KEY_RIGHT)
	heard.clear()
	await _key(KEY_ENTER)
	_check(settings.language() == "en" and flag.name_label.text == "English", "Enter: English")
	_check(_focus() == flag and menu.stack().depth() == 2, "the focus stays on the flag, no screen opens")
	_check(heard == [&"confirm"], "the confirm sound, once (%s)" % [heard])
	_check(_shown(screen.get_node("List/Solo")) == _text(&"MAIN_SOLO", "en"), "the entries are in English")
	await _pad(JOY_BUTTON_A)
	_check(settings.language() == "es" and flag.name_label.text == "Español", "A: Spanish")
	_check("language=\"es\"" in FileAccess.get_file_as_string(TEST_PATH), "the flag saves the choice")
	await _click(flag.get_global_rect().get_center())
	_check(settings.language() == "fr" and flag.name_label.text == "Français", "a click: French again")
	_check(_focus() == flag, "the click keeps the flag selected")
	# The mouse selects it, as every control.
	screen.get_node("List/Online").grab_focus()
	await _mouse_move(Vector2(1400.0, 600.0))
	await _mouse_move(flag.get_global_rect().get_center())
	_check(_focus() == flag, "hovering selects the flag")
	await _key(KEY_LEFT)
	_check(_focus() == screen.get_node("List/Online"), "after a hover, left returns to the entry left")
	await _close(menu)
	settings.reset_values()
	DirAccess.remove_absolute(TEST_PATH)
	sections_done += 1


# --- nothing cut, nothing out of the window ---

## The rectangle of a control in the 1920 x 1080 interface.
func _rect(menu: Node, control: Control) -> Rect2:
	var rect := control.get_global_rect()
	rect.position -= menu.ui_root().get_global_rect().position
	return rect


func _width(text: String, size: int, font: Font) -> float:
	return font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, size).x


func _fits(menu: Node, node: Node, label: String) -> void:
	if node is Control and node.is_visible_in_tree():
		if node is Label or node is BaseButton or node is LineEdit or node is PanelContainer or node is HBoxContainer:
			var rect := _rect(menu, node)
			_check(ZONE.grow(0.5).encloses(rect), "%s: %s is out of the window (%s)" % [label, node.name, rect])
		if node is Label and node.autowrap_mode != TextServer.AUTOWRAP_OFF:
			var lines: int = node.get_line_count()
			var shown: int = node.max_lines_visible if node.max_lines_visible > 0 else lines
			_check(lines <= shown, "%s: %s is cut (%d lines of %d)" % [label, node.name, shown, lines])
		if node is LineEdit:
			var hint := _width(node.atr(node.placeholder_text), node.get_theme_font_size("font_size"), node.get_theme_font("font"))
			_check(hint <= node.size.x - 2 * MenuTheme.MARGIN, "%s: the hint of %s is cut" % [label, node.name])
		if node is MenuOptionRow:
			_row_fits(node, label)
		elif node is Button and not node.text.is_empty():
			var wide := _width(node.atr(node.text), node.get_theme_font_size("font_size"), node.get_theme_font("font"))
			_check(wide <= node.size.x - 2 * MenuTheme.MARGIN, "%s: the text of %s is cut" % [label, node.name])
	for child in node.get_children():
		_fits(menu, child, label)


## A row draws its name on the left and its value on the right: they never meet, the value is whole.
func _row_fits(row: Button, label: String) -> void:
	var font := MenuTheme.bold_font()
	var name_end := MenuTheme.MARGIN + MenuTheme.BAR_WIDTH + _width(row.text, row.get_theme_font_size("font_size"), font)
	var value := _width(row.value_label, MenuOptionRow.VALUE_SIZE, font)
	var value_left: float
	var room: float
	if row.kind == MenuOptionRow.KIND_SLIDER:
		var track: Rect2 = row._track()
		value_left = track.position.x
		room = row.size.x - MenuOptionRow.MARGIN_RIGHT - track.end.x - 24.0
	else:
		room = MenuOptionRow.VALUE_WIDTH - 80.0
		value_left = row.size.x - MenuOptionRow.MARGIN_RIGHT - MenuOptionRow.VALUE_WIDTH
	_check(name_end <= value_left, "%s: the name of %s runs into its value (%d > %d)" % [label, row.name, name_end, value_left])
	_check(value <= room, "%s: the value of %s is cut (%s: %d > %d)" % [label, row.name, row.value_label, value, room])


## Every focusable control of the top screen selected in turn (the selected one is bigger).
func _walk_fits(menu: Node, label: String) -> void:
	var screen: Control = menu.stack().top()
	for control in MenuScreen.focusables(screen):
		control.grab_focus()
		await process_frame
		await process_frame
		_fits(menu, menu.ui_root(), "%s, %s selected" % [label, control.name])


func _bar_fits(menu: Node, label: String) -> void:
	for device in [&"keyboard_mouse", &"gamepad"]:
		var source: Node = menu.get_node("InputSource")
		source.last = device
		source.changed.emit(device)
		await process_frame
		await process_frame
		_fits(menu, menu.ui_root(), "%s, %s bar" % [label, device])


## The longest of the messages the code writes, in the current language.
func _messages_fit(menu: Node, id: StringName, code: String, label: String) -> void:
	var screen: Control = menu.stack().top()
	var longest := func(keys: Array) -> String:
		var out := ""
		for key in keys:
			var text := _text(key, code)
			if text.length() > out.length():
				out = text
		return out
	var lines: Array = []
	if id == &"options_controls":
		var action: String = longest.call([&"CTL_LEFT", &"CTL_RIGHT", &"CTL_UP", &"CTL_DOWN", &"CTL_JUMP",
				&"CTL_ACTION", &"CTL_DASH", &"CTL_PARRY", &"CTL_PAUSE"])
		var key_name: String = longest.call([&"BIND_BACKSPACE", &"BIND_LEFT", &"BIND_CLICK_LEFT", &"BIND_CLICK_RIGHT",
				&"BIND_MENU_KEY", &"BIND_PAD_TOUCHPAD"])
		for key in [&"CTL_WAIT", &"CTL_WAIT_PAUSE"]:
			lines.append(_text(key, code) % [action, _text(&"BIND_ESCAPE", code)])
		for key in [&"CTL_WAIT_GAMEPAD", &"CTL_WAIT_PAUSE_GAMEPAD"]:
			lines.append(_text(key, code) % [action, _text(&"BIND_PS_OPTIONS", code)])
		lines.append(_text(&"CTL_SWAPPED", code) % [action, key_name, action, key_name])
		lines.append(_text(&"CTL_HELD", code) % [action, key_name, action, key_name])
		for key in [&"CTL_REFUSED_RESERVED", &"CTL_REFUSED_RESTART"]:
			lines.append(_text(key, code) % key_name)
		for key in [&"CTL_REFUSED_WHEEL", &"CTL_REFUSED_UNKNOWN", &"CTL_RESET_DONE"]:
			lines.append(_text(key, code))
	elif id == &"options":
		lines.append(_text(&"OPT_RESET_DONE", code))
	elif id in [&"duel_steam", &"room_steam"]:
		screen._after_attempt({"steam_id": "76561190000000000"})
		lines.append(_text(&"STEAM_COPIED", code))
	for line in lines:
		screen._show_message(line)
		await process_frame
		await process_frame
		_fits(menu, menu.ui_root(), "%s, message \"%s\"" % [label, line])


func _nothing_cut() -> void:
	for size in SIZES:
		root.size = size
		await process_frame
		for code in MenuText.LANGUAGES:
			settings.reset_values()
			settings.set_language(code)
			for id in MenuScreens.LIST:
				var menu := await _open([])
				if id != MenuScreens.ROOT:
					menu.push(id, {"error": true} if id == &"game_over" else {})
					menu.finish_transitions()
				await process_frame
				await process_frame
				var label := "%s %s %dx%d" % [id, code, size.x, size.y]
				_check(menu.stack().ids()[-1] == id, "%s opens" % label)
				_fits(menu, menu.ui_root(), label)
				await _walk_fits(menu, label)
				await _bar_fits(menu, label)
				await _messages_fit(menu, id, code, label)
				if id == &"coming_soon":
					for section in ["MAIN_SOLO", "MAIN_PROFILE", "MAIN_PASS"]:
						menu.push(id, {"section": section})
						menu.finish_transitions()
						await process_frame
						await process_frame
						_fits(menu, menu.ui_root(), "%s %s" % [label, section])
				await _close(menu)
	root.size = SIZES[0]
	settings.reset_values()
	DirAccess.remove_absolute(TEST_PATH)
	sections_done += 1

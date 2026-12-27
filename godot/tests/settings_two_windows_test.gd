extends SceneTree
## Two windows of the game on one PC share `settings.cfg` (spec 008, task 18; ADR 0020): a write
## starts from the file on disk and changes only what this window changed. Two settings nodes on one
## test file stand for the two windows. No display, never the real `user://settings.cfg`.
## Run: godot --headless --path godot --script res://tests/settings_two_windows_test.gd

const Reglages := preload("res://reglages.gd")
const Touches := preload("res://touches.gd")
const TEST_PATH := "user://settings_two_windows_test.cfg"
const MISSING_FOLDER := "user://two_windows_test_missing"
const SECTIONS := 21

var failures := 0
var sections_done := 0
var _windows: Array[Node] = []


func _init() -> void:
	await process_frame
	_language_and_volume()
	_key_and_dead_zone()
	_keys_of_one_device()
	_reset_against_the_other()
	_same_setting_on_both_sides()
	_file_deleted_meanwhile()
	_damaged_file()
	_failed_then_successful_write()
	_launch_argument_never_written()
	_format_unchanged()
	_steam_entries()
	_file_of_a_newer_version()
	_failed_write_is_tried_again()
	await _failed_write_is_tried_when_the_game_closes()
	_interrupted_write()
	_lines_not_understood()
	_damaged_lines()
	_keys_of_a_later_version()
	_file_held_at_launch()
	_file_held_later()
	_write_that_fails_half_way()
	_close_windows()
	DirAccess.remove_absolute(TEST_PATH)
	_check(sections_done == SECTIONS, "every part of the test ran to its end (%d of %d)" % [sections_done, SECTIONS])
	if failures == 0:
		print("settings two windows ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		failures += 1
		printerr("FAIL ", what)


## A window of the game: it reads the file as it is when it starts.
func _window(test_path := TEST_PATH) -> Node:
	var window: Node = Reglages.new()
	window.use_test_path(test_path)
	window.load_file()
	_windows.append(window)
	return window


func _close_windows() -> void:
	for window in _windows:
		window.free()
	_windows.clear()


## A file holding every default, then two windows started on it.
func _two_windows() -> Array[Node]:
	_close_windows()
	DirAccess.remove_absolute(TEST_PATH)
	_window().reset_all()
	return [_window(), _window()]


## What a window started now would read.
func _next_launch() -> Node:
	return _window()


func _text() -> String:
	return FileAccess.get_file_as_bytes(TEST_PATH).get_string_from_ascii()


func _write(text: String) -> void:
	var file := FileAccess.open(TEST_PATH, FileAccess.WRITE)
	file.store_string(text)
	file.close()


## The keys on disk, as written: every action present, no key twice.
func _sound_keys(what: String) -> void:
	var file := ConfigFile.new()
	_check(file.load(TEST_PATH) == OK, what + ": the file loads")
	for device in Touches.ACTIONS:
		var used := {}
		for action in Touches.ACTIONS[device]:
			_check(file.has_section_key(device, action), "%s: %s has a key on the %s" % [what, action, device])
			var binding = file.get_value(device, action, "")
			_check(not used.has(binding), "%s: %s is on one action only (%s)" % [what, binding, device])
			used[binding] = true


func _language_and_volume() -> void:
	var w := _two_windows()
	w[1].set_language("es")
	w[0].set_value(&"volume_music", 40)
	var after := _next_launch()
	_check(after.language() == "es" and after.get_value(&"volume_music") == 40,
			"a volume change keeps the other window's language (%s, %s)" % [after.language(), after.get_value(&"volume_music")])
	w[1].set_language("en")
	after = _next_launch()
	_check(after.language() == "en" and after.get_value(&"volume_music") == 40, "and the other way round")
	_check(w[0].get_value(&"volume_music") == 40 and w[1].get_value(&"volume_music") == 100,
			"a window does not apply the other's changes while it runs")
	w[1].steam_language = func() -> String: return "es"
	w[1].remember_steam_language()
	w[0].set_value(&"show_fps", true)
	_check("steam_language=\"es\"" in _text(), "the noted Steam language of the other window is kept")
	sections_done += 1


func _key_and_dead_zone() -> void:
	var w := _two_windows()
	_check(w[1].set_binding("keyboard", &"jump", "key:69")["ok"], "premise: jump on E")
	w[0].set_dead_zone(40)
	w[1].set_move("dpad")
	var after := _next_launch()
	_check(after.binding_of("keyboard", &"jump") == "key:69" and after.dead_zone() == 40 and after.move() == "dpad",
			"key, dead zone and move are all kept (%s, %s, %s)" % [after.binding_of("keyboard", &"jump"), after.dead_zone(), after.move()])
	sections_done += 1


## The keys of one device are one block: a swap touches several lines.
func _keys_of_one_device() -> void:
	var w := _two_windows()
	_check(w[1].set_binding("keyboard", &"jump", "key:65")["other"] == &"left", "premise: B swaps jump and left")
	w[0].set_value(&"volume_music", 40)
	_check(_next_launch().bindings("keyboard") == w[1].bindings("keyboard"), "a volume change keeps the swap")
	_check(w[0].set_binding("keyboard", &"parry", "key:32")["ok"], "premise: A takes space, which B moved to left")
	_sound_keys("swap against another key")
	_check(_next_launch().bindings("keyboard") == w[0].bindings("keyboard"),
			"the keyboard is one block: the last window to change it wins")
	w = _two_windows()
	w[1].set_binding("gamepad", &"parry", "button:0")
	w[0].set_binding("keyboard", &"jump", "key:69")
	var after := _next_launch()
	_check(after.bindings("gamepad") == w[1].bindings("gamepad") and after.bindings("keyboard") == w[0].bindings("keyboard"),
			"the two devices are separate blocks")
	_sound_keys("one device each")
	sections_done += 1


func _reset_against_the_other() -> void:
	var w := _two_windows()
	w[1].set_value(&"volume_music", 20)
	w[1].set_binding("keyboard", &"jump", "key:69")
	w[1].set_dead_zone(40)
	w[1].set_language("es")
	w[1].steam_language = func() -> String: return "en"
	w[1].remember_steam_language()
	w[0].reset_all()
	var after := _next_launch()
	_check(after.get_value(&"volume_music") == 100, "RESET of the options writes the default, over the other's value")
	_check(after.binding_of("keyboard", &"jump") == "key:69" and after.dead_zone() == 40, "it keeps the other's keys")
	_check(after.language() == "es" and "steam_language=\"en\"" in _text(), "and both languages")
	w = _two_windows()
	w[1].set_value(&"volume_music", 20)
	w[1].set_binding("keyboard", &"jump", "key:69")
	w[1].set_binding("gamepad", &"parry", "button:0")
	w[1].set_move("dpad")
	w[1].set_dead_zone(40)
	w[1].set_language("es")
	w[1].steam_language = func() -> String: return "en"
	w[1].remember_steam_language()
	w[0].reset_controls()
	after = _next_launch()
	_check(after.bindings("keyboard") == Touches.defaults("keyboard") and after.bindings("gamepad") == Touches.defaults("gamepad")
			and after.move() == "left_stick" and after.dead_zone() == 25, "RESET of the keys writes every default of the page")
	_check(after.get_value(&"volume_music") == 20 and after.language() == "es" and "steam_language=\"en\"" in _text(),
			"and nothing else")
	sections_done += 1


func _same_setting_on_both_sides() -> void:
	var w := _two_windows()
	w[0].set_value(&"volume_music", 20)
	w[1].set_value(&"volume_music", 70)
	_check(_next_launch().get_value(&"volume_music") == 70, "the last write wins")
	w[0].set_language("es")
	_check(_next_launch().get_value(&"volume_music") == 70, "a value already written is not written again")
	w[0].set_value(&"volume_music", 30)
	_check(_next_launch().get_value(&"volume_music") == 30, "a new change is")
	sections_done += 1


func _file_deleted_meanwhile() -> void:
	var w := _two_windows()
	w[0].set_value(&"volume_music", 20)
	w[0].set_binding("keyboard", &"jump", "key:69")
	w[0].set_language("es")
	DirAccess.remove_absolute(TEST_PATH)
	w[0].set_value(&"show_fps", true)
	var after := _next_launch()
	_check(after.get_value(&"volume_music") == 20 and after.get_value(&"show_fps") and after.language() == "es"
			and after.binding_of("keyboard", &"jump") == "key:69", "no file any more: the window writes all it has")
	sections_done += 1


func _damaged_file() -> void:
	var w := _two_windows()
	w[1].set_value(&"volume_effects", 30)
	w[1].set_language("es")
	_write(_text().replace("music=100", "music=\"3"))
	w[0].set_value(&"volume_master", 50)
	_check(w[0].looks_valid(_text()), "a damaged file is sound again after a change")
	var after := _next_launch()
	_check(after.get_value(&"volume_master") == 50 and after.get_value(&"volume_effects") == 30 and after.language() == "es"
			and after.get_value(&"volume_music") == 100, "its readable lines are kept")
	# Readable lines that would put two actions on one key: the window's own block is written.
	w = _two_windows()
	_write("[keyboard]\njump=\"key:65\"\n[gamepad\n")
	w[0].set_value(&"volume_master", 50)
	_sound_keys("readable lines that clash")
	_check(_next_launch().bindings("keyboard") == Touches.defaults("keyboard"), "the window's keys then")
	w = _two_windows()
	w[0].set_binding("keyboard", &"jump", "key:69")
	var file := FileAccess.open(TEST_PATH, FileAccess.WRITE)
	file.store_buffer(PackedByteArray([0, 1, 255]))
	file.close()
	w[0].set_value(&"volume_master", 50)
	after = _next_launch()
	_check(after.get_value(&"volume_master") == 50 and after.binding_of("keyboard", &"jump") == "key:69",
			"a binary file is rewritten from the window")
	sections_done += 1


func _failed_then_successful_write() -> void:
	_close_windows()
	var inside := MISSING_FOLDER + "/settings.cfg"
	DirAccess.remove_absolute(inside)
	DirAccess.remove_absolute(MISSING_FOLDER)
	var w := _window(inside)
	w.set_value(&"volume_music", 20)
	_check(not FileAccess.file_exists(inside), "premise: the write fails")
	DirAccess.make_dir_absolute(MISSING_FOLDER)
	var other := _window(inside)
	other.set_language("es")
	w.set_value(&"show_fps", true)
	var after := _window(inside)
	_check(after.get_value(&"volume_music") == 20 and after.get_value(&"show_fps") and after.language() == "es",
			"the value of the failed write goes with the next one (%s, %s, %s)" % [after.get_value(&"volume_music"),
			after.get_value(&"show_fps"), after.language()])
	DirAccess.remove_absolute(inside)
	DirAccess.remove_absolute(MISSING_FOLDER)
	sections_done += 1


func _launch_argument_never_written() -> void:
	var w := _two_windows()
	var actual := {"fullscreen": false, "vsync": false, "fps_limit": 30}
	w[0].start_with(PackedStringArray(["--windowed", "--disable-vsync", "--max-fps=30"]), true, actual)
	w[1].set_value(&"volume_music", 20)
	w[0].set_value(&"volume_effects", 30)
	var file := ConfigFile.new()
	file.load(TEST_PATH)
	_check(file.get_value("image", "fullscreen") == true and file.get_value("image", "vsync") == true
			and file.get_value("image", "fps_limit") == 0, "imposed values are not written")
	DirAccess.remove_absolute(TEST_PATH)
	w[0].set_value(&"volume_effects", 40)
	file = ConfigFile.new()
	file.load(TEST_PATH)
	_check(file.get_value("image", "fullscreen") == true and file.get_value("image", "vsync") == true
			and file.get_value("image", "fps_limit") == 0, "not even into a new file")
	sections_done += 1


func _format_unchanged() -> void:
	var w := _two_windows()
	w[1].set_value(&"resolution", Vector2i(1280, 800))
	w[1].set_binding("keyboard", &"jump", "key:69")
	w[1].set_language("es")
	w[1].steam_language = func() -> String: return "en"
	w[1].remember_steam_language()
	var before := _text()
	_check(w[0].save_file() and _text() == before, "a write with nothing to change leaves the file byte for byte:\n%s\n%s" % [before, _text()])
	w[0].set_value(&"volume_music", 20)
	_check(_text() == before.replace("music=100", "music=20"), "a change alters its line alone:\n%s" % _text())
	var headers := Array(_text().split("\n")).filter(func(line): return line.begins_with("["))
	_check(headers == ["[file]", "[sound]", "[image]", "[keyboard]", "[gamepad]", "[game]"], "the sections keep their order: %s" % [headers])
	# A key this build does not know stays.
	_write(_text().replace("[sound]\n", "[sound]\n\nlater=3\n"))
	w[0].set_value(&"volume_music", 30)
	_check("later=3" in _text(), "an unknown key is kept")
	sections_done += 1


## Made up identifiers only.
func _steam_entries() -> void:
	var w := _two_windows()
	w[1].remember_duel_peer("11111111111111111")
	w[0].set_value(&"volume_music", 40)
	w[0].remember_group_ids("22222222222222222")
	var after := _next_launch()
	_check(after.duel_peer() == "11111111111111111" and after.group_ids() == "22222222222222222"
			and after.get_value(&"volume_music") == 40, "each window keeps the other's Steam entry")
	w[0].remember_duel_peer("33333333333333333")
	w[1].remember_duel_peer("11111111111111111")
	_check(_next_launch().duel_peer() == "11111111111111111", "the last accepted entry wins, even an unchanged one")
	sections_done += 1


## An older build started on the file of a newer one: the version number never goes down, and what
## the player does not change here stays as the newer build wrote it, understood or not.
func _file_of_a_newer_version() -> void:
	var newer := "[file]\n\nversion=3\n\n[sound]\n\nmaster=250\nmusic=40\nlater=3\n\n[keyboard]\n\njump=\"pedal:7\"\nparry=\"key:71\"\n\n[future]\n\nname=\"x\"\n"
	_close_windows()
	_write(newer)
	var w := _window()
	_check(w.get_value(&"volume_master") == 100 and w.get_value(&"volume_music") == 40, "premise: read as this build can")
	w.set_value(&"volume_music", 20)
	w.set_language("es")
	var file := ConfigFile.new()
	_check(file.load(TEST_PATH) == OK and file.get_value("file", "version") == 3, "the newer version number stays:\n%s" % _text())
	_check(file.get_value("sound", "music") == 20 and file.get_value("game", "language") == "es", "the changes made here are written")
	_check(file.get_value("sound", "master") == 250 and file.get_value("keyboard", "jump") == "pedal:7"
			and file.get_value("keyboard", "parry") == "key:71", "values this build refuses are left alone:\n%s" % _text())
	_check(file.get_value("sound", "later") == 3 and file.get_value("future", "name") == "x", "unknown lines too")
	_check(w.set_binding("keyboard", &"jump", "key:69")["ok"], "premise: jump on E")
	_check("version=3" in _text() and _next_launch().binding_of("keyboard", &"jump") == "key:69", "a key chosen here is written")
	for bad in ["\"new\"", "true", "-4", "0"]:
		_write("[file]\nversion=%s\n[sound]\nmusic=40\n" % bad)
		_window().set_value(&"volume_master", 50)
		_check("version=1\n" in _text() and "music=40" in _text(), "version %s is not a newer one:\n%s" % [bad, _text()])
	sections_done += 1


## A folder where the settings node writes its new file: every write fails.
func _block_writes(blocked: bool) -> void:
	if blocked:
		DirAccess.make_dir_absolute(TEST_PATH + ".tmp")
	else:
		DirAccess.remove_absolute(TEST_PATH + ".tmp")


func _music_on_disk() -> int:
	var file := ConfigFile.new()
	return file.get_value("sound", "music", -1) if file.load(TEST_PATH) == OK else -1


## A failed write goes again by itself: back in the window, back from a game. The file on disk is
## untouched meanwhile.
func _failed_write_is_tried_again() -> void:
	var moments := {
		"back in the window": func(w: Node): w.notification(NOTIFICATION_APPLICATION_FOCUS_IN),
		"back from a game": func(w: Node): w.remember_steam_language(),
	}
	for moment in moments:
		var w: Node = _two_windows()[0]
		w.steam_language = func() -> String: return ""
		var before := _text()
		_block_writes(true)
		w.set_value(&"volume_music", 20)
		moments[moment].call(w)
		_check(_text() == before and w.get_value(&"volume_music") == 20,
				"%s: a write that keeps failing changes nothing on disk, and the game goes on" % moment)
		_block_writes(false)
		moments[moment].call(w)
		_check(_music_on_disk() == 20, "%s: the failed write goes again (%d)" % [moment, _music_on_disk()])
		# Nothing left to write: the other window's change is not overwritten.
		_window().set_value(&"volume_music", 70)
		moments[moment].call(w)
		_check(_music_on_disk() == 70, "%s: once written, nothing is written again" % moment)
	sections_done += 1


## Leaving the tree is what closing the game does to the autoload.
func _failed_write_is_tried_when_the_game_closes() -> void:
	_two_windows()
	for blocked in [true, false]:
		var w: Node = Reglages.new()
		root.add_child(w)
		await process_frame
		w.use_test_path(TEST_PATH)
		w.load_file()
		w.steam_language = func() -> String: return ""
		_block_writes(true)
		w.set_value(&"volume_music", 20)
		_block_writes(blocked)
		root.remove_child(w)
		w.free()
		_check(_music_on_disk() == (100 if blocked else 20), "closing: one last try, blocked %s (%d)" % [blocked, _music_on_disk()])
	_block_writes(false)
	sections_done += 1


func _interrupted_write() -> void:
	var beside := TEST_PATH + ".tmp"
	var w := _two_windows()
	w[0].set_value(&"volume_music", 20)
	_check(not FileAccess.file_exists(beside), "nothing is left beside the file")
	# Stopped while writing the new file: the old one is whole, and the next write goes through.
	var half := FileAccess.open(beside, FileAccess.WRITE)
	half.store_string("[sound]\nmus")
	half.close()
	_check(_next_launch().get_value(&"volume_music") == 20, "a half written file beside is not read")
	w[0].set_value(&"show_fps", true)
	_check(_music_on_disk() == 20 and not FileAccess.file_exists(beside), "and does not stop the next write")
	# Stopped while the new file takes the place of the old one: the old one, put aside, is back.
	var aside := TEST_PATH + ".old"
	for by_reading in [true, false]:
		w = _two_windows()
		w[1].set_value(&"volume_music", 20)
		DirAccess.rename_absolute(TEST_PATH, aside)
		half = FileAccess.open(beside, FileAccess.WRITE)
		half.store_string("[sound]\nmusic=3")
		half.close()
		if not by_reading:
			w[0].set_value(&"show_fps", true)
		_check(_next_launch().get_value(&"volume_music") == 20 and not FileAccess.file_exists(aside),
				"only the old file is left: it is used, by reading %s" % by_reading)
	# Stopped just after: the new file is in place, the old one goes.
	DirAccess.copy_absolute(TEST_PATH, aside)
	w[0].set_value(&"volume_music", 60)
	_check(_next_launch().get_value(&"volume_music") == 60 and not FileAccess.file_exists(aside), "an old file never wins over the one in place")
	# The player deleted the file: what a stopped write left beside, cut or whole, does not replace it.
	for left in ["[sound]\nmusic=5", _text()]:
		DirAccess.remove_absolute(TEST_PATH)
		half = FileAccess.open(beside, FileAccess.WRITE)
		half.store_string(left)
		half.close()
		_check(_next_launch().get_value(&"volume_music") == 100 and not FileAccess.file_exists(TEST_PATH),
				"a deleted file stays deleted")
	DirAccess.remove_absolute(beside)
	sections_done += 1


## The lines of the file as bytes in hexadecimal, so that an accent of any encoding compares.
func _hex_lines() -> PackedStringArray:
	return FileAccess.get_file_as_bytes(TEST_PATH).hex_encode().replace("0a", "0a|").split("|", false)


## What a later version may write: this one copies it byte for byte, in its section, and never takes
## it for a setting of its own.
func _lines_not_understood() -> void:
	var later := {
		"[sound]": ["x=1e-05", "Vol 2=[1, 2]", "recent=[\"a\", \"b\"]", "\"a=b\"=3", "place=Vector2(1, 2) ; here"],
		"[image]": ["map={\n\"vsync\": 1,\n\"b\": [\"}\"]\n}", "note=\"two\nshow_fps=true\n[sound]\nmusic=5\nlines \\\" \"", "; a comment = 3"],
		"[slot_2]": ["name=\"Zoé\"", "music=70", "short=&\"b\""],
		"[Sect.A/b 3]": ["empty=\"\"", "typed=Array[int]([1, 2])"],
	}
	_close_windows()
	var text := ""
	for title in later:
		text += "%s\n\n" % title + "\n".join(later[title]) + "\n\n"
	_write(text.replace("[sound]\n\n", "[sound]\n\nmusic=40\n"))
	var bytes := FileAccess.get_file_as_bytes(TEST_PATH)
	# The same accent in Latin-1: no valid UTF-8, kept too.
	bytes.append_array("[old]\nname=\"Zo".to_ascii_buffer() + PackedByteArray([0xE9]) + "\"\r\n".to_ascii_buffer())
	var file := FileAccess.open(TEST_PATH, FileAccess.WRITE)
	file.store_buffer(bytes)
	file.close()
	var before := _hex_lines()
	var w := _window()
	_check(w.get_value(&"volume_music") == 40 and not w.get_value(&"show_fps"), "a line inside a value is not a setting")
	w.set_value(&"volume_music", 20)
	w.remember_duel_peer("11111111111111111")
	w.steam_language = func() -> String: return "en"
	w.remember_steam_language()
	var after := _hex_lines()
	var lost: Array = []
	var at := 0
	for line in before:
		if line == "music=40\n".to_ascii_buffer().hex_encode():
			continue
		var found := after.find(line, at)
		if found < 0:
			lost.append(line.hex_decode().get_string_from_ascii())
		else:
			at = found + 1
	_check(lost.is_empty(), "every line is copied byte for byte, in order: lost %s\n%s" % [lost, _text()])
	_check("[sound]\n\nmusic=20\n" in _text(), "the setting changes on its own line")
	_check("steam_language=\"en\"" in _text(), "the Steam language is noted in such a file")
	_check(_next_launch().get_value(&"volume_music") == 20 and _next_launch().duel_peer() == "11111111111111111", "and read back")
	# No growth.
	var size := after.size()
	for volume in [30, 40, 50]:
		w.set_value(&"volume_music", volume)
	_check(_hex_lines().size() == size, "writing again adds no line (%d, %d)" % [size, _hex_lines().size()])
	sections_done += 1


## A line cut or never closed: it neither stops the writes nor makes the file grow, and takes no
## other line with it.
func _damaged_lines() -> void:
	for bad in ["later=\"cut", "later=[1, 2", "later=", "later", "later=1)", "later=\"a\"b", "=3", "[slot", "music=\"3", "map={\"a\": \"b}"]:
		_close_windows()
		_write("[sound]\n\nmaster=50\n\n[image]\n\nshow_fps=true\nvsync=false\n\n[game]\n\nlanguage=\"es\"\nkept=[1]\n%s\n[steam]\n\nduel_peer=\"111\"\n" % bad)
		var w := _window()
		_check(w.get_value(&"volume_master") == 50 and w.get_value(&"show_fps") and not w.get_value(&"vsync")
				and w.language() == "es" and w.duel_peer() == "111", "%s: the other lines are read" % bad)
		w.set_value(&"volume_music", 20)
		var size := _hex_lines().size()
		_check(_music_on_disk() == 20 and "kept=[1]" in _text(), "%s: the write goes through:\n%s" % [bad, _text()])
		w.set_value(&"volume_music", 30)
		w.set_value(&"volume_music", 40)
		_check(_music_on_disk() == 40 and _hex_lines().size() == size, "%s: the file does not grow" % bad)
	sections_done += 1


## A key this version refuses and a later one allows, in a file of any version number: only the
## actions the player changes here are written.
func _keys_of_a_later_version() -> void:
	var later := {"jump": "\"pedal:7\"", "action": "[\"mouse:1\", \"key:80\"]", "parry": "\"mouse:4\"", "dash_2": "\"key:81\"",
			"left": "\"key:70\"", "right": "\"key:70\""}
	for version in [1, 3]:
		_close_windows()
		_write("[file]\n\nversion=%d\n\n[keyboard]\n\n%s\n" % [version,
				"\n".join(later.keys().map(func(name): return "%s=%s" % [name, later[name]]))])
		var w := _window()
		_check(Touches.repair("keyboard", w.bindings("keyboard")) == w.bindings("keyboard"), "version %d: a valid table in memory" % version)
		_check(w.set_binding("keyboard", &"defense", "key:69")["ok"], "premise: defense on E")
		var text := _text()
		_check("defense=\"key:69\"\n" in text, "version %d: the changed action is written" % version)
		for name in later:
			_check("\n%s=%s\n" % [name, later[name]] in text, "version %d: %s stays as it was:\n%s" % [version, name, text])
		_check(_next_launch().bindings("keyboard") == w.bindings("keyboard"), "version %d: the next launch has the same keys" % version)
		# The player takes a key that lines of the file hold: those give it up, the others stay.
		w.set_binding("keyboard", &"defense", "key:70")
		var held := Array(_text().split("\n")).filter(func(line): return line.ends_with("=\"key:70\""))
		_check(held == ["defense=\"key:70\""], "version %d: one action on the key taken here (%s)" % [version, held])
		_check("\njump=\"pedal:7\"\n" in _text() and "\nparry=\"mouse:4\"\n" in _text(), "version %d: the rest stays" % version)
		_check(_next_launch().bindings("keyboard") == w.bindings("keyboard"), "version %d: the same keys again" % version)
	# Two windows, two actions: both changes stay.
	var w := _two_windows()
	w[1].set_binding("keyboard", &"jump", "key:69")
	w[0].set_binding("keyboard", &"parry", "key:71")
	_check(_next_launch().binding_of("keyboard", &"jump") == "key:69" and _next_launch().binding_of("keyboard", &"parry") == "key:71",
			"two windows changed one key each: both are kept")
	sections_done += 1


## Another program holds the settings file: it exists and does not open.
func _hold(w: Node, held: bool) -> void:
	w.open_file = func(file_path: String, mode: int) -> FileAccess:
		return null if held and file_path == TEST_PATH and mode == FileAccess.READ else FileAccess.open(file_path, mode)


## The player's file, with two keys, a volume and a language of their own.
func _personal_file() -> void:
	var w: Node = _two_windows()[0]
	w.set_binding("keyboard", &"jump", "key:69")
	w.set_binding("keyboard", &"parry", "key:71")
	w.set_value(&"volume_music", 40)
	w.set_language("es")
	w.set_dead_zone(40)


func _held_window() -> Node:
	var w: Node = Reglages.new()
	w.use_test_path(TEST_PATH)
	_windows.append(w)
	_hold(w, true)
	w.load_file()
	return w


func _file_held_at_launch() -> void:
	# Read again by itself, and told.
	_personal_file()
	var before := _text()
	var w := _held_window()
	_check(w.get_value(&"volume_music") == 100 and w.is_processing(), "premise: the defaults, for want of a file")
	var told: Array = []
	w.changed.connect(func(key): told.append(key))
	w._process(5.0)
	_check(told.is_empty() and w.is_processing(), "still held: nothing yet")
	_hold(w, false)
	w._process(5.0)
	_check(w.get_value(&"volume_music") == 40 and w.binding_of("keyboard", &"jump") == "key:69" and w.dead_zone() == 40
			and w.language() == "es", "let go: the player's settings are there")
	_check(told == [&"language", &"volume_music", &"bindings", &"dead_zone"] and not w.is_processing(), "told once, and no more reading (%s)" % [told])
	_check(_text() == before, "reading writes nothing")
	# Changes made while it is held, then one that finds it free.
	w = _held_window()
	w.set_binding("keyboard", &"action", "key:71")
	w.set_value(&"volume_effects", 30)
	_check(_text() == before, "held: nothing is written")
	_hold(w, false)
	w.set_binding("keyboard", &"up", "key:73")
	var after := _next_launch()
	_check(after.binding_of("keyboard", &"jump") == "key:69" and after.binding_of("keyboard", &"action") == "key:71"
			and after.binding_of("keyboard", &"up") == "key:73", "the saved keys and the changed ones: %s" % after.bindings("keyboard"))
	_check(after.get_value(&"volume_music") == 40 and after.get_value(&"volume_effects") == 30 and after.language() == "es",
			"and the other settings")
	_check(w.bindings("keyboard") == after.bindings("keyboard"), "the window plays with what it wrote")
	_sound_keys("held at launch")
	# Let go only when the game closes.
	_personal_file()
	w = _held_window()
	w.steam_language = func() -> String: return ""
	w.set_value(&"volume_effects", 30)
	_hold(w, false)
	w._exit_tree()
	after = _next_launch()
	_check(after.get_value(&"volume_effects") == 30 and after.get_value(&"volume_music") == 40
			and after.binding_of("keyboard", &"jump") == "key:69", "closing: the change joins the saved settings")
	# A reset is for good, and keeps what it never touches.
	w = _held_window()
	w.reset_controls()
	_hold(w, false)
	w._process(5.0)
	after = _next_launch()
	_check(after.bindings("keyboard") == Touches.defaults("keyboard") and after.dead_zone() == 25
			and after.get_value(&"volume_music") == 40, "a reset made while it was held")
	sections_done += 1


## Held during the game, after a normal launch: an unreadable file is not an empty one.
func _file_held_later() -> void:
	var w := _two_windows()
	w[1].set_language("es")
	var before := _text()
	_hold(w[0], true)
	_check(not w[0].save_file(), "a held file is not written over")
	w[0].set_value(&"volume_music", 20)
	w[0].steam_language = func() -> String: return "en"
	w[0].remember_steam_language()
	_check(_text() == before, "nothing changes on disk")
	_hold(w[0], false)
	w[0].notification(NOTIFICATION_APPLICATION_FOCUS_IN)
	var after := _next_launch()
	_check(after.get_value(&"volume_music") == 20 and after.language() == "es", "let go: both changes are there")
	sections_done += 1


## The new file is not whole once read back (full disk), or one of the renames fails: the file on
## disk stays as it was, and the next try goes through.
func _write_that_fails_half_way() -> void:
	var beside := TEST_PATH + ".tmp"
	var aside := TEST_PATH + ".old"
	var elsewhere := TEST_PATH + ".elsewhere"
	var open := func(file_path: String, mode: int) -> FileAccess: return FileAccess.open(file_path, mode)
	var rename := func(from: String, to: String) -> bool: return DirAccess.rename_absolute(from, to) == OK
	var cut := func(file_path: String, mode: int) -> FileAccess:
		if file_path != beside:
			return FileAccess.open(file_path, mode)
		var part := FileAccess.open(beside, FileAccess.WRITE)
		part.store_string("[file]\n\nversion=1\n\n[sound]\n\nmaster=5")
		part.close()
		return FileAccess.open(elsewhere, mode)
	var refuses := func(refused: Array) -> Callable:
		return func(from: String, to: String) -> bool:
			return false if from in refused else DirAccess.rename_absolute(from, to) == OK
	for failure in [["read back", cut, rename], ["old file aside", open, refuses.call([TEST_PATH])],
			["new file in place", open, refuses.call([beside])], ["neither back", open, refuses.call([beside, aside])]]:
		var w: Node = _two_windows()[0]
		var before := _text()
		w.open_file = failure[1]
		w.rename_file = failure[2]
		w.set_value(&"volume_music", 20)
		_check(not w.save_file(), "%s: the write says it failed" % failure[0])
		if failure[0] == "neither back":
			_check(not FileAccess.file_exists(TEST_PATH) and FileAccess.get_file_as_string(aside) == before, "%s: the old file is still there, aside" % failure[0])
		else:
			_check(_text() == before and not FileAccess.file_exists(beside) and not FileAccess.file_exists(aside),
					"%s: the file is as it was, nothing beside" % failure[0])
		w.open_file = open
		w.rename_file = rename
		w.notification(NOTIFICATION_APPLICATION_FOCUS_IN)
		_check(_text() == before.replace("music=100", "music=20") and not FileAccess.file_exists(aside), "%s: the next try goes through" % failure[0])
	DirAccess.remove_absolute(elsewhere)
	# A first file: nothing to put aside.
	DirAccess.remove_absolute(TEST_PATH)
	var first := _window()
	first.rename_file = refuses.call([beside])
	first.set_value(&"volume_music", 20)
	_check(not FileAccess.file_exists(TEST_PATH) and not FileAccess.file_exists(beside), "a first file that fails leaves nothing")
	first.rename_file = rename
	first.set_value(&"show_fps", true)
	_check(_music_on_disk() == 20, "and goes through next time")
	sections_done += 1

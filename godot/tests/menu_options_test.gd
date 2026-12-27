extends SceneTree
## Options, first slice: Sound and Image (spec 008, task 18; Hugo, answers 57 and 67). The
## settings autoload (defaults, bounds, file, buses, F11) and the screens (rows walked with the
## keyboard, the gamepad and the mouse, back, reset, access from the in-game menu). No display.
## The real `user://settings.cfg` is never read for a check nor written: the autoload is given a
## test file (`use_test_path`), and the test checks at the end that the real file did not change.
## Run: godot --headless --path godot --script res://tests/menu_options_test.gd

const MenuRootScene := preload("res://menus/menu_root.tscn")
const MenuStack := preload("res://menus/menu_stack.gd")
const Touches := preload("res://touches.gd")
const TEST_PATH := "user://settings_options_test.cfg"
const BASE := Vector2(1920.0, 1080.0)

var failures := 0
var sections_done := 0
var settings: Node
var _mouse_pos := Vector2(5.0, 5.0)
var _heard := {}


func _init() -> void:
	await process_frame
	settings = root.get_node_or_null("Reglages")
	_check(settings != null, "the Reglages autoload is loaded")
	if settings == null:
		quit(1)
		return
	# Never the real file: a headless run reads nothing but writes nothing either.
	var real_time := FileAccess.get_modified_time(settings.DEFAULT_PATH)
	var real_exists := FileAccess.file_exists(settings.DEFAULT_PATH)
	_check(not settings.writes_enabled and not settings.video_enabled, "headless: nothing is written, the window is not touched")
	settings.use_test_path(TEST_PATH)
	DirAccess.remove_absolute(TEST_PATH)
	root.size = Vector2i(1152, 648)
	await process_frame

	_defaults_and_buses()
	_bounds_and_files()
	_keys_in_the_file()
	_steam_entries()
	_launch_arguments_and_resolutions()
	_fps_and_vsync_are_applied()
	_arguments_win_and_are_never_saved()
	await _f11_agrees()
	await _pages_with_three_devices()
	await _reset_button()
	await _from_the_in_game_menu()

	DirAccess.remove_absolute(TEST_PATH)
	_check(FileAccess.get_modified_time(settings.DEFAULT_PATH) == real_time and FileAccess.file_exists(settings.DEFAULT_PATH) == real_exists,
			"the real settings file was not touched")
	_check(sections_done == 11, "every part of the test ran to its end (%d of 11)" % sections_done)
	if failures == 0:
		print("menu options ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


# --- the settings, without any screen ---

func _defaults_and_buses() -> void:
	settings.reset_values()
	for key in settings.FIELDS:
		_check(settings.get_value(key) == settings.FIELDS[key][2], "%s starts at its default" % key)
	# The defaults are today's game: full volume, nothing muted, full screen, no limit.
	for key in settings.BUSES:
		var state: Dictionary = settings.bus_state(key)
		_check(is_zero_approx(state["db"]) and not state["mute"], "%s: default is 0 dB, not muted" % key)
	_check(settings.get_value(&"fullscreen") and settings.get_value(&"vsync") and settings.get_value(&"fps_limit") == 0
			and not settings.get_value(&"show_fps") and settings.get_value(&"show_ping"), "image defaults are the game of today")
	# One bus at a time.
	settings.set_value(&"volume_music", 40)
	var music: Dictionary = settings.bus_state(&"volume_music")
	_check(absf(music["db"] - linear_to_db(0.4)) < 0.01 and not music["mute"], "music at 40 %%: %.2f dB" % music["db"])
	_check(is_zero_approx(settings.bus_state(&"volume_effects")["db"]) and is_zero_approx(settings.bus_state(&"volume_master")["db"]),
			"the other buses did not move")
	settings.set_value(&"volume_music", 0)
	_check(settings.bus_state(&"volume_music")["mute"], "music at 0: the bus is muted")
	settings.set_value(&"volume_music", 100)
	_check(not settings.bus_state(&"volume_music")["mute"] and is_zero_approx(settings.bus_state(&"volume_music")["db"]),
			"music back at 100: 0 dB, not muted")
	for key in [&"volume_master", &"volume_effects", &"volume_announcer"]:
		settings.set_value(key, 0)
		_check(settings.bus_state(key)["mute"], "%s at 0: muted" % key)
		settings.set_value(key, 100)
	var names := {}
	for key in settings.BUSES:
		names[AudioServer.get_bus_index(settings.BUSES[key])] = true
	_check(names.size() == 4 and not names.has(-1), "the four buses exist in the layout")
	sections_done += 1


func _bounds_and_files() -> void:
	# Out of bounds or of the wrong type: the default.
	settings.reset_values()
	_check(settings.sanitize(&"volume_master", 250) == 100 and settings.sanitize(&"volume_music", -5) == 100,
			"a volume out of 0..100 falls back to its default")
	_check(settings.sanitize(&"volume_effects", "loud") == 100, "a volume of the wrong type falls back")
	_check(settings.sanitize(&"fullscreen", "yes") == true and settings.sanitize(&"show_fps", 3) == false, "a boolean of the wrong type falls back")
	_check(settings.sanitize(&"fps_limit", 77) == 0 and settings.sanitize(&"fps_limit", 144) == 144, "only the offered limits are kept")
	_check(settings.sanitize(&"resolution", "12x5") == Vector2i(1920, 1080) and settings.sanitize(&"resolution", "nope") == Vector2i(1920, 1080)
			and settings.sanitize(&"resolution", "1280x800") == Vector2i(1280, 800), "a size is read or falls back")
	# Save, forget, read.
	settings.set_value(&"volume_effects", 30)
	settings.set_value(&"fps_limit", 144)
	settings.set_value(&"show_fps", true)
	settings.set_value(&"resolution", Vector2i(1280, 800))
	settings.set_value(&"vsync", false)
	_check(FileAccess.file_exists(TEST_PATH), "a change writes the test file")
	settings.reset_values()
	_check(settings.get_value(&"fps_limit") == 0, "forgotten in memory")
	settings.load_file()
	_check(settings.get_value(&"volume_effects") == 30 and settings.get_value(&"fps_limit") == 144 and settings.get_value(&"show_fps")
			and settings.get_value(&"resolution") == Vector2i(1280, 800) and not settings.get_value(&"vsync"), "saved, then read back")
	settings.apply_all()
	_check(absf(settings.bus_state(&"volume_effects")["db"] - linear_to_db(0.3)) < 0.01, "the read volumes reach the buses")
	# A damaged file: defaults, no crash.
	var file := FileAccess.open(TEST_PATH, FileAccess.WRITE)
	file.store_string("[[[ not a config file ==\n")
	file.store_buffer(PackedByteArray([0, 1, 255, 254]))
	file.store_string(" garbage")
	file.close()
	settings.load_file()
	for key in settings.FIELDS:
		_check(settings.get_value(key) == settings.FIELDS[key][2], "damaged file: %s is its default" % key)
	# A file with a few bad values: those only go back to the default, the good ones stay.
	file = FileAccess.open(TEST_PATH, FileAccess.WRITE)
	file.store_string("[sound]\nmaster=250\nmusic=-3\neffects=55\nannouncer=\"loud\"\n[image]\nfullscreen=\"oui\"\nresolution=\"12x5\"\nvsync=false\nfps_limit=99\nshow_fps=true\n")
	file.close()
	settings.load_file()
	_check(settings.get_value(&"volume_master") == 100 and settings.get_value(&"volume_music") == 100 and settings.get_value(&"volume_announcer") == 100,
			"bad volumes go back to the default")
	_check(settings.get_value(&"volume_effects") == 55 and not settings.get_value(&"vsync") and settings.get_value(&"show_fps"), "the good values stay")
	_check(settings.get_value(&"fullscreen") == true and settings.get_value(&"resolution") == Vector2i(1920, 1080)
			and settings.get_value(&"fps_limit") == 0, "the other bad values go back to the default")
	# What the game itself writes is accepted back, every setting away from its default.
	var chosen := {&"volume_master": 0, &"volume_music": 10, &"volume_effects": 50, &"volume_announcer": 90,
			&"fullscreen": false, &"resolution": Vector2i(1280, 720), &"vsync": false, &"fps_limit": 240,
			&"show_fps": true, &"show_ping": false}
	_check(chosen.size() == settings.FIELDS.size(), "every setting is in the round trip")
	settings.reset_values()
	for key in chosen:
		settings.set_value(key, chosen[key])
	var written := FileAccess.get_file_as_string(TEST_PATH)
	_check(settings.looks_valid(written), "ConfigFile.save writes what looks_valid accepts: %s" % written)
	settings.reset_values()
	settings.load_file()
	for key in chosen:
		_check(settings.get_value(key) == chosen[key], "%s written by the game is read back (%s)" % [key, settings.get_value(key)])
	# No file at all.
	DirAccess.remove_absolute(TEST_PATH)
	settings.load_file()
	_check(settings.get_value(&"volume_effects") == 100, "no file: the defaults")
	# Reset: the defaults are back and written.
	settings.set_value(&"volume_music", 20)
	settings.set_value(&"show_fps", true)
	settings.reset_all()
	_check(settings.get_value(&"volume_music") == 100 and not settings.get_value(&"show_fps"), "reset_all: the defaults")
	_check(is_zero_approx(settings.bus_state(&"volume_music")["db"]), "reset_all: the buses are back at 0 dB")
	settings.set_value(&"volume_music", 20)
	settings.reset_all()
	settings.load_file()
	_check(settings.get_value(&"volume_music") == 100, "reset_all: the file holds the defaults")
	sections_done += 1


## ADR 0020 (spec 008, task 24): the keys, the move and the dead zone in the same file.
func _keys_in_the_file() -> void:
	settings.reset_values()
	DirAccess.remove_absolute(TEST_PATH)
	var defaults_kb: Dictionary = Touches.defaults("keyboard")
	var defaults_pad: Dictionary = Touches.defaults("gamepad")
	_check(settings.bindings("keyboard") == defaults_kb and settings.bindings("gamepad") == defaults_pad
			and settings.move() == "left_stick" and settings.dead_zone() == 25, "controls start at their defaults")
	# A file from before the keys, without a version: sound and image are kept, keys are default.
	_write("[sound]\nmusic=40\n[image]\nvsync=false\n")
	settings.load_file()
	_check(settings.get_value(&"volume_music") == 40 and not settings.get_value(&"vsync")
			and settings.bindings("keyboard") == defaults_kb and settings.dead_zone() == 25, "an old file keeps sound and image")
	# Set, save, forget, read.
	var told: Array = []
	var listen := func(key): told.append(key)
	settings.changed.connect(listen)
	_check(settings.set_binding("keyboard", &"jump", "key:69")["ok"], "jump on E")
	_check(settings.set_binding("gamepad", &"parry", "button:0")["other"] == &"jump", "parry takes A from jump")
	settings.set_move("dpad")
	settings.set_dead_zone(40)
	settings.changed.disconnect(listen)
	_check(told == [&"bindings", &"bindings", &"move", &"dead_zone"], "each change is told: %s" % [told])
	var written := FileAccess.get_file_as_string(TEST_PATH)
	_check(settings.looks_valid(written), "the keys are written as readable lines: %s" % written)
	for part in ["[file]", "version=1", "[keyboard]", "jump=\"key:69\"", "[gamepad]", "move=\"dpad\"", "dead_zone=40"]:
		_check(written.contains(part), "the file holds %s" % part)
	settings.reset_values()
	settings.load_file()
	_check(settings.binding_of("keyboard", &"jump") == "key:69" and settings.binding_of("gamepad", &"parry") == "button:0"
			and settings.binding_of("gamepad", &"jump") == "button:1" and settings.move() == "dpad"
			and settings.dead_zone() == 40, "keys, move and dead zone are read back")
	# One damaged line loses only itself.
	_write(written.replace("jump=\"key:69\"", "jump=\"key:69").replace("music=100", "music=40"))
	settings.reset_values()
	settings.load_file()
	_check(settings.binding_of("keyboard", &"jump") == "key:32" and settings.get_value(&"volume_music") == 40
			and settings.binding_of("gamepad", &"parry") == "button:0" and settings.dead_zone() == 40,
			"one damaged line loses only itself")
	# A damaged section title loses its section, not the one above.
	_write(written.replace("[gamepad]", "[gamepad"))
	settings.reset_values()
	settings.load_file()
	_check(settings.binding_of("keyboard", &"jump") == "key:69" and settings.bindings("gamepad") == defaults_pad,
			"a damaged title does not pour its lines into the section above")
	# Bad values: repaired one by one.
	_write("[keyboard]\njump=\"key:4194332\"\naction=12\nparry=\"key:71\"\n[gamepad]\nmove=\"right_stick\"\ndead_zone=90\n")
	settings.load_file()
	_check(settings.binding_of("keyboard", &"jump") == "key:32" and settings.binding_of("keyboard", &"action") == "mouse:1"
			and settings.binding_of("keyboard", &"parry") == "key:71" and settings.move() == "left_stick"
			and settings.dead_zone() == 25, "bad key values are repaired, the good one stays")
	# Binary content: the defaults, no crash.
	var file := FileAccess.open(TEST_PATH, FileAccess.WRITE)
	file.store_string("[keyboard]\njump=\"key:69\"\n")
	file.store_buffer(PackedByteArray([0, 1, 255]))
	file.close()
	settings.load_file()
	_check(settings.bindings("keyboard") == defaults_kb, "binary content: the defaults")
	# A BOM, an accent in a hand-written comment (UTF-8 or not): nothing is lost.
	var accents := FileAccess.open(TEST_PATH, FileAccess.WRITE)
	accents.store_buffer(PackedByteArray([0xEF, 0xBB, 0xBF]))
	accents.store_string("; réglé à la main\n[sound]\n; ")
	accents.store_buffer(PackedByteArray([0xE9, 0xFF]))
	accents.store_string("\nmusic=40\n[keyboard]\njump=\"key:69\"\n")
	accents.close()
	settings.reset_values()
	settings.load_file()
	_check(settings.get_value(&"volume_music") == 40 and settings.binding_of("keyboard", &"jump") == "key:69",
			"a BOM and accents lose nothing")
	# The options list's reset leaves the keys; the page's reset brings them back.
	settings.set_binding("keyboard", &"jump", "key:69")
	settings.set_dead_zone(30)
	settings.set_value(&"volume_music", 30)
	settings.reset_all()
	_check(settings.binding_of("keyboard", &"jump") == "key:69" and settings.dead_zone() == 30
			and settings.get_value(&"volume_music") == 100, "reset_all does not touch the keys")
	settings.load_file()
	_check(settings.binding_of("keyboard", &"jump") == "key:69", "and the file keeps them")
	settings.set_value(&"volume_music", 30)
	settings.reset_controls()
	_check(settings.bindings("keyboard") == defaults_kb and settings.dead_zone() == 25 and settings.move() == "left_stick"
			and settings.get_value(&"volume_music") == 30, "reset_controls: the keys only")
	settings.reset_all()
	sections_done += 1


## Spec 016: the arena of the last accepted Steam launch, one per game. Unknown: the flat one.
func _arena_entries() -> void:
	DirAccess.remove_absolute(TEST_PATH)
	settings.use_test_path(TEST_PATH)
	_check(settings.duel_arena() == "flat" and settings.group_arena() == "flat", "no file: the flat arenas")
	settings.remember_duel_arena("ledges")
	var next := _next_start()
	_check(next.duel_arena() == "ledges" and next.group_arena() == "flat", "the duel arena alone is kept")
	next.free()
	settings.remember_group_arena("hanging_roof")
	settings.remember_duel_arena("hanging_roof")
	settings.remember_group_arena("ledges")
	settings.reset_all()
	next = _next_start()
	_check(next.duel_arena() == "ledges" and next.group_arena() == "hanging_roof",
			"one arena per game, an arena of the other one replaces nothing, RESET keeps both")
	next.free()
	var file := FileAccess.get_file_as_string(TEST_PATH)
	_check(file.contains('duel_arena="ledges"') and file.contains('group_arena="hanging_roof"'), "the written values")
	for bad in ['"moon"', '""', '12', 'true', '"ledges']:
		_write("[sound]\nmusic=40\n[steam]\nduel_peer=\"11111111111111111\"\nduel_arena=%s\ngroup_arena=%s\n" % [bad, bad])
		next = _next_start()
		_check(next.duel_arena() == "flat" and next.group_arena() == "flat"
				and next.duel_peer() == "11111111111111111" and next.get_value(&"volume_music") == 40,
				"an unknown arena is the flat one, the rest is read (%s)" % bad)
		next.free()


## Spec 016, criterion 19: the choice of the Solo screen, one key per game, at random included. The
## Steam arenas never take it, nor give theirs.
func _solo_arena_entries() -> void:
	DirAccess.remove_absolute(TEST_PATH)
	settings.use_test_path(TEST_PATH)
	_check(settings.solo_arena(1) == "flat" and settings.solo_arena(2) == "flat", "no file: the flat arenas")
	settings.remember_solo_arena(1, "random")
	settings.remember_solo_arena(2, "hanging_roof")
	settings.remember_solo_arena(1, "hanging_roof")
	settings.remember_solo_arena(2, "ledges")
	settings.remember_solo_arena(2, "moon")
	settings.remember_duel_arena("random")
	settings.remember_group_arena("random")
	settings.reset_all()
	var next := _next_start()
	_check(next.solo_arena(1) == "random" and next.solo_arena(2) == "hanging_roof",
			"one choice per game, an unknown one replaces nothing, RESET keeps both")
	_check(next.duel_arena() == "flat" and next.group_arena() == "flat", "the Steam arenas are apart, never at random")
	next.free()
	for list: Array in [settings.DUEL_ARENAS, settings.GROUP_ARENAS]:
		_check(not "random" in list, "no random online (%s)" % [list])
	var file := FileAccess.get_file_as_string(TEST_PATH)
	_check(file.contains('sabre_arena="random"') and file.contains('last_stand_arena="hanging_roof"'), "the written values")
	for bad in ['"moon"', '""', '12', 'true', '"random']:
		_write("[sound]\nmusic=40\n[solo]\nsabre_arena=%s\nlast_stand_arena=%s\n" % [bad, bad])
		next = _next_start()
		_check(next.solo_arena(1) == "flat" and next.solo_arena(2) == "flat" and next.get_value(&"volume_music") == 40,
				"an unknown choice is the flat arena, the rest is read (%s)" % bad)
		next.free()
	# An arena of a newer version of the game: read as the flat one, left in the file until changed.
	_write("[solo]\nsabre_arena=\"moon\"\nlast_stand_arena=\"moon\"\n")
	settings.load_file()
	settings.remember_solo_arena(1, "ledges")
	file = FileAccess.get_file_as_string(TEST_PATH)
	_check(file.contains('sabre_arena="ledges"') and file.contains('last_stand_arena="moon"'), "only the changed one is written")


## Criterion 47: the last accepted Steam entries. Every identifier here is made up.
func _steam_entries() -> void:
	DirAccess.remove_absolute(TEST_PATH)
	settings.use_test_path(TEST_PATH)
	settings.remember_duel_peer("  11111111111111111 ")
	var next := _next_start()
	_check(next.duel_peer() == "11111111111111111" and next.group_ids() == "",
			"the duel entry is kept without its outer spaces, the group one stays empty")
	next.free()
	settings.remember_group_ids("22222222222222222, 33333333333333333")
	next = _next_start()
	_check(next.duel_peer() == "11111111111111111" and next.group_ids() == "22222222222222222, 33333333333333333",
			"duel and group are two separate values")
	next.free()
	for bad in ["", "   ", "abc", "1111\"1111", "1".repeat(300)]:
		settings.remember_duel_peer(bad)
		settings.remember_group_ids(bad)
	_check(settings.duel_peer() == "11111111111111111" and settings.group_ids() == "22222222222222222, 33333333333333333",
			"an entry that could not be read back replaces nothing")
	# A pasted list: the bridge takes any blank between the identifiers.
	for blank in ["\u00a0", "\n", "\r\n", "\t"]:
		var spaces := " ".repeat(blank.length())
		settings.remember_group_ids("%s44444444444444444,%s55555555555555555%s" % [blank, blank, blank])
		next = _next_start()
		_check(next.group_ids() == "44444444444444444,%s55555555555555555" % spaces,
				"a pasted blank is kept as a space and read back (%s)" % blank.c_escape())
		next.free()
	settings.remember_group_ids("22222222222222222, 33333333333333333")
	settings.reset_all()
	next = _next_start()
	_check(settings.duel_peer() == "11111111111111111" and next.duel_peer() == "11111111111111111"
			and next.group_ids() == "22222222222222222, 33333333333333333", "RESET keeps both")
	next.free()
	for bad in ['"abc"', '"%s"' % "1".repeat(300), '12', 'true', '"1111']:
		_write("[sound]\nmusic=40\n[steam]\nduel_peer=%s\ngroup_ids=%s\n" % [bad, bad])
		next = _next_start()
		_check(next.duel_peer() == "" and next.group_ids() == "" and next.get_value(&"volume_music") == 40,
				"a damaged entry gives an empty field, the rest is read (%s)" % bad.left(12))
		next.free()
	_arena_entries()
	_solo_arena_entries()
	DirAccess.remove_absolute(TEST_PATH)
	settings.use_test_path(TEST_PATH)
	sections_done += 1


## What a game started now would read.
func _next_start() -> Node:
	var next: Node = load("res://reglages.gd").new()
	next.use_test_path(TEST_PATH)
	next.load_file()
	return next


func _write(text: String) -> void:
	var file := FileAccess.open(TEST_PATH, FileAccess.WRITE)
	file.store_string(text)
	file.close()


func _launch_arguments_and_resolutions() -> void:
	_check(settings.launch_decides_window(PackedStringArray(["--windowed"])), "--windowed decides the window")
	_check(settings.launch_decides_window(PackedStringArray(["godot", "--fullscreen"])), "--fullscreen decides the window")
	_check(settings.launch_decides_window(PackedStringArray(["--resolution", "1280x720"])), "--resolution decides the window")
	_check(not settings.launch_decides_window(PackedStringArray(["--headless", "--path", "godot", "--", "--menu"])), "other arguments do not")
	settings.screen_size_override = Vector2i(1920, 1080)
	var list: Array[Vector2i] = settings.resolution_options()
	_check(list.has(Vector2i(1280, 800)) and list.has(Vector2i(1920, 1080)) and not list.has(Vector2i(2560, 1440)),
			"on a 1920 x 1080 screen: 1280 x 800 and 1920 x 1080 fit, 2560 x 1440 does not")
	settings.screen_size_override = Vector2i(1366, 768)
	list = settings.resolution_options()
	_check(list.has(Vector2i(1366, 768)) and list.has(Vector2i(1280, 720)) and not list.has(Vector2i(1280, 800)) and not list.has(Vector2i(1600, 900)),
			"on a 1366 x 768 screen: only what fits")
	# The title bar takes room: with 40 px of it, 1366 x 768 and 1280 x 800 no longer fit.
	settings.screen_size_override = Vector2i(1366, 768)
	settings.decoration = Vector2i(0, 40)
	list = settings.resolution_options()
	_check(list.has(Vector2i(1280, 720)) and not list.has(Vector2i(1366, 768)) and not list.has(Vector2i(1280, 800)),
			"a title bar of 40 px: 1280 x 720 fits on 1366 x 768, 1366 x 768 itself does not")
	settings.decoration = Vector2i.ZERO
	# A saved size that does not fit: the row and the window take the largest one that does.
	settings.screen_size_override = Vector2i(1366, 768)
	_check(settings.get_value(&"resolution") == Vector2i(1920, 1080) and settings.effective_resolution() == Vector2i(1366, 768),
			"a saved size that is too big falls back to the largest that fits (%s)" % settings.effective_resolution())
	settings.screen_size_override = Vector2i(800, 600)
	_check(not settings.resolution_options().is_empty(), "a tiny screen still gets a list")
	settings.screen_size_override = Vector2i.ZERO
	sections_done += 1


## The frame limit reaches the engine and the simulation does not care (host.rs checks the 60
## steps; here only that the limit is applied and put back). The window and the vsync (a
## display call) are never touched here.
func _fps_and_vsync_are_applied() -> void:
	settings.reset_values()
	var max_before := Engine.max_fps
	settings.video_enabled = true
	settings.set_value(&"fps_limit", 60)
	_check(Engine.max_fps == 60, "the limit reaches Engine.max_fps")
	settings.set_value(&"fps_limit", 0)
	_check(Engine.max_fps == 0, "no limit: Engine.max_fps is 0")
	settings.video_enabled = false
	Engine.max_fps = max_before
	sections_done += 1


## Spec 008, task 18: the launch arguments win over the saved options and what they impose is never
## written to the file. Nothing here touches the real window: `start_with` only decides.
func _arguments_win_and_are_never_saved() -> void:
	_check(settings.imposed_keys(PackedStringArray(["--windowed"])) == [&"fullscreen"], "--windowed imposes the window")
	_check(settings.imposed_keys(PackedStringArray(["--disable-vsync"])) == [&"vsync"], "--disable-vsync imposes vsync")
	_check(settings.imposed_keys(PackedStringArray(["--max-fps", "30"])) == [&"fps_limit"], "--max-fps <n> imposes the limit")
	_check(settings.imposed_keys(PackedStringArray(["--max-fps=30"])) == [&"fps_limit"], "--max-fps=<n> imposes the limit")
	_check(settings.imposed_keys(PackedStringArray(["--path", "godot"])).is_empty(), "other arguments impose nothing")
	_check(settings.looks_valid("[sound]\nmaster=100\n\n[image]\nresolution=\"1920x1080\"\nvsync=true\n"), "a file of this game is valid")
	_check(not settings.looks_valid("[[[ not a config file =="), "garbage is not valid")
	# Godot hides its own arguments: they are read from a state that is not the project's.
	_check(settings.args_seen_in_state({"fullscreen": true, "vsync": true, "fps_limit": 0}, 0, true, true).is_empty(), "the project's state imposes nothing")
	_check(settings.args_seen_in_state({"fullscreen": false, "vsync": false, "fps_limit": 45}, 0, true, true)
			== PackedStringArray(["--max-fps", "--disable-vsync", "--windowed"]), "another state is seen as launch arguments")
	# --windowed on a saved "full screen" game: the window shows the real state, the file keeps the choice.
	settings.reset_values()
	settings.start_with(PackedStringArray(["--windowed"]), true, {"fullscreen": false, "vsync": true, "fps_limit": 0})
	_check(settings.is_imposed(&"fullscreen") and settings.get_value(&"fullscreen") == false, "the option shows the real window")
	_check(not settings.window_follows_option(), "the window does not follow the saved option")
	# The size row shows the real window, which never goes to the file.
	var saved: Vector2i = settings.effective_resolution()
	settings.window_size_override = Vector2i(1234, 700)
	_check(settings.shown_resolution() == Vector2i(1234, 700), "--windowed: the row shows the real window (%s)" % settings.shown_resolution())
	settings.save_file()
	_check(not FileAccess.get_file_as_string(settings.path).contains("1234x700"), "the real size is not in the file")
	settings.set_value(&"resolution", saved)
	_check(settings.window_follows_option() and settings.shown_resolution() == saved, "a chosen size takes the window back, even the saved one")
	settings.window_size_override = Vector2i.ZERO
	settings.start_with(PackedStringArray(["--windowed"]), true, {"fullscreen": false, "vsync": true, "fps_limit": 0})
	settings.set_value(&"volume_music", 50)
	var file := ConfigFile.new()
	_check(file.load(TEST_PATH) == OK and file.get_value("image", "fullscreen") == true,
			"the state imposed by --windowed is not in the file after another change")
	settings.set_value(&"fullscreen", true)
	_check(not settings.is_imposed(&"fullscreen") and settings.window_follows_option(), "the player's own change frees the window")
	file.load(TEST_PATH)
	_check(file.get_value("image", "fullscreen") == true, "and the file holds the player's choice")
	settings.set_value(&"fullscreen", false)
	file.load(TEST_PATH)
	_check(file.get_value("image", "fullscreen") == false, "which is saved")
	# --disable-vsync and --max-fps: not applied at start, not written, free once the player changes them.
	settings.reset_values()
	var max_before := Engine.max_fps
	Engine.max_fps = 45
	settings.video_enabled = true
	settings.start_with(PackedStringArray(["--disable-vsync", "--max-fps=45"]), true, {"fullscreen": true, "vsync": false, "fps_limit": 45})
	_check(settings.is_imposed(&"vsync") and settings.is_imposed(&"fps_limit") and settings.get_value(&"vsync") == false,
			"vsync and the limit are imposed, the option shows vsync off")
	_check(settings.get_value(&"fps_limit") == 0, "a limit that is not in the list shows as no limit")
	settings.apply(&"fps_limit")
	_check(Engine.max_fps == 45, "the saved option does not overwrite --max-fps (%d)" % Engine.max_fps)
	settings.set_value(&"volume_effects", 70)
	file.load(TEST_PATH)
	_check(file.get_value("image", "vsync") == true and file.get_value("image", "fps_limit") == 0,
			"the file keeps the player's vsync and limit, not the arguments' ones")
	settings.set_value(&"fps_limit", 60)
	_check(Engine.max_fps == 60 and not settings.is_imposed(&"fps_limit"), "the player's change wins over --max-fps")
	settings.video_enabled = false
	Engine.max_fps = max_before
	settings.reset_values()
	sections_done += 1


# --- real events ---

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


func _to_window(p: Vector2) -> Vector2:
	return root.get_final_transform() * p


func _mouse_move(to: Vector2) -> void:
	var e := InputEventMouseMotion.new()
	e.position = _to_window(to)
	e.global_position = e.position
	e.relative = (to - _mouse_pos) * root.get_final_transform().get_scale()
	_mouse_pos = to
	_send(e)
	await process_frame


func _click(to: Vector2) -> void:
	await _mouse_move(to)
	for down in [true, false]:
		var e := InputEventMouseButton.new()
		e.position = _to_window(to)
		e.global_position = e.position
		e.button_index = MOUSE_BUTTON_LEFT
		e.pressed = down
		e.button_mask = MOUSE_BUTTON_MASK_LEFT if down else 0
		_send(e)
	await process_frame


func _no_input(step: Dictionary) -> bool:
	return step["h"] == 0 and step["v"] == 0 and not (step["jump_pressed"] or step["jump_held"]
			or step["action_pressed"] or step["action_held"] or step["defense_pressed"]
			or step["defense_held"] or step["parry_pressed"] or step["parry_held"])


func _focus() -> Control:
	return root.gui_get_focus_owner()


func _open_menu() -> Node:
	settings.reset_values()
	settings.screen_size_override = Vector2i(1920, 1080)
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	_heard = {}
	menu.sound_played.connect(func(s: StringName): _heard[s] = int(_heard.get(s, 0)) + 1)
	return menu


func _close(menu: Node) -> void:
	root.remove_child(menu)
	menu.free()
	for i in 30:
		await process_frame
		OS.delay_msec(10)


func _f11_agrees() -> void:
	var menu := await _open_menu()
	var before: bool = settings.get_value(&"fullscreen")
	await _key(KEY_F11)
	_check(menu.stack().ids() == [&"title"], "F11 is not the title screen's \"any key\"")
	_check(settings.get_value(&"fullscreen") == not before, "F11 changes the fullscreen option")
	_check(FileAccess.file_exists(TEST_PATH), "F11 saved the option")
	settings.load_file()
	_check(settings.get_value(&"fullscreen") == not before, "the saved option is the one F11 left")
	menu.push(&"main_menu")
	menu.push(&"options")
	menu.push(&"options_image")
	await process_frame
	var screen: Control = menu.stack().top()
	await _key(KEY_F11)
	_check(settings.get_value(&"fullscreen") == before, "F11 with the page open")
	_check(screen.rows[&"fullscreen"].value_label == tr(&"OPT_ON" if before else &"OPT_OFF"), "the open page shows what F11 did")
	await _close(menu)
	sections_done += 1


# --- the pages, with the three devices ---

func _pages_with_three_devices() -> void:
	var menu := await _open_menu()
	menu.push(&"main_menu")
	await process_frame
	var stack: Node = menu.stack()
	var options: Button = stack.top().get_node("List/Options")
	options.grab_focus()
	await process_frame
	await _key(KEY_ENTER)
	_check(stack.ids() == [&"title", &"main_menu", &"options"], "OPTIONS opens the options (no more coming soon): %s" % [stack.ids()])
	var hub: Control = stack.top()
	_check(hub.get_node_or_null("Veil") == null, "no veil without a game")
	_check(_focus() == hub.get_node("List/Sound"), "the first rubrique has the focus")
	# Down three times: Image, Controls, Reset; the edge of the list follows MenuStack.WRAP_FOCUS
	# (true: it wraps).
	await _key(KEY_DOWN)
	_check(_focus() == hub.get_node("List/Image"), "Down: the image rubrique")
	await _key(KEY_DOWN)
	_check(_focus() == hub.get_node("List/Controls"), "Down: the controls rubrique")
	await _key(KEY_DOWN)
	_check(_focus() == hub.get_node("List/Reset"), "Down: reset")
	await _key(KEY_DOWN)
	_check(_focus() == (hub.get_node("List/Sound") if MenuStack.WRAP_FOCUS else hub.get_node("List/Reset")), "the end of the list follows WRAP_FOCUS")
	hub.get_node("List/Sound").grab_focus()
	await process_frame
	await _pad(JOY_BUTTON_A)
	_check(stack.ids()[-1] == &"options_sound", "A opens the sound page")
	var page: Control = stack.top()
	var master: Control = page.rows[&"volume_master"]
	_check(_focus() == master and page.rows.size() == 4, "the sound page has four rows, the first has the focus")
	_check(master.value_label == "100 %", "volume at 100 %%: %s" % master.value_label)

	# Keyboard: Left lowers by 10, Right raises, the bar stops at 100.
	await _key(KEY_LEFT)
	_check(settings.get_value(&"volume_master") == 90, "keyboard Left: 90")
	await _key(KEY_RIGHT)
	await _key(KEY_RIGHT)
	_check(settings.get_value(&"volume_master") == 100, "keyboard Right stops at 100")
	# Gamepad.
	await _pad(JOY_BUTTON_DPAD_LEFT)
	await _pad(JOY_BUTTON_DPAD_LEFT)
	_check(settings.get_value(&"volume_master") == 80, "gamepad D-pad Left twice: 80")
	await _pad(JOY_BUTTON_DPAD_RIGHT)
	_check(settings.get_value(&"volume_master") == 90, "gamepad D-pad Right: 90")
	# Mouse: a click in the middle of the bar.
	menu.finish_transitions()
	var track: Rect2 = master._track()
	var at: Vector2 = master.get_global_rect().position + track.position + Vector2(track.size.x * 0.5, track.size.y / 2.0)
	await _click(at)
	_check(settings.get_value(&"volume_master") == 50, "mouse click in the middle of the bar: %d" % settings.get_value(&"volume_master"))
	_check(absf(master.fraction - 0.5) < 0.001, "the bar shows it")
	_check(absf(settings.bus_state(&"volume_master")["db"] - linear_to_db(0.5)) < 0.01, "the Master bus follows")
	# Left at 0 stops at 0 and mutes.
	for i in 7:
		await _key(KEY_LEFT)
	_check(settings.get_value(&"volume_master") == 0 and settings.bus_state(&"volume_master")["mute"], "down to 0: the bus is muted")
	await _key(KEY_LEFT)
	_check(settings.get_value(&"volume_master") == 0, "the bar stops at 0")
	await _key(KEY_RIGHT)

	# Rows in order, one bus each.
	await _key(KEY_DOWN)
	_check(_focus() == page.rows[&"volume_music"], "Down: music")
	await _key(KEY_LEFT)
	_check(settings.get_value(&"volume_music") == 90 and settings.get_value(&"volume_effects") == 100, "only the music moved")
	await _key(KEY_DOWN)
	_check(_focus() == page.rows[&"volume_effects"], "Down: effects")
	_heard = {}
	await _key(KEY_LEFT)
	_check(settings.get_value(&"volume_effects") == 90, "effects: 90")
	_check(int(_heard.get(&"move", 0)) == 1, "a short sound plays when the effects volume changes (%s)" % [_heard])
	_heard = {}
	await _key(KEY_DOWN)
	await _key(KEY_LEFT)
	_check(settings.get_value(&"volume_announcer") == 90 and int(_heard.get(&"move", 0)) == 1, "announcer: 90; only the move of the focus sounds")
	await _key(KEY_DOWN)
	_check(_focus() == (page.rows[&"volume_master"] if MenuStack.WRAP_FOCUS else page.rows[&"volume_announcer"]),
			"the end of the sound page follows WRAP_FOCUS")
	# Back: the hub with the cursor on SON, then the main menu with the cursor on OPTIONS.
	await _key(KEY_ESCAPE)
	_check(stack.ids() == [&"title", &"main_menu", &"options"] and _focus() == hub.get_node("List/Sound"), "Escape: back on the hub, cursor on SON")

	# The image page.
	await _key(KEY_DOWN)
	await _pad(JOY_BUTTON_A)
	_check(stack.ids()[-1] == &"options_image", "the image rubrique opens")
	page = stack.top()
	_check(page.rows.size() == 6, "the image page has six rows")
	var fullscreen: Control = page.rows[&"fullscreen"]
	var resolution: Control = page.rows[&"resolution"]
	_check(_focus() == fullscreen and fullscreen.value_label == tr(&"OPT_ON") and resolution.greyed, "full screen is on: the size row is greyed")
	await _key(KEY_DOWN)
	_check(_focus() == resolution, "a greyed row keeps the focus order")
	await _key(KEY_RIGHT)
	_check(settings.get_value(&"resolution") == Vector2i(1920, 1080), "the size does not change in full screen")
	await _key(KEY_UP)
	await _key(KEY_RIGHT)
	_check(not settings.get_value(&"fullscreen") and not resolution.greyed, "full screen off (Right): the size row is usable")
	await _key(KEY_LEFT)
	_check(settings.get_value(&"fullscreen") and resolution.greyed, "full screen back on (Left)")
	await _key(KEY_RIGHT)
	await _key(KEY_DOWN)
	# The list of sizes loops: 1920 x 1080 is the last of the 1920 x 1080 screen.
	await _key(KEY_RIGHT)
	_check(settings.get_value(&"resolution") == Vector2i(1280, 720), "the sizes loop: after the last, the first (%s)" % settings.get_value(&"resolution"))
	await _key(KEY_RIGHT)
	_check(settings.get_value(&"resolution") == Vector2i(1280, 800), "next size: 1280 x 800 is offered")
	await _pad(JOY_BUTTON_DPAD_LEFT)
	await _pad(JOY_BUTTON_DPAD_LEFT)
	_check(settings.get_value(&"resolution") == Vector2i(1920, 1080), "Left loops back to the last")
	await _key(KEY_DOWN)
	_check(_focus() == page.rows[&"vsync"], "Down: vsync")
	await _key(KEY_RIGHT)
	_check(not settings.get_value(&"vsync"), "vsync off")
	await _key(KEY_DOWN)
	_check(_focus() == page.rows[&"fps_limit"], "Down: frame limit")
	await _key(KEY_RIGHT)
	_check(settings.get_value(&"fps_limit") == 30, "the limit loops from 'no limit' to 30")
	await _key(KEY_LEFT)
	_check(settings.get_value(&"fps_limit") == 0, "and back to 'no limit'")
	await _key(KEY_LEFT)
	_check(settings.get_value(&"fps_limit") == 240, "Left from 'no limit': the highest")
	await _key(KEY_DOWN)
	await _key(KEY_RIGHT)
	_check(settings.get_value(&"show_fps"), "show the FPS")
	await _key(KEY_DOWN)
	await _key(KEY_RIGHT)
	_check(not settings.get_value(&"show_ping"), "hide the ping")
	# The mouse: a click on a row steps it forward.
	menu.finish_transitions()
	var ping: Control = page.rows[&"show_ping"]
	await _click(ping.get_global_rect().get_center())
	_check(settings.get_value(&"show_ping"), "a click on a row steps it forward")
	await _key(KEY_ESCAPE)
	_check(stack.ids() == [&"title", &"main_menu", &"options"] and _focus() == hub.get_node("List/Image"), "back from the image page: cursor on IMAGE")
	await _key(KEY_ESCAPE)
	_check(stack.ids() == [&"title", &"main_menu"] and _focus() == options, "back from the hub: cursor on OPTIONS")
	await _close(menu)
	sections_done += 1


func _reset_button() -> void:
	var menu := await _open_menu()
	menu.push(&"main_menu")
	menu.push(&"options")
	await process_frame
	settings.set_value(&"volume_music", 10)
	settings.set_value(&"fps_limit", 120)
	settings.set_value(&"show_fps", true)
	var hub: Control = menu.stack().top()
	hub.get_node("List/Reset").grab_focus()
	await process_frame
	await _key(KEY_ENTER)
	for key in settings.FIELDS:
		_check(settings.get_value(key) == settings.FIELDS[key][2], "reset: %s is its default" % key)
	_check(hub.get_node("Message").visible, "reset says what it did")
	_check(is_zero_approx(settings.bus_state(&"volume_music")["db"]), "reset: the music bus is back at 0 dB")
	await _close(menu)
	sections_done += 1


# --- from the in-game menu ---

func _from_the_in_game_menu() -> void:
	var menu := await _open_menu()
	menu.push(&"launch")
	await process_frame
	menu.stack().top().get_node("List/Sandbox").pressed.emit()
	menu.finish_transitions()
	await process_frame
	for i in 3:
		await process_frame
		OS.delay_msec(20)
	_check(menu.game != null and menu.stack().is_empty(), "a game runs")
	await _key(KEY_ESCAPE)
	var stack: Node = menu.stack()
	_check(stack.ids() == [&"in_game"], "Escape opens the in-game menu")
	var screen: Control = stack.top()
	_check(_focus() == screen.get_node("List/Resume"), "the cursor starts on RESUME")
	await _key(KEY_DOWN)
	_check(_focus() == screen.get_node("List/Options"), "OPTIONS is between RESUME and LEAVE")
	await _key(KEY_DOWN)
	_check(_focus() == screen.get_node("List/Leave"), "LEAVE is last")
	await _key(KEY_UP)
	var steps_before: int = menu.sim.recorded_steps()
	await _key(KEY_ENTER)
	_check(stack.ids() == [&"in_game", &"options"], "OPTIONS opens over the in-game menu: %s" % [stack.ids()])
	_check(stack.top().get_node_or_null("Veil") != null, "over a game the options have the veil")
	for i in 5:
		await process_frame
		OS.delay_msec(20)
	_check(menu.sim.is_paused() and menu.sim.recorded_steps() == steps_before, "offline, the game stays paused while the options are open")
	# Nothing of what is pressed in the options reaches the stickman (model: menu_return_test.gd).
	var reader: Object = menu.game.get_node("InputReader")
	reader.take_step()
	await _key(KEY_LEFT)
	await _key(KEY_RIGHT)
	await _key(KEY_ENTER)
	_check(stack.ids() == [&"in_game", &"options", &"options_sound"], "Enter opens the sound page over the game: %s" % [stack.ids()])
	_check(stack.top().get_node_or_null("Veil") != null, "and so has the sound page")
	for code in [KEY_LEFT, KEY_RIGHT, KEY_SPACE, KEY_D, KEY_DOWN, KEY_UP]:
		await _key(code)
	for button in [JOY_BUTTON_DPAD_LEFT, JOY_BUTTON_DPAD_RIGHT, JOY_BUTTON_A, JOY_BUTTON_DPAD_DOWN]:
		await _pad(button)
	# Held keys too (a press alone is read and dropped by the pause).
	for code in [KEY_D, KEY_SPACE]:
		var down := InputEventKey.new()
		down.keycode = code
		down.physical_keycode = code
		down.pressed = true
		_send(down)
	_check(_no_input(reader.take_step()), "left, right, accept and moves in the options give no input to the game")
	for code in [KEY_D, KEY_SPACE]:
		var up := InputEventKey.new()
		up.keycode = code
		up.physical_keycode = code
		_send(up)
	await _key(KEY_ESCAPE)
	_check(stack.ids() == [&"in_game", &"options"], "Escape: back on the options list")
	await _key(KEY_ESCAPE)
	_check(stack.ids() == [&"in_game"] and _focus() == screen.get_node("List/Options"), "back: the in-game menu, cursor on OPTIONS")
	await _pad(JOY_BUTTON_A)
	_check(stack.ids() == [&"in_game", &"options"], "A opens it again")
	await _pad(JOY_BUTTON_B)
	await _key(KEY_ESCAPE)
	_check(stack.is_empty() and menu.game != null, "Escape closes the in-game menu, the game stays")
	await _close(menu)
	sections_done += 1

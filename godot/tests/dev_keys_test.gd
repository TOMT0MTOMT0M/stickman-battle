extends SceneTree
## Criterion 48: in the exported game F1 to F4, F6 to F8 and F10 do nothing (title, game, pause, end
## screens), unless `--dev-keys` is given; from the editor they work; F5 and F11 work for everyone
## (F5 in an online game: duel_udp_test.gd).
## Run: godot --headless --path godot --script res://tests/dev_keys_test.gd

const Build := preload("res://build.gd")
const Launch := preload("res://launch.gd")
const MenuRootScene := preload("res://menus/menu_root.tscn")
const MainScene := preload("res://main.tscn")
const TEST_PATH := "user://settings_dev_keys_test.cfg"
const REPLAY_PATH := "user://dev_keys_test_replays"

var failures := 0
var sections_done := 0


func _init() -> void:
	await process_frame
	root.get_node("Reglages").use_test_path(TEST_PATH)
	await _exported_direct_game()
	await _exported_menu_contexts()
	_shown_path()
	await _development(false, PackedStringArray())
	await _development(true, PackedStringArray([Build.DEV_KEYS_ARGUMENT]))
	Build.exported = false
	Build.args = PackedStringArray()
	DirAccess.remove_absolute(TEST_PATH)
	_check(sections_done == 5, "every part of the test ran to its end (%d of 5)" % sections_done)
	if failures == 0:
		print("dev keys ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		failures += 1
		printerr("FAIL ", what)


func _frames(count := 2) -> void:
	for i in count:
		await process_frame


func _tap(code: Key) -> void:
	for down in [true, false]:
		var event := InputEventKey.new()
		event.keycode = code
		event.physical_keycode = code
		event.pressed = down
		Input.parse_input_event(event)
		Input.flush_buffered_events()
	await _frames()


func _close(node: Node) -> void:
	root.remove_child(node)
	node.free()
	for i in 10:
		await process_frame
		OS.delay_msec(10)


## A game scene without the menus: in the exported game, main.tscn alone would open them.
func _game_scene() -> Node:
	var display := SimDisplay.new()
	var main: Node = MainScene.instantiate()
	main.adopt_display(display, Launch.sandbox(display, 0))
	root.add_child(main)
	return main


## Everything a development key can change in a game scene.
func _state(main: Node) -> Array:
	return [main._show_box, main._speed_label.visible, main._sim.game_id(), main._sim.player_count(),
			main._sim.frame_px(), main._sim.anim_kit_name(), main._notice_label.visible,
			main._notice_label.text]


## Every development key leaves `main` as it was.
func _nothing_happens(main: Node, where: String) -> void:
	for code in Build.DEV_KEYS:
		var before := _state(main)
		await _tap(code)
		_check(_state(main) == before, "%s: %s does nothing" % [where, OS.get_keycode_string(code)])


func _f5_writes(main: Node, where: String) -> void:
	main.replay_dir = ProjectSettings.globalize_path(REPLAY_PATH)
	main._notice_label.visible = false
	await _tap(KEY_F5)
	var text: String = main._notice_label.text
	_check(main._notice_label.visible and text.begins_with("Replay enregistré : %APPDATA%\\")
			and "\nFichier : replay-" in text, "%s: F5 writes the replay (%s)" % [where, text.left(40)])
	for file in DirAccess.get_files_at(REPLAY_PATH):
		DirAccess.remove_absolute(REPLAY_PATH.path_join(file))
	DirAccess.remove_absolute(REPLAY_PATH)


func _f11_toggles(where: String) -> void:
	var settings := root.get_node("Reglages")
	var before: bool = settings.get_value(&"fullscreen")
	await _tap(KEY_F11)
	_check(settings.get_value(&"fullscreen") != before, "%s: F11 still toggles the full screen" % where)


func _exported_direct_game() -> void:
	Build.exported = true
	Build.args = PackedStringArray()
	var main := _game_scene()
	await _frames(3)
	await _nothing_happens(main, "exported, game scene alone")
	await _f11_toggles("exported, game")
	await _f5_writes(main, "exported, game scene alone")
	await _close(main)
	sections_done += 1


func _exported_menu_contexts() -> void:
	Build.exported = true
	Build.args = PackedStringArray()
	var menu: Node = MenuRootScene.instantiate()
	root.add_child(menu)
	await _frames()
	var ids: Array = menu.stack().ids()
	for code in Build.DEV_KEYS.slice(1):
		menu.push(&"main_menu")
		var depth: int = menu.stack().depth()
		await _tap(code)
		_check(menu.game == null and menu.stack().depth() == depth,
				"exported, menus: %s does nothing" % OS.get_keycode_string(code))
		menu.pop()
	_check(menu.stack().ids() == ids, "exported, menus: back where it started")
	# No match: F5 writes nothing and changes nothing.
	# (Not the title, which any key passes.)
	menu.push(&"main_menu")
	var at_main: Array = menu.stack().ids()
	await _tap(KEY_F5)
	_check(menu.game == null and menu.stack().ids() == at_main
			and not DirAccess.dir_exists_absolute(REPLAY_PATH), "exported, main menu: F5 does nothing")
	menu.pop()
	await _f11_toggles("exported, menus")
	var display := SimDisplay.new()
	menu.start_game(display, Launch.sandbox(display, 0))
	display = null
	await _frames(3)
	await _nothing_happens(menu.game, "exported, game started by the menu")
	await _f5_writes(menu.game, "exported, game started by the menu")
	for screen in [&"in_game", &"result", &"game_over"]:
		menu.push(screen)
		await _frames()
		await _nothing_happens(menu.game, "exported, %s screen" % screen)
		var where := "exported, %s screen" % screen
		_check(not menu.game.keys_enabled, "%s: the other keys of the game are off" % where)
		await _f5_writes(menu.game, where)
		_check(menu.game != null and menu.stack().ids() == [screen], "%s: F5 does not act on the screen" % where)
		var label: Label = menu.game._notice_label
		if screen == &"result":
			var card: Control = menu.stack().top().get_node("Card")
			_check(label.get_global_rect().end.y <= card.get_global_rect().position.y,
					"%s: the message is above the card (%s, %s)" % [where, label.get_global_rect(), card.get_global_rect()])
		menu.stack().reset()
		await _frames()
	await _close(menu)
	sections_done += 1


## The folder on screen: under APPDATA it is written with %APPDATA%, elsewhere it stays whole.
func _shown_path() -> void:
	var shown := func(path: String, appdata: String) -> String:
		return load("res://main.gd").without_user("R : " + path, path, appdata, " | ")
	_check(shown.call("C:/u/x/AppData/Roaming/Godot/r\\a.sbr", "c:\\u\\x\\AppData\\Roaming")
			== "R : %APPDATA%\\Godot\\r | a.sbr", "under APPDATA")
	for appdata in ["", "C:/u/y", "C:/u/x/App"]:
		_check(shown.call("C:/u/x/AppData/a.sbr", appdata) == "R : C:/u/x/AppData/a.sbr",
				"not under APPDATA (%s): the whole path" % appdata)
	sections_done += 1


## From the editor, or exported with the argument: the keys work (F1, F3, F7, F4, F10 as witnesses).
func _development(exported: bool, args: PackedStringArray) -> void:
	Build.exported = exported
	Build.args = args
	var where := "exported with --dev-keys" if exported else "editor"
	var main := _game_scene()
	await _frames(3)
	for code in [KEY_F1, KEY_F3, KEY_F7, KEY_F4, KEY_F10]:
		var before := _state(main)
		await _tap(code)
		_check(_state(main) != before, "%s: %s works" % [where, OS.get_keycode_string(code)])
	await _close(main)
	sections_done += 1

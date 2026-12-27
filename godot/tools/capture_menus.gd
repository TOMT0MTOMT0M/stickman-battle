extends Node
## Dev tool (spec 008, criterion 34): writes one PNG per menu screen and per state, at the window size
## given by --size (default 1920x1080; another size writes into <out>/WxH/).
## Not part of the game nor of the CI. Run it WITH a window (not --headless), see
## scripts/dev/capture-menus.sh:
##   godot --path godot res://tools/capture_menus.tscn -- --out=<folder> [--size=1280x800] [--lang=en]
## The settings are always the default ones: the menus are in French unless --lang (fr, en, es)
## says otherwise, never in the player's choice. With --lang the files go to a "<lang>" subfolder.
## `--result=yes` writes only the result screen over two real local matches played to their end by a
## small script (result-sabre.png, result-last_stand-8.png).
## `--only=<screen id>` writes that screen alone.
## It walks MenuScreens.LIST: a screen added later is captured without touching this file.
## The picture is taken from the real window, resized to --size=WxH (default 1920x1080), with the
## project's own stretch (canvas_items, expand) and the same bands as the game (bands.gd, layer 10),
## so it shows what a window of that size really shows. In 1280x800 that is a 16:9 zone of
## 1280x720 with 40 px bands above and below. Files of another size go to a "WxH" subfolder.
## Files: <screen id>.png (initial focus), <screen id>-focus-<n>.png (n-th focusable control, from
## the second), then one file per entry of STATES that applies to the screen.

const MenuScreens := preload("res://menus/menu_screens.gd")
const MenuScreen := preload("res://menus/menu_screen.gd")
const Bands := preload("res://bands.gd")
const MenuText := preload("res://menus/menu_text.gd")
const MenuStack := preload("res://menus/menu_stack.gd")
const Launch := preload("res://launch.gd")
const ArenaText := preload("res://menus/arena_text.gd")
const BACKGROUND := Color("#1E2230")  # same as main.gd BACKGROUND
var SIZE := Vector2i(1920, 1080)
const SETTLE_FRAMES := 4

## Extensible list of extra states: [suffix, Callable(screen: Control) -> bool]. The callable puts
## the screen in the state and returns true, or returns false when the screen has no such state
## (then nothing is written). Add a line here when a state exists (launch error, in-game menu...).
## Missing today: a launch refusal, the gamepad help bar, and the in_game and game_over screens over
## a real game (they are captured alone): nothing is faked.
var STATES: Array = [["flag", _select_flag], ["random", _choose_random], ["random-gamepad", _press_gamepad]]

var _out := ""
var _written: Array[String] = []


func _arg(name: String, default: String) -> String:
	for a in OS.get_cmdline_user_args():
		if a.begins_with("--%s=" % name):
			return a.substr(name.length() + 3)
	return default


func _ready() -> void:
	if DisplayServer.get_name() == "headless":
		printerr("capture_menus: needs a window to render, do not run it with --headless.")
		get_tree().quit(2)
		return
	var parts := _arg("size", "1920x1080").split("x")
	if parts.size() != 2 or not parts[0].is_valid_int() or not parts[1].is_valid_int():
		printerr("capture_menus: bad --size, expected WxH (for instance 1280x800).")
		get_tree().quit(2)
		return
	SIZE = Vector2i(int(parts[0]), int(parts[1]))
	if SIZE.x < 1 or SIZE.y < 1:
		printerr("capture_menus: bad --size, both sides must be positive.")
		get_tree().quit(2)
		return
	_out = _arg("out", ProjectSettings.globalize_path("res://../docs/menus"))
	if SIZE != Vector2i(1920, 1080):
		_out += "/%dx%d" % [SIZE.x, SIZE.y]
	var lang := _arg("lang", "")
	var settings := get_node_or_null(^"/root/Reglages")
	if settings != null:
		settings.use_test_path("user://settings_capture.cfg")
	MenuText.set_language(lang)
	if not lang.is_empty():
		_out += "/%s" % MenuText.language()
	DirAccess.make_dir_recursive_absolute(_out)
	# Real window of the asked size, whatever project.godot says (it is not modified).
	# Setting the mode, even unchanged, makes Windows activate the window.
	if get_window().mode != Window.MODE_WINDOWED:
		DisplayServer.window_set_mode(DisplayServer.WINDOW_MODE_WINDOWED)
	get_window().size = SIZE
	# Stay on the screen the window opened on (scripts/dev/capture-fenetre.sh picks it); the
	# offset keeps the frame off the screen next door.
	get_window().position = DisplayServer.screen_get_position(get_window().current_screen) \
			+ Vector2i(8, 32)
	for i in 10:
		await get_tree().process_frame
	await _run()


## The language flag of the main menu, selected.
func _select_flag(screen: Control) -> bool:
	var flag := screen.get_node_or_null(^"Flag") as Control
	if flag == null:
		return false
	flag.grab_focus()
	return true


## The arenas of the Solo screen both at random, the first one selected.
func _choose_random(screen: Control) -> bool:
	if screen.screen_id != &"solo":
		return false
	for row in ["List/LastStandArena", "List/SabreArena"]:
		screen.get_node(row).grab_focus()
		while screen.get_node(row).value_label != ArenaText.label(Launch.RANDOM_ARENA):
			screen.get_node(row).stepped.emit(-1)
	return true


## The same with the gamepad as the last device: a press that moves nothing.
func _press_gamepad(screen: Control) -> bool:
	if screen.screen_id != &"solo":
		return false
	var event := InputEventJoypadButton.new()
	event.button_index = JOY_BUTTON_BACK
	event.pressed = true
	Input.parse_input_event(event)
	return true


func _run() -> void:
	if _arg("result", "") == "yes":
		var sabre_ok := await _capture_result("result-sabre", Launch.sabre_local)
		var last_ok := await _capture_result("result-last_stand-8",
				func(sim): return Launch.last_stand_local(sim, 8))
		print("CAPTURE done: %d files in %s" % [_written.size(), _out])
		get_tree().quit(0 if sabre_ok and last_ok else 1)
		return
	var ids: Array = MenuScreens.LIST.keys()
	ids.sort_custom(func(a, b): return String(a) < String(b))
	var only := _arg("only", "")
	if not only.is_empty():
		ids = ids.filter(func(id): return String(id) == only)
	var failed := false
	for id in ids:
		if not await _capture_screen(id):
			failed = true
	print("CAPTURE done: %d files in %s" % [_written.size(), _out])
	get_tree().quit(1 if failed or _written.is_empty() else 0)


## A real local match started like a launch button does, played to its end, then the screen the
## menu opens by itself over it.
func _capture_result(name: String, launch: Callable) -> bool:
	var root: Node = load("res://menus/menu_root.tscn").instantiate()
	add_child(root)
	var sim := SimDisplay.new()
	root.start_game(sim, launch.call(sim))
	for i in 10:
		await get_tree().process_frame
	var ok := _finish_match(sim)
	if not ok:
		printerr("capture_menus: the match of %s did not end" % name)
	# A wait in time, not in frames: the screen comes after `result_delay` seconds.
	var start := Time.get_ticks_msec()
	while ok and root.stack().is_empty() and Time.get_ticks_msec() - start < 10000:
		await get_tree().process_frame
	if ok and root.stack().is_empty():
		printerr("capture_menus: no result screen for %s" % name)
		ok = false
	if ok:
		for i in 60:
			await get_tree().process_frame
		await _settle()
		ok = _save(get_viewport(), name)
	root.queue_free()
	await get_tree().process_frame
	return ok


## Player 1 plays alone against still players and wins standing. At the Last Stand it goes to the
## middle of the platform (the part that stays), waits for the others to fall as it shrinks, then
## strikes from there the ones left, without ever following them off. All the steps run at once.
func _finish_match(sim: SimDisplay) -> bool:
	var last_stand := sim.game_id() == 2
	var wait := 6000 if last_stand else 0
	for i in 60000:
		if sim.match_over():
			sim.test_clear_input()
			return true
		var me: Vector2 = sim.player_feet_px(0)
		var gap := INF
		for slot in range(1, sim.player_count()):
			var at: Vector2 = sim.player_feet_px(slot)
			# Only a player standing on the floor or the platform: one knocked off is left alone.
			if absf(at.y - me.y) < 1.0 and absf(at.x - me.x) < absf(gap):
				gap = at.x - me.x
		var way := 0
		if i < wait and absf(838.0 - me.x) > 8.0:
			way = int(signf(838.0 - me.x))
		elif i >= wait and gap != INF and (absf(gap) > 60.0 or sim.player_facing(0) != int(signf(gap))):
			way = int(signf(gap))
		sim.test_set_input(way, 0, 0, 0)
		sim.test_set_action(2 if i >= wait and way == 0 and gap != INF and i % 30 == 0 else 0)
		if not sim.update(1.0 / 60.0, null):
			return false
	return false


func _capture_screen(id: StringName) -> bool:
	var vp: Viewport = get_viewport()
	var bands_layer := CanvasLayer.new()
	bands_layer.layer = 10
	var bands: Node2D = Bands.new()
	bands.color = BACKGROUND
	bands_layer.add_child(bands)
	add_child(bands_layer)
	var root: Node = load("res://menus/menu_root.tscn").instantiate()
	add_child(root)  # opens MenuScreens.ROOT
	if id != MenuScreens.ROOT:
		root.push(id)
		root.finish_transitions()  # no picture in the middle of the slide
	var screen: Control = root.stack().top()
	if screen == null or screen.screen_id != id:
		printerr("capture_menus: could not open screen %s" % id)
		root.queue_free()
		bands_layer.queue_free()
		return false
	await _settle()
	var ok := _save(vp, "%s" % id)
	# A control beside the list (the flag) has its own state: the "-focus-n" numbers count the list.
	var focusables := MenuScreen.focusables(screen).filter(
			func(c: Control) -> bool: return not c.is_in_group(MenuStack.OUTSIDE_LIST))
	for i in range(1, focusables.size()):
		focusables[i].grab_focus()
		await _settle()
		ok = _save(vp, "%s-focus-%d" % [id, i + 1]) and ok
	for state in STATES:
		if state[1].call(screen):
			await _settle()
			ok = _save(vp, "%s-%s" % [id, state[0]]) and ok
	root.queue_free()
	bands_layer.queue_free()
	await get_tree().process_frame
	return ok


func _settle() -> void:
	for i in SETTLE_FRAMES:
		await get_tree().process_frame
	await RenderingServer.frame_post_draw


func _save(vp: Viewport, name: String) -> bool:
	var img := vp.get_texture().get_image()
	if img == null or img.get_size() != SIZE:
		printerr("capture_menus: no image for %s" % name)
		return false
	var path := "%s/%s.png" % [_out, name]
	if img.save_png(path) != OK:
		printerr("capture_menus: cannot write %s" % path)
		return false
	_written.append(path)
	print("CAPTURE %s" % path)
	return true

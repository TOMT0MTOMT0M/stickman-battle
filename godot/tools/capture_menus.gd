extends Node
## Dev tool (spec 008, criterion 34): writes one PNG per menu screen and per state, at the window size
## given by --size (default 1920x1080; another size writes into <out>/WxH/).
## Not part of the game nor of the CI. Run it WITH a window (not --headless), see
## scripts/dev/capture-menus.sh:
##   godot --path godot res://tools/capture_menus.tscn -- --out=<folder> [--size=1280x800] [--lang=en]
## The settings are always the default ones: the menus are in French unless --lang (fr, en, es)
## says otherwise, never in the player's choice. With --lang the files go to a "<lang>" subfolder.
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
const BACKGROUND := Color("#1E2230")  # same as main.gd BACKGROUND
var SIZE := Vector2i(1920, 1080)
const SETTLE_FRAMES := 4

## Extensible list of extra states: [suffix, Callable(screen: Control) -> bool]. The callable puts
## the screen in the state and returns true, or returns false when the screen has no such state
## (then nothing is written). Add a line here when a state exists (launch error, in-game menu...).
## Missing today: a launch refusal, the gamepad help bar, and the in_game and game_over screens over
## a real game (they are captured alone): nothing is faked.
var STATES: Array = [["flag", _select_flag]]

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


func _run() -> void:
	var ids: Array = MenuScreens.LIST.keys()
	ids.sort_custom(func(a, b): return String(a) < String(b))
	var failed := false
	for id in ids:
		if not await _capture_screen(id):
			failed = true
	print("CAPTURE done: %d files in %s" % [_written.size(), _out])
	get_tree().quit(1 if failed else 0)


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

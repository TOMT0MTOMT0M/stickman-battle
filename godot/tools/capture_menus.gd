extends Node
## Dev tool (spec 008, criterion 34): writes one 1920x1080 PNG per menu screen and per state.
## Not part of the game nor of the CI. Run it WITH a window (not --headless), see
## scripts/dev/capture-menus.sh:
##   godot --path godot res://tools/capture_menus.tscn -- --out=<folder>
## It walks MenuScreens.LIST: a screen added later is captured without touching this file.
## The picture is taken from a 1920x1080 SubViewport, so the size does not depend on the screen,
## on the window, nor on the fullscreen mode of project.godot.
## Files: <screen id>.png (initial focus), <screen id>-focus-<n>.png (n-th focusable control, from
## the second), then one file per entry of STATES that applies to the screen.

const MenuScreens := preload("res://menus/menu_screens.gd")
const MenuScreen := preload("res://menus/menu_screen.gd")
const SIZE := Vector2i(1920, 1080)
const SETTLE_FRAMES := 4

## Extensible list of extra states: [suffix, Callable(screen: Control) -> bool]. The callable puts
## the screen in the state and returns true, or returns false when the screen has no such state
## (then nothing is written). Add a line here when a state exists (launch error, in-game menu...).
## Missing today: a launch refusal, the gamepad help bar, and the in_game and game_over screens over
## a real game (they are captured alone): nothing is faked.
var STATES: Array = []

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
	_out = _arg("out", ProjectSettings.globalize_path("res://../docs/menus"))
	DirAccess.make_dir_recursive_absolute(_out)
	# Fixed small window, whatever project.godot says (it is not modified).
	DisplayServer.window_set_mode(DisplayServer.WINDOW_MODE_WINDOWED)
	DisplayServer.window_set_size(Vector2i(640, 360))
	await _run()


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
	var vp := SubViewport.new()
	vp.size = SIZE
	vp.transparent_bg = false
	vp.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	add_child(vp)
	var root: Node = load("res://menus/menu_root.tscn").instantiate()
	vp.add_child(root)  # opens MenuScreens.ROOT
	if id != MenuScreens.ROOT:
		root.push(id)
	var screen: Control = root.stack().top()
	if screen == null or screen.screen_id != id:
		printerr("capture_menus: could not open screen %s" % id)
		vp.queue_free()
		return false
	await _settle()
	var ok := _save(vp, "%s" % id)
	var focusables := MenuScreen.focusables(screen)
	for i in range(1, focusables.size()):
		focusables[i].grab_focus()
		await _settle()
		ok = _save(vp, "%s-focus-%d" % [id, i + 1]) and ok
	for state in STATES:
		if state[1].call(screen):
			await _settle()
			ok = _save(vp, "%s-%s" % [id, state[0]]) and ok
	root.queue_free()
	vp.queue_free()
	await get_tree().process_frame
	return ok


func _settle() -> void:
	for i in SETTLE_FRAMES:
		await get_tree().process_frame
	await RenderingServer.frame_post_draw


func _save(vp: SubViewport, name: String) -> bool:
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

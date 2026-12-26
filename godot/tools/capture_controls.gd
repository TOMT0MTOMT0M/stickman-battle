extends Node
## Dev tool (spec 008, tasks 28 and 29): PNG of the TOUCHES page in its states, in a real window
## (never --headless). The settings go to a test file, the real one is not written.
##   godot --path godot --windowed res://tools/capture_controls.tscn -- --out=<folder>

const MenuRootScene := preload("res://menus/menu_root.tscn")
const Launch := preload("res://launch.gd")
const Bands := preload("res://bands.gd")
const TEST_PATH := "user://capture_controls.cfg"
const SIZE := Vector2i(1920, 1080)

var _out := ""
var _menu: Node


func _ready() -> void:
	if DisplayServer.get_name() == "headless":
		printerr("capture_controls: needs a window, do not run it with --headless.")
		get_tree().quit(2)
		return
	for a in OS.get_cmdline_user_args():
		if a.begins_with("--out="):
			_out = a.substr(6)
	if _out.is_empty():
		_out = ProjectSettings.globalize_path("res://../target/captures-touches")
	DirAccess.make_dir_recursive_absolute(_out)
	var settings := get_node(^"/root/Reglages")
	settings.use_test_path(TEST_PATH)
	# Setting the mode, even unchanged, makes Windows activate the window.
	if get_window().mode != Window.MODE_WINDOWED:
		DisplayServer.window_set_mode(DisplayServer.WINDOW_MODE_WINDOWED)
	get_window().size = SIZE
	# Stay on the screen the window opened on (scripts/dev/capture-fenetre.sh picks it); the
	# offset keeps the frame off the screen next door.
	get_window().position = DisplayServer.screen_get_position(get_window().current_screen) \
			+ Vector2i(8, 32)
	await _settle(20)
	await _run()
	DirAccess.remove_absolute(TEST_PATH)
	get_tree().quit()


func _run() -> void:
	var layer := CanvasLayer.new()
	layer.layer = 10
	var bands: Node2D = Bands.new()
	bands.color = Color("#1E2230")
	layer.add_child(bands)
	add_child(layer)
	_menu = MenuRootScene.instantiate()
	add_child(_menu)
	_menu.push(&"options")
	_menu.finish_transitions()  # no picture in the middle of a slide
	await _settle(4)
	await _save("0-options")
	_menu.push(&"options_controls")
	_menu.finish_transitions()
	await _key(KEY_DOWN)
	await _key(KEY_UP)
	var page: Control = _menu.stack().top()
	page.rows[&"left"].grab_focus()
	await _save("1-keyboard")
	page.rows[&"reset"].grab_focus()
	await _save("1b-keyboard-reset-focus")
	page.rows[&"jump"].grab_focus()
	await _key(KEY_ENTER)
	await _save("2-capture")
	await _key(KEY_F5)
	await _save("3-refused-reserved")
	await _wheel()
	await _save("3b-refused-wheel")
	await _key(KEY_ESCAPE)
	page.rows[&"parry"].grab_focus()
	await _key(KEY_ENTER)
	await _key(KEY_SPACE)
	await _save("4-swap")
	page.rows[&"pause"].grab_focus()
	await _key(KEY_ENTER)
	await _save("5-capture-pause")
	await _key(KEY_A)
	await _save("5b-pause-held")
	await _pad(JOY_BUTTON_DPAD_UP)
	page.rows[&"jump"].grab_focus()
	await _save("6-gamepad")
	page.rows[&"dead_zone"].grab_focus()
	await _save("6b-gamepad-dead-zone")
	page.rows[&"parry"].grab_focus()
	await _pad(JOY_BUTTON_A)
	await _save("7-gamepad-capture")
	await _pad(JOY_BUTTON_A)
	await _save("8-gamepad-swap")
	_menu.stack().reset()
	await _settle(2)
	# Over a running game.
	var display := SimDisplay.new()
	_menu.start_game(display, Launch.sandbox(display, 0))
	await _settle(30)
	await _key(KEY_ESCAPE)
	_menu.stack().top().get_node("List/Options").grab_focus()
	await _key(KEY_ENTER)
	_menu.finish_transitions()
	_menu.stack().top().get_node("List/Controls").grab_focus()
	await _key(KEY_ENTER)
	_menu.finish_transitions()
	await _save("9-in-game")
	_menu.leave_game()
	_menu.queue_free()
	await _settle(6)


func _key(code: int) -> void:
	for down in [true, false]:
		var event := InputEventKey.new()
		event.physical_keycode = code
		event.keycode = code
		event.pressed = down
		Input.parse_input_event(event)
		await _settle(2)


func _pad(button: int) -> void:
	for down in [true, false]:
		var event := InputEventJoypadButton.new()
		event.button_index = button
		event.pressed = down
		Input.parse_input_event(event)
		await _settle(2)


## A wheel notch is a press and its release.
func _wheel() -> void:
	for down in [true, false]:
		var event := InputEventMouseButton.new()
		event.button_index = MOUSE_BUTTON_WHEEL_UP
		event.pressed = down
		Input.parse_input_event(event)
		await _settle(2)


func _settle(frames: int) -> void:
	for i in frames:
		await get_tree().process_frame


func _save(name: String) -> void:
	await _settle(6)
	await RenderingServer.frame_post_draw
	var path := "%s/%s.png" % [_out, name]
	get_viewport().get_texture().get_image().save_png(path)
	print("CAPTURE %s" % path)

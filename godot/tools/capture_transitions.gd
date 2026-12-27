extends Node
## Dev tool (spec 008, criterion 45): a short ordered set of PNG of the menu transitions, for a
## judge that only reads pictures. The time of the transitions is given by this tool, so each
## picture is an exact step. Run it WITH a window (not --headless), after --:
##   godot --path godot res://tools/capture_transitions.tscn -- --out=<folder>
## Files: 1x-ouverture-pasNN (main menu -> options), 2x-retour-pasNN (back), 3x-fondu-pasNN
## (launch screen -> game), 39-jeu-premiere-image.

const MenuRootScene := preload("res://menus/menu_root.tscn")
const Launch := preload("res://launch.gd")
const SIZE := Vector2i(1280, 720)

var _out := ""
var _menu: Node
var _now := 1_000_000
var _from := 0
var _failed := false


func _ready() -> void:
	if DisplayServer.get_name() == "headless":
		printerr("capture_transitions: needs a window to render, do not run it with --headless.")
		get_tree().quit(2)
		return
	_out = ProjectSettings.globalize_path("res://../target/captures-transitions")
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--out="):
			_out = arg.substr("--out=".length())
	DirAccess.make_dir_recursive_absolute(_out)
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
	_menu = MenuRootScene.instantiate()
	add_child(_menu)
	_menu.transitions().clock = func() -> int: return _now
	await _run()
	get_tree().quit(1 if _failed else 0)


func _run() -> void:
	_menu.push(&"main_menu")
	await get_tree().process_frame
	_menu.finish_transitions()

	# Opening: the options arrive from the right.
	_from = _now
	_menu.push(&"options")
	var index := 10
	for step in [0, 2, 4, 6, 9, 12]:
		await _shot(step, "%d-ouverture-pas%02d" % [index, step])
		index += 1

	# Back: the main menu arrives from the left.
	_from = _now
	_menu.pop()
	index = 20
	for step in [1, 5, 12]:
		await _shot(step, "%d-retour-pas%02d" % [index, step])
		index += 1

	# Into a game: black, then the game at once.
	_menu.push(&"launch")
	await get_tree().process_frame
	_menu.finish_transitions()
	var display := SimDisplay.new()
	_from = _now
	_menu.launch_game(display, Launch.sandbox(display, 0))
	display = null
	index = 30
	for step in [0, 5, 10, 15, 18]:
		await _shot(step, "%d-fondu-pas%02d" % [index, step])
		index += 1
	while _menu.game == null:
		await get_tree().process_frame
	await RenderingServer.frame_post_draw
	_save("39-jeu-premiere-image")


func _shot(step: int, file: String) -> void:
	await get_tree().process_frame
	_now = _from + step * 1_000_000 / 60
	_menu.transitions().tick()
	await RenderingServer.frame_post_draw
	_save(file)


func _save(file: String) -> void:
	var image := get_viewport().get_texture().get_image()
	var path := "%s/%s.png" % [_out, file]
	if image == null or image.save_png(path) != OK:
		printerr("capture_transitions: cannot write %s" % path)
		_failed = true
		return
	print("CAPTURE %s %s" % [path, image.get_size()])

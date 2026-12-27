extends SceneTree
## Menu screens (spec 008, criteria 2 to 4 and the start of 24; ADR 0018): the list matches the
## folder, every screen opens from the root through its buttons with a valid initial focus, the
## interface ignores the game camera, and `--menu` is read by one function.
## Run: godot --headless --path godot --script res://tests/menu_screens_test.gd

const MenuScreen := preload("res://menus/menu_screen.gd")
const MenuScreens := preload("res://menus/menu_screens.gd")
const MenuRootScene := preload("res://menus/menu_root.tscn")
const SCREENS_DIR := "res://menus/screens"

var failures := 0


func _init() -> void:
	await process_frame
	_list_matches_folder()
	await _every_screen_opens_from_the_root()
	await _camera_does_not_move_the_interface()
	_start_argument()
	if failures == 0:
		print("menu screens ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


# --- criterion 2 ---

func _list_matches_folder() -> void:
	var in_folder := {}
	for file in DirAccess.get_files_at(SCREENS_DIR):
		# Exported projects list `.remap` files: the name without it is the scene.
		var name := file.trim_suffix(".remap")
		if name.ends_with(".tscn"):
			in_folder[SCREENS_DIR + "/" + name] = true
	var listed := {}
	for id in MenuScreens.LIST:
		var path: String = MenuScreens.LIST[id]
		listed[path] = true
		_check(ResourceLoader.exists(path), "%s: the scene %s exists" % [id, path])
		_check(in_folder.has(path), "%s: %s is in the screens folder" % [id, path])
	for path in in_folder:
		_check(listed.has(path), "%s is in the folder but missing from MenuScreens.LIST" % path)
	_check(MenuScreens.LIST.has(MenuScreens.ROOT), "ROOT is in LIST")


# --- criteria 3 and 4 ---

## Opens every screen of the list by activating buttons, starting from the root screen.
func _every_screen_opens_from_the_root() -> void:
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	var stack: Node = menu.stack()
	var reached := {}
	await _explore(stack, reached)
	for id in MenuScreens.LIST:
		# These open over a running game (Escape, the end of a game), not from a button:
		# menu_return_test.gd.
		# "result" opens at the end of a local match: menu_result_test.gd.
		# "quit_game" opens on back from the title, which has no button: menu_keys_test.gd.
		if id in [&"in_game", &"game_over", &"result", &"quit_confirm", &"quit_game"]:
			continue
		_check(reached.has(id), "%s opens from the root through buttons" % id)
	root.remove_child(menu)
	menu.free()
	await process_frame


func _explore(stack: Node, reached: Dictionary) -> void:
	var screen: Control = stack.top()
	var id: StringName = stack.ids()[-1]
	reached[id] = true
	_check_focus(screen, "%s on opening" % id)
	if id == &"title":
		# The title screen has no button: any key opens the main menu.
		await _press_any_key()
		if stack.depth() > 1:
			await _explore(stack, reached)
			stack.pop()
			await process_frame
			_check_focus(screen, "%s on return" % id)
		return
	for button in _buttons(screen):
		# A launch button starts a game (or calls Steam): menu_launch_test.gd presses those.
		if button.disabled or button.is_in_group(&"launches"):
			continue
		var depth: int = stack.depth()
		button.pressed.emit()
		await process_frame
		if stack.depth() > depth:
			await _explore(stack, reached)
			# A screen can close itself (its Back button): pop only if it is still there.
			if stack.depth() > depth:
				stack.pop()
				await process_frame
			_check_focus(screen, "%s on return" % id)


func _press_any_key() -> void:
	var e := InputEventKey.new()
	e.keycode = KEY_SPACE
	e.physical_keycode = KEY_SPACE
	e.pressed = true
	Input.parse_input_event(e)
	Input.flush_buffered_events()
	var up := e.duplicate()
	up.pressed = false
	Input.parse_input_event(up)
	Input.flush_buffered_events()
	await process_frame


## Exactly one visible, enabled control has the focus, and it belongs to `screen`.
func _check_focus(screen: Control, label: String) -> void:
	var owner := root.gui_get_focus_owner()
	_check(owner != null, "%s: a control has the focus" % label)
	if owner != null:
		_check(owner == screen or screen.is_ancestor_of(owner), "%s: the focus is inside the screen" % label)
		_check(MenuScreen.can_focus(owner), "%s: the focused control is visible and enabled" % label)


func _buttons(node: Node) -> Array[BaseButton]:
	var out: Array[BaseButton] = []
	if node is BaseButton:
		out.append(node)
	for child in node.get_children():
		out.append_array(_buttons(child))
	return out


# --- ADR 0018, point 1: layer 16 and the camera ---

func _camera_does_not_move_the_interface() -> void:
	var camera := Camera2D.new()
	camera.zoom = Vector2(2, 2)
	camera.position = Vector2(700, -300)
	root.add_child(camera)
	camera.make_current()
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	await process_frame
	var ui: Control = menu.ui_root()
	var origin := ui.get_global_transform_with_canvas().origin
	_check(origin.is_equal_approx(ui.get_global_transform().origin),
			"the camera does not move the interface (canvas transform %s)" % origin)
	_check(ui.size == Vector2(1920, 1080), "UiRoot is 1920 x 1080 (%s)" % ui.size)
	root.remove_child(menu)
	menu.free()
	root.remove_child(camera)
	camera.free()
	await process_frame


# --- start-up (criterion 24, start) ---

func _start_argument() -> void:
	# `_wants_menu` is static: no scene is built, nothing to free.
	var main = load("res://main.gd")
	_check(main._wants_menu(PackedStringArray(["--menu"])), "--menu opens the menu")
	_check(not main._wants_menu(PackedStringArray()), "no argument: no menu")
	_check(not main._wants_menu(PackedStringArray(["--box", "--report-file=x"])), "other arguments: no menu")
	for launch_argument in ["--duel=udp", "--room=steam", "--track", "--box", "--arena=ledges"]:
		_check(not main._wants_menu(PackedStringArray(["--menu", launch_argument])),
				"%s wins over --menu" % launch_argument)
	for setting in ["--report-file=r.txt", "--quit-after=5", "--anim-kit=a", "--provoke-panic"]:
		_check(main._wants_menu(PackedStringArray(["--menu", setting])), "%s keeps --menu" % setting)
	# Exported game (spec 015): the menus without --menu; launch arguments still win.
	_check(main._wants_menu(PackedStringArray(), true), "exported, no argument: menu")
	_check(main._wants_menu(PackedStringArray(["--report-file=r.txt"]), true),
			"exported, a setting: menu")
	_check(main._wants_menu(PackedStringArray(["--dev-keys"]), true), "exported, --dev-keys: menu")
	for launch_argument in ["--duel=udp", "--room=steam", "--track", "--box", "--arena=ledges"]:
		_check(not main._wants_menu(PackedStringArray([launch_argument]), true),
				"exported, %s starts the game directly" % launch_argument)

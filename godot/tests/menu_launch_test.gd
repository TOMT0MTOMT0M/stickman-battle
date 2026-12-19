extends SceneTree
## Launch from the menu (spec 008, criteria 22 to 24; ADR 0018, section 3). Task 6: the two local
## modes enter a game through the menu, with the code of the command line arguments (launch.gd).
## Task 7 (below): the entry forms and the bridge's refusals.
## No display. No real duration, except the UDP group of `_group_udp` (the handshake needs a few
## milliseconds of real time, as in room_udp_test.gd).
## Run: godot --headless --path godot --script res://tests/menu_launch_test.gd

const Launch := preload("res://launch.gd")
const MenuScreens := preload("res://menus/menu_screens.gd")
const MenuRootScene := preload("res://menus/menu_root.tscn")
const MainScene := preload("res://main.tscn")

var failures := 0


func _init() -> void:
	await process_frame
	_started_rule()
	_main_holds_no_launch_logic()
	await _local_modes()
	if failures == 0:
		print("menu launch ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


# --- helpers ---

func _key(code: Key, down: bool) -> void:
	var e := InputEventKey.new()
	e.keycode = code
	e.physical_keycode = code
	e.pressed = down
	Input.parse_input_event(e)
	Input.flush_buffered_events()


func _enter() -> void:
	_key(KEY_ENTER, true)
	_key(KEY_ENTER, false)
	await process_frame


func _focus() -> Control:
	return root.gui_get_focus_owner()


func _open_menu() -> Node:
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	return menu


func _close(node: Node) -> void:
	root.remove_child(node)
	node.free()
	# A few frames: the game scene's sounds and nodes leave before the next test.
	for i in 3:
		await process_frame


## A scene of main.tscn started by arguments (none here): the sandbox of `_start_game(0)`.
func _main_by_arguments() -> Node:
	var main := MainScene.instantiate()
	root.add_child(main)
	await process_frame
	return main


# --- launch.gd ---

func _started_rule() -> void:
	_check(Launch.started({"ok": true, "message": ""}), "ok without duel: started")
	_check(Launch.started({"ok": true, "message": "", "duel": true}), "ok and duel: started")
	_check(not Launch.started({"ok": true, "message": "id", "duel": false}), "ok but no duel: not started")
	_check(not Launch.started({"ok": false, "message": "no"}), "refused: not started")
	_check(not Launch.started({"ok": false, "duel": true}), "refused with duel: not started")


## Criterion 23: main.gd launches only through launch.gd (no `_sim.start(...)` and the like).
func _main_holds_no_launch_logic() -> void:
	var source := FileAccess.get_file_as_string("res://main.gd")
	var direct := RegEx.create_from_string("_sim\\.(start|toggle_sabre|start_duel_udp|start_duel_steam|start_room_udp|start_room_steam)\\(")
	_check(direct.search(source) == null, "main.gd calls a launch method of the bridge directly")
	# The guard bites: the pattern finds what launch.gd does.
	var launch_source := FileAccess.get_file_as_string("res://launch.gd")
	_check(RegEx.create_from_string("sim\\.start\\(").search(launch_source) != null, "guard: launch.gd holds the call")
	for mode in ["sandbox", "sabre_local", "duel_udp", "duel_steam", "room_udp", "room_steam"]:
		_check(source.contains("Launch." + mode + "("), "main.gd uses Launch.%s" % mode)


# --- task 6: the local modes through the menu ---

func _local_modes() -> void:
	# The reference: what the arguments do (the sandbox of the plain scene).
	var by_arguments := await _main_by_arguments()
	var reference: SimDisplay = by_arguments._sim
	_check(reference.game_id() == 0 and reference.player_count() > 0, "the plain scene runs the sandbox")
	var frame: Rect2 = reference.frame_px()
	var solids: Array = reference.solids_px()
	await _close(by_arguments)

	# Sandbox.
	var menu := await _open_menu()
	var screen: Control = menu.push(&"launch")
	await process_frame
	_check(menu.stack().top() == screen and menu.game == null, "the launch screen is open, no game")
	_check(_focus() == screen.initial_focus(), "the launch screen has its initial focus")
	await _enter()
	_check(menu.game != null and menu.game.is_inside_tree(), "sandbox: a game scene is running")
	_check(menu.stack().is_empty(), "sandbox: the stack is empty")
	_check(menu.game.get_parent() == menu.get_node("GameHost"), "sandbox: the game is under GameHost")
	_check(not menu.get_node("Layer/Background").visible, "sandbox: the menu background is gone")
	var sim: SimDisplay = menu.sim
	_check(menu.game._sim == sim and menu.game._adopted, "sandbox: the scene adopted the display")
	_check(sim.game_id() == 0 and sim.online_status() == "offline", "sandbox: the local sandbox")
	_check(sim.frame_px() == frame and sim.solids_px() == solids, "sandbox: the same arena as by arguments")
	var steps := sim.step_count()
	for i in 5:
		await process_frame
	_check(sim.step_count() > steps, "sandbox: the game runs")
	await _close(menu)

	# Sabre local.
	menu = await _open_menu()
	screen = menu.push(&"launch")
	await process_frame
	screen.get_node("List/Sabre").grab_focus()
	await _enter()
	_check(menu.game != null and menu.sim.game_id() == 1, "sabre: the Sabre runs")
	_check(menu.stack().is_empty(), "sabre: the stack is empty")
	_check(menu.game._notice_label.visible and not menu.game._notice_label.text.is_empty(),
			"sabre: the bridge's message is shown as a notice (%s)" % menu.game._notice_label.text)
	var sabre_reference := SimDisplay.new()
	_check(Launch.sabre_local(sabre_reference)["message"] == menu.game._notice_label.text,
			"sabre: the same message as launch.gd gives")
	await _close(menu)

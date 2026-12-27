extends SceneTree
## Result screen of a local match (spec 008, criterion 31, second half; Hugo, answer 58): opened
## once after a real local match, the three choices, held presses ignored, nothing online, in the
## sandbox or after a panic. No display. The match is played by calling the bridge's step directly.
## Run: godot --headless --path godot --script res://tests/menu_result_test.gd

const Build := preload("res://build.gd")
const Launch := preload("res://launch.gd")
const MenuScreen := preload("res://menus/menu_screen.gd")
const MenuRootScene := preload("res://menus/menu_root.tscn")

const FAKE_SIM := "extends RefCounted\nvar status := \"offline\"\nvar over := true\nvar kind := 1\nfunc online_status(): return status\nfunc failure_message(): return \"\"\nfunc match_over(): return over\nfunc game_id(): return kind\nfunc player_count(): return 2\nfunc arena_choice(): return \"flat\"\nfunc write_report_on_exit():\n\treturn {\"message\": \"\"}\n"
const FAKE_GAME := "extends Node\nvar keys_enabled := true\n"

var failures := 0
var sections_done := 0


func _init() -> void:
	await process_frame
	root.size = Vector2i(1920, 1080)
	await _real_match_and_rematch()
	await _three_choices()
	await _never()
	await _exported_game()
	_check(sections_done == 4, "every part of the test ran to its end (%d of 4)" % sections_done)
	if failures == 0:
		print("menu result ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


# --- helpers ---

func _send(event: InputEvent) -> void:
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func _key(code: Key, down: bool) -> void:
	var e := InputEventKey.new()
	e.keycode = code
	e.physical_keycode = code
	e.pressed = down
	_send(e)


func _pad(button: JoyButton, down: bool) -> void:
	var e := InputEventJoypadButton.new()
	e.button_index = button
	e.pressed = down
	_send(e)


func _mouse(at: Vector2, down: bool, button := MOUSE_BUTTON_LEFT) -> void:
	var e := InputEventMouseButton.new()
	e.button_index = button
	e.pressed = down
	e.position = at
	e.global_position = at
	_send(e)


func _frames(count: int) -> void:
	for i in count:
		await process_frame
		OS.delay_msec(20)


func _open_menu() -> Node:
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	return menu


func _close(menu: Node) -> void:
	root.remove_child(menu)
	menu.free()
	for i in 30:
		await process_frame
		OS.delay_msec(10)


## A menu with a real local Last Stand of 2 players, started like a launch button does.
func _menu_with_last_stand() -> Node:
	var menu := await _open_menu()
	var display := SimDisplay.new()
	var result := Launch.last_stand_local(display, 2)
	menu.start_game(display, result)
	await _frames(3)
	return menu


## Player 1 walks off the stage: the steps are run at once, without waiting for real time.
func _finish_match(menu: Node) -> void:
	menu.sim.test_set_input(-1, 0, 0, 0)
	for i in 3000:
		if menu.sim.match_over():
			break
		menu.sim.update(1.0 / 60.0, null)
	_check(menu.sim.match_over(), "the match is over")


func _wait_for_result(menu: Node) -> void:
	for i in 300:
		if not menu.stack().is_empty():
			return
		await _frames(1)


## A menu on the result screen of a fake match of `kind`, guard elapsed.
func _menu_on_result(kind := 1) -> Node:
	var menu := await _open_menu()
	var fake_game: Node = _script(FAKE_GAME)
	var fake_sim: Object = _script(FAKE_SIM)
	fake_sim.kind = kind
	menu.get_node("GameHost").add_child(fake_game)
	menu.stack().reset()
	menu.game = fake_game
	menu.sim = fake_sim
	menu.result_delay = 0.0
	await _frames(2)
	_check(menu.stack().ids() == [&"result"], "the result screen is open: %s" % [menu.stack().ids()])
	menu.stack().top().guard = 0.0
	return menu


func _script(source: String) -> Object:
	var script := GDScript.new()
	script.source_code = source
	script.reload()
	return script.new()


# --- a real match: opened once, nothing validated by a held press, rematch ---

func _real_match_and_rematch() -> void:
	# Where "Rematch" will be, read on a fake result screen: the mouse is held there before the end.
	var probe := await _menu_on_result()
	var future: Vector2 = probe.stack().top().get_node("Card/Row/Rematch").get_global_rect().get_center()
	await _close(probe)
	var menu := await _menu_with_last_stand()
	menu.result_delay = 0.5
	_check(menu.stack().is_empty() and not menu.sim.match_over(), "a running match: no screen")
	# Held from before the screen, on each device.
	_key(KEY_ENTER, true)
	_pad(JOY_BUTTON_A, true)
	_mouse(future, true)
	_check(menu.game._notice_label.visible, "the launch message shows during the match")
	_check(menu.game._speed_label.visible, "the speed measure shows during a match in the editor")
	_finish_match(menu)
	await _frames(2)
	_check(menu.stack().is_empty(), "the end stays alone on screen before the result")
	await _wait_for_result(menu)
	_check(menu.stack().ids() == [&"result"], "the result screen opens: %s" % [menu.stack().ids()])
	if menu.stack().ids() != [&"result"]:
		await _close(menu)
		return
	var screen: Control = menu.stack().top()
	_check(not menu.game._notice_label.visible, "the launch message is hidden under the result screen")
	_check(not menu.game._speed_label.visible, "no speed measure on the result screen")
	var hud: Dictionary = menu.sim.last_stand_hud()
	_check(hud["clock"] == "" and hud["in_play"] == "" and not str(hud["banner"]).is_empty(),
			"a finished round shows its result, no clock nor player count: %s" % hud)
	_check(screen.guard > 0.0, "the guard runs when the screen opens (%s)" % screen.guard)
	var rematch: Button = screen.get_node("Card/Row/Rematch")
	_check(rematch.get_global_rect().has_point(future), "the mouse is held where Rematch is (%s)" % future)
	_check(root.gui_get_focus_owner() == rematch, "the focus is on Rematch")
	_check(rematch.text == "RESULT_REMATCH" and screen.get_node("Card/Row/ChangeGame").text == "RESULT_CHANGE_GAME"
			and screen.get_node("Card/Row/MainMenu").text == "RESULT_MAIN_MENU", "the three texts come from the catalogue")
	# The floor of the Sabre is at 946 px and the HUD ends far above: the row stays under both.
	var card: Rect2 = screen.get_node("Card").get_global_rect()
	_check(card.position.y > 946.0 and card.end.y <= 1080.0 and card.position.x >= 0.0 and card.end.x <= 1920.0,
			"the card stays under the floor, inside the window (%s)" % card)
	_check(menu.game.keys_enabled == false, "the game takes no key under the screen")
	var first_sim: Object = menu.sim
	# The releases of presses that began before the screen, the guard out of the way.
	screen.guard = 0.0
	_key(KEY_ENTER, false)
	_pad(JOY_BUTTON_A, false)
	_mouse(future, false)
	await process_frame
	_check(menu.stack().ids() == [&"result"] and menu.sim == first_sim and not menu.is_entering_game(),
			"a release alone validates nothing")
	# A new press in the first moment counts for nothing.
	screen.guard = 1000.0
	for code in [KEY_ENTER, KEY_SPACE, KEY_ESCAPE]:
		_key(code, true)
		_key(code, false)
	_pad(JOY_BUTTON_B, true)
	_pad(JOY_BUTTON_B, false)
	_mouse(rematch.get_global_rect().get_center(), true)
	_mouse(rematch.get_global_rect().get_center(), false)
	await process_frame
	_check(menu.stack().ids() == [&"result"] and menu.sim == first_sim and not menu.is_entering_game(),
			"nothing is validated during the guard")
	screen.guard = 0.0
	await _frames(40)
	_check(menu.stack().depth() == 1, "opened once")
	# Rematch with the gamepad: a new match of the same game, same number of players.
	_pad(JOY_BUTTON_A, true)
	_pad(JOY_BUTTON_A, false)
	menu.finish_transitions()
	await _frames(3)
	_check(menu.game != null and menu.sim != first_sim and menu.stack().is_empty(), "rematch starts a new game")
	if menu.game != null:
		_check(menu.sim.game_id() == 2 and menu.sim.player_count() == 2 and not menu.sim.match_over(),
				"same game, same players (%d, %d)" % [menu.sim.game_id(), menu.sim.player_count()])
		_check(menu.get_node("GameHost").get_child_count() == 1 and menu.game.keys_enabled, "one game scene, with its keys")
		# The screen comes again at the end of the rematch. The in-game menu delays it.
		menu.result_delay = 0.3
		_finish_match(menu)
		_key(KEY_ESCAPE, true)
		_key(KEY_ESCAPE, false)
		await _frames(30)
		_check(menu.stack().ids() == [&"in_game"], "the in-game menu stays: %s" % [menu.stack().ids()])
		_key(KEY_ESCAPE, true)
		_key(KEY_ESCAPE, false)
		await process_frame
		await _wait_for_result(menu)
		_check(menu.stack().ids() == [&"result"], "then the result screen comes: %s" % [menu.stack().ids()])
	await _close(menu)
	sections_done += 1


# --- the three choices, by every device ---

## The entry of the launch is gone or disabled when the player comes back: the focus goes to the
## initial entry of the screen.
func _lost_entry(how: String) -> void:
	var menu := await _open_menu()
	menu.push(&"main_menu")
	var solo: Control = menu.push(&"solo")
	solo.get_node("List/Sabre").grab_focus()
	solo.get_node("List/Sabre").pressed.emit()
	menu.finish_transitions()
	await _frames(3)
	# The screen is built again on the way back: its entry is lost as soon as it is there.
	var stack: Node = menu.stack()
	stack.changed.connect(func() -> void:
		var entry: Button = null if stack.is_empty() else stack.top().get_node_or_null(^"List/Sabre")
		if entry != null and how == "gone":
			entry.name = &"Other"
		elif entry != null:
			entry.disabled = true)
	menu.change_game()
	await process_frame
	var top: Control = stack.top()
	_check(stack.ids()[-1] == &"solo" and root.gui_get_focus_owner() == top.initial_focus(),
			"entry %s: the initial one has the focus: %s" % [how, root.gui_get_focus_owner()])
	var other: Button = top.get_node_or_null(^"List/Other")
	_check(other != null if how == "gone" else top.get_node("List/Sabre").disabled, "the entry is %s" % how)
	await _close(menu)


func _three_choices() -> void:
	var menu := await _menu_on_result()
	menu.rematch()
	menu.finish_transitions()
	await _frames(3)
	_check(menu.game != null and menu.sim.game_id() == 1, "rematch of a Sabre starts a Sabre")
	await _close(menu)

	menu = await _menu_on_result()
	menu.stack().top().get_node("Card/Row/ChangeGame").pressed.emit()
	await process_frame
	_check(menu.game == null and menu.stack().ids() == [&"title", &"main_menu", &"solo"],
			"change game without a screen leads to Solo: %s" % [menu.stack().ids()])
	_check(menu.stack().top().is_ancestor_of(root.gui_get_focus_owner()), "with a focus")
	menu.pop()
	await process_frame
	_check(root.gui_get_focus_owner() == menu.stack().top().get_node("List/Solo"),
			"back from Solo returns to its entry: %s" % root.gui_get_focus_owner())
	await _close(menu)

	# Launched from a screen: back there, even after a rematch.
	menu = await _open_menu()
	menu.push(&"main_menu")
	menu.push(&"launch")
	var display := SimDisplay.new()
	menu.start_game(display, Launch.sabre_local(display))
	display = null
	await _frames(3)
	menu.rematch()
	menu.finish_transitions()
	await _frames(3)
	menu.change_game()
	await process_frame
	_check(menu.stack().ids() == [&"title", &"main_menu", &"launch"],
			"change game returns to the screen of the launch: %s" % [menu.stack().ids()])
	await _close(menu)

	# Launched from an entry of Solo: the focus is back on it, not on the first one (criterion 7).
	menu = await _open_menu()
	menu.push(&"main_menu")
	var solo: Control = menu.push(&"solo")
	solo.get_node("List/Sabre").grab_focus()
	solo.get_node("List/Sabre").pressed.emit()
	menu.finish_transitions()
	await _frames(3)
	_check(menu.game != null and menu.sim.game_id() == 1, "a Sabre from Solo")
	menu.change_game()
	await process_frame
	_check(root.gui_get_focus_owner() == menu.stack().top().get_node("List/Sabre"),
			"change game returns to the entry of the launch: %s" % root.gui_get_focus_owner())
	await _close(menu)
	for how: String in ["gone", "disabled"]:
		await _lost_entry(how)

	for way in ["button", "escape", "pad_b", "right_click"]:
		menu = await _menu_on_result(2)
		match way:
			"button":
				menu.stack().top().get_node("Card/Row/MainMenu").pressed.emit()
			"escape":
				_key(KEY_ESCAPE, true)
				_key(KEY_ESCAPE, false)
			"pad_b":
				_pad(JOY_BUTTON_B, true)
				_pad(JOY_BUTTON_B, false)
			"right_click":
				_mouse(Vector2(960, 300), true, MOUSE_BUTTON_RIGHT)
				_mouse(Vector2(960, 300), false, MOUSE_BUTTON_RIGHT)
		await _frames(2)
		_check(menu.game == null and menu.stack().ids() == [&"title", &"main_menu"],
				"%s leads to the main menu: %s" % [way, menu.stack().ids()])
		_check(menu.get_node("GameHost").get_child_count() == 0, "%s: no game node left" % way)
		await _close(menu)
	sections_done += 1


# --- never online, in the sandbox, after a panic ---

func _never() -> void:
	for state in ["synchronizing", "running", "interrupted"]:
		var menu := await _open_menu()
		var fake_game: Node = _script(FAKE_GAME)
		var fake_sim: Object = _script(FAKE_SIM)
		fake_sim.status = state
		menu.get_node("GameHost").add_child(fake_game)
		menu.stack().reset()
		menu.game = fake_game
		menu.sim = fake_sim
		menu.result_delay = 0.0
		await _frames(3)
		_check(menu.stack().is_empty(), "online (%s): no result screen" % state)
		fake_sim.status = "disconnected"
		await _frames(3)
		_check(menu.stack().ids() == [&"game_over"], "online end: the online prompt, as before")
		await _close(menu)

	var sandbox := await _open_menu()
	var display := SimDisplay.new()
	sandbox.start_game(display, Launch.sandbox(display, 0))
	sandbox.result_delay = 0.0
	await _frames(5)
	_check(not sandbox.sim.match_over() and sandbox.stack().is_empty(), "sandbox: no result screen")
	# The online end screen over this game scene: a fake answers for the display to the menu only.
	var ended: Object = _script(FAKE_SIM)
	ended.status = "disconnected"
	sandbox.sim = ended
	await _frames(3)
	_check(sandbox.stack().ids() == [&"game_over"] and not sandbox.game._speed_label.visible,
			"no speed measure on the online end screen")
	await _close(sandbox)

	var crashed := await _menu_with_last_stand()
	crashed.result_delay = 0.5
	_finish_match(crashed)
	crashed.sim.debug_provoke_panic()
	await _frames(40)
	_check(not crashed.sim.failure_message().is_empty(), "the game panicked")
	_check(not crashed.sim.match_over() and crashed.stack().is_empty(), "after a panic: no result screen")
	await _close(crashed)
	sections_done += 1


# --- the exported game: no development measure, F3 included ---

func _exported_game() -> void:
	for exported in [false, true]:
		var main: Node = load("res://main.tscn").instantiate()
		Build.exported = exported
		# A game already started: in the exported game, main.tscn alone would open the menus.
		var display := SimDisplay.new()
		main.adopt_display(display, Launch.sandbox(display, 0))
		root.add_child(main)
		await _frames(3)
		_check(main._speed_label.visible == not exported, "exported %s: speed measure at start" % exported)
		_key(KEY_F3, true)
		_key(KEY_F3, false)
		await _frames(2)
		_check(not main._speed_label.visible, "exported %s: after F3, hidden" % exported)
		_key(KEY_F3, true)
		_key(KEY_F3, false)
		await _frames(2)
		_check(main._speed_label.visible == not exported, "exported %s: F3 again" % exported)
		root.remove_child(main)
		main.free()
		for i in 30:
			await process_frame
			OS.delay_msec(10)
	Build.exported = false
	sections_done += 1

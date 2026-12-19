extends SceneTree
## In-game menu and return to the menu (spec 008, criteria 12, 13, 29 to 32; ADR 0018, points 4
## and 7). Task 8 (this part): the in-game menu over a running game and the isolation of the game's
## inputs. Task 9 parts come below. No display; frames are real time but nothing here depends on
## their duration, except the short waits that let a game step.
## Run: godot --headless --path godot --script res://tests/menu_return_test.gd

const MenuTheme := preload("res://menus/menu_theme.gd")
const MenuRootScene := preload("res://menus/menu_root.tscn")

var failures := 0
var sections_done := 0
var sections_expected := 0


func _init() -> void:
	await process_frame
	await _in_game_menu()
	await _isolation()
	await _launch_key_is_not_a_game_input()
	await _suspension_survives_focus()
	await _crash_leaves_no_menu()
	_finish()


func _finish() -> void:
	# A script error ends a coroutine silently: every part counts itself when it reaches its end.
	_check(sections_done == 5, "every part of the test ran to its end (%d of 5)" % sections_done)
	if failures == 0:
		print("menu return ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


# --- helpers ---

func _send(event: InputEvent) -> void:
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func _key(code: Key, down: bool, echo := false) -> void:
	var e := InputEventKey.new()
	e.keycode = code
	e.physical_keycode = code
	e.pressed = down
	e.echo = echo
	_send(e)


func _tap(code: Key) -> void:
	_key(code, true)
	_key(code, false)
	await process_frame


func _pad(button: JoyButton, down: bool) -> void:
	var e := InputEventJoypadButton.new()
	e.button_index = button
	e.pressed = down
	_send(e)


func _mouse(button: MouseButton, down: bool) -> void:
	var e := InputEventMouseButton.new()
	e.button_index = button
	e.pressed = down
	e.position = Vector2(5, 5)
	_send(e)


func _action(name: StringName) -> void:
	for down in [true, false]:
		var e := InputEventAction.new()
		e.action = name
		e.pressed = down
		_send(e)
	await process_frame


## Frames with a little real time between them, so that the game steps (60 steps per second).
func _frames(count: int) -> void:
	for i in count:
		await process_frame
		OS.delay_msec(20)


## The menu with a sandbox running (through the launch screen, as a player does).
func _menu_with_sandbox() -> Node:
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	menu.push(&"launch")
	await process_frame
	menu.stack().top().get_node("List/Sandbox").pressed.emit()
	await process_frame
	return menu


func _close(menu: Node) -> void:
	root.remove_child(menu)
	menu.free()
	# A few frames: the game scene's sounds and nodes leave before the next test.
	for i in 30:
		await process_frame
		OS.delay_msec(10)


func _reader(menu: Node) -> Object:
	return menu.game.get_node("InputReader")


func _no_input(step: Dictionary) -> bool:
	return step["h"] == 0 and step["v"] == 0 and not (step["jump_pressed"] or step["jump_held"]
			or step["action_pressed"] or step["action_held"] or step["defense_pressed"]
			or step["defense_held"] or step["parry_pressed"] or step["parry_held"])


# --- criteria 13 and 29: the menu over a running game ---

func _in_game_menu() -> void:
	var menu := await _menu_with_sandbox()
	_check(menu.game != null and menu.stack().is_empty(), "a game runs, no screen is open")
	# Criterion 13: nothing of the menu is on the play area while playing.
	_check(menu.ui_root().get_children().all(func(c): return not c.visible) and not menu.get_node("Layer/Background").visible,
			"no menu control is added to the play area during the game")
	await _frames(3)
	var steps_before: int = menu.sim.recorded_steps()
	_check(steps_before > 0, "the game steps (%d)" % steps_before)

	await _tap(KEY_ESCAPE)
	_check(menu.stack().ids() == [&"in_game"], "Escape opens the in-game menu: %s" % [menu.stack().ids()])
	var screen: Control = menu.stack().top()
	_check(root.gui_get_focus_owner() == screen.initial_focus(), "the first entry has the focus")
	_check(screen.get_node("List/Resume").text == "IN_GAME_RESUME" and screen.get_node("List/Leave").text == "IN_GAME_LEAVE",
			"the two entries come from the catalogue")
	_check(screen.get_node("Veil").color.a > 0.0 and screen.get_node("Veil").color.a < 1.0
			and screen.get_node("Veil").color == MenuTheme.VEIL, "the veil is a theme colour, translucent")
	# The game keeps running under the menu (no pause).
	await _frames(5)
	var steps_open: int = menu.sim.recorded_steps()
	_check(steps_open > steps_before, "the game keeps stepping with the menu open (%d to %d)" % [steps_before, steps_open])
	_check(menu.game.is_processing() and not menu.get_tree().paused, "no pause on the Godot side")
	# A second Escape does not stack a second menu, it closes this one.
	await _tap(KEY_ESCAPE)
	_check(menu.stack().is_empty(), "Escape closes the in-game menu")
	# Start opens, Start closes; ui_cancel (back, the gamepad's B once bound) closes too.
	_pad(JOY_BUTTON_START, true)
	_pad(JOY_BUTTON_START, false)
	await process_frame
	_check(menu.stack().ids() == [&"in_game"], "Start opens the in-game menu")
	_pad(JOY_BUTTON_START, true)
	_pad(JOY_BUTTON_START, false)
	await process_frame
	_check(menu.stack().is_empty(), "Start closes it")
	await _tap(KEY_ESCAPE)
	await _action(&"ui_cancel")
	_check(menu.stack().is_empty(), "back closes it")
	# Resume closes it.
	await _tap(KEY_ESCAPE)
	menu.stack().top().get_node("List/Resume").pressed.emit()
	await process_frame
	_check(menu.stack().is_empty() and menu.game != null, "Resume closes the menu, the game stays")
	# An Escape echo (held key) opens nothing.
	_key(KEY_ESCAPE, true, true)
	await process_frame
	_check(menu.stack().is_empty(), "a key echo does not open the menu")
	await _close(menu)
	sections_done += 1


# --- criterion 12: nothing reaches the game while a screen is open ---

func _isolation() -> void:
	var menu := await _menu_with_sandbox()
	var reader := _reader(menu)
	_check(_no_input(reader.take_step()), "at the start, no input")
	await _tap(KEY_ESCAPE)
	# Navigation presses that are also game controls: Space (jump), left click (action), mouse
	# right (parry), D (direction), A and X of the gamepad. All held, none reaches the game.
	_key(KEY_D, true)
	_key(KEY_SPACE, true)
	_mouse(MOUSE_BUTTON_LEFT, true)
	_mouse(MOUSE_BUTTON_RIGHT, true)
	_key(KEY_SHIFT, true)
	_pad(JOY_BUTTON_A, true)
	_pad(JOY_BUTTON_B, true)
	await _frames(2)
	_check(menu.stack().ids() == [&"in_game"] or menu.stack().is_empty(), "the menu is in a known state")
	var step: Dictionary = reader.take_step()
	_check(_no_input(step), "navigation presses reach no game input: %s" % [step])
	_key(KEY_D, false)
	_mouse(MOUSE_BUTTON_LEFT, false)
	_mouse(MOUSE_BUTTON_RIGHT, false)
	_key(KEY_SHIFT, false)
	_pad(JOY_BUTTON_A, false)
	_pad(JOY_BUTTON_B, false)
	_key(KEY_SPACE, false)
	await process_frame
	# Space released on "Resume" closed the menu: the key that closes it is also the jump, and the
	# game sees nothing of it.
	_check(menu.stack().is_empty(), "Space on Resume closed the menu")
	step = reader.take_step()
	_check(_no_input(step), "closing with Space leaves no ghost jump: %s" % [step])
	# Normal play is back: a new press is read.
	_key(KEY_SPACE, true)
	step = reader.take_step()
	_check(step["jump_pressed"] and step["jump_held"], "after the close, a new press is read")
	_key(KEY_SPACE, false)

	# A direction held at the opening and released during the menu: no ghost at the close.
	_key(KEY_D, true)
	_check(reader.take_step()["h"] == 1, "D held before the menu is read")
	await _tap(KEY_ESCAPE)
	step = reader.take_step()
	_check(_no_input(step), "opening the menu lets go of everything: %s" % [step])
	_key(KEY_D, false)
	await _tap(KEY_ESCAPE)
	_check(menu.stack().is_empty() and _no_input(reader.take_step()), "released during the menu: no ghost at the close")
	# A direction held through the whole menu asks for a new press.
	_key(KEY_D, true)
	await _tap(KEY_ESCAPE)
	await _tap(KEY_ESCAPE)
	_check(_no_input(reader.take_step()), "held through the menu: nothing until a new press")
	_key(KEY_D, false)
	_key(KEY_D, true)
	_check(reader.take_step()["h"] == 1, "a new press is read")
	_key(KEY_D, false)

	# Development keys: ignored while a screen is open, back afterwards. F11 is not (not tested:
	# it would change the window).
	var box_before: bool = menu.game._show_box
	await _tap(KEY_ESCAPE)
	_check(menu.game.keys_enabled == false, "keys_enabled is false with a screen open")
	await _tap(KEY_F1)
	_check(menu.game._show_box == box_before, "F1 does nothing under the menu")
	await _tap(KEY_ESCAPE)
	_check(menu.game.keys_enabled, "keys_enabled is true again")
	await _tap(KEY_F1)
	_check(menu.game._show_box != box_before, "F1 works again once the menu is closed")
	await _close(menu)
	sections_done += 1


# --- the key that validates the launch is not a game input ---

func _launch_key_is_not_a_game_input() -> void:
	for code in [KEY_SPACE, KEY_ENTER]:
		var menu := MenuRootScene.instantiate()
		root.add_child(menu)
		await process_frame
		menu.push(&"launch")
		await process_frame
		_key(code, true)
		_key(code, false)
		_check(menu.game != null, "%s on the sandbox entry starts the game" % code)
		if menu.game != null:
			var step: Dictionary = _reader(menu).take_step()
			_check(_no_input(step), "launched with key %s: no jump at the first step: %s" % [code, step])
			await _frames(3)
			_check(menu.sim.player_velocity_px(0).y == 0.0, "the stickman did not jump (vy %s)" % menu.sim.player_velocity_px(0).y)
		await _close(menu)
	sections_done += 1


# --- InputReader.set_suspended itself ---

func _suspension_survives_focus() -> void:
	var reader: Object = ClassDB.instantiate(&"InputReader")
	root.add_child(reader)
	await process_frame
	reader.set_suspended(true)
	_key(KEY_SPACE, true)
	await process_frame
	_check(_no_input(reader.take_step()), "suspended: nothing read")
	# Giving the focus back does not lift the suspension.
	reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_OUT)
	reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
	_key(KEY_SPACE, false)
	_key(KEY_SPACE, true)
	await process_frame
	_check(_no_input(reader.take_step()), "a focus return does not lift the suspension")
	reader.set_suspended(false)
	_key(KEY_SPACE, false)
	_key(KEY_SPACE, true)
	await process_frame
	_check(reader.take_step()["jump_held"], "resumed: read again")
	_key(KEY_SPACE, false)
	reader.free()
	await process_frame
	sections_done += 1


# --- a crashed game: no menu over its error screen ---

func _crash_leaves_no_menu() -> void:
	var menu := await _menu_with_sandbox()
	await _tap(KEY_ESCAPE)
	_check(menu.stack().ids() == [&"in_game"], "menu open before the crash")
	menu.sim.debug_provoke_panic()
	await _frames(4)
	_check(not menu.sim.failure_message().is_empty(), "the game panicked")
	_check(menu.stack().is_empty(), "the crash closes the in-game menu")
	await _tap(KEY_ESCAPE)
	_check(menu.stack().is_empty(), "Escape does nothing after a crash")
	_check(menu.game._error_label.visible, "the existing error screen is shown")
	await _close(menu)
	sections_done += 1

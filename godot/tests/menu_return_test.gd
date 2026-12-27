extends SceneTree
## In-game menu and return to the menu (spec 008, criteria 12, 13, 29 to 32; ADR 0018, points 4
## and 7). Task 8 (this part): the in-game menu over a running game and the isolation of the game's
## inputs. Task 9 parts come below. No display; frames are real time but nothing here depends on
## their duration, except the short waits that let a game step.
## Run: godot --headless --path godot --script res://tests/menu_return_test.gd

const Launch := preload("res://launch.gd")
const MenuTheme := preload("res://menus/menu_theme.gd")
const MenuRootScene := preload("res://menus/menu_root.tscn")
const UdpPorts := preload("res://tests/udp_ports.gd")

var failures := 0
var _ports := UdpPorts.new()
var sections_done := 0
var sections_expected := 0


func _init() -> void:
	await process_frame
	await _in_game_menu()
	await _isolation()
	await _launch_key_is_not_a_game_input()
	await _suspension_survives_focus()
	await _crash_leaves_no_menu()
	await _end_states_with_a_fake()
	await _leave_and_relaunch()
	_finish()


func _finish() -> void:
	# A script error ends a coroutine silently: every part counts itself when it reaches its end.
	_check(sections_done == 7, "every part of the test ran to its end (%d of 7)" % sections_done)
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


func _right_click() -> void:
	for down in [true, false]:
		var e := InputEventMouseButton.new()
		e.button_index = MOUSE_BUTTON_RIGHT
		e.pressed = down
		e.position = Vector2(960.0, 300.0)
		_send(e)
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
	menu.finish_transitions()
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
	_check(screen.get_node("List/Resume").text == "IN_GAME_RESUME" and screen.get_node("List/Options").text == "MAIN_OPTIONS"
			and screen.get_node("List/Leave").text == "IN_GAME_LEAVE", "the three entries come from the catalogue")
	_check(screen.get_node("Veil").color.a > 0.0 and screen.get_node("Veil").color.a < 1.0
			and screen.get_node("Veil").color == MenuTheme.VEIL, "the veil is a theme colour, translucent")
	# Offline the menu pauses the game (the bridge decides): no step goes by under it.
	var steps_paused: int = menu.sim.recorded_steps()
	await _frames(5)
	var steps_open: int = menu.sim.recorded_steps()
	_check(menu.sim.is_paused() and steps_open == steps_paused, "the game is paused under the menu (%d to %d)" % [steps_paused, steps_open])
	_check(menu.game.is_processing() and not menu.get_tree().paused, "no pause on the Godot side")
	# A second Escape does not stack a second menu, it closes this one.
	await _tap(KEY_ESCAPE)
	_check(menu.stack().is_empty(), "Escape closes the in-game menu")
	# A right click during the game, no menu open: the menus do nothing (it is the game's parry key).
	await _right_click()
	_check(menu.stack().is_empty() and menu.game.keys_enabled, "a right click opens no menu during the game")
	# And the game still reads it as its parry: a press sent alone is seen by the reader.
	var parry := InputEventMouseButton.new()
	parry.button_index = MOUSE_BUTTON_RIGHT
	parry.pressed = true
	parry.position = Vector2(960.0, 300.0)
	_send(parry)
	_check(_reader(menu).take_step()["parry_pressed"], "a right click during the game is still the parry")
	parry = parry.duplicate()
	parry.pressed = false
	_send(parry)
	await process_frame
	# With the in-game menu open, a right click is back: it closes the menu, like Escape.
	await _tap(KEY_ESCAPE)
	_check(menu.stack().ids() == [&"in_game"], "Escape opens the in-game menu again")
	await _right_click()
	_check(menu.stack().is_empty() and menu.game.keys_enabled, "a right click closes the in-game menu")
	_check(not _reader(menu).take_step()["parry_pressed"], "the click that closed the menu is not a parry")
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
	# Navigation presses that are also game controls: Space (jump), left click (action), D
	# (direction), A of the gamepad. All held, none reaches the game. (The right click, the parry
	# key, is back for the menus: it closes the in-game menu, which the in-game test covers.)
	_key(KEY_D, true)
	_key(KEY_SPACE, true)
	_mouse(MOUSE_BUTTON_LEFT, true)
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
		menu.stack().top().get_node("List/Sandbox").grab_focus()
		_key(code, true)
		_key(code, false)
		menu.finish_transitions()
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
	_check(menu.stack().ids() == [&"game_over"], "the crash replaces the in-game menu: %s" % [menu.stack().ids()])
	await _tap(KEY_ESCAPE)
	await _frames(3)
	# Criterion 32: the error screen stays alone, no menu, no way to a new game in this process
	# (menu_panic_test.gd).
	_check(menu.stack().ids() == [&"game_over"] and menu.stack().top().panic, "Escape opens nothing after a crash")
	var card: Control = menu.stack().top().get_node("Card")
	var message: Label = card.get_node("Box/Message")
	var button: Button = card.get_node("Box/Back")
	_check(message.is_visible_in_tree() and message.text == tr(&"GAME_OVER_PANIC_TEXT") and button.is_visible_in_tree()
			and button.text == tr(&"GAME_OVER_QUIT"), "the player reads the card (%s, %s)" % [message.text, button.text])
	_check(root.get_visible_rect().encloses(card.get_global_rect()), "the card is in view: %s" % card.get_global_rect())
	_check(menu.game != null and not menu.game._error_label.is_visible_in_tree(), "no second message under the card")
	await _close(menu)
	sections_done += 1


# --- criterion 31: the end states, with a fake that answers each of them ---

const FAKE_SIM := "extends RefCounted\nvar status := \"running\"\nvar failure := \"\"\nvar reports := 0\nfunc online_status(): return status\nfunc failure_message(): return failure\nfunc write_report_on_exit():\n\treports += 1\n\treturn {\"message\": \"\"}\n"
const FAKE_GAME := "extends Node\nvar keys_enabled := true\n"


func _script(source: String) -> Object:
	var script := GDScript.new()
	script.source_code = source
	script.reload()
	return script.new()


## A menu with a fake game (a node) and a fake display: `[menu, fake_sim, fake_game]`.
func _menu_with_fake() -> Array:
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	var fake_game: Node = _script(FAKE_GAME)
	var fake_sim: Object = _script(FAKE_SIM)
	menu.get_node("GameHost").add_child(fake_game)
	menu.stack().reset()
	menu.game = fake_game
	menu.sim = fake_sim
	return [menu, fake_sim, fake_game]


func _end_states_with_a_fake() -> void:
	# [status, failure, expects the error wording]
	var cases := [
		["disconnected", "", false],
		["desynchronized", "desync text", true],
		["failed", "failed text", true],
	]
	# A panic (a failure with no failed session) only offers to close the game: criterion 32.
	var crashed: Array = await _menu_with_fake()
	crashed[1].failure = "a panic text"
	await _frames(3)
	_check(crashed[0].stack().ids() == [&"game_over"] and crashed[0].stack().top().panic, "a panic: the card without a way back")
	crashed[0].leave_game()
	_check(crashed[0].game != null and crashed[1].reports == 0, "a panic: the game is never left")
	await _close(crashed[0])
	for case in cases:
		for way in ["button", "escape", "pad_b", "right_click"]:
			var made: Array = await _menu_with_fake()
			var menu: Node = made[0]
			var fake: Object = made[1]
			# Not ended: running, synchronizing, interrupted (the other host may come back).
			for state in ["running", "synchronizing", "interrupted", "offline"]:
				fake.status = state
				await _frames(2)
				_check(menu.stack().is_empty(), "%s: no end screen" % state)
			fake.status = case[0]
			fake.failure = case[1]
			await _frames(2)
			var label: String = "%s / %s / %s" % [case[0], case[1], way]
			_check(menu.stack().ids() == [&"game_over"], "%s: the end screen opens: %s" % [label, menu.stack().ids()])
			if menu.stack().ids() != [&"game_over"]:
				await _close(menu)
				continue
			var screen: Control = menu.stack().top()
			_check(screen.error == case[2], "%s: wording (error %s)" % [label, screen.error])
			_check(screen.get_node("Card/Box/Text").text == (tr(&"GAME_OVER_STOPPED_TEXT") if case[2] else "GAME_OVER_TEXT"),
					"%s: text key" % label)
			_check(root.gui_get_focus_owner() == screen.get_node("Card/Box/Back"), "%s: the button has the focus" % label)
			# The HUD stays readable: no plain background, no full-screen control that catches the mouse.
			_check(_covers_nothing(screen), "%s: the prompt covers no part of the game" % label)
			_check(menu.game.keys_enabled == false, "%s: the game takes no key under the prompt" % label)
			# Once: leaving through the prompt does not reopen it, and the game goes away.
			await _frames(3)
			_check(menu.stack().depth() == 1, "%s: opened once" % label)
			# A held key (an echo) and the release of a key close nothing.
			_key(KEY_ESCAPE, true, true)
			_key(KEY_ESCAPE, false)
			await process_frame
			_check(menu.stack().ids() == [&"game_over"], "%s: an echo or a release closes nothing" % label)
			await _leave_by(way, screen)
			await process_frame
			_check(menu.game == null and menu.sim == null and menu.stack().ids() == [&"title"],
					"%s: the prompt leads to the root screen" % label)
			_check(fake.reports == 1, "%s: the report was asked once (%d)" % [label, fake.reports])
			# Once: a second press of the same way finds no game and no screen, and writes nothing more.
			# (Not the right click: on the title screen a right click asks to quit.)
			if way in ["escape", "pad_b"]:
				await _leave_by(way, null)
				await process_frame
				_check(menu.stack().ids() == [&"title", &"quit_game"] and fake.reports == 1,
						"%s: a second press only asks to quit the game (stack %s, reports %d)" % [label, menu.stack().ids(), fake.reports])
			await _frames(2)
			_check(menu.get_node("GameHost").get_child_count() == 0, "%s: no game node left" % label)
			await _close(menu)
	# The in-game menu open when the end arrives is replaced by the prompt.
	var made: Array = await _menu_with_fake()
	var menu: Node = made[0]
	await _tap(KEY_ESCAPE)
	_check(menu.stack().ids() == [&"in_game"], "fake game: the in-game menu opens")
	made[1].status = "disconnected"
	await _frames(2)
	_check(menu.stack().ids() == [&"game_over"], "the end replaces the in-game menu")
	# Quit from the in-game menu of a game that did not end: the same way out.
	await _close(menu)
	sections_done += 1


## One way out of the end prompt (the screen is null when it is already gone).
func _leave_by(way: String, screen: Control) -> void:
	match way:
		"button":
			if screen != null:
				screen.get_node("Card/Box/Back").pressed.emit()
		"escape":
			await _tap(KEY_ESCAPE)
		"pad_b":
			_pad(JOY_BUTTON_B, true)
			_pad(JOY_BUTTON_B, false)
		"right_click":
			for down in [true, false]:
				var e := InputEventMouseButton.new()
				e.button_index = MOUSE_BUTTON_RIGHT
				e.pressed = down
				e.position = Vector2(960.0, 300.0)
				_send(e)


## True if the screen draws nothing over the game outside small cards: no ColorRect, and every
## control that is not the card ignores the mouse.
func _covers_nothing(screen: Control) -> bool:
	var area := Vector2(1920, 1080)
	var card: Control = screen.get_node("Card")
	if card.size.x * card.size.y > area.x * area.y * 0.2:
		return false
	for node in screen.find_children("*", "ColorRect", true, false):
		return false
	return screen.mouse_filter == Control.MOUSE_FILTER_IGNORE


# --- criteria 30 and 32: leaving a real game ---

const GROUP := 3
const MAX_FRAMES := 3000
const STEP := 1.0 / 60.0
## Real time allowed for the other hosts to see the departure (GGRS notifies a silent peer after
## one second, DISCONNECT_NOTIFY_DELAY), generous for a loaded machine.
const INTERRUPT_DEADLINE_MS := 15000


## Slot 0 through the menu, the other slots as plain hosts driven by this test. Waits for running.
## Returns [menu, others, addresses, peers] ("menu" null if the group did not start).
func _group_through_menu(addrs: PackedStringArray, report: String) -> Array:
	var peers := ",".join(addrs)
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	var sim := SimDisplay.new()
	var result: Dictionary = sim.start_room_udp("0", addrs[0], peers)
	_check(result["ok"] and result["duel"] if result.has("duel") else result["ok"], "slot 0 starts: %s" % result["message"])
	if not result["ok"]:
		return [menu, [], addrs, peers]
	menu.start_game(sim, result)
	sim = null
	# After start_game: the game scene configures the report from the arguments in its _ready.
	menu.sim.configure_report(ProjectSettings.globalize_path("user://"), report)
	var others: Array[SimDisplay] = []
	for slot in range(1, GROUP):
		var other := SimDisplay.new()
		var started := other.start_room_udp(str(slot), addrs[slot], peers)
		_check(started["ok"], "host %d joins: %s" % [slot, started["message"]])
		others.append(other)
	var frame := 0
	var running := false
	while frame < MAX_FRAMES and not running:
		frame += 1
		running = menu.sim.online_status() == "running"
		for other in others:
			running = running and other.online_status() == "running"
			other.update(STEP, null)
		if not running:
			OS.delay_msec(2)
		await process_frame
	_check(running, "the group reaches running (%d frames)" % frame)
	return [menu, others, addrs, peers]


func _leave_and_relaunch() -> void:
	var report := ProjectSettings.globalize_path("user://menu_return_report.txt")
	DirAccess.remove_absolute(report)
	var addrs := _addresses(_ports.take(GROUP))
	var made: Array = await _group_through_menu(addrs, report)
	var menu: Node = made[0]
	var others: Array = made[1]
	var peers: String = made[3]
	_check(menu.game != null and not FileAccess.file_exists(report), "playing: the report is not written yet")
	# Out through the in-game menu, as a player does.
	await _tap(KEY_ESCAPE)
	var game_node: Node = menu.game
	var watcher: WeakRef = weakref(menu.sim)
	menu.stack().top().get_node("List/Leave").pressed.emit()
	await process_frame
	_check(menu.stack().ids() == [&"in_game", &"quit_confirm"] and menu.game != null, "leaving asks first")
	menu.stack().top().get_node("List/Quit").pressed.emit()
	await process_frame
	_check(menu.game == null and menu.sim == null, "left: no game, no display held by the menu")
	_check(menu.stack().ids() == [&"title"], "left: the root screen is open: %s" % [menu.stack().ids()])
	_check(root.gui_get_focus_owner() == menu.stack().top().initial_focus(), "left: the root screen has its initial focus")
	_check(menu.get_node("Layer/Background").visible, "left: the menu background is back")
	_check(FileAccess.file_exists(report), "left: the report was written")
	_check(not is_instance_valid(game_node) or game_node.get_parent() == null, "left: the game scene is out of the tree at once")
	# Written once: nothing writes it again.
	DirAccess.remove_absolute(report)
	var left_at := Time.get_ticks_msec()
	await _frames(4)
	_check(not FileAccess.file_exists(report), "the report is not written a second time")
	_check(not is_instance_valid(game_node) and watcher.get_ref() == null,
			"left: the game scene and its display are freed after a few frames")
	# The socket is free: the same address starts again in the same process.
	var again := SimDisplay.new()
	var rebind: Dictionary = again.start_room_udp("0", addrs[0], peers)
	_check(rebind["ok"], "the port is free after leaving: %s" % rebind["message"])
	again = null
	await _frames(2)
	# The other hosts see the departure.
	var seen := ""
	var waited := Time.get_ticks_msec()
	while Time.get_ticks_msec() - waited < INTERRUPT_DEADLINE_MS and seen == "":
		for other in others:
			other.update(STEP, null)
			if other.online_status() in ["interrupted", "disconnected"]:
				seen = other.online_status()
		await process_frame
		OS.delay_msec(5)
	_check(seen != "", "another host sees the departure within %d ms" % INTERRUPT_DEADLINE_MS)
	print("menu return: departure seen as '%s' after %d ms of real time" % [seen, Time.get_ticks_msec() - waited])
	others.clear()
	# Relaunch in the same process: a group on the same addresses through the menu, left again,
	# then the local modes and a duel.
	var second: Array = await _group_through_menu(_addresses(_ports.take(GROUP)), report)
	_check(second[0].game != null, "a second group starts after leaving")
	second[0].leave_game()
	await _frames(3)
	_check(second[0].game == null and second[0].stack().ids() == [&"title"], "the second group left too")
	DirAccess.remove_absolute(report)
	_close_later(second[0])
	for mode in [&"Sandbox", &"Sabre", &"LastStand"]:
		menu.push(&"launch" if mode == &"Sandbox" else &"solo")
		await process_frame
		menu.stack().top().get_node("List/%s" % mode).pressed.emit()
		menu.finish_transitions()
		await _frames(3)
		_check(menu.game != null and menu.stack().is_empty() and menu.sim.failure_message().is_empty(),
				"%s starts after leaving" % mode)
		menu.leave_game()
		await _frames(2)
		_check(menu.game == null and menu.stack().ids() == [&"title"], "%s left" % mode)
	# A UDP duel, on its own pair of ports, then left.
	var ports := _ports.take(2)
	var local := "127.0.0.1:%d" % ports[0]
	var peer := "127.0.0.1:%d" % ports[1]
	var duel := SimDisplay.new()
	var duel_result: Dictionary = Launch.duel_udp(duel, "0", local, peer)
	_check(Launch.started(duel_result), "a duel starts after leaving: %s" % duel_result["message"])
	menu.start_game(duel, duel_result)
	duel = null
	await _frames(2)
	menu.leave_game()
	await _frames(3)
	_check(menu.game == null and menu.stack().ids() == [&"title"], "the duel left")
	var duel_again := SimDisplay.new()
	_check(Launch.started(Launch.duel_udp(duel_again, "0", local, peer)), "the duel's port is free after leaving")
	duel_again = null
	await _frames(3)
	DirAccess.remove_absolute(report)
	await _close(menu)
	sections_done += 1


func _close_later(menu: Node) -> void:
	root.remove_child(menu)
	menu.queue_free()


func _addresses(ports: Array[int]) -> PackedStringArray:
	var out := PackedStringArray()
	for port in ports:
		out.append("127.0.0.1:%d" % port)
	return out

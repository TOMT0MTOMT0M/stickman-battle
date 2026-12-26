extends SceneTree
## The in-game menu (spec 008, task 19; Hugo, answers 57 and 59, series 2, 38 and 39): offline it
## pauses the game, online the game goes on, and leaving asks first. Keyboard, gamepad and mouse.
## No display; the online part is a duel in UDP between two displays of this process (127.0.0.1
## only, ports from the system).
## Run: godot --headless --path godot --script res://tests/menu_pause_test.gd

const MenuRootScene := preload("res://menus/menu_root.tscn")
const MAX_FRAMES := 3000
const STEP := 1.0 / 60.0

var failures := 0
var sections_done := 0


func _init() -> void:
	await process_frame
	root.size = Vector2i(1152, 648)
	await process_frame
	await _offline_pause_with_three_devices()
	await _development_keys_do_nothing_under_the_menu()
	await _leaving_asks_first()
	await _online_goes_on()
	_check(sections_done == 4, "every part of the test ran to its end (%d of 4)" % sections_done)
	if failures == 0:
		print("menu pause ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


# --- real events ---

func _send(event: InputEvent) -> void:
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func _key(code: Key) -> void:
	for down in [true, false]:
		var e := InputEventKey.new()
		e.keycode = code
		e.physical_keycode = code
		e.pressed = down
		_send(e)
	await process_frame


func _pad(button: JoyButton) -> void:
	for down in [true, false]:
		var e := InputEventJoypadButton.new()
		e.button_index = button
		e.pressed = down
		_send(e)
	await process_frame


func _click(control: Control) -> void:
	var at: Vector2 = root.get_final_transform() * control.get_global_rect().get_center()
	var move := InputEventMouseMotion.new()
	move.position = at
	move.global_position = at
	_send(move)
	await process_frame
	for down in [true, false]:
		var e := InputEventMouseButton.new()
		e.position = at
		e.global_position = at
		e.button_index = MOUSE_BUTTON_LEFT
		e.pressed = down
		e.button_mask = MOUSE_BUTTON_MASK_LEFT if down else 0
		_send(e)
	await process_frame


## Frames with a little real time, so that a game that runs does step.
func _frames(count: int) -> void:
	for i in count:
		await process_frame
		OS.delay_msec(20)


func _focus() -> Control:
	return root.gui_get_focus_owner()


func _close(menu: Node) -> void:
	root.remove_child(menu)
	menu.free()
	for i in 30:
		await process_frame
		OS.delay_msec(10)


func _sandbox() -> Node:
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	menu.push(&"launch")
	await process_frame
	menu.stack().top().get_node("List/Sandbox").pressed.emit()
	menu.finish_transitions()
	await _frames(5)
	_check(menu.game != null and menu.stack().is_empty(), "the sandbox runs")
	return menu


## Steps counted over a few frames.
func _steps_over(menu: Node, count: int) -> int:
	var before: int = menu.sim.recorded_steps()
	await _frames(count)
	return menu.sim.recorded_steps() - before


# --- offline: the menu pauses ---

func _offline_pause_with_three_devices() -> void:
	var menu := await _sandbox()
	var stack: Node = menu.stack()
	_check(await _steps_over(menu, 5) > 0 and menu.sim.can_pause() and not menu.sim.is_paused(), "playing: it steps, not paused")

	# Keyboard.
	await _key(KEY_ESCAPE)
	var screen: Control = stack.top()
	_check(stack.ids() == [&"in_game"] and menu.sim.is_paused(), "Escape: the menu, the game paused")
	_check(screen.get_node("Sub").text == tr(&"IN_GAME_PAUSED"), "the menu says the game is paused")
	_check(await _steps_over(menu, 6) == 0, "no step while the menu is open")
	_check(_focus() == screen.get_node("List/Resume"), "resume has the focus")
	await _key(KEY_DOWN)
	await _key(KEY_ENTER)
	_check(stack.ids() == [&"in_game", &"options"] and await _steps_over(menu, 4) == 0, "the options over it: still paused")
	await _key(KEY_ESCAPE)
	_check(stack.ids() == [&"in_game"] and menu.sim.is_paused(), "back to the menu: still paused")
	await _key(KEY_ESCAPE)
	_check(stack.is_empty() and not menu.sim.is_paused(), "Escape again: the game goes on")
	_check(await _steps_over(menu, 5) > 0, "it steps again")

	# Gamepad: Start opens and closes, A on resume.
	await _pad(JOY_BUTTON_START)
	_check(stack.ids() == [&"in_game"] and menu.sim.is_paused(), "Start: paused")
	await _pad(JOY_BUTTON_START)
	_check(stack.is_empty() and not menu.sim.is_paused(), "Start again: resumed")
	await _pad(JOY_BUTTON_START)
	await _pad(JOY_BUTTON_A)
	_check(stack.is_empty() and not menu.sim.is_paused(), "A on resume: resumed")

	# Mouse: a click on resume, and the right click is back.
	await _key(KEY_ESCAPE)
	await _click(stack.top().get_node("List/Resume"))
	_check(stack.is_empty() and not menu.sim.is_paused(), "a click on resume resumes")
	_check(await _steps_over(menu, 5) > 0, "it steps after the mouse too")
	await _close(menu)
	sections_done += 1


# --- the development keys ---

func _development_keys_do_nothing_under_the_menu() -> void:
	var menu := await _sandbox()
	var replays := ProjectSettings.globalize_path("user://menu_pause_replays")
	DirAccess.make_dir_recursive_absolute(replays)
	for file in DirAccess.get_files_at(replays):
		DirAccess.remove_absolute(replays.path_join(file))
	menu.game.replay_dir = replays
	await _key(KEY_ESCAPE)
	var state := func() -> Array:
		return [menu.sim.game_id(), menu.sim.sandbox_arena(), menu.sim.view_epoch(),
				menu.sim.is_playing_back(), menu.sim.recorded_steps(), menu.sim.player_count(),
				DirAccess.get_files_at(replays).size()]
	# F5 alone answers under the pause (spec 008, criterion 48): it writes the replay, and nothing
	# else changes, the menu stays and the game stays paused.
	var before: Array = state.call()
	await _key(KEY_F5)
	await _frames(2)
	var saved: Array = state.call()
	_check(saved.slice(0, -1) == before.slice(0, -1) and saved[-1] == before[-1] + 1,
			"F5 writes the replay under the menu: %s, then %s" % [before, saved])
	_check(menu.stack().ids() == [&"in_game"] and menu.sim.is_paused(), "F5 neither closes nor resumes")
	for file in DirAccess.get_files_at(replays):
		DirAccess.remove_absolute(replays.path_join(file))
	before = state.call()
	for code in [KEY_F2, KEY_F4, KEY_F6, KEY_F8]:
		await _key(code)
		await _frames(2)
		_check(state.call() == before, "%s does nothing under the menu: %s, then %s" % [OS.get_keycode_string(code), before, state.call()])
	# Control: once the menu is closed the same keys work.
	await _key(KEY_ESCAPE)
	await _key(KEY_F5)
	_check(DirAccess.get_files_at(replays).size() > 0, "F5 saves once the menu is closed")
	for file in DirAccess.get_files_at(replays):
		DirAccess.remove_absolute(replays.path_join(file))
	DirAccess.remove_absolute(replays)
	await _close(menu)
	sections_done += 1


# --- leaving: a question first ---

func _leaving_asks_first() -> void:
	for device in ["keyboard", "gamepad", "mouse"]:
		var menu := await _sandbox()
		var stack: Node = menu.stack()
		await _key(KEY_ESCAPE)
		var leave: Button = stack.top().get_node("List/Leave")
		await _open(device, leave)
		var label := "%s: " % device
		_check(stack.ids() == [&"in_game", &"quit_confirm"] and menu.game != null, label + "leave asks first: %s" % [stack.ids()])
		var confirm: Control = stack.top()
		_check(_focus() == confirm.get_node("List/Stay"), label + "the focus starts on stay")
		_check(menu.sim.is_paused(), label + "still paused behind the question")
		# No: back to the menu, the game is there.
		match device:
			"keyboard":
				await _key(KEY_ENTER)
			"gamepad":
				await _pad(JOY_BUTTON_A)
			_:
				await _click(confirm.get_node("List/Stay"))
		_check(stack.ids() == [&"in_game"] and menu.game != null and _focus() == leave, label + "stay: back on the menu, cursor on leave")
		# Back (Escape, B, right click) is "no" as well.
		await _open(device, leave)
		if device == "gamepad":
			await _pad(JOY_BUTTON_B)
		else:
			await _key(KEY_ESCAPE)
		_check(stack.ids() == [&"in_game"] and menu.game != null, label + "back is no")
		# Yes: the game is left.
		await _open(device, leave)
		confirm = stack.top()
		match device:
			"keyboard":
				await _key(KEY_DOWN)
				await _key(KEY_ENTER)
			"gamepad":
				await _pad(JOY_BUTTON_DPAD_DOWN)
				await _pad(JOY_BUTTON_A)
			_:
				await _click(confirm.get_node("List/Quit"))
		await _frames(3)
		_check(menu.game == null and menu.sim == null and stack.ids() == [&"title"], label + "yes: left, on the title (%s)" % [stack.ids()])
		await _close(menu)
	sections_done += 1


func _open(device: String, button: Button) -> void:
	button.grab_focus()
	await process_frame
	match device:
		"keyboard":
			await _key(KEY_ENTER)
		"gamepad":
			await _pad(JOY_BUTTON_A)
		_:
			await _click(button)


# --- online: the game goes on behind the menu ---

func _hold(codes: Array, down: bool) -> void:
	for code in codes:
		var e := InputEventKey.new()
		e.keycode = code
		e.physical_keycode = code
		e.pressed = down
		_send(e)


## Both sides run for a while, in real time.
func _exchange(other: SimDisplay, count: int) -> void:
	for i in count:
		other.update(STEP, null)
		OS.delay_msec(16)
		await process_frame


func _free_ports(count: int) -> Array[int]:
	var sockets: Array[PacketPeerUDP] = []
	var ports: Array[int] = []
	for i in count:
		var socket := PacketPeerUDP.new()
		socket.bind(0, "127.0.0.1")
		sockets.append(socket)
		ports.append(socket.get_local_port())
	for socket in sockets:
		socket.close()
	return ports


func _online_goes_on() -> void:
	var ports := _free_ports(2)
	var here := "127.0.0.1:%d" % ports[0]
	var there := "127.0.0.1:%d" % ports[1]
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	var sim := SimDisplay.new()
	var result: Dictionary = sim.start_duel_udp("0", here, there)
	_check(result["ok"], "the duel starts: %s" % result["message"])
	if not result["ok"]:
		await _close(menu)
		return
	menu.start_game(sim, result)
	sim = null
	# The menu opened while the session synchronises does not stop it.
	await _key(KEY_ESCAPE)
	_check(menu.stack().ids() == [&"in_game"] and menu.sim.online_status() != "running", "the menu opens during the synchronisation")
	var other := SimDisplay.new()
	var joined: Dictionary = other.start_duel_udp("1", there, here)
	_check(joined["ok"], "the other side joins: %s" % joined["message"])
	var frame := 0
	while frame < MAX_FRAMES and not (menu.sim.online_status() == "running" and other.online_status() == "running"):
		frame += 1
		other.update(STEP, null)
		OS.delay_msec(2)
		await process_frame
	_check(menu.sim.online_status() == "running", "the duel synchronises and runs with the menu open (%d frames)" % frame)
	await _key(KEY_ESCAPE)
	# Control: without the menu, a held direction reaches the other side.
	var start_x: float = other.player_feet_px(0).x
	_hold([KEY_D], true)
	await _exchange(other, 40)
	_hold([KEY_D], false)
	_check(other.player_feet_px(0).x > start_x, "control: the other side sees the local stickman move (%s to %s)" % [start_x, other.player_feet_px(0).x])
	await _exchange(other, 40)
	await _key(KEY_ESCAPE)
	var stack: Node = menu.stack()
	_check(stack.ids() == [&"in_game"], "the menu opens over the duel")
	_check(not menu.sim.can_pause() and not menu.sim.is_paused(), "online: never paused")
	_check(stack.top().get_node("Sub").text == "IN_GAME_RUNNING", "the menu says the game goes on")
	var before: int = menu.sim.recorded_steps()
	for i in 60:
		other.update(STEP, null)
		OS.delay_msec(16)
		await process_frame
	_check(menu.sim.recorded_steps() > before, "the duel steps with the menu open (%d to %d)" % [before, menu.sim.recorded_steps()])
	var reader: Object = menu.game.get_node("InputReader")
	var still: Vector2 = other.player_feet_px(0)
	_hold([KEY_D, KEY_SPACE], true)
	_check(reader.take_step()["h"] == 0, "the stickman gets no command from the menu")
	await _exchange(other, 40)
	_check(other.player_feet_px(0) == still, "what the session sends for the local player is empty (%s to %s)" % [still, other.player_feet_px(0)])
	_hold([KEY_D, KEY_SPACE], false)
	menu.leave_game()
	await _frames(3)
	other = null
	await _close(menu)
	sections_done += 1

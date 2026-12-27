extends SceneTree
## After a panic of the simulation, no game starts again in this process (spec 008, criterion 32;
## ADR 0002), whatever the game was: local games, a playback, an online game, a rematch that opens.
## The same card everywhere: a sentence and one button, which closes the game. Exception: a panic
## while a game launched by the menu synchronizes keeps "back to menu". No display. The panics are
## provoked on purpose: godot-smoke.sh expects exactly PANICS of them, and the warning of each
## refused rematch.
## Run: godot --headless --path godot --script res://tests/menu_panic_test.gd

const Launch := preload("res://launch.gd")
const MenuRootScene := preload("res://menus/menu_root.tscn")
const MenuText := preload("res://menus/menu_text.gd")
const SIZES := [Vector2i(1920, 1080), Vector2i(1920, 1200), Vector2i(1440, 1080), Vector2i(2560, 1080)]
const PANICS := 9
const SECTIONS := 9

var failures := 0
var sections_done := 0
var panics := 0
var menu: Node
var other: SimDisplay
var quits := 0


func _init() -> void:
	await process_frame
	root.size = Vector2i(1920, 1080)
	await _local_games()
	await _playback()
	await _online_game()
	await _rematch_that_opens()
	await _rematch_that_never_opens()
	await _end_screen_already_open()
	await _synchronization()
	await _error_that_is_not_a_panic()
	await _texts_fit()
	_check(panics == PANICS, "%d panics provoked, the CI expects %d" % [panics, PANICS])
	_check(sections_done == SECTIONS, "every part of the test ran to its end (%d of %d)" % [sections_done, SECTIONS])
	if failures == 0:
		print("menu panic ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


# --- helpers ---

func _send(event: InputEvent) -> void:
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func _tap(code: Key) -> void:
	for down in [true, false]:
		var e := InputEventKey.new()
		e.keycode = code
		e.physical_keycode = code
		e.pressed = down
		_send(e)


func _pad(button: JoyButton) -> void:
	for down in [true, false]:
		var e := InputEventJoypadButton.new()
		e.button_index = button
		e.pressed = down
		_send(e)


func _click(at: Vector2, button := MOUSE_BUTTON_LEFT) -> void:
	var move := InputEventMouseMotion.new()
	move.position = at
	move.relative = Vector2(1.0, 0.0)
	_send(move)
	for down in [true, false]:
		var e := InputEventMouseButton.new()
		e.button_index = button
		e.pressed = down
		e.position = at
		_send(e)


func _frames(count: int) -> void:
	for i in count:
		await process_frame


func _open_menu() -> void:
	menu = MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	quits = 0
	menu.quit_call = func(): quits += 1
	menu.result_delay = 0.5


func _close() -> void:
	other = null
	root.remove_child(menu)
	menu.free()
	for i in 30:
		await process_frame
		OS.delay_msec(10)


func _panic() -> void:
	panics += 1
	menu.sim.debug_provoke_panic()
	await _frames(4)


func _addresses() -> PackedStringArray:
	var sockets: Array[PacketPeerUDP] = []
	var out := PackedStringArray()
	for i in 2:
		var socket := PacketPeerUDP.new()
		socket.bind(0, "127.0.0.1")
		sockets.append(socket)
		out.append("127.0.0.1:%d" % socket.get_local_port())
	for socket in sockets:
		socket.close()
	return out


## The menu plays slot 0 of a group of two at Last Stand, `other` slot 1.
func _open_online() -> bool:
	await _open_menu()
	# A probed port can be taken again before the launch: a few tries.
	for attempt in 3:
		var addrs := _addresses()
		var display := SimDisplay.new()
		other = SimDisplay.new()
		var dir := ProjectSettings.globalize_path("user://menu_panic_test")
		display.configure_report(dir, "")
		other.configure_report(dir, "")
		var result: Dictionary = display.start_room_udp("0", addrs[0], ",".join(addrs))
		if result["ok"] and other.start_room_udp("1", addrs[1], ",".join(addrs))["ok"]:
			display.test_set_input(0, 0, 0, 0)
			other.test_set_input(-1, 0, 0, 0)
			menu.start_game(display, result)
			return true
	_check(false, "the two hosts launch")
	return false


## Runs both hosts at the pace of the game until `done`, at most `seconds`.
func _until(seconds: float, what: String, done: Callable) -> bool:
	var start := Time.get_ticks_msec()
	var last := start
	while Time.get_ticks_msec() - start < seconds * 1000.0:
		if done.call():
			return true
		await process_frame
		OS.delay_msec(8)
		var now := Time.get_ticks_msec()
		other.update((now - last) / 1000.0, null)
		last = now
	_check(false, "%s within %d s (%s, '%s')" % [what, seconds, menu.sim.online_status(), menu.sim.rematch_state()])
	return false


## The one rule: the card, its texts, its only button, and nothing that starts a game.
func _nothing_starts_again(what: String) -> void:
	var game: Node = menu.game
	_check(menu.sim.panicked() and not menu.sim.failure_message().is_empty(), "%s: the bridge says it panicked" % what)
	_check(menu.stack().ids() == [&"game_over"], "%s: the card opens (%s)" % [what, menu.stack().ids()])
	if menu.stack().ids() != [&"game_over"]:
		return
	var screen: Control = menu.stack().top()
	var card: Control = screen.get_node("Card")
	var button: Button = card.get_node("Box/Back")
	var message: Label = card.get_node("Box/Message")
	_check(screen.panic and message.visible and message.text == tr(&"GAME_OVER_PANIC_TEXT")
			and button.text == tr(&"GAME_OVER_QUIT"), "%s: the player reads what to do (%s, %s)" % [what, message.text, button.text])
	_check(not menu.game.get_node("ErrorLayer").visible, "%s: one message, not two" % what)
	_check(not menu.game._notice_label.visible, "%s: no old message under the card" % what)
	_check(card.find_children("*", "BaseButton", true, false).size() == 1, "%s: one button" % what)
	_check(root.gui_get_focus_owner() == button, "%s: it has the focus" % what)
	# Mashing in the first moment closes nothing.
	var middle := button.get_global_rect().get_center()
	screen.guard = 1.0
	_tap(KEY_ENTER)
	_tap(KEY_SPACE)
	_tap(KEY_ESCAPE)
	_pad(JOY_BUTTON_A)
	_pad(JOY_BUTTON_B)
	_click(middle)
	_click(middle, MOUSE_BUTTON_RIGHT)
	await _frames(2)
	_check(quits == 0, "%s: mashed keys do not close the game" % what)
	screen.guard = 0.0
	# Neither a key of the game or of development, nor what the other screens call.
	for code in [KEY_F2, KEY_F4, KEY_F6, KEY_F8, KEY_F9]:
		_tap(code)
	_pad(JOY_BUTTON_START)
	menu.leave_game()
	menu.leave_to_main_menu()
	menu.change_game()
	menu.rematch()
	menu.finish_transitions()
	await _frames(3)
	_check(menu.game == game and menu.stack().ids() == [&"game_over"] and not menu.is_entering_game(),
			"%s: no way to the menus (%s)" % [what, menu.stack().ids()])
	_check(not menu.sim.start(1, 1, 0) and not menu.sim.toggle_sabre()["ok"] and not menu.sim.toggle_last_stand(2)["ok"]
			and not menu.sim.start_duel_udp("0", "127.0.0.1:50001", "127.0.0.1:50002")["ok"]
			and menu.sim.game_id() == -1, "%s: the bridge starts nothing" % what)
	# Each way out closes the game, and only that.
	var ways := {
		"enter": _tap.bind(KEY_ENTER), "escape": _tap.bind(KEY_ESCAPE), "click": _click.bind(middle),
		"pad A": _pad.bind(JOY_BUTTON_A), "pad B": _pad.bind(JOY_BUTTON_B),
	}
	for way in ways:
		quits = 0
		ways[way].call()
		await _frames(2)
		_check(quits == 1 and menu.game == game, "%s: %s closes the game (%d)" % [what, way, quits])


# --- local games ---

func _local_games() -> void:
	for id in ["sandbox", "sabre", "last stand"]:
		await _open_menu()
		var display := SimDisplay.new()
		var result: Dictionary = Launch.sandbox(display, 0) if id == "sandbox" else (
				Launch.sabre_local(display) if id == "sabre" else Launch.last_stand_local(display, 3))
		menu.start_game(display, result)
		display = null
		await _frames(5)
		_check(not menu.sim.panicked() and menu.stack().is_empty(), "%s: runs" % id)
		await _panic()
		await _nothing_starts_again(id)
		await _close()
	sections_done += 1


func _playback() -> void:
	await _open_menu()
	var display := SimDisplay.new()
	menu.start_game(display, Launch.sandbox(display, 0))
	for i in 20:
		await process_frame
		OS.delay_msec(10)
	var dir := ProjectSettings.globalize_path("user://menu_panic_test/replays")
	_check(display.save_recording(dir)["ok"] and display.toggle_playback(dir)["ok"] and display.is_playing_back(),
			"a playback runs")
	await _panic()
	_check(not display.is_playing_back(), "the playback itself stopped")
	display = null
	await _nothing_starts_again("playback")
	await _close()
	sections_done += 1


# --- online ---

func _online_game() -> void:
	if not await _open_online():
		return
	if not await _until(20.0, "the match runs", func(): return menu.sim.step_count() > 20):
		return
	_check(not menu.sim.panicked(), "online: not a panic while it runs")
	_tap(KEY_ESCAPE)
	await _frames(2)
	_check(menu.stack().ids() == [&"in_game"], "online: the in-game menu is open")
	await _panic()
	_check(not menu.sim.online_refused(), "online: an error in a match, not a refusal")
	await _nothing_starts_again("online")
	# The other host only sees a silence.
	await _until(20.0, "the other host sees the silence", func(): return other.online_status() == "interrupted")
	_check(not other.panicked(), "a cut link is not a panic")
	await _close()
	sections_done += 1


func _rematch_that_opens() -> void:
	if not await _open_online():
		return
	var sim: SimDisplay = menu.sim
	var first_seed := sim.online_seed()
	if not await _until(40.0, "the vote opens", func(): return menu.stack().ids() == [&"result"] and other.rematch_state() == "vote"):
		return
	menu.accept_rematch()
	other.accept_rematch()
	# The other host stops as soon as the rematch opens here: no step can be confirmed.
	if not await _until(15.0, "the rematch opens", func(): return sim.online_seed() != first_seed):
		return
	_check(sim.rematch_state() == "starting" and not sim.panicked(), "the rematch opens (%s)" % sim.rematch_state())
	sim = null
	await _panic()
	await _nothing_starts_again("rematch")
	await _close()
	sections_done += 1


## The panic is in the launch of the rematch: there is no session any more.
func _rematch_that_never_opens() -> void:
	if not await _open_online():
		return
	if not await _until(40.0, "the vote opens", func(): return menu.stack().ids() == [&"result"] and other.rematch_state() == "vote"):
		return
	panics += 1
	menu.sim.debug_provoke_rematch_panic()
	menu.accept_rematch()
	other.accept_rematch()
	if not await _until(15.0, "the launch panics", func(): return menu.sim.panicked()):
		return
	await _frames(4)
	_check(menu.sim.online_status() == "offline" and not menu.sim.online_refused(), "no session left")
	await _nothing_starts_again("launch of the rematch")
	await _close()
	sections_done += 1


## The other player left, the ordinary card is open, then the simulation panics.
func _end_screen_already_open() -> void:
	if not await _open_online():
		return
	if not await _until(20.0, "the match runs", func(): return menu.sim.step_count() > 20):
		return
	other = null
	menu.sim.test_expire_the_others()
	await _frames(4)
	_check(menu.stack().ids() == [&"game_over"] and not menu.stack().top().panic,
			"the other player left, the ordinary card (%s)" % [menu.stack().ids()])
	await _panic()
	await _nothing_starts_again("end screen already open")
	await _close()
	sections_done += 1


# --- the exception of criterion 32 ---

func _synchronization() -> void:
	if not await _open_online():
		return
	_check(menu.sim.online_status() == "synchronizing", "synchronizing")
	await _panic()
	_check(menu.sim.online_refused() and not menu.sim.panicked(), "a refusal")
	_check(menu.stack().ids() == [&"game_over"], "the card opens (%s)" % [menu.stack().ids()])
	if menu.stack().ids() == [&"game_over"]:
		var screen: Control = menu.stack().top()
		_check(not screen.panic and screen.get_node("Card/Box/Back").text == "GAME_OVER_BACK", "back to menu, as before")
		_tap(KEY_ENTER)
		await _frames(2)
		_check(menu.game == null and menu.stack().ids() == [&"title"] and quits == 0, "back at the title screen")
		var display := SimDisplay.new()
		menu.start_game(display, Launch.sabre_local(display))
		display = null
		await _frames(5)
		_check(menu.sim.game_id() == 1 and menu.stack().is_empty(), "another game starts")
	await _close()
	sections_done += 1


# --- a desynchronisation or a network error: the way back, and no word about quitting ---

func _error_that_is_not_a_panic() -> void:
	await _open_menu()
	var display := SimDisplay.new()
	menu.start_game(display, Launch.sandbox(display, 0))
	display = null
	await _frames(2)
	# What main.gd does when the bridge says the game stopped, then what the menu does.
	menu.game._stop_on_crash()
	menu.push(&"game_over", {"error": true})
	await _frames(2)
	var box: Node = menu.stack().top().get_node("Card/Box")
	var message: Label = box.get_node("Message")
	_check(message.is_visible_in_tree() and message.text.begins_with("La simulation s'est arrêtée")
			and message.text == menu.game._error_label.text, "the card holds the error: %s" % message.text)
	_check(not ("Quitte" in message.text) and not ("Échap" in message.text), "it does not ask to quit: %s" % message.text)
	_check(box.get_node("Back").text == "GAME_OVER_BACK", "the button leads back to the menu")
	await _close()
	sections_done += 1


# --- the texts ---

func _texts_fit() -> void:
	await _open_menu()
	var display := SimDisplay.new()
	menu.start_game(display, Launch.sandbox(display, 0))
	display = null
	for size in SIZES:
		root.size = size
		for code in MenuText.LANGUAGES:
			MenuText.set_language(code)
			menu.stack().reset()
			var screen: Control = menu.push(&"game_over", {"panic": true})
			await _frames(3)
			var card: Rect2 = screen.get_node("Card").get_global_rect()
			var message: Label = screen.get_node("Card/Box/Message")
			var label := "%s %s" % [size, code]
			_check(screen.get_viewport_rect().encloses(card), "%s: in the window (%s)" % [label, card])
			_check(message.get_visible_line_count() == message.get_line_count(), "%s: nothing cut" % label)
			_check(message.text != "GAME_OVER_PANIC_TEXT" and tr(&"GAME_OVER_QUIT") != "GAME_OVER_QUIT", "%s: translated" % label)
	# Open during a change of language: the sentence follows.
	var open: Label = menu.stack().top().get_node("Card/Box/Message")
	MenuText.set_language("en")
	await _frames(2)
	_check(open.text == tr(&"GAME_OVER_PANIC_TEXT") and open.text.begins_with("The game"), "the open card follows the language: %s" % open.text)
	MenuText.set_language("")
	root.size = SIZES[0]
	await _close()
	sections_done += 1

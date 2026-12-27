extends SceneTree
## Online rematch (spec 008, criterion 31 bis): two hosts linked by UDP on 127.0.0.1, one of them
## behind the real menus, at Last Stand. Rematch accepted by both, then a departure read by the
## menu, then a departure from the menu read by the other host, then one from the in-game menu, before
## the result screen. No display. Real time (GGRS), every
## wait is bounded.
## Run: godot --headless --path godot --script res://tests/menu_rematch_online_test.gd

const MenuRootScene := preload("res://menus/menu_root.tscn")
const MenuText := preload("res://menus/menu_text.gd")
const STEP := 1.0 / 60.0

var failures := 0
var sections_done := 0
var menu: Node
var other: SimDisplay


func _init() -> void:
	await process_frame
	root.size = Vector2i(1920, 1080)
	await _rematch_then_the_other_leaves()
	await _the_menu_leaves()
	await _the_in_game_menu_leaves()
	_check(sections_done == 3, "every part of the test ran to its end (%d of 3)" % sections_done)
	if failures == 0:
		print("menu rematch online ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


# --- helpers ---

func _tap(code: Key) -> void:
	for down in [true, false]:
		var e := InputEventKey.new()
		e.keycode = code
		e.physical_keycode = code
		e.pressed = down
		Input.parse_input_event(e)
		Input.flush_buffered_events()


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


## The menu plays slot 0 and stands still, the other host plays slot 1 and walks off the stage.
func _open() -> bool:
	menu = MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	# A probed port can be taken again before the launch: a few tries.
	for attempt in 3:
		var addrs := _addresses()
		var display := SimDisplay.new()
		other = SimDisplay.new()
		# Without a folder, its counters would land in the project.
		other.configure_report(ProjectSettings.globalize_path("user://menu_rematch_online_test"), "")
		var result: Dictionary = display.start_room_udp("0", addrs[0], ",".join(addrs))
		if result["ok"] and other.start_room_udp("1", addrs[1], ",".join(addrs))["ok"]:
			display.test_keep_confirmed()
			other.test_keep_confirmed()
			display.test_set_input(0, 0, 0, 0)
			other.test_set_input(-1, 0, 0, 0)
			menu.result_delay = 0.5
			menu.left_delay = 1.0
			menu.start_game(display, result)
			return true
	_check(false, "the two hosts launch")
	return false


func _close() -> void:
	other = null
	root.remove_child(menu)
	menu.free()
	for i in 30:
		await process_frame
		OS.delay_msec(10)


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
		if other != null:
			other.update((now - last) / 1000.0, null)
		last = now
	_check(false, "%s within %d s (menu '%s', other '%s', screens %s)" % [what, seconds,
			"" if menu.sim == null else menu.sim.rematch_state(),
			"" if other == null else other.rematch_state(), menu.stack().ids()])
	return false


func _result_is_open() -> bool:
	return menu.stack().ids() == [&"result"]


func _status() -> String:
	return menu.stack().top().get_node("Card/Row/Status").text


func _check_card(what: String) -> void:
	var card: Rect2 = menu.stack().top().get_node("Card").get_global_rect()
	_check(card.position.y > 946.0 and card.end.y <= 1080.0 and card.position.x >= 0.0
			and card.end.x <= 1920.0, "%s: the card stays under the floor (%s)" % [what, card])


# --- a rematch by both, then the other host leaves ---

func _rematch_then_the_other_leaves() -> void:
	if not await _open():
		return
	var sim: SimDisplay = menu.sim
	var scene: Node = menu.game
	var first_seed := sim.online_seed()
	if not await _until(40.0, "the end is confirmed", func(): return sim.rematch_state() == "vote"):
		return
	_check(menu.stack().is_empty(), "the end stays alone on screen first")
	# F5 before the screen opens: its message moves up with the card, it is not hidden.
	var replays := ProjectSettings.globalize_path("user://menu_rematch_online_test")
	scene.replay_dir = replays
	_tap(KEY_F5)
	var notice: Label = scene._notice_label
	var file: String = str(scene._last_save.get("path", "")).get_file()
	_check(scene._last_save.get("ok", false) and notice.visible and not file.is_empty() and file in notice.text,
			"F5 at the end of the match: '%s'" % notice.text)
	print("F5 message, %d lines: %s" % [notice.get_line_count(), notice.text.c_escape()])
	if not await _until(5.0, "the result screen opens", _result_is_open):
		return
	var screen: Control = menu.stack().top()
	await process_frame
	var message := notice.get_global_rect()
	var card_top: float = screen.get_node("Card").get_global_rect().position.y
	_check(notice.visible and file in notice.text and message.position.y >= 0.0 and message.end.y <= card_top,
			"the message of F5 stays readable above the card (%s, card at %s)" % [message, card_top])
	for old in DirAccess.get_files_at(replays):
		DirAccess.remove_absolute(replays.path_join(old))
	_check(not screen.get_node("Card/Row/ChangeGame").visible, "online: no change of game")
	_check(root.gui_get_focus_owner() == screen.get_node("Card/Row/Rematch"), "the focus is on Rematch")
	_check(_status() == "", "nobody answered yet: '%s'" % _status())
	_tap(KEY_ENTER)
	_check(sim.rematch_state() == "vote", "a press during the guard is not a choice")
	screen.guard = 0.0
	_tap(KEY_ENTER)
	_check(sim.rematch_state() == "waiting", "Rematch passes the choice on")
	await process_frame
	await process_frame
	for language in MenuText.LANGUAGES:
		MenuText.set_language(language)
		await process_frame
		_check("J2" in _status() and not "RESULT" in _status(), "%s: waiting for J2: '%s'" % [language, _status()])
		_check_card(language)
	MenuText.set_language("fr")
	_tap(KEY_ENTER)
	_check(sim.rematch_state() == "waiting", "a second press changes nothing")
	await _until(5.0, "the other host reads it", func(): return other.rematch_accepted() == PackedInt32Array([0]))
	_check(other.accept_rematch(), "the other host accepts")
	if not await _until(20.0, "the next match runs", func():
			return sim.rematch_state() == "" and other.rematch_state() == "" and sim.online_seed() != first_seed):
		return
	_check(sim.online_seed() == other.online_seed(), "the same new seed")
	await process_frame
	_check(menu.stack().is_empty() and menu.sim == sim and menu.game == scene and scene.keys_enabled,
			"the screen closes, the game goes on in the same scene")
	await _until(10.0, "both play it", func():
		return sim.online_confirmed_steps() > 30 and other.online_confirmed_steps() > 30)
	var mine := sim.test_confirmed_sums()
	var theirs := other.test_confirmed_sums()
	var common := mini(mine.size(), theirs.size())
	_check(common > 60 and mine.slice(0, common) == theirs.slice(0, common), "the same steps on both hosts")
	# The end of the rematch: the other host goes back to its menu.
	if not await _until(40.0, "the result screen again", _result_is_open):
		return
	await _until(5.0, "the other host is there too", func(): return other.rematch_state() == "vote")
	_check(other.leave_rematch(), "the other host leaves")
	if not await _until(5.0, "the departure is read", func(): return sim.rematch_state() == "left"):
		return
	await process_frame
	await process_frame
	_check(_status() == "J2 est parti", "the screen says who left: '%s'" % _status())
	_check(menu.stack().top().get_node("Card/Row/MainMenu").text == "CONTINUER"
			and root.gui_get_focus_owner() == menu.stack().top().get_node("Card/Row/MainMenu"),
			"one button left, with the focus")
	_check_card("left")
	await _until(5.0, "the online screen comes back", func(): return menu.game == null)
	_check(menu.stack().ids() == [&"title", &"main_menu", &"launch"], "online screen: %s" % [menu.stack().ids()])
	await _close()
	sections_done += 1


# --- the player of the menu leaves ---

func _the_menu_leaves() -> void:
	if not await _open():
		return
	if not await _until(40.0, "the result screen opens", _result_is_open):
		return
	menu.stack().top().guard = 0.0
	_tap(KEY_ESCAPE)
	_check(menu.sim != null and menu.sim.rematch_state() == "leaving", "the others are told first")
	await _until(5.0, "the main menu comes", func(): return menu.game == null)
	_check(menu.stack().ids() == [&"title", &"main_menu"], "main menu: %s" % [menu.stack().ids()])
	await _until(5.0, "the other host reads it", func(): return other.rematch_state() == "left")
	_check(other.rematch_slots() == PackedInt32Array([0]), "it knows who left")
	await _close()
	sections_done += 1


# --- the player leaves by the in-game menu, right after the end ---

func _the_in_game_menu_leaves() -> void:
	if not await _open():
		return
	# The result screen never comes by itself here.
	menu.result_delay = 1000.0
	if not await _until(40.0, "the vote", func():
			return menu.sim.rematch_state() == "vote" and other.rematch_state() == "vote"):
		return
	menu.push(&"in_game")
	menu.push(&"quit_confirm")
	await process_frame
	menu.stack().top().get_node("List/Quit").pressed.emit()
	_check(menu.sim != null and menu.sim.rematch_state() == "leaving", "the others are told first")
	await process_frame
	await process_frame
	_check(menu.sim == null or menu.stack().ids() == [&"result"], "the screen says it: %s" % [menu.stack().ids()])
	await _until(5.0, "the main menu comes", func(): return menu.game == null)
	_check(menu.stack().ids() == [&"title", &"main_menu"], "main menu: %s" % [menu.stack().ids()])
	await _until(2.0, "the other host reads it at once", func(): return other.rematch_state() == "left")
	_check(other.rematch_slots() == PackedInt32Array([0]), "it knows who left")
	await _close()
	sections_done += 1

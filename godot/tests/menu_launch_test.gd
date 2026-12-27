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
## Made up, well formed (universe, individual account, a low number): never a real account.
const FAKE_STEAM_ID := "76561197960265729"
const MenuScreen := preload("res://menus/menu_screen.gd")
const Build := preload("res://build.gd")
const MenuSettingRow := preload("res://menus/menu_setting_row.gd")
const MenuTheme := preload("res://menus/menu_theme.gd")
const MenuText := preload("res://menus/menu_text.gd")
const ArenaText := preload("res://menus/arena_text.gd")
const UdpPorts := preload("res://tests/udp_ports.gd")
const REMEMBER_PATH := "user://settings_steam_entries_test.cfg"
const PLAYERS := 3
const MAX_FRAMES := 3000
const STEP := 1.0 / 60.0

var failures := 0
var _ports := UdpPorts.new()
var sections_done := 0


func _init() -> void:
	await process_frame
	_started_rule()
	_main_holds_no_launch_logic()
	await _local_modes()
	await _refusals_are_shown_as_is()
	await _group_udp()
	await _steam_identifier()
	await _remembered_entries()
	await _arena_choice()
	await _online_entries()
	await _solo_course()
	await _solo_arenas()
	await _solo_arena_is_kept()
	await _one_step_per_push()
	await _fields_do_not_trap_the_focus()
	# A script error ends a coroutine silently: every part counts itself when it reaches its end.
	_check(sections_done == 12, "every part of the test ran to its end (%d of 12)" % sections_done)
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
	var direct := RegEx.create_from_string("_sim\\.(start|toggle_sabre|toggle_last_stand|start_duel_udp|start_duel_steam|start_room_udp|start_room_steam)\\(")
	_check(direct.search(source) == null, "main.gd calls a launch method of the bridge directly")
	# The guard bites: the pattern finds what launch.gd does.
	var launch_source := FileAccess.get_file_as_string("res://launch.gd")
	_check(RegEx.create_from_string("sim\\.start\\(").search(launch_source) != null, "guard: launch.gd holds the call")
	for mode in ["sandbox", "sabre_local", "duel_udp", "duel_steam", "room_udp", "room_steam", "last_stand_local"]:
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
	screen.get_node("List/Sandbox").grab_focus()
	await _enter()
	menu.finish_transitions()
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

	# Sabre local, on the Solo screen.
	menu = await _open_menu()
	screen = menu.push(&"solo")
	await process_frame
	screen.get_node("List/Sabre").grab_focus()
	await _enter()
	menu.finish_transitions()
	_check(menu.game != null and menu.sim.game_id() == 1, "sabre: the Sabre runs")
	_check(menu.stack().is_empty(), "sabre: the stack is empty")
	_check(menu.game._notice_label.visible and not menu.game._notice_label.text.is_empty(),
			"sabre: the bridge's message is shown as a notice (%s)" % menu.game._notice_label.text)
	var sabre_reference := SimDisplay.new()
	_check(Launch.sabre_local(sabre_reference)["message"] == menu.game._notice_label.text,
			"sabre: the same message as launch.gd gives")
	await _close(menu)

	# Last Stand local: always Last Stand (F8 would toggle back), 8 players, own frame and zoom
	# from the first frame; then, after leaving, the sandbox, the Sabre and Last Stand again, each
	# with its own frame and zoom. (The in-game menu, resume and leave are menu_return_test.gd's.)
	menu = await _open_menu()
	screen = menu.push(&"solo")
	await process_frame
	var button: Button = screen.get_node("List/LastStand")
	_check(button.is_in_group(Launch.GROUP) and button.text == "LAUNCH_LAST_STAND",
			"last stand: the button is a launch button with its text key")
	button.grab_focus()
	await _enter()
	menu.finish_transitions()
	_check(menu.game != null and menu.sim.game_id() == 2, "last stand: Last Stand runs")
	_check(menu.sim.player_count() == Launch.last_stand_players(), "last stand: the F8 player count")
	_check(menu.stack().is_empty(), "last stand: the stack is empty")
	_check(menu.game._frame == Rect2(0, 0, 1676, 943)
			and is_equal_approx(menu.game._zoom, 110.0 / 96.0)
			and is_equal_approx(menu.game._camera.zoom.x, 110.0 / 96.0)
			and menu.game._camera.position.is_equal_approx(menu.game._frame.get_center()),
			"last stand: frame, zoom and camera are right at once")
	var last_stand_reference := SimDisplay.new()
	_check(Launch.last_stand_local(last_stand_reference, Launch.last_stand_players())["message"]
			== menu.game._notice_label.text, "last stand: the same message as launch.gd gives")
	var sandbox_zoom := SimDisplay.display_zoom()
	for mode in [[&"Sandbox", 0], [&"Sabre", 1], [&"LastStand", 2]]:
		menu.leave_game()
		for i in 3:
			await process_frame
		menu.push(&"launch" if mode[0] == &"Sandbox" else &"solo")
		await process_frame
		menu.stack().top().get_node("List/%s" % mode[0]).pressed.emit()
		menu.finish_transitions()
		for i in 3:
			await process_frame
		var shown: Node = menu.game
		_check(shown != null and menu.sim.game_id() == mode[1], "last stand then %s: it runs" % mode[0])
		if shown == null:
			continue
		var is_last_stand: bool = mode[1] == 2
		_check(is_last_stand == (shown._frame == Rect2(0, 0, 1676, 943)),
				"last stand then %s: the right frame (%s)" % [mode[0], shown._frame])
		var want_zoom := 110.0 / 96.0 if is_last_stand else sandbox_zoom
		_check(is_equal_approx(shown._zoom, want_zoom) and is_equal_approx(shown._camera.zoom.x, want_zoom),
				"last stand then %s: the right zoom (%s)" % [mode[0], shown._zoom])
	await _close(menu)
	# A refused player count shows the bridge's text, like the other refusals.
	var refused := SimDisplay.new()
	_check(not Launch.last_stand_local(refused, 9)["ok"] and not Launch.last_stand_local(refused, -1)["ok"]
			and refused.game_id() == -1, "last stand: a bad count is refused by the bridge")
	sections_done += 1


# --- task 7: the entry forms ---

func _addresses(ports: Array[int]) -> PackedStringArray:
	var out := PackedStringArray()
	for port in ports:
		out.append("127.0.0.1:%d" % port)
	return out


## The menu on a form screen: [menu, screen].
func _open_form(id: StringName) -> Array:
	var menu := await _open_menu()
	menu.push(&"launch")
	menu.push(id)
	await process_frame
	return [menu, menu.stack().top()]


func _fill(screen: Control, values: Dictionary) -> void:
	for field in values:
		screen.get_node("Form/%s" % field).text = values[field]


## Presses Launch and checks the screen as a refusal leaves it: no game, same screen, the
## bridge's text as is on the message line (not translated), the focus on the button, the menu
## still usable (back works). `expected` is the text the bridge gives for the same values.
func _expect_refusal(menu: Node, screen: Control, expected: String, what: String) -> void:
	var button: Button = screen.get_node("Form/Launch")
	var depth: int = menu.stack().depth()
	var nodes := root.get_child_count()
	button.pressed.emit()
	# A few frames: nothing opens later either, and the message stays.
	for i in 5:
		await process_frame
	_check(root.get_child_count() == nodes, "%s: no scene is opened" % what)
	var message: Label = screen.get_node("Message")
	_check(menu.game == null and menu.stack().top() == screen and menu.stack().depth() == depth,
			"%s: nothing started, the screen stays" % what)
	_check(message.visible and message.text == expected, "%s: the message is the bridge's, as is (%s)" % [what, message.text])
	_check(message.auto_translate_mode == Node.AUTO_TRANSLATE_MODE_DISABLED, "%s: the message is never translated" % what)
	_check(_focus() == button, "%s: the focus is on the launch button" % what)


## Criteria 22 and 25: for refused values, the screen shows what the bridge says for the same
## texts, which is what the command line shows (main.gd adds its own prefix, nothing else).
func _refusals_are_shown_as_is() -> void:
	var addrs := _addresses(_ports.take(3))
	var peers := ",".join(addrs)
	var main := await _main_by_arguments()
	main.set_process(false)
	var udp_cases := [
		["no value at all", {"Slot": "", "Local": "", "Peers": ""}],
		["slot out of range", {"Slot": "3", "Local": addrs[0], "Peers": peers}],
		["slot not a number", {"Slot": "x", "Local": addrs[0], "Peers": peers}],
		["local is not the slot's address", {"Slot": "1", "Local": addrs[0], "Peers": peers}],
		["unreadable peers", {"Slot": "0", "Local": addrs[0], "Peers": addrs[0] + ",nope"}],
		["one player", {"Slot": "0", "Local": addrs[0], "Peers": addrs[0]}],
		["the same address twice", {"Slot": "0", "Local": addrs[0], "Peers": "%s,%s" % [addrs[0], addrs[0]]}],
		["port 0", {"Slot": "0", "Local": "127.0.0.1:0", "Peers": "127.0.0.1:0,%s" % addrs[1]}],
		["off the loopback", {"Slot": "0", "Local": addrs[0], "Peers": "%s,192.168.1.9:%s" % [addrs[0], addrs[1].get_slice(":", 1)]}],
	]
	var form := await _open_form(&"room_udp")
	var menu: Node = form[0]
	var screen: Control = form[1]
	for case in udp_cases:
		var values: Dictionary = case[1]
		var expected: Dictionary = Launch.room_udp(SimDisplay.new(), values["Slot"], values["Local"], values["Peers"])
		_check(not expected["ok"], "%s: the bridge refuses" % case[0])
		_fill(screen, values)
		await _expect_refusal(menu, screen, expected["message"], "udp group, " + case[0])
		# The command line says the same, with its own prefix.
		main._error_label.visible = false
		main._start_room_from_arguments(PackedStringArray(["--room=udp", "--slot=" + values["Slot"],
				"--local=" + values["Local"], "--peers=" + values["Peers"]]))
		_check(main._error_label.visible and main._error_label.text == "Partie en ligne refusée : " + expected["message"],
				"udp group, %s: the arguments show the same text" % case[0])
	await _close(menu)

	# Steam forms: only values the bridge refuses BEFORE it would start Steam (a malformed list or
	# identifier; without the feature, the build refusal). An empty field asks for the own
	# identifier, which starts Steam in a Steam build: never done here.
	var steam_cases := [["not an identifier", "abc"], ["too short", "12345"], ["a list item that is not one", "1,2,3"]]
	for entry in [[&"duel_steam", "Peer"], [&"room_steam", "Ids"]]:
		form = await _open_form(entry[0])
		menu = form[0]
		screen = form[1]
		for case in steam_cases:
			var expected: Dictionary = Launch.duel_steam(SimDisplay.new(), case[1]) if entry[0] == &"duel_steam" \
					else Launch.room_steam(SimDisplay.new(), case[1], "")
			_check(not expected["ok"], "%s %s: the bridge refuses" % [entry[0], case[0]])
			_fill(screen, {entry[1]: case[1]})
			await _expect_refusal(menu, screen, expected["message"], "%s, %s" % [entry[0], case[0]])
		await _close(menu)
	await _close(main)
	sections_done += 1


## Criterion 25, end to end on the loopback: a refusal binds nothing, a corrected second try
## starts the group, and its three hosts reach `running`. Real time: the handshake needs a few
## milliseconds, as in room_udp_test.gd.
func _group_udp() -> void:
	var addrs := _addresses(_ports.take(PLAYERS))
	var peers := ",".join(addrs)
	# Another host already holds slot 0's port.
	var occupant := SimDisplay.new()
	var taken := occupant.start_room_udp("0", addrs[0], peers)
	_check(taken["ok"], "setup: a host holds the port: %s" % taken["message"])
	var form := await _open_form(&"room_udp")
	var menu: Node = form[0]
	var screen: Control = form[1]
	var good := {"Slot": "0", "Local": addrs[0], "Peers": peers}
	# 1. A slot out of range: refused.
	_fill(screen, {"Slot": "9", "Local": addrs[0], "Peers": peers})
	await _expect_refusal(menu, screen, Launch.room_udp(SimDisplay.new(), "9", addrs[0], peers)["message"], "bad slot")
	# 2. Corrected, but the port is taken: refused with the bridge's text.
	_fill(screen, good)
	var busy: Dictionary = Launch.room_udp(SimDisplay.new(), "0", addrs[0], peers)
	_check(not busy["ok"] and "déjà pris" in busy["message"], "the bridge says the port is taken: %s" % busy["message"])
	await _expect_refusal(menu, screen, busy["message"], "port taken")
	# 3. The port is free again (the holder is dropped): the same values start the group. Nothing
	# stayed bound by the refusals, or this would be refused too.
	occupant = null
	for i in 3:
		await process_frame
	screen.get_node("Form/Launch").pressed.emit()
	# Online, the fade runs to its end (not forced): the session waits its 0.3 s unstepped while
	# the two other hosts already send to it.
	_check(menu.is_entering_game() and menu.game == null, "the group starts behind a fade")
	var hosts: Array[SimDisplay] = []
	for slot in [1, 2]:
		var other := SimDisplay.new()
		var result := other.start_room_udp(str(slot), addrs[slot], peers)
		_check(result["ok"], "host %d joins: %s" % [slot, result["message"]])
		hosts.append(other)
	var waited := 0
	while waited < MAX_FRAMES and menu.game == null:
		waited += 1
		OS.delay_msec(2)
		for host in hosts:
			host.update(STEP, null)
		await process_frame
	_check(menu.game != null and menu.stack().is_empty(), "the corrected try starts the group")
	if menu.game == null:
		await _close(menu)
		sections_done += 1
		return
	var sim: SimDisplay = menu.sim
	_check(sim.online_status() == "synchronizing" and sim.online_local_slot() == 0
			and sim.player_count() == PLAYERS, "the group waits for its peers in slot 0")
	hosts.push_front(sim)
	var frame := 0
	var running := false
	while frame < MAX_FRAMES and not running:
		frame += 1
		running = true
		for host in hosts:
			running = running and host.online_status() == "running"
		if not running:
			OS.delay_msec(2)
		hosts[1].update(STEP, null)
		hosts[2].update(STEP, null)
		await process_frame
	_check(running, "the three hosts reach running after %d frames" % frame)
	_check(menu.game._notice_label.text == Launch.room_udp(SimDisplay.new(), "9", addrs[0], peers)["message"]
			or not menu.game._notice_label.text.is_empty(), "the group message is shown in the game")
	hosts.clear()
	await _close(menu)
	for i in 30:
		await process_frame
	sections_done += 1


# --- Steam identifier, clipboard ---

## Criterion 26, without Steam: nothing is shown or invented unless the bridge gives it; when it
## does (here a made up result), the identifier is shown, and the same button copies it.
func _steam_identifier() -> void:
	for id in [&"duel_steam", &"room_steam"]:
		var form := await _open_form(id)
		var menu: Node = form[0]
		var screen: Control = form[1]
		var own: Label = screen.get_node("Form/OwnId")
		var show: Button = screen.get_node("Form/ShowId")
		_check(own.text.is_empty() and screen.steam_id.is_empty(), "%s: no identifier before the bridge gives one" % id)
		if not SimDisplay.steam_build():
			# Without the feature the bridge refuses before Steam: safe to press.
			var asked: Dictionary = Launch.duel_steam(SimDisplay.new(), "") if id == &"duel_steam" \
					else Launch.room_steam(SimDisplay.new(), "", "")
			show.pressed.emit()
			await process_frame
			_check(screen.get_node("Message").text == asked["message"] and menu.game == null,
					"%s: the refusal is shown as is, no game" % id)
			_check(own.text.is_empty() and screen.steam_id.is_empty(), "%s: still no identifier (none is invented)" % id)
		# A result as the bridge gives it when it only shows the identifier.
		var label_before := show.text
		screen._after_attempt({"ok": true, "message": "x", "duel": false, "steam_id": FAKE_STEAM_ID})
		_check(own.text.contains(FAKE_STEAM_ID) and screen.steam_id == FAKE_STEAM_ID, "%s: the identifier is shown" % id)
		_check(show.text != label_before, "%s: the button now says copy" % id)
		var has_clipboard := DisplayServer.has_feature(DisplayServer.FEATURE_CLIPBOARD)
		if has_clipboard:
			DisplayServer.clipboard_set("")
		show.pressed.emit()
		await process_frame
		if has_clipboard:
			_check(DisplayServer.clipboard_get() == FAKE_STEAM_ID, "%s: the button copies the identifier" % id)
		_check(menu.game == null, "%s: copying starts nothing" % id)
		await _close(menu)
	sections_done += 1


# --- criterion 47: the last accepted Steam entries ---

## A made up result of the bridge stands for an accepted launch (a real one would open Steam). The
## made up identifiers have no player's shape: the real bridge refuses them before Steam.
func _remembered_entries() -> void:
	var settings := root.get_node("Reglages")
	settings.use_test_path(REMEMBER_PATH)
	DirAccess.remove_absolute(REMEMBER_PATH)
	var accepted := {"ok": true, "message": "x", "duel": true, "steam_id": FAKE_STEAM_ID}
	for entry in [[&"duel_steam", "Peer", "11111111111111111"], [&"room_steam", "Ids", "22222222222222222,33333333333333333"]]:
		var id: StringName = entry[0]
		var typed: String = entry[2]
		var form := await _open_form(id)
		var screen: Control = form[1]
		var field := _field_named(screen, entry[1])
		_check(field.text == "" and _focus() == field, "%s: nothing kept, empty field with the focus" % id)
		field.text = " %s " % typed
		screen._after_attempt({"ok": false, "message": "x"})
		screen._after_attempt({"ok": true, "message": "x", "duel": false, "steam_id": FAKE_STEAM_ID})
		_check(not FileAccess.file_exists(REMEMBER_PATH) or not typed in FileAccess.get_file_as_string(REMEMBER_PATH),
				"%s: a refusal or the own identifier writes nothing" % id)
		screen._after_attempt(accepted)
		await _close(form[0])

		# The next start of the game reads the file.
		settings.load_file()
		form = await _open_form(id)
		screen = form[1]
		field = _field_named(screen, entry[1])
		var button: Button = screen.get_node("Form/Launch")
		_check(field.text == typed and field.editable, "%s: the field is filled with the accepted entry" % id)
		_check(_focus() == button, "%s: the focus is on the launch button" % id)
		_check(&"confirm" in screen.help_actions() and not &"next" in screen.help_actions(),
				"%s: the help bar says Enter validates" % id)
		# Without the feature the bridge refuses before Steam: safe to press.
		if not SimDisplay.steam_build():
			var presses := [0]
			button.pressed.connect(func(): presses[0] += 1)
			await _enter()
			await _pad(JOY_BUTTON_A)
			_check(presses[0] == 2, "%s: one press launches, keyboard and gamepad (%d)" % [id, presses[0]])
			# Those two presses were refusals of the bridge, as is this one: nothing is replaced.
			field.text = "abc"
			button.pressed.emit()
			await process_frame
			field.text = ""
			screen.get_node("Form/ShowId").pressed.emit()
			await process_frame
			button.pressed.emit()
			await process_frame
			await _close(form[0])
			settings.load_file()
			form = await _open_form(id)
			_check(_field_named(form[1], entry[1]).text == typed, "%s: refusals and an empty field keep the entry" % id)
		await _close(form[0])
	_check(settings.duel_peer() == "11111111111111111" and settings.group_ids() == "22222222222222222,33333333333333333",
			"duel and group are kept apart")
	DirAccess.remove_absolute(REMEMBER_PATH)
	settings.use_test_path(REMEMBER_PATH)
	sections_done += 1


# --- spec 016: the arena row of the Steam screens ---

## `point` is in the menu's coordinates; the event is in the window's.
func _click(point: Vector2) -> void:
	var at: Vector2 = root.get_final_transform() * point
	var motion := InputEventMouseMotion.new()
	motion.position = at
	motion.global_position = at
	Input.parse_input_event(motion)
	Input.flush_buffered_events()
	for down in [true, false]:
		var event := InputEventMouseButton.new()
		event.button_index = MOUSE_BUTTON_LEFT
		event.position = at
		event.global_position = at
		event.pressed = down
		Input.parse_input_event(event)
		Input.flush_buffered_events()
	await process_frame


## Keyboard, gamepad and mouse change the value; it reaches launch.gd; it is remembered after an
## accepted launch only. A launch on a non flat arena is refused before the bridge: no Steam.
func _arena_choice() -> void:
	var settings := root.get_node("Reglages")
	settings.use_test_path(REMEMBER_PATH)
	DirAccess.remove_absolute(REMEMBER_PATH)
	# A real window size, so that a click lands on a control.
	var size_before := root.size
	root.size = Vector2i(1152, 648)
	for entry in [[&"duel_steam", "Peer", "11111111111111111", "ledges", "duel_arena"],
			[&"room_steam", "Ids", "22222222222222222,33333333333333333", "hanging_roof", "group_arena"]]:
		var id: StringName = entry[0]
		var other: String = entry[3]
		var form := await _open_form(id)
		var menu: Node = form[0]
		var screen: Control = form[1]
		menu.finish_transitions()
		await process_frame
		var row: Button = screen.get_node("Form/Arena")
		var button: Button = screen.get_node("Form/Launch")
		var field := _field_named(screen, entry[1])
		_check(screen.arena == "flat" and row.value_label == screen.tr(&"ARENA_FLAT"), "%s: the flat arena first" % id)
		_check(_focus() == field and &"change" in screen.help_actions(), "%s: focus on the field, the bar says change" % id)
		var order: Array = MenuScreen.focusables(screen).map(func(control): return String(control.name))
		_check(order == ["ShowId", entry[1], "Arena", "Launch", "Back"], "%s: the order of the instruction (%s)" % [id, order])
		await _tap_key(KEY_ENTER)
		_check(_focus() == button and screen.arena == "flat" and not screen.get_node("Message").visible,
				"%s: Enter in the field goes to Launch, past the arena, and launches nothing" % id)
		field.grab_focus()
		await _tap_key(KEY_DOWN)
		_check(_focus() == row, "%s: down from the field reaches the row" % id)
		for press in [_tap_key.bind(KEY_RIGHT), _tap_key.bind(KEY_LEFT), _pad.bind(JOY_BUTTON_DPAD_RIGHT),
				_pad.bind(JOY_BUTTON_DPAD_LEFT), _tap_key.bind(KEY_ENTER), _pad.bind(JOY_BUTTON_A),
				_click.bind(row.get_global_rect().get_center())]:
			var before: String = screen.arena
			await press.call()
			_check(screen.arena == (other if before == "flat" else "flat") and _focus() == row,
					"%s: %s changes the value (%s)" % [id, press, screen.arena])
		_check(screen.arena == other and row.value_label != screen.tr(&"ARENA_FLAT"), "%s: the other arena is shown" % id)
		# A name without a text is seen, never shown as the flat arena.
		for nameless in ["moon", ""]:
			screen.arena = nameless
			screen._show_arena()
			_check(row.value_label == nameless, "%s: a name without a text shows itself (%s)" % [id, row.value_label])
		screen.arena = other
		screen._show_arena()

		# Given to the bridge by its number. The entry is not the identifier of a player: the bridge
		# refuses it before Steam, with or without the feature. A second try gives the same arena.
		field.text = entry[2]
		for attempt in 2:
			var asked: Dictionary = screen._launch_attempt(SimDisplay.new())
			_check(asked["asked_arena"] == 1, "%s: the bridge receives the arena shown (%s)" % [id, asked])
			_check(not asked["ok"] and asked["message"] != Launch.UNKNOWN_ARENA, "%s: refused for the entry" % id)
			button.pressed.emit()
			await process_frame
			_check(screen.get_node("Message").text == asked["message"] and menu.game == null
					and not menu.is_entering_game(), "%s: refused, no game" % id)
			_check(screen.arena == other, "%s: the arena stays after a refusal" % id)
		_check(not FileAccess.get_file_as_string(REMEMBER_PATH).contains(entry[4]), "%s: a refused launch writes nothing" % id)
		# Without the feature the bridge refuses before Steam: safe to press.
		if not SimDisplay.steam_build():
			screen.get_node("Form/ShowId").pressed.emit()
			await process_frame
			_check(screen._id_attempt(SimDisplay.new())["asked_arena"] == 0, "%s: the identifier asks no arena" % id)
			_check(not FileAccess.get_file_as_string(REMEMBER_PATH).contains(entry[4]),
					"%s: pressing for the identifier writes nothing" % id)
		screen._after_attempt({"ok": true, "message": "x", "duel": false, "steam_id": FAKE_STEAM_ID})
		_check(not FileAccess.get_file_as_string(REMEMBER_PATH).contains(entry[4]), "%s: the own identifier writes nothing" % id)
		screen._after_attempt({"ok": true, "message": "x", "duel": true})
		await _close(menu)

		settings.load_file()
		form = await _open_form(id)
		screen = form[1]
		_check(screen.arena == other and _focus() == screen.get_node("Form/Launch"),
				"%s: the accepted arena is read back, focus on Launch" % id)
		_check(settings.get(entry[4].insert(0, "_")) == other, "%s: kept under its own key" % id)
		await _close(form[0])
	_check(settings.duel_arena() == "ledges" and settings.group_arena() == "hanging_roof", "one arena per game")

	# A name the game does not have is refused without calling the bridge (no `arena` in the result).
	for refused: Dictionary in [Launch.duel_steam(SimDisplay.new(), "abc", "hanging_roof"),
			Launch.room_steam(SimDisplay.new(), "abc", "", "", "ledges"),
			Launch.duel_steam(SimDisplay.new(), "abc", "moon"),
			Launch.room_steam(SimDisplay.new(), "abc", "", "", "")]:
		_check(refused == {"ok": false, "message": Launch.UNKNOWN_ARENA}, "an unknown arena is refused: %s" % refused)

	# An unknown value in the file is the flat arena.
	var file := FileAccess.open(REMEMBER_PATH, FileAccess.WRITE)
	file.store_string("[steam]\nduel_arena=\"moon\"\n")
	file.close()
	settings.load_file()
	var unknown := await _open_form(&"duel_steam")
	_check(unknown[1].arena == "flat", "an unknown arena shows the flat one")
	await _close(unknown[0])
	DirAccess.remove_absolute(REMEMBER_PATH)
	settings.use_test_path(REMEMBER_PATH)
	root.size = size_before
	sections_done += 1


# --- criterion 47: the games by their name, no development tool in the exported game ---

func _online_entries() -> void:
	var names := func(screen: Control) -> Array:
		return MenuScreen.focusables(screen).map(func(control): return String(control.name))
	var games := ["DuelSteam", "RoomSteam"]
	for exported in [false, true]:
		var menu := await _open_menu()
		Build.exported = exported
		menu.push(&"launch")
		await process_frame
		var screen: Control = menu.stack().top()
		var expected := games + (["Back"] if exported else ["Sandbox", "RoomUdp", "Back"])
		var at := "exported" if exported else "development"
		_check(names.call(screen) == expected, "%s: the entries, in order (%s)" % [at, names.call(screen)])
		for tool in ["Sandbox", "RoomUdp"]:
			_check(screen.has_node("List/%s" % tool) != exported, "%s: %s" % [at, tool])
		_check(_focus() == screen.get_node("List/DuelSteam"), "%s: the focus starts on the Sabre" % at)
		# Down walks the whole list and comes back to the first entry; Up goes to the last.
		var walked: Array = []
		for i in expected.size():
			walked.append(String(_focus().name))
			await _tap_key(KEY_DOWN)
		_check(walked == expected and _focus().name == &"DuelSteam", "%s: down loops (%s)" % [at, walked])
		await _pad(JOY_BUTTON_DPAD_UP)
		_check(_focus().name == &"Back", "%s: up from the first entry goes to the last" % at)
		for entry in [["DuelSteam", &"duel_steam"], ["RoomSteam", &"room_steam"]]:
			screen.get_node("List/%s" % entry[0]).grab_focus()
			await _enter()
			_check(menu.stack().top().screen_id == entry[1], "%s: %s opens %s" % [at, entry[0], entry[1]])
			menu.pop()
			await process_frame
		# The Solo screen is the same in the exported game: Flow is no development tool.
		menu.pop()
		var solo: Control = menu.push(&"solo")
		await process_frame
		var wanted := ["Flow", "Course", "Sabre", "SabreArena", "LastStand", "LastStandArena", "Back"]
		_check(names.call(solo) == wanted, "%s: the Solo entries (%s)" % [at, names.call(solo)])
		_check(_focus() == solo.get_node("List/Flow"), "%s: the focus starts on Flow" % at)
		for entry in ["Flow", "Sabre", "LastStand"]:
			_check(solo.get_node("List/%s" % entry).is_in_group(Launch.GROUP), "%s launches" % entry)
		# The three courses of the bridge, the first one at the start, never the test course.
		var course: Button = solo.get_node("List/Course")
		var shown: Array[String] = []
		for number in [1, 2, 3]:
			_check(menu.flow_course == number and not course.greyed, "%s: course %d (%d)" % [at, number, menu.flow_course])
			shown.append(course.value_label)
			course.pressed.emit()
		_check(shown == ["1 : Premiers bonds", "2 : Dash et glissade", "3 : Tout enchaîner"], "%s: their names (%s)" % [at, shown])
		_check(menu.flow_course == 1 and menu.game == null, "%s: it loops and starts nothing" % at)
		await _close(menu)
	Build.exported = false
	sections_done += 1


# --- criterion 43: the course is a setting of Flow, under it, not one more game ---

func _solo_course() -> void:
	# One course: the colours of the other rows, no triangles, nothing to change. With one
	# arena per training too, nothing in the bar.
	var menu := await _open_menu()
	menu.push(&"main_menu")
	var screen: Control = menu.push(&"solo", {"courses": [FlowDisplay.test_course()],
			"arenas": {1: PackedStringArray(["flat"]), 2: PackedStringArray(["flat"])}})
	await process_frame
	var flow: Button = screen.get_node("List/Flow")
	var sabre: Button = screen.get_node("List/Sabre")
	var row: Button = screen.get_node("List/Course")
	_check(row is MenuSettingRow and row.greyed and not row.has_arrows(), "one course: no triangles")
	_check(row.get_theme_font_size("font_size") < sabre.get_theme_font_size("font_size"), "smaller than a game")
	_check(row.get_theme_stylebox("normal").content_margin_left > sabre.get_theme_stylebox("normal").content_margin_left,
			"set back from the games")
	var name_color := row.get_theme_color("font_color")
	_check(name_color == sabre.get_theme_color("font_color") and name_color == row._color()
			and _contrast(name_color, MenuTheme.BACKGROUND) >= 4.5, "one course, not selected: the usual grey")
	_check(not &"change" in screen.help_actions(), "one course: the bar does not say change")
	await _tap_key(KEY_DOWN)
	_check(_focus() == row, "the row still takes the focus")
	_check(row.get_theme_color("font_focus_color") == MenuTheme.SELECTED and row._color() == MenuTheme.SELECTED,
			"one course, selected: name and value in pure white, like any selected row")
	_check(row.get_theme_font_size("font_size") < sabre.get_theme_font_size("font_size"), "selected: still smaller than a game")
	await _tap_key(KEY_RIGHT)
	await _pad(JOY_BUTTON_DPAD_LEFT)
	await _pad(JOY_BUTTON_A)
	_check(menu.flow_course == FlowDisplay.test_course() and menu.game == null, "nothing changes, nothing starts")
	await _close(menu)

	# One course and today's arenas: the bar on screen says change and stays the same on every row
	# (the grid behind it does not move with the selection).
	menu = await _open_menu()
	menu.push(&"main_menu")
	screen = menu.push(&"solo", {"courses": [FlowDisplay.test_course()]})
	await process_frame
	var bar: Node = menu.ui_root().get_node("HelpBar")
	var says_change := func() -> bool: return bar.shown.any(func(item): return item[1] == screen.tr(&"HELP_CHANGE"))
	for selected in MenuScreen.focusables(screen):
		_check(_focus() == selected and says_change.call(),
				"%s selected: the bar (%s)" % [selected.name, bar.shown])
		await _tap_key(KEY_DOWN)
	await _close(menu)

	# Several courses, on the keyboard then on the gamepad. The list ends on the
	# test course, which is not in the list of the bridge: it is what must run.
	var courses := [1, 2, 3, FlowDisplay.test_course()]
	for device in ["keyboard", "gamepad"]:
		var right: Callable = _tap_key.bind(KEY_RIGHT) if device == "keyboard" else _pad.bind(JOY_BUTTON_DPAD_RIGHT)
		var left: Callable = _tap_key.bind(KEY_LEFT) if device == "keyboard" else _pad.bind(JOY_BUTTON_DPAD_LEFT)
		var down: Callable = _tap_key.bind(KEY_DOWN) if device == "keyboard" else _pad.bind(JOY_BUTTON_DPAD_DOWN)
		var up: Callable = _tap_key.bind(KEY_UP) if device == "keyboard" else _pad.bind(JOY_BUTTON_DPAD_UP)
		var press: Callable = _enter if device == "keyboard" else _pad.bind(JOY_BUTTON_A)
		menu = await _open_menu()
		menu.push(&"main_menu")
		screen = menu.push(&"solo", {"courses": courses})
		await process_frame
		flow = screen.get_node("List/Flow")
		row = screen.get_node("List/Course")
		_check(row.has_arrows() and not row.greyed and &"change" in screen.help_actions(), "%s: triangles and the bar" % device)
		_check(row.get_theme_color("font_color") == screen.get_node("List/Sabre").get_theme_color("font_color"),
				"%s: the colour of what can be used" % device)
		await down.call()
		_check(_focus() == row and row._color() == MenuTheme.SELECTED, "%s: down from Flow" % device)
		var names := {}
		for number in courses:
			_check(menu.flow_course == number, "%s: course %d (%d)" % [device, number, menu.flow_course])
			names[row.value_label] = true
			await right.call()
		_check(names.size() == courses.size(), "%s: a name each (%s)" % [device, names.keys()])
		_check(menu.flow_course == 1, "%s: right loops" % device)
		await press.call()
		_check(menu.flow_course == 2 and menu.game == null, "%s: a press goes to the next one, starts nothing" % device)
		await left.call()
		await left.call()
		_check(menu.flow_course == FlowDisplay.test_course(), "%s: left loops (%d)" % [device, menu.flow_course])
		await up.call()
		_check(_focus() == flow, "%s: back on Flow" % device)
		await press.call()
		menu.finish_transitions()
		await process_frame
		_check(menu.game != null and menu.game.course == courses[-1] and menu.sim.phase_name() == "countdown",
				"%s: the course chosen is the one that runs" % device)
		if menu.game != null:
			menu.game.silence()
			menu.leave_game()
		for i in 40:
			await process_frame
		await _close(menu)

	# No name is cut, none runs into the value, in the three languages.
	var font := MenuTheme.bold_font()
	var width := func(text: String, size: int) -> float: return font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, size).x
	for code in ["fr", "en", "es"]:
		var catalogue: Translation = MenuText.catalogue(code)
		var end: float = MenuTheme.MARGIN + MenuTheme.BAR_WIDTH + MenuSettingRow.INDENT \
				+ width.call(catalogue.get_message(&"SOLO_COURSE"), MenuSettingRow.NAME_SIZE_SELECTED)
		_check(end < MenuSettingRow.VALUE_LEFT, "%s: the name stops before the value (%d)" % [code, end])
		for key in [&"SOLO_COURSE_1", &"SOLO_COURSE_2", &"SOLO_COURSE_3", &"SOLO_COURSE_TEST"]:
			var wide: float = width.call(catalogue.get_message(key), MenuSettingRow.NAME_SIZE)
			_check(wide > 0.0 and wide <= MenuSettingRow.value_room(), "%s: %s is whole (%d)" % [code, key, wide])
	sections_done += 1


# --- spec 016, criterion 19: the arena of each training, a setting under it ---

const GAMES := {1: ["Sabre", "SabreArena"], 2: ["LastStand", "LastStandArena"]}


## The Solo screen with the pointer able to land on a row; a longer list if `arenas` is given.
func _open_solo(arenas := {}) -> Array:
	var menu := await _open_menu()
	menu.push(&"main_menu")
	var screen: Control = menu.push(&"solo", {"arenas": arenas})
	menu.finish_transitions()
	for i in 2:
		await process_frame
	return [menu, screen]


## Lists, devices, room on the screen and names, today's list then one of seven.
func _solo_arenas() -> void:
	var settings := root.get_node("Reglages")
	settings.use_test_path(REMEMBER_PATH)
	settings.writes_enabled = false
	var size_before := root.size
	root.size = Vector2i(1152, 648)
	var long := {}
	for game: int in GAMES:
		long[game] = Launch.local_arenas(game)
		while long[game].size() < 7:
			long[game].append("arena_%d" % long[game].size())
	for lists: Dictionary in [{}, long]:
		for game: int in GAMES:
			settings.reset_values()
			var offered: PackedStringArray = lists.get(game, Launch.local_arenas(game))
			var opened := await _open_solo(lists)
			var menu: Node = opened[0]
			var screen: Control = opened[1]
			var row: Button = screen.get_node("List/%s" % GAMES[game][1])
			var training: Button = screen.get_node("List/%s" % GAMES[game][0])
			var what := "%s, %d choices" % [GAMES[game][0], offered.size()]
			_check(_focus() == screen.get_node("List/Flow"), "%s: the focus starts on Flow" % what)
			_check(row is MenuSettingRow and row.has_arrows() and row.text == "ARENA_ROW", "%s: a setting row" % what)
			_check(&"change" in screen.help_actions(), "%s: the bar says change" % what)
			_check(offered[0] == Launch.RANDOM_ARENA and offered[1] == Launch.FLAT_ARENA, "%s: at random, flat, then the others" % what)
			_check(row.value_label == screen.tr(&"ARENA_FLAT"), "%s: the flat arena without a choice (%s)" % [what, row.value_label])
			training.grab_focus()
			await _tap_key(KEY_DOWN)
			_check(_focus() == row, "%s: down from the training reaches its arena" % what)

			# One turn to the right then to the left, on each device: every value once, in order.
			for way in [[_tap_key.bind(KEY_RIGHT), 1], [_tap_key.bind(KEY_LEFT), -1],
					[_pad.bind(JOY_BUTTON_DPAD_RIGHT), 1], [_pad.bind(JOY_BUTTON_DPAD_LEFT), -1],
					[_tap_key.bind(KEY_ENTER), 1], [_pad.bind(JOY_BUTTON_A), 1],
					[_click_row.bind(row, MenuSettingRow.VALUE_LEFT + MenuSettingRow.VALUE_ROOM - 4.0), 1],
					[_click_row.bind(row, 120.0), 1], [_click_row.bind(row, MenuSettingRow.VALUE_LEFT + 4.0), -1]]:
				for i in range(1, offered.size() + 1):
					await way[0].call()
					var name := offered[posmod(1 + i * way[1], offered.size())]
					_check(row.value_label == ArenaText.label(name) and _focus() == row,
							"%s: %s, press %d: %s (%s)" % [what, way[0], i, name, row.value_label])
			var other: int = 3 - game
			_check(screen._chosen[other] == Launch.FLAT_ARENA, "%s: the other training keeps its own" % what)
			_check(menu.game == null and not menu.is_entering_game(), "%s: a choice starts nothing" % what)
			_solo_layout(screen, what)
			await _close(menu)

	# Under the mouse, then with its button held: the name keeps the white of the value.
	var pointed := await _open_solo()
	var under: Button = pointed[1].get_node("List/SabreArena")
	await _click(under.get_global_rect().get_center())
	_check(under.has_focus() and under.get_draw_mode() == BaseButton.DRAW_HOVER, "the row is selected, under the mouse")
	for state in ["font_hover_color", "font_pressed_color", "font_hover_pressed_color"]:
		_check(under.get_theme_color(state) == under._color() and under._color() == MenuTheme.SELECTED,
				"selected: %s is the white of the value (%s)" % [state, under.get_theme_color(state)])
	pointed[1].get_node("List/Flow").grab_focus()
	_check(under.get_theme_color("font_hover_color") == MenuTheme.HOVER, "not selected: the usual colour under the mouse")
	await _close(pointed[0])

	# The names, whole and before the value, in the three languages.
	var font := MenuTheme.bold_font()
	var width := func(text: String, size: int) -> float: return font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, size).x
	for code in MenuText.LANGUAGES:
		var catalogue: Translation = MenuText.catalogue(code)
		var end: float = MenuTheme.MARGIN + MenuTheme.BAR_WIDTH + MenuSettingRow.INDENT \
				+ width.call(catalogue.get_message(&"ARENA_ROW"), MenuSettingRow.NAME_SIZE_SELECTED)
		_check(end < MenuSettingRow.VALUE_LEFT, "%s: ARENA_ROW stops before the value (%d)" % [code, end])
		for game: int in GAMES:
			for arena in Launch.local_arenas(game):
				var wide: float = width.call(catalogue.get_message(ArenaText.key(arena)), MenuSettingRow.NAME_SIZE)
				_check(wide > 0.0 and wide <= MenuSettingRow.value_room(), "%s: the name of %s is whole (%d)" % [code, arena, wide])

	# A value of the bridge without a text shows its own name; a change of language writes it again.
	var nameless := await _open_solo({1: PackedStringArray(["random", "flat", "moon"])})
	var moon_row: Button = nameless[1].get_node("List/SabreArena")
	moon_row.stepped.emit(1)
	_check(moon_row.value_label == "moon", "a name without a text shows itself (%s)" % moon_row.value_label)
	moon_row.stepped.emit(1)
	MenuText.set_language("es")
	await process_frame
	_check(moon_row.value_label == MenuText.catalogue("es").get_message(&"ARENA_RANDOM"), "in Spanish (%s)" % moon_row.value_label)
	MenuText.set_language("fr")
	# Refused by the bridge: its text, nothing started; the next choice takes the text away.
	moon_row.stepped.emit(-1)
	nameless[1].get_node("List/Sabre").pressed.emit()
	await process_frame
	var message: Label = nameless[1].get_node("Message")
	_check(message.visible and "moon" in message.text and nameless[0].game == null
			and _focus() == nameless[1].get_node("List/Sabre"), "an unknown arena is refused (%s)" % message.text)
	moon_row.stepped.emit(1)
	_check(not message.visible, "a new choice hides the refusal")
	await _close(nameless[0])
	settings.reset_values()
	root.size = size_before
	sections_done += 1


## `x` from the left edge of the row.
func _click_row(row: Button, x: float) -> void:
	await _click(row.get_global_rect().position + Vector2(x, (row.size.y - MenuSettingRow.SPACE_BELOW) / 2.0))


## Whatever is selected, the list ends above the message, no row moves, none cuts its text.
func _solo_layout(screen: Control, what: String) -> void:
	var tops := {}
	for selected in MenuScreen.focusables(screen):
		selected.grab_focus()
		screen.get_node("List").queue_sort()
		screen.get_node("List").notification(Container.NOTIFICATION_SORT_CHILDREN)
		for entry: Control in screen.get_node("List").get_children():
			_check(tops.get(entry.name, entry.position.y) == entry.position.y, "%s: %s moves when %s is selected" % [what, entry.name, selected.name])
			tops[entry.name] = entry.position.y
			_check(entry.size.y >= entry.get_combined_minimum_size().y, "%s: %s is cut" % [what, entry.name])
		var last: Control = screen.get_node("List/Back")
		var end: float = last.get_global_rect().end.y
		_check(end <= screen.get_node("Message").position.y, "%s: the list ends at %d, over the message" % [what, end])


## The arena chosen is the one that runs; it is still chosen after a rematch, "change game", the
## main menu and the next start of the program. One key per game, never those of the Steam screens.
func _solo_arena_is_kept() -> void:
	var settings := root.get_node("Reglages")
	for game: int in GAMES:
		for wanted in Launch.local_arenas(game):
			DirAccess.remove_absolute(REMEMBER_PATH)
			settings.use_test_path(REMEMBER_PATH)
			var what := "%s on %s" % [GAMES[game][0], wanted]
			var opened := await _open_solo()
			var menu: Node = opened[0]
			var row: Button = opened[1].get_node("List/%s" % GAMES[game][1])
			row.grab_focus()
			# At least one press: the flat arena is chosen again after a whole turn.
			for i in Launch.local_arenas(game).size():
				await _tap_key(KEY_RIGHT)
				if opened[1]._chosen[game] == wanted:
					break
			await _tap_key(KEY_UP)
			_check(_focus() == opened[1].get_node("List/%s" % GAMES[game][0]), "%s: up goes to the training" % what)
			await _enter()
			menu.finish_transitions()
			await process_frame
			_check(menu.game != null and menu.sim.game_id() == game and menu.sim.arena_choice() == wanted, "%s: it runs" % what)
			_check(wanted == Launch.RANDOM_ARENA or menu.sim.arena_name() == wanted, "%s: on this arena" % what)
			_check(game == 1 or menu.sim.player_count() == Launch.last_stand_players(), "%s: the F8 player count" % what)
			menu.rematch()
			menu.finish_transitions()
			await process_frame
			_check(menu.sim.arena_choice() == wanted, "%s: after a rematch (%s)" % [what, menu.sim.arena_choice()])
			menu.change_game()
			await process_frame
			var label := ArenaText.label(wanted)
			var back: Control = menu.stack().top()
			_check(back.screen_id == &"solo" and _focus() == back.get_node("List/%s" % GAMES[game][0])
					and back.get_node("List/%s" % GAMES[game][1]).value_label == label, "%s: after change game" % what)
			await _enter()
			menu.finish_transitions()
			await process_frame
			_check(menu.sim != null and menu.sim.arena_choice() == wanted, "%s: launched again as it is" % what)
			menu.leave_game()
			menu.push(&"main_menu")
			var again: Control = menu.push(&"solo")
			await process_frame
			_check(again.get_node("List/%s" % GAMES[game][1]).value_label == label, "%s: after the main menu" % what)
			await _close(menu)

			# The next start of the game reads the file.
			var text := FileAccess.get_file_as_string(REMEMBER_PATH)
			_check(text.contains('%s="%s"' % [settings.SOLO_ARENA_NAMES[game], wanted])
					and not text.contains("duel_arena") and not text.contains("group_arena"), "%s: its own key" % what)
			settings.reset_values()
			settings.load_file()
			opened = await _open_solo()
			_check(opened[1].get_node("List/%s" % GAMES[game][1]).value_label == label, "%s: after a new start" % what)
			_check(opened[1].get_node("List/%s" % GAMES[3 - game][1]).value_label == ArenaText.label("flat"), "%s: the other game is untouched" % what)
			await _close(opened[0])
	DirAccess.remove_absolute(REMEMBER_PATH)
	settings.use_test_path(REMEMBER_PATH)
	sections_done += 1


## A push of the left stick sends several events: one change of value for each crossing of the
## threshold, whether the events come in one frame or in several.
func _one_step_per_push() -> void:
	var settings := root.get_node("Reglages")
	settings.use_test_path(REMEMBER_PATH)
	settings.writes_enabled = false
	for spread in [false, true]:
		var how := "one event per frame" if spread else "one frame"
		var opened := await _open_solo()
		var row: Button = opened[1].get_node("List/SabreArena")
		var other: Button = opened[1].get_node("List/LastStandArena")
		var steps := []
		row.stepped.connect(func(direction): steps.append(direction))
		other.stepped.connect(func(direction): steps.append(direction * 10))
		row.grab_focus()
		for push in [[[0.6, 0.8, 1.0, 0.7, 0.0], [1]], [[-0.6, -0.8, -1.0, -0.7, 0.0], [-1]],
				[[0.6, 1.0, 0.0, 0.7, 1.0, 0.0], [1, 1]],
				[[-0.8, -1.0, 0.7, 1.0, 0.0], [-1, 1]],
				# Held to the right, the centre never seen: the push to the left counts.
				[[0.8, 1.0, -0.7, -1.0, 0.0], [1, -1]], [[0.3, 0.4, 0.0], []]]:
			steps.clear()
			await _stick(push[0], spread)
			_check(steps == push[1] and _focus() == row, "stick %s, %s: %s" % [push[0], how, steps])
		# The focus leaves with the stick held: the row reached does not change, the next push does.
		steps.clear()
		await _stick([0.8, 1.0], spread)
		other.grab_focus()
		await _stick([0.9, 1.0, 0.8], spread)
		_check(steps == [1] and _focus() == other, "a row reached with the stick held, %s: %s" % [how, steps])
		await _stick([0.0, 0.9, 1.0, 0.0], spread)
		_check(steps == [1, 10], "the next push there, %s: %s" % [how, steps])
		row.grab_focus()
		await _stick([0.8, 0.0], spread)
		_check(steps == [1, 10, 1], "and back on the first row, %s: %s" % [how, steps])
		# A held arrow repeats, the D-pad steps once.
		steps.clear()
		for echo in [false, true, true]:
			var key := InputEventKey.new()
			key.keycode = KEY_RIGHT
			key.physical_keycode = KEY_RIGHT
			key.pressed = true
			key.echo = echo
			Input.parse_input_event(key)
			Input.flush_buffered_events()
		_key_event(KEY_RIGHT, false)
		await _pad(JOY_BUTTON_DPAD_LEFT)
		_check(steps == [1, 1, 1, -1], "a held arrow and the D-pad, %s: %s" % [how, steps])
		await _close(opened[0])
	settings.reset_values()
	sections_done += 1


## The left stick, sideways, through `values`; `spread`: a frame after each.
func _stick(values: Array, spread: bool) -> void:
	for value: float in values:
		var event := InputEventJoypadMotion.new()
		event.axis = JOY_AXIS_LEFT_X
		event.axis_value = value
		Input.parse_input_event(event)
		Input.flush_buffered_events()
		if spread:
			await process_frame
	await process_frame


## Contrast of two colours (WCAG).
func _contrast(a: Color, b: Color) -> float:
	var la := a.srgb_to_linear().get_luminance() + 0.05
	var lb := b.srgb_to_linear().get_luminance() + 0.05
	return maxf(la, lb) / minf(la, lb)


# --- criterion 28: text fields never trap the focus ---

func _key_event(code: Key, down: bool, unicode := 0) -> void:
	var e := InputEventKey.new()
	e.keycode = code
	e.physical_keycode = code
	e.unicode = unicode
	e.pressed = down
	Input.parse_input_event(e)
	Input.flush_buffered_events()


func _tap_key(code: Key) -> void:
	_key_event(code, true)
	_key_event(code, false)
	await process_frame


func _action(name: StringName) -> void:
	for down in [true, false]:
		var e := InputEventAction.new()
		e.action = name
		e.pressed = down
		Input.parse_input_event(e)
		Input.flush_buffered_events()


func _pad(button: JoyButton) -> void:
	var down := InputEventJoypadButton.new()
	down.button_index = button
	down.pressed = true
	Input.parse_input_event(down)
	Input.flush_buffered_events()
	var up := InputEventJoypadButton.new()
	up.button_index = button
	up.pressed = false
	Input.parse_input_event(up)
	Input.flush_buffered_events()
	await process_frame


func _fields_do_not_trap_the_focus() -> void:
	for id in [&"duel_steam", &"room_udp", &"room_steam"]:
		var form := await _open_form(id)
		var menu: Node = form[0]
		var screen: Control = form[1]
		var names: Array[StringName] = []
		for child in screen.get_node("Form").get_children():
			if child is LineEdit:
				names.append(child.name)
		_check(not names.is_empty() and _focus() == _field_named(screen, names[0]), "%s: opens on its first field" % id)
		for field_name in names:
			screen = menu.stack().top()
			var field := _field_named(screen, field_name)
			var at := "%s/%s" % [id, field_name]
			# Down (keyboard) leaves the field; up comes back.
			field.grab_focus()
			await _tap_key(KEY_DOWN)
			_check(_focus() != field and _focus() != null, "%s: Down leaves the field" % at)
			var below := _focus()
			await _tap_key(KEY_UP)
			_check(_focus() == field, "%s: Up from the next control comes back" % at)
			# Up from a field that is not the first leaves it as well.
			if field_name != names[0]:
				await _tap_key(KEY_UP)
				_check(_focus() != field and _focus() != null, "%s: Up leaves the field" % at)
			# The gamepad d-pad.
			field.grab_focus()
			await _pad(JOY_BUTTON_DPAD_DOWN)
			_check(_focus() != field and _focus() != null, "%s: d-pad down leaves the field" % at)
			# Enter validates the field: the focus goes on.
			field.grab_focus()
			await _tap_key(KEY_ENTER)
			_check(_focus() != field and _focus() != null, "%s: Enter moves on" % at)
			# Back: Escape on the keyboard, B on the gamepad, closes the screen.
			field.grab_focus()
			var depth: int = menu.stack().depth()
			await _tap_key(KEY_ESCAPE)
			_check(menu.stack().depth() == depth - 1, "%s: Escape closes the screen from the field" % at)
			menu.push(id)
			await process_frame
			screen = menu.stack().top()
			field = _field_named(screen, field_name)
			# The gamepad side: B, bound to ui_cancel by the menus at runtime (MenuRoot opened above).
			field.grab_focus()
			await _pad(JOY_BUTTON_B)
			_check(menu.stack().depth() == depth - 1, "%s: the B button closes the screen from the field" % at)
			menu.push(id)
			await process_frame
			screen = menu.stack().top()
			# Typing still works and the clipboard is a source (Ctrl+V is Godot's own; the gamepad
			# A button pastes).
			field = _field_named(screen, field_name)
			field.grab_focus()
			field.text = ""
			_key_event(KEY_X, true, 120)
			_key_event(KEY_X, false, 120)
			await process_frame
			_check(field.text == "x", "%s: typing works" % at)
			if DisplayServer.has_feature(DisplayServer.FEATURE_CLIPBOARD):
				DisplayServer.clipboard_set("pasted")
				await _pad(JOY_BUTTON_A)
				_check(field.text == "pasted", "%s: gamepad A pastes the clipboard (%s)" % [at, field.text])
			else:
				# Pressing A with no clipboard must not fail (no clipboard: an empty text is pasted).
				await _pad(JOY_BUTTON_A)
				_check(field.text == "", "%s: gamepad A with no clipboard pastes an empty text, no error" % at)
		await _close(menu)
	sections_done += 1


func _field_named(screen: Control, name: StringName) -> LineEdit:
	return screen.get_node("Form/%s" % name)

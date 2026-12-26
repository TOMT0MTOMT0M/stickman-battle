extends SceneTree
## Result screen of an online match (spec 008, criterion 31 bis), state by state, on a fake bridge:
## the longest texts in the three languages, several departures, a rematch that does not open, a cut
## and the vote with a gamepad. No display, no network.
## Run: godot --headless --path godot --script res://tests/menu_rematch_screen_test.gd

const MenuRootScene := preload("res://menus/menu_root.tscn")
const MenuText := preload("res://menus/menu_text.gd")

## The functions of SimDisplay the menus call on an online game.
const FAKE_SIM := """extends RefCounted
var status := "running"
var state := "vote"
var failure := ""
var slots := PackedInt32Array()
var accepted := PackedInt32Array()
var calls := []
func online_status(): return status
func failure_message(): return failure
func rematch_state(): return state
func rematch_slots(): return slots
func rematch_accepted(): return accepted
func accept_rematch():
	calls.append("accept")
	state = "waiting"
	return true
func leave_rematch():
	calls.append("leave")
	state = "leaving"
	return true
func write_report_on_exit(): return {"message": ""}
"""
const FAKE_GAME := "extends Node\nvar keys_enabled := true\n"

## The fixed part of the lines that say who accepted, who is awaited and who left.
const ACCEPTED := {"fr": "Revanche acceptée par ", "en": "Rematch accepted by ", "es": "Revancha aceptada por "}
const WAITING := {"fr": "En attente de ", "en": "Waiting for ", "es": "Esperando a "}
const LEFT := {"fr": " sont partis", "en": " left", "es": " se han ido"}

var failures := 0
var sections_done := 0


func _init() -> void:
	await process_frame
	root.size = Vector2i(1920, 1080)
	await _longest_texts()
	await _several_departures()
	await _rematch_that_does_not_open()
	await _cut()
	await _session_error()
	await _panic()
	await _gamepad()
	_check(sections_done == 7, "every part of the test ran to its end (%d of 7)" % sections_done)
	if failures == 0:
		print("menu rematch screen ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


# --- helpers ---

func _frames(count: int) -> void:
	for i in count:
		await process_frame
		OS.delay_msec(5)


func _script(source: String) -> Object:
	var script := GDScript.new()
	script.source_code = source
	script.reload()
	return script.new()


func _pad(button: JoyButton) -> void:
	for down in [true, false]:
		var e := InputEventJoypadButton.new()
		e.button_index = button
		e.pressed = down
		Input.parse_input_event(e)
		Input.flush_buffered_events()


## A menu on the result screen of a fake online match, guard elapsed.
func _open() -> Node:
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	MenuText.set_language("fr")
	var game: Node = _script(FAKE_GAME)
	menu.get_node("GameHost").add_child(game)
	menu.stack().reset()
	menu.game = game
	menu.sim = _script(FAKE_SIM)
	menu.result_delay = 0.0
	menu.left_delay = 1000.0
	await _frames(3)
	_check(menu.stack().ids() == [&"result"], "the result screen is open: %s" % [menu.stack().ids()])
	menu.stack().top().guard = 0.0
	return menu


func _close(menu: Node) -> void:
	MenuText.set_language("fr")
	root.remove_child(menu)
	menu.free()
	await _frames(5)


func _node(menu: Node, child: String) -> Control:
	return menu.stack().top().get_node("Card/Row/" + child)


func _slots(from: int, to: int) -> PackedInt32Array:
	return PackedInt32Array(range(from, to))


func _names(from: int, to: int) -> String:
	return ", ".join(range(from, to).map(func(slot: int) -> String: return "J%d" % (slot + 1)))


## The card stays under the floor of the Sabre and in the window, each text whole inside it.
func _check_card(menu: Node, what: String) -> void:
	var card: Rect2 = menu.stack().top().get_node("Card").get_global_rect()
	_check(card.position.y > 946.0 and card.end.y <= 1080.0 and card.position.x >= 0.0
			and card.end.x <= 1920.0, "%s: the card holds (%s)" % [what, card])
	for child in ["Status", "Rematch", "MainMenu"]:
		var control := _node(menu, child)
		var needed := control.get_combined_minimum_size()
		_check(not control.visible or (card.encloses(control.get_global_rect())
				and control.size.x >= needed.x and control.size.y >= needed.y),
				"%s: %s is whole in the card (%s of %s)" % [what, child, control.size, needed])


# --- 8 players: every split of the 7 others between accepted and awaited ---

func _longest_texts() -> void:
	var menu := await _open()
	var sim: Object = menu.sim
	for language in MenuText.LANGUAGES:
		MenuText.set_language(language)
		sim.state = "vote"
		sim.slots = _slots(1, 1)
		sim.accepted = _slots(1, 8)
		await _frames(2)
		_check(_node(menu, "Status").text == ACCEPTED[language] + _names(1, 8),
				"%s: 7 players accepted: '%s'" % [language, _node(menu, "Status").text])
		_check_card(menu, "%s, 7 accepted" % language)
		sim.state = "waiting"
		for split in range(1, 8):
			sim.accepted = _slots(1, split)
			sim.slots = _slots(split, 8)
			await _frames(2)
			var expected: String = WAITING[language] + _names(split, 8)
			if split > 1:
				expected += "\n" + ACCEPTED[language] + _names(1, split)
			_check(_node(menu, "Status").text == expected,
					"%s, %d accepted: '%s'" % [language, split - 1, _node(menu, "Status").text])
			_check_card(menu, "%s, %d accepted" % [language, split - 1])
	await _close(menu)
	sections_done += 1


# --- several players left ---

func _several_departures() -> void:
	var menu := await _open()
	menu.sim.state = "left"
	menu.sim.slots = _slots(1, 8)
	for language in MenuText.LANGUAGES:
		MenuText.set_language(language)
		await _frames(2)
		_check(_node(menu, "Status").text == _names(1, 8) + LEFT[language],
				"%s: 7 players left: '%s'" % [language, _node(menu, "Status").text])
		_check_card(menu, "%s, 7 left" % language)
	MenuText.set_language("fr")
	await _frames(2)
	_check(not _node(menu, "Rematch").visible and _node(menu, "MainMenu").text == "CONTINUER"
			and root.gui_get_focus_owner() == _node(menu, "MainMenu"), "one button left, with the focus")
	# A press meant for the old buttons does not count, the next one leads to the online screen.
	menu.stack().top().guard = 1000.0
	_pad(JOY_BUTTON_A)
	await _frames(2)
	_check(menu.game != null, "a press during the guard changes nothing")
	menu.stack().top().guard = 0.0
	_pad(JOY_BUTTON_A)
	await _frames(2)
	_check(menu.game == null and menu.stack().ids() == [&"title", &"main_menu", &"launch"],
			"continue leads to the online screen: %s" % [menu.stack().ids()])
	await _close(menu)
	sections_done += 1


# --- the rematch does not open ---

func _rematch_that_does_not_open() -> void:
	var menu := await _open()
	menu.sim.state = "starting"
	await _frames(2)
	_check(_node(menu, "Status").text == "Nouveau match…", "starting: '%s'" % _node(menu, "Status").text)
	menu.sim.status = "offline"
	menu.sim.state = "left"
	await _frames(1)
	await process_frame
	_check(menu.stack().top().guard > 0.0, "the guard runs again when the choice goes away")
	_check(_node(menu, "Status").text == "La revanche n'a pas pu s'ouvrir",
			"nobody left, the rematch failed: '%s'" % _node(menu, "Status").text)
	_check_card(menu, "failed")
	menu.left_delay = 0.0
	await _frames(3)
	_check(menu.game == null and menu.stack().ids() == [&"title", &"main_menu", &"launch"],
			"the online screen comes back by itself: %s" % [menu.stack().ids()])
	await _close(menu)
	sections_done += 1


# --- a cut during the vote: a wait, then a departure, never the end prompt of a running match ---

func _cut() -> void:
	var menu := await _open()
	menu.sim.slots = _slots(1, 2)
	menu.sim.status = "interrupted"
	await _frames(3)
	_check(menu.stack().ids() == [&"result"] and _node(menu, "Rematch").visible, "a silence changes nothing yet")
	menu.sim.status = "disconnected"
	await _frames(3)
	_check(menu.stack().ids() == [&"result"], "no end prompt over the result: %s" % [menu.stack().ids()])
	menu.sim.state = "left"
	await _frames(2)
	_check(_node(menu, "Status").text == "J2 est parti", "the cut player is named: '%s'" % _node(menu, "Status").text)
	menu.left_delay = 0.0
	await _frames(3)
	_check(menu.game == null and menu.stack().ids() == [&"title", &"main_menu", &"launch"],
			"then the online screen: %s" % [menu.stack().ids()])
	await _close(menu)
	sections_done += 1


# --- a session error during the vote: the error prompt, as during the match ---

func _session_error() -> void:
	var menu := await _open()
	menu.sim.state = ""
	menu.sim.status = "desynchronized"
	await _frames(3)
	_check(menu.stack().ids() == [&"game_over"], "an error gives the error prompt: %s" % [menu.stack().ids()])
	await _close(menu)
	sections_done += 1


# --- a panic while the rematch opens: the error replaces the result ---

func _panic() -> void:
	var menu := await _open()
	menu.sim.state = "starting"
	await _frames(2)
	menu.sim.failure = "boom"
	menu.sim.state = ""
	menu.sim.status = "failed"
	await _frames(3)
	_check(menu.stack().ids() == [&"game_over"], "the error replaces the result: %s" % [menu.stack().ids()])
	_check(menu.sim.calls.is_empty() and not menu.is_entering_game(), "no rematch after a panic")
	await _close(menu)
	sections_done += 1


# --- the vote with a gamepad ---

func _gamepad() -> void:
	var menu := await _open()
	var sim: Object = menu.sim
	sim.slots = _slots(1, 2)
	_check(root.gui_get_focus_owner() == _node(menu, "Rematch"), "the focus is on Rematch")
	_pad(JOY_BUTTON_A)
	await _frames(2)
	_check(sim.calls == ["accept"] and _node(menu, "Status").text == "En attente de J2",
			"A accepts the rematch: %s, '%s'" % [sim.calls, _node(menu, "Status").text])
	_pad(JOY_BUTTON_DPAD_RIGHT)
	_check(root.gui_get_focus_owner() == _node(menu, "MainMenu"), "right selects back to menu")
	_pad(JOY_BUTTON_DPAD_RIGHT)
	_check(root.gui_get_focus_owner() == _node(menu, "Rematch"), "right again wraps")
	_pad(JOY_BUTTON_DPAD_LEFT)
	_pad(JOY_BUTTON_A)
	await _frames(2)
	_check(sim.calls == ["accept", "leave"] and _node(menu, "Status").text == "Retour au menu…",
			"A on back to menu tells the others first: %s" % [sim.calls])
	sim.state = "bye"
	await _frames(2)
	_check(menu.game == null and menu.stack().ids() == [&"title", &"main_menu"],
			"then the main menu: %s" % [menu.stack().ids()])
	await _close(menu)
	# B, without a vote.
	menu = await _open()
	sim = menu.sim
	_pad(JOY_BUTTON_B)
	_check(sim.calls == ["leave"], "B leaves: %s" % [sim.calls])
	await _close(menu)
	sections_done += 1

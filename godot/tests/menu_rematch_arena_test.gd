extends SceneTree
## Online end of match with the arenas (spec 008, criterion 31 bis; spec 016). No display. Real time
## (GGRS), every wait is bounded.
## 1. Sabre: the winner leaves, by the menu or by a cut. The loser never reads "Victoire par forfait".
## 2. Last Stand at 8 on Le Toit suspendu, behind the real menus: the message at the bottom (F5) is
##    neither on the ranking nor on the card of the result screen; the arena kept by the settings
##    changes during the match, and the rematch stays on the same arena on the 8 machines.
## Run: godot --headless --path godot --script res://tests/menu_rematch_arena_test.gd

const MenuRootScene := preload("res://menus/menu_root.tscn")
const LastStandHud := preload("res://last_stand_hud.gd")
const ArenaNumber := preload("res://arena_number.gd")
const NoticeTest := preload("res://tests/notice_test.gd")
const SETTINGS_PATH := "user://menu_rematch_arena_test.cfg"
const REPORT_DIR := "user://menu_rematch_arena_test"
const STEP := 1.0 / 60.0
const SIZES := [Vector2i(1920, 1080), Vector2i(1920, 1200), Vector2i(1280, 800), Vector2i(2560, 1080)]

var failures := 0
var sections_done := 0


func _init() -> void:
	await process_frame
	root.size = Vector2i(1920, 1080)
	await _the_loser_reads_no_forfeit(false)
	await _the_loser_reads_no_forfeit(true)
	await _the_roof_behind_the_menus()
	_check(sections_done == 3, "every part of the test ran to its end (%d of 3)" % sections_done)
	if failures == 0:
		print("menu rematch arena ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


# --- helpers ---

func _addresses(count: int) -> PackedStringArray:
	var sockets: Array[PacketPeerUDP] = []
	var out := PackedStringArray()
	for i in count:
		var socket := PacketPeerUDP.new()
		socket.bind(0, "127.0.0.1")
		sockets.append(socket)
		out.append("127.0.0.1:%d" % socket.get_local_port())
	for socket in sockets:
		socket.close()
	return out


## `count` linked hosts. A probed port can be taken again before the launch: a few tries.
func _launch(count: int, launch: Callable) -> Array[SimDisplay]:
	for attempt in 5:
		var addrs := _addresses(count)
		var hosts: Array[SimDisplay] = []
		for slot in count:
			var sim := SimDisplay.new()
			# Without a folder, its counters would land in the project.
			sim.configure_report(ProjectSettings.globalize_path(REPORT_DIR), "")
			if not launch.call(sim, slot, addrs)["ok"]:
				break
			hosts.append(sim)
		if hosts.size() == count:
			return hosts
	_check(false, "the %d hosts launch" % count)
	return []


## Runs `hosts` at the pace of the game until `done`, at most `seconds`; `each` before every frame.
func _until(hosts: Array[SimDisplay], seconds: float, what: String, done: Callable,
		each := Callable()) -> bool:
	var start := Time.get_ticks_msec()
	var last := start
	while Time.get_ticks_msec() - start < seconds * 1000.0:
		if done.call():
			return true
		if each.is_valid():
			each.call()
		await process_frame
		OS.delay_msec(8)
		var now := Time.get_ticks_msec()
		for sim in hosts:
			sim.update((now - last) / 1000.0, null)
		last = now
	_check(false, "%s within %d s (%s)" % [what, seconds, hosts.map(func(s): return s.rematch_state())])
	return false


# --- 1. the loser of a Sabre ---

func _the_loser_reads_no_forfeit(cut: bool) -> void:
	var what := "the winner is cut" if cut else "the winner leaves"
	var hosts := _launch(2, func(sim: SimDisplay, slot: int, addrs: PackedStringArray):
		return sim.start_duel_udp(str(slot), addrs[slot], addrs[1 - slot]))
	if hosts.is_empty():
		return
	hosts[1].test_set_input(0, 0, 0, 0)
	for frame in 40000:
		if hosts.all(func(sim): return sim.rematch_state() == "vote"):
			break
		var gap := hosts[0].player_feet_px(1).x - hosts[0].player_feet_px(0).x
		var near := absf(gap) <= 60.0
		hosts[0].test_set_input(0 if near else int(signf(gap)), 0, 0, 0)
		hosts[0].test_set_action(2 if near and frame % 30 == 0 else 0)
		for sim in hosts:
			sim.update(STEP, null)
		OS.delay_msec(1)
	var loser := hosts[1]
	_check(loser.rematch_state() == "vote" and "JOUEUR 1 GAGNE" in str(loser.sabre_hud()["banner"]),
			"%s: J2 lost: %s" % [what, loser.sabre_hud()["banner"]])
	var read := {}
	var note := func(): read[loser.online_hud()["banner"]] = true
	if not cut:
		_check(hosts[0].leave_rematch(), "J1 leaves")
		await _until(hosts, 5.0, "J1 can go", func(): return hosts[0].rematch_state() == "bye", note)
	hosts.remove_at(0)
	await _until(hosts, 15.0, "J2 reads the departure", func(): return loser.rematch_state() == "left", note)
	# The interruption of the session comes a second after the last message.
	var after := Time.get_ticks_msec() + 2500
	await _until(hosts, 5.0, "a moment", func(): return Time.get_ticks_msec() > after, note)
	for text: String in read:
		_check(not "orfait" in text and not "pause" in text, "%s: the loser reads '%s'" % [what, text])
	if cut:
		_check(read.has("J1 ne répond plus. Le match est fini, le résultat reste."), "%s: %s" % [what, read.keys()])
	_check(loser.rematch_slots() == PackedInt32Array([0]), "%s: J2 knows who" % what)
	sections_done += 1


# --- 2. the hanging roof ---

func _the_roof_behind_the_menus() -> void:
	var settings := root.get_node("Reglages")
	settings.use_test_path(SETTINGS_PATH)
	settings.remember_group_arena("hanging_roof")
	var roof: int = ArenaNumber.GROUP["hanging_roof"]
	var hosts := _launch(8, func(sim: SimDisplay, slot: int, addrs: PackedStringArray):
		return sim.test_start_room_udp_arena(str(slot), addrs[slot], ",".join(addrs), roof))
	if hosts.is_empty():
		return
	for slot in 8:
		# J1 stays; the others walk off, towards the nearest edge.
		hosts[slot].test_set_input(0 if slot == 0 else (-1 if slot < 4 else 1), 0, 0, 0)
	var sim := hosts[0]
	var others := hosts.slice(1)
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	menu.result_delay = 0.3
	menu.start_game(sim, {"ok": true, "message": ""})
	menu.game.silence()
	await _until(others, 20.0, "the match runs", func(): return sim.online_confirmed_steps() > 60)
	# As if the player had changed the arena of his online screen since the launch.
	settings.remember_group_arena("flat")
	if not await _until(others, 70.0, "the result screen", func(): return menu.stack().ids() == [&"result"]):
		return
	var first_seed := sim.online_seed()
	var hud := sim.last_stand_hud()
	_check(hud["ranking"].size() == 8 and sim.arena_number() == roof, "the end at 8 on the roof")
	for size: Vector2i in SIZES:
		root.size = size
		await _until(others, 5.0, "the size", func(): return true)
		for i in 3:
			await process_frame
		for text in ["0", NoticeTest.F5_MESSAGE]:
			menu.game._show_notice(text)
			await process_frame
			await process_frame
			_check_notice(menu, sim, hud, "%s, %d lines" % [size, menu.game._notice_label.get_line_count()])
	root.size = Vector2i(1920, 1080)
	for host in hosts:
		_check(host.accept_rematch(), "everybody accepts")
	var plays := func(host: SimDisplay) -> bool:
		return host.rematch_state() == "" and host.online_seed() != first_seed \
				and host.online_confirmed_steps() > 60
	await _until(others, 30.0, "the rematch runs", func(): return hosts.all(plays))
	for slot in 8:
		_check(hosts[slot].arena_number() == roof, "J%d: the same arena" % (slot + 1))
		_check(hosts[slot].online_seed() == sim.online_seed(), "J%d: the same seed" % (slot + 1))
	_check(settings.group_arena() == "flat", "the choice of the menu is kept for the next launch")
	menu.leave_game()
	root.remove_child(menu)
	menu.free()
	hosts.clear()
	DirAccess.remove_absolute(ProjectSettings.globalize_path(SETTINGS_PATH))
	for i in 30:
		await process_frame
		OS.delay_msec(10)
	sections_done += 1


func _check_notice(menu: Node, sim: SimDisplay, hud: Dictionary, what: String) -> void:
	var place: Rect2 = menu.game._notice_label.get_global_rect()
	var view := root.get_visible_rect()
	_check(view.encloses(place), "%s: in the window (%s)" % [what, place])
	var card: Rect2 = menu.stack().top().get_node("Card").get_global_rect()
	_check(not place.intersects(card), "%s: not on the card (%s, %s)" % [what, place, card])
	for line in LastStandHud.ranking_lines(ThemeDB.fallback_font, hud, view.size.x / 2.0,
			LastStandHud.ranking_top(sim, view.size)):
		var written: Rect2 = line["rect"].grow_individual(-110.0, 0.0, 0.0, 0.0)
		_check(not place.intersects(written), "%s: not on the line %s (%s, %s)" % [what, line["text"], place, written])
		_check(not line["rect"].intersects(card), "%s: the line %s above the card" % [what, line["text"]])

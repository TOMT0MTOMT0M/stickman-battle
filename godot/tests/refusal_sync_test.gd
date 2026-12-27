extends SceneTree
## Spec 003, critère 59, « À la synchronisation ». Sur 127.0.0.1 :
## 1. un duel sans réponse reste sur « Synchronisation » ; une panique pendant celle-ci ouvre
##    l'écran de refus, avec le seul texte du pont ;
## 2. partie lancée par le menu, deux hôtes à deux jeux différents : même écran, et l'invite de
##    retour au menu (spec 008, critère 31) reste utilisable par-dessus ;
## 3. une erreur en cours de partie garde l'écran d'erreur d'avant ;
## 4. la même, partie lancée par le menu : le message passe dans la carte, au milieu de l'écran.
## Écrit exprès trois paniques et deux refus (voir scripts/ci/godot-smoke.sh).

const MenuRootScene := preload("res://menus/menu_root.tscn")
const STEP := 1.0 / 60.0
const MAX_FRAMES := 5000
const CRASH_PREFIX := "La simulation s'est arrêtée sur une erreur."

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("refusal sync test failed: ", what)
		_failed = true


## Deux adresses libres de 127.0.0.1.
func _addresses() -> PackedStringArray:
	var first := PacketPeerUDP.new()
	var second := PacketPeerUDP.new()
	first.bind(0, "127.0.0.1")
	second.bind(0, "127.0.0.1")
	var out := PackedStringArray(["127.0.0.1:%d" % first.get_local_port(),
			"127.0.0.1:%d" % second.get_local_port()])
	first.close()
	second.close()
	return out


func _duel_main(addrs: PackedStringArray) -> Node:
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	main.set_process(false)
	_check(main._start_duel_from_arguments(PackedStringArray(["--duel=udp", "--slot=0",
			"--local=" + addrs[0], "--peer=" + addrs[1]])), "the duel starts")
	return main


func _run() -> void:
	await process_frame
	await _sync_panic()
	await _refusal_by_menu()
	await _error_in_game()
	await _error_in_game_by_menu()
	for i in 30:
		await process_frame
		OS.delay_msec(10)
	if _failed:
		quit(1)
	else:
		print("refusal sync ok")
		quit(0)


func _sync_panic() -> void:
	var main := await _duel_main(_addresses())
	var sim: SimDisplay = main._sim
	for i in 120:
		main._process(STEP)
		await process_frame
		OS.delay_msec(2)
	_check(sim.online_status() == "synchronizing" and not main._refused and main._hud.visible
			and "Synchronisation" in sim.online_hud()["banner"], "an unanswered duel keeps waiting")
	var music := root.get_node(^"Musique")
	_check(music.current == &"combat", "combat music while synchronizing: %s" % music.current)
	sim.debug_provoke_panic()
	main._process(STEP)
	await process_frame
	_check(sim.online_refused() and main._refused and not main._crashed, "a panic while synchronizing is a refusal")
	_check(main._error_label.visible and main._error_label.text == sim.failure_message()
			and not main._hud.visible, "only the bridge's text: %s" % main._error_label.text)
	_check(main._error_label.text.begins_with("Duel refusé : "), "a duel says so: %s" % main._error_label.text)
	_check("Ferme-le, puis relance-le." in main._error_label.text
			and not ("panic" in main._error_label.text), "a sentence for the player, not the panic: %s"
			% main._error_label.text)
	_check(music.current == &"menu", "without the menu, the menu track after a refusal: %s" % music.current)
	main.queue_free()
	await process_frame


func _refusal_by_menu() -> void:
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	var addrs := _addresses()
	var peers := ",".join(addrs)
	var sim := SimDisplay.new()
	var other := SimDisplay.new()
	var result: Dictionary = sim.start_room_udp("0", addrs[0], peers)
	_check(result["ok"] and other.start_room_udp("1", addrs[1], peers, "sandbox")["ok"], "both hosts launch")
	menu.start_game(sim, result)
	var main: Node = menu.game
	var music := root.get_node(^"Musique")
	_check(music.current == &"combat", "combat music at the launch: %s" % music.current)
	# Le relevé s'écrit à l'arrêt : dans un dossier à ce test.
	var dir := ProjectSettings.globalize_path("user://refusal_sync_%d" % OS.get_process_id())
	sim.configure_report(dir, "")
	other.configure_report(dir, "")
	for frame in MAX_FRAMES:
		if other.online_status() != "failed":
			other.update(STEP, null)
		await process_frame
		if main._refused and other.online_status() == "failed":
			break
		OS.delay_msec(1)
	await process_frame
	_check(main._refused and not main._hud.visible, "the arena closes")
	_check(main._error_label.visible and main._error_label.text == sim.failure_message()
			and not main._error_label.text.begins_with(CRASH_PREFIX),
			"the bridge's text as is: %s" % main._error_label.text)
	_check(main._error_label.text.begins_with("Partie en ligne refusée : ")
			and not ("--" in main._error_label.text),
			"a group of two is not a duel, and no argument: %s" % main._error_label.text)
	_check(music.current == &"menu", "by the menu, the menu track after a refusal: %s" % music.current)
	_check(menu.stack().ids() == [&"game_over"], "the way back to the menu is offered: %s" % [menu.stack().ids()])
	if menu.stack().ids() == [&"game_over"]:
		var screen: Control = menu.stack().top()
		var back: Button = screen.get_node("Card/Box/Back")
		var message: Label = screen.get_node("Card/Box/Message")
		for i in 3:
			await process_frame
		_check(message.visible and message.text == sim.failure_message()
				and not main.get_node("ErrorLayer").visible, "the message is in the card, once")
		var card: Control = screen.get_node("Card")
		var off := card.get_global_rect().get_center() - root.get_visible_rect().get_center()
		_check(off.length() < 4.0, "the card is in the middle (off by %s)" % off)
		# A long message wraps, and the card stays in the window.
		var short := message.text
		var window := root.size
		message.text = "C:/dossier/" + "a".repeat(200) + " " + "message très long ".repeat(30)
		for size in [Vector2i(1920, 1080), Vector2i(1920, 1200)]:
			root.size = size
			for i in 3:
				await process_frame
			var view := root.get_visible_rect()
			_check(view.encloses(card.get_global_rect()) and message.get_line_count() > 1
					and message.get_visible_line_count() == message.get_line_count(),
					"%s: a long message stays in view %s" % [size, card.get_global_rect()])
		message.text = short
		root.size = window
		for i in 3:
			await process_frame
		_check(root.gui_get_focus_owner() == back, "the button has the focus")
		back.pressed.emit()
		await process_frame
		_check(menu.game == null and menu.stack().ids() == [&"title"], "back at the title screen")
		await _local_game_after_refusal(menu)
	root.remove_child(menu)
	menu.free()
	for name in (DirAccess.get_files_at(dir) if DirAccess.dir_exists_absolute(dir) else PackedStringArray()):
		DirAccess.remove_absolute(dir + "/" + name)
	DirAccess.remove_absolute(dir)


## After a refusal, a new local game through the menu runs, with its HUD.
func _local_game_after_refusal(menu: Node) -> void:
	menu.push(&"launch")
	await process_frame
	menu.stack().top().get_node("List/Sandbox").pressed.emit()
	menu.finish_transitions()
	for i in 10:
		await process_frame
		OS.delay_msec(20)
	_check(menu.game != null and menu.stack().is_empty(), "a local game starts after a refusal")
	if menu.game == null:
		return
	_check(menu.sim.step_count() > 0, "it steps (%d)" % menu.sim.step_count())
	_check(menu.game._hud.visible and not menu.game._refused and not menu.game._error_label.visible,
			"with its HUD and no refusal screen")


func _error_in_game() -> void:
	var addrs := _addresses()
	var main := await _duel_main(addrs)
	var sim: SimDisplay = main._sim
	var other := SimDisplay.new()
	_check(other.start_duel_udp("1", addrs[1], addrs[0])["ok"], "the peer starts")
	for frame in MAX_FRAMES:
		main._process(STEP)
		other.update(STEP, null)
		await process_frame
		if sim.step_count() > 10:
			break
		OS.delay_msec(2)
	_check(sim.online_status() == "running" and sim.step_count() > 10, "the duel is running")
	sim.debug_provoke_panic()
	main._process(STEP)
	await process_frame
	_check(not sim.online_refused() and main._crashed and not main._refused, "not a refusal")
	_check(main._error_label.text.begins_with(CRASH_PREFIX) and main._hud.visible,
			"the error screen of before: %s" % main._error_label.text)
	main.queue_free()
	await process_frame


## A running duel launched by the menu, then a real error: the card of `game_over` holds the message,
## in the middle of the window, and leads back to the title.
func _error_in_game_by_menu() -> void:
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	var addrs := _addresses()
	var sim := SimDisplay.new()
	var other := SimDisplay.new()
	var result: Dictionary = sim.start_duel_udp("0", addrs[0], addrs[1])
	_check(result["ok"] and other.start_duel_udp("1", addrs[1], addrs[0])["ok"], "both hosts of the duel launch")
	menu.start_game(sim, result)
	var main: Node = menu.game
	for frame in MAX_FRAMES:
		other.update(STEP, null)
		await process_frame
		if sim.step_count() > 10:
			break
		OS.delay_msec(2)
	_check(sim.online_status() == "running" and sim.step_count() > 10 and menu.stack().is_empty(),
			"the duel of the menu is running")
	sim.debug_provoke_panic()
	for i in 10:
		await process_frame
	_check(main._crashed and not main._refused and not sim.online_refused(), "by the menu, not a refusal")
	_check(menu.stack().ids() == [&"game_over"], "the error opens the card: %s" % [menu.stack().ids()])
	if menu.stack().ids() == [&"game_over"]:
		var screen: Control = menu.stack().top()
		var card: Control = screen.get_node("Card")
		var message: Label = screen.get_node("Card/Box/Message")
		_check(screen.error and message.visible and message.text.begins_with(CRASH_PREFIX)
				and message.text.contains(sim.failure_message()), "the card says what happened: %s" % message.text)
		_check(not main.get_node("ErrorLayer").visible, "the message is there once")
		var view := root.get_visible_rect()
		var off := card.get_global_rect().get_center() - view.get_center()
		_check(off.length() < 4.0 and view.encloses(card.get_global_rect()),
				"the card of the error is in the middle (off by %s)" % off)
		_check(root.gui_get_focus_owner() == screen.get_node("Card/Box/Back"), "its button has the focus")
		screen.get_node("Card/Box/Back").pressed.emit()
		await process_frame
		_check(menu.game == null and menu.stack().ids() == [&"title"], "back at the title after the error")
	root.remove_child(menu)
	menu.free()

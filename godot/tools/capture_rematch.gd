extends Node
## Outil de développement (spec 008, critère 31 bis) : joue de vraies parties en ligne (hôtes en UDP
## dans ce processus, 127.0.0.1) et écrit une image de chaque état de la fin en ligne, vue par J2,
## qui perd : le vote attendu, un joueur qui a voté, l'attente des autres, tous d'accord, le gagnant
## parti (après la revanche jouée jusqu'au bout), un autre joueur parti, et la panne d'ouverture.
## Seule la panne est forcée, par un faux pont donné à l'écran de résultat ; tout le reste vient du
## vrai pont. Ne fait partie ni du jeu ni de la CI. Avec une fenêtre, par
## scripts/dev/capture-fenetre.sh :
##   res://tools/capture_rematch.tscn -- --out=<dossier> --game=last-stand|sabre
##       --players=<2 à 8> --arena=<numéro de ArenaNumber.GROUP> [--f5]
## Sans fenêtre (`--headless`), joue le même parcours sans image, pour l'essayer.
## `--f5` : le message de F5 (le vrai, écrit par le pont) reste affiché sous chaque état.

const MenuRootScene := preload("res://menus/menu_root.tscn")
const STEP := 1.0 / 60.0
const MAX_FRAMES := 8000
## J2 : il perd toujours, J1 gagne.
const VIEWER := 1

## Le pont vu par l'écran de résultat quand la revanche ne s'ouvre pas, sans que personne parte.
const FAILED_SIM := """extends RefCounted
func online_status(): return "offline"
func failure_message(): return ""
func rematch_state(): return "left"
func rematch_slots(): return PackedInt32Array()
func rematch_accepted(): return PackedInt32Array()
"""

var _hosts: Array[SimDisplay] = []
var _menu: Node
var _sabre := false
var _players := 2
var _arena := 0
var _f5 := false
var _out := ""
var _failed := false


func _arg(name: String, default: String) -> String:
	for a in OS.get_cmdline_user_args():
		if a.begins_with("--%s=" % name):
			return a.substr(name.length() + 3)
	return default


func _ready() -> void:
	_sabre = _arg("game", "last-stand") == "sabre"
	_players = 2 if _sabre else clampi(int(_arg("players", "8")), 2, 8)
	_arena = int(_arg("arena", "0"))
	_f5 = "--f5" in OS.get_cmdline_user_args()
	_out = _arg("out", "")
	DirAccess.make_dir_recursive_absolute(_out)
	_run.call_deferred()


func _run() -> void:
	await _captures()
	get_tree().quit(1 if _failed else 0)


func _captures() -> void:
	if not (await _open_match() and await _play_to_the_result()):
		return
	await _shot("1-vote")
	_hosts[0].accept_rematch()
	if not await _until("J1 voted", func(): return _sim().rematch_accepted().size() == 1):
		return
	await _shot("2-un-vote")
	_menu.accept_rematch()
	# À 2, l'accord est déjà là : l'attente n'existe que pour celui qui vote le premier.
	if _players > 2:
		if not await _until("J2 waits", func(): return _sim().rematch_state() == "waiting"):
			return
		await _shot("3-attente")
	for i in range(2, _players):
		_hosts[i].accept_rematch()
	if not await _until("everybody agreed", func(): return _sim().rematch_state() == "starting"):
		return
	await _shot("4-tous-d-accord")
	if not await _until("the rematch runs", func(): return _sim().rematch_state() == ""):
		return
	if not await _play_to_the_result():
		return
	_hosts[0].leave_rematch()
	if not await _until("the winner left", func(): return _sim().rematch_state() == "left"):
		return
	await _shot("5-gagnant-parti")
	if _players > 2:
		_close_match()
		if not (await _open_match() and await _play_to_the_result()):
			return
		_hosts[2].leave_rematch()
		if not await _until("J3 left", func(): return _sim().rematch_state() == "left"):
			return
		await _shot("6-un-autre-parti")
	var script := GDScript.new()
	script.source_code = FAILED_SIM
	script.reload()
	var real: Object = _menu.sim
	_menu.sim = script.new()
	await get_tree().process_frame
	await _shot("7-panne-forcee")
	_menu.sim = real


func _sim() -> SimDisplay:
	return _hosts[VIEWER]


## Lance les hôtes et la vraie scène de jeu, vue par J2.
func _open_match() -> bool:
	var launched := false
	# Un port sondé peut être repris entre-temps.
	for attempt in 5:
		launched = launched or _launch()
	if not launched:
		return _fail("the hosts did not launch")
	_menu = MenuRootScene.instantiate()
	add_child(_menu)
	_menu.left_delay = INF
	_menu.start_game(_sim(), {"ok": true, "message": ""})
	_menu.game.set_process(false)
	_menu.game.silence()
	_menu.game.hide_dev_measure()
	return true


func _close_match() -> void:
	_menu.leave_game()
	remove_child(_menu)
	_menu.free()
	_hosts.clear()


func _launch() -> bool:
	var probes: Array[PacketPeerUDP] = []
	var addrs := PackedStringArray()
	for i in _players:
		var probe := PacketPeerUDP.new()
		probe.bind(0, "127.0.0.1")
		probes.append(probe)
		addrs.append("127.0.0.1:%d" % probe.get_local_port())
	for probe in probes:
		probe.close()
	_hosts.clear()
	for slot in _players:
		var sim := SimDisplay.new()
		# Sans dossier, ses compteurs s'écriraient dans le projet.
		sim.configure_report(_out, "")
		var result: Dictionary
		if _sabre:
			result = sim.start_duel_udp(str(slot), addrs[slot], addrs[1 - slot])
		else:
			result = sim.test_start_room_udp_arena(str(slot), addrs[slot], ",".join(addrs), _arena)
		if not result["ok"]:
			return false
		_hosts.append(sim)
	return true


## Joue jusqu'à l'écran de résultat ouvert par le menu, une seconde après la fin.
func _play_to_the_result() -> bool:
	_menu.result_delay = INF
	if not await _until("the end", func(): return _sim().rematch_state() == "vote", true):
		return false
	for frame in 60:
		await _advance(frame, true)
	_menu.result_delay = 0.0
	if not await _until("the result screen", func(): return _menu.stack().ids() == [&"result"]):
		return false
	_menu.finish_transitions()
	return true


func _until(what: String, done: Callable, playing := false) -> bool:
	for frame in MAX_FRAMES:
		if done.call():
			return true
		await _advance(frame, playing)
	return _fail("%s: never (%s)" % [what, _sim().rematch_state()])


func _fail(what: String) -> bool:
	printerr("capture_rematch: ", what)
	_failed = true
	return false


## Une image de tous les hôtes, J2 par la scène de partie. En jeu, seule une image sur huit est
## dessinée ; à l'écran de résultat, toutes, au rythme du jeu.
func _advance(frame: int, playing: bool) -> void:
	if playing:
		_inputs(frame)
	for i in _hosts.size():
		if i != VIEWER:
			_hosts[i].update(STEP, null)
	_menu.game._process(STEP)
	if not playing or frame % 8 == 0 or _sim().online_status() != "running":
		await get_tree().process_frame


func _inputs(frame: int) -> void:
	if not _sabre:
		# J1 reste ; les autres sortent par le bord le plus proche.
		for i in _hosts.size():
			_hosts[i].test_set_input(0 if i == 0 else (-1 if i < _players / 2 else 1), 0, 0, 0)
		return
	# J1 va au contact et frappe ; J2 ne fait rien.
	var gap := _hosts[0].player_feet_px(1).x - _hosts[0].player_feet_px(0).x
	var near := absf(gap) <= 60.0
	_hosts[0].test_set_input(0 if near else int(signf(gap)), 0, 0, 0)
	_hosts[0].test_set_action(2 if near and frame % 30 == 0 else 0)
	_hosts[1].test_set_input(0, 0, 0, 0)


func _shot(state: String) -> void:
	if _f5:
		_menu.game._save_recording()
	else:
		_menu.game.hide_notice()
	for i in 3:
		await get_tree().process_frame
	var size := get_window().size
	var name := "%s%d%s-%s-%dx%d.png" % ["sabre" if _sabre else "last-stand-", _players,
			"-arene%d" % _arena if _arena != 0 else "", state, size.x, size.y]
	if DisplayServer.get_name() == "headless":
		print("NO IMAGE without a window: ", name)
		return
	var image := get_viewport().get_texture().get_image()
	image.save_png(_out.path_join(name))
	print("CAPTURE %s %s" % [name, image.get_size()])

extends Node
## Outil de développement (spec 008, critère 31) : joue une vraie partie en ligne (hôtes en UDP
## dans ce processus, 127.0.0.1) jusqu'à la fin, montrée par la vraie scène vue par un des joueurs,
## et écrit une image pleine de la fin, puis une avec l'écran de résultat en ligne (« result »,
## critère 31 bis), ouvert par le menu comme dans le jeu. Ne fait partie ni du jeu ni de la CI. Avec une fenêtre,
## par scripts/dev/capture-fenetre.sh :
##   res://tools/capture_match_end.tscn -- --out=<dossier> --game=last-stand|sabre --slot=<0 à 7>

const MenuRootScene := preload("res://menus/menu_root.tscn")
const STEP := 1.0 / 60.0
const MAX_FRAMES := 6000

var _hosts: Array[SimDisplay] = []


func _arg(name: String, default: String) -> String:
	for a in OS.get_cmdline_user_args():
		if a.begins_with("--%s=" % name):
			return a.substr(name.length() + 3)
	return default


func _ready() -> void:
	_run.call_deferred()


## Lance les hôtes ; faux si un port sondé a été repris entre-temps.
func _launch(players: int, sabre: bool) -> bool:
	var probes: Array[PacketPeerUDP] = []
	var addrs := PackedStringArray()
	for i in players:
		var probe := PacketPeerUDP.new()
		probe.bind(0, "127.0.0.1")
		probes.append(probe)
		addrs.append("127.0.0.1:%d" % probe.get_local_port())
	for probe in probes:
		probe.close()
	_hosts.clear()
	for slot in players:
		var sim := SimDisplay.new()
		var result := sim.start_duel_udp(str(slot), addrs[slot], addrs[1 - slot]) if sabre \
				else sim.start_room_udp(str(slot), addrs[slot], ",".join(addrs))
		if not result["ok"]:
			return false
		_hosts.append(sim)
	return true


func _inputs(sabre: bool, frame: int) -> void:
	if not sabre:
		# Tous marchent hors de la plateforme, sauf J8, au milieu : il gagne, debout.
		for i in _hosts.size():
			_hosts[i].test_set_input(0 if i == 7 else 1, 0, 0, 0)
		return
	# J1 va au contact et frappe ; J2 ne fait rien.
	var gap := _hosts[0].player_feet_px(1).x - _hosts[0].player_feet_px(0).x
	var near := absf(gap) <= 60.0
	_hosts[0].test_set_input(0 if near else int(signf(gap)), 0, 0, 0)
	_hosts[0].test_set_action(2 if near and frame % 30 == 0 else 0)
	_hosts[1].test_set_input(0, 0, 0, 0)


func _run() -> void:
	var sabre := _arg("game", "last-stand") == "sabre"
	var slot := int(_arg("slot", "1"))
	var out := _arg("out", "")
	DirAccess.make_dir_recursive_absolute(out)
	var launched := false
	for attempt in 5:
		launched = launched or _launch(2 if sabre else 8, sabre)
	if not launched:
		printerr("capture_match_end: the hosts did not launch")
		get_tree().quit(1)
		return
	var menu := MenuRootScene.instantiate()
	add_child(menu)
	# L'écran de résultat attend la première image.
	menu.result_delay = INF
	menu.start_game(_hosts[slot], {"ok": true, "message": ""})
	menu.game.set_process(false)
	menu.game.silence()
	menu.game.hide_dev_measure()
	var after := 0
	for frame in MAX_FRAMES:
		_advance(menu, sabre, slot, frame)
		if frame % 8 == 0 or _hosts[slot].online_status() != "running":
			await get_tree().process_frame
		var hud := _hosts[slot].sabre_hud() if sabre else _hosts[slot].last_stand_hud()
		if "GAGNE" in str(hud["banner"]):
			after += 1
		if after >= 60:
			break
	menu.game.hide_notice()
	var name := "%s-j%d-%dx%d" % ["sabre" if sabre else "last-stand", slot + 1,
			get_window().size.x, get_window().size.y]
	await _shot("%s/%s.png" % [out, name])
	# Le menu ouvre l'écran quand le pont dit la fin confirmée : les hôtes avancent encore.
	menu.result_delay = 0.0
	for frame in MAX_FRAMES:
		if menu.stack().ids() == [&"result"]:
			break
		_advance(menu, sabre, slot, frame)
		await get_tree().process_frame
	if menu.stack().ids() != [&"result"]:
		printerr("capture_match_end: the result screen did not open")
		get_tree().quit(1)
		return
	menu.finish_transitions()
	await _shot("%s/%s-resultat.png" % [out, name])
	get_tree().quit()


## Une image de tous les hôtes, celui de l'emplacement `slot` par la scène de partie.
func _advance(menu: Node, sabre: bool, slot: int, frame: int) -> void:
	_inputs(sabre, frame)
	for i in _hosts.size():
		if i != slot:
			_hosts[i].update(STEP, null)
	menu.game._process(STEP)


func _shot(path: String) -> void:
	await get_tree().process_frame
	await get_tree().process_frame
	var image := get_viewport().get_texture().get_image()
	image.save_png(path)
	print("CAPTURE %s %s" % [path, image.get_size()])

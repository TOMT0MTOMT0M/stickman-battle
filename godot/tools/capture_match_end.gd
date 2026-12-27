extends Node
## Outil de développement (spec 008, critère 31) : joue une vraie partie en ligne (hôtes en UDP
## dans ce processus, 127.0.0.1) jusqu'à la fin, montrée par la vraie scène vue par un des joueurs,
## et écrit une image pleine de la fin, puis une avec la carte qui s'ouvre quand un joueur part
## (« game_over », la seule en ligne). Ne fait partie ni du jeu ni de la CI. Avec une fenêtre,
## par scripts/dev/capture-fenetre.sh :
##   res://tools/capture_match_end.tscn -- --out=<dossier> --game=last-stand|sabre --slot=<0 à 7>
## `--steps=0,12,18` ajoute une image à chacun de ces pas comptés depuis la fin du match ;
## `--name=essai` remplace le début du nom des images. Au Sabre : `--gap=95` règle la distance (px)
## où le gagnant s'arrête pour frapper (60 sans rien dire), `--winner=1` fait gagner J2,
## `--loser=wall` colle le perdant au mur de droite, `--loser=jump` le fait sauter à chaque coup,
## `--strike=jump` fait frapper le gagnant en sautant, `--strike=run` sans s'arrêter de courir,
## `--kit=sec` choisit le kit d'animation. `--replay=<dossier>` montre la fin du dernier replay de ce
## dossier au lieu de jouer : ceux des Corniches viennent de `SB_KEEP_SABRE_ENDS=<dossier>
## cargo test -p sb_godot defeat`.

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
	# Le gagnant va au contact et frappe ; l'autre ne frappe jamais.
	var winner := int(_arg("winner", "0"))
	var loser := 1 - winner
	var gap := _hosts[0].player_feet_px(loser).x - _hosts[0].player_feet_px(winner).x
	var near := absf(gap) <= float(_arg("gap", "60"))
	var strikes := near and frame % 30 == 9
	var strike := _arg("strike", "")
	var stops := near and strike != "run"
	# Le saut part huit images avant le coup, touche tenue : il frappe en l'air.
	var jump := 0
	if strike == "jump" and near and (frame % 30 >= 1 and frame % 30 <= 14):
		jump = 2 if frame % 30 == 1 else 1
	_hosts[winner].test_set_input(0 if stops else int(signf(gap)), 0, jump, 0)
	_hosts[winner].test_set_action(2 if strikes else 0)
	var how := _arg("loser", "")
	var jumps := how == "jump" and near and frame % 30 == 9
	_hosts[loser].test_set_input(1 if how == "wall" else 0, 0, 2 if jumps else 0, 0)


func _run() -> void:
	var sabre := _arg("game", "last-stand") == "sabre"
	var slot := int(_arg("slot", "1"))
	var out := _arg("out", "")
	var steps := _arg("steps", "").split(",", false)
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
	var replay := _arg("replay", "")
	if not replay.is_empty():
		_hosts.assign([SimDisplay.new()])
		slot = 0
		_hosts[0].start(1, 1, 0)
		var opened := _hosts[0].toggle_playback(replay)
		if not opened["ok"]:
			printerr("capture_match_end: ", opened["message"])
			get_tree().quit(1)
			return
	menu.start_game(_hosts[slot], {"ok": true, "message": ""})
	menu.game.set_process(false)
	menu.game.silence()
	menu.game.hide_dev_measure()
	_hosts[slot].set_anim_kit(_arg("kit", _hosts[slot].anim_kit_name()))
	var prefix := _arg("name", "%s-j%d" % ["sabre" if sabre else "last-stand", slot + 1])
	var after := 0
	for frame in MAX_FRAMES:
		if replay.is_empty():
			_inputs(sabre, frame)
		for i in _hosts.size():
			if i != slot:
				_hosts[i].update(STEP, null)
		menu.game._process(STEP)
		if not replay.is_empty():
			# Les textes de la relecture ne font pas partie du match.
			menu.game._banner_label.visible = false
			menu.game._notice_label.visible = false
		if frame % 8 == 0 or _hosts[slot].online_status() != "running":
			await get_tree().process_frame
		var hud := _hosts[slot].sabre_hud() if sabre else _hosts[slot].last_stand_hud()
		if "GAGNE" in str(hud["banner"]):
			if str(after) in steps:
				await _shot("%s/%s-pas-%02d.png" % [out, prefix, after])
			after += 1
		if after >= 60:
			break
	menu.game.hide_notice()
	var name := "%s-%dx%d" % [prefix, get_window().size.x, get_window().size.y]
	await _shot("%s/%s.png" % [out, name])
	menu.push(&"game_over", {"error": false})
	for i in 30:
		await get_tree().process_frame
	await _shot("%s/%s-carte.png" % [out, name])
	get_tree().quit()


func _shot(path: String) -> void:
	await get_tree().process_frame
	await get_tree().process_frame
	var image := get_viewport().get_texture().get_image()
	image.save_png(path)
	print("CAPTURE %s %s" % [path, image.get_size()])

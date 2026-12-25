extends SceneTree
## Tâche 20 (spec 006, critères 35 et 37). Un seul processus Godot, trois hôtes (trois SimDisplay)
## reliés par UDP sur 127.0.0.1, à Last Stand, avec des entrées différentes.
##
## 1. Arguments : un argument manquant ou invalide, une liste qui ne colle pas avec `--local`, une
##    adresse hors de la boucle locale, un port pris donnent un message seul à l'écran,
##    sans arène ni partie à moitié lancée (par main.gd, comme à la ligne de commande).
## 2. Groupe à 3 : synchronisation (texte « n sur 2 prêts », ping « — »), puis TARGET_STEPS pas
##    confirmés sur les trois hôtes avec la même somme à chaque pas, un ping par pair.
## 3. Deux hôtes qui ne lancent pas le même jeu (`--room-game`) : refus des deux côtés pendant la
##    poignée de main, texte clair, aucun pas joué.
##
## Borné par un nombre d'images (MAX_FRAMES), jamais par une durée : la poignée de main a besoin
## de temps réel (renvois de GGRS), on le laisse passer par une courte pause par image tant que la
## synchronisation n'est pas finie, et le test n'affirme rien sur sa durée. Les ports viennent du
## système (port 0 sondé, puis relâché) : deux jobs de CI ne se gênent pas.

const STEP := 1.0 / 60.0
const PLAYERS := 3
const TARGET_STEPS := 300
const MAX_FRAMES := 20000

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("room udp test failed: ", what)
		_failed = true


func _finish() -> void:
	if _failed:
		quit(1)
	else:
		print("room udp ok")
		quit(0)


## `count` ports libres distincts de 127.0.0.1, relâchés juste avant le lancement.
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


func _addresses(ports: Array[int]) -> PackedStringArray:
	var out := PackedStringArray()
	for port in ports:
		out.append("127.0.0.1:%d" % port)
	return out


func _new_main() -> Node:
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	main.set_process(false)
	return main


func _frame(main: Node) -> void:
	main._process(STEP)
	await process_frame


## Entrée de l'hôte à la `frame`-ième image : déterministe, différente d'un hôte à l'autre (`salt`).
func _set_input(sim: SimDisplay, frame: int, salt: int) -> void:
	var h := 0
	match (frame / (17 + salt)) % 4:
		0:
			h = 1
		1:
			h = -1
		3:
			h = 1 if frame % 2 == 0 else -1
	var jump := 2 if frame % (41 + salt) == 0 else 0
	sim.test_set_input(h, 0, jump, 0)


## Les sommes des pas confirmés, `pas -> somme` (lecture qui ne prend rien).
func _sums(sim: SimDisplay) -> Dictionary:
	var out := {}
	var pairs := sim.test_confirmed_sums()
	for i in range(0, pairs.size(), 2):
		out[pairs[i]] = pairs[i + 1]
	return out


func _run() -> void:
	await _run_arguments()
	await _run_room()
	await _run_two_games()
	# Le temps de libérer les scènes et leurs sons : pas d'avertissement de fuite à la sortie.
	for i in 30:
		await process_frame
	_finish()


func _run_arguments() -> void:
	var ports := _free_ports(3)
	var addrs := _addresses(ports)
	var peers := ",".join(addrs)
	var main := await _new_main()
	var sim: SimDisplay = main._sim
	var epoch := sim.view_epoch()
	var bad := [
		["no argument at all", ["--room=udp"]],
		["slot out of range", ["--room=udp", "--slot=3", "--local=" + addrs[0], "--peers=" + peers]],
		["slot not a number", ["--room=udp", "--slot=x", "--local=" + addrs[0], "--peers=" + peers]],
		["local is not the slot's address", ["--room=udp", "--slot=1", "--local=" + addrs[0], "--peers=" + peers]],
		["unreadable peers", ["--room=udp", "--slot=0", "--local=" + addrs[0], "--peers=" + addrs[0] + ",nope"]],
		["one player", ["--room=udp", "--slot=0", "--local=" + addrs[0], "--peers=" + addrs[0]]],
		["the same address twice", ["--room=udp", "--slot=0", "--local=" + addrs[0], "--peers=%s,%s" % [addrs[0], addrs[0]]]],
		["port 0", ["--room=udp", "--slot=0", "--local=127.0.0.1:0", "--peers=127.0.0.1:0,%s" % addrs[1]]],
		["off the loopback", ["--room=udp", "--slot=0", "--local=" + addrs[0], "--peers=%s,192.168.1.9:%d" % [addrs[0], ports[1]]]],
		["unknown game", ["--room=udp", "--slot=0", "--local=" + addrs[0], "--peers=" + peers, "--room-game=sabre"]],
		["unknown mode", ["--room=carrier-pigeon"]],
		["valueless", ["--room"]],
		["steam without the feature or with a bad list", ["--room=steam", "--ids=1,2,3"]],
	]
	for case in bad:
		# Each case starts from a screen with no refusal.
		main._refused = false
		main._hud.visible = true
		main._error_label.visible = false
		main._start_room_from_arguments(PackedStringArray(case[1]))
		_check(sim.online_status() == "offline" and sim.view_epoch() == epoch, "%s: no group is started" % case[0])
		_check(main._error_label.visible and main._error_label.text.begins_with("Partie en ligne refusée : "),
				"%s: a message is shown: %s" % [case[0], main._error_label.text])
		_check(not ("--" in main._error_label.text), "%s: no launch argument on screen: %s" % [case[0], main._error_label.text])
		_check(not main._hud.visible, "%s: nothing of the game is shown" % case[0])
		var steps := sim.step_count()
		await _frame(main)
		_check(sim.step_count() == steps, "%s: the simulation does not run" % case[0])
	var plain := await _new_main()
	plain._start_room_from_arguments(PackedStringArray(["--box"]))
	_check(plain._sim.online_status() == "offline" and not plain._error_label.visible
			and plain._hud.visible and not plain._notice_label.visible, "no --room, nothing changes")
	plain.queue_free()

	# Port pris : un premier hôte lie son port, un second qui le demande est refusé et reste local.
	var first := SimDisplay.new()
	var launched := first.start_room_udp("0", addrs[0], peers)
	_check(launched["ok"], "a valid launch is accepted: %s" % launched["message"])
	_check(first.online_status() == "synchronizing" and first.online_local_slot() == 0
			and first.player_count() == PLAYERS, "the group waits for its peers in the asked slot")
	var second := SimDisplay.new()
	_check(second.start(1, 1, 0), "the second host starts a local game")
	var taken := second.start_room_udp("0", addrs[0], peers)
	_check(not taken["ok"] and "déjà pris" in taken["message"], "a taken port is refused: %s" % taken["message"])
	_check(second.online_status() == "offline" and second.player_count() > 0, "the second host stays local")
	var again := first.start_room_udp("1", addrs[1], peers)
	_check(not again["ok"], "no second group during a group")
	main.queue_free()


func _run_room() -> void:
	var main_a: Node = null
	var hosts: Array[SimDisplay] = []
	var launched := false
	var last_message := ""
	# Un port sondé peut avoir été repris entre-temps : au plus 3 essais, chacun avec de nouveaux
	# ports et des hôtes neufs (les anciens sont libérés, sockets compris).
	for attempt in 3:
		if main_a != null:
			main_a.queue_free()
			await process_frame
		main_a = await _new_main()
		hosts = [main_a._sim, SimDisplay.new(), SimDisplay.new()]
		var addrs := _addresses(_free_ports(PLAYERS))
		var peers := ",".join(addrs)
		var args := PackedStringArray(["--room=udp", "--slot=0", "--local=" + addrs[0], "--peers=" + peers])
		launched = main_a._start_room_from_arguments(args)
		last_message = main_a._notice_label.text if launched else main_a._error_label.text
		for slot in [1, 2]:
			if not launched:
				break
			var result: Dictionary = hosts[slot].start_room_udp(str(slot), addrs[slot], peers)
			launched = result["ok"]
			last_message = result["message"]
		if launched:
			break
	_check(launched, "the three hosts launch: %s" % last_message)
	if not launched:
		return
	for slot in PLAYERS:
		var sim := hosts[slot]
		sim.test_keep_confirmed()
		_check(sim.online_local_slot() == slot, "host %d has its slot" % slot)
		_check(sim.player_count() == PLAYERS and sim.game_id() == 2, "host %d plays Last Stand with 3 players" % slot)
		var hud := sim.online_hud()
		_check(hud.get("online", false) and hud["ping"] == "Ping max : —" and not hud["ping_warning"],
				"no ping before a measure: %s" % hud.get("ping", "?"))
		_check("Synchronisation : 0 sur 2 prêts." in hud["banner"], "the synchronization text: %s" % hud["banner"])
		_check("Manquent" in hud["banner"] and "J%d" % (1 + (slot + 1) % PLAYERS) in hud["banner"],
				"it names who is missing: %s" % hud["banner"])
		_check(not ("adversaire" in hud["banner"]), "no opponent in a group: %s" % hud["banner"])

	var game_frame := -1
	var frame := 0
	var seen_partial := false
	var sums: Array[Dictionary] = [{}, {}, {}]
	while frame < MAX_FRAMES:
		frame += 1
		var running := true
		for sim in hosts:
			running = running and sim.online_status() == "running"
		if running:
			game_frame += 1
		else:
			# La poignée de main a besoin de temps réel (renvois de GGRS) : on le laisse passer.
			OS.delay_msec(2)
		for slot in PLAYERS:
			_set_input(hosts[slot], maxi(game_frame, 0), slot * 5)
		main_a._process(STEP)
		hosts[1].update(STEP, null)
		hosts[2].update(STEP, null)
		await process_frame
		var stopped := false
		for slot in PLAYERS:
			sums[slot] = _sums(hosts[slot])
			var status := hosts[slot].online_status()
			if status != "synchronizing" and status != "running":
				_check(false, "host %d stopped: %s (%s)" % [slot, status, hosts[slot].failure_message()])
				stopped = true
			if status == "synchronizing":
				var banner: String = hosts[slot].online_hud()["banner"]
				seen_partial = seen_partial or ("1 sur 2 prêts" in banner and "Manque : J" in banner)
		if stopped:
			break
		if sums[0].size() >= TARGET_STEPS and sums[1].size() >= TARGET_STEPS and sums[2].size() >= TARGET_STEPS:
			break
	for slot in PLAYERS:
		_check(sums[slot].size() >= TARGET_STEPS, "host %d confirmed %d steps within %d frames (%d)"
				% [slot, TARGET_STEPS, MAX_FRAMES, sums[slot].size()])
	var compared := 0
	var distinct := {}
	for step in range(1, TARGET_STEPS + 1):
		if not (sums[0].has(step) and sums[1].has(step) and sums[2].has(step)):
			_check(false, "step %d is confirmed on the three hosts" % step)
			break
		if sums[0][step] != sums[1][step] or sums[0][step] != sums[2][step]:
			_check(false, "step %d has the same checksum on the three hosts" % step)
			break
		distinct[sums[0][step]] = true
		compared += 1
	_check(compared == TARGET_STEPS, "all %d steps compared (%d)" % [TARGET_STEPS, compared])
	_check(distinct.size() > 50, "the game moved: %d distinct checksums" % distinct.size())
	for slot in PLAYERS:
		_check(hosts[slot].failure_message() == "", "no failure on host %d" % slot)
		var hud := hosts[slot].online_hud()
		_check(not ("Synchronisation" in hud["banner"]), "no synchronization text in game: %s" % hud["banner"])
		_check(hud["ping"].begins_with("Ping max : "), "the maximum ping is shown: %s" % hud["ping"])
		var lines: PackedStringArray = hud["peers"].split("\n")
		_check(lines.size() == PLAYERS - 1, "one ping line per peer: %s" % hud["peers"])
		for line in lines:
			_check(line.begins_with("J") and " : " in line, "a ping line reads 'Jn : ...': %s" % line)
	# Le texte de synchronisation partielle n'est pas garanti d'être vu (la poignée de main peut
	# finir entre deux lectures) : il est seulement signalé, jamais exigé.
	print("partial synchronization text seen: ", seen_partial)
	main_a.queue_free()


## J1 lance Last Stand, J2 le bac à sable : chacun apprend que l'autre joue à autre chose.
func _run_two_games() -> void:
	var main := await _new_main()
	var other := SimDisplay.new()
	var launched := false
	for attempt in 3:
		var addrs := _addresses(_free_ports(2))
		var peers := ",".join(addrs)
		other = SimDisplay.new()
		launched = other.start_room_udp("1", addrs[1], peers, "sandbox")["ok"] \
				and main._start_room_from_arguments(PackedStringArray(["--room=udp", "--slot=0",
						"--local=" + addrs[0], "--peers=" + peers]))
		if launched:
			break
	_check(launched and main._sim.game_id() == 2 and other.game_id() == 0, "two hosts, two games")
	# Le relevé s'écrit à l'arrêt : dans un dossier à ce test, jamais dans celui du joueur.
	var dir := ProjectSettings.globalize_path("user://room_udp_two_games_%d" % OS.get_process_id())
	main._sim.configure_report(dir, "")
	other.configure_report(dir, "")
	for frame in MAX_FRAMES:
		# Un hôte arrêté n'avance plus : une ligne d'erreur chacun (godot-smoke.sh en attend deux).
		if main._sim.online_status() != "failed":
			main._process(STEP)
		if other.online_status() != "failed":
			other.update(STEP, null)
		await process_frame
		if main._sim.online_status() == "failed" and other.online_status() == "failed":
			break
		OS.delay_msec(1)
	# Refus à la synchronisation (spec 003, critère 59) : l'arène ouverte se ferme, le texte du pont
	# est seul à l'écran, tel quel, et ne s'en va pas.
	await _frame(main)
	_check(main._sim.online_refused(), "the bridge says the game was refused")
	_check(main._error_label.visible and main._error_label.text == main._sim.failure_message(),
			"the refusal screen shows the bridge's text as is: %s" % main._error_label.text)
	_check(not main._hud.visible and not main._crashed, "a refusal screen, not a game nor a crash")
	for entry in [[main._sim, "Partie en ligne refusée : J2 joue au bac à sable, vous jouez à Last Stand."],
			[other, "Partie en ligne refusée : J1 joue à Last Stand, vous jouez au bac à sable."]]:
		var sim: SimDisplay = entry[0]
		_check(sim.online_status() == "failed" and entry[1] in sim.failure_message(),
				"the refusal is clear: %s" % sim.failure_message())
		_check(sim.online_confirmed_steps() == 0 and sim.step_count() == 0, "no step was played")
	var reports := DirAccess.get_files_at(dir) if DirAccess.dir_exists_absolute(dir) else PackedStringArray()
	for name in reports:
		DirAccess.remove_absolute(dir + "/" + name)
	DirAccess.remove_absolute(dir)
	main.queue_free()

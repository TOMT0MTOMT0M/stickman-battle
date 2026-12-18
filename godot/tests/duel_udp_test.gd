extends SceneTree
## Tâche 12b (spec 003, critères 45 et 46). Un seul processus Godot, deux hôtes (deux SimDisplay)
## reliés par UDP sur 127.0.0.1, avec des entrées différentes.
##
## 1. Arguments : un argument manquant ou invalide, une famille d'adresse différente, un port pris
##    donnent un message et laissent le jeu local, sans duel à moitié lancé (par main.gd, comme à
##    la ligne de commande).
## 2. Duel : 600 pas confirmés. L'hôte B n'avance qu'une image sur deux pendant 60 images, deux
##    fois, pour que A prédise les entrées de B et les rejoue (rollback). Le test exige que les
##    deux hôtes aient la même somme à chaque pas confirmé et que A ait compté au moins un pas
##    rejoué : il ne passe pas sans.
## 3. Tâche 13 (critères 47 et 48) : pendant la synchronisation, le ping est « — », le texte de
##    synchronisation s'affiche et F5 n'écrit rien. Une fois les 600 pas confirmés, les deux hôtes
##    écrivent (F5) deux fichiers égaux octet pour octet, qui se rejouent à l'identique
##    (`replay-check`), malgré les rollbacks de A : le replay vient des pas confirmés.
##
## Borné : au plus MAX_FRAMES images et DEADLINE_MS de temps réel, puis échec avec la raison. Les
## ports viennent du système (port 0 sondé, puis relâché) : deux jobs de CI ne se gênent pas.

const STEP := 1.0 / 60.0
const CONFIRMED_TARGET := 600
const MAX_FRAMES := 6000
const DEADLINE_MS := 90000
## Images (comptées depuis le début de la partie en ligne) où B n'avance qu'une image sur deux.
const SLOW_WINDOWS := [[150, 210], [350, 410]]

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("duel udp test failed: ", what)
		_failed = true


func _finish() -> void:
	if _failed:
		quit(1)
	else:
		print("duel udp ok")
		quit(0)


## Deux ports libres distincts de 127.0.0.1, relâchés juste avant le lancement.
func _free_ports() -> Array[int]:
	var first := PacketPeerUDP.new()
	var second := PacketPeerUDP.new()
	first.bind(0, "127.0.0.1")
	second.bind(0, "127.0.0.1")
	var ports: Array[int] = [first.get_local_port(), second.get_local_port()]
	first.close()
	second.close()
	return ports


func _new_main() -> Node:
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	main.set_process(false)
	return main


## Entrée de l'hôte à la `frame`-ième image : déterministe en images, varie vite pour que les
## prédictions (entrée répétée) se trompent. Les deux hôtes marchent l'un vers l'autre et
## attaquent à des rythmes différents, pour que des touches aient lieu. `salt` distingue les hôtes
## (A : 0, regarde à droite ; B : 5, regarde à gauche).
func _set_input(sim: SimDisplay, frame: int, salt: int) -> void:
	var toward := 1 if salt == 0 else -1
	# Presque toujours vers l'adversaire, avec des demi-tours et des pauses qui changent l'entrée.
	var h := toward
	match (frame / (23 + salt)) % 4:
		2:
			h = 0
		3:
			h = -toward if frame % 2 == 0 else toward
	var v := 1 if (frame / 41) % 5 == 0 else 0
	var jump := 2 if frame % (53 + salt) == 0 else 0
	var defense := 2 if (frame + salt * 7) % 97 == 0 else 0
	sim.test_set_input(h, v, jump, defense)
	sim.test_set_action(2 if frame % (11 + salt) == 0 else 0)


func _slow(frame: int) -> bool:
	for window in SLOW_WINDOWS:
		if frame >= window[0] and frame < window[1]:
			return frame % 2 == 1
	return false


## Les sommes des pas confirmés du duel, `pas -> somme` (lecture qui ne prend rien).
func _sums(sim: SimDisplay) -> Dictionary:
	var out := {}
	var pairs := sim.test_confirmed_sums()
	for i in range(0, pairs.size(), 2):
		out[pairs[i]] = pairs[i + 1]
	return out


## Vrai si un joueur du Sabre a perdu une touche d'après sa vue (3 au départ de chaque manche).
func _touched(sim: SimDisplay) -> bool:
	for slot in 2:
		if sim.fighter_view(slot).get("touches_left", 3) < 3:
			return true
	return sim.match_view().get("round", 1) > 1


func _run() -> void:
	await _run_arguments()
	await _run_duel()
	_finish()


func _run_arguments() -> void:
	var ports := _free_ports()
	var local := "127.0.0.1:%d" % ports[0]
	var peer := "127.0.0.1:%d" % ports[1]
	var main := await _new_main()
	var sim: SimDisplay = main._sim
	var steps := sim.step_count()
	var epoch := sim.view_epoch()
	var bad := [
		["no argument at all", ["--duel=udp"]],
		["slot out of range", ["--duel=udp", "--slot=2", "--local=" + local, "--peer=" + peer]],
		["slot not a number", ["--duel=udp", "--slot=x", "--local=" + local, "--peer=" + peer]],
		["unreadable local", ["--duel=udp", "--slot=0", "--local=nope", "--peer=" + peer]],
		["unreadable peer", ["--duel=udp", "--slot=0", "--local=" + local, "--peer=127.0.0.1"]],
		["port 0", ["--duel=udp", "--slot=0", "--local=127.0.0.1:0", "--peer=" + peer]],
		["other address family", ["--duel=udp", "--slot=0", "--local=" + local, "--peer=[::1]:%d" % ports[1]]],
		["local off the loopback", ["--duel=udp", "--slot=0", "--local=0.0.0.0:%d" % ports[0], "--peer=" + peer]],
		["peer off the loopback", ["--duel=udp", "--slot=0", "--local=" + local, "--peer=192.168.1.9:%d" % ports[1]]],
		["same address", ["--duel=udp", "--slot=0", "--local=" + local, "--peer=" + local]],
		["unknown mode", ["--duel=carrier-pigeon"]],
		["valueless", ["--duel"]],
	]
	for case in bad:
		main._notice_label.visible = false
		main._start_duel_from_arguments(PackedStringArray(case[1]))
		_check(sim.online_status() == "offline", "%s: no duel is started" % case[0])
		_check(sim.view_epoch() == epoch and sim.player_count() > 0, "%s: the local game stays" % case[0])
		_check(main._notice_label.visible and main._notice_label.text.begins_with("Duel refusé"),
				"%s: a message is shown: %s" % [case[0], main._notice_label.text])
		await _frame(main)
	_check(sim.step_count() > steps, "the local game still runs after the refusals")
	# Sans l'argument --duel, rien ne change.
	main._notice_label.visible = false
	main._start_duel_from_arguments(PackedStringArray(["--box"]))
	_check(sim.online_status() == "offline" and not main._notice_label.visible, "no --duel, nothing changes")

	# Port pris : un premier duel lie le port, un second hôte qui le demande est refusé.
	var first := SimDisplay.new()
	var launched := first.start_duel_udp("0", local, peer)
	_check(launched["ok"], "a valid launch is accepted: %s" % launched["message"])
	_check(first.online_status() == "synchronizing" and first.online_local_slot() == 0,
			"the duel waits for its peer in the asked slot")
	var second := SimDisplay.new()
	_check(second.start(1, 1, 0), "the second host starts a local game")
	var taken := second.start_duel_udp("1", local, "127.0.0.1:%d" % ports[1])
	_check(not taken["ok"] and "lier" in taken["message"], "a taken port is refused: %s" % taken["message"])
	_check(second.online_status() == "offline" and second.player_count() > 0, "the second host stays local")
	# Un duel en cours ne se remplace pas, et rien n'est lié pour rien.
	var again := first.start_duel_udp("0", "127.0.0.1:%d" % ports[1], local)
	_check(not again["ok"], "no second duel during a duel")
	main.queue_free()


func _frame(main: Node) -> void:
	main._process(STEP)
	await process_frame


func _run_duel() -> void:
	var main_a: Node = null
	var a: SimDisplay = null
	var b: SimDisplay = null
	var launched := false
	var message_b := {}
	# Un port sondé peut avoir été repris entre-temps : au plus 3 essais, chacun avec de nouveaux
	# ports et deux hôtes neufs (l'ancien A, s'il s'était lancé, est libéré et son socket avec).
	for attempt in 3:
		if main_a != null:
			main_a.queue_free()
			await process_frame
		main_a = await _new_main()
		a = main_a._sim
		b = SimDisplay.new()
		var ports := _free_ports()
		var addr_a := "127.0.0.1:%d" % ports[0]
		var addr_b := "127.0.0.1:%d" % ports[1]
		var args_a := PackedStringArray(["--duel=udp", "--slot=0", "--local=" + addr_a, "--peer=" + addr_b])
		var launched_a: bool = main_a._start_duel_from_arguments(args_a)
		message_b = {"ok": false, "message": "A refused: %s" % main_a._notice_label.text}
		if launched_a:
			message_b = b.start_duel_udp("1", addr_b, addr_a)
		launched = launched_a and message_b["ok"]
		if launched:
			break
	_check(launched, "both hosts launch: %s" % message_b["message"])
	if not launched:
		return
	# Les sommes sont lues sans rien prendre ; les deux enregistrements s'arrêtent au même pas.
	for sim: SimDisplay in [a, b]:
		sim.test_keep_confirmed()
		sim.test_stop_recording_after(CONFIRMED_TARGET)
	_check(a.online_local_slot() == 0 and b.online_local_slot() == 1, "each host has its slot")
	# Synchronisation : texte, ping inconnu, avertissement absent, F5 n'écrit rien et le dit.
	var replay_dir := ProjectSettings.globalize_path("user://duel_udp_test_replays")
	for sim: SimDisplay in [a, b]:
		var hud := sim.online_hud()
		_check(hud.get("online", false) and hud["ping"] == "Ping : —" and not hud["ping_warning"],
				"no ping before a measure: %s" % hud.get("ping", "?"))
		_check("Synchronisation" in hud["banner"], "the synchronization text: %s" % hud["banner"])
		var early := sim.save_recording(replay_dir)
		_check(not early["ok"] and "synchronise" in early["message"],
				"F5 writes nothing while synchronizing: %s" % early["message"])
	_check(not DirAccess.dir_exists_absolute(replay_dir) or DirAccess.get_files_at(replay_dir).is_empty(),
			"no file after the refused F5")
	_check(a.game_id() == 1 and b.game_id() == 1 and a.player_count() == 2, "both play the sabre")

	var sums_a := {}
	var sums_b := {}
	var touched := false
	var started := Time.get_ticks_msec()
	var game_frame := -1
	var frame := 0
	while frame < MAX_FRAMES and Time.get_ticks_msec() - started < DEADLINE_MS:
		frame += 1
		var running := a.online_status() == "running" and b.online_status() == "running"
		if running:
			game_frame += 1
		else:
			# La poignée de main a besoin de temps réel (renvois de GGRS) : on le laisse passer.
			OS.delay_msec(2)
		_set_input(a, maxi(game_frame, 0), 0)
		_set_input(b, maxi(game_frame, 0), 5)
		main_a._process(STEP)
		if not _slow(game_frame):
			b.update(STEP, null)
		await process_frame
		sums_a = _sums(a)
		sums_b = _sums(b)
		touched = touched or _touched(a)
		var status_a := a.online_status()
		var status_b := b.online_status()
		if status_a != "synchronizing" and status_a != "running" \
				or status_b != "synchronizing" and status_b != "running":
			_check(false, "a duel stopped: %s / %s (%s %s)" % [status_a, status_b,
					a.failure_message(), b.failure_message()])
			break
		if sums_a.size() >= CONFIRMED_TARGET and sums_b.size() >= CONFIRMED_TARGET:
			break
	_check(sums_a.size() >= CONFIRMED_TARGET and sums_b.size() >= CONFIRMED_TARGET,
			"600 steps confirmed on both hosts within the limits (A %d, B %d, %d frames, %d ms)"
			% [sums_a.size(), sums_b.size(), frame, Time.get_ticks_msec() - started])

	# Même partie : même somme à chaque pas confirmé, pas un pas manquant.
	var compared := 0
	var distinct := {}
	for step in range(1, CONFIRMED_TARGET + 1):
		if not sums_a.has(step) or not sums_b.has(step):
			_check(false, "step %d is confirmed on both hosts" % step)
			break
		if sums_a[step] != sums_b[step]:
			_check(false, "step %d has the same checksum on both hosts" % step)
			break
		distinct[sums_a[step]] = true
		compared += 1
	_check(compared == CONFIRMED_TARGET, "all %d steps compared (%d)" % [CONFIRMED_TARGET, compared])
	# Des entrées différentes ont bien fait vivre la partie : ce n'est pas une somme constante.
	_check(distinct.size() > 100, "the game moved: %d distinct checksums" % distinct.size())
	# Les entrées attaquent : la partie comparée a au moins une touche (d'après la vue du match de A).
	_check(touched, "at least one touch happened in the compared game")
	_check(a.failure_message() == "" and b.failure_message() == "", "no failure on either host")
	# GGRS ne rend aucun ping pendant la première seconde de jeu : on laisse passer le temps réel
	# (au plus 3 s, la partie continue de tourner) jusqu'à une mesure sur les deux hôtes.
	var ping_wait := Time.get_ticks_msec()
	while Time.get_ticks_msec() - ping_wait < 3000 \
			and not ("ms" in a.online_hud()["ping"] and "ms" in b.online_hud()["ping"]):
		main_a._process(STEP)
		b.update(STEP, null)
		await process_frame
		OS.delay_msec(5)
	# Pendant la partie : plus de texte de synchronisation, un vrai ping en millisecondes.
	for sim: SimDisplay in [a, b]:
		var hud := sim.online_hud()
		_check(hud["banner"] == "" and str(hud["ping"]).begins_with("Ping : ")
				and "ms" in hud["ping"], "in game: no banner, a measured ping (%s)" % hud["ping"])
		_check(not hud["ping_warning"], "no ping warning on the loopback (%s)" % hud["ping"])
	# Les prédictions fausses de A ont été rejouées : sans rollback, le test ne prouve pas ce que
	# demande le critère 46.
	_check(a.online_replayed_total() >= 1, "host A replayed steps (rollback): %d" % a.online_replayed_total())
	_check_replays(a, b, replay_dir)
	print("duel udp: %d confirmed steps equal, A replayed %d steps, B replayed %d, %d frames, %d ms"
			% [compared, a.online_replayed_total(), b.online_replayed_total(), frame,
			Time.get_ticks_msec() - started])
	main_a.queue_free()


## Critère 47 : les deux hôtes écrivent le même fichier, qui se rejoue à l'identique, alors que A a
## rejoué des pas : le replay vient des entrées confirmées, pas du premier passage.
func _check_replays(a: SimDisplay, b: SimDisplay, dir: String) -> void:
	_check(a.recorded_steps() == CONFIRMED_TARGET and b.recorded_steps() == CONFIRMED_TARGET,
			"both recordings stopped at step %d (A %d, B %d)"
			% [CONFIRMED_TARGET, a.recorded_steps(), b.recorded_steps()])
	var saved_a := a.save_recording(dir)
	var saved_b := b.save_recording(dir)
	_check(saved_a["ok"] and saved_b["ok"], "F5 writes at both hosts: %s / %s"
			% [saved_a["message"], saved_b["message"]])
	if not (saved_a["ok"] and saved_b["ok"]):
		return
	_check(saved_a["path"] != saved_b["path"], "two distinct files")
	var bytes_a := FileAccess.get_file_as_bytes(saved_a["path"])
	var bytes_b := FileAccess.get_file_as_bytes(saved_b["path"])
	_check(bytes_a.size() > 0 and bytes_a == bytes_b, "the two files are equal byte for byte (%d, %d bytes)"
			% [bytes_a.size(), bytes_b.size()])
	for saved in [saved_a, saved_b]:
		var report := a.check_replay_file(saved["path"])
		_check(report["identical"], "replay-check: %s" % report["text"])
	_check(a.file_matches_recording(saved_a["path"]) and b.file_matches_recording(saved_b["path"]),
			"each file is its host's recording")
	for file in DirAccess.get_files_at(dir):
		DirAccess.remove_absolute(dir.path_join(file))
	DirAccess.remove_absolute(dir)

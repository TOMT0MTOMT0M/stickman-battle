extends SceneTree
## Tâche 22 (spec 006, critères 27, 29, 37 et 38). Un seul processus Godot, huit hôtes (huit
## SimDisplay) reliés par UDP sur 127.0.0.1, à Last Stand : ils bougent, frappent et parent.
##
## Synchronisation, puis TARGET_STEPS pas confirmés sur les huit hôtes avec la même somme à
## chaque pas ; puis le relevé des compteurs que chaque hôte écrit (un fichier chacun, dans un
## dossier temporaire) est relu : bon nombre de joueurs, 7 pairs, aucun identifiant ni adresse.
## Enfin F5 sur les huit hôtes : chaque replay ne contient que des pas confirmés, passe
## `replay-check`, a son relevé à côté, et F6 le rejoue dans un jeu local.
##
## Borné par un nombre d'images (MAX_FRAMES), jamais par une durée : la poignée de main a besoin
## de temps réel (renvois de GGRS), on la laisse passer par une courte pause par image tant que la
## synchronisation n'est pas finie. Le test n'affirme rien sur sa durée (quelques secondes).

const STEP := 1.0 / 60.0
const PLAYERS := 8
const TARGET_STEPS := 300
const MAX_FRAMES := 30000

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("room udp 8 test failed: ", what)
		_failed = true


func _finish() -> void:
	if _failed:
		quit(1)
	else:
		print("room udp 8 ok")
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
	sim.test_set_input(h, (frame / 50 + salt) % 3 - 1, jump, 0)
	# Un coup bref ou chargé, puis une parade.
	var beat := frame % (47 + salt)
	sim.test_set_action(2 if beat == 5 else 1 if beat > 5 and beat < 5 + salt else 0)
	sim.test_set_parry(2 if beat == 44 else 0)


## Les sommes des pas confirmés, `pas -> somme` (lecture qui ne prend rien).
func _sums(sim: SimDisplay) -> Dictionary:
	var out := {}
	var pairs := sim.test_confirmed_sums()
	for i in range(0, pairs.size(), 2):
		out[pairs[i]] = pairs[i + 1]
	return out


func _run() -> void:
	await _run_room()
	_finish()


func _launch() -> Array[SimDisplay]:
	var hosts: Array[SimDisplay] = []
	# Un port sondé peut avoir été repris entre-temps : au plus 3 essais, chacun avec de nouveaux
	# ports et des hôtes neufs (les anciens sont libérés, sockets compris).
	for attempt in 3:
		hosts.clear()
		var peers := ",".join(_addresses(_free_ports(PLAYERS)))
		var addrs := peers.split(",")
		var ok := true
		for slot in PLAYERS:
			var sim := SimDisplay.new()
			var result: Dictionary = sim.start_room_udp(str(slot), addrs[slot], peers)
			if not result["ok"]:
				printerr("launch of host %d refused: %s" % [slot, result["message"]])
				ok = false
				break
			hosts.append(sim)
		if ok:
			return hosts
	hosts.clear()
	return hosts


func _run_room() -> void:
	var hosts := _launch()
	_check(hosts.size() == PLAYERS, "the eight hosts launch")
	if hosts.size() != PLAYERS:
		return
	for slot in PLAYERS:
		hosts[slot].test_keep_confirmed()
		_check(hosts[slot].online_local_slot() == slot and hosts[slot].player_count() == PLAYERS,
				"host %d has its slot in a group of 8" % slot)
		_check(hosts[slot].game_id() == 2, "host %d plays Last Stand" % slot)
	var game_frame := -1
	var frame := 0
	var sums: Array[Dictionary] = []
	for slot in PLAYERS:
		sums.append({})
	var started_ms := Time.get_ticks_msec()
	while frame < MAX_FRAMES:
		frame += 1
		var running := true
		for sim in hosts:
			running = running and sim.online_status() == "running"
		if running:
			game_frame += 1
		else:
			OS.delay_msec(2)
		for slot in PLAYERS:
			_set_input(hosts[slot], maxi(game_frame, 0), slot * 5)
			hosts[slot].update(STEP, null)
		await process_frame
		var stopped := false
		var done := true
		for slot in PLAYERS:
			sums[slot] = _sums(hosts[slot])
			var status := hosts[slot].online_status()
			if status != "synchronizing" and status != "running":
				_check(false, "host %d stopped: %s (%s)" % [slot, status, hosts[slot].failure_message()])
				stopped = true
			done = done and sums[slot].size() >= TARGET_STEPS
		if stopped or done:
			break
	print("frames used: %d, wall time %d ms (informative only)" % [frame, Time.get_ticks_msec() - started_ms])
	for slot in PLAYERS:
		_check(sums[slot].size() >= TARGET_STEPS, "host %d confirmed %d steps within %d frames (%d)"
				% [slot, TARGET_STEPS, MAX_FRAMES, sums[slot].size()])
	var distinct := {}
	for step in range(1, TARGET_STEPS + 1):
		var same := true
		for slot in PLAYERS:
			same = same and sums[slot].has(step) and sums[slot][step] == sums[0].get(step, -1)
		if not same:
			_check(false, "step %d is confirmed with the same checksum on the eight hosts" % step)
			break
		distinct[sums[0][step]] = true
	_check(distinct.size() > 50, "the game moved: %d distinct checksums" % distinct.size())
	for slot in PLAYERS:
		_check(hosts[slot].failure_message() == "", "no failure on host %d" % slot)
	_check_reports(hosts)
	# J8 se tait pendant 5 images : les autres avancent avec des pas prédits, pas encore confirmés.
	# C'est là que F5 doit s'arrêter aux pas confirmés.
	for i in 5:
		for slot in PLAYERS - 1:
			_set_input(hosts[slot], game_frame + i, slot * 5)
			hosts[slot].update(STEP, null)
		await process_frame
	for slot in PLAYERS - 1:
		_check(hosts[slot].step_count() > hosts[slot].online_confirmed_steps(),
				"host %d has steps waiting for a confirmation (%d, %d)"
				% [slot, hosts[slot].step_count(), hosts[slot].online_confirmed_steps()])
	_check_replays(hosts)


## F5 sur chaque hôte, dans un dossier à lui, puis F6 dans un jeu local neuf.
func _check_replays(hosts: Array[SimDisplay]) -> void:
	var base := ProjectSettings.globalize_path("user://room_udp_8_replays_%d" % OS.get_process_id())
	for slot in PLAYERS:
		var dir := "%s/j%d" % [base, slot + 1]
		var sim := hosts[slot]
		# F5 comme `main.gd` : le replay, puis le relevé qui prend son nom.
		sim.configure_report(dir, "")
		var saved := sim.save_recording(dir)
		_check(saved["ok"], "host %d: F5 writes: %s" % [slot, saved["message"]])
		var report := sim.write_report(saved["path"])
		_check(report["ok"] and FileAccess.file_exists(report["path"])
				and report["path"].get_base_dir() == saved["path"].get_base_dir(),
				"host %d: the counters are written beside it: %s" % [slot, report["message"]])
		_check(sim.file_matches_recording(saved["path"]), "host %d: the file is the recording" % slot)
		_check(sim.recorded_steps() == sim.online_confirmed_steps()
				and sim.recorded_steps() >= TARGET_STEPS, "host %d: confirmed steps only (%d of %d)"
				% [slot, sim.recorded_steps(), sim.step_count()])
		var check := sim.check_replay_file(saved["path"])
		_check(check["identical"], "host %d: replay-check: %s" % [slot, check["text"]])
		_check(not sim.toggle_playback(dir)["ok"], "host %d: no playback during the game" % slot)
		var local := SimDisplay.new()
		_check(local.start(1, 1, 0) and local.toggle_playback(dir)["ok"], "host %d: F6 opens it" % slot)
		_check(local.is_playing_back() and local.game_id() == 2 and local.player_count() == PLAYERS,
				"host %d: F6 plays the Last Stand of 8 back" % slot)
		for frame in 2000:
			if not local.is_playing_back():
				break
			local.update(STEP * 5.0, null)
		_check(not local.is_playing_back() and local.failure_message() == "",
				"host %d: the playback reaches its end" % slot)
		for name in DirAccess.get_files_at(dir):
			DirAccess.remove_absolute(dir + "/" + name)
		DirAccess.remove_absolute(dir)
	DirAccess.remove_absolute(base)


## Chaque hôte écrit son relevé dans un dossier temporaire ; on le relit.
func _check_reports(hosts: Array[SimDisplay]) -> void:
	var dir := ProjectSettings.globalize_path("user://room_udp_8_reports_%d" % OS.get_process_id())
	DirAccess.make_dir_recursive_absolute(dir)
	for slot in PLAYERS:
		var file := "%s/report-j%d.txt" % [dir, slot + 1]
		hosts[slot].configure_report(dir, file)
		var result: Dictionary = hosts[slot].write_report("")
		_check(result["ok"] and result["path"] == file, "host %d writes its report: %s" % [slot, result["message"]])
	var names := DirAccess.get_files_at(dir)
	_check(names.size() == PLAYERS, "eight report files (%d)" % names.size())
	var address := RegEx.create_from_string("\\d+\\.\\d+\\.\\d+\\.\\d+")
	var long_number := RegEx.create_from_string("\\d{15,}")
	for slot in PLAYERS:
		var path := "%s/report-j%d.txt" % [dir, slot + 1]
		var text := FileAccess.get_file_as_string(path)
		var lines := text.split("\n", false)
		var values := {}
		var peers_seen := {}
		for line in lines:
			var parts := line.split(" ", false, 1)
			_check(parts.size() == 2, "host %d: a line reads 'name value': %s" % [slot, line])
			if parts.size() == 2:
				values[parts[0]] = parts[1]
				if parts[0].begins_with("peer") and parts[0].ends_with(".sent"):
					peers_seen[parts[0]] = true
		_check(values.get("game", "") == "last_stand", "host %d: game" % slot)
		_check(values.get("state", "") == "running", "host %d: state %s" % [slot, values.get("state", "?")])
		_check(values.get("players", "") == "8", "host %d: 8 players" % slot)
		_check(values.get("local_slot", "") == str(slot), "host %d: local slot" % slot)
		_check(int(values.get("confirmed_steps", "0")) >= TARGET_STEPS, "host %d: confirmed steps" % slot)
		for name in ["skipped_steps", "dropped_steps"]:
			_check(values.get(name, "").is_valid_int(), "host %d: %s is counted" % [slot, name])
		_check(int(values.get("new_steps", "0")) >= TARGET_STEPS, "host %d: new steps" % slot)
		_check(peers_seen.size() == PLAYERS - 1, "host %d: 7 peers (%d)" % [slot, peers_seen.size()])
		_check(not peers_seen.has("peer%d.sent" % slot), "host %d: not its own slot among the peers" % slot)
		_check(address.search(text) == null and long_number.search(text) == null and not ("127.0.0.1" in text),
				"host %d: no address nor identifier in the report" % slot)
	for name in names:
		DirAccess.remove_absolute(dir + "/" + name)
	DirAccess.remove_absolute(dir)

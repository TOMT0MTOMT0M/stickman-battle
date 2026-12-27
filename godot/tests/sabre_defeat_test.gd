extends SceneTree
## Le perdant d'un match de Sabre tombe à genoux, son épée à terre (spec 011). Sans affichage : on
## relit ce que le pont donne à dessiner.
##
## 1. Match local joué jusqu'au bout : garde pendant tout le match, puis le perdant s'affaisse, le
##    gagnant reste debout, l'épée levée. Le replay donne les mêmes images. F4 remet la garde.
## 2. Match en UDP à 2 hôtes dans ce processus (127.0.0.1), avec des rollbacks : les deux écrans
##    montrent le même perdant, et une fois commencée la chute ne revient jamais en arrière.
##
## Borné en images (MAX_FRAMES), jamais en durée.
## Lancer : godot --headless --path godot --script res://tests/sabre_defeat_test.gd

const STEP := 1.0 / 60.0
const MAX_FRAMES := 30000
## Images regardées après la fin du match : le délai et la chute, avec de la marge.
const AFTER := 90
const LOSER := 1

var failures := 0
var sections_done := 0


func _init() -> void:
	await process_frame
	_local_match()
	await _online_match()
	_check(sections_done == 2, "every part of the test ran to its end (%d of 2)" % sections_done)
	if failures == 0:
		print("sabre defeat ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


func _ended(sim: SimDisplay) -> bool:
	return "GAGNE" in str(sim.sabre_hud()["banner"])


## Le haut de la tête dessinée, en px au-dessus des pieds.
func _height(sim: SimDisplay, slot: int) -> float:
	var skeleton := sim.player_skeleton(slot)
	return sim.player_feet_px(slot).y - skeleton["head"].y + skeleton["head_radius"]


## La pointe de l'épée, en px au-dessus des pieds.
func _tip(sim: SimDisplay, slot: int) -> float:
	return sim.player_feet_px(slot).y - sim.player_skeleton(slot)["blade"][1].y


## J1 va au contact et frappe toutes les 30 images ; J2 ne fait rien.
func _attack(sim: SimDisplay, frame: int) -> void:
	var gap := sim.player_feet_px(1).x - sim.player_feet_px(0).x
	var near := absf(gap) <= 60.0
	sim.test_set_input(0 if near else int(signf(gap)), 0, 0, 0)
	sim.test_set_action(2 if near and frame % 30 == 0 else 0)


func _loser_is_down(sim: SimDisplay, what: String) -> void:
	_check(_height(sim, LOSER) < 65.0, "%s: the loser is on his knees (%f)" % [what, _height(sim, LOSER)])
	_check(_tip(sim, LOSER) < 5.0, "%s: his sword is on the ground (%f)" % [what, _tip(sim, LOSER)])
	_check(_height(sim, 0) > 90.0, "%s: the winner stands (%f)" % [what, _height(sim, 0)])
	_check(_tip(sim, 0) > 60.0, "%s: the winner keeps his sword up (%f)" % [what, _tip(sim, 0)])


# --- 1. en local, en relecture, et après F4 ---

func _local_match() -> void:
	var sim := SimDisplay.new()
	sim.toggle_sabre()
	var on_guard := true
	for frame in MAX_FRAMES:
		_attack(sim, frame)
		sim.update(STEP, null)
		if _ended(sim):
			break
		on_guard = on_guard and _height(sim, LOSER) > 80.0 and _tip(sim, LOSER) > 40.0
	_check(_ended(sim), "the local match ends")
	_check(on_guard, "a lost round is not a lost match: the guard stays")
	_check(_height(sim, LOSER) > 80.0, "the loser does not fall at once")
	# Ce que chaque pas montre, pour le comparer à la relecture.
	var shown := {}
	for i in AFTER:
		shown[sim.step_count()] = var_to_str(sim.player_skeleton(LOSER))
		sim.update(STEP, null)
	_loser_is_down(sim, "local")

	var dir := ProjectSettings.globalize_path("user://sabre_defeat_%d" % OS.get_process_id())
	var saved := sim.save_recording(dir)
	_check(saved["ok"], "the replay is written: %s" % saved["message"])
	var replay := SimDisplay.new()
	_check(replay.start(1, 1, 0) and replay.toggle_playback(dir)["ok"], "the replay opens")
	var compared := 0
	for i in MAX_FRAMES:
		if not replay.is_playing_back() or compared == AFTER:
			break
		var step := replay.step_count()
		if shown.has(step):
			compared += 1
			_check(var_to_str(replay.player_skeleton(LOSER)) == shown[step],
					"the replay shows the same loser at step %d" % step)
		replay.update(STEP, null)
	_check(compared >= AFTER - 1, "the replay shows the end of the match (%d steps)" % compared)
	for name in DirAccess.get_files_at(dir):
		DirAccess.remove_absolute(dir.path_join(name))
	DirAccess.remove_absolute(dir)

	# F4 deux fois : le bac à sable, puis un Sabre neuf.
	sim.toggle_sabre()
	sim.toggle_sabre()
	for i in 10:
		sim.test_set_input(0, 0, 0, 0)
		sim.update(STEP, null)
		_check(_height(sim, LOSER) > 90.0 and _tip(sim, LOSER) > 60.0, "a new match starts on guard")
	sections_done += 1


# --- 2. en ligne ---

## Un port sondé peut avoir été repris entre-temps : au plus 5 essais, avec de nouveaux ports.
func _launch() -> Array[SimDisplay]:
	var hosts: Array[SimDisplay] = []
	for attempt in 5:
		var probes := [PacketPeerUDP.new(), PacketPeerUDP.new()]
		var addrs := PackedStringArray()
		for probe in probes:
			probe.bind(0, "127.0.0.1")
			addrs.append("127.0.0.1:%d" % probe.get_local_port())
		for probe in probes:
			probe.close()
		hosts.clear()
		for slot in 2:
			var sim := SimDisplay.new()
			var result := sim.start_duel_udp(str(slot), addrs[slot], addrs[1 - slot])
			if not result["ok"]:
				print("launch of host %d refused: %s" % [slot, result["message"]])
				break
			hosts.append(sim)
		if hosts.size() == 2:
			return hosts
	_check(false, "two hosts launch")
	return []


func _online_match() -> void:
	var hosts := _launch()
	if hosts.is_empty():
		return
	var ended_at := -1
	var last := [INF, INF]
	for frame in MAX_FRAMES:
		_attack(hosts[0], frame)
		hosts[0].update(STEP, null)
		# J2 va et vient sans frapper, et n'avance par moments qu'une image sur deux : J1 prédit
		# mal ses entrées, c'est ce qui provoque des rollbacks sur la boucle locale.
		hosts[1].test_set_input(1 if frame % 14 < 7 else -1, 0, 0, 0)
		if frame % 60 < 30 or frame % 2 == 0:
			hosts[1].update(STEP, null)
		if frame % 8 == 0 or hosts[0].online_status() != "running":
			await process_frame
		for slot in 2:
			var sim := hosts[slot]
			if not _ended(sim):
				last[slot] = INF
				continue
			var height := _height(sim, LOSER)
			if height < 80.0 or last[slot] < 80.0:
				_check(height <= last[slot] + 0.01, "host %d: the fall never goes back (%f after %f)"
						% [slot, height, last[slot]])
			last[slot] = height
		if ended_at < 0 and _ended(hosts[0]) and _ended(hosts[1]):
			ended_at = frame
		if ended_at >= 0 and frame > ended_at + 2 * AFTER:
			break
	print("steps simulated again: %d" % (hosts[0].online_replayed_total() + hosts[1].online_replayed_total()))
	_check(ended_at >= 0, "the online match ends on both hosts")
	_check(hosts[0].online_replayed_total() + hosts[1].online_replayed_total() > 0,
			"the match had rollbacks")
	for slot in 2:
		_loser_is_down(hosts[slot], "host %d" % slot)
	sections_done += 1

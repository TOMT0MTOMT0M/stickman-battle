extends SceneTree
## Le perdant d'un match de Sabre tombe à genoux, son épée à terre (spec 011). Sans affichage : on
## relit ce que le pont donne à dessiner.
##
## 1. Match local joué jusqu'au bout : garde pendant tout le match, puis le perdant s'affaisse, le
##    gagnant reste debout, l'épée levée. Le replay donne les mêmes images. F4 remet la garde.
## 2. Match en UDP à 2 hôtes dans ce processus (127.0.0.1), avec des rollbacks avant, pendant et
##    juste après la fin : les deux écrans montrent le même perdant, et une fois commencée la
##    chute ne revient jamais en arrière.
## 3. Même chose, le perdant battu en l'air, collé au mur : il retombe au sol, sans poussière
##    murale, et son épée finit dans l'arène.
## 4. En local, le gagnant arrêté en plein saut puis en pleine course : il finit debout au sol, sans
##    bruit de pas après la fin. Au contact, le perdant s'écarte du gagnant, à l'écran seulement.
##
## Borné en images (MAX_FRAMES), jamais en durée.
## Lancer : godot --headless --path godot --script res://tests/sabre_defeat_test.gd

const UdpPorts := preload("res://tests/udp_ports.gd")

const STEP := 1.0 / 60.0
const MAX_FRAMES := 10000
## Images regardées après la fin du match : le délai et la chute, avec de la marge.
const AFTER := 90
const LOSER := 1

var failures := 0
var sections_done := 0
var _ports := UdpPorts.new()


func _init() -> void:
	await process_frame
	_local_match()
	await _online_match()
	await _beaten_on_the_wall()
	_winner_at_rest("jump", 4)
	_winner_at_rest("run", 0)
	_check(sections_done == 5, "every part of the test ran to its end (%d of 5)" % sections_done)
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
	_check(sim.draw_order() == PackedInt64Array([0, 1]), "the order changes with the pose, not before")
	# Ce que chaque pas montre, pour le comparer à la relecture.
	var shown := {}
	for i in AFTER:
		shown[sim.step_count()] = var_to_str(sim.player_skeleton(LOSER))
		sim.update(STEP, null)
	_loser_is_down(sim, "local")
	_check(sim.draw_order() == PackedInt64Array([1, 0]), "the winner is drawn in front")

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

func _launch() -> Array[SimDisplay]:
	var hosts: Array[SimDisplay] = []
	var ports := _ports.take(2)
	for slot in 2:
		var sim := SimDisplay.new()
		var result := sim.start_duel_udp(str(slot), "127.0.0.1:%d" % ports[slot],
				"127.0.0.1:%d" % ports[1 - slot])
		_check(result["ok"], "host %d launches: %s" % [slot, result["message"]])
		if not result["ok"]:
			return []
		hosts.append(sim)
	return hosts


func _online_match() -> void:
	var hosts := _launch()
	if hosts.is_empty():
		return
	var ended_at := -1
	var last := [INF, INF]
	# Pas rejoués par J1, image par image : il en faut juste avant et juste après la fin.
	var replayed: Array[int] = []
	for frame in MAX_FRAMES:
		_attack(hosts[0], frame)
		hosts[0].update(STEP, null)
		# J2 va et vient sans frapper, et n'avance par moments qu'une image sur deux : J1 prédit
		# mal ses entrées, c'est ce qui provoque des rollbacks sur la boucle locale. Toute la
		# dernière manche se joue ainsi : la fin du match est d'abord une prédiction de J1.
		hosts[1].test_set_input(1 if frame % 14 < 7 else -1, 0, 0, 0)
		var last_round: bool = hosts[0].sabre_hud()["score_0"] >= 2
		if frame % 2 == 0 or (frame % 60 < 30 and not last_round):
			hosts[1].update(STEP, null)
		if frame % 8 == 0 or hosts[0].online_status() != "running":
			await process_frame
		replayed.append(hosts[0].online_replayed_total())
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
		if ended_at < 0 and _ended(hosts[0]):
			ended_at = frame
		if ended_at >= 0 and frame > ended_at + 3 * AFTER:
			break
	_check(ended_at >= 0, "the online match ends")
	if ended_at >= 0:
		var before := replayed[ended_at - 1] - replayed[ended_at - 20]
		var after := replayed[ended_at + 20] - replayed[ended_at]
		print("steps simulated again around the end: %d before, %d after" % [before, after])
		_check(before > 0 and after > 0, "rollbacks around the end (%d, %d)" % [before, after])
	for slot in 2:
		_loser_is_down(hosts[slot], "host %d" % slot)
	sections_done += 1


# --- 3. battu en l'air, contre un mur ---

func _beaten_on_the_wall() -> void:
	var hosts := _launch()
	if hosts.is_empty():
		return
	var wall_slide := -1
	var ended_at := -1
	var strike := 0
	var falling := 0
	var floor_y := hosts[0].player_feet_px(LOSER).y
	for frame in MAX_FRAMES:
		var height := floor_y - hosts[0].player_feet_px(LOSER).y
		var pose: String = SimDisplay.pose_name(hosts[0].player_pose(LOSER))
		# J2 court au mur de droite, saute, et glisse contre lui ; J1 le rejoint et ne frappe que
		# pendant cette glissade.
		hosts[1].test_set_input(1, 0, 2 if height < 1.0 and frame % 20 == 0 else 1, 0)
		var gap := hosts[0].player_feet_px(LOSER).x - hosts[0].player_feet_px(0).x
		hosts[0].test_set_input(0 if absf(gap) <= 60.0 else int(signf(gap)), 0, 0, 0)
		strike -= 1
		if strike <= 0 and absf(gap) <= 60.0 and pose == "WallSlide":
			strike = 30
		hosts[0].test_set_action(2 if strike == 30 else 0)
		for sim in hosts:
			sim.update(STEP, null)
		if frame % 8 == 0 or hosts[0].online_status() != "running":
			await process_frame
		if ended_at < 0 and _ended(hosts[0]) and _ended(hosts[1]):
			ended_at = frame
			for slot in 2:
				var sim := hosts[slot]
				print("beaten %s, %d px up" % [SimDisplay.pose_name(sim.player_pose(LOSER)),
						floor_y - sim.player_feet_px(LOSER).y])
				_check(SimDisplay.pose_name(sim.player_pose(LOSER)) == "WallSlide"
						and floor_y - sim.player_feet_px(LOSER).y > 5.0,
						"host %d: the loser is beaten on the wall, in the air" % slot)
				_check(not sim.player_wall_dust(LOSER).is_empty(), "host %d: dust at first" % slot)
		for sim in hosts:
			# Il a quitté le mur, à l'écran : la poussière ne tombe pas avec lui.
			if sim.player_feet_px(LOSER).y > sim.player_box_px(LOSER).end.y + 0.5 and _ended(sim):
				falling += 1
				_check(sim.player_wall_dust(LOSER).is_empty(), "no dust while he falls")
		if ended_at >= 0 and frame > ended_at + 2 * AFTER:
			break
	_check(ended_at >= 0, "the match on the wall ends")
	_check(falling > 0, "he falls from the wall")
	for slot in 2:
		var sim := hosts[slot]
		_check(is_equal_approx(sim.player_feet_px(LOSER).y, floor_y),
				"host %d: the loser is back on the ground (%f)" % [slot, sim.player_feet_px(LOSER).y])
		_check(floor_y - sim.player_box_px(LOSER).end.y > 5.0, "host %d: on screen only" % slot)
		_check(sim.player_wall_dust(LOSER).is_empty(), "host %d: no dust on the ground" % slot)
		_loser_is_down(sim, "host %d, on the wall" % slot)
		for q: Vector2 in sim.player_skeleton(LOSER)["blade"]:
			for solid in sim.solids_px():
				_check(not solid.has_point(q), "host %d: the sword %s in the wall %s" % [slot, q, solid])
	sections_done += 1


# --- 4. le gagnant en l'air ou en pleine course ---

## `beat` : l'image, sur trente, où le coup part.
func _winner_at_rest(how: String, beat: int) -> void:
	var sim := SimDisplay.new()
	sim.toggle_sabre()
	var floor_y := sim.player_feet_px(0).y
	var footsteps := 0
	for frame in MAX_FRAMES:
		var gap := sim.player_feet_px(1).x - sim.player_feet_px(0).x
		var near := absf(gap) <= 60.0
		# Le saut part trois images avant le coup, touche tenue.
		var jump := 0
		if how == "jump" and near and frame % 30 >= 1 and frame % 30 <= 14:
			jump = 2 if frame % 30 == 1 else 1
		sim.test_set_input(0 if near and how == "jump" else int(signf(gap)), 0, jump, 0)
		sim.test_set_action(2 if near and frame % 30 == beat else 0)
		sim.update(STEP, null)
		footsteps += int(sim.take_footstep_sound(0))
		if _ended(sim):
			break
	_check(_ended(sim), "%s: the match ends" % how)
	var pose: String = SimDisplay.pose_name(sim.player_pose(0))
	var up := floor_y - sim.player_feet_px(0).y
	print("winner stopped in %s, %d px up, %d px away" % [pose, up,
			absf(sim.player_feet_px(1).x - sim.player_feet_px(0).x)])
	if how == "jump":
		_check(up > 5.0, "the winner is stopped in the air (%f)" % up)
	else:
		_check(pose == "Run" and footsteps > 0, "the winner is stopped in a run (%s)" % pose)
	for i in AFTER:
		sim.update(STEP, null)
		_check(not sim.take_footstep_sound(0), "%s: no footstep after the end (frame %d)" % [how, i])
	_loser_is_down(sim, how)
	_check(is_equal_approx(sim.player_feet_px(0).y, floor_y), "%s: the winner is on the ground" % how)
	# Au repos : la même garde qu'au début d'un match, aux respirations près.
	var fresh := SimDisplay.new()
	fresh.toggle_sabre()
	fresh.update(STEP, null)
	for foot in 2:
		var stands: Vector2 = _foot(sim, 0, foot)
		var guard: Vector2 = _foot(fresh, 0, foot)
		_check(absf(absf(stands.x) - absf(guard.x)) < 3.0 and absf(stands.y - guard.y) < 3.0,
				"%s: the winner stands on both feet (%s, %s on guard)" % [how, stands, guard])
	# L'écart, à l'écran seulement.
	var body := sim.player_box_px(LOSER)
	var dx := body.get_center().x - sim.player_box_px(0).get_center().x
	var shift := sim.player_feet_px(LOSER).x - body.get_center().x
	if how == "run":
		_check(absf(dx) < 24.0 and shift * signf(dx) > 0.5,
				"the loser steps aside from the runner (%f, %f px away)" % [shift, dx])
	sections_done += 1


## La cheville dessinée, depuis les pieds du joueur.
func _foot(sim: SimDisplay, slot: int, leg: int) -> Vector2:
	var sk := sim.player_skeleton(slot)
	var line: PackedVector2Array = sk["far"][1] if leg == 0 else sk["near"][0]
	return line[2] - sim.player_feet_px(slot)

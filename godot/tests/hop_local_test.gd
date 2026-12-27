extends SceneTree
## Spec 017, tâche 6 et critère 14 : Hop jouable seul. F10 lance une partie neuve (`--hop=<n>`
## joueurs, 1 par défaut), F10 encore la recommence, F4 et F8 en sortent, F2 est refusé. Un laser
## bas est sauté, une herse passée baissé, une élimination vue : éclatement, temps, pas qui
## continuent. Sons : saut, atterrissage, glissade (en se déplaçant seulement), élimination ; rien
## pour un passage. Lancé aussi avec `-- --hop=8` et `-- --hop=9` (refusé) : godot-smoke.sh. Rien
## n'est calculé ici : tout est lu dans SimDisplay.

const STEP := 1.0 / 60.0
const HopPilot := preload("res://tests/hop_pilot.gd")
const Launch := preload("res://launch.gd")

var _failed := false
var _main: Node
var _sim: SimDisplay


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("hop local test failed: ", what)
		_failed = true


func _key(code: Key) -> void:
	for down in [true, false]:
		var ev := InputEventKey.new()
		ev.physical_keycode = code
		ev.keycode = code
		ev.pressed = down
		Input.parse_input_event(ev)
		Input.flush_buffered_events()


func _frame() -> void:
	_main._process(STEP)
	await process_frame


## Nombre de traits du laser qui est dans le plan (1 bas, 3 herse), 0 sans passage.
func _passing() -> int:
	for half: Dictionary in _sim.hop_scene()["halves"]:
		if half["fill"] >= 1.0:
			return half["bars"].size()
	return 0


## Joue avec le pilote jusqu'à ce que `until` soit vrai (`limit` pas au plus).
func _play(until: Callable, limit: int, walk := 0, crouch := true) -> bool:
	var pilot := HopPilot.new(_sim)
	for i in limit:
		if until.call():
			return true
		pilot.act(walk, crouch)
		await _frame()
	return until.call()


func _run() -> void:
	await process_frame
	_main = load("res://main.tscn").instantiate()
	root.add_child(_main)
	await process_frame
	_main.set_process(false)
	_sim = _main._sim
	var args := OS.get_cmdline_user_args()
	if "--hop=9" in args:
		_check(_main._refused and "de 1 à 8" in _main._error_label.text and _sim.game_id() == 0,
				"9 players are refused: %s" % _main._error_label.text)
	elif "--hop=8" in args:
		await _eight()
	else:
		await _alone()
	_main.silence()
	_main.queue_free()
	for i in 30:
		await process_frame
	if _failed:
		quit(1)
	else:
		print("hop local ok ", args)
		quit(0)


## Les calques de Hop ne montrent rien dans les autres jeux.
func _nothing_of_hop(what: String) -> void:
	_check(_sim.hop_scene().is_empty() and _sim.hop_hud().is_empty() and _main._hop.is_empty()
			and _main._hop_hud.hud.is_empty() and not _main._hop_front.visible
			and not _main._hop_others.visible, "%s: nothing of Hop is left" % what)
	_check(_sim.player_alpha(0) == 1.0, "%s: opaque players" % what)


func _alone() -> void:
	_nothing_of_hop("sandbox")
	_key(KEY_F10)
	_check(_sim.game_id() == 4 and _sim.player_count() == 1, "F10 starts Hop alone")
	_check("Hop en solo" in _main._notice_label.text, "a message says so: %s" % _main._notice_label.text)
	_check(_main._frame.size == Vector2(1417, 797)
			and _main._camera.position.is_equal_approx(_main._frame.get_center()), "the frame, fixed")
	_check(_main._hop_front.visible and not _main._hop_others.visible, "nobody else to draw")
	await _frame()
	_check(not _main._hop.is_empty() and _main._hop_hud.hud["survivors"] == -1, "the hud of a solo")

	# Un laser bas : sauté par le pilote, le contour, puis 30 %, puis plein.
	var fills := {}
	var low := func() -> bool:
		for half: Dictionary in _sim.hop_scene()["halves"]:
			fills[snappedf(half["fill"], 0.01)] = true
		return _passing() == 1
	_check(await _play(low, 400), "a low laser passes")
	_check(fills.has(0.0) and fills.has(0.3) and fills.has(1.0), "the three fills: %s" % fills)
	_check(_sim.player_drawn(0) and _main._jump_sounds_played == 1, "the player jumped over it, one sound")
	_check(await _play(func(): return _main._landing_sounds_played >= 1, 60), "the landing is heard")
	_check(_main._landing_sounds_played == 1, "once")

	# Glissade : un son en courant, aucun à l'arrêt.
	_sim.test_set_input(0, 1, 0, 0)
	for i in 10:
		await _frame()
	_check(_sim.pose_name(_sim.player_pose(0)) == "Slide" and not _main.launches.has(&"glissade")
			and _main._sounds.played[&"glissade"] == 0, "crouching in place makes no sound")
	# Un pas debout, puis la course entre deux passages.
	_check(await _play(func(): return _passing() == 1, 400), "the next low laser")
	_check(await _play(func(): return _main._landing_sounds_played >= 2, 60), "back on the ground")
	_sim.test_set_input(1, 0, 0, 0)
	for i in 14:
		await _frame()
	_sim.test_set_input(1, 1, 0, 0)
	for i in 4:
		await _frame()
	_check(_main._sounds.played[&"glissade"] == 1, "a slide on the move has its sound: %s"
			% _main._sounds.played[&"glissade"])

	# Une herse, passée baissé.
	_check(await _play(func(): return _passing() == 3, 3000), "a high laser passes")
	for i in 6:
		await _frame()
	_check(_sim.player_drawn(0), "the player went under it")
	for key in [&"dash", &"elimination", &"ding", &"refus", &"touche"]:
		_check(not _main.launches.has(key), "no %s sound: %s" % [key, _main.launches])
	_check(_main._sounds.played[&"pas"] == 0 and _main._sounds.played[&"victoire"] == 0
			and _main._sounds.played[&"retrecissement"] == 0, "no other sound: %s" % _main._sounds.played)

	# F2 ne touche à rien, F5 et F6 passent par le replay du jeu 4.
	_key(KEY_F2)
	_check(_sim.game_id() == 4 and "Hop" in _main._notice_label.text, "F2 is refused")

	# L'élimination : debout, sans rien faire.
	_sim.test_set_input(0, 0, 0, 0)
	for i in 400:
		if not _sim.player_drawn(0):
			break
		await _frame()
	_check(not _sim.player_drawn(0) and not _sim.player_burst(0).is_empty(), "the player bursts")
	var hud := _sim.hop_hud()
	_check(hud["over"] and not str(hud["time"]).is_empty() and hud["ranking"].is_empty(),
			"alone, the result is the time: %s" % hud)
	var fell_at := _sim.step_count()
	var scene := _sim.hop_scene()
	for i in 40:
		await _frame()
	_check(_sim.step_count() >= fell_at + 35 and _sim.player_burst(0).is_empty(),
			"the steps go on and the burst ends")
	_check(_sim.hop_hud() == hud and _sim.hop_scene()["halves"].size() == scene["halves"].size()
			and _passing() != 0, "time and lasers stay those of the end")
	_check(_main._elimination_sounds_played == 1 and _main._sounds.played[&"voice:ko"] == 0
			and _main._sounds.played[&"victoire"] == 0, "one elimination sound, no K.O., no victory")

	# F10 : la même partie, neuve.
	_key(KEY_F10)
	await _frame()
	_check(_sim.game_id() == 4 and _sim.step_count() <= 2 and _sim.player_drawn(0), "F10 starts again")

	# F4 : un Sabre, puis F10 et F8 : un Last Stand.
	_key(KEY_F4)
	await _frame()
	_check(_sim.game_id() == 1, "F4 leaves Hop")
	_nothing_of_hop("sabre")
	_key(KEY_F10)
	_key(KEY_F8)
	await _frame()
	_check(_sim.game_id() == 2, "F8 leaves Hop")
	_nothing_of_hop("last stand")

	# Le nombre de joueurs vient de `--hop=<n>` ; hors de 1 à 8, rien ne démarre.
	_check(Launch.hop_players(PackedStringArray(["--hop=5"])) == 5
			and Launch.hop_players(PackedStringArray(["--hop"])) == 1
			and Launch.hop_players(PackedStringArray(["--hop=x"])) == -1, "the number of players")
	for bad in [0, 9, -1]:
		var refused := Launch.hop_local(_sim, bad)
		_check(not refused["ok"] and "1 à 8" in refused["message"] and _sim.game_id() == 2,
				"%d players: %s" % [bad, refused])
	_check(not Launch.hop_local(_sim, 1, true)["ok"], "refused with an online game")
	await _replay()


## F5 puis F6 : la relecture montre Hop, tous les joueurs pleins et aucun repère de joueur local.
func _replay() -> void:
	var dir := ProjectSettings.globalize_path("user://test-hop-local")
	_main.replay_dir = dir
	# D'un joueur à trois : les calques se dessinent dès la première image, sans erreur.
	for players in [1, 3]:
		Launch.hop_local(_sim, players)
		_main._after_new_game()
		_check(_main._drawn_pose.size() == players, "the layers can draw %d players at once" % players)
		await _frame()
	_sim.test_set_input(0, 0, 0, 0)
	for i in 30:
		await _frame()
	_check(_sim.player_alpha(0) == 1.0 and is_equal_approx(_sim.player_alpha(2), 0.6), "others are lighter")
	_key(KEY_F5)
	_check(_main._last_save.get("ok", false) and _sim.check_replay_file(_main._last_save["path"])["identical"],
			"F5 writes a replay that passes the check")
	_key(KEY_F6)
	await _frame()
	_check(_sim.is_playing_back() and _sim.game_id() == 4 and _sim.player_alpha(2) == 1.0
			and not _main._hop_others.visible and _sim.hop_hud()["you"] == -1, "F6 plays Hop back")
	_key(KEY_F10)
	_check(_sim.is_playing_back() and "F10" in _main._notice_label.text, "F10 is ignored in a playback")
	_key(KEY_F6)
	for file in DirAccess.get_files_at(dir):
		DirAccess.remove_absolute(dir.path_join(file))
	DirAccess.remove_absolute(dir)


## `--hop=8`, lu par le vrai `_ready` : sept joueurs immobiles tombent au premier laser, le pilote
## gagne après la clôture.
func _eight() -> void:
	_check(_sim.game_id() == 4 and _sim.player_count() == 8, "--hop=8 starts Hop with 8 players")
	_check(_main._hop_others.visible and is_equal_approx(_main._hop_others.self_modulate.a, 0.6),
			"the seven others are drawn at 60 percent")
	_check(_sim.hop_hud()["survivors"] == 8, "eight players left")
	_check(await _play(func(): return not _sim.player_drawn(1), 400), "the others fall")
	var bursting := range(8).filter(func(slot): return not _sim.player_burst(slot).is_empty())
	_check(bursting == [1, 2, 3, 4, 5, 6, 7] and _sim.player_drawn(0), "seven bursts: %s" % [bursting])
	_check(_main._elimination_sounds_played == 1, "seven falls at the same step, one sound")
	var hud := _sim.hop_hud()
	_check(hud["survivors"] == 1 and not hud["over"] and hud["winner"] == -1, "the closing: %s" % hud)
	_check(await _play(func(): return _sim.hop_hud()["over"], 60), "the round ends")
	hud = _sim.hop_hud()
	_check(hud["winner"] == 0 and hud["ranking"].size() == 8 and hud["you"] == 0, "the result: %s" % hud)
	await _frame()
	_check(_main._sounds.played[&"victoire"] == 1 and _main._sounds.played[&"voice:victoire"] == 1,
			"the victory is heard once")
	for i in 30:
		await _frame()
	_check(_main._sounds.played[&"victoire"] == 1 and _main._sounds.played[&"voice:mort_subite"] == 0,
			"and only once")
	# F10 garde les 8 joueurs. Personne ne saute : égalité, sans victoire.
	_key(KEY_F10)
	_check(_sim.player_count() == 8 and _sim.step_count() == 0, "F10 starts again with 8")
	_sim.test_set_input(0, 0, 0, 0)
	for i in 300:
		await _frame()
	hud = _sim.hop_hud()
	_check(hud["draw"] and hud["winner"] == -1, "everybody falls at once: %s" % hud)
	_check(_main._sounds.played[&"victoire"] == 1, "a draw has no victory sound")
	_key(KEY_F4)
	await _frame()
	_check(_sim.game_id() == 1, "F4 leaves Hop")
	_nothing_of_hop("sabre")

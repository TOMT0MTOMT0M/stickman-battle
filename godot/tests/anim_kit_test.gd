extends SceneTree
## Kits d'animation (spec 004) : le kit souple est le défaut, F7 passe au suivant (souple, sec,
## lourd, souple) avec son nom en gris d'interface, `--anim-kit=` choisit au lancement et refuse un
## nom inconnu avec un message. Le choix est de l'affichage seulement : deux parties menées avec
## les mêmes entrées et deux kits différents ont la même simulation (pas, position, pose), et le
## dessin reste fini et dans la boîte à chaque image, y compris quand le kit change en cours de
## transition. La forme des transitions est testée en Rust (cargo test -p sb_godot).

const STEP := 1.0 / 60.0

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("anim kit test failed: ", what)
		_failed = true


func _key(code: Key) -> void:
	for down in [true, false]:
		var ev := InputEventKey.new()
		ev.physical_keycode = code
		ev.keycode = code
		ev.pressed = down
		Input.parse_input_event(ev)
		Input.flush_buffered_events()


func _frame(main: Node, delta: float = STEP) -> void:
	main._process(delta)
	await process_frame


## Vrai si tous les points du squelette sont des nombres finis.
func _finite(sk: Dictionary) -> bool:
	var points := PackedVector2Array([sk["head"]])
	for key in ["far", "body", "near"]:
		for line: PackedVector2Array in sk[key]:
			points.append_array(line)
	for q in points:
		if not (is_finite(q.x) and is_finite(q.y)):
			return false
	return true


## Mène `frames` images avec des entrées imposées (course, sauts, dashs) ; `switch_every` > 0 :
## change de kit toutes les `switch_every` images. Rend [pas, pieds, pose] à la fin.
func _drive(main: Node, frames: int, switch_every: int) -> Array:
	var sim: SimDisplay = main._sim
	for i in frames:
		var phase := i % 40
		sim.test_set_input(1, 0, 2 if phase == 10 else (1 if phase < 28 else 0),
				2 if i % 97 == 50 else 0)
		if switch_every > 0 and i % switch_every == 0:
			sim.next_anim_kit()
		await _frame(main, 1.5 * STEP)
		var sk := sim.player_skeleton(0)
		_check(_finite(sk), "frame %d: the skeleton is finite" % i)
	return [sim.step_count(), sim.player_feet_px(0), sim.player_pose(0)]


func _run() -> void:
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	main.set_process(false)
	main.silence()
	var sim: SimDisplay = main._sim

	_check(sim.anim_kit_name() == "souple", "the default kit is souple")
	# F7 : souple, sec, lourd, souple, avec le nom en gris d'interface.
	for expected in ["sec", "lourd", "souple"]:
		_key(KEY_F7)
		await process_frame
		_check(sim.anim_kit_name() == expected, "F7 gives %s, got %s" % [expected, sim.anim_kit_name()])
		_check(main._kit_label.visible and main._kit_label.text.contains(expected),
				"the kit name is shown: %s" % main._kit_label.text)
		_check(main._kit_label.get_theme_color("font_color").is_equal_approx(main.BODY_BOX),
				"the kit name is interface gray")
		_check(main._kit_until_ms - Time.get_ticks_msec() <= main.KIT_NOTICE_MS,
				"the kit name stays only a moment")

	# L'argument de lancement ; un nom inconnu est refusé, le kit reste.
	_check(sim.set_anim_kit("lourd") and sim.anim_kit_name() == "lourd", "set_anim_kit lourd")
	_check(not sim.set_anim_kit("rapide") and sim.anim_kit_name() == "lourd", "unknown kit refused")
	_check(not sim.set_anim_kit("") and sim.anim_kit_name() == "lourd", "empty kit refused")
	main._choose_anim_kit_from_arguments(PackedStringArray(["--anim-kit=sec"]))
	_check(sim.anim_kit_name() == "sec", "--anim-kit=sec")
	# F7 n'écrase pas un message de F5 ou F6 encore affiché.
	main._show_notice("Replay enregistré : test")
	_key(KEY_F7)
	await process_frame
	_check(main._notice_label.visible and main._notice_label.text == "Replay enregistré : test",
			"F7 keeps the F5/F6 message")
	sim.set_anim_kit("sec")
	main._choose_anim_kit_from_arguments(PackedStringArray(["--box"]))
	_check(sim.anim_kit_name() == "sec", "no argument, no change")
	main._choose_anim_kit_from_arguments(PackedStringArray(["--anim-kit=rapide"]))
	_check(sim.anim_kit_name() == "sec" and main._notice_label.text.contains("rapide"),
			"a bad name keeps the kit and says so")
	sim.set_anim_kit("souple")

	# Même simulation sous chaque kit, même en changeant de kit toutes les 7 images.
	var results := []
	for kit in ["souple", "sec", "lourd", "switching"]:
		var run: Node = load("res://main.tscn").instantiate()
		root.add_child(run)
		# Arrêtée avant son premier dessin (_ready la relance) : sinon une image réelle, de durée
		# quelconque, ferait avancer la partie d'un nombre de pas qui dépend de la machine.
		run.set_process(false)
		run.silence()
		await process_frame
		var run_sim: SimDisplay = run._sim
		run_sim.set_anim_kit("souple" if kit == "switching" else kit)
		results.append(await _drive(run, 400, 7 if kit == "switching" else 0))
		run.queue_free()
		await process_frame
	for r in results:
		_check(r == results[0], "the simulation does not depend on the kit: %s vs %s" % [r, results[0]])

	if _failed:
		quit(1)
	else:
		print("anim kit ok (%s)" % [results[0]])
		quit(0)

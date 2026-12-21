extends SceneTree
## Vérifie le lien entre le pont et la boucle de dessin, pas le dessin lui-même : la pose que
## main.gd lit en dessinant (`_drawn_pose`) est celle que SimDisplay expose, le squelette du pont
## pour cette pose (`player_skeleton`) est celui de `preview_skeleton` aux pieds affichés, le
## trait de recharge est centré sous les pieds et plein au départ, et les couleurs et le trait sont
## ceux du guide. Il ne regarde pas ce que StickmanDraw trace : le dessin est jugé sur les
## captures (godot/tools/pose_sheet.gd). Les formes sont testées en Rust (cargo test -p sb_godot).

var _failed := false


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("skeleton test failed: ", what)
		_failed = true


## Un pas de temps fixe de 1,5 pas : l'alpha varie, des pas sont simulés à chaque image.
func _frame(main: Node, delta: float) -> void:
	main._process(delta)
	await process_frame


func _run() -> void:
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	main.set_process(false)
	main.silence()
	var sim: SimDisplay = main._sim

	# Pose, âge et regard sont exposés ; hors partie ou hors joueurs, des valeurs neutres.
	_check(sim.player_pose(0) >= 0, "pose exposed for player 0")
	_check(sim.player_pose(1) == -1, "no pose for an unknown player")
	_check(sim.player_skeleton(1).is_empty(), "no skeleton for an unknown player")
	_check(SimDisplay.preview_skeleton(11, true, 0, -1, Vector2i.ZERO).is_empty(), "unknown pose refused")
	_check(SimDisplay.pose_name(0) == "Idle" and SimDisplay.pose_name(10) == "Ceiling", "pose names")

	# Couleurs : J1 cyan (ADR 0005), membres éloignés plus sombres et opaques.
	var color := SimDisplay.slot_color(0)
	_check(color.to_html(false).to_upper() == "22D3EE", "slot 0 is #22D3EE")
	var far := SimDisplay.slot_far_color(0)
	_check(far.a == 1.0 and far.r < color.r and far.g < color.g and far.b < color.b,
			"far limbs are darker and opaque")
	var stroke_1080 := SimDisplay.stroke_px() * SimDisplay.display_zoom()
	_check(stroke_1080 >= 4.0 and stroke_1080 <= 6.0, "stroke is 4 to 6 px in 1080p: %s" % stroke_1080)

	# Le trait de recharge est plein quand le dash est prêt (critère 37).
	_check(sim.player_dash_cooldown(0) == 0, "dash ready at start")
	_check(is_equal_approx(sim.player_recharge_fill(0), 1.0), "recharge bar full when ready")
	_check(sim.player_recharge_bar_px(0).size() == 2, "bar has two ends")
	_check(is_equal_approx(SimDisplay.recharge_fill_for(45), 0.5), "bar half full at 45 steps left")

	# Onze poses, chacune un squelette complet et différent des autres.
	var heads: Array[Vector2] = []
	var shapes: Array[PackedVector2Array] = []
	for pose in 11:
		var sk := SimDisplay.preview_skeleton(pose, true, 8, -1, Vector2i(1, 0))
		_check(not sk.is_empty(), "preview for pose %d" % pose)
		_check(sk["far"].size() == 2 and sk["body"].size() == 2 and sk["near"].size() == 2,
				"two limbs per list, pose %d" % pose)
		_check(is_equal_approx(sk["head_radius"] * 2.0 / 96.0, 0.18), "head is 18%% of the height, pose %d" % pose)
		heads.append(sk["head"])
		var all := PackedVector2Array([sk["head"]])
		for key in ["far", "body", "near"]:
			for line: PackedVector2Array in sk[key]:
				all.append_array(line)
		shapes.append(all)
	for i in 11:
		for j in range(i + 1, 11):
			_check(shapes[i] != shapes[j], "poses %d and %d draw differently" % [i, j])

	# Pas à pas : à chaque image, la pose dessinée est celle du pont, et le squelette dessiné
	# est celui du pont pour cette pose, aux pieds affichés (interpolés).
	var seen := {}
	for i in 400:
		# Entrée imposée (réservée aux tests) : on court à droite, on saute toutes les 40 images
		# (bouton tenu 18 images) et on dashe de temps en temps.
		var phase := i % 40
		sim.test_set_input(1, 0, 2 if phase == 10 else (1 if phase < 28 else 0),
				2 if i % 97 == 50 else 0)
		await _frame(main, 1.5 / 60.0)
		var pose := sim.player_pose(0)
		_check(main._drawn_pose.size() == 1 and main._drawn_pose[0] == pose,
				"frame %d: drawn pose %s == exposed pose %d" % [i, main._drawn_pose, pose])
		seen[pose] = true
		var feet := sim.player_feet_px(0)
		var drawn := sim.player_skeleton(0)
		var right := sim.player_draw_dir(0) > 0
		var preview := SimDisplay.preview_skeleton_wide(pose, right, sim.player_pose_age(0),
				sim.player_landed_age(0), sim.player_dash_dir(0))
		# Le dessin passe par le kit d'animation (souple par défaut) : une fois la transition finie
		# (12 pas dans la pose, ni étirement ni écrasement), il est exactement la pose clé du
		# pont ; pendant la transition, il reste près d'elle (au plus 40 px, jamais loin).
		var gap: float = (drawn["head"] - feet - preview["head"]).length()
		var landed := sim.player_landed_age(0)
		var settled := sim.player_pose_age(0) >= 12 and (landed < 0 or landed >= 7)
		if settled:
			_check(gap < 0.01, "frame %d: drawn head follows the exposed state (pose %d), gap %f"
					% [i, pose, gap])
		else:
			_check(gap < 40.0, "frame %d: drawn head stays near the key pose (pose %d), gap %f"
					% [i, pose, gap])
		var bar := sim.player_recharge_bar_px(0)
		_check(is_equal_approx((bar[0] + bar[1]).x / 2.0, feet.x), "bar centered under the feet")
		_check(bar[0].y > feet.y, "bar under the feet")
	_check(seen.size() >= 4, "the driven run shows at least four poses (saw %s)" % [seen.keys()])

	if _failed:
		quit(1)
	else:
		print("skeleton ok (poses seen: %s)" % [seen.keys()])
		quit(0)

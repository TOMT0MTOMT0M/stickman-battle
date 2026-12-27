extends SceneTree
## Dev tool (spec 016): pictures of the two new arenas with their decor, at the start and while
## they change, plus the two flat arenas. The game is the real scene, opened like `--arena=<name>`;
## idle players, the steps are played faster than real time. Only through the capture door
## (scripts/dev/CAPTURES.md):
##   bash scripts/dev/capture-fenetre.sh --taille 1920x1080 --duree 300 -- \
##       --script res://tools/capture_arenas.gd -- --out=<folder> [--only=<file,file>] [--suffix=<text>]
## `--exact`: the scene is drawn in a 1920x1080 viewport of its own; the title bar takes 19 px of a
## window that size on a 1080p screen. `--exact=1920x1200` or `--exact=2560x1080`: the same for a
## 16:10 or a wide screen. Without it, the picture is the window (other sizes).
## With `--cost=<seconds>`: no picture, nothing written: the mean time per frame of each arena of
## `--only`, at its step. Compare two runs on the same machine, one after the other.
## With --replay=<folder of a Last Stand replay on the roof>, one more picture, `toit-8-fin`:
## the end of that round (a second after the winner text).
## `band`, `jump-*` and `replay:<arena>` below are played by scripted inputs or a replay made on the
## spot. An unknown arena name after `replay:` fails.
## With --follow=<n>: after each picture, one more per step for the next n steps (`<file>-01`...).

const RoofJump := preload("res://tests/roof_jump.gd")
const StickmanDraw := preload("res://stickman_draw.gd")
const STEP := 1.0 / 60.0
## [file, arena, step of the picture]. Sabre: the walls start at step 1800 and take 600 steps.
## Last Stand: a shrink every 600 steps, announced 60 steps before; no roof after step 3000.
const SHOTS := [
	["corniches-depart", "ledges", 30],
	["corniches-murs-debut", "ledges", 1950],
	["corniches-murs-avances", "ledges", 2160],
	["corniches-murs-fermes", "ledges", 2460],
	["toit-8-depart", "hanging_roof", 30],
	["toit-8-annonce-avant-10s", "hanging_roof", 570],
	["toit-8-palier-20s", "hanging_roof", 1230],
	["toit-8-palier-30s", "hanging_roof", 1830],
	["toit-8-palier-40s", "hanging_roof", 2430],
	["toit-8-devant-decor", "hanging_roof_staged", 30],
	["toit-8-annonce-avant-50s", "hanging_roof", 2970],
	["toit-8-sans-toit", "hanging_roof", 3060],
	["plate-sabre", "flat_sabre", 30],
	["plate-last-stand-8", "flat_last_stand", 570],
	["relecture-corniches", "replay:ledges", 60],
	["relecture-sabre-plate", "replay:flat_sabre", 60],
	["relecture-toit", "replay:hanging_roof", 60],
	["relecture-last-stand-plate", "replay:flat_last_stand", 60],
	# J1 stands on an announced end of the platform, 50 steps after it is announced (10 s, 50 s).
	["toit-8-debout-10s", "hanging_roof", 590, "band"],
	["toit-8-debout-50s", "hanging_roof", 2990, "band"],
	["plate-8-debout-10s", "flat_last_stand", 590, "band"],
	["plate-8-debout-50s", "flat_last_stand", 2990, "band"],
	# J1 jumps twice from the middle of the roof: the head behind the top texts, then the highest.
	["toit-saut-textes", "hanging_roof", 0, "jump-texts"],
	["toit-saut-sommet", "hanging_roof", 0, "jump-top"],
	# The same top of the jump, with J8 and J6 put by the tool beside J1.
	["toit-saut-couleurs", "hanging_roof_top", 0, "jump-top"],
	# J1 walks off: four steps into its burst (more pictures with --follow).
	["toit-eclatement", "hanging_roof", 4, "burst"],
	# J1 walks off, the others stay: the ranking, a second after the end. Seven players, still two
	# columns: with eight, two idle players stay on the last stage for ever.
	["toit-7-classement", "hanging_roof_7", 60, "over"],
]

## Players put by the tool in front of the decor (`toit-8-devant-decor`): their real drawing, but
## no player of the game is there. [slot (1 blue, 2 violet), feet, state, facing right]: the head
## just under the roof, over a tassel, then in front of the far roof.
const STAGED := [
	[1, Vector2(784, 494), 0, true], [2, Vector2(892, 494), 0, false],
	[2, Vector2(690, 205), 7, true], [1, Vector2(990, 205), 7, false],
]


## Beside J1 at the top of its double jump, on the figures of the clock (`toit-saut-couleurs`).
const STAGED_TOP := [[7, Vector2(798, 22), 7, true], [5, Vector2(880, 22), 7, false]]


class Staged:
	extends Node2D
	var players := STAGED

	func _draw() -> void:
		for player: Array in players:
			draw_set_transform(player[1])
			StickmanDraw.draw_skeleton(self,
					SimDisplay.preview_last_stand_skeleton(player[2], 0, player[3], true, 0),
					SimDisplay.slot_color(player[0]), SimDisplay.slot_far_color(player[0]))


var _out := ""
var _viewport: SubViewport


func _init() -> void:
	_run()


func _argument(name: String) -> String:
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--%s=" % name):
			return arg.substr(name.length() + 3)
	return ""


func _run() -> void:
	_out = _argument("out")
	var replay := _argument("replay")
	var cost := float(_argument("cost"))
	if cost <= 0.0 and (_out.is_empty() or DirAccess.make_dir_recursive_absolute(_out) != OK):
		printerr("capture_arenas: --out=<folder> is missing or cannot be created")
		quit(1)
		return
	var only := _argument("only").split(",", false)
	var failed := false
	for shot in SHOTS:
		if not only.is_empty() and shot[0] not in only:
			continue
		var main: Node = load("res://main.tscn").instantiate()
		_holder().add_child(main)
		await process_frame
		main.set_process(false)
		main.silence()
		if not await _open(main, shot[1]):
			printerr("capture_arenas: cannot open ", shot[1])
			failed = true
		var how: String = shot[3] if shot.size() > 3 else ""
		if how == "band":
			await _stand_on_band(main, shot[2])
		elif how == "burst":
			await _walk_off(main, shot[2])
		elif how == "over":
			await _wait_for_the_end(main, shot[2])
		elif how.begins_with("jump"):
			await _jump_from_roof(main, how == "jump-texts")
		else:
			await _until(main, shot[2])
		if cost > 0.0:
			await _measure(main, shot[0], cost)
		else:
			failed = not await _save(main, shot[0] + _argument("suffix")) or failed
			for i in int(_argument("follow")):
				await _until(main, main._sim.step_count() + 1)
				var next: String = "%s%s-%02d" % [shot[0], _argument("suffix"), i + 1]
				failed = not await _save(main, next) or failed
		main.queue_free()
		await process_frame
	if not replay.is_empty():
		failed = not await _end_of_round(replay, _out + "/toit-8-fin.png") or failed
	# A viewport still alive at the exit leaks its texture, and Godot reports it.
	if _viewport != null:
		_viewport.queue_free()
		_viewport = null
		await process_frame
	quit(1 if failed else 0)


## Where the scene goes: the window, or with `--exact` a viewport of the base size or of the given one.
func _holder() -> Viewport:
	var exact := _argument("exact")
	if exact.is_empty() and "--exact" not in OS.get_cmdline_user_args():
		return root
	if _viewport == null:
		_viewport = SubViewport.new()
		_viewport.size = Vector2i(1920, 1080)
		if not exact.is_empty():
			_viewport.size = Vector2i(int(exact.get_slice("x", 0)), int(exact.get_slice("x", 1)))
		_viewport.msaa_2d = root.msaa_2d
		_viewport.render_target_update_mode = SubViewport.UPDATE_ALWAYS
		root.add_child(_viewport)
	return _viewport


func _open(main: Node, arena: String) -> bool:
	if arena.begins_with("replay:"):
		return await _open_replay(main, arena.trim_prefix("replay:"))
	match arena:
		"flat_sabre":
			main._sim.toggle_sabre()
			main._after_new_game()
			return main._sim.game_id() == 1 and main._sim.arena_number() == 0
		"flat_last_stand":
			main._sim.toggle_last_stand(8)
			main._after_new_game()
			return main._sim.game_id() == 2 and main._sim.arena_number() == 0
		"hanging_roof_top":
			var top := Staged.new()
			top.players = STAGED_TOP
			main.add_child(top)
			return main._start_arena_from_arguments(PackedStringArray(["--arena=hanging_roof"]))
		"hanging_roof_7":
			var ok: bool = main._sim.start_arena("hanging_roof", 7, false)["ok"]
			main._after_new_game()
			return ok
		"hanging_roof_staged":
			main.add_child(Staged.new())
			return main._start_arena_from_arguments(PackedStringArray(["--arena=hanging_roof"]))
	return main._start_arena_from_arguments(PackedStringArray(["--arena=" + arena]))


## A game on `arena` is saved, then watched (F6) from another game.
func _open_replay(main: Node, arena: String) -> bool:
	main.replay_dir = ProjectSettings.globalize_path("user://capture-arenas-replay")
	if not await _open(main, arena):
		return false
	var game: int = main._sim.game_id()
	await _until(main, 90)
	main._save_recording()
	main._start_arena_from_arguments(PackedStringArray(["--arena=hanging_roof"]))
	await _until(main, 30)
	main._toggle_playback()
	for file in DirAccess.get_files_at(main.replay_dir):
		DirAccess.remove_absolute(main.replay_dir.path_join(file))
	DirAccess.remove_absolute(main.replay_dir)
	return main._sim.is_playing_back() and main._sim.game_id() == game


## J1 waits near the middle, then 200 steps before `step` goes 60 px from the left end of the
## platform, which is always in the part that falls next.
func _stand_on_band(main: Node, step: int) -> void:
	var sim: SimDisplay = main._sim
	while sim.step_count() < step:
		var platform: Rect2 = sim.last_stand_platform()["platform"]
		var target := platform.get_center().x - 40.0 if sim.step_count() < step - 200 \
				else platform.position.x + 60.0
		var gap := target - sim.player_feet_px(0).x
		sim.test_set_input(0 if absf(gap) < 24.0 else int(signf(gap)), 0, 0, 0)
		main._process(STEP if sim.step_count() >= step - 205 else STEP * 3.0)
		await process_frame
	sim.test_clear_input()


## J1 walks off the platform; `after` steps into its burst.
func _walk_off(main: Node, after: int) -> void:
	var sim: SimDisplay = main._sim
	sim.test_set_input(-1, 0, 0, 0)
	for i in 900:
		if not sim.player_drawn(0):
			break
		main._process(STEP)
		await process_frame
	await _until(main, sim.step_count() + after)


## The round to its end, then `after` more steps.
func _wait_for_the_end(main: Node, after: int) -> void:
	var sim: SimDisplay = main._sim
	sim.test_set_input(-1, 0, 0, 0)
	for i in 3000:
		if sim.match_over():
			break
		main._process(STEP * 5.0)
		await process_frame
	await _until(main, sim.step_count() + after)
	sim.test_clear_input()


func _jump_from_roof(main: Node, at_texts: bool) -> void:
	var sim: SimDisplay = main._sim
	var jump := RoofJump.new()
	var head := INF
	for i in 900:
		jump.play(sim)
		main._process(STEP)
		await process_frame
		head = (main.get_global_transform_with_canvas() * sim.player_box_px(0)).position.y
		# The chest is behind « 8 joueurs en jeu » and the head behind the clock.
		if jump.over or (at_texts and jump.jumping and head < 40.0):
			break
	print("capture_arenas: head at %.0f px" % head)


func _until(main: Node, step: int) -> void:
	var sim: SimDisplay = main._sim
	var guard := 0
	while sim.step_count() < step and guard < 2000:
		main._process(STEP * mini(5, step - sim.step_count()))
		await process_frame
		guard += 1


func _save(main: Node, name: String) -> bool:
	await RenderingServer.frame_post_draw
	var path := "%s/%s.png" % [_out, name]
	if _holder().get_texture().get_image().save_png(path) != OK:
		printerr("capture_arenas: cannot write ", path)
		return false
	print("capture_arenas: %s at step %d, decor %s" % [path, main._sim.step_count(), main.get("_decor")])
	return true


## The picture stays at the same step (a zero delta), so that both runs draw the same thing. Without
## VSync: the time of a whole frame, the rendering time of the viewport (CPU, GPU), the draw calls.
func _measure(main: Node, name: String, seconds: float) -> void:
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	Engine.max_fps = 0
	var viewport := _holder().get_viewport_rid()
	RenderingServer.viewport_set_measure_render_time(viewport, true)
	for i in 60:
		main._process(0.0)
		await process_frame
	var frames := PackedFloat64Array()
	var cpu := 0.0
	var gpu := 0.0
	var end := Time.get_ticks_usec() + int(seconds * 1e6)
	var last := Time.get_ticks_usec()
	while last < end:
		main._process(0.0)
		await process_frame
		var now := Time.get_ticks_usec()
		frames.append((now - last) / 1000.0)
		last = now
		cpu += RenderingServer.viewport_get_measured_render_time_cpu(viewport)
		gpu += RenderingServer.viewport_get_measured_render_time_gpu(viewport)
	var total := 0.0
	for time in frames:
		total += time
	var count := frames.size()
	frames.sort()
	print("COST %s: %d players, %d frames, mean %.3f ms, median %.3f, p99 %.3f; render cpu %.3f, gpu %.3f; draw calls %d" % [
			name, main._sim.player_count(), count, total / count, frames[count / 2],
			frames[int(count * 0.99)], cpu / count, gpu / count,
			RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_DRAW_CALLS_IN_FRAME)])


func _end_of_round(replay: String, path: String) -> bool:
	var main: Node = load("res://main.tscn").instantiate()
	_holder().add_child(main)
	await process_frame
	main.set_process(false)
	main.silence()
	var sim: SimDisplay = main._sim
	var opened: Dictionary = sim.toggle_playback(replay)
	if not opened["ok"]:
		printerr("capture_arenas: ", opened["message"])
		return false
	var after := 0
	while sim.is_playing_back() and after < 60:
		main._process(STEP)
		await process_frame
		if not str(sim.last_stand_hud().get("banner", "")).is_empty():
			after += 1
	# The playback texts are not part of a round.
	main._banner_label.visible = false
	main._notice_label.visible = false
	await RenderingServer.frame_post_draw
	var ok := after == 60 and _holder().get_texture().get_image().save_png(path) == OK
	print("capture_arenas: %s at step %d, ok %s" % [path, sim.step_count(), ok])
	main.queue_free()
	await process_frame
	return ok

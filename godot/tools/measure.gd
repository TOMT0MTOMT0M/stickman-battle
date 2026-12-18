extends Node
## Outil de mesure (critères 39 et 42 de la spec 001) : images par seconde en 1080p sans VSync, et
## latence entre la réception d'un appui par Godot et la première image qui montre la nouvelle pose.
## Ne fait partie ni du jeu ni de la CI. Il lance la vraie scène (main.tscn) dans une vraie fenêtre.
##
## MODE D'EMPLOI (depuis la racine du dépôt, après `cargo build`, sur la machine de Tom, écran
## déverrouillé, jeu au premier plan, rien d'autre de lourd en cours) :
##   "$GODOT4_BIN" --path godot res://tools/measure.tscn -- [--only=fps|latency] \
##       [--fps-seconds=10] [--trials=60]
## Résultats en clair dans la sortie ("MEASURE ..."). Lancer trois fois et garder la médiane.
##
## Ce que l'outil mesure, et ses limites :
## - Les appuis sont injectés par Input.parse_input_event puis remis tout de suite à Godot
##   (flush_buffered_events) : le chrono part à cet instant, qui est la réception par Godot. Ce n'est
##   ni un vrai clavier ni une vraie manette : le temps du pilote USB et de l'OS n'est pas compté.
## - La fin du chrono est le signal frame_post_draw de la première image dont le dessin lit la
##   nouvelle pose (main.gd garde la pose lue dans _drawn_pose). C'est le moment où Godot a fini
##   d'envoyer l'image, pas celui où l'écran l'affiche : le temps de l'écran n'est pas compté.
## - La borne de la spec : un pas (16,7 ms) plus une image affichée. L'outil la calcule avec le
##   95e centile de la durée d'image mesurée pendant les 12 images de chauffe de chaque essai, et
##   donne aussi la pire.
## - Portée : sans VSync, à plus de 1 000 images par seconde, la mesure confirme surtout l'horloge
##   à pas fixes (la latence est l'attente du prochain pas). Rien n'est mesuré avec VSync, ni avec
##   un vrai clavier ou une vraie manette.
## - Phase de la boucle à 60 pas tirée au hasard à chaque essai.
## - Écran verrouillé ou fenêtre sans focus : les chiffres sont faux ou la mesure échoue. L'outil
##   avertit s'il voit une fenêtre sans focus.

const POSE_JUMP := 2
const POSE_RUN := 1
const POSE_DASH := 6
const StepSeconds := 1.0 / 60.0

var _main: Node
var _sim: SimDisplay
var _reader: Node
var _fps_seconds := 10.0
var _trials := 60
var _only := ""

var _waiting := false
## Vrai pendant les images de chauffe d'un essai : leur durée sert à borner la latence.
var _collect_frames := false
var _t0 := 0
var _target_pose := -1
var _latency_us := 0
var _frame_times: PackedFloat64Array = PackedFloat64Array()


func _ready() -> void:
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--fps-seconds="):
			_fps_seconds = float(arg.get_slice("=", 1))
		elif arg.begins_with("--trials="):
			_trials = int(arg.get_slice("=", 1))
		elif arg.begins_with("--only="):
			_only = arg.get_slice("=", 1)
	_run()


func _run() -> void:
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	Engine.max_fps = 0
	var window := get_window()
	window.mode = Window.MODE_WINDOWED
	window.size = Vector2i(1920, 1080)
	_main = load("res://main.tscn").instantiate()
	add_child(_main)
	_sim = _main._sim
	_reader = _main.get_node("InputReader")
	RenderingServer.frame_post_draw.connect(_on_post_draw)
	for i in 30:
		await get_tree().process_frame
	print("MEASURE setup: window %s, viewport %s, adapter %s, method %s, vsync %d, focus %s" % [
			window.size, get_viewport().get_visible_rect().size, RenderingServer.get_video_adapter_name(),
			ProjectSettings.get_setting("rendering/renderer/rendering_method"),
			DisplayServer.window_get_vsync_mode(), window.has_focus()])
	if not window.has_focus():
		print("MEASURE warning: window has no focus (screen locked or app in background?): numbers may be wrong")
	if _only != "latency":
		await _measure_fps()
	if _only != "fps":
		await _measure_latency()
	get_tree().quit()


func _key(code: Key, down: bool) -> void:
	var ev := InputEventKey.new()
	ev.physical_keycode = code
	ev.keycode = code
	ev.pressed = down
	Input.parse_input_event(ev)
	Input.flush_buffered_events()


func _pad_button(button: JoyButton, down: bool) -> void:
	var ev := InputEventJoypadButton.new()
	ev.device = 0
	ev.button_index = button
	ev.pressed = down
	Input.parse_input_event(ev)
	Input.flush_buffered_events()


func _stick_x(value: float) -> void:
	var ev := InputEventJoypadMotion.new()
	ev.device = 0
	ev.axis = JOY_AXIS_LEFT_X
	ev.axis_value = value
	Input.parse_input_event(ev)
	Input.flush_buffered_events()


## Images par seconde : on court, on saute et on dashe pendant `_fps_seconds`.
func _measure_fps() -> void:
	_reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
	_main._start_game(1)
	var times := PackedFloat64Array()
	var start := Time.get_ticks_usec()
	var last := start
	var next_jump := 0.5
	var next_dash := 1.0
	_key(KEY_D, true)
	while (Time.get_ticks_usec() - start) < int(_fps_seconds * 1e6):
		await get_tree().process_frame
		var now := Time.get_ticks_usec()
		times.append((now - last) / 1000.0)
		last = now
		var elapsed := (now - start) / 1e6
		if elapsed > next_jump:
			next_jump += 0.9
			_key(KEY_SPACE, true)
			_key(KEY_SPACE, false)
		if elapsed > next_dash:
			next_dash += 1.7
			_key(KEY_SHIFT, true)
			_key(KEY_SHIFT, false)
	_key(KEY_D, false)
	var total_ms := 0.0
	for t in times:
		total_ms += t
	var sorted := times.duplicate()
	sorted.sort()
	var slow := sorted[int(sorted.size() * 0.99)]
	print("MEASURE fps: %d frames in %.2f s = %.1f fps average (criterion 39: at least 240); frame time mean %.2f ms, 99th percentile %.2f ms, worst %.2f ms" % [
			times.size(), total_ms / 1000.0, 1000.0 * times.size() / total_ms, total_ms / times.size(), slow, sorted[-1]])


func _on_post_draw() -> void:
	if _waiting and _target_pose >= 0 and _main._drawn_pose.size() > 0 and _main._drawn_pose[0] == _target_pose:
		_latency_us = Time.get_ticks_usec() - _t0
		_waiting = false
	if _collect_frames:
		_frame_times.append(Time.get_ticks_usec())


func _measure_latency() -> void:
	var cases := [
		["keyboard jump (Space)", POSE_JUMP,
			func() -> void: _key(KEY_SPACE, true), func() -> void: _key(KEY_SPACE, false)],
		["keyboard dash (Shift)", POSE_DASH,
			func() -> void: _key(KEY_SHIFT, true), func() -> void: _key(KEY_SHIFT, false)],
		["gamepad jump (A)", POSE_JUMP,
			func() -> void: _pad_button(JOY_BUTTON_A, true), func() -> void: _pad_button(JOY_BUTTON_A, false)],
		["gamepad dash (B)", POSE_DASH,
			func() -> void: _pad_button(JOY_BUTTON_B, true), func() -> void: _pad_button(JOY_BUTTON_B, false)],
		["gamepad stick to run", POSE_RUN,
			func() -> void: _stick_x(1.0), func() -> void: _stick_x(0.0)],
	]
	for c in cases:
		var results := PackedFloat64Array()
		var frame_ms := PackedFloat64Array()
		for i in _trials:
			_reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
			_main._start_game(0)
			# Phase au hasard par rapport aux pas de 1/60 s, et stickman au repos sur le sol.
			await get_tree().create_timer(0.3 + randf() * StepSeconds).timeout
			_frame_times.clear()
			_collect_frames = true
			for k in 12:
				await get_tree().process_frame
			_collect_frames = false
			_target_pose = c[1]
			_latency_us = 0
			_waiting = true
			_t0 = Time.get_ticks_usec()
			c[2].call()
			var guard := 0
			while _waiting and guard < 600:
				guard += 1
				await get_tree().process_frame
			if _waiting:
				_waiting = false
				print("MEASURE latency: %s trial %d never showed the pose (focus lost?)" % [c[0], i])
				continue
			results.append(_latency_us / 1000.0)
			for k in range(1, _frame_times.size()):
				frame_ms.append((_frame_times[k] - _frame_times[k - 1]) / 1000.0)
			c[3].call()
			_target_pose = -1
			await get_tree().create_timer(0.15).timeout
		_report(c[0], results, frame_ms)


func _report(name: String, results: PackedFloat64Array, frame_ms: PackedFloat64Array) -> void:
	if results.is_empty():
		print("MEASURE latency %s: no result" % name)
		return
	var sorted := results.duplicate()
	sorted.sort()
	var sum := 0.0
	for r in results:
		sum += r
	var frame_mean := 0.0
	for f in frame_ms:
		frame_mean += f
	if not frame_ms.is_empty():
		frame_mean /= frame_ms.size()
	var frames_sorted := frame_ms.duplicate()
	frames_sorted.sort()
	var frame_p95: float = frames_sorted[int(frames_sorted.size() * 0.95)] if not frames_sorted.is_empty() else 0.0
	var frame_worst: float = frames_sorted[-1] if not frames_sorted.is_empty() else 0.0
	# Borne de la spec : un pas plus une image affichée (ici l'image du 95e centile).
	var bound := 1000.0 / 60.0 + frame_p95
	print("MEASURE latency %s: n=%d mean %.2f ms, median %.2f, p95 %.2f, max %.2f ms; frame time mean %.2f, p95 %.2f, worst %.2f; bound (1 step + p95 frame) %.2f ms -> %s" % [
			name, results.size(), sum / results.size(), sorted[results.size() / 2],
			sorted[int(results.size() * 0.95)], sorted[-1], frame_mean, frame_p95, frame_worst, bound,
			"within" if sorted[-1] <= bound else "OVER"])

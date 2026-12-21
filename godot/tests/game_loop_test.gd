extends SceneTree
## Tâche 11 : la vraie chaîne, scène principale comprise. Des événements injectés par
## Input.parse_input_event passent par InputReader (Rust), puis par la boucle à 60 pas de SimDisplay ;
## la position et la pose sont relues dans SimDisplay. Vérifie : course, saut et dash au clavier ;
## même état au clavier et à la manette ; rien ne bouge sans focus ; dash refusé sous la dalle basse
## (trait gris et son) et dash pendant la recharge (trait gris, sans son) ; F2 ; caméra de la piste
## avec une vraie entrée. Les événements sont injectés par le code, pas par un vrai clavier ni une
## vraie manette. La panique provoquée est dans panic_test.gd (son erreur attendue y est filtrée).

const STEP := 1.0 / 60.0
const POSE_IDLE := 0
const POSE_RUN := 1
const POSE_JUMP := 2
const POSE_DASH := 6
const POSE_SLIDE := 7

var _failed := false
var _main: Node
var _sim: SimDisplay
var _reader: Node


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("game loop test failed: ", what)
		_failed = true


# --- injection ---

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


func _axis(axis: JoyAxis, value: float) -> void:
	var ev := InputEventJoypadMotion.new()
	ev.device = 0
	ev.axis = axis
	ev.axis_value = value
	Input.parse_input_event(ev)
	Input.flush_buffered_events()


## Une image : `main` ne tourne plus seul, `delta` fixe donc le nombre de pas simulés.
func _frame(delta: float = STEP) -> void:
	_main._process(delta)
	await process_frame


func _frames(count: int, delta: float = STEP) -> void:
	for i in count:
		await _frame(delta)


func _focus_in() -> void:
	_reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)


func _release_everything() -> void:
	_reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_OUT)
	_focus_in()
	await process_frame
	_reader.take_step()


## Nouvelle partie sur l'arène `arena`, sans entrée en attente.
func _fresh(arena: int) -> void:
	await _release_everything()
	_main._start_game(arena)
	_main._refusal_sounds_played = 0
	await _frame(0.0)


# --- cas ---

func _run() -> void:
	_main = load("res://main.tscn").instantiate()
	root.add_child(_main)
	await process_frame
	_main.set_process(false)
	_sim = _main._sim
	_reader = _main.get_node("InputReader")
	_focus_in()

	# Aucun trajet par défaut : sans entrée, le stickman reste au départ.
	await _frames(30)
	var start := _sim.player_feet_px(0)
	_check(_sim.step_count() == 30, "30 frames of one step each: %d" % _sim.step_count())
	_check(_sim.player_pose(0) == POSE_IDLE, "no input, no move (pose %d)" % _sim.player_pose(0))
	_check(start == _sim.frame_px().position + Vector2(300, 781), "still at the spawn: %s" % start)

	await _keyboard_moves()
	await _kb_and_pad_agree()
	await _no_focus()
	await _dash_signals()
	await _f2_and_track_camera()

	# A sound still playing at exit keeps its stream alive: Godot reports it as a lost resource.
	# Let the mixer let go of the last ones (footsteps, jumps) before the end.
	_main.silence()
	await _frames(40)

	if _failed:
		quit(1)
	else:
		print("game loop ok")
		quit(0)


func _keyboard_moves() -> void:
	await _fresh(0)
	var x0 := _sim.player_feet_px(0).x
	_key(KEY_D, true)
	await _frames(10)
	var x1 := _sim.player_feet_px(0).x
	_check(x1 > x0 + 40.0, "D runs right: %s -> %s" % [x0, x1])
	_check(_sim.player_pose(0) == POSE_RUN, "running pose, got %d" % _sim.player_pose(0))
	_check(_sim.player_facing(0) == 1, "facing right")
	# Saut : un appui sur Espace, la pose Jump est visible dès le pas de l'appui, puis il monte.
	var y0 := _sim.player_feet_px(0).y
	_key(KEY_SPACE, true)
	_key(KEY_SPACE, false)
	await _frame()
	_check(_sim.player_pose(0) == POSE_JUMP, "jump pose on the step of the press, got %d" % _sim.player_pose(0))
	await _frames(8)
	_check(_sim.player_feet_px(0).y < y0 - 60.0, "the stickman rises: %s -> %s" % [y0, _sim.player_feet_px(0).y])
	# Dash : Maj, vers la droite (D tenue).
	await _frames(45)
	var xd := _sim.player_feet_px(0).x
	_key(KEY_SHIFT, true)
	_key(KEY_SHIFT, false)
	await _frame()
	_check(_sim.player_pose(0) == POSE_DASH, "dash pose at once, got %d" % _sim.player_pose(0))
	_check(_sim.player_dash_cooldown(0) > 0, "dash recharge started")
	await _frames(8)
	_check(_sim.player_feet_px(0).x > xd + 150.0, "the dash covers ground: %s -> %s" % [xd, _sim.player_feet_px(0).x])
	_key(KEY_D, false)


## La même suite de commandes, au clavier puis à la manette, donne le même état à chaque image.
func _suite(pad: bool) -> Array:
	await _fresh(1)
	var trace := []
	var right := func(down: bool) -> void:
		if pad:
			_axis(JOY_AXIS_LEFT_X, 1.0 if down else 0.0)
		else:
			_key(KEY_D, down)
	var jump := func(down: bool) -> void:
		if pad:
			_pad_button(JOY_BUTTON_A, down)
		else:
			_key(KEY_SPACE, down)
	var dash := func(down: bool) -> void:
		if pad:
			_axis(JOY_AXIS_TRIGGER_RIGHT, 1.0 if down else 0.0)
		else:
			_key(KEY_SHIFT, down)
	for i in 160:
		match i:
			5: right.call(true)
			40: jump.call(true)
			46: jump.call(false)
			70: dash.call(true)
			71: dash.call(false)
			100: right.call(false)
			110: jump.call(true)
			111: jump.call(false)
		await _frame(1.5 / 60.0)
		trace.append([_sim.player_feet_px(0), _sim.player_pose(0), _sim.player_dash_cooldown(0),
				_sim.step_count()])
	await _release_everything()
	return trace


func _kb_and_pad_agree() -> void:
	var kb: Array = await _suite(false)
	var pad: Array = await _suite(true)
	_check(kb.size() == 160 and pad.size() == 160, "two full suites")
	_check(kb == pad, "same commands, same state on keyboard and gamepad")
	var poses := {}
	for row in kb:
		poses[row[1]] = true
	_check(poses.has(POSE_RUN) and poses.has(POSE_JUMP) and poses.has(POSE_DASH),
			"the suite really runs, jumps and dashes (poses %s)" % [poses.keys()])
	_check(kb[159][0].x > kb[0][0].x + 300.0, "the suite moves the stickman")


func _no_focus() -> void:
	await _fresh(0)
	_reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_OUT)
	var start := _sim.player_feet_px(0)
	_key(KEY_D, true)
	_key(KEY_SPACE, true)
	_pad_button(JOY_BUTTON_A, true)
	await _frames(30)
	_check(_sim.player_feet_px(0) == start and _sim.player_pose(0) == POSE_IDLE,
			"without focus nothing moves: %s" % _sim.player_feet_px(0))
	_check(_sim.step_count() == 30, "the simulation keeps stepping, with released inputs")
	# Le retour du focus ne rend pas les touches restées enfoncées : il faut un nouvel appui.
	_focus_in()
	await _frames(10)
	_check(_sim.player_feet_px(0) == start, "a key held across the focus loss does nothing until pressed again")
	_key(KEY_D, false)
	_key(KEY_SPACE, false)
	_pad_button(JOY_BUTTON_A, false)
	_key(KEY_D, true)
	await _frames(10)
	_check(_sim.player_feet_px(0).x > start.x + 20.0, "pressing again after the focus returns works")
	_key(KEY_D, false)


func _gray_frames(count: int) -> int:
	var gray := 0
	for i in count:
		if _sim.player_dash_flash_gray(0):
			gray += 1
		await _frame()
	return gray


func _dash_signals() -> void:
	# Refus faute de place : glissade sous la dalle basse de l'arène, puis Maj.
	await _fresh(0)
	_key(KEY_D, true)
	await _frames(4)
	_key(KEY_S, true)
	var guard := 0
	while _sim.player_feet_px(0).x < 480.0 and guard < 100:
		guard += 1
		await _frame()
	_check(_sim.player_pose(0) == POSE_SLIDE, "sliding under the low slab, pose %d at x %s" % [
			_sim.player_pose(0), _sim.player_feet_px(0).x])
	_check(_sim.player_dash_refused_at(0) == 0 and not _sim.player_dash_flash_gray(0), "no signal yet")
	_key(KEY_SHIFT, true)
	_key(KEY_SHIFT, false)
	await _frame()
	var refused_at := _sim.player_dash_refused_at(0)
	_check(refused_at > 0 and refused_at == _sim.step_count(), "refusal recorded on this step")
	_check(_sim.player_dash_cooldown(0) == 0, "a refused dash does not use the recharge")
	_check(_sim.player_dash_flash_gray(0), "the bar turns gray at once")
	_check(_main._refusal_sounds_played == 1, "one short sound for the refusal")
	# Clignotement : 9 images grises sur 18 (3 phases de 3), le son ne repart pas.
	var gray := await _gray_frames(24)
	_check(gray == 9, "gray for 9 of the 18 flash steps, got %d" % gray)
	_check(_main._refusal_sounds_played == 1, "the sound does not play again")
	_check(not _sim.player_dash_flash_gray(0), "flash over")
	_key(KEY_S, false)
	_key(KEY_D, false)

	# Dash pressé pendant la recharge : gris, sans son.
	await _fresh(0)
	_key(KEY_D, true)
	await _frames(3)
	_key(KEY_SHIFT, true)
	_key(KEY_SHIFT, false)
	await _frames(20)
	_check(_sim.player_dash_cooldown(0) > 0, "recharging")
	_check(not _sim.player_dash_flash_gray(0), "no flash after a good dash")
	_key(KEY_SHIFT, true)
	_key(KEY_SHIFT, false)
	await _frame()
	_check(_sim.player_dash_early_at(0) == _sim.step_count(), "early press recorded")
	_check(_sim.player_dash_flash_gray(0), "the bar flashes gray")
	_check(_sim.player_dash_refused_at(0) == 0, "not a refusal for lack of room")
	_check(_main._refusal_sounds_played == 0, "no sound for a press during the recharge")
	await _frames(30)
	_check(_main._refusal_sounds_played == 0, "still no sound")
	_key(KEY_D, false)

	_check(RefusalSound().data.size() > 1000, "the sound is made by the code")
	# The generated files are the ones played (art/elevenlabs/README.md); the code sounds are the fallback.
	for pair in [[_main._sound_player, _main.DASH_REFUSED_SOUND], [_main._hit_player, _main.HIT_SOUND], [_main._parry_player, _main.PARRY_SOUND]]:
		_check(pair[0].stream.resource_path == pair[1], "the generated sound %s is played" % pair[1])
	for pair in [[_main._ding_player, _main.DING_SOUND], [_main._elimination_player, _main.ELIMINATION_SOUND],
			[_main._round_end_player, _main.ROUND_END_SOUND], [_main._round_start_player, _main.ROUND_START_SOUND]]:
		_check(pair[0].stream.resource_path == pair[1], "the generated sound %s is played" % pair[1])
	# Movement sounds: one stream that draws one of the variants, pitch +-5 %.
	for pair in [[_main._jump_player, _main.JUMP_SOUNDS], [_main._landing_player, _main.LANDING_SOUNDS],
			[_main._dash_player, _main.DASH_SOUNDS]]:
		var stream: AudioStreamRandomizer = pair[0].stream
		_check(stream != null and stream.streams_count == pair[1].size(), "all variants of %s are in the stream" % pair[1][0])
		_check(is_equal_approx(stream.random_pitch, 1.05), "the pitch varies by 5 %%")
		for i in pair[1].size():
			_check(stream.get_stream(i).resource_path == pair[1][i], "variant %s" % pair[1][i])
	await _sound_rules()
	await _movement_sounds()


## One sound per jump, landing and dash, whatever the number of frames or steps.
func _movement_sounds() -> void:
	await _fresh(0)
	_main._jump_sounds_played = 0
	_main._landing_sounds_played = 0
	_main._dash_sounds_played = 0
	_key(KEY_SPACE, true)
	await _frame()
	_key(KEY_SPACE, false)
	await _frames(3)
	_check(_main._jump_sounds_played == 1, "one jump sound: %d" % _main._jump_sounds_played)
	await _frame(0.0)
	await _frame(STEP / 4.0)
	_check(_main._jump_sounds_played == 1, "several frames for one jump, no second sound")
	var guard := 0
	while _main._landing_sounds_played == 0 and guard < 200:
		guard += 1
		await _frame()
	_check(_main._landing_sounds_played == 1, "one landing sound: %d" % _main._landing_sounds_played)
	await _frames(20)
	_check(_main._landing_sounds_played == 1 and _main._jump_sounds_played == 1, "nothing else plays")
	_key(KEY_D, true)
	await _frames(3)
	_key(KEY_SHIFT, true)
	_key(KEY_SHIFT, false)
	await _frames(10)
	_key(KEY_D, false)
	_check(_main._dash_sounds_played == 1, "one dash sound: %d" % _main._dash_sounds_played)
	_check(_main._refusal_sounds_played == 0, "a good dash is not a refusal")


## Glissade sous la dalle, puis un dash refusé dans une image de `press_delta` secondes. Rend le
## numéro du pas du refus. La partie doit venir d'être lancée.
func _refuse_under_slab(press_delta: float) -> int:
	_key(KEY_D, true)
	await _frames(4)
	_key(KEY_S, true)
	var guard := 0
	while _sim.player_feet_px(0).x < 480.0 and guard < 100:
		guard += 1
		await _frame()
	_key(KEY_SHIFT, true)
	_key(KEY_SHIFT, false)
	await _frame(press_delta)
	var refused_at := _sim.player_dash_refused_at(0)
	_key(KEY_S, false)
	_key(KEY_D, false)
	return refused_at


func _sound_rules() -> void:
	# Plusieurs pas dans une image : l'appui n'est vu que par le premier, un seul son.
	await _fresh(0)
	var at := await _refuse_under_slab(3.0 * STEP)
	_check(at > 0 and _sim.step_count() == at + 2, "the refusal is on the first of 3 steps of the frame")
	_check(_main._refusal_sounds_played == 1, "3 steps in one frame, one sound")
	# Plusieurs images pour un pas : le numéro ne change pas, le son ne repart pas.
	await _frame(0.0)
	await _frame(STEP / 4.0)
	_check(_sim.player_dash_refused_at(0) == at and _main._refusal_sounds_played == 1,
			"several frames for one step, no second sound")
	# Nouvelle partie (F2 aller-retour) : le repère du son est remis à 0, le même numéro de pas
	# refait du bruit.
	await _release_everything()
	_key(KEY_F2, true)
	_key(KEY_F2, false)
	_key(KEY_F2, true)
	_key(KEY_F2, false)
	_check(_main._arena == 0 and _sim.step_count() == 0, "back on a new arena game")
	await _frame(0.0)
	var again := await _refuse_under_slab(3.0 * STEP)
	_check(again == at, "same inputs, same refusal step (%d vs %d)" % [again, at])
	_check(_main._refusal_sounds_played == 2, "after a new game the same step number plays again: %d" % _main._refusal_sounds_played)


func RefusalSound() -> AudioStreamWAV:
	return load("res://refusal_sound.gd").make()


func _f2_and_track_camera() -> void:
	await _fresh(0)
	var zoom: float = SimDisplay.display_zoom()
	var frame0: Rect2 = _main._frame
	_check(frame0.size.x <= 1417.0 and frame0.size.y <= 797.0, "test arena at most 1417 x 797: %s" % frame0.size)
	_check(frame0.size.x * zoom <= 1920.5 and frame0.size.y * zoom <= 1080.5, "whole arena fits in 1080p")
	_check(absf(96.0 * zoom - 130.0) < 0.01, "standing stickman is 130 px in 1080p")
	_key(KEY_F2, true)
	_key(KEY_F2, false)
	_check(_main._arena == 1, "F2 goes to the track")
	await _frame(0.0)
	_check(_sim.step_count() == 0 and _sim.display_alpha() == 0.0, "new game, no step yet")
	var feet := _sim.player_feet_px(0)
	_check(feet == Vector2(200, 781), "track spawn, nothing to interpolate: %s" % feet)
	_check(_main._frame.size.x == 4000.0, "track is 4000 px long")
	_key(KEY_F1, true)
	_key(KEY_F1, false)
	_check(_main._show_box, "F1 still works")
	_key(KEY_F1, true)
	_key(KEY_F1, false)
	# Critère 33 avec une vraie entrée : à vitesse constante, loin des bouts, le stickman garde
	# la même place à l'écran (à 1 px près), alors que l'image tombe entre deux pas.
	_key(KEY_D, true)
	await _frames(60, 1.5 / 60.0)
	var xf: Transform2D = _main.get_viewport().get_canvas_transform()
	var screen0: Vector2 = xf * _sim.player_feet_px(0)
	var worst := 0.0
	for i in 100:
		await _frame(1.5 / 60.0)
		var s: Vector2 = _main.get_viewport().get_canvas_transform() * _sim.player_feet_px(0)
		worst = maxf(worst, absf(s.x - screen0.x))
	_check(_sim.player_feet_px(0).x > 1000.0 and _sim.player_feet_px(0).x < 3300.0, "in the middle of the track")
	_check(worst <= 1.0, "stickman keeps its screen place within 1 px (worst %s)" % worst)
	_key(KEY_D, false)
	_key(KEY_F2, true)
	_key(KEY_F2, false)
	_check(_main._arena == 0, "F2 goes back to the arena")

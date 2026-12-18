extends Node
## Outil de développement : une partie jouée par des entrées injectées dans la VRAIE scène
## (main.tscn, InputReader, boucle à 60 pas), pour relire à l'œil course, saut, dash, glissade sous
## la dalle, dash refusé, accroche au plafond, glissade et saut muraux, double saut, atterrissage.
## Ne fait partie ni du jeu ni de la CI. Les appuis passent par Input.parse_input_event (pas de
## vrai clavier). Chaque image écrit une ligne « CAPTURE » (numéro, pose, position) pour retrouver
## les images utiles parmi celles du Movie Maker, à 60 images par seconde (un pas par image) :
##   godot --path godot --write-movie <dossier>/run.png --fixed-fps 60 res://tools/capture_run.tscn
## Avec `-- --double-jump` : seulement un saut et un double saut (`--face-left` : regard à gauche).
## Le script quitte seul à la fin. Les images sont des PNG de 1920 x 1080.

var _main: Node
var _sim: SimDisplay
var _reader: Node
var _frame := 0
var _phase := 0
var _phase_start := 0
var _refused_done := false
var _early_done := false


func _ready() -> void:
	_main = load("res://main.tscn").instantiate()
	add_child(_main)
	_sim = _main._sim
	_reader = _main.get_node("InputReader")
	_reader.notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
	# --double-jump : seulement un saut et un double saut au départ (pour relire la boule).
	if "--double-jump" in OS.get_cmdline_user_args():
		_next(12)
	# --face-left : le stickman regarde à gauche avant le saut (une pression de Q un instant).
	if "--face-left" in OS.get_cmdline_user_args():
		_key(KEY_A, true)
		get_tree().create_timer(0.05).timeout.connect(func() -> void: _key(KEY_A, false))


func _key(code: Key, down: bool) -> void:
	var ev := InputEventKey.new()
	ev.physical_keycode = code
	ev.keycode = code
	ev.pressed = down
	Input.parse_input_event(ev)
	Input.flush_buffered_events()


func _tap(code: Key) -> void:
	_key(code, true)
	_key(code, false)


func _next(phase: int) -> void:
	_phase = phase
	_phase_start = _frame


func _age() -> int:
	return _frame - _phase_start


func _process(_delta: float) -> void:
	_frame += 1
	var feet := _sim.player_feet_px(0)
	var pose := _sim.player_pose(0)
	print("CAPTURE frame=%d phase=%d pose=%d %s x=%.0f y=%.0f cd=%d gray=%s sounds=%d" % [
			_frame, _phase, pose, SimDisplay.pose_name(pose), feet.x, feet.y,
			_sim.player_dash_cooldown(0), _sim.player_dash_flash_gray(0), _main._refusal_sounds_played])
	var on_floor := feet.y >= 780.0
	match _phase:
		0:  # arrêt
			if _age() >= 25:
				_key(KEY_D, true)
				_next(1)
		1:  # course jusqu'à la dalle basse
			if feet.x > 350.0:
				_key(KEY_S, true)
				_next(2)
		2:  # glissade sous la dalle, dash refusé au milieu
			if not _refused_done and feet.x > 490.0 and pose == 7:
				_tap(KEY_SHIFT)
				_refused_done = true
			if feet.x > 610.0:
				_key(KEY_S, false)
				_next(3)
		3:  # relève, course, puis saut tenu sous le plafond : accroche
			if _age() >= 6 and feet.x > 670.0:
				_key(KEY_SPACE, true)
				_next(4)
		4:
			if feet.x > 930.0 or _age() > 120:
				_key(KEY_SPACE, false)
				_key(KEY_D, false)
				_next(5)
		5:  # chute à la verticale, retour au sol, on repart vers la droite
			if on_floor and _age() > 3:
				_key(KEY_D, true)
				_next(6)
		6:  # dash vers la droite, puis un dash trop tôt
			if _age() == 3:
				_tap(KEY_SHIFT)
			if _age() == 25 and not _early_done:
				_tap(KEY_SHIFT)
				_early_done = true
			if _age() > 45:
				_next(7)
		7:  # saut vers le mur isolé
			if on_floor and feet.x > 1105.0:
				_tap(KEY_SPACE)
				_next(8)
		8:  # glissade murale, puis saut mural
			if pose == 8 and _age() > 4:
				_next(9)
			elif _age() > 80:
				_next(9)
		9:
			if _age() == 14:
				_tap(KEY_SPACE)
				_key(KEY_D, false)
				_next(10)
		10:  # retour au sol sans direction : atterrissage
			if _age() > 12 and on_floor:
				_next(11)
		11:  # on s'éloigne du mur vers la gauche (un 2e appui près du mur serait un saut mural)
			if _age() == 1:
				_key(KEY_A, true)
			if feet.x < 1030.0:
				_key(KEY_A, false)
				_next(12)
		12:  # double saut : deux appuis
			if _age() == 20:
				_tap(KEY_SPACE)
			if _age() == 34:
				_tap(KEY_SPACE)
			if _age() > 60 and on_floor:
				_next(13)
		13:
			if _age() >= 40:
				get_tree().quit()

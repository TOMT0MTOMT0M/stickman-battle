extends Node
## Outil de développement (spec 017, tâche 6) : joue la VRAIE scène (main.tscn) en Hop, avec le
## joueur écrit des tests aux commandes du joueur 1, et écrit des images pleines pour juger
## l'affichage à l'œil. Ne fait partie ni du jeu ni de la CI. À lancer avec une fenêtre :
##   godot --path godot res://tools/capture_hop.tscn -- --out=<dossier>
## Un pas de simulation par image. Chaque image est prise dans une partie en cours ; rien n'est posé
## à la main.

const STEP := 1.0 / 60.0
const HopPilot := preload("res://tests/hop_pilot.gd")
const Launch := preload("res://launch.gd")

var _main: Node
var _sim: SimDisplay
var _out := ""


func _ready() -> void:
	for a in OS.get_cmdline_user_args():
		if a.begins_with("--out="):
			_out = a.substr("--out=".length())
	DirAccess.make_dir_recursive_absolute(_out)
	_main = load("res://main.tscn").instantiate()
	add_child(_main)
	_main.set_process(false)
	_sim = _main._sim
	_main.get_node("InputReader").notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
	_main.silence()
	# À 60 images par seconde au plus : rien ne presse, et la carte graphique se repose.
	Engine.max_fps = 60
	# `--windowed` ne sort pas du plein écran du projet.
	get_window().mode = Window.MODE_WINDOWED
	get_window().size = Vector2i(1280, 720)
	_run()


func _start(players: int) -> void:
	Launch.hop_local(_sim, players)
	_main._after_new_game()
	_main.hide_dev_measure()


## Joue avec le pilote jusqu'à `until` (`limit` pas au plus).
func _play(until: Callable, limit: int, walk := 0, crouch := true) -> bool:
	var pilot := HopPilot.new(_sim)
	for i in limit:
		if until.call():
			return true
		pilot.act(walk, crouch)
		_main._process(STEP)
		await get_tree().process_frame
	return until.call()


## Un laser de `bars` traits dont le bout avant est à `from`-`to` degrés du plan, de ce côté-ci ou de
## l'autre. `front` : sa moitié avant est à droite (1), à gauche (-1), ou peu importe (0).
func _beam(bars: int, from: float, to: float, front := 0, fill := -1.0) -> bool:
	var scene := _sim.hop_scene()
	var middle: Vector2 = scene["floor"].get_center()
	var reach: float = scene["floor"].size.x / 2.0
	for half: Dictionary in scene["halves"]:
		if half["bars"].size() != bars or not half["front"]:
			continue
		if fill >= 0.0 and not is_equal_approx(half["fill"], fill):
			continue
		var x: float = (half["plumb"][1].x - middle.x) / reach
		var degrees := rad_to_deg(acos(clampf(absf(x), 0.0, 1.0)))
		if degrees >= from and degrees <= to and (front == 0 or signf(x) == front):
			return true
	return false


func _shot(name: String) -> void:
	await get_tree().process_frame
	await RenderingServer.frame_post_draw
	var image := get_viewport().get_texture().get_image()
	image.save_png("%s/%s.png" % [_out, name])
	print("CAPTURE %s %s step %d" % [name, image.get_size(), _sim.step_count()])


func _step_on(count: int) -> void:
	for i in count:
		_main._process(STEP)
		await get_tree().process_frame


func _run() -> void:
	# Seul, par la touche : la phrase d'information est à l'écran.
	for down in [true, false]:
		var event := InputEventKey.new()
		event.physical_keycode = KEY_F10
		event.pressed = down
		Input.parse_input_event(event)
	Input.flush_buffered_events()
	if await _play(func(): return _beam(1, 25.0, 40.0, 0, 0.3), 400):
		await _shot("01-solo-bas-approche")
	if await _play(func(): return _beam(1, 0.0, 6.0, 0, 1.0), 400):
		await _shot("02-solo-bas-dans-le-plan")
	if await _play(func(): return _beam(3, 84.0, 90.0), 3000):
		await _shot("03-solo-herse-90")
	if await _play(func(): return _beam(3, 18.0, 32.0), 400):
		await _shot("04-solo-herse-25")
	if await _play(func(): return _beam(3, 0.0, 8.0, 0, 1.0), 400):
		await _shot("05-solo-herse-joueur-baisse")
	# Un joueur au bord, du côté où la moitié avant de la herse descend.
	if await _play(func(): return _beam(3, 18.0, 32.0, 1), 1500, 1):
		await _shot("06-solo-herse-25-joueur-au-bord")
	# L'ombre d'une barre basse, de biais.
	if await _play(func(): return _beam(1, 40.0, 60.0), 600):
		await _shot("07-solo-ombre-du-bas")
	# Debout sous la herse : l'élimination.
	if await _play(func(): return not _sim.player_drawn(0), 3000, 0, false):
		await _step_on(8)
		await _shot("08-solo-elimination")
		await _step_on(40)
		await _shot("09-solo-fin")
	# À huit : les sept autres n'ont pas d'entrées et tombent au premier laser.
	_start(8)
	if await _play(func(): return _beam(1, 25.0, 40.0, 0, 0.3), 400):
		await _shot("10-huit-bas-approche")
	if await _play(func(): return not _sim.player_drawn(1), 400):
		await _step_on(6)
		await _shot("11-huit-eclatements")
	if await _play(func(): return _sim.hop_hud()["over"], 60):
		await _step_on(20)
		await _shot("12-huit-fin-de-manche")
	# L'éliminé regarde : à deux, le joueur 1 tombe le premier seulement si l'autre survit, ce qu'un
	# joueur sans entrées ne fait pas. Tous tombent donc ensemble : l'égalité.
	_start(8)
	_sim.test_set_input(0, 0, 0, 0)
	while _sim.step_count() < 300:
		await _step_on(1)
	await _shot("13-huit-egalite")
	get_tree().quit()

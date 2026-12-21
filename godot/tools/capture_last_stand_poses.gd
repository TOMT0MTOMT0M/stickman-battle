extends Node
## Outil de développement (spec 006, tâches 18 et 19) : écrit les images des poses du Last Stand
## pour les juger à l'œil. Ne fait partie ni du jeu ni de la CI. À lancer avec une fenêtre :
##   godot --path godot res://tools/capture_last_stand_poses.tscn -- --out=<dossier>
## Images : planche-1 et planche-2 (toutes les poses, dans les deux sens, à 2,5 fois la taille du
## jeu), une image par pose (pose-*.png), melee (8 joueurs à la taille du jeu : 110 px),
## eclatement (l'effet à plusieurs âges) et jeu-*.png (la VRAIE scène, joueur 1 aux commandes).

const StickmanDraw := preload("res://stickman_draw.gd")
const STEP := 1.0 / 60.0
const BACKGROUND := Color("#1E2230")
const SOLID := Color("#F2F2F2")
const TEXT := Color("#8A90A0")
const ZOOM := 110.0 / 96.0
const PLATFORM := Rect2(138, 560, 1400, 16)

## [nom, état, coup, en l'air, valeur] (voir SimDisplay.preview_last_stand_skeleton).
const POSES := [
	[
		["normal-preparation", 1, 0, false, 0], ["normal-coup", 3, 0, false, 0],
		["normal-recuperation", 4, 0, false, 0],
		["haut-preparation", 1, 1, false, 0], ["haut-coup", 3, 1, false, 0],
		["haut-recuperation", 4, 1, false, 0],
		["bas-preparation", 1, 2, true, 0], ["bas-coup", 3, 2, true, 0],
		["bas-recuperation", 4, 2, true, 0],
		["charge-debut", 2, 0, false, 6], ["charge-moitie", 2, 0, false, 21],
		["charge-pleine", 2, 0, false, 36],
	],
	[
		["charge-haut", 2, 1, false, 36], ["charge-bas", 2, 2, true, 36],
		["coup-charge", 3, 0, false, 36],
		["neutre", 0, 0, false, 0], ["parade", 5, 0, false, 0], ["parade-ratee", 6, 0, false, 0],
		["projete", 7, 0, true, 0], ["projete-vers-le-bas", 8, 0, true, 0],
		["accroche-rebord", 9, 0, true, -86], ["accroche-haute", 9, 0, true, -101],
		["accroche-tres-haute", 9, 0, true, -144], ["normal-coup-en-l-air", 3, 0, true, 0],
	],
]


class Canvas:
	extends Node2D
	var painter: Callable

	func _draw() -> void:
		painter.call(self)


var _out := ""
var _view: SubViewport
var _canvas: Canvas


func _arg(name: String, default: String) -> String:
	for a in OS.get_cmdline_user_args():
		if a.begins_with("--%s=" % name):
			return a.substr(name.length() + 3)
	return default


func _ready() -> void:
	_out = _arg("out", "")
	DirAccess.make_dir_recursive_absolute(_out)
	_view = SubViewport.new()
	_view.size = Vector2i(1920, 1080)
	_view.msaa_2d = Viewport.MSAA_4X
	add_child(_view)
	_canvas = Canvas.new()
	_view.add_child(_canvas)
	_run()


func _render(painter: Callable) -> Image:
	_canvas.painter = painter
	_canvas.queue_redraw()
	_view.render_target_update_mode = SubViewport.UPDATE_ONCE
	await get_tree().process_frame
	await get_tree().process_frame
	await RenderingServer.frame_post_draw
	return _view.get_texture().get_image()


func _save(image: Image, name: String) -> void:
	image.save_png("%s/%s.png" % [_out, name])
	print("CAPTURE %s %s" % [name, image.get_size()])


func _stickman(c: CanvasItem, feet: Vector2, zoom: float, slot: int, skeleton: Dictionary) -> void:
	c.draw_set_transform(feet, 0.0, Vector2(zoom, zoom))
	var color := SimDisplay.slot_color(slot)
	StickmanDraw.draw_skeleton(c, skeleton, color, SimDisplay.slot_far_color(slot))
	StickmanDraw.draw_fist(c, skeleton, color)
	c.draw_set_transform(Vector2.ZERO)


## Une case de la planche : la pose tournée à droite puis à gauche, 480 x 360.
func _cell(c: CanvasItem, at: Vector2, pose: Array) -> void:
	var zoom := 2.5
	c.draw_string(ThemeDB.fallback_font, at + Vector2(12, 30), pose[0],
			HORIZONTAL_ALIGNMENT_LEFT, -1, 24, TEXT)
	for k in 2:
		var right := k == 0
		var feet := at + Vector2(120 + 240 * k, 322)
		var value: int = pose[4]
		if pose[1] == 9:
			# La plateforme, du côté où le joueur la tient ; son flanc est à 14 px du milieu.
			var x := feet.x + (14.0 if right else -14.0) * zoom
			var width := 34.0 * zoom
			c.draw_rect(Rect2(x if right else x - width, feet.y + value * zoom, width,
					16.0 * zoom), SOLID)
		elif not pose[3]:
			c.draw_rect(Rect2(feet.x - 80, feet.y, 160, 4), SOLID)
		_stickman(c, feet, zoom, 0 if right else 3,
				SimDisplay.preview_last_stand_skeleton(pose[1], pose[2], right, pose[3], value))
		# La boîte de collision, en filet discret.
		c.draw_rect(Rect2(feet + Vector2(-14, -96) * zoom, Vector2(28, 96) * zoom),
				Color(TEXT, 0.35), false, 1.0)


func _sheet(page: Array) -> Callable:
	return func(c: CanvasItem) -> void:
		c.draw_rect(Rect2(0, 0, 1920, 1080), BACKGROUND)
		for i in page.size():
			_cell(c, Vector2(480 * (i % 4), 360 * (i / 4)), page[i])


## Huit joueurs en pleine mêlée, à la taille du jeu (zoom 110/96), sur la plateforme.
func _melee(c: CanvasItem) -> void:
	c.draw_rect(Rect2(0, 0, 1920, 1080), BACKGROUND)
	c.draw_set_transform(Vector2.ZERO, 0.0, Vector2(ZOOM, ZOOM))
	c.draw_rect(PLATFORM, SOLID)
	c.draw_set_transform(Vector2.ZERO)
	# [case, pieds (px de simulation), état, coup, droite, en l'air, valeur]
	var fighters := [
		[0, Vector2(560, 560), 3, 0, true, false, 0],
		[1, Vector2(626, 532), 7, 0, false, true, 0],
		[2, Vector2(720, 560), 2, 0, false, false, 30],
		[3, Vector2(808, 560), 5, 0, true, false, 0],
		[4, Vector2(858, 560), 3, 1, false, false, 0],
		[5, Vector2(930, 470), 3, 2, true, true, 0],
		[6, Vector2(1010, 560), 6, 0, false, false, 0],
		[7, Vector2(1552, 646), 9, 0, false, true, -86],
	]
	for f: Array in fighters:
		_stickman(c, f[1] * ZOOM, ZOOM, f[0],
				SimDisplay.preview_last_stand_skeleton(f[2], f[3], f[4], f[5], f[6]))
	c.draw_set_transform(Vector2.ZERO, 0.0, Vector2(ZOOM, ZOOM))
	StickmanDraw.draw_burst(c, SimDisplay.preview_last_stand_burst(90, 10),
			SimDisplay.slot_color(1))
	c.draw_set_transform(Vector2.ZERO)


## L'éclatement d'un joueur tombé à gauche de la plateforme, à six âges.
func _bursts(c: CanvasItem) -> void:
	c.draw_rect(Rect2(0, 0, 1920, 1080), BACKGROUND)
	c.draw_set_transform(Vector2.ZERO, 0.0, Vector2(ZOOM, ZOOM))
	c.draw_rect(PLATFORM, SOLID)
	var ages := [1, 5, 10, 16, 22, 27]
	for i in ages.size():
		var x := 120 + 280 * i
		StickmanDraw.draw_burst(c, SimDisplay.preview_last_stand_burst(x, ages[i]),
				SimDisplay.slot_color(i))
		c.draw_string(ThemeDB.fallback_font, Vector2(x - 30, 600), "age %d" % ages[i],
				HORIZONTAL_ALIGNMENT_LEFT, -1, 22, TEXT)
	c.draw_set_transform(Vector2.ZERO)


func _run() -> void:
	for page in POSES.size():
		var image: Image = await _render(_sheet(POSES[page]))
		_save(image, "planche-%d" % (page + 1))
		for i in POSES[page].size():
			var cell := Rect2i(480 * (i % 4), 360 * (i / 4), 480, 360)
			_save(image.get_region(cell), "pose-%s" % POSES[page][i][0])
	_save(await _render(_melee), "melee")
	_save(await _render(_bursts), "eclatement")
	if _arg("only", "") != "planches":
		await _play()
	get_tree().quit()


# ---------------------------------------------------------------- la vraie scène

var _main: Node
var _sim: SimDisplay


func _advance(steps: int) -> void:
	var goal := _sim.step_count() + steps
	while _sim.step_count() < goal:
		_main._process(STEP)
		await get_tree().process_frame


func _shot(name: String) -> void:
	await get_tree().process_frame
	await get_tree().process_frame
	_save(get_viewport().get_texture().get_image(), name)


func _key(code: Key) -> void:
	for down in [true, false]:
		var ev := InputEventKey.new()
		ev.physical_keycode = code
		ev.keycode = code
		ev.pressed = down
		Input.parse_input_event(ev)
		Input.flush_buffered_events()


## Une vraie manche à 8 : le joueur 1 charge, frappe, pare, s'accroche au rebord puis tombe.
func _play() -> void:
	_main = load("res://main.tscn").instantiate()
	add_child(_main)
	_main.set_process(false)
	_sim = _main._sim
	_main.get_node("InputReader").notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
	_main.silence()
	_key(KEY_F8)
	await _advance(20)
	_sim.test_set_input(0, 0, 0, 0)
	_sim.test_set_action(2)
	await _advance(40)
	await _shot("jeu-1-charge")
	_sim.test_set_action(0)
	await _advance(2)
	await _shot("jeu-2-coup")
	await _advance(30)
	_sim.test_set_parry(2)
	await _advance(3)
	await _shot("jeu-3-parade")
	await _advance(12)
	await _shot("jeu-4-parade-ratee")
	await _advance(30)
	# Vers la droite jusqu'à quitter la plateforme, puis on revient se placer le long du flanc
	# pendant la chute : il s'y accroche.
	var edge: float = _sim.last_stand_platform()["platform"].end.x
	var grabbed := false
	while not grabbed and _sim.step_count() < 500:
		var x: float = _sim.player_feet_px(0).x
		var h := 1 if x < edge + 18.0 else (-1 if x > edge + 26.0 else 0)
		_sim.test_set_input(h, 0, 0, 0)
		await _advance(1)
		var y: float = _sim.player_feet_px(0).y
		grabbed = y > 600.0 and absf(y - _sim.player_feet_px(0).y) < 0.1 \
				and absf(_sim.player_velocity_px(0).y) < 0.1
	print("ACCROCHE %s %s" % [grabbed, _sim.player_feet_px(0)])
	_sim.test_set_input(0, 0, 0, 0)
	await _advance(10)
	await _shot("jeu-5-accroche")
	# Il lâche au bout d'une seconde et tombe : éclatement.
	while _sim.player_drawn(0) and _sim.step_count() < 700:
		await _advance(1)
	await _advance(9)
	await _shot("jeu-6-eclatement")
	_sim.test_clear_input()

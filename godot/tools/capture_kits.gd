extends Node
## Outil de développement (spec 004) : joue la VRAIE scène (main.tscn) avec des entrées injectées
## et écrit des images pour relire les kits d'animation à l'œil. Ne fait partie ni du jeu ni de la
## CI. À lancer avec une fenêtre (pas --headless) :
##   godot --path godot res://tools/capture_kits.tscn -- --scenario=sandbox|sabre --out=<dossier>
##         [--anim-kit=souple|sec|lourd]
## Un pas de simulation par image (temps fixe de 1/60 s : le script appelle lui-même la boucle).
## Écrit, dans <dossier> :
##   <scenario>-<kit>-plein.png : une image entière du jeu à un moment parlant ;
##   <scenario>-<kit>-<marque>.png : une planche de vignettes autour du stickman, une par pas
##   (ou tous les deux pas), à partir d'un événement (début de la course, du saut, de l'atterris-
##   sage ; préparation, coup, parade au Sabre). Les vignettes sont rognées sur l'écran, sans
##   retouche : on y voit exactement ce que dessine le jeu.

const STEP := 1.0 / 60.0

var _main: Node
var _sim: SimDisplay
var _frame := 0
var _scenario := "sandbox"
var _out := ""
var _kit := "souple"
## Une vignette par image : Image rognée autour du stickman 0 (et du 1 au Sabre).
var _crops: Array[Image] = []
## Marques : [nom, image de départ, nombre de vignettes, pas entre deux vignettes].
var _marks: Array = []
var _full_at := -1
var _full_taken := false
var _last_pose := -1
var _last_action := ""
var _waiting_land := false


func _arg(name: String, default: String) -> String:
	for a in OS.get_cmdline_user_args():
		if a.begins_with("--%s=" % name):
			return a.substr(name.length() + 3)
	return default


func _ready() -> void:
	_scenario = _arg("scenario", "sandbox")
	_out = _arg("out", "")
	_main = load("res://main.tscn").instantiate()
	add_child(_main)
	_main.set_process(false)
	_sim = _main._sim
	_kit = _sim.anim_kit_name()
	_main.get_node("InputReader").notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
	if _scenario == "sabre":
		_key(KEY_F4, true)
		_key(KEY_F4, false)
	DirAccess.make_dir_recursive_absolute(_out)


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


func _click(down: bool) -> void:
	var ev := InputEventMouseButton.new()
	ev.button_index = MOUSE_BUTTON_LEFT
	ev.pressed = down
	ev.position = Vector2(960, 540)
	Input.parse_input_event(ev)
	Input.flush_buffered_events()


func _mark(name: String, count: int, stride: int) -> void:
	_marks.append([name, _frame - 1, count, stride])


func _process(_delta: float) -> void:
	_main._process(STEP)
	_frame += 1
	_crops.append(_crop())
	var pose := _sim.player_pose(0)
	if _scenario == "sandbox":
		_drive_sandbox(pose)
	else:
		_drive_sabre()
	_last_pose = pose
	if _full_at >= 0 and _frame == _full_at + 1 and not _full_taken:
		_full_taken = true
		get_viewport().get_texture().get_image().save_png("%s/%s-%s-plein.png" % [_out, _scenario, _kit])
	if _frame > (230 if _scenario == "sandbox" else 330):
		_finish()


func _drive_sandbox(pose: int) -> void:
	match _frame:
		25:
			_key(KEY_D, true)
			_mark("course", 14, 1)
		70:
			_tap(KEY_SPACE)
			_mark("saut", 16, 1)
			_waiting_land = true
		80:
			_full_at = 80
		130:
			_key(KEY_D, false)
		140:
			_tap(KEY_SPACE)
	# L'atterrissage : première pose « atterrissage » (5) ou retour au sol après le saut.
	if _waiting_land and pose == 5 and _last_pose != 5:
		_waiting_land = false
		_mark("atterrissage", 14, 1)


func _drive_sabre() -> void:
	match _frame:
		40:
			_click(true)
			_click(false)
			_mark("attaque", 16, 2)
			_full_at = 51
		100:
			_tap(KEY_SHIFT)
			_mark("parade", 16, 1)
		140:
			_key(KEY_D, true)
			_mark("course-sabre", 14, 1)
		180:
			_key(KEY_D, false)
			_tap(KEY_SPACE)
			_mark("saut-sabre", 16, 1)
		230:
			_key(KEY_S, true)
			_mark("garde-basse", 12, 1)
			_key(KEY_S, false)


## Vignette autour des stickmen (au Sabre : les deux, pour voir lames et garde).
func _crop() -> Image:
	var img := get_viewport().get_texture().get_image()
	img.convert(Image.FORMAT_RGBA8)
	var t := get_viewport().get_final_transform() * get_viewport().get_canvas_transform()
	var feet: Vector2 = t * _sim.player_feet_px(0)
	var w := 240 if _scenario == "sabre" else 180
	var rect := Rect2i(int(feet.x) - w / 2, int(feet.y) - 230, w, 270)
	rect = rect.intersection(Rect2i(Vector2i.ZERO, img.get_size()))
	var out := Image.create(w, 270, false, Image.FORMAT_RGBA8)
	out.fill(Color("#1E2230"))
	if rect.size.x > 0 and rect.size.y > 0:
		out.blit_rect(img, rect, Vector2i(rect.position.x - (int(feet.x) - w / 2),
				rect.position.y - (int(feet.y) - 230)))
	return out


func _finish() -> void:
	for m in _marks:
		var name: String = m[0]
		var start: int = m[1]
		var count: int = m[2]
		var stride: int = m[3]
		var cols := 8
		var rows := (count + cols - 1) / cols
		var w := _crops[0].get_width()
		var h := _crops[0].get_height()
		var sheet := Image.create(cols * w, rows * h, false, Image.FORMAT_RGBA8)
		sheet.fill(Color.BLACK)
		for i in count:
			var idx := start + i * stride
			if idx >= _crops.size():
				break
			sheet.blit_rect(_crops[idx], Rect2i(0, 0, w, h), Vector2i((i % cols) * w, (i / cols) * h))
		sheet.save_png("%s/%s-%s-%s.png" % [_out, _scenario, _kit, name])
	print("CAPTURE done: %s %s, %d marks" % [_scenario, _kit, _marks.size()])
	get_tree().quit()

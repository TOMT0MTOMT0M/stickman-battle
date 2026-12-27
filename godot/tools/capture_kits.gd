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
	DirAccess.make_dir_recursive_absolute(_out)
	if _scenario == "cles":
		_keys_sheet()
		return
	if _scenario == "accents":
		_accents_sheets()
		return
	if _scenario == "polies":
		_polished_sheets()
		return
	if _scenario == "polies-sabre":
		_polished_sabre_sheets()
		return
	_main = load("res://main.tscn").instantiate()
	add_child(_main)
	_main.set_process(false)
	_sim = _main._sim
	_kit = _sim.anim_kit_name()
	_main.get_node("InputReader").notification(Node.NOTIFICATION_APPLICATION_FOCUS_IN)
	if _scenario == "sabre":
		_key(KEY_F4, true)
		_key(KEY_F4, false)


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


func _click(down: bool, button := MOUSE_BUTTON_LEFT) -> void:
	var ev := InputEventMouseButton.new()
	ev.button_index = button
	ev.pressed = down
	ev.position = Vector2(960, 540)
	Input.parse_input_event(ev)
	Input.flush_buffered_events()


func _mark(name: String, count: int, stride: int) -> void:
	_marks.append([name, _frame - 1, count, stride])


## Planche statique des poses clés du Sabre, qui sont les mêmes sous les trois kits : garde,
## préparation, coup, récupération, parade, parade ratée, désarmé, coup plongeant. Le
## désarmé n'arrive jamais au Sabre local (l'adversaire n'y pare pas) : il ne se voit qu'ici.
func _keys_sheet() -> void:
	var canvas := Node2D.new()
	canvas.draw.connect(func() -> void:
		var StickmanDraw := preload("res://stickman_draw.gd")
		canvas.draw_rect(Rect2(0, 0, 1920, 1080), Color("#1E2230"))
		var names := ["garde", "préparation", "coup", "récupération",
				"parade", "parade ratée", "désarmé", "plongeant"]
		# [action, en l'air]
		var specs := [[0, false], [1, false], [2, false], [3, false], [4, false], [5, false],
				[6, false], [2, true]]
		for i in specs.size():
			var sp: Array = specs[i]
			var sk := SimDisplay.preview_sabre_skeleton(sp[0], sp[1], true)
			var at := Vector2(150 + (i % 5) * 360, 330 + (i / 5) * 420)
			var moved := {}
			for key in sk:
				moved[key] = sk[key]
			var shift := func(v: Variant) -> Variant:
				if v is Vector2:
					return v + at
				if v is PackedVector2Array:
					var out := PackedVector2Array()
					for q in v:
						out.append(q + at)
					return out
				return v
			moved["head"] = shift.call(sk["head"])
			for key in ["far", "body", "near"]:
				var lines := []
				for line in sk[key]:
					lines.append(shift.call(line))
				moved[key] = lines
			moved["blade"] = shift.call(sk["blade"])
			moved["crossguard"] = shift.call(sk["crossguard"])
			StickmanDraw.draw_skeleton(canvas, moved, SimDisplay.slot_color(0), SimDisplay.slot_far_color(0))
			StickmanDraw.draw_blade(canvas, moved, Color("#D9DEE8"))
			canvas.draw_string(ThemeDB.fallback_font, at + Vector2(-90, 60), names[i],
					HORIZONTAL_ALIGNMENT_CENTER, 180, 28, Color("#8A90A0")))
	add_child(canvas)
	for i in 3:
		await get_tree().process_frame
	get_viewport().get_texture().get_image().save_png("%s/sabre-poses-cles.png" % _out)
	print("CAPTURE done: poses cles")
	get_tree().quit()


## Planches des trois accents (spec 009, réponse 78), une image par accent : une ligne par kit,
## une colonne par pas de l'accent (0, 1, 2...), la dernière colonne « sans accent » (âge où il ne
## reste rien). Même assemblage que le jeu (SimDisplay.preview_accent_skeleton).
func _accents_sheets() -> void:
	var StickmanDraw := preload("res://stickman_draw.gd")
	# [fichier, colonnes [genre, âge], titre] ; genre 0 poussée, 1 coup actif, 2 récupération,
	# 3 désarmement. Le premier pas hors de la courbe (âge 99) est le dessin sans accent.
	var sheets := [
		["accent-poussee", [[0, 99], [0, 0], [0, 1], [0, 2], [0, 3], [0, 4]],
				"poussée du saut : sans accent, puis pas 0 à 4 du saut"],
		["accent-fente", [[1, 99], [1, 0], [1, 1], [2, 0], [2, 2], [2, 4]],
				"fente : sans accent, coup actif pas 0 et 1, récupération pas 0, 2 et 4"],
		["accent-choc", [[3, 99], [3, 0], [3, 1], [3, 2], [3, 3], [3, 5]],
				"choc du désarmement : sans accent, puis pas 0, 1, 2, 3 et 5 de l'étourdi"],
	]
	for sheet in sheets:
		var canvas := Node2D.new()
		var cols: Array = sheet[1]
		var title: String = sheet[2]
		canvas.draw.connect(func() -> void:
			canvas.draw_rect(Rect2(0, 0, 1920, 1080), Color("#1E2230"))
			canvas.draw_string(ThemeDB.fallback_font, Vector2(40, 50), title,
					HORIZONTAL_ALIGNMENT_LEFT, -1, 30, Color("#D9DEE8"))
			var kits := ["souple", "sec", "lourd"]
			for r in 3:
				for c in cols.size():
					var k: int = cols[c][0]
					var age: int = cols[c][1]
					var sk := SimDisplay.preview_accent_skeleton(k, age, true, kits[r])
					var at := Vector2(200 + c * 290, 400 + r * 320)
					canvas.draw_set_transform(at, 0.0, Vector2(2.2, 2.2))
					StickmanDraw.draw_skeleton(canvas, sk, SimDisplay.slot_color(0),
							SimDisplay.slot_far_color(0))
					if sk.has("blade"):
						StickmanDraw.draw_blade(canvas, sk, Color("#D9DEE8"))
					canvas.draw_set_transform(Vector2.ZERO, 0.0, Vector2.ONE)
					var label := "sans accent" if age >= 99 else "pas %d" % age
					if c == 0:
						label = "%s : %s" % [kits[r], label]
					canvas.draw_string(ThemeDB.fallback_font, at + Vector2(-70, 40), label,
							HORIZONTAL_ALIGNMENT_LEFT, -1, 22, Color("#8A90A0")))
		add_child(canvas)
		for i in 3:
			await get_tree().process_frame
		get_viewport().get_texture().get_image().save_png("%s/%s.png" % [_out, sheet[0]])
		canvas.queue_free()
	print("CAPTURE done: accents")
	get_tree().quit()


## Planches des animations de mouvement polies (spec 011) : une image par animation, une ligne
## par kit, une colonne par pas choisi de la scène. Même assemblage que le jeu
## (SimDisplay.preview_motion : animateur du kit puis compose). Appelé avec --scenario=polies,
## --only=<nom> pour une seule planche.
func _polished_sheets() -> void:
	var StickmanDraw := preload("res://stickman_draw.gd")
	# [fichier, scène, pas, titre]. Un pas = 1/60 s.
	var sheets := [
		["polies-respiration", "respiration", [0, 15, 30, 45, 60, 75, 90, 105],
				"respiration : âge 0, 15, 30... (cycle de 120 pas)"],
		["polies-depart", "depart", [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 14],
				"départ de course : pas 1 (arrêt), puis 2 = première image de la course"],
		["polies-arret", "arret", [6, 7, 8, 9, 10, 11, 12, 13, 14, 16],
				"arrêt : pas 7 = dernière image de course, 8 = première de l'arrêt"],
		["polies-saut", "saut", [1, 2, 3, 4, 5, 6, 8, 12, 18, 24, 28, 32, 35],
				"saut : pas 2 = première image du saut ; 24 = chute"],
		["polies-atterrissage", "saut", [34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 45, 48],
				"atterrissage : pas 36 = image du contact"],
		["polies-double-saut", "double", [9, 10, 11, 14, 18, 21, 22, 23, 24, 25, 27, 32],
				"double saut : pas 10 = première image de la boule"],
		["polies-dash", "dash", [1, 2, 3, 4, 6, 8, 9, 10, 11, 12, 13, 16],
				"dash : pas 2 à 10 (9 images), freinage au pas 10"],
		["polies-glissade", "glissade", [3, 4, 5, 6, 8, 12, 20, 30, 33, 34, 35, 37],
				"glissade au sol : pas 4 = première image"],
		["polies-mur", "mur", [1, 2, 4, 8, 14, 21, 22, 23, 24, 25, 26, 28, 32],
				"glissade au mur (pas 2 à 21), saut mural (pas 22 à 35)"],
		["polies-plafond", "plafond", [1, 2, 6, 10, 14, 18, 22, 26, 30, 34, 38, 46],
				"accroche au plafond : pas 2 = accroche, 46 = lâcher"],
	]
	var only := _arg("only", "")
	var kits := ["souple", "sec", "lourd"]
	var scale := 2.1
	for sheet in sheets:
		if only != "" and sheet[0] != only:
			continue
		var canvas := Node2D.new()
		var steps: Array = sheet[2]
		var title: String = sheet[3]
		canvas.draw.connect(func() -> void:
			canvas.draw_rect(Rect2(0, 0, 1920, 1080), Color("#1E2230"))
			canvas.draw_string(ThemeDB.fallback_font, Vector2(30, 40), title,
					HORIZONTAL_ALIGNMENT_LEFT, -1, 26, Color("#D9DEE8"))
			var cell := 1860.0 / steps.size()
			for r in 3:
				var base_y := 330.0 + r * 330.0
				canvas.draw_line(Vector2(20, base_y), Vector2(1900, base_y), Color("#3A4156"), 2.0)
				canvas.draw_string(ThemeDB.fallback_font, Vector2(30, base_y + 28), kits[r],
						HORIZONTAL_ALIGNMENT_LEFT, -1, 22, Color("#8A90A0"))
				for c in steps.size():
					var sk := SimDisplay.preview_motion(sheet[1], steps[c], kits[r])
					if not sk.has("head"):
						continue
					var at := Vector2(30 + cell * (c + 0.5), base_y)
					# Le mur se lit sur la planche : à droite en glissade, à gauche au saut mural.
					var pose: int = sk["pose"]
					if pose == 8 or pose == 9:
						var wx := (14.0 if pose == 8 else -14.0) * scale
						canvas.draw_line(at + Vector2(wx, 0), at + Vector2(wx, -130 * scale),
								Color("#8A90A0"), 2.0)
					if pose == 10:
						canvas.draw_line(at + Vector2(-60, -96 * scale), at + Vector2(60, -96 * scale),
								Color("#8A90A0"), 2.0)
					canvas.draw_set_transform(at, 0.0, Vector2(scale, scale))
					StickmanDraw.draw_skeleton(canvas, sk, SimDisplay.slot_color(0),
							SimDisplay.slot_far_color(0))
					canvas.draw_set_transform(Vector2.ZERO, 0.0, Vector2.ONE)
					if r == 0:
						canvas.draw_string(ThemeDB.fallback_font, Vector2(at.x - 12, 70),
								str(steps[c]), HORIZONTAL_ALIGNMENT_LEFT, -1, 20, Color("#8A90A0")))
		add_child(canvas)
		for i in 3:
			await get_tree().process_frame
		get_viewport().get_texture().get_image().save_png("%s/%s.png" % [_out, sheet[0]])
		canvas.queue_free()
	print("CAPTURE done: polies")
	get_tree().quit()


## Planches des poses polies du Sabre (spec 011, tâche 3) : une image par pose, une ligne par kit,
## une colonne par pas de l'état. Même assemblage que le jeu (SimDisplay.preview_sabre_pose :
## compose, accents, lame et traînée). --only=<nom> pour une seule planche.
func _polished_sabre_sheets() -> void:
	var StickmanDraw := preload("res://stickman_draw.gd")
	# [fichier, scène, pas depuis le début de l'état, titre]
	var sheets := [
		["polies-sabre-preparation", "preparation", [0, 1, 2, 3, 5, 8],
				"préparation : épée tirée en arrière, corps armé (pas 0 = garde)"],
		["polies-sabre-coup", "coup", [0, 1, 2],
				"coup actif (3 pas) : fente, bras validé, traînée sur les deux premiers pas"],
		["polies-sabre-recuperation", "recuperation", [0, 2, 4, 6, 9, 14],
				"récupération : retour en garde"],
		["polies-sabre-parade", "parade", [0, 1, 2, 4, 6, 10, 13],
				"parade : lame verticale d'un coup, léger pas en arrière"],
		["polies-sabre-parade-ratee", "parade-ratee", [0, 1, 2, 6, 12, 17],
				"parade ratée : pieds immobiles sur les 18 pas"],
		["polies-sabre-etourdi", "etourdi", [0, 1, 2, 4, 6, 10, 20],
				"étourdi : épée arrachée à l'impact, puis figé penché, lame basse en arrière"],
		["polies-sabre-choc", "choc", [0, 1, 2, 3, 5, 8],
				"choc : lame arrêtée net, le corps part en arrière"],
		["polies-sabre-plongeant-haut", "plongeant-haut", [0, 4, 8],
				"plongeant, préparation : prise à deux mains au sommet, lame levée vers l'avant"],
		["polies-sabre-plongeant", "plongeant", [0, 1, 2],
				"plongeant, coup : lame de 58 px le long de l'avant, pointe sous les pieds"],
		["polies-sabre-touche", "touche", [0, 2, 4, 5, 7, 9, 12],
				"touché : tête en arrière, buste qui recule, jambe levée (flash blanc non montré)"],
		["polies-sabre-desarme", "desarme", [0, 1, 2, 3, 4, 6, 8],
				"désarmé (pas encore branché) : bras projeté, titube, debout mains basses"],
	]
	var only := _arg("only", "")
	var kits := ["souple", "sec", "lourd"]
	var scale := 2.1
	for sheet in sheets:
		if only != "" and sheet[0] != only:
			continue
		var canvas := Node2D.new()
		var steps: Array = sheet[2]
		var title: String = sheet[3]
		var scene: String = sheet[1]
		canvas.draw.connect(func() -> void:
			canvas.draw_rect(Rect2(0, 0, 1920, 1080), Color("#1E2230"))
			canvas.draw_string(ThemeDB.fallback_font, Vector2(30, 40), title,
					HORIZONTAL_ALIGNMENT_LEFT, -1, 26, Color("#D9DEE8"))
			var cell := 1860.0 / steps.size()
			for r in 3:
				var base_y := 330.0 + r * 330.0
				canvas.draw_line(Vector2(20, base_y), Vector2(1900, base_y), Color("#3A4156"), 2.0)
				canvas.draw_string(ThemeDB.fallback_font, Vector2(30, base_y + 28), kits[r],
						HORIZONTAL_ALIGNMENT_LEFT, -1, 22, Color("#8A90A0"))
				for c in steps.size():
					var sk := SimDisplay.preview_sabre_pose(scene, steps[c], true, kits[r])
					if not sk.has("head"):
						continue
					var at := Vector2(30 + cell * (c + 0.5), base_y)
					# Les limites de la boîte du corps (28 px de large) : deux repères discrets.
					for bx in [-14.0, 14.0]:
						canvas.draw_line(at + Vector2(bx * scale, 0), at + Vector2(bx * scale, -96 * scale),
								Color("#2A3042"), 1.0)
					canvas.draw_set_transform(at, 0.0, Vector2(scale, scale))
					StickmanDraw.draw_skeleton(canvas, sk, SimDisplay.slot_color(0),
							SimDisplay.slot_far_color(0))
					if sk.has("blade"):
						StickmanDraw.draw_blade(canvas, sk, Color("#D9DEE8"))
					canvas.draw_set_transform(Vector2.ZERO, 0.0, Vector2.ONE)
					if r == 0:
						canvas.draw_string(ThemeDB.fallback_font, Vector2(at.x - 12, 70),
								str(steps[c]), HORIZONTAL_ALIGNMENT_LEFT, -1, 20, Color("#8A90A0")))
		add_child(canvas)
		for i in 3:
			await get_tree().process_frame
		get_viewport().get_texture().get_image().save_png("%s/%s.png" % [_out, sheet[0]])
		canvas.queue_free()
	print("CAPTURE done: polies-sabre")
	get_tree().quit()


func _process(_delta: float) -> void:
	if _main == null:
		return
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
			_click(true, MOUSE_BUTTON_RIGHT)
			_click(false, MOUSE_BUTTON_RIGHT)
			_mark("parade", 16, 1)
		114:
			_mark("parade-ratee", 14, 2)
		140:
			_key(KEY_D, true)
			_mark("course-sabre", 14, 1)
		180:
			_key(KEY_D, false)
			_tap(KEY_SPACE)
			_mark("saut-sabre", 16, 1)
		190:
			_click(true)
			_click(false)
			_mark("plongeant", 14, 2)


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

extends Node2D
## Outil de développement : planche des poses du stickman, pour relire le dessin à l'œil.
## Ne fait partie ni du jeu ni de la CI. Les points viennent du pont (SimDisplay.preview_skeleton,
## le même code que le jeu), ce script ne fait que les placer sur le fond #1E2230.
##
## Sortie en PNG avec le mode Movie Maker (1920 x 1080), une page par lancement :
##   godot --path godot --write-movie <dossier>/page1.png --fixed-fps 60 --quit-after 3 \
##       res://tools/pose_sheet.tscn -- --page=1
## Pages : 1 = onze poses, deux sens, avec et sans la boîte ; 2 = dash, étirement, écrasement ;
## 3 = trait de recharge ; 4 = quatre poses agrandies (zoom x3) pour voir le trait de près.

const StickmanDraw := preload("res://stickman_draw.gd")
const BACKGROUND := Color("#1E2230")
const SOLID := Color("#F2F2F2")
## Boîte de debug, comme main.gd.
const BODY_BOX := Color("#8A90A0")
const LABEL := Color("#8A90A0")
const COLUMN := 168.0
const MARGIN := 40.0

var _page := 1
## Page 4 : poses à agrandir, par défaut arrêt, course, glissade, dash (--poses=2,3,4,5 pour d'autres).
var _closeup: Array[int] = [0, 1, 7, 6]
var _zoom: float = SimDisplay.display_zoom()
var _font: Font = ThemeDB.fallback_font


func _ready() -> void:
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--page="):
			_page = int(arg.get_slice("=", 1))
		elif arg.begins_with("--poses="):
			_closeup.clear()
			for s in arg.get_slice("=", 1).split(","):
				_closeup.append(int(s))


func _draw() -> void:
	draw_rect(Rect2(0, 0, 1920, 1080), BACKGROUND)
	match _page:
		1:
			_page_poses()
		2:
			_page_motion()
		3:
			_page_bars()
		5:
			_page_motion2()
		4:
			_page_closeup()


## Un stickman posé sur un sol court, aux pieds (`feet`, en px d'écran). `scale` : zoom de la
## planche (1,354 = le jeu en 1080p).
func _figure(feet: Vector2, scale: float, pose: int, right: bool, age: int, land_age: int,
		dash: Vector2i, with_box: bool, color: Color = SimDisplay.slot_color(0)) -> void:
	var skeleton := SimDisplay.preview_skeleton(pose, right, age, land_age, dash)
	var far := SimDisplay.slot_far_color(0)
	draw_set_transform(feet, 0.0, Vector2(scale, scale))
	# Décor minimal pour lire les poses de contact : sol, plafond, mur (px de simulation).
	draw_line(Vector2(-22, 0.5), Vector2(22, 0.5), SOLID, 1.0 / scale)
	if pose == 10:
		draw_line(Vector2(-22, -96.5), Vector2(22, -96.5), SOLID, 1.0 / scale)
	if pose == 8:
		var wall := 14.5 if right else -14.5
		draw_line(Vector2(wall, -110), Vector2(wall, 0), SOLID, 1.0 / scale)
	if pose == 9:
		var wall := -14.5 if right else 14.5
		draw_line(Vector2(wall, -110), Vector2(wall, 0), SOLID, 1.0 / scale)
	if with_box:
		var height := 48.0 if pose == 7 else 96.0
		draw_rect(Rect2(-14, -height, 28, height), BODY_BOX, false, 1.0 / scale)
	StickmanDraw.draw_skeleton(self, skeleton, color, far)
	draw_set_transform(Vector2.ZERO, 0.0, Vector2.ONE)


func _text(at: Vector2, text: String) -> void:
	draw_string(_font, at, text, HORIZONTAL_ALIGNMENT_LEFT, -1, 16, LABEL)


func _page_poses() -> void:
	_text(Vector2(MARGIN, 30), "Page 1 - onze poses. Lignes : droite, droite + boite, gauche, gauche + boite (zoom 130/96)")
	var rows := [[true, false], [true, true], [false, false], [false, true]]
	for row in rows.size():
		var feet_y := 290.0 + 250.0 * row
		for pose in 11:
			var x := MARGIN + COLUMN * (pose + 0.5)
			# Âge 8 : cycle de course et d'accroche à mi-course, plus d'étirement.
			_figure(Vector2(x, feet_y), _zoom, pose, rows[row][0], 8, -1, Vector2i(1, 0), rows[row][1])
			if row == 0:
				_text(Vector2(x - 40, 90), SimDisplay.pose_name(pose))


func _page_motion() -> void:
	_text(Vector2(MARGIN, 30), "Page 2 - dash (8 directions), etirement du saut (images 1 a 5, puis repos), ecrasement")
	# Dash : 8 directions, avec la boîte.
	var dirs: Array[Vector2i] = [Vector2i(1, 0), Vector2i(1, -1), Vector2i(0, -1), Vector2i(-1, -1),
			Vector2i(-1, 0), Vector2i(-1, 1), Vector2i(0, 1), Vector2i(1, 1)]
	for i in dirs.size():
		var d := dirs[i]
		var x := MARGIN + COLUMN * (i + 0.5)
		# Le dash est dessiné dans le sens horizontal de dash_dir, du regard (ici la droite) s'il
		# n'en a pas.
		_figure(Vector2(x, 250), _zoom, 6, d.x >= 0, 3, -1, d, true)
		_text(Vector2(x - 30, 60), "dash %d,%d" % [d.x, d.y])
	# Étirement : saut, âge 0 à 4, puis âge 8 (repos).
	for i in 6:
		var x := MARGIN + COLUMN * (i + 0.5)
		var age := i if i < 5 else 8
		_figure(Vector2(x, 480), _zoom, 2, true, age, -1, Vector2i.ZERO, true)
		_text(Vector2(x - 30, 330), "saut age %d" % age)
	# Écrasement : atterrissage (pose Land), images 0 à 5.
	for i in 6:
		var x := MARGIN + COLUMN * (i + 0.5)
		_figure(Vector2(x, 740), _zoom, 5, true, i, i, Vector2i.ZERO, true)
		_text(Vector2(x - 30, 590), "land +%d" % i)
	# Arrêt écrasé (atterrissage sans direction ni pose Land : cas d'une pose Idle de passage).
	for i in 6:
		var x := MARGIN + COLUMN * (i + 0.5)
		_figure(Vector2(x, 1000), _zoom, 0, true, 0, i, Vector2i.ZERO, true)
		_text(Vector2(x - 30, 850), "idle +%d" % i)


func _page_motion2() -> void:
	_text(Vector2(MARGIN, 30), "Page 5 - saut mural (etirement), course + ecrasement (J20), atterrissage vers la gauche")
	for i in 6:
		var x := MARGIN + COLUMN * (i + 0.5)
		var age := i if i < 5 else 8
		_figure(Vector2(x, 250), _zoom, 9, true, age, -1, Vector2i.ZERO, true)
		_text(Vector2(x - 30, 100), "mural age %d" % age)
		_figure(Vector2(x, 560), _zoom, 1, true, 0, i, Vector2i.ZERO, true)
		_text(Vector2(x - 30, 410), "run+land +%d" % i)
		_figure(Vector2(x, 870), _zoom, 5, false, i, i, Vector2i.ZERO, true)
		_text(Vector2(x - 30, 720), "land gauche +%d" % i)
	# Course : huit images d'un cycle de 24, pour voir la foulée.
	for i in 8:
		var x := 1100.0 + 100.0 * i
		_figure(Vector2(x, 250), _zoom * 0.77, 1, true, i * 3, -1, Vector2i.ZERO, false)
		_text(Vector2(x - 20, 100), "run %d" % (i * 3))


func _page_bars() -> void:
	_text(Vector2(MARGIN, 30), "Page 3 - trait de recharge : pret (0), mi-recharge (45), vide (90), sous le stickman")
	var cooldowns := [0, 45, 90]
	for i in cooldowns.size():
		var x := 400.0 + 560.0 * i
		var feet := Vector2(x, 700)
		_figure(feet, _zoom, 0, true, 20, -1, Vector2i.ZERO, false)
		draw_set_transform(feet, 0.0, Vector2(_zoom, _zoom))
		var bar := SimDisplay.preview_recharge_bar(Vector2.ZERO)
		StickmanDraw.draw_recharge_bar(self, bar, SimDisplay.recharge_fill_for(cooldowns[i]),
				SimDisplay.stroke_px(), SimDisplay.slot_color(0), SimDisplay.slot_far_color(0))
		draw_set_transform(Vector2.ZERO, 0.0, Vector2.ONE)
		_text(Vector2(x - 80, 480), "recharge restante : %d" % cooldowns[i])
		# Le même trait avec une autre couleur : prevu pour le clignotement gris (tache 11).
	_text(Vector2(MARGIN, 900), "Largeur du trait en 1080p : %.2f px" % (SimDisplay.stroke_px() * _zoom))


func _page_closeup() -> void:
	_text(Vector2(MARGIN, 30), "Page 4 - zoom x3")
	var poses := _closeup
	for i in poses.size():
		var x := 250.0 + 470.0 * i
		_figure(Vector2(x, 700), _zoom * 3.0, poses[i], true, 8, -1, Vector2i(1, 0), true)
		_text(Vector2(x - 60, 150), SimDisplay.pose_name(poses[i]))

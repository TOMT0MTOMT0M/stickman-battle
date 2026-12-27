extends SceneTree
## Annonce de chute du Last Stand (spec 016, critère 12 ; ADR 0005, point 3) : un contour plein
## rouge-orangé autour de chaque morceau qui va tomber, à tous les paliers, sur l'arène plate et au
## Toit suspendu.
##
## 1. Le dessin (alert_draw.gd), avec un enregistreur : contour fermé, plein, jamais hors du morceau,
##    d'un nombre entier de vrais pixels ; un étage qui part en entier n'a qu'un contour.
## 2. La vraie scène, jusqu'à 50 s : entourés pendant les annonces, exactement les morceaux donnés
##    par le pont, dans un sol ; rien le reste du temps.
## Lancer : godot --headless --path godot --script res://tests/last_stand_alert_test.gd

const AlertDraw := preload("res://alert_draw.gd")
const Launch := preload("res://launch.gd")

const STEP := 1.0 / 60.0
const ZOOM := 110.0 / 96.0
const DANGER := Color("#FF5A1F")
## Paliers d'une manche, tous les 600 pas.
const SHRINKS := 5

var failures := 0
var sections_done := 0


## Garde les rectangles reçus et leur couleur.
class Recorder:
	extends RefCounted
	var shapes: Array[Rect2] = []
	var colors: Array[Color] = []

	func draw_rect(rect: Rect2, color: Color) -> void:
		shapes.append(rect)
		colors.append(color)


func _init() -> void:
	await process_frame
	_outline()
	_pieces()
	for arena in ["flat", "hanging_roof"]:
		await _whole_round(arena)
	_check(sections_done == 4, "every part of the test ran to its end (%d of 4)" % sections_done)
	if failures == 0:
		print("last stand alert ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


func _outline() -> void:
	# Une bande de la plateforme, une du toit, une plus fine que deux traits.
	for piece: Rect2 in [Rect2(138, 560, 105, 16), Rect2(628, 380, 42, 16), Rect2(628, 380, 3, 16)]:
		for stretch: float in [2.0 / 3.0, 1.0, 4.0 / 3.0, 2.0]:
			var what := "%s at %s" % [piece, stretch]
			var canvas := Recorder.new()
			AlertDraw.draw(canvas, [piece], Color(DANGER, 0.3), ZOOM, stretch)
			var area := 0.0
			var around := Rect2(piece.get_center(), Vector2.ZERO)
			for i in canvas.shapes.size():
				_check(piece.grow(0.001).encloses(canvas.shapes[i]), "%s: %s is out of the piece" % [what,
						canvas.shapes[i]])
				if canvas.colors[i].is_equal_approx(DANGER):
					area += canvas.shapes[i].get_area()
					around = around.merge(canvas.shapes[i])
			_check(around.is_equal_approx(piece), "%s: the outline goes around: %s" % [what, around])
			var width: float = AlertDraw.outline_width(ZOOM, stretch)
			var inside := (piece.size - Vector2.ONE * 2.0 * width).max(Vector2.ZERO)
			_check(absf(area - (piece.get_area() - inside.x * inside.y)) < 0.01,
					"%s: closed, without overlap (%s)" % [what, area])
			var pixels := width * ZOOM * stretch
			_check(pixels >= 2.0 and absf(pixels - roundf(pixels)) < 0.001, "%s: %s pixels" % [what, pixels])
	sections_done += 1


func _pieces() -> void:
	var platform := [Rect2(558, 560, 130, 16), Rect2(988, 560, 130, 16)]
	_check(AlertDraw.pieces(platform).size() == 2, "two ends, two outlines")
	var roof: Array = platform + [Rect2(796, 380, 42, 16), Rect2(838, 380, 42, 16)]
	var shown: Array[Rect2] = AlertDraw.pieces(roof)
	_check(shown.size() == 3 and shown[2] == Rect2(796, 380, 84, 16), "a whole roof is one piece: %s" % [shown])
	_check(AlertDraw.pieces([]).is_empty(), "nothing announced, nothing drawn")
	sections_done += 1


func _whole_round(arena: String) -> void:
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	main.set_process(false)
	main.silence()
	var sim: SimDisplay = main._sim
	var result := Launch.last_stand_local(sim, 8) if arena == "flat" else Launch.arena_local(sim, arena, false)
	main._after_new_game()
	_check(result["ok"] and sim.game_id() == 2, "%s: the game opens" % arena)
	var announced := 0
	for tier in range(1, SHRINKS + 1):
		var change := tier * 600
		for step: int in [change - 90, change - 59, change - 30, change - 1, change + 10]:
			while sim.step_count() < step:
				main._process(STEP * mini(5, step - sim.step_count()))
			await process_frame
			var what := "%s, step %d" % [arena, sim.step_count()]
			var view := sim.last_stand_platform()
			var asked: Array[Rect2] = AlertDraw.pieces(view["bands"])
			var shown: Array[Rect2] = main._drawn_alerts
			_check(shown == asked, "%s: drawn %s for %s" % [what, shown, asked])
			var expected := step > change - 60 and step < change
			_check(shown.is_empty() != expected, "%s: announced %s" % [what, shown])
			for piece in shown:
				var inside := false
				for floor_rect: Rect2 in view["floors"]:
					inside = inside or floor_rect.grow(0.001).encloses(piece)
				_check(inside, "%s: %s is in a floor" % [what, piece])
			announced += shown.size()
	# Trois images par annonce. Plate : 2 morceaux par palier. Toit : 2 de plus, et un seul au dernier.
	var pieces := 10 if arena == "flat" else 19
	_check(announced == 3 * pieces, "%s: %d pieces outlined over the round" % [arena, announced])
	main.queue_free()
	await process_frame
	sections_done += 1

extends RefCounted
## Trace la piste et les deux lasers de Hop à partir de ce que donne le pont
## (crates/sb_godot/src/hop_display.rs, `scene_dict`), en px de simulation. Aucune règle ici : les
## points, l'opacité du remplissage, la moitié qui passe devant et le rouge-orangé viennent de Rust ;
## ce fichier ne fait que tracer, dans l'ordre. `draw_back` avant les joueurs, `draw_front` après.
## L'éclatement d'un éliminé se trace avec StickmanDraw.draw_burst.

const StickmanDraw := preload("res://stickman_draw.gd")
## Le sol et ses repères sont neutres : ni rouge-orangé (danger) ni jaune (objectif).
const FLOOR := Color("#F2F2F2")
const DISC := Color("#2A3044")
const DISC_EDGE := Color("#505668")
const POST := Color("#8A90A0")
const SHADOW := Color("#12151F")
const PLUMB := Color("#8A90A0")
const TRAIL := Color("#8A90A0")
## Traits, en px de simulation.
const OUTLINE_PX := 2.0
const EDGE_PX := 1.5
const PLUMB_PX := 1.5
const TRAIL_PX := 4.0


## Le disque du sol prêt à tracer : sa face et son bord refermé. À faire une fois par partie.
static func make_disc(points: PackedVector2Array) -> Dictionary:
	if points.is_empty():
		return {}
	var edge := points.duplicate()
	edge.append(points[0])
	return {"face": points, "edge": edge}


## Tout ce qui est derrière les joueurs : le disque, ses repères (ombres, traînées), la piste, la
## moitié arrière des barres, puis le poteau.
static func draw_back(canvas: CanvasItem, scene: Dictionary, disc: Dictionary) -> void:
	if scene.is_empty() or disc.is_empty():
		return
	canvas.draw_colored_polygon(disc["face"], DISC)
	canvas.draw_polyline(disc["edge"], DISC_EDGE, EDGE_PX, true)
	canvas.draw_rect(scene["floor"], FLOOR)
	for half: Dictionary in scene["halves"]:
		_fan(canvas, half["shadow"], SHADOW)
		_trail(canvas, half["trail"])
	_halves(canvas, scene, false)
	canvas.draw_rect(scene["post"], POST)


## La moitié avant des barres, par-dessus les joueurs.
static func draw_front(canvas: CanvasItem, scene: Dictionary) -> void:
	if not scene.is_empty():
		_halves(canvas, scene, true)


static func _halves(canvas: CanvasItem, scene: Dictionary, front: bool) -> void:
	for half: Dictionary in scene["halves"]:
		if half["front"] != front:
			continue
		var fill: float = half["fill"]
		# Plein, le laser a la même teinte des deux côtés : il est (presque) dans le plan.
		var color: Color = scene["danger"] if front or fill >= 1.0 else scene["danger_far"]
		var plumb: PackedVector2Array = half["plumb"]
		canvas.draw_line(plumb[0], plumb[1], PLUMB, PLUMB_PX, true)
		for bar: PackedVector2Array in half["bars"]:
			if fill > 0.0:
				_fan(canvas, bar, Color(color, fill))
			# Plein, pas de contour : ce qui est dessiné est exactement ce qui tue.
			if fill < 1.0:
				_outline(canvas, bar, color, OUTLINE_PX)


## Un polygone convexe, en quadrilatères autour de son premier point. Pas de draw_colored_polygon :
## une barre presque dans le plan est si fine à ses bouts que son découpage en triangles échoue.
static func _fan(canvas: CanvasItem, points: PackedVector2Array, color: Color) -> void:
	var i := 1
	while i + 1 < points.size():
		var part := PackedVector2Array([points[0], points[i], points[i + 1]])
		if i + 2 < points.size():
			part.append(points[i + 2])
		canvas.draw_primitive(part, PackedColorArray([color]), PackedVector2Array())
		i += 2


static func _outline(canvas: CanvasItem, points: PackedVector2Array, color: Color, width: float) -> void:
	if points.size() > 1:
		var closed := points.duplicate()
		closed.append(points[0])
		StickmanDraw.stroke(canvas, closed, width, color)


## Le chemin du bout de la barre au sol : de rien (ancien) à plein (présent).
static func _trail(canvas: CanvasItem, points: PackedVector2Array) -> void:
	for i in range(points.size() - 1):
		var share := float(i + 1) / (points.size() - 1)
		canvas.draw_line(points[i], points[i + 1], Color(TRAIL, share), TRAIL_PX * share, true)

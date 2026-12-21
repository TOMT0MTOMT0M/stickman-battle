extends RefCounted
## Trace le stickman à partir de ce que le pont lui donne (SimDisplay.player_skeleton, ou
## preview_skeleton pour les planches). Aucune règle ici : les points, les épaisseurs et les
## couleurs viennent de Rust (crates/sb_godot/src/skeleton.rs) ; ce fichier ne fait que tracer
## des traits à bouts ronds et un disque. Tout est opaque (guide de style : jamais de
## transparence pour les membres éloignés).


## Une polyligne épaisse à bouts et jointures arrondis, en coordonnées de simulation. Segment par
## segment, avec un disque à chaque point : draw_polyline fait des pointes (jointure en onglet)
## aux angles aigus des genoux et des coudes.
static func stroke(canvas: CanvasItem, points: PackedVector2Array, width: float, color: Color) -> void:
	for i in range(points.size() - 1):
		canvas.draw_line(points[i], points[i + 1], color, width, true)
	for point in points:
		canvas.draw_circle(point, width / 2.0, color)


## Membres éloignés d'abord, dans la teinte sombre ; puis cou, torse et tête ; puis les membres
## proches (jambe, bras). `skeleton` : le dictionnaire de SimDisplay.
static func draw_skeleton(canvas: CanvasItem, skeleton: Dictionary, color: Color, far_color: Color) -> void:
	if skeleton.is_empty():
		return
	var width: float = skeleton["stroke"]
	for line: PackedVector2Array in skeleton["far"]:
		stroke(canvas, line, width, far_color)
	for line: PackedVector2Array in skeleton["body"]:
		stroke(canvas, line, width, color)
	canvas.draw_circle(skeleton["head"], skeleton["head_radius"], color)
	for line: PackedVector2Array in skeleton["near"]:
		stroke(canvas, line, width, color)


## Disque au bout du poing ou du pied qui frappe, et qui grossit pendant la charge (Last Stand :
## `fist` et `fist_radius`), absent ailleurs. Couleur du joueur.
static func draw_fist(canvas: CanvasItem, skeleton: Dictionary, color: Color) -> void:
	if skeleton.has("fist"):
		canvas.draw_circle(skeleton["fist"], skeleton["fist_radius"], color)


## Éclatement en traits d'un éliminé du Last Stand (SimDisplay.player_burst) : ses propres traits
## qui s'éparpillent, dans sa couleur, effacés par le pont (`alpha`). Vide : rien à tracer.
static func draw_burst(canvas: CanvasItem, burst: Dictionary, color: Color) -> void:
	if burst.is_empty():
		return
	var tint := color
	tint.a *= float(burst["alpha"])
	var width: float = burst["stroke"]
	for line: PackedVector2Array in burst["lines"]:
		canvas.draw_line(line[0], line[1], tint, width, true)
	canvas.draw_circle(burst["head"], burst["head_radius"], tint)


## Contour sombre du trait de recharge : le fond de l'arène, pour que le trait se lise aussi sur
## le sol clair (#F2F2F2). `OUTLINE_PX` en plus de chaque côté, en px de simulation.
const RECHARGE_OUTLINE := Color("#1E2230")
const OUTLINE_PX := 2.0
## Poussière de la glissade murale : gris en aplat, jamais de rouge-orangé ni de jaune.
const DUST := Color("#8A90A0")


## Trait de recharge du dash : `bar` = [début, fin] (SimDisplay.player_recharge_bar_px), `fill`
## dans [0, 1]. Le trait est plein quand le dash est prêt ; sinon la partie vide reste visible
## dans `empty_color`. `color` et `empty_color` sont des paramètres : main.gd les passe en gris
## pendant le clignotement d'un dash refusé.
static func draw_recharge_bar(canvas: CanvasItem, bar: PackedVector2Array, fill: float, width: float,
		color: Color, empty_color: Color) -> void:
	if bar.size() != 2:
		return
	stroke(canvas, bar, width + 2.0 * OUTLINE_PX, RECHARGE_OUTLINE)
	if fill < 1.0:
		stroke(canvas, bar, width, empty_color)
	if fill > 0.0:
		stroke(canvas, PackedVector2Array([bar[0], bar[0].lerp(bar[1], fill)]), width, color)


## Lame du Sabre (SimDisplay.player_skeleton : `blade`, `crossguard`, `blade_width`), absente hors
## du Sabre. Dessinée après les membres proches, pour rester visible devant le corps.
static func draw_blade(canvas: CanvasItem, skeleton: Dictionary, color: Color) -> void:
	if not skeleton.has("blade"):
		return
	var width: float = skeleton["blade_width"]
	# (P) Traînée du coup (spec 011) : arc clair à faible opacité derrière la lame, sur les deux
	# premiers pas du coup ; couleur et opacité viennent du pont, jamais décidées ici.
	if skeleton.has("trail"):
		var trail_color: Color = skeleton["trail_color"]
		trail_color.a = float(skeleton["trail_alpha"]) * color.a
		canvas.draw_polyline(skeleton["trail"], trail_color, width * 1.6, true)
	stroke(canvas, skeleton["blade"], width, color)
	stroke(canvas, skeleton["crossguard"], width, color)


## Barre de touches (SimDisplay.player_touch_bar) : segments pleins dans `color`, segments perdus
## dans `empty_color`.
static func draw_touch_bar(canvas: CanvasItem, bar: Dictionary, color: Color, empty_color: Color) -> void:
	if bar.is_empty():
		return
	var width: float = bar["width"]
	for line: PackedVector2Array in bar["empty"]:
		stroke(canvas, line, width, empty_color)
	for line: PackedVector2Array in bar["filled"]:
		stroke(canvas, line, width, color)


## Bouffées de poussière de la glissade murale (SimDisplay.player_wall_dust) : des disques gris
## pleins `(x, y, rayon)`, trois au plus.
static func draw_wall_dust(canvas: CanvasItem, puffs: PackedVector3Array) -> void:
	for puff in puffs:
		canvas.draw_circle(Vector2(puff.x, puff.y), puff.z, DUST)

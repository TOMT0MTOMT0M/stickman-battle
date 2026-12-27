extends RefCounted
## Décor des arènes de la spec 016 : Les Corniches (Sabre) et Le Toit suspendu (Last Stand).
## Fonctions de dessin seulement, sans état ni règle : tout vient des rectangles que le pont a
## calculés pour l'image (cadre, solides, plateforme, bandes, toit), en px de simulation. Aucune
## géométrie de jeu n'est recopiée ici : les mesures ci-dessous sont celles des ornements.
##
## Le dessin ne ment pas : les joints restent DANS les solides, et rien sous le toit ou dans le
## fond ne ressemble à une surface où poser le pied. Ni rouge-orangé (danger), ni jaune
## (objectif). `canvas` est un CanvasItem pendant son `_draw` (arena_decor_test.gd passe un
## enregistreur, d'où le type Object).

## NONE : arènes plates, bac à sable, piste. Rien n'est dessiné.
enum Decor { NONE, LEDGES, HANGING_ROOF }

## (jeu, arène) : 1 le Sabre, 2 le Last Stand.
const DECORS := {
	Vector2i(1, 1): Decor.LEDGES,
	Vector2i(2, 1): Decor.HANGING_ROOF,
}

## Fonds du guide de style (Sword Art, Last Stand) et leur trame, à peine plus claire.
const LEDGES_BACKGROUND := Color("#2A1F30")
const LEDGES_DOT := Color("#3A2D42")
const ROOF_BACKGROUND := Color("#2A1E2C")
const ROOF_STRIPE := Color("#332636")
## Grand toit du ring, loin derrière : la charpente, puis la tenture. À peine plus clairs que le
## fond, pour ne jamais passer pour une surface.
const FAR_ROOF := Color("#302333")
const FAR_CURTAIN := Color("#342738")
## Rochers lointains : à peine plus clairs que le fond, qui continue autour du cadre.
const ROCK := Color("#352839")
## Aux Corniches, le fond dépasse du cadre jusqu'au bord de la zone de jeu (83 px au plus).
const LEDGES_MARGIN := 200.0
## Joints de pierre : gris clair sur le blanc des surfaces.
const JOINT := Color("#C4C6CE")
## Corde du ring : beige peu saturé.
const ROPE := Color("#B8AD97")
## Glands : vert profond, bleu ardoise, gris, anthracite. Tous plus sourds que les
## surfaces et que les joueurs.
const TASSEL_COLORS: Array[Color] = [
	Color("#3F6450"), Color("#526480"), Color("#6E6A66"), Color("#55525C")]
## Le gland qui reste seul, au dernier palier : le gris, loin du vert et du bleu des joueurs.
const TASSEL_ALONE := 2

## Épaisseur d'un trait fin, en px d'une image en 1080p (voir `line_width`).
const LINE_PX := 2.0
## En dessous, deux points d'un contour sont confondus.
const EPSILON := 0.01
const DOT_STEP := 24.0
const STRIPE_STEP := 48.0

## Joints de pierre. Distances mesurées depuis la face intérieure d'un mur, ou depuis le bout d'une
## corniche ; ce qui dépasse du mur visible est coupé. Ils avancent d'un bloc avec la face, et
## l'épaisseur du mur découvre la suite des briques.
## Hauteurs des trois groupes de joints d'un mur, en parts de la hauteur du cadre.
const WALL_CLUSTERS: Array[float] = [0.2, 0.46, 0.8]
const CLUSTER_HEIGHT := 28.0
## Lits horizontaux (début, fin, hauteur) et joints montants (distance, haut, bas).
const WALL_BEDS: Array[Vector3] = [Vector3(0, 30, 0), Vector3(0, 52, 14), Vector3(0, 38, 28)]
const WALL_UPRIGHTS: Array[Vector3] = [Vector3(10, 0, 14), Vector3(26, 14, 28)]
## Bout d'une corniche ou de la poutre (épaisseur : 16 px).
const END_WIDTH := 44.0
const END_HEIGHT := 16.0
const END_BEDS: Array[Vector3] = [Vector3(0, 40, 8)]
const END_UPRIGHTS: Array[Vector3] = [Vector3(16, 0, 8), Vector3(30, 8, 16)]

## La corde est DANS la plateforme, sous son arête : le sol touché reste le haut du blanc.
const ROPE_DEPTH := 4.0
const ROPE_WIDTH := 3.0
const ROPE_INSET := 32.0
const ROPE_KNOT := Vector2(6, 6)

## Un gland tous les TASSEL_SPACING px de toit, 4 au plus, aucun sous TASSEL_MIN_ROOF.
const TASSEL_MAX := 4
const TASSEL_SPACING := 80.0
const TASSEL_MIN_ROOF := 40.0
const TASSEL_INSET := 48.0
## Gland, depuis le dessous du toit : cordon, corps (petite tête, longue jupe à franges), lien au
## cou. 34 px en tout.
const TASSEL_CORD := Vector2(0, 6)
const TASSEL_NECK := Rect2(-2, 11, 4, 2)
static var TASSEL_BODY: PackedVector2Array = PackedVector2Array([
	Vector2(-1.5, 5), Vector2(1.5, 5), Vector2(3, 7), Vector2(3, 9), Vector2(1.5, 12),
	Vector2(4, 16), Vector2(5.5, 34), Vector2(3.5, 28), Vector2(2, 34), Vector2(0, 28),
	Vector2(-2, 34), Vector2(-3.5, 28), Vector2(-5.5, 34), Vector2(-4, 16), Vector2(-1.5, 12),
	Vector2(-3, 9), Vector2(-3, 7)])

## Grand toit du fond, depuis le milieu du haut du cadre : deux chevrons en pente et, entre eux,
## une tenture relevée au milieu, avec un gland à chaque bout. Aucun bord horizontal : rien qui
## ressemble à un sol.
const FAR_TASSEL_X := 202.0
const FAR_TASSEL_Y := 180.0
const FAR_TASSEL_SCALE := 2.4
static var FAR_TASSEL: PackedVector2Array = PackedVector2Array([
	Vector2(-3, 8), Vector2(3, 8), Vector2(5, 11), Vector2(3, 15), Vector2(6, 28),
	Vector2(3.5, 25), Vector2(1.5, 28), Vector2(0, 25), Vector2(-1.5, 28), Vector2(-3.5, 25),
	Vector2(-6, 28), Vector2(-3, 15), Vector2(-5, 11)])
static var FAR_RAFTER: PackedVector2Array = PackedVector2Array([
	Vector2(110, 0), Vector2(196, 0), Vector2(322, 116), Vector2(284, 160)])
static var FAR_DRAPE: PackedVector2Array = PackedVector2Array([
	Vector2(-112, 0), Vector2(112, 0), Vector2(216, 96), Vector2(216, 202), Vector2(170, 198),
	Vector2(120, 185), Vector2(72, 164), Vector2(32, 140), Vector2(0, 112), Vector2(-32, 140),
	Vector2(-72, 164), Vector2(-120, 185), Vector2(-170, 198), Vector2(-216, 202),
	Vector2(-216, 96)])

## Rochers flottants, hors du cadre. Chaque entrée : ancre en parts du cadre, puis contour en px
## autour d'elle (les pointes en haut et en bas : rien à quoi se poser). Aucun en haut au centre,
## où s'affiche le score.
const ROCK_ANCHORS: Array[Vector2] = [
	Vector2(0, 0.56), Vector2(1, 0.43), Vector2(1, 0.86), Vector2(0.17, 0), Vector2(0.72, 1)]
static var ROCKS: Array[PackedVector2Array] = [
	PackedVector2Array([Vector2(-50, -14), Vector2(-30, -30), Vector2(-7, -10), Vector2(-14, 16),
			Vector2(-32, 34), Vector2(-48, 12)]),
	PackedVector2Array([Vector2(12, -8), Vector2(26, -17), Vector2(34, -4), Vector2(23, 14)]),
	PackedVector2Array([Vector2(8, -6), Vector2(30, -22), Vector2(48, 2), Vector2(34, 28),
			Vector2(14, 14)]),
	PackedVector2Array([Vector2(-46, -36), Vector2(-8, -52), Vector2(34, -40), Vector2(52, -28),
			Vector2(6, -9), Vector2(-24, -19)]),
	PackedVector2Array([Vector2(-18, 30), Vector2(8, 16), Vector2(24, 32), Vector2(2, 52)]),
]


## Décor de l'arène `arena` du jeu `game`, avec les numéros du pont (`SimDisplay.game_id`,
## `SimDisplay.arena_number`). Un numéro absent d'ici n'a pas de décor : ses solides sont justes, sur
## le fond uni. Une arène nouvelle ne prend donc jamais le décor d'une autre.
static func of_arena(game: int, arena: int) -> Decor:
	return DECORS.get(Vector2i(game, arena), Decor.NONE)


## Couleur du fond d'une arène à thème.
static func background_color(decor: Decor, fallback: Color) -> Color:
	match decor:
		Decor.LEDGES:
			return LEDGES_BACKGROUND
		Decor.HANGING_ROOF:
			return ROOF_BACKGROUND
	return fallback


## Couleur des bandes d'un écran qui n'est pas 16:9 : le fond de l'arène y continue (la trame du
## Toit aussi, voir `draw_margins`). `fallback` pour une arène plate.
static func surround_color(decor: Decor, fallback: Color) -> Color:
	return background_color(decor, fallback)


## Avant les solides : le fond du cadre, sa trame et, aux Corniches, les rochers autour. La trame
## compte plus de mille points : arena_backdrop.gd n'appelle ceci qu'au changement d'arène.
static func draw_background(canvas: Object, decor: Decor, frame: Rect2, zoom: float,
		stretch := 1.0) -> void:
	if decor == Decor.NONE or not frame.has_area() or zoom <= 0.0 or stretch <= 0.0:
		return
	var ground := frame.grow(LEDGES_MARGIN) if decor == Decor.LEDGES else frame
	canvas.draw_rect(ground, background_color(decor, Color.BLACK))
	var width := line_width(zoom, stretch)
	if decor == Decor.LEDGES:
		canvas.draw_multiline(dot_segments(frame, width), LEDGES_DOT, width)
		_draw_rocks(canvas, frame)
	else:
		canvas.draw_multiline(stripe_segments(frame), ROOF_STRIPE, width)
		_draw_far_roof(canvas, frame)


## Sur les solides : les joints des Corniches, ou la corde et les glands du Toit. `solids` et
## `platform` sont ceux de l'image ; `roof` vide : pas de toit.
static func draw_details(canvas: Object, decor: Decor, frame: Rect2, solids: Array[Rect2],
		platform: Rect2, bands: Array, roof: Rect2, zoom: float, stretch := 1.0) -> void:
	if zoom <= 0.0 or stretch <= 0.0:
		return
	match decor:
		Decor.LEDGES:
			_draw_stone(canvas, frame, solids, zoom, stretch)
		Decor.HANGING_ROOF:
			_draw_rope(canvas, platform, bands)
			_draw_tassels(canvas, roof, line_width(zoom, stretch))


## Épaisseur d'un trait fin en px de simulation : un nombre entier de vrais pixels, sinon il change
## d'épaisseur d'un endroit (ou d'une image) à l'autre. `stretch` : vrais pixels par px logique, 1
## en 1080p.
static func line_width(zoom: float, stretch: float) -> float:
	return maxf(roundf(LINE_PX * stretch), 1.0) / (zoom * stretch)


## Points carrés de côté `size`, en segments pour n'avoir qu'un seul appel de dessin.
static func dot_segments(frame: Rect2, size: float) -> PackedVector2Array:
	var segments := PackedVector2Array()
	var y := frame.position.y + DOT_STEP / 2.0
	while y < frame.end.y - size:
		var x := frame.position.x + DOT_STEP / 2.0
		while x < frame.end.x - size:
			segments.append(Vector2(x, y))
			segments.append(Vector2(x + size, y))
			x += DOT_STEP
		y += DOT_STEP
	return segments


## Diagonales montantes à 45 degrés, coupées aux bords de `area` (le cadre, si elle est vide). Elles
## sont calées sur le cadre : deux zones voisines se raccordent.
static func stripe_segments(frame: Rect2, area := Rect2()) -> PackedVector2Array:
	var segments := PackedVector2Array()
	var low := (area.position if area.has_area() else frame.position) - frame.position
	var high := (area.end if area.has_area() else frame.end) - frame.position
	# Chaque trait suit x + y = d, en coordonnées du cadre.
	var d := ceilf((low.x + low.y) / STRIPE_STEP) * STRIPE_STEP
	while d < high.x + high.y:
		var x0 := maxf(low.x, d - high.y)
		var x1 := minf(high.x, d - low.y)
		if x1 > x0:
			segments.append(frame.position + Vector2(x0, d - x0))
			segments.append(frame.position + Vector2(x1, d - x1))
		d += STRIPE_STEP
	return segments


## Ce qui dépasse de la zone de jeu `zone`, centrée dans la fenêtre `view` : les mêmes rectangles
## que bands.gd. Vide en 16:9.
static func margin_rects(view: Vector2, zone: Vector2) -> Array[Rect2]:
	var margin := ((view - zone) / 2.0).max(Vector2.ZERO)
	var inside := view - 2.0 * margin
	var rects: Array[Rect2] = []
	for rect: Rect2 in [
			Rect2(0, 0, margin.x, view.y), Rect2(view.x - margin.x, 0, margin.x, view.y),
			Rect2(margin.x, 0, inside.x, margin.y),
			Rect2(margin.x, view.y - margin.y, inside.x, margin.y)]:
		if rect.has_area():
			rects.append(rect)
	return rects


## Au Toit, la trame continue dans les bandes jusqu'aux bords de la fenêtre : arrêtée au bord de la
## zone de jeu, elle dessinerait une limite d'arène qui n'existe pas. En hauteur, les chevrons du
## grand toit continuent aussi. Coordonnées de la fenêtre (px logiques), le milieu du cadre au
## milieu de la fenêtre. À dessiner PAR-DESSUS les bandes, qui cachent toujours ce qui sort de la
## zone : un écran large ne montre pas plus de jeu.
static func draw_margins(canvas: Object, decor: Decor, frame: Rect2, zoom: float, view: Vector2,
		zone: Vector2, stretch := 1.0) -> void:
	if decor != Decor.HANGING_ROOF or not frame.has_area() or zoom <= 0.0 or stretch <= 0.0:
		return
	var to_view := Transform2D(0.0, Vector2(zoom, zoom), 0.0,
			view / 2.0 - frame.get_center() * zoom)
	var lines := PackedVector2Array()
	for rect in margin_rects(view, zone):
		lines.append_array(to_view * stripe_segments(frame, to_view.affine_inverse() * rect))
	if lines.is_empty():
		return
	canvas.draw_multiline(lines, ROOF_STRIPE, line_width(zoom, stretch) * zoom)
	var above := maxf((view.y - zone.y) / 2.0, 0.0) / zoom
	if above > 0.0:
		var top := to_view * Transform2D(0.0, Vector2(frame.get_center().x, frame.position.y))
		for side: float in [-1.0, 1.0]:
			canvas.draw_colored_polygon(top * _rafter_above(above, side), FAR_ROOF)
		canvas.draw_colored_polygon(top * _drape_above(above), FAR_CURTAIN)


## Nombre de glands d'un toit large de `width` px.
static func tassel_count(width: float) -> int:
	if width < TASSEL_MIN_ROOF:
		return 0
	return clampi(floori(width / TASSEL_SPACING), 1, TASSEL_MAX)


static func _draw_rocks(canvas: Object, frame: Rect2) -> void:
	for i in ROCKS.size():
		canvas.draw_set_transform(frame.position + frame.size * ROCK_ANCHORS[i])
		canvas.draw_colored_polygon(ROCKS[i], ROCK)
	canvas.draw_set_transform(Vector2.ZERO)


## Le grand toit du fond, d'une seule pièce avec la trame : rien n'y bouge.
static func _draw_far_roof(canvas: Object, frame: Rect2) -> void:
	var top := Vector2(frame.get_center().x, frame.position.y)
	for side: float in [-1.0, 1.0]:
		var rafter := FAR_RAFTER.duplicate()
		for i in rafter.size():
			rafter[i].x *= side
		canvas.draw_set_transform(top)
		canvas.draw_colored_polygon(rafter, FAR_ROOF)
	canvas.draw_colored_polygon(FAR_DRAPE, FAR_CURTAIN)
	var tassel := FAR_TASSEL.duplicate()
	for i in tassel.size():
		tassel[i] *= FAR_TASSEL_SCALE
	for side: float in [-1.0, 1.0]:
		canvas.draw_set_transform(top + Vector2(side * FAR_TASSEL_X, FAR_TASSEL_Y))
		canvas.draw_colored_polygon(tassel, FAR_CURTAIN)
	canvas.draw_set_transform(Vector2.ZERO)


## Suite d'un chevron au-dessus du cadre, sur `height` px : ses deux bords gardent leur pente et
## s'arrêtent au milieu, où il rejoint l'autre.
static func _rafter_above(height: float, side: float) -> PackedVector2Array:
	var inner := FAR_RAFTER[0].x
	var outer := FAR_RAFTER[1].x
	var inner_slope := (FAR_RAFTER[3].x - inner) / FAR_RAFTER[3].y
	var outer_slope := (FAR_RAFTER[2].x - outer) / FAR_RAFTER[2].y
	var top := minf(height, outer / outer_slope)
	var points := PackedVector2Array([Vector2(inner, 0), Vector2(outer, 0)])
	if outer - outer_slope * top > EPSILON:
		points.append(Vector2(outer - outer_slope * top, -top))
	if inner - inner_slope * top > 0.0:
		points.append(Vector2(inner - inner_slope * top, -top))
	else:
		points.append(Vector2(0, -top))
		points.append(Vector2(0, -inner / inner_slope))
	return Transform2D(Vector2(side, 0), Vector2(0, 1), Vector2.ZERO) * points


## Suite de la tenture entre les deux chevrons, au-dessus du cadre.
static func _drape_above(height: float) -> PackedVector2Array:
	var half := FAR_DRAPE[1].x
	var slope := (FAR_DRAPE[2].x - half) / FAR_DRAPE[2].y
	var top := minf(height, half / slope)
	var points := PackedVector2Array([Vector2(-half, 0), Vector2(half, 0)])
	if half - slope * top > EPSILON:
		points.append(Vector2(half - slope * top, -top))
		points.append(Vector2(slope * top - half, -top))
	else:
		points.append(Vector2(0, -top))
	return points


## Murs, corniches et poutre. Un mur tient toute la hauteur du cadre ; le plafond et le sol toute
## sa largeur (ils restent nus) ; le reste est une corniche ou la poutre.
static func _draw_stone(canvas: Object, frame: Rect2, solids: Array[Rect2], zoom: float,
		stretch: float) -> void:
	var width := line_width(zoom, stretch)
	var pixel := 1.0 / (zoom * stretch)
	var joints := PackedVector2Array()
	# Faces intérieures des murs à cette image : ce qu'un mur a avalé n'est pas dessiné.
	var left_face := frame.position.x
	var right_face := frame.end.x
	for solid in solids:
		if not _is_wall(solid, frame):
			continue
		var left := solid.position.x <= frame.position.x
		var face := solid.end.x if left else solid.position.x
		if left:
			left_face = maxf(left_face, face)
		else:
			right_face = minf(right_face, face)
		var low := maxf(solid.position.x, frame.position.x)
		var high := minf(solid.end.x, frame.end.x)
		for i in WALL_CLUSTERS.size():
			var y := frame.position.y + frame.size.y * WALL_CLUSTERS[i]
			# Un groupe sur deux est retourné, pour ne pas répéter le même dessin.
			_add_joints(joints, WALL_BEDS, WALL_UPRIGHTS, Vector2(face, y), -1.0 if left else 1.0,
					low, high, width, pixel, CLUSTER_HEIGHT if i % 2 == 1 else 0.0)
	for solid in solids:
		if _is_wall(solid, frame) or solid.size.x >= frame.size.x or solid.size.y < END_HEIGHT \
				or solid.size.x < 2.0 * END_WIDTH:
			continue
		var low := maxf(solid.position.x, left_face)
		var high := minf(solid.end.x, right_face)
		_add_joints(joints, END_BEDS, END_UPRIGHTS, solid.position, 1.0, low, high, width, pixel)
		_add_joints(joints, END_BEDS, END_UPRIGHTS, Vector2(solid.end.x, solid.position.y), -1.0,
				low, high, width, pixel)
	if not joints.is_empty():
		canvas.draw_multiline(joints, JOINT, width)


## Ajoute un groupe de joints à partir de `origin`, vers `side` (-1 : la gauche), coupé à
## [low, high]. Toutes les distances à `origin` sont des nombres entiers de vrais pixels : le joint
## et la face du mur s'arrondissent alors ensemble, sans quoi il tremble quand le mur avance.
## `flip` : hauteur du groupe s'il est retourné de haut en bas, 0 sinon.
static func _add_joints(joints: PackedVector2Array, beds: Array[Vector3], uprights: Array[Vector3],
		origin: Vector2, side: float, low: float, high: float, width: float, pixel: float,
		flip := 0.0) -> void:
	if high <= low:
		return
	# Les joints montants d'abord : arena_decor_test.gd suit le premier d'une image à l'autre.
	for joint in uprights:
		var x := origin.x + side * (snappedf(joint.x - width / 2.0, pixel) + width / 2.0)
		if x - width / 2.0 < low or x + width / 2.0 > high:
			continue
		joints.append(Vector2(x, origin.y + absf(flip - joint.y)))
		joints.append(Vector2(x, origin.y + absf(flip - joint.z)))
	for bed in beds:
		var from := clampf(origin.x + side * snappedf(bed.x, pixel), low, high)
		var to := clampf(origin.x + side * snappedf(bed.y, pixel), low, high)
		if from != to:
			joints.append(Vector2(from, origin.y + absf(flip - bed.z)))
			joints.append(Vector2(to, origin.y + absf(flip - bed.z)))


static func _is_wall(solid: Rect2, frame: Rect2) -> bool:
	return solid.position.y <= frame.position.y and solid.end.y >= frame.end.y


## Corde posée dans le dessus de la plateforme, entre ses bouts et avant ses bandes d'annonce.
static func _draw_rope(canvas: Object, platform: Rect2, bands: Array) -> void:
	if platform.size.y < ROPE_DEPTH + ROPE_WIDTH:
		return
	var x0 := platform.position.x
	var x1 := platform.end.x
	for band: Rect2 in bands:
		# `bands` compte aussi celles du toit : elles ne raccourcissent pas la corde.
		if not platform.intersects(band):
			continue
		# Une bande touche un des deux bouts : la corde s'arrête avant elle.
		if band.get_center().x < platform.get_center().x:
			x0 = maxf(x0, band.end.x)
		else:
			x1 = minf(x1, band.position.x)
	x0 += ROPE_INSET
	x1 -= ROPE_INSET
	if x1 - x0 <= ROPE_KNOT.x:
		return
	var y := platform.position.y + ROPE_DEPTH
	canvas.draw_line(Vector2(x0, y), Vector2(x1, y), ROPE, ROPE_WIDTH)
	canvas.draw_rect(Rect2(Vector2(x0, y) - ROPE_KNOT / 2.0, ROPE_KNOT), ROPE)
	canvas.draw_rect(Rect2(Vector2(x1, y) - ROPE_KNOT / 2.0, ROPE_KNOT), ROPE)


## Glands sous le toit : ils suivent ses bords, et partent avec lui.
static func _draw_tassels(canvas: Object, roof: Rect2, width: float) -> void:
	if not roof.has_area():
		return
	var count := tassel_count(roof.size.x)
	if count == 0:
		return
	var inset := minf(TASSEL_INSET, roof.size.x / 4.0)
	for i in count:
		var x := roof.get_center().x
		if count > 1:
			x = lerpf(roof.position.x + inset, roof.end.x - inset, float(i) / float(count - 1))
		var color: Color = TASSEL_COLORS[TASSEL_ALONE if count == 1 else i]
		canvas.draw_set_transform(Vector2(x, roof.end.y))
		canvas.draw_line(Vector2.ZERO, TASSEL_CORD, color, width)
		canvas.draw_colored_polygon(TASSEL_BODY, color)
		canvas.draw_rect(TASSEL_NECK, color.darkened(0.35))
	canvas.draw_set_transform(Vector2.ZERO)

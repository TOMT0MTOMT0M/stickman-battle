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

## Fonds du guide de style (Sword Art, Last Stand) et leur trame, à peine plus claire.
const LEDGES_BACKGROUND := Color("#2A1F30")
const LEDGES_DOT := Color("#3A2D42")
const ROOF_BACKGROUND := Color("#2A1E2C")
const ROOF_STRIPE := Color("#332636")
## Rochers lointains : plus sombres que le fond d'interface qui entoure le cadre.
const ROCK := Color("#181A25")
## Joints de pierre : gris clair sur le blanc des surfaces.
const JOINT := Color("#C4C6CE")
## Corde du ring : beige peu saturé.
const ROPE := Color("#B8AD97")
## Glands : vert profond, bleu ardoise, blanc cassé, anthracite. Tous plus sourds que les
## surfaces et que les joueurs.
const TASSEL_COLORS: Array[Color] = [
	Color("#3F6450"), Color("#526480"), Color("#A9A59C"), Color("#55525C")]

## Épaisseur d'un trait fin, en px d'écran (divisée par le zoom).
const LINE_PX := 2.0
const DOT_STEP := 24.0
const STRIPE_STEP := 48.0

## Épaisseur d'un mur au départ : la bande de pierre suit la face intérieure sur cette largeur,
## et se déplace d'un bloc avec elle quand le mur avance.
const WALL_STRIP := 16.0
## Hauteurs des trois groupes de joints d'un mur, en parts de la hauteur du cadre.
const WALL_CLUSTERS: Array[float] = [0.2, 0.46, 0.8]
## Les tracés sont des `static var`, jamais modifiés : GDScript 4.7 refuse un PackedVector2Array
## construit dans une constante.
## Un groupe de joints de mur (segments deux à deux), depuis le coin haut gauche de la bande.
static var WALL_LEFT_JOINTS: PackedVector2Array = PackedVector2Array([
	Vector2(2, 0), Vector2(14, 0), Vector2(2, 14), Vector2(14, 14), Vector2(2, 28),
	Vector2(14, 28), Vector2(6, 0), Vector2(6, 14), Vector2(10, 14), Vector2(10, 28)])
static var WALL_RIGHT_JOINTS: PackedVector2Array = PackedVector2Array([
	Vector2(2, 0), Vector2(14, 0), Vector2(2, 14), Vector2(14, 14), Vector2(2, 28),
	Vector2(14, 28), Vector2(10, 0), Vector2(10, 14), Vector2(6, 14), Vector2(6, 28)])

## Joints d'un bout de corniche ou de poutre, depuis ce bout (épaisseur : 16 px).
const END_WIDTH := 44.0
const END_HEIGHT := 16.0
static var LEFT_END_JOINTS: PackedVector2Array = PackedVector2Array([
	Vector2(8, 8), Vector2(40, 8), Vector2(20, 2), Vector2(20, 8), Vector2(32, 8),
	Vector2(32, 14)])
static var RIGHT_END_JOINTS: PackedVector2Array = PackedVector2Array([
	Vector2(-8, 8), Vector2(-40, 8), Vector2(-20, 2), Vector2(-20, 8), Vector2(-32, 8),
	Vector2(-32, 14)])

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
## Gland, depuis le dessous du toit : cordon, nœud, trois brins. 28 px en tout.
const TASSEL_CORD := Vector2(0, 8)
const TASSEL_HEAD := Rect2(-4, 8, 8, 7)
static var TASSEL_FRINGE: PackedVector2Array = PackedVector2Array([
	Vector2(-2.5, 15), Vector2(-4, 28), Vector2(0, 15), Vector2(0, 28), Vector2(2.5, 15),
	Vector2(4, 28)])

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


## Couleur du fond d'une arène à thème.
static func background_color(decor: Decor, fallback: Color) -> Color:
	match decor:
		Decor.LEDGES:
			return LEDGES_BACKGROUND
		Decor.HANGING_ROOF:
			return ROOF_BACKGROUND
	return fallback


## Couleur de ce qui entoure le cadre, bandes d'un écran qui n'est pas 16:9 comprises. Le cadre du
## Toit remplit la zone de jeu : son fond continue dans les bandes. Aux Corniches, le tour du cadre
## reste le fond d'interface.
static func surround_color(decor: Decor, fallback: Color) -> Color:
	return ROOF_BACKGROUND if decor == Decor.HANGING_ROOF else fallback


## Avant les solides : le fond du cadre, sa trame et, aux Corniches, les rochers autour. La trame
## compte plus de mille points : arena_backdrop.gd n'appelle ceci qu'au changement d'arène.
static func draw_background(canvas: Object, decor: Decor, frame: Rect2, zoom: float) -> void:
	if decor == Decor.NONE or not frame.has_area() or zoom <= 0.0:
		return
	canvas.draw_rect(frame, background_color(decor, Color.BLACK))
	var width := LINE_PX / zoom
	if decor == Decor.LEDGES:
		canvas.draw_multiline(dot_segments(frame, width), LEDGES_DOT, width)
		_draw_rocks(canvas, frame)
	else:
		canvas.draw_multiline(stripe_segments(frame), ROOF_STRIPE, width)


## Sur les solides : les joints des Corniches, ou la corde et les glands du Toit. `solids` et
## `platform` sont ceux de l'image ; `roof` vide : pas de toit.
static func draw_details(canvas: Object, decor: Decor, frame: Rect2, solids: Array[Rect2],
		platform: Rect2, bands: Array, roof: Rect2, zoom: float) -> void:
	if zoom <= 0.0:
		return
	match decor:
		Decor.LEDGES:
			_draw_stone(canvas, frame, solids, LINE_PX / zoom)
		Decor.HANGING_ROOF:
			_draw_rope(canvas, platform, bands)
			_draw_tassels(canvas, roof, LINE_PX / zoom)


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


## Diagonales montantes à 45 degrés, coupées aux bords du cadre.
static func stripe_segments(frame: Rect2) -> PackedVector2Array:
	var segments := PackedVector2Array()
	# Chaque trait suit x + y = d, en coordonnées du cadre.
	var d := STRIPE_STEP
	while d < frame.size.x + frame.size.y:
		var low := minf(d, frame.size.y)
		var high := maxf(d - frame.size.x, 0.0)
		segments.append(frame.position + Vector2(d - low, low))
		segments.append(frame.position + Vector2(d - high, high))
		d += STRIPE_STEP
	return segments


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


## Murs, corniches et poutre. Un mur tient toute la hauteur du cadre ; le plafond et le sol toute
## sa largeur (ils restent nus) ; le reste est une corniche ou la poutre.
static func _draw_stone(canvas: Object, frame: Rect2, solids: Array[Rect2], width: float) -> void:
	# Faces intérieures des murs à cette image : une corniche avalée n'a plus de joints.
	var left_face := frame.position.x
	var right_face := frame.end.x
	for solid in solids:
		if not _is_wall(solid, frame):
			continue
		var left := solid.position.x <= frame.position.x
		if left:
			left_face = maxf(left_face, solid.end.x)
		else:
			right_face = minf(right_face, solid.position.x)
		if solid.size.x < WALL_STRIP:
			continue
		var strip_x := solid.end.x - WALL_STRIP if left else solid.position.x
		for part: float in WALL_CLUSTERS:
			canvas.draw_set_transform(Vector2(strip_x, frame.position.y + frame.size.y * part))
			canvas.draw_multiline(WALL_LEFT_JOINTS if left else WALL_RIGHT_JOINTS, JOINT, width)
	for solid in solids:
		if _is_wall(solid, frame) or solid.size.x >= frame.size.x or solid.size.y < END_HEIGHT \
				or solid.size.x < 2.0 * END_WIDTH:
			continue
		# Chaque bout est entier hors des murs, ou n'est pas dessiné : rien ne glisse.
		if solid.position.x >= left_face and solid.position.x + END_WIDTH <= right_face:
			canvas.draw_set_transform(solid.position)
			canvas.draw_multiline(LEFT_END_JOINTS, JOINT, width)
		if solid.end.x <= right_face and solid.end.x - END_WIDTH >= left_face:
			canvas.draw_set_transform(Vector2(solid.end.x, solid.position.y))
			canvas.draw_multiline(RIGHT_END_JOINTS, JOINT, width)
	canvas.draw_set_transform(Vector2.ZERO)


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
		var color: Color = TASSEL_COLORS[i]
		canvas.draw_set_transform(Vector2(x, roof.end.y))
		canvas.draw_line(Vector2.ZERO, TASSEL_CORD, color, width)
		canvas.draw_rect(TASSEL_HEAD, color)
		canvas.draw_multiline(TASSEL_FRINGE, color, width)
	canvas.draw_set_transform(Vector2.ZERO)

extends SceneTree
## Décor des arènes de la spec 016 (arena_decor.gd), sans affichage : un enregistreur reçoit les
## appels de dessin à la place d'un CanvasItem. Vérifie que les joints et la corde restent dans
## les solides, que les rochers restent hors du cadre et loin du score, que rien n'est dessiné
## pour une arène plate, et qu'un toit étroit ou absent ne casse rien. Puis, dans la vraie scène :
## le décor suit la partie affichée, relecture (F6) comprise, la taille de la fenêtre et les refus. Les rectangles ci-dessous sont des
## exemples d'essai, pas la géométrie du jeu. L'image se juge sur des captures.
## Run: godot --headless --path godot --script res://tests/arena_decor_test.gd

const ArenaDecor := preload("res://arena_decor.gd")
const ArenaBackdrop := preload("res://arena_backdrop.gd")

const ZOOM := 1.354
const FRAME := Rect2(0, 0, 1312, 632)
const PLATFORM := Rect2(138, 560, 1400, 16)
## Tolérance des comparaisons de flottants.
const EPS := 0.01

var failures := 0


## Reçoit les appels de dessin et garde, pour chacun, le rectangle couvert en coordonnées du
## canvas.
class Recorder:
	extends RefCounted
	var shapes: Array[Rect2] = []
	var colors: Array[Color] = []
	var calls := 0
	var origin := Vector2.ZERO

	func draw_set_transform(position: Vector2) -> void:
		origin = position

	func draw_rect(rect: Rect2, color: Color) -> void:
		calls += 1
		_add(Rect2(rect.position + origin, rect.size), color)

	func draw_line(from: Vector2, to: Vector2, color: Color, width: float) -> void:
		calls += 1
		_segment(from, to, color, width)

	func draw_multiline(points: PackedVector2Array, color: Color, width: float) -> void:
		calls += 1
		for i in range(0, points.size() - 1, 2):
			_segment(points[i], points[i + 1], color, width)

	func draw_colored_polygon(points: PackedVector2Array, color: Color) -> void:
		calls += 1
		var box := Rect2(points[0] + origin, Vector2.ZERO)
		for point in points:
			box = box.expand(point + origin)
		_add(box, color)

	## Un trait épais sans embout : il ne s'élargit que de travers.
	func _segment(from: Vector2, to: Vector2, color: Color, width: float) -> void:
		var side := (to - from).normalized().orthogonal() * width / 2.0
		var box := Rect2(from + side + origin, Vector2.ZERO)
		for point in [from - side, to + side, to - side]:
			box = box.expand(point + origin)
		_add(box, color)

	func _add(box: Rect2, color: Color) -> void:
		shapes.append(box)
		colors.append(color)


## La vraie scène, dont les appels de dessin du décor passent par un enregistreur : arena_decor.gd
## reçoit le nœud comme un simple objet, ces fonctions passent donc avant celles de Godot.
class SpyMain:
	extends "res://main.gd"
	var recorder := Recorder.new()

	func _draw() -> void:
		recorder = Recorder.new()
		super()

	@warning_ignore("native_method_override")
	func draw_rect(rect: Rect2, color: Color, filled := true, width := -1.0, aa := false) -> void:
		if color == ArenaDecor.ROPE:
			recorder.draw_rect(rect, color)
		super(rect, color, filled, width, aa)

	@warning_ignore("native_method_override")
	func draw_multiline(points: PackedVector2Array, color: Color, width := -1.0, aa := false) -> void:
		recorder.draw_multiline(points, color, width)
		super(points, color, width, aa)

	@warning_ignore("native_method_override")
	func draw_line(from: Vector2, to: Vector2, color: Color, width := -1.0, aa := false) -> void:
		if color == ArenaDecor.ROPE or color in ArenaDecor.TASSEL_COLORS:
			recorder.draw_line(from, to, color, width)
		super(from, to, color, width, aa)

	@warning_ignore("native_method_override")
	func draw_colored_polygon(points: PackedVector2Array, color: Color,
			uvs := PackedVector2Array(), texture: Texture2D = null) -> void:
		recorder.draw_colored_polygon(points, color)
		super(points, color, uvs, texture)

	@warning_ignore("native_method_override")
	func draw_set_transform(position: Vector2, rotation := 0.0, scale := Vector2.ONE) -> void:
		recorder.draw_set_transform(position)
		super(position, rotation, scale)


func _init() -> void:
	await process_frame
	_check_flat()
	_check_arenas()
	_check_stone()
	_check_background()
	_check_roof()
	_check_tassels()
	_check_margins()
	_check_backdrop()
	await _check_scene()
	await _check_window()
	await _check_drawn_roof()
	await _check_drawn_ledges()
	await _check_refusal()
	if failures == 0:
		print("arena decor ok")
	quit(1 if failures > 0 else 0)


## Les quatre côtés puis les solides intérieurs, les murs avancés de `advance` px.
func _ledges(advance: float) -> Array[Rect2]:
	return [
		Rect2(0, 0, 16 + advance, 632), Rect2(1296 - advance, 0, 16 + advance, 632),
		Rect2(0, 0, 1312, 16), Rect2(0, 616, 1312, 16),
		Rect2(16, 440, 200, 16), Rect2(1096, 440, 200, 16), Rect2(556, 280, 200, 16)]


func _details(decor: ArenaDecor.Decor, solids: Array[Rect2], bands: Array, roof: Rect2) -> Recorder:
	var canvas := Recorder.new()
	ArenaDecor.draw_details(canvas, decor, FRAME, solids, PLATFORM, bands, roof, ZOOM)
	_check(canvas.origin == Vector2.ZERO, "the transform is reset")
	return canvas


func _check_flat() -> void:
	var canvas := _details(ArenaDecor.Decor.NONE, _ledges(0), [], Rect2(628, 380, 420, 16))
	ArenaDecor.draw_background(canvas, ArenaDecor.Decor.NONE, FRAME, ZOOM)
	_check(canvas.calls == 0, "nothing is drawn for a flat arena")
	_check(ArenaDecor.background_color(ArenaDecor.Decor.NONE, Color.RED) == Color.RED,
			"a flat arena keeps the caller's background")


## Le décor va avec le numéro 1 de chaque jeu, et rien d'autre : une arène qui arrive (numéros 2 et
## 3) garde le fond uni.
func _check_arenas() -> void:
	for game in range(-1, 5):
		for arena in 6:
			var expected := ArenaDecor.Decor.NONE
			if arena == 1 and game == 1:
				expected = ArenaDecor.Decor.LEDGES
			elif arena == 1 and game == 2:
				expected = ArenaDecor.Decor.HANGING_ROOF
			_check(ArenaDecor.of_arena(game, arena) == expected,
					"game %d, arena %d: decor %d" % [game, arena, ArenaDecor.of_arena(game, arena)])


## Un gland se voit moins que le plus sombre des joueurs ; le dernier est le gris.
func _check_tassels() -> void:
	var darkest := INF
	for slot in 8:
		darkest = minf(darkest, _light(SimDisplay.slot_color(slot)))
	for color in ArenaDecor.TASSEL_COLORS:
		_check(_light(color) < darkest, "the tassel %s is dimmer than every player" % color.to_html())
	var alone := _details(ArenaDecor.Decor.HANGING_ROOF, [], [], Rect2(796, 380, 84, 16))
	_check(alone.colors[3] == ArenaDecor.TASSEL_COLORS[2] and alone.colors[3].s < 0.1,
			"the last tassel is grey: %s" % alone.colors[3].to_html())


## Luminance relative (WCAG), celle d'un rapport de contraste.
func _light(color: Color) -> float:
	return color.srgb_to_linear().get_luminance()


## Fenêtres 21:9, 32:9, 16:10 et 4:3 (px logiques) : la trame du Toit va jusqu'aux bords, dans le
## prolongement de celle du cadre, sans rien dessiner sur la zone de jeu.
func _check_margins() -> void:
	var zone := Vector2(1920, 1080)
	var zoom := 110.0 / 96.0
	var frame := Rect2(0, 0, 1676, 943)
	for view: Vector2 in [Vector2(2560, 1080), Vector2(3840, 1080), Vector2(1920, 1200),
			Vector2(1920, 1440)]:
		var rects := ArenaDecor.margin_rects(view, zone)
		_check(rects.size() == 2, "two margins in %s: %s" % [view, rects])
		var canvas := Recorder.new()
		ArenaDecor.draw_margins(canvas, ArenaDecor.Decor.HANGING_ROOF, frame, zoom, view, zone)
		var inside := Rect2((view - zone) / 2.0, zone)
		var counts := [0, 0]
		for i in canvas.shapes.size():
			var shape := canvas.shapes[i]
			# Un trait épais dépasse d'une demi-épaisseur au plus.
			_check(not inside.grow(-1.5).intersects(shape), "%s: off the play zone: %s" % [view, shape])
			if canvas.colors[i] != ArenaDecor.ROOF_STRIPE:
				continue
			for side in 2:
				if rects[side].grow(1.5).encloses(shape):
					counts[side] += 1
			var middle := (shape.get_center() - view / 2.0) / zoom + frame.get_center()
			var step := (middle.x + middle.y) / ArenaDecor.STRIPE_STEP
			_check(absf(step - roundf(step)) < 0.01, "%s: in line with the frame: %s" % [view, step])
		var box := canvas.shapes[0]
		for shape in canvas.shapes:
			box = box.merge(shape)
		_check(box.grow(1.5).encloses(Rect2(Vector2.ZERO, view)), "%s: up to the edges: %s" % [view, box])
		# Une diagonale tous les 48 px de cadre, le long de la zone et dans l'épaisseur de la bande.
		for side in 2:
			var expected := (rects[side].size.x + rects[side].size.y) / zoom / ArenaDecor.STRIPE_STEP
			_check(absf(counts[side] - expected) < 1.5,
					"%s: %d stripes, %.1f expected" % [view, counts[side], expected])
	for decor: ArenaDecor.Decor in [ArenaDecor.Decor.NONE, ArenaDecor.Decor.LEDGES]:
		var canvas := Recorder.new()
		ArenaDecor.draw_margins(canvas, decor, frame, zoom, Vector2(2560, 1080), zone)
		_check(canvas.calls == 0, "no stripes in the margins of decor %d" % decor)
	var canvas := Recorder.new()
	ArenaDecor.draw_margins(canvas, ArenaDecor.Decor.HANGING_ROOF, frame, zoom, zone, zone)
	_check(canvas.calls == 0, "nothing to add on a 16:9 screen")


func _check_stone() -> void:
	# Murs au départ, en cours de route (dont une face au milieu d'un bout de corniche) et au bout.
	for advance in [0.0, 0.5, 20.0, 120.0, 200.0, 440.0]:
		var solids := _ledges(advance)
		var canvas := _details(ArenaDecor.Decor.LEDGES, solids, [], Rect2())
		_check(canvas.calls > 0 and canvas.calls <= 12, "at most 12 calls: %d" % canvas.calls)
		var left_face: float = solids[0].end.x
		var right_face: float = solids[1].position.x
		for shape in canvas.shapes:
			var in_wall := solids[0].encloses(shape) or solids[1].encloses(shape)
			var in_inner := false
			for i in range(4, solids.size()):
				in_inner = in_inner or solids[i].encloses(shape)
			_check(in_wall or (in_inner and shape.position.x >= left_face - EPS
					and shape.end.x <= right_face + EPS),
					"a joint stays in a visible solid (walls at %s): %s" % [advance, shape])
	# Les joints d'un mur avancent d'un bloc avec sa face.
	var start := _details(ArenaDecor.Decor.LEDGES, _ledges(0), [], Rect2())
	var moved := _details(ArenaDecor.Decor.LEDGES, _ledges(0.25), [], Rect2())
	_check(is_equal_approx(moved.shapes[0].position.x - start.shapes[0].position.x, 0.25)
			and moved.shapes[0].position.y == start.shapes[0].position.y, "joints follow the wall")
	_check(_details(ArenaDecor.Decor.LEDGES, [], [], Rect2()).calls == 0, "no solid, no joint")
	_check_pixels()


## Un joint montant reste à un nombre entier de vrais pixels de la face, sur un nombre entier de
## pixels, quelle que soit la taille de la fenêtre : sinon il tremble quand le mur avance.
func _check_pixels() -> void:
	for stretch: float in [2.0 / 3.0, 0.75, 1.0, 4.0 / 3.0, 2.0]:
		var pixels := ZOOM * stretch
		var seen: Array[int] = []
		for step in 8:
			var solids := _ledges(60.0 + step * 440.0 / 600.0)
			var canvas := Recorder.new()
			ArenaDecor.draw_details(canvas, ArenaDecor.Decor.LEDGES, FRAME, solids, Rect2(), [],
					Rect2(), ZOOM, stretch)
			var offsets: Array[int] = []
			for shape in canvas.shapes:
				if shape.size.x > shape.size.y or not solids[0].encloses(shape):
					continue
				for edge: float in [shape.position.x, shape.end.x]:
					var offset := (solids[0].end.x - edge) * pixels
					_check(absf(offset - roundf(offset)) < 0.02,
							"a joint is on whole pixels (stretch %s): %s" % [stretch, offset])
					offsets.append(roundi(offset))
			_check(not offsets.is_empty(), "the wall has upright joints")
			if step == 0:
				seen = offsets
			_check(offsets == seen, "the joints keep their distance to the face: %s, then %s" % [
					seen, offsets])


func _check_background() -> void:
	var canvas := Recorder.new()
	ArenaDecor.draw_background(canvas, ArenaDecor.Decor.LEDGES, FRAME, ZOOM)
	# Le fond passe en premier et remplit le cadre et toute la zone de jeu autour (1920x1080 px
	# d'écran) ; les bandes d'un écran large prennent la même couleur.
	var zone := Vector2(1920, 1080) / ZOOM
	_check(canvas.shapes[0] == FRAME.grow(ArenaDecor.LEDGES_MARGIN)
			and canvas.shapes[0].encloses(Rect2(FRAME.get_center() - zone / 2.0, zone))
			and canvas.colors[0] == ArenaDecor.LEDGES_BACKGROUND,
			"the frame and the play zone around it are filled first")
	for decor: ArenaDecor.Decor in [ArenaDecor.Decor.LEDGES, ArenaDecor.Decor.HANGING_ROOF]:
		_check(ArenaDecor.surround_color(decor, Color.RED)
				== ArenaDecor.background_color(decor, Color.BLUE), "the bands carry on the background")
	_check(ArenaDecor.surround_color(ArenaDecor.Decor.NONE, Color.RED) == Color.RED,
			"a flat arena keeps the interface bands")
	var rocks := 0
	var score := Rect2(FRAME.get_center().x - 220.0, -200.0, 440.0, 200.0)
	for i in range(1, canvas.shapes.size()):
		var shape := canvas.shapes[i]
		if canvas.colors[i] == ArenaDecor.ROCK:
			rocks += 1
			_check(not FRAME.intersects(shape), "a rock stays outside the frame: %s" % shape)
			_check(not score.intersects(shape), "no rock behind the score: %s" % shape)
		else:
			_check(FRAME.encloses(shape), "a dot stays in the frame: %s" % shape)
	_check(rocks == ArenaDecor.ROCKS.size(), "all rocks drawn")
	var frame := Rect2(0, 0, 1676, 943)
	canvas = Recorder.new()
	ArenaDecor.draw_background(canvas, ArenaDecor.Decor.HANGING_ROOF, frame, 110.0 / 96.0)
	# Fond, trame, puis le grand toit du fond : deux chevrons, la tenture, deux glands.
	_check(canvas.calls == 7, "the roof background takes seven calls: %d" % canvas.calls)
	var far := 0
	for i in canvas.shapes.size():
		if canvas.colors[i] not in [ArenaDecor.FAR_ROOF, ArenaDecor.FAR_CURTAIN]:
			continue
		far += 1
		_check(frame.encloses(canvas.shapes[i]) and canvas.shapes[i].end.y < frame.size.y * 0.3,
				"the far roof stays at the top of the frame: %s" % canvas.shapes[i])
		_check(canvas.colors[i].get_luminance() - ArenaDecor.ROOF_BACKGROUND.get_luminance() < 0.05,
				"the far roof stays close to the background")
	_check(far == 5, "the far roof is drawn: %d" % far)
	for point in ArenaDecor.stripe_segments(frame):
		_check(frame.grow(EPS).has_point(point), "a stripe ends on the frame: %s" % point)


func _check_roof() -> void:
	# Largeurs des paliers, puis un toit presque disparu, puis pas de toit.
	var counts := {420.0: 4, 336.0: 4, 252.0: 3, 168.0: 2, 84.0: 1, 40.0: 1, 10.0: 0, 0.0: 0}
	for width: float in counts:
		_check(ArenaDecor.tassel_count(width) == counts[width], "tassels for %s px" % width)
		var roof := Rect2(838 - width / 2.0, 380, width, 16) if width > 0.0 else Rect2()
		var canvas := _details(ArenaDecor.Decor.HANGING_ROOF, [], [], roof)
		# Trois appels pour la corde, trois par gland.
		_check(canvas.calls == 3 + 3 * counts[width], "calls for %s px: %d" % [width, canvas.calls])
		for i in canvas.shapes.size():
			var shape := canvas.shapes[i]
			if canvas.colors[i] == ArenaDecor.ROPE:
				_check(PLATFORM.encloses(shape), "the rope stays in the platform: %s" % shape)
			else:
				_check(shape.position.x >= roof.position.x - EPS and shape.end.x <= roof.end.x + EPS
						and shape.position.y >= roof.end.y - EPS,
						"a tassel hangs under the roof: %s" % shape)
	# Pendant l'annonce, la corde s'arrête avant les bandes de la plateforme, pas avant celles du
	# toit, que le pont donne dans la même liste.
	var bands: Array = [Rect2(138, 560, 105, 16), Rect2(1433, 560, 105, 16),
			Rect2(628, 380, 42, 16), Rect2(1006, 380, 42, 16)]
	var announced := _details(ArenaDecor.Decor.HANGING_ROOF, [], bands, Rect2())
	_check(announced.shapes[0].size.x == 1400.0 - 2.0 * (105.0 + ArenaDecor.ROPE_INSET),
			"the bands of the roof do not cut the rope: %s" % announced.shapes[0])
	for shape in announced.shapes:
		for band: Rect2 in bands:
			_check(not band.intersects(shape), "the rope stays off the announced band")
	# Toute la plateforme annoncée, ou pas de plateforme : pas de corde, pas d'erreur.
	var all: Array = [Rect2(138, 560, 700, 16), Rect2(838, 560, 700, 16)]
	_check(_details(ArenaDecor.Decor.HANGING_ROOF, [], all, Rect2()).calls == 0, "no rope left")
	var canvas := Recorder.new()
	ArenaDecor.draw_details(canvas, ArenaDecor.Decor.HANGING_ROOF, FRAME, [], Rect2(), [], Rect2(),
			ZOOM)
	_check(canvas.calls == 0, "no platform, no roof, nothing")


func _check_backdrop() -> void:
	var backdrop := ArenaBackdrop.new()
	_check(backdrop.show_behind_parent, "behind its parent")
	_check(not backdrop.show_arena(ArenaDecor.Decor.NONE, Rect2(), 1.0), "nothing to redraw")
	_check(backdrop.show_arena(ArenaDecor.Decor.LEDGES, FRAME, ZOOM), "redraw on a new arena")
	_check(not backdrop.show_arena(ArenaDecor.Decor.LEDGES, FRAME, ZOOM), "no redraw if unchanged")
	backdrop.free()


## La vraie scène : chaque partie a son décor, l'arène plate et le bac à sable n'en ont pas, et une
## relecture montre le décor de la partie rejouée, puis rend celui d'avant.
func _check_scene() -> void:
	var main: Node = load("res://main.tscn").instantiate()
	root.add_child(main)
	await process_frame
	main.set_process(false)
	main.silence()
	main.replay_dir = ProjectSettings.globalize_path("user://test-arena-decor")
	_clean(main.replay_dir)
	_check_decor(main, ArenaDecor.Decor.NONE, "the sandbox")
	main._start_arena_from_arguments(PackedStringArray(["--arena=ledges"]))
	_check_decor(main, ArenaDecor.Decor.LEDGES, "the Ledges")
	for i in 20:
		main._process(1.0 / 60.0)
		await process_frame
	main._save_recording()
	_check(main._last_save["ok"], "the game on the Ledges is saved: %s" % main._last_save)
	main._start_arena_from_arguments(PackedStringArray(["--arena=hanging_roof"]))
	_check_decor(main, ArenaDecor.Decor.HANGING_ROOF, "the Hanging Roof")
	main._toggle_playback()
	main._process(1.0 / 60.0)
	await process_frame
	_check(main._sim.is_playing_back(), "the replay runs: %s" % main._last_playback)
	_check_decor(main, ArenaDecor.Decor.LEDGES, "the replay of the Ledges")
	main._toggle_playback()
	main._process(1.0 / 60.0)
	await process_frame
	_check(not main._sim.is_playing_back(), "the replay is stopped")
	_check_decor(main, ArenaDecor.Decor.HANGING_ROOF, "back to the Hanging Roof")
	main._sim.toggle_last_stand(8)
	main._sim.toggle_last_stand(8)
	main._after_new_game()
	_check(main._sim.game_id() == 2, "a flat Last Stand")
	_check_decor(main, ArenaDecor.Decor.NONE, "the flat Last Stand")
	_check(main._bands.color == main.BACKGROUND, "the flat arena keeps the interface bands")
	_clean(main.replay_dir)
	main.queue_free()
	await process_frame


func _open(script: Script, arena: String) -> Node:
	var main: Node = load("res://main.tscn").instantiate()
	if script != null:
		# Les nœuds créés par les valeurs initiales de main.gd n'ont pas encore de parent :
		# changer de script les perdrait.
		for property in main.get_script().get_script_property_list():
			var value: Variant = main.get(property["name"])
			if value is Node and value.get_parent() == null:
				value.free()
		main.set_script(script)
	root.add_child(main)
	await process_frame
	main.set_process(false)
	main.silence()
	if not arena.is_empty():
		main._start_arena_from_arguments(PackedStringArray(["--arena=" + arena]))
		main._process(1.0 / 60.0)
		await process_frame
	return main


func _close(main: Node) -> void:
	main.queue_free()
	await process_frame


## La fenêtre change de forme en cours de partie : les bandes sont redessinées, avec la trame du
## Toit jusqu'aux bords, entre les bandes et le HUD.
func _check_window() -> void:
	var before := root.size
	var main: Node = await _open(null, "hanging_roof")
	var layer: CanvasLayer = main._backdrop._margins.get_parent()
	_check(layer.layer > main.get_node("BandsLayer").layer and layer.layer < main._hud.layer,
			"the margins are drawn over the bands, under the HUD")
	_check(main._bands.color.a == 1.0, "the bands still hide what leaves the play zone")
	var draws := [0]
	main._backdrop._margins.draw.connect(func() -> void: draws[0] += 1)
	for size: Vector2i in [Vector2i(1720, 720), Vector2i(1280, 800), Vector2i(1280, 720)]:
		draws[0] = 0
		root.size = size
		await process_frame
		await process_frame
		_check(draws[0] > 0, "%s: the margins are drawn again" % size)
		var view := root.get_visible_rect().size
		var canvas := Recorder.new()
		main._backdrop.draw_margins(canvas)
		var wide := size != Vector2i(1280, 720)
		_check((canvas.calls > 0) == wide, "%s: %d calls" % [size, canvas.calls])
		var box := Rect2(view / 2.0, Vector2.ZERO)
		for shape in canvas.shapes:
			box = box.merge(shape)
		_check(not wide or box.grow(1.5).encloses(Rect2(Vector2.ZERO, view)),
				"%s: the stripes reach the edges of %s: %s" % [size, view, box])
		# Le raccord suppose le milieu du cadre au milieu de la fenêtre : c'est la caméra qui le dit.
		_check(main._camera.position.is_equal_approx(main._frame.get_center()),
				"the camera is on the middle of the frame")
	root.size = before
	await _close(main)


## Ce que main.gd donne vraiment au décor pendant une manche à 8 : les glands pendent sous le toit
## (et pas sous la plateforme) et partent avec lui ; la corde est toujours là, dans la plateforme,
## et ne passe sur aucune bande annoncée.
func _check_drawn_roof() -> void:
	var main: Node = await _open(SpyMain, "hanging_roof")
	var with_roof := 0
	var without := 0
	var beside_bands := 0
	while main._sim.step_count() < 3060:
		main._process(4.0 / 60.0)
		await process_frame
		var shown: Dictionary = main._sim.last_stand_platform()
		var platform: Rect2 = shown["platform"]
		var roofs: Array = shown["floors"].filter(func(rect: Rect2) -> bool:
			return rect.position.y < platform.position.y)
		var tassels := 0
		var rope := 0
		for i in main.recorder.shapes.size():
			var shape: Rect2 = main.recorder.shapes[i]
			if main.recorder.colors[i] == ArenaDecor.ROPE:
				rope += 1
				_check(platform.encloses(shape), "the drawn rope is in the platform: %s" % shape)
				for band: Rect2 in shown["bands"]:
					_check(not band.intersects(shape), "the rope is on a falling part: %s, %s" % [shape, band])
				continue
			tassels += 1
			_check(roofs.size() == 1 and absf(shape.position.y - roofs[0].end.y) < 10.0
					and shape.end.y < platform.position.y,
					"a drawn tassel hangs under the roof: %s, floors %s" % [shape, shown["floors"]])
		_check(rope == 3, "a rope and its two knots, step %d: %d" % [main._sim.step_count(), rope])
		if not shown["bands"].is_empty():
			beside_bands += 1
		if roofs.is_empty():
			without += 1
			_check(tassels == 0, "no tassel once the roof is gone: %d" % tassels)
		else:
			with_roof += 1
			_check(tassels == 2 * ArenaDecor.tassel_count(roofs[0].size.x),
					"a cord and a body per tassel: %d for %s" % [tassels, roofs[0]])
	_check(with_roof > 100 and without > 0, "both seen: %d with, %d without" % [with_roof, without])
	_check(beside_bands > 40, "the five warnings are seen: %d" % beside_bands)
	await _close(main)


## Les joints que main.gd dessine vraiment aux Corniches : toujours dans un solide de l'image, murs
## en mouvement compris (de 30 à 40 s).
func _check_drawn_ledges() -> void:
	# À la taille de base : l'épaisseur d'un joint est un vrai pixel de la fenêtre.
	var before := root.size
	root.size = Vector2i(1920, 1080)
	var main: Node = await _open(SpyMain, "ledges")
	var moving := 0
	var last := Rect2()
	while main._sim.step_count() < 2100:
		main._process(4.0 / 60.0)
		await process_frame
		_check(main.recorder.shapes.size() > 20, "step %d: the joints are drawn: %d"
				% [main._sim.step_count(), main.recorder.shapes.size()])
		for i in main.recorder.shapes.size():
			var shape: Rect2 = main.recorder.shapes[i]
			_check(main.recorder.colors[i] == ArenaDecor.JOINT
					and main._solids.any(func(solid: Rect2) -> bool: return solid.grow(EPS).encloses(shape)),
					"step %d: a joint out of the stone: %s" % [main._sim.step_count(), shape])
		if main._solids[0] != last:
			moving += 1
			last = main._solids[0]
	_check(moving > 50, "the walls move: %d places" % moving)
	root.size = before
	await _close(main)


## Refus en ligne et écran d'erreur : plus de décor derrière le message, bandes comprises. Il revient
## avec la partie suivante, dans la même scène comme dans une neuve.
func _check_refusal() -> void:
	for arena: String in ["ledges", "hanging_roof"]:
		var decor := ArenaDecor.Decor.LEDGES if arena == "ledges" else ArenaDecor.Decor.HANGING_ROOF
		var main: Node = await _open(null, arena)
		_check_decor(main, decor, arena)
		main._show_refusal("Refus d'essai.")
		_check_no_decor(main, arena + ", refused")
		main._refused = false
		main._start_arena_from_arguments(PackedStringArray(["--arena=" + arena]))
		_check_decor(main, decor, arena + ", next game in the same scene")
		_check(main._bands.color == ArenaDecor.background_color(decor, Color.BLACK),
				"%s: the bands are back too" % arena)
		main._stop_on_crash()
		_check_no_decor(main, arena + ", stopped on an error")
		# Ni les solides, ni les joueurs : `_draw` s'arrête avant d'écrire les poses.
		main._drawn_pose.clear()
		await process_frame
		_check(main._drawn_pose.is_empty(), "%s, stopped on an error: the arena is still drawn" % arena)
		await _close(main)
		main = await _open(null, arena)
		_check_decor(main, decor, arena + ", next game in a new scene")
		await _close(main)


func _check_no_decor(main: Node, what: String) -> void:
	_check_decor(main, ArenaDecor.Decor.NONE, what)
	_check(main._bands.color == main.BACKGROUND, "%s: the bands are the interface ones" % what)
	var canvas := Recorder.new()
	ArenaDecor.draw_background(canvas, main._backdrop._decor, main._frame, main._zoom)
	main._backdrop.draw_margins(canvas)
	_check(canvas.calls == 0, "%s: nothing behind the message" % what)


func _check_decor(main: Node, decor: ArenaDecor.Decor, what: String) -> void:
	_check(main._decor == decor and main._backdrop._decor == decor
			and main._backdrop._frame == main._frame,
			"%s: decor %s, backdrop %s" % [what, main._decor, main._backdrop._decor])


func _clean(dir: String) -> void:
	if not DirAccess.dir_exists_absolute(dir):
		return
	for file in DirAccess.get_files_at(dir):
		DirAccess.remove_absolute(dir.path_join(file))
	DirAccess.remove_absolute(dir)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1

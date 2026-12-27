extends RefCounted
## Alerte du guide de style (ADR 0005, point 3) : contour plein rouge-orangé et remplissage à 30 %,
## autour de ce qui va disparaître au Last Stand. Dessin seulement : les bandes et leur teinte
## viennent du pont. Le contour est peint DANS la bande : il ne sort jamais du solide et ne ment pas
## sur sa taille. `canvas` est un CanvasItem pendant son `_draw` (last_stand_alert_test.gd passe un
## enregistreur, d'où le type Object).

## Épaisseur du contour, en px d'une image en 1080p (une bande en fait 18 de haut).
const OUTLINE_PX := 4.0


## Dessine l'alerte sur `bands` et rend les morceaux entourés. `fill` : la teinte du pont, avec son
## opacité ; le contour est la même teinte, pleine. `stretch` : vrais pixels par px logique.
static func draw(canvas: Object, bands: Array, fill: Color, zoom: float, stretch := 1.0) -> Array[Rect2]:
	var shown := pieces(bands)
	if zoom <= 0.0 or stretch <= 0.0:
		return shown
	var width := outline_width(zoom, stretch)
	for piece in shown:
		canvas.draw_rect(piece, fill)
		for side in outline(piece, width):
			canvas.draw_rect(side, Color(fill, 1.0))
	return shown


## Épaisseur du contour en px de simulation : un nombre entier de vrais pixels, sinon les quatre
## côtés n'ont pas la même.
static func outline_width(zoom: float, stretch: float) -> float:
	return maxf(roundf(OUTLINE_PX * stretch), 1.0) / (zoom * stretch)


## Les bandes, celles qui se touchent réunies : un sol qui part en entier (deux bandes bout à bout)
## n'a qu'un contour, sans trait au milieu.
static func pieces(bands: Array) -> Array[Rect2]:
	var out: Array[Rect2] = []
	for band: Rect2 in bands:
		if not band.has_area():
			continue
		if not out.is_empty() and is_equal_approx(out[-1].position.y, band.position.y) \
				and is_equal_approx(out[-1].end.x, band.position.x):
			out[-1] = out[-1].merge(band)
		else:
			out.append(band)
	return out


## Les quatre côtés du contour de `piece`, vers l'intérieur, sans se recouvrir. Un morceau plus étroit
## que deux traits est rempli, pas dépassé.
static func outline(piece: Rect2, width: float) -> Array[Rect2]:
	var w := minf(width, minf(piece.size.x, piece.size.y) / 2.0)
	var tall := piece.size.y - 2.0 * w
	return [
		Rect2(piece.position, Vector2(piece.size.x, w)),
		Rect2(piece.position.x, piece.end.y - w, piece.size.x, w),
		Rect2(piece.position.x, piece.position.y + w, w, tall),
		Rect2(piece.end.x - w, piece.position.y + w, w, tall)]

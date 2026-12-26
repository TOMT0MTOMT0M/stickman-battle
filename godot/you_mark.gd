extends RefCounted
## Le repère « c'est toi » du guide de style : un contour blanc autour de ce qui est à soi, avec le
## mot « TOI » dedans (le repère ne repose pas que sur la couleur). Affiché à la fin d'un match en
## ligne par sabre_hud.gd et last_stand_hud.gd ; le pont dit quel emplacement est le joueur local
## (crates/sb_godot/src/local_player.rs).

const TEXT := "TOI"
const COLOR := Color.WHITE
const WIDTH := 4.0
## Marge à gauche et à droite dans le contour, et espace entre le texte et « TOI ».
const PADDING := 20.0
const GAP := 28.0


## Le contour, de `top` à `top + height`, autour de `label` (centré en `center`) puis de « TOI ».
static func outline(font: Font, label: String, size: int, center: float, top: float,
		height: float) -> Rect2:
	var label_width := _width(font, label, size)
	return Rect2(center - label_width / 2.0 - PADDING, top,
			PADDING + label_width + GAP + _width(font, TEXT, size) + PADDING, height)


## Le contour et son « TOI ». `baseline` : la ligne de base du texte déjà écrit dedans.
static func draw(canvas: CanvasItem, font: Font, rect: Rect2, size: int, baseline: float) -> void:
	canvas.draw_rect(rect, COLOR, false, WIDTH)
	canvas.draw_string(font, Vector2(rect.end.x - PADDING - _width(font, TEXT, size), baseline),
			TEXT, HORIZONTAL_ALIGNMENT_LEFT, -1, size, COLOR)


static func _width(font: Font, text: String, size: int) -> float:
	return font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, size).x

extends Node2D
## Écart avec le record (sous le chrono) et les 4 temps à battre (en haut à droite) de Flow, sur le
## calque d'interface. Rien n'est calculé ici : `values` vient de FlowDisplay.splits_hud()
## (crates/sb_godot/src/parkour_splits.rs), qui compte aussi les 120 pas de l'écart.
##
## Interface blanche et grise (guide de style) : plus rapide en blanc avec « − », plus lent en gris
## avec « + ». Ni vert (couleur d'un joueur), ni rouge-orangé (danger), ni doré (trop près du jaune
## des objectifs) : une médaille obtenue se lit à son rond plein.

const FlowColors := preload("res://flow_colors.gd")
const TEXT := Color("#F2F2F2")
const DIM := Color("#8A90A0")
const GAP_SIZE := 40
const GAP_Y := 126.0
const MEDAL_SIZE := 28
const MEDAL_TOP := 56.0
const MEDAL_STEP := 38.0
const MEDAL_WIDTH := 330.0
const MARGIN := 32.0
const DOT := 7.0
## Contour de la couleur du fond, comme parkour_hud.gd.
const OUTLINE := FlowColors.BACKGROUND
const OUTLINE_SIZE := 12

## `gap` (texte, vide : rien), `gap_behind` (booléen), `medals` (liste de `key`, `time`,
## `reached`, vide sans temps du créateur). {} : rien à dessiner.
var values := {}


## Ce qui est écrit : `gap`, `gap_color`, et `medals` en lignes [nom, temps, obtenue].
func texts() -> Dictionary:
	var medals: Array = []
	for medal: Dictionary in values.get("medals", []):
		medals.append([_medal_name(medal["key"]), medal["time"], medal["reached"]])
	return {
		"gap": values.get("gap", ""),
		"gap_color": DIM if values.get("gap_behind", false) else TEXT,
		"medals": medals,
	}


func _medal_name(key: String) -> String:
	match key:
		"FLOW_MEDAL_CREATOR":
			return tr(&"FLOW_MEDAL_CREATOR")
		"FLOW_MEDAL_GOLD":
			return tr(&"FLOW_MEDAL_GOLD")
		"FLOW_MEDAL_SILVER":
			return tr(&"FLOW_MEDAL_SILVER")
		"FLOW_MEDAL_BRONZE":
			return tr(&"FLOW_MEDAL_BRONZE")
	return ""


## La place des médailles sur un écran de largeur `width` : flow_splits_test.gd vérifie que rien
## ne la touche.
static func medals_box(width: float, rows: int) -> Rect2:
	return Rect2(width - MARGIN - MEDAL_WIDTH, MEDAL_TOP - MEDAL_SIZE, MEDAL_WIDTH, MEDAL_STEP * rows) \
			.grow(OUTLINE_SIZE)


func _draw() -> void:
	var shown := texts()
	var screen := get_viewport_rect().size
	_text(Vector2(screen.x / 2.0 - 300.0, GAP_Y), shown["gap"], GAP_SIZE, shown["gap_color"], 600.0,
			HORIZONTAL_ALIGNMENT_CENTER)
	var left := screen.x - MARGIN - MEDAL_WIDTH
	var y := MEDAL_TOP
	# Un fond plein : la ligne d'arrivée passe derrière les temps.
	if not shown["medals"].is_empty():
		var back := StyleBoxFlat.new()
		back.bg_color = OUTLINE
		back.set_corner_radius_all(12)
		draw_style_box(back, medals_box(screen.x, shown["medals"].size()))
	for medal: Array in shown["medals"]:
		var color := TEXT if medal[2] else DIM
		var dot := Vector2(left + DOT, y - MEDAL_SIZE * 0.35)
		draw_circle(dot, DOT + OUTLINE_SIZE / 2.0, OUTLINE)
		if medal[2]:
			draw_circle(dot, DOT, color)
		else:
			draw_arc(dot, DOT - 1.0, 0.0, TAU, 24, color, 2.0, true)
		var name_left := left + 4.0 * DOT
		_text(Vector2(name_left, y), medal[0], MEDAL_SIZE, color, MEDAL_WIDTH - 4.0 * DOT,
				HORIZONTAL_ALIGNMENT_LEFT)
		_text(Vector2(name_left, y), medal[1], MEDAL_SIZE, color, MEDAL_WIDTH - 4.0 * DOT,
				HORIZONTAL_ALIGNMENT_RIGHT)
		y += MEDAL_STEP


func _text(at: Vector2, text: String, size: int, color: Color, width: float,
		alignment: HorizontalAlignment) -> void:
	if text.is_empty():
		return
	var font := ThemeDB.fallback_font
	draw_string_outline(font, at, text, alignment, width, size, OUTLINE_SIZE, OUTLINE)
	draw_string(font, at, text, alignment, width, size, color)

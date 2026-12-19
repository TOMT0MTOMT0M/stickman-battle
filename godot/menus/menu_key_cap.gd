extends Control
## One key icon drawn by code (the fallback font has no circled letters): a small disc with a
## letter for a gamepad button, a framed name for a keyboard key. Theme colors only.

const MenuTheme := preload("res://menus/menu_theme.gd")

const SIZE := 40.0
const FONT_SIZE := 24
const PADDING := 14.0

var _text := ""
var _round := false


## `text` is already translated. `round`: a disc (gamepad button) instead of a frame (key).
func setup(text: String, round: bool) -> void:
	_text = text
	_round = round
	var font := MenuTheme.bold_font()
	var width := SIZE if round else maxf(SIZE, font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, FONT_SIZE).x + 2.0 * PADDING)
	custom_minimum_size = Vector2(width, SIZE)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	queue_redraw()


func is_round() -> bool:
	return _round


func shown_text() -> String:
	return _text


func _draw() -> void:
	var font := MenuTheme.bold_font()
	var ink := MenuTheme.TEXT_DIM
	if _round:
		draw_circle(size * 0.5, SIZE * 0.5, MenuTheme.TEXT_DIM)
		ink = MenuTheme.BACKGROUND
	else:
		var box := StyleBoxFlat.new()
		box.draw_center = false
		box.border_color = MenuTheme.TEXT_DIM
		box.set_border_width_all(2)
		box.set_corner_radius_all(8)
		draw_style_box(box, Rect2(Vector2.ZERO, size))
	var line := font.get_height(FONT_SIZE)
	var base := Vector2(0.0, (size.y - line) * 0.5 + font.get_ascent(FONT_SIZE))
	draw_string(font, base, _text, HORIZONTAL_ALIGNMENT_CENTER, size.x, FONT_SIZE, ink)

extends Control
## Text logo (mock-ups 09 and 10): the game name in bold capitals where the first "I" is a white
## stickman drawn by code (StickmanDraw, idle pose: arms along the body, as the style guide asks).
## The game name comes from the catalogue (provisional: brand to check).

const MenuTheme := preload("res://menus/menu_theme.gd")
const StickmanDraw := preload("res://stickman_draw.gd")

## Size of the font, in px. The title screen uses a big one, the main menu a small one.
@export var font_size := 200:
	set(value):
		font_size = value
		_layout()

## Cap height of the bold font, as a share of its size.
const CAP := 0.714
## The man is taller than the letters: above them by this many cap heights, and below the base
## line by the second figure (mock-up 09).
const ABOVE := 1.46
const BELOW := 0.46
## Width of the man's slot, in cap heights.
const SLOT := 0.62
## The man's proportions, as shares of his height.
const MAN_STROKE := 0.05
const MAN_HEAD := 0.09
const MAN_SHOULDER := 0.25
const MAN_HIP := 0.55
const MAN_ARM := 0.085
const MAN_LEGS := 0.055

var _left := ""
var _right := ""


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_layout()


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED:
		_layout()


func _cap() -> float:
	return font_size * CAP


## Splits the game name around its first "I" and sizes the control.
func _layout() -> void:
	var game_name := tr(&"GAME_NAME")
	var cut := game_name.find("I")
	_left = game_name if cut < 0 else game_name.substr(0, cut)
	_right = "" if cut < 0 else game_name.substr(cut + 1)
	var font := MenuTheme.bold_font()
	var left := font.get_string_size(_left, HORIZONTAL_ALIGNMENT_LEFT, -1, font_size).x
	var right := font.get_string_size(_right, HORIZONTAL_ALIGNMENT_LEFT, -1, font_size).x
	custom_minimum_size = Vector2(left + SLOT * _cap() + right, (ABOVE + BELOW) * _cap())
	queue_redraw()


func _draw() -> void:
	var font := MenuTheme.bold_font()
	var cap := _cap()
	var baseline := ABOVE * cap
	var left := font.get_string_size(_left, HORIZONTAL_ALIGNMENT_LEFT, -1, font_size).x
	draw_string(font, Vector2(0, baseline), _left, HORIZONTAL_ALIGNMENT_LEFT, -1, font_size, MenuTheme.SELECTED)
	var man_at := left + SLOT * cap
	draw_string(font, Vector2(man_at, baseline), _right, HORIZONTAL_ALIGNMENT_LEFT, -1, font_size, MenuTheme.SELECTED)
	_draw_man(Vector2(left + SLOT * cap / 2.0, 0.0), (ABOVE + BELOW) * cap)


## The man that replaces the "I": front view, white, arms along the body (the style guide asks
## for it so that the letter reads), strokes by StickmanDraw. `top` is the middle of his head's
## top, `height` his whole height, head to feet.
func _draw_man(top: Vector2, height: float) -> void:
	var w := MAN_STROKE * height
	var color := MenuTheme.SELECTED
	var head := MAN_HEAD * height
	draw_circle(top + Vector2(0, head), head, color)
	var neck := top + Vector2(0, 2.0 * head)
	var hip := top + Vector2(0, MAN_HIP * height)
	StickmanDraw.stroke(self, PackedVector2Array([neck, hip]), w, color)
	for side in [-1.0, 1.0]:
		var shoulder := top + Vector2(0, MAN_SHOULDER * height)
		var elbow := top + Vector2(side * MAN_ARM * height, (MAN_SHOULDER + 0.08) * height)
		var hand := top + Vector2(side * MAN_ARM * height, (MAN_HIP - 0.03) * height)
		StickmanDraw.stroke(self, PackedVector2Array([shoulder, elbow, hand]), w, color)
		var foot := top + Vector2(side * MAN_LEGS * height, height - w / 2.0)
		StickmanDraw.stroke(self, PackedVector2Array([hip, foot]), w, color)

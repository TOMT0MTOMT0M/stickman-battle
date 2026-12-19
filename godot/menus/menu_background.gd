extends Control
## Background shared by every menu screen (mock-ups 09 and 10): the dark colour and a faint dashed
## grid with small marks (squares and diamonds) at some crossings. Drawn by code, theme colours
## only. The grid is anchored on the 1920 x 1080 zone and also fills the bands around it.

const MenuTheme := preload("res://menus/menu_theme.gd")

## Cell size of the grid, in px of the 1920 x 1080 zone (12 columns, 6 rows).
const CELL := Vector2(160, 180)
const LINE_WIDTH := 2.0
const DASH := 14.0
const MARK_SIZE := 11.0
const ZONE := Vector2(1920, 1080)


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	resized.connect(queue_redraw)


func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), MenuTheme.BACKGROUND)
	var origin := ((size - ZONE) / 2.0).round()
	var first := Vector2i((-origin / CELL).floor()) - Vector2i.ONE
	var last := Vector2i(((size - origin) / CELL).ceil()) + Vector2i.ONE
	for i in range(first.x, last.x + 1):
		var x := origin.x + i * CELL.x
		draw_dashed_line(Vector2(x, 0), Vector2(x, size.y), MenuTheme.BORDER, LINE_WIDTH, DASH)
	for j in range(first.y, last.y + 1):
		var y := origin.y + j * CELL.y
		draw_dashed_line(Vector2(0, y), Vector2(size.x, y), MenuTheme.BORDER, LINE_WIDTH, DASH)
	# Marks: odd rows, even columns, a square then a diamond.
	for j in range(first.y, last.y + 1):
		for i in range(first.x, last.x + 1):
			if posmod(j, 2) != 1 or posmod(i, 2) != 0:
				continue
			var at := origin + Vector2(i, j) * CELL
			var r := MARK_SIZE / 2.0
			if posmod(i / 2, 2) == 0:
				draw_rect(Rect2(at - Vector2(r, r), Vector2(MARK_SIZE, MARK_SIZE)), MenuTheme.BORDER)
			else:
				var d := r * 1.35
				draw_colored_polygon(PackedVector2Array([at + Vector2(0, -d), at + Vector2(d, 0),
						at + Vector2(0, d), at + Vector2(-d, 0)]), MenuTheme.BORDER)

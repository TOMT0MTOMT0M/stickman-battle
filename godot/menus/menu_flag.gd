extends Control
## Language flag of the main menu (mock-up 10), three bands drawn by code. It is a flag, not a
## colour with a meaning in the game: the red here is NOT the danger colour and these three
## colours are the only ones of the menus outside the theme and the player colour.
## Not focusable for now (one language only).

const BLUE := Color("#0055A4")
const WHITE := Color("#FFFFFF")
const RED := Color("#EF4135")
const FLAG_SIZE := Vector2(96, 64)


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	custom_minimum_size = FLAG_SIZE


func _draw() -> void:
	var band := size.x / 3.0
	var colors := [BLUE, WHITE, RED]
	for i in 3:
		draw_rect(Rect2(i * band, 0, band + 0.5, size.y), colors[i])

extends Control
## Avatar of the profile card (mock-up 10): a dark tile with a silhouette (head and shoulders) in
## the player's colour. No cosmetic, no level.

const MenuTheme := preload("res://menus/menu_theme.gd")
const MenuPlayer := preload("res://menus/menu_player.gd")

const TILE := Vector2(84, 84)


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	custom_minimum_size = TILE
	clip_contents = true


func _draw() -> void:
	var box := StyleBoxFlat.new()
	box.bg_color = MenuTheme.BORDER
	box.set_corner_radius_all(10)
	draw_style_box(box, Rect2(Vector2.ZERO, size))
	var color := MenuPlayer.color()
	draw_circle(Vector2(size.x / 2.0, size.y * 0.37), size.x * 0.17, color)
	draw_circle(Vector2(size.x / 2.0, size.y * 1.02), size.x * 0.31, color)

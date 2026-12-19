extends Control
## Right half of the main menu (mock-up 10): a light platform with a darker step behind it and,
## standing on it, a big stickman drawn by StickmanDraw from the bridge's idle pose, in the
## player's colour. No banner: cosmetics do not exist. Positions are in px of the 1920 x 1080 zone.

const MenuTheme := preload("res://menus/menu_theme.gd")
const MenuPlayer := preload("res://menus/menu_player.gd")
const StickmanDraw := preload("res://stickman_draw.gd")

## Top of the platform and its left end.
const FLOOR_Y := 826.0
const PLATFORM_X := 1126.0
## The step behind: foot of the slope, top of the slope, and height of its flat top.
const STEP_FOOT_X := 1570.0
const STEP_TOP_X := 1760.0
const STEP_TOP_Y := 646.0
## Feet of the stickman, and his scale (simulation px to screen px: the idle pose is 96 px high).
const FEET := Vector2(1408, FLOOR_Y)
const SCALE := 6.0


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE


func _draw() -> void:
	draw_colored_polygon(PackedVector2Array([
			Vector2(STEP_FOOT_X, FLOOR_Y), Vector2(STEP_TOP_X, STEP_TOP_Y),
			Vector2(size.x, STEP_TOP_Y), Vector2(size.x, FLOOR_Y)]), MenuTheme.DISABLED)
	draw_rect(Rect2(PLATFORM_X, FLOOR_Y, size.x - PLATFORM_X, size.y - FLOOR_Y), MenuTheme.TEXT)
	var skeleton := SimDisplay.preview_skeleton(0, false, 0, -1, Vector2i.ZERO)
	draw_set_transform(FEET, 0.0, Vector2(SCALE, SCALE))
	StickmanDraw.draw_skeleton(self, skeleton, MenuPlayer.color(), MenuPlayer.far_color())
	draw_set_transform(Vector2.ZERO, 0.0, Vector2.ONE)

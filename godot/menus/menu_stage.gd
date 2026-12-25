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

## How far the floor and the step are drawn past the right and bottom edges of the 16:9 zone. The
## window clips them, so they reach its real edges at every size and during the slides (side
## margins of a wide window, bottom margin of a 16:10 one) without following the window or the
## slide. Only the decor bleeds; in a 16:9 window at rest the picture does not change.
const BLEED := 4000.0


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE


## The light platform, in local coordinates.
func floor_rect() -> Rect2:
	return Rect2(PLATFORM_X, FLOOR_Y, size.x + BLEED - PLATFORM_X, size.y + BLEED - FLOOR_Y)


## The step behind it: foot and top of the slope, then the right end of its flat top and bottom.
func step_points() -> PackedVector2Array:
	var right := size.x + BLEED
	return PackedVector2Array([
			Vector2(STEP_FOOT_X, FLOOR_Y), Vector2(STEP_TOP_X, STEP_TOP_Y),
			Vector2(right, STEP_TOP_Y), Vector2(right, FLOOR_Y)])


func _draw() -> void:
	draw_colored_polygon(step_points(), MenuTheme.DISABLED)
	draw_rect(floor_rect(), MenuTheme.TEXT)
	var skeleton := SimDisplay.preview_skeleton(0, false, 0, -1, Vector2i.ZERO)
	draw_set_transform(FEET, 0.0, Vector2(SCALE, SCALE))
	StickmanDraw.draw_skeleton(self, skeleton, MenuPlayer.color(), MenuPlayer.far_color())
	draw_set_transform(Vector2.ZERO, 0.0, Vector2.ONE)

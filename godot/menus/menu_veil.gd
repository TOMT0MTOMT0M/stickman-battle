extends ColorRect
## Veil of a screen opened over a running game (spec 008): it covers the whole WINDOW, not only the
## 16:9 zone the screen lives in, so nothing of the game or of its HUD shows around it (16:10,
## 21:9). The content of the screen stays in the zone.
##
## The veil is a child of its screen: its offsets are what is missing between the screen's rectangle
## and the window. They are computed again when the screen moves (a slide, menu_transitions.gd), so
## the veil never moves on screen, and when the window changes size. In a 16:9 window and with the
## screen at its place they are all zero. Along an axis where the window is larger than the zone,
## the veil also overflows the window by one unit on each side: an odd size puts the zone on half a
## unit, and rounding must not leave a column of the game.

const BLEED := 1.0


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	(get_parent() as Control).item_rect_changed.connect(fit)
	# Deferred: the interface is centred again after this signal.
	get_viewport().size_changed.connect(fit, CONNECT_DEFERRED)
	fit()


## Sets the offsets so the veil covers the visible rectangle of the window.
func fit() -> void:
	# The screen also reports its rectangle while it is being closed.
	if not is_inside_tree():
		return
	var screen := get_parent() as Control
	var window := get_viewport_rect()
	var zone := screen.get_global_rect()
	var bleed := Vector2(0.0 if is_equal_approx(window.size.x, zone.size.x) else BLEED,
			0.0 if is_equal_approx(window.size.y, zone.size.y) else BLEED)
	offset_left = window.position.x - zone.position.x - bleed.x
	offset_top = window.position.y - zone.position.y - bleed.y
	offset_right = window.end.x - zone.end.x + bleed.x
	offset_bottom = window.end.y - zone.end.y + bleed.y

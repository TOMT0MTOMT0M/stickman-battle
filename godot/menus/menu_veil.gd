extends ColorRect
## Veil of a screen opened over a running game (spec 008): it covers the whole WINDOW, not only the
## 16:9 zone the screen lives in, so nothing of the game or of its HUD shows around it (16:10,
## 21:9). The content of the screen stays in the zone.
##
## The veil is a child of its screen: its offsets are what is missing between the screen's rectangle
## and the window. They are computed again when the screen moves (a slide, menu_transitions.gd), so
## the veil never moves on screen, and when the window changes size. In a 16:9 window and with the
## screen at its place they are all zero.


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
	offset_left = window.position.x - zone.position.x
	offset_top = window.position.y - zone.position.y
	offset_right = window.end.x - zone.end.x
	offset_bottom = window.end.y - zone.end.y

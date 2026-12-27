extends Button
## One row of an options page (spec 008, task 18): the name of the setting on the left (the text
## of the button, a catalogue key), its value on the right. Left and Right (keyboard, D-pad, stick)
## change the value, the mouse clicks or drags it, Enter and A press the row. The row only draws
## and reports: `stepped` and `picked` are answered by the page, which writes the setting.
##
## Colours of the theme only (no danger red-orange, no objective yellow): the value is dim, white
## on the focused row. A greyed row stays dim even when focused and has no triangles (it still takes
## the focus, so the walk of the page does not change when a value changes).

const MenuTheme := preload("res://menus/menu_theme.gd")

## Direction of a Left (-1) or Right (+1) press.
signal stepped(direction: int)
## A slider was clicked or dragged: where, from 0.0 (empty) to 1.0 (full).
signal picked(fraction: float)

const KIND_SLIDER := &"slider"
const KIND_CHOICE := &"choice"
## A key binding: the value alone, no triangles (the row is pressed, not stepped).
const KIND_BINDING := &"binding"

const VALUE_SIZE := 40
## The value block, from the right edge of the row.
const VALUE_WIDTH := 640.0
const MARGIN_RIGHT := 24.0
const TRACK_WIDTH := 360.0
const TRACK_HEIGHT := 12.0

var kind := KIND_CHOICE
## The shown value, already translated (`tr`).
var value_label := ""
## 0.0 to 1.0, for a slider.
var fraction := 0.0
var _dragging := false
## Greyed: the value stays dim, without triangles, and changes are ignored.
var greyed := false:
	set(value):
		greyed = value
		queue_redraw()


func _ready() -> void:
	focus_entered.connect(queue_redraw)
	focus_exited.connect(queue_redraw)
	mouse_entered.connect(queue_redraw)
	mouse_exited.connect(queue_redraw)


## Sets what is drawn.
func show_value(label: String, new_fraction := 0.0) -> void:
	value_label = label
	fraction = clampf(new_fraction, 0.0, 1.0)
	queue_redraw()


func _color() -> Color:
	return MenuTheme.SELECTED if has_focus() and not greyed else MenuTheme.TEXT_DIM


func _draw() -> void:
	var font := MenuTheme.bold_font()
	var color := _color()
	var right := size.x - MARGIN_RIGHT
	var base_y := (size.y - font.get_height(VALUE_SIZE)) / 2.0 + font.get_ascent(VALUE_SIZE)
	if kind == KIND_SLIDER:
		var track := _track()
		draw_rect(track, MenuTheme.BORDER)
		draw_rect(Rect2(track.position, Vector2(track.size.x * fraction, track.size.y)), color)
		draw_string(font, Vector2(track.end.x + 24.0, base_y), value_label,
				HORIZONTAL_ALIGNMENT_LEFT, right - track.end.x - 24.0, VALUE_SIZE, color)
		return
	# A choice: the value between two small triangles ("Left" and "Right" change it).
	var arrows := has_arrows()
	var middle := size.y / 2.0
	var text_left := right - VALUE_WIDTH + 40.0
	var text_width := VALUE_WIDTH - 80.0
	draw_string(font, Vector2(text_left, base_y), value_label, HORIZONTAL_ALIGNMENT_CENTER,
			text_width, VALUE_SIZE, color)
	if arrows:
		var half := 14.0
		var left_x := text_left - 20.0
		draw_colored_polygon(PackedVector2Array([Vector2(left_x, middle - half), Vector2(left_x, middle + half),
				Vector2(left_x - half, middle)]), color)
		var right_x := text_left + text_width + 20.0
		draw_colored_polygon(PackedVector2Array([Vector2(right_x, middle - half), Vector2(right_x, middle + half),
				Vector2(right_x + half, middle)]), color)


## True if the triangles of a choice are drawn: not on a key binding nor on a greyed row.
func has_arrows() -> bool:
	return kind == KIND_CHOICE and not greyed


## The bar of a slider, in the coordinates of the row.
func _track() -> Rect2:
	var right := size.x - MARGIN_RIGHT
	var text_room := 140.0
	var left := right - text_room - TRACK_WIDTH - 24.0
	return Rect2(Vector2(left, (size.y - TRACK_HEIGHT) / 2.0), Vector2(TRACK_WIDTH, TRACK_HEIGHT))


## A push of the stick sends an event for each position beyond the threshold: only the one that
## crosses it counts. The engine remembers it, so a row reached with the stick held does not change.
func _starts_step(event: InputEvent, action: StringName) -> bool:
	return not event is InputEventJoypadMotion or Input.is_action_just_pressed_by_event(action, event)


func _gui_input(event: InputEvent) -> void:
	if event.is_action_pressed(&"ui_left", true):
		accept_event()
		if _starts_step(event, &"ui_left"):
			stepped.emit(-1)
	elif event.is_action_pressed(&"ui_right", true):
		accept_event()
		if _starts_step(event, &"ui_right"):
			stepped.emit(1)
	elif kind == KIND_SLIDER and event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		if event.pressed and _track().grow(16.0).has_point(event.position):
			# A click on the bar sets the slider where the pointer is; it does not "press" the row.
			_dragging = true
			accept_event()
			picked.emit(_fraction_at(event.position.x))
		elif not event.pressed:
			_dragging = false
	elif _dragging and event is InputEventMouseMotion:
		accept_event()
		picked.emit(_fraction_at(event.position.x))


func _fraction_at(x: float) -> float:
	var track := _track()
	return clampf((x - track.position.x) / track.size.x, 0.0, 1.0)


## Where the value may be, triangles included, in the coordinates of the row: the grid of the menus
## stays out of it. It does not depend on the selection.
func value_area() -> Rect2:
	return Rect2(size.x - MARGIN_RIGHT - VALUE_WIDTH, 0.0, VALUE_WIDTH, size.y)


## Font size of the name when the row is selected; `of_screen`: the one of the other entries.
func selected_name_size(of_screen: int) -> int:
	return of_screen

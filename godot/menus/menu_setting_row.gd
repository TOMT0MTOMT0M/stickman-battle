extends "res://menus/menu_option_row.gd"
## A setting UNDER a game, in a list of games (the course of Flow, the arena of a training): set
## back and smaller than the games, close to the game above it, so that it does not read as one
## more game. It styles itself: a screen that styles its buttons skips it.
## The page tells how many values there are with `set_choice_count`. With one, the row has
## no triangles and changes nothing; it takes the focus and shows it like the others, in pure white.

## How far the row, bar included, is set back from the games.
const INDENT := 48
const NAME_SIZE := 30
const NAME_SIZE_SELECTED := 36
## Where the value starts, from the left edge of the list, and the width of its block (triangles
## included). Close to the name: the two read together.
const VALUE_LEFT := 300.0
const VALUE_ROOM := 500.0
const TRIANGLE := 12.0
## Between a triangle and the text.
const GAP := 16.0
## Empty room under the row, before the next game.
const SPACE_BELOW := 16
const ROW_HEIGHT := 66


func _ready() -> void:
	super()
	custom_minimum_size.y = ROW_HEIGHT
	alignment = HORIZONTAL_ALIGNMENT_LEFT
	add_theme_font_override("font", MenuTheme.bold_font())
	for state in ["normal", "focus"]:
		var box: StyleBoxFlat = get_theme_stylebox(state).duplicate()
		box.content_margin_top = 0
		box.content_margin_bottom = SPACE_BELOW
		box.content_margin_left += INDENT
		# Negative: the bar of the selection is set back too, and stops above the empty room.
		box.expand_margin_left = -INDENT
		box.expand_margin_bottom = -SPACE_BELOW
		add_theme_stylebox_override(state, box)
	for state in ["hover", "pressed"]:
		add_theme_stylebox_override(state, get_theme_stylebox("normal"))
	focus_entered.connect(_style_name)
	focus_exited.connect(_style_name)
	_style_name()


## To call at least once: how many values the setting has.
func set_choice_count(count: int) -> void:
	greyed = count < 2


## Selected: bigger, and as white as the value under the mouse too (the theme has another colour).
func _style_name() -> void:
	add_theme_font_size_override("font_size", _name_size())
	for state in ["font_hover_color", "font_pressed_color", "font_hover_pressed_color"]:
		if has_focus():
			add_theme_color_override(state, MenuTheme.SELECTED)
		else:
			remove_theme_color_override(state)


func _name_size() -> int:
	return NAME_SIZE_SELECTED if has_focus() else NAME_SIZE


## The colour of the value: the one of the name, also with a single value.
func _color() -> Color:
	return MenuTheme.SELECTED if has_focus() else MenuTheme.TEXT_DIM


## A click on the left triangle goes back; anywhere else the row is pressed (the next value).
func _gui_input(event: InputEvent) -> void:
	if has_arrows() and event is InputEventMouseButton and event.pressed \
			and event.button_index == MOUSE_BUTTON_LEFT and absf(event.position.x - VALUE_LEFT) <= TRIANGLE + GAP:
		accept_event()
		stepped.emit(-1)
		return
	super(event)


## Room for the text of the value.
static func value_room() -> float:
	return VALUE_ROOM - 2.0 * (TRIANGLE + GAP)


func _draw() -> void:
	var font := MenuTheme.bold_font()
	var color := _color()
	var middle := (size.y - SPACE_BELOW) / 2.0
	var base_y := middle - font.get_height(NAME_SIZE) / 2.0 + font.get_ascent(NAME_SIZE)
	if not has_arrows():
		draw_string(font, Vector2(VALUE_LEFT, base_y), value_label, HORIZONTAL_ALIGNMENT_LEFT,
				value_room(), NAME_SIZE, color)
		return
	# The triangles stay in place whatever the value.
	draw_string(font, Vector2(VALUE_LEFT + TRIANGLE + GAP, base_y), value_label,
			HORIZONTAL_ALIGNMENT_CENTER, value_room(), NAME_SIZE, color)
	for side in [[VALUE_LEFT, 1.0], [VALUE_LEFT + VALUE_ROOM, -1.0]]:
		var tip: float = side[0]
		var base: float = tip + side[1] * TRIANGLE
		draw_colored_polygon(PackedVector2Array([Vector2(tip, middle), Vector2(base, middle - TRIANGLE),
				Vector2(base, middle + TRIANGLE)]), color)


## With triangles, the whole block: they stay in place. A single value: its text.
func value_area() -> Rect2:
	var width := VALUE_ROOM
	if not has_arrows():
		width = minf(value_room(), MenuTheme.bold_font().get_string_size(value_label,
				HORIZONTAL_ALIGNMENT_LEFT, -1, NAME_SIZE).x)
	return Rect2(VALUE_LEFT, 0.0, width, size.y)


func selected_name_size(_of_screen: int) -> int:
	return NAME_SIZE_SELECTED

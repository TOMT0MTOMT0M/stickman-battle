extends Button
## Language flag of the main menu (mock-up 10; spec 008, criterion 39; Hugo, answer 66: on the main
## menu only). Confirm (keyboard, gamepad, click) goes to the next language: French, English,
## Spanish, then French again. The flags are drawn by code (France, United Kingdom, Spain). They are
## flags, not colours with a meaning in the game: their red is NOT the danger colour, the yellow of
## Spain is NOT the objective colour, and these are the only colours of the menus outside the theme
## and the player colour.
## At rest the colours are not dimmed: a dimmed Spanish yellow turns orange, the colour of danger.
## Selected, like every other control: bigger, with the thick white bar on the left (never the colour
## alone), and the name of the language, written in that language, shows between the bar and the flag.
## No white outline: in the style guide it means "this is you".

const MenuTheme := preload("res://menus/menu_theme.gd")
const MenuText := preload("res://menus/menu_text.gd")

const BLUE := Color("#0055A4")
const WHITE := Color("#FFFFFF")
const RED := Color("#EF4135")
const UK_BLUE := Color("#012169")
const UK_RED := Color("#C8102E")
const SPAIN_RED := Color("#AA151B")
const SPAIN_YELLOW := Color("#F1BF00")
## The flag at rest and selected, centred in the control (120 x 80 in the scene).
const FLAG_SIZE := Vector2(96, 64)
const FLAG_SIZE_SELECTED := Vector2(120, 80)
const NAME_SIZE := 40
const NAME_WIDTH := 320.0
const NAME_GAP := 32.0

## The name of the language beside the flag, shown only when selected.
var name_label: Label


func _ready() -> void:
	focus_mode = Control.FOCUS_ALL
	for state in ["normal", "hover", "pressed", "hover_pressed", "focus", "disabled"]:
		add_theme_stylebox_override(state, StyleBoxEmpty.new())
	name_label = Label.new()
	name_label.name = "LanguageName"
	name_label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	name_label.auto_translate_mode = Node.AUTO_TRANSLATE_MODE_DISABLED
	name_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	name_label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	name_label.add_theme_font_override("font", MenuTheme.bold_font())
	name_label.add_theme_font_size_override("font_size", NAME_SIZE)
	name_label.add_theme_color_override("font_color", MenuTheme.SELECTED)
	add_child(name_label)
	name_label.position = Vector2(-NAME_WIDTH - NAME_GAP, 0.0)
	name_label.size = Vector2(NAME_WIDTH, size.y)
	focus_entered.connect(_refresh)
	focus_exited.connect(_refresh)
	pressed.connect(_next_language)
	_refresh()


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		_refresh()


func _refresh() -> void:
	name_label.text = MenuText.NAMES[MenuText.language()]
	name_label.visible = has_focus()
	queue_redraw()


## The settings save the choice and apply it; without them it applies to this run only.
func _next_language() -> void:
	var next := MenuText.next_language(MenuText.language())
	var settings := get_node_or_null(^"/root/Reglages")
	if settings != null:
		settings.set_language(next)
	else:
		MenuText.set_language(next)


func _draw() -> void:
	var selected := has_focus()
	var shown := FLAG_SIZE_SELECTED if selected else FLAG_SIZE
	var area := Rect2((size - shown) / 2.0, shown)
	match MenuText.language():
		"en":
			_draw_united_kingdom(area)
		"es":
			_draw_spain(area)
		_:
			_draw_france(area)
	if selected:
		draw_rect(bar_rect(), MenuTheme.SELECTED)


## The selection bar of the buttons (same width, same space before the text), left of the name.
func bar_rect() -> Rect2:
	var text_width := name_label.get_theme_font("font").get_string_size(name_label.text,
			HORIZONTAL_ALIGNMENT_LEFT, -1, NAME_SIZE).x
	var left := -NAME_GAP - text_width - MenuTheme.MARGIN - MenuTheme.BAR_WIDTH
	return Rect2(left, 0.0, MenuTheme.BAR_WIDTH, size.y)


func _draw_france(area: Rect2) -> void:
	var band := area.size.x / 3.0
	var colors := [BLUE, WHITE, RED]
	for i in 3:
		draw_rect(Rect2(area.position + Vector2(i * band, 0), Vector2(band + 0.5, area.size.y)), colors[i])


func _draw_spain(area: Rect2) -> void:
	var quarter := area.size.y / 4.0
	draw_rect(area, SPAIN_RED)
	draw_rect(Rect2(area.position + Vector2(0, quarter), Vector2(area.size.x, 2.0 * quarter)), SPAIN_YELLOW)


## Blue, the two white diagonals with their red core, then the white cross with its red core.
func _draw_united_kingdom(area: Rect2) -> void:
	draw_rect(area, UK_BLUE)
	var h := area.size.y
	for part in [[h * 0.22, WHITE], [h * 0.08, UK_RED]]:
		var color: Color = part[1]
		_diagonal(area, area.position, area.end, part[0], color)
		_diagonal(area, Vector2(area.position.x, area.end.y), Vector2(area.end.x, area.position.y), part[0], color)
	var centre := area.get_center()
	for part in [[h * 0.34, WHITE], [h * 0.2, UK_RED]]:
		var width: float = part[0]
		draw_rect(Rect2(centre.x - width / 2.0, area.position.y, width, area.size.y), part[1])
		draw_rect(Rect2(area.position.x, centre.y - width / 2.0, area.size.x, width), part[1])


## A thick line from corner to corner, cut at the edges of the flag.
func _diagonal(area: Rect2, from: Vector2, to: Vector2, width: float, color: Color) -> void:
	var along := (to - from).normalized()
	var across := along.orthogonal() * width / 2.0
	var start := from - along * width
	var stop := to + along * width
	var line := PackedVector2Array([start + across, stop + across, stop - across, start - across])
	var frame := PackedVector2Array([area.position, Vector2(area.end.x, area.position.y), area.end,
			Vector2(area.position.x, area.end.y)])
	for piece in Geometry2D.intersect_polygons(line, frame):
		draw_colored_polygon(piece, color)

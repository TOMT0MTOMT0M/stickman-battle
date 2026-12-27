extends Control
## Background shared by every menu screen (mock-ups 09 and 10): the dark colour and a faint dashed
## grid with small marks (squares and diamonds) at some crossings. Drawn by code, theme colours
## only. The grid is anchored on the 1920 x 1080 zone and also fills the bands around it.
##
## No text is ever crossed by the grid: a dash or a mark that would touch a visible text is left
## out, whole. One rule for every screen: the texts are found in the interface beside this node, no
## screen declares anything. A screen that slides in counts as already at its place, so the grid
## does not flicker behind it.

const MenuTheme := preload("res://menus/menu_theme.gd")
const MenuScreen := preload("res://menus/menu_screen.gd")
const MenuOptionRow := preload("res://menus/menu_option_row.gd")
const MenuKeyCap := preload("res://menus/menu_key_cap.gd")
const MenuLogo := preload("res://menus/menu_logo.gd")

## Cell size of the grid, in px of the 1920 x 1080 zone (12 columns, 6 rows).
const CELL := Vector2(160, 180)
const LINE_WIDTH := 2.0
const DASH := 14.0
const MARK_SIZE := 11.0
const ZONE := Vector2(1920, 1080)
## How far the grid stands out of the background: 0.0 is invisible, 1.0 is the gray of the frames.
const STRENGTH := 0.6
## Free space kept around a text, in px.
const TEXT_MARGIN := 12.0

## Where the texts are, in the coordinates of this node.
var _texts: Array[Rect2] = []


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	resized.connect(queue_redraw)
	# After the screens, so a text that changed in this frame is seen in this frame.
	process_priority = 100


func _process(_delta: float) -> void:
	if not is_visible_in_tree():
		return
	var found := text_areas()
	if found != _texts:
		_texts = found
		queue_redraw()


## The gray of the grid.
static func grid_color() -> Color:
	return MenuTheme.BACKGROUND.lerp(MenuTheme.BORDER, STRENGTH)


func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), MenuTheme.BACKGROUND)
	var lines := dashes()
	if not lines.is_empty():
		draw_multiline(lines, grid_color(), LINE_WIDTH)
	for mark in marks():
		var at := mark.get_center()
		if _is_square(at):
			var side := Vector2(MARK_SIZE, MARK_SIZE)
			draw_rect(Rect2(at - side / 2.0, side), grid_color())
		else:
			var d := mark.size.x / 2.0
			draw_colored_polygon(PackedVector2Array([at + Vector2(0, -d), at + Vector2(d, 0),
					at + Vector2(0, d), at + Vector2(-d, 0)]), grid_color())


func _origin() -> Vector2:
	return ((size - ZONE) / 2.0).round()


## The ends of every dash that is drawn, two by two. A dash is centred on the middle of the window
## in both directions, whatever its size.
func dashes() -> PackedVector2Array:
	var out := PackedVector2Array()
	var origin := _origin()
	var first := Vector2i((-origin / CELL).floor())
	var last := Vector2i(((size - origin) / CELL).ceil())
	for i in range(first.x, last.x + 1):
		_add_line(out, origin.x + i * CELL.x, Vector2.AXIS_Y)
	for j in range(first.y, last.y + 1):
		_add_line(out, origin.y + j * CELL.y, Vector2.AXIS_X)
	return out


## One line of the grid along `axis`, at `at` on the other axis.
func _add_line(out: PackedVector2Array, at: float, axis: int) -> void:
	var length := size[axis]
	# Only the texts this line crosses.
	var crossed: Array[Rect2] = []
	for text in _texts:
		if at + LINE_WIDTH / 2.0 > text.position[1 - axis] and at - LINE_WIDTH / 2.0 < text.end[1 - axis]:
			crossed.append(text)
	var half := ceili(length / 2.0 / (2.0 * DASH))
	for k in range(-half, half + 1):
		var from := maxf(length / 2.0 + k * 2.0 * DASH - DASH / 2.0, 0.0)
		var to := minf(length / 2.0 + k * 2.0 * DASH + DASH / 2.0, length)
		if to <= from:
			continue
		var free := true
		for text in crossed:
			if to > text.position[axis] and from < text.end[axis]:
				free = false
				break
		if free:
			out.append(Vector2(at, from) if axis == Vector2.AXIS_Y else Vector2(from, at))
			out.append(Vector2(at, to) if axis == Vector2.AXIS_Y else Vector2(to, at))


## The rectangles of the marks that are drawn: odd rows, even columns, a square then a diamond.
func marks() -> Array[Rect2]:
	var out: Array[Rect2] = []
	var origin := _origin()
	var first := Vector2i((-origin / CELL).floor())
	var last := Vector2i(((size - origin) / CELL).ceil())
	for j in range(first.y, last.y + 1):
		for i in range(first.x, last.x + 1):
			if posmod(j, 2) != 1 or posmod(i, 2) != 0:
				continue
			var at := origin + Vector2(i, j) * CELL
			var side := MARK_SIZE if _is_square(at) else MARK_SIZE * 1.35
			var mark := Rect2(at - Vector2(side, side) / 2.0, Vector2(side, side))
			if not _texts.any(func(text: Rect2) -> bool: return text.intersects(mark)):
				out.append(mark)
	return out


func _is_square(at: Vector2) -> bool:
	return posmod(roundi((at.x - _origin().x) / CELL.x) / 2, 2) == 0


## Where the visible texts of the interface are, margin included, every screen at its place.
func text_areas() -> Array[Rect2]:
	var out: Array[Rect2] = []
	var interface := get_parent().get_node_or_null(^"UiRoot") as Control
	if interface == null:
		return out
	for child in interface.get_children():
		if child is Control:
			# A screen fills the interface: its position is only what is left of its slide.
			var slide: Vector2 = child.position if child is MenuScreen else Vector2.ZERO
			_collect(child, -global_position - slide, out)
	return out


func _collect(control: Control, offset: Vector2, out: Array[Rect2]) -> void:
	if not control.visible:
		return
	for area in _areas_of(control):
		out.append(Rect2(control.global_position + offset + area.position, area.size).grow(TEXT_MARGIN))
	for child in control.get_children():
		if child is Control:
			_collect(child, offset, out)


## The parts of `control` that hold text, in its own coordinates.
static func _areas_of(control: Control) -> Array[Rect2]:
	if control is Label:
		return [] if control.text.is_empty() else [_label_area(control)]
	if control is Button:
		if control.text.is_empty():
			return []
		var areas: Array[Rect2] = [_button_area(control)]
		if control is MenuOptionRow:
			# The value, drawn by the row, in a block of a fixed width on the right.
			var left: float = control.size.x - MenuOptionRow.MARGIN_RIGHT - MenuOptionRow.VALUE_WIDTH
			areas.append(Rect2(left, 0.0, MenuOptionRow.VALUE_WIDTH, control.size.y))
		return areas
	# Texts drawn by code, and any other control that has a text (a field...): all of it.
	var other_text: bool = "text" in control and not str(control.get("text")).is_empty()
	if control is MenuKeyCap or control is MenuLogo or control is LineEdit or other_text:
		return [Rect2(Vector2.ZERO, control.size)]
	return []


static func _label_area(label: Label) -> Rect2:
	var font := label.get_theme_font("font")
	var font_size := label.get_theme_font_size("font_size")
	var wrap := label.size.x if label.autowrap_mode != TextServer.AUTOWRAP_OFF else -1.0
	var width := font.get_multiline_string_size(label.atr(label.text), HORIZONTAL_ALIGNMENT_LEFT,
			wrap, font_size).x
	var lines := label.get_line_count()
	if label.max_lines_visible >= 0:
		lines = mini(lines, label.max_lines_visible)
	var height := lines * label.get_line_height() + (lines - 1) * label.get_theme_constant("line_spacing")
	return _aligned(label.size, Vector2(width, height), label.horizontal_alignment, label.vertical_alignment)


## The whole height of the row: it does not change when the selected entry grows.
static func _button_area(button: Button) -> Rect2:
	var width := button.get_theme_font("font").get_string_size(button.atr(button.text),
			HORIZONTAL_ALIGNMENT_LEFT, -1, button.get_theme_font_size("font_size")).x
	var box := button.get_theme_stylebox("normal")
	return _aligned(button.size, Vector2(width + box.get_margin(SIDE_LEFT) + box.get_margin(SIDE_RIGHT),
			button.size.y), button.alignment, VERTICAL_ALIGNMENT_CENTER)


## A block of `inner` px placed in `outer` px. "Fill" counts as left (or top).
static func _aligned(outer: Vector2, inner: Vector2, horizontal: int, vertical: int) -> Rect2:
	var share := Vector2.ZERO
	if horizontal == HORIZONTAL_ALIGNMENT_CENTER:
		share.x = 0.5
	elif horizontal == HORIZONTAL_ALIGNMENT_RIGHT:
		share.x = 1.0
	if vertical == VERTICAL_ALIGNMENT_CENTER:
		share.y = 0.5
	elif vertical == VERTICAL_ALIGNMENT_BOTTOM:
		share.y = 1.0
	return Rect2((outer - inner) * share, inner)

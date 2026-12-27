extends Control
## Background shared by every menu screen (mock-ups 09 and 10): the dark colour and a faint dashed
## grid with small marks (squares and diamonds) at some crossings. Drawn by code, theme colours
## only. The grid is anchored on the 1920 x 1080 zone and also fills the bands around it.
##
## At rest, no text is crossed by the grid: a dash or a mark that would touch a visible text is left
## out, whole, and so is a short run of dashes left alone between two holes. One rule for every
## screen: the texts are found in the interface beside this node, no screen declares anything. A screen that slides in counts as already at its place, so the grid
## does not flicker behind it: the moving text may cross a few dashes during the slide (0.2 s).
## Moving the selection does not change the grid either: a text has the place of its selected size, and
## the help bar, whose words follow the selection, keeps its whole row.
##
## Lines and dashes are laid on whole pixels of the screen, whatever the stretch of the window: a
## line of 2 units is 1.33 pixels wide in 1280 x 800, and one line out of three stood out.

const MenuTheme := preload("res://menus/menu_theme.gd")
const MenuScreen := preload("res://menus/menu_screen.gd")
const MenuOptionRow := preload("res://menus/menu_option_row.gd")
const MenuKeyCap := preload("res://menus/menu_key_cap.gd")
const MenuHelpBar := preload("res://menus/menu_help_bar.gd")
const MenuFlag := preload("res://menus/menu_flag.gd")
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
## The same around a mark: a full shape right after a sentence reads as one more character.
const MARK_MARGIN := 30.0
## A text that moves by no more than this, in px, keeps the hole it has (the margin is larger). On
## some screens the selected row is 4 px higher than the others and pushes its neighbours.
const TOLERANCE := 4.5
## The fewest dashes in a row between two holes; fewer look like a stray stroke.
const SHORTEST_RUN := 4

## Where the texts are, in the coordinates of this node.
var _texts: Array[Rect2] = []
## From this node to the pixels of the screen, as last drawn.
var _to_screen := Transform2D.IDENTITY


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	resized.connect(queue_redraw)
	# After the screens, so a text that changed in this frame is seen in this frame.
	process_priority = 100


func _process(_delta: float) -> void:
	if not is_visible_in_tree():
		return
	var found := text_areas()
	# The stretch changes without `resized` between two windows of the same shape.
	var to_screen := get_viewport_transform() * get_global_transform()
	if _moved(found) or to_screen != _to_screen:
		_texts = found
		_to_screen = to_screen
		queue_redraw()


## True if a text came, went, or left the hole kept for it.
func _moved(found: Array[Rect2]) -> bool:
	if found.size() != _texts.size():
		return true
	for i in found.size():
		var from := (found[i].position - _texts[i].position).abs()
		var to := (found[i].end - _texts[i].end).abs()
		if maxf(maxf(from.x, from.y), maxf(to.x, to.y)) > TOLERANCE:
			return true
	return false


## The gray of the grid.
static func grid_color() -> Color:
	return MenuTheme.BACKGROUND.lerp(MenuTheme.BORDER, STRENGTH)


func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), MenuTheme.BACKGROUND)
	for dash in dashes():
		draw_rect(dash, grid_color())
	for mark in marks():
		var at := mark.get_center()
		if _is_square(at):
			draw_rect(mark, grid_color())
		else:
			var d := mark.size / 2.0
			draw_colored_polygon(PackedVector2Array([at + Vector2(0, -d.y), at + Vector2(d.x, 0),
					at + Vector2(0, d.y), at + Vector2(-d.x, 0)]), grid_color())


func _origin() -> Vector2:
	return ((size - ZONE) / 2.0).round()


## Every dash that is drawn. A dash is centred on the middle of the window in both directions,
## whatever its size.
func dashes() -> Array[Rect2]:
	var out: Array[Rect2] = []
	var origin := _origin()
	var first := Vector2i((-origin / CELL).floor())
	var last := Vector2i(((size - origin) / CELL).ceil())
	for i in range(first.x, last.x + 1):
		_add_line(out, origin.x + i * CELL.x, Vector2.AXIS_Y)
	for j in range(first.y, last.y + 1):
		_add_line(out, origin.y + j * CELL.y, Vector2.AXIS_X)
	return out


## One line of the grid along `axis`, at `at` on the other axis.
func _add_line(out: Array[Rect2], at: float, axis: int) -> void:
	var across := 1 - axis
	var line := _thickness(at, across)
	# In pixels of the screen, from here to the end of the loop: dashes and gaps are all equal.
	var pixels := _to_screen.get_scale()[axis]
	var dash := maxi(roundi(DASH * pixels), 1)
	var length := roundi(size[axis] * pixels)
	var start := roundi((length - dash) / 2.0)
	start -= ceili(float(start) / (2 * dash)) * 2 * dash
	var run: Array[Rect2] = []
	var after_hole := false
	for from in range(start, length, 2 * dash):
		var piece := Rect2()
		piece.position[axis] = maxi(from, 0) / pixels
		piece.end[axis] = mini(from + dash, length) / pixels
		piece.position[across] = line.x
		piece.end[across] = line.y
		if not piece.has_area():
			continue
		if _is_free(piece, TEXT_MARGIN):
			run.append(piece)
			continue
		# A hole: the run that ends here stays if it is long enough or comes from the edge.
		if not after_hole or run.size() >= SHORTEST_RUN:
			out.append_array(run)
		run.clear()
		after_hole = true
	out.append_array(run)


## The two edges of a line whose middle is at `at` along `across`: on whole pixels of the screen,
## the width rounded up.
func _thickness(at: float, across: int) -> Vector2:
	var pixels := _to_screen.get_scale()[across]
	# The small term: 2.0 must not become 3 pixels because of a rounding of the stretch.
	var width := ceili(LINE_WIDTH * pixels - 0.01)
	var from := roundi(at * pixels - width / 2.0)
	return Vector2(from, from + width) / pixels


func _is_free(shape: Rect2, margin: float) -> bool:
	for text in _texts:
		if text.grow(margin).intersects(shape):
			return false
	return true


## The rectangles of the marks that are drawn: odd rows, even columns, a square then a diamond,
## each centred on its two lines.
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
			var mark := Rect2()
			for axis in 2:
				var line := _thickness(at[axis], axis)
				var pixels := _to_screen.get_scale()[axis]
				# As many whole pixels on each side of the line.
				var side := MARK_SIZE if _is_square(at) else MARK_SIZE * 1.35
				var beyond := roundi((side - (line.y - line.x)) / 2.0 * pixels) / pixels
				mark.position[axis] = line.x - beyond
				mark.end[axis] = line.y + beyond
			if _is_free(mark, MARK_MARGIN):
				out.append(mark)
	return out


func _is_square(at: Vector2) -> bool:
	return posmod(roundi((at.x - _origin().x) / CELL.x) / 2, 2) == 0


## Where the visible texts of the interface are, every screen at its place.
func text_areas() -> Array[Rect2]:
	var out: Array[Rect2] = []
	var interface := get_parent().get_node_or_null(^"UiRoot") as Control
	if interface == null:
		return out
	for child in interface.get_children():
		if child is Control:
			# A screen fills the interface: its position is only what is left of its slide.
			var slide: Vector2 = child.position if child is MenuScreen else Vector2.ZERO
			# The size of the selected entry, by the name every screen that has one gives it.
			var selected = child.get(&"SIZE_SELECTED")
			_collect(child, -global_position - slide, selected if selected is int else 0, out)
	return out


func _collect(control: Control, offset: Vector2, selected_size: int, out: Array[Rect2]) -> void:
	if not control.visible:
		return
	if control is MenuHelpBar:
		out.append(Rect2(control.global_position + offset, control.size))
		return
	for area in _areas_of(control, selected_size):
		out.append(Rect2(control.global_position + offset + area.position, area.size))
	for child in control.get_children():
		if child is Control:
			_collect(child, offset, selected_size, out)


## The parts of `control` that hold text, in its own coordinates.
static func _areas_of(control: Control, selected_size: int) -> Array[Rect2]:
	if control is Label:
		return [] if control.text.is_empty() else [_label_area(control)]
	if control is MenuFlag:
		# The name beside the flag, shown only when it is selected: its place is kept.
		var name_area := _label_area(control.name_label)
		return [Rect2(control.name_label.position + name_area.position, name_area.size)]
	if control is Button:
		if control.text.is_empty():
			return []
		var areas: Array[Rect2] = [_button_area(control, selected_size)]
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


## The whole height of the row and the width of the selected size: nothing changes when the
## selection moves.
static func _button_area(button: Button, selected_size: int) -> Rect2:
	var width := button.get_theme_font("font").get_string_size(button.atr(button.text),
			HORIZONTAL_ALIGNMENT_LEFT, -1, maxi(button.get_theme_font_size("font_size"), selected_size)).x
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

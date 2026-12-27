extends "res://menus/menu_steam_screen.gd"
## PROVISIONAL Steam group screen (spec 008, task 7): the list of identifiers, then launch. Same
## function as `--room=steam --ids=<list>` (launch.gd); the file variant stays on the command line.
##
## The field cannot show eight identifiers: the Players column says how many are in the list and
## writes each one in full on its own line, in the order of the list. Nothing to focus or scroll, so
## it reads the same with the keyboard, the mouse and the gamepad. An item is shown as typed, even
## wrong: only the bridge judges it, and Launch is never blocked here. An empty item (two commas in a
## row, a last comma) keeps its place, as the bridge reads it. A longer list has one more line. With an
## empty place or one player too many, the title says to correct the list and the line at fault is
## marked: a sign in a light block and bold, no colour (red is danger, yellow is a goal).

## Lines of the column (a group is 2 to 8, spec 006).
const PLACES := 8
const LINE_HEIGHT := 42.0
const MARK_WIDTH := 22.0
const NUMBER_WIDTH := 40.0
const COLUMN_GAP := 6
const SIZE_COUNT := 32
const SIZE_ID := 30
const SIZE_MARK := 24
const EMPTY_PLACE := "—"
## Before the number of a line to correct.
const MARK := "!"

var _mark_block := StyleBoxFlat.new()
## The identifier labels, first place first, then the one of the line after the last place.
var _lines: Array[Label] = []

@onready var _ids: LineEdit = $Form/Ids
@onready var _count: Label = $Players/Count


func _ready() -> void:
	_mark_block.bg_color = MenuTheme.TEXT
	# Before the base, which shows the entry.
	for place in PLACES + 1:
		_add_line(place + 1)
	_count.add_theme_font_override("font", MenuTheme.bold_font())
	_count.add_theme_font_size_override("font_size", SIZE_COUNT)
	super()


## One place of the column: its number, then the identifier.
func _add_line(number: int) -> void:
	var line := HBoxContainer.new()
	line.name = "Line%d" % number
	line.mouse_filter = Control.MOUSE_FILTER_IGNORE
	line.custom_minimum_size.y = LINE_HEIGHT
	line.add_theme_constant_override("separation", COLUMN_GAP)
	for column in ["Mark", "Number", "Id"]:
		var label := Label.new()
		label.name = column
		label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
		label.size_flags_vertical = Control.SIZE_FILL
		label.add_theme_font_size_override("font_size", SIZE_ID)
		line.add_child(label)
	var mark: Label = line.get_node("Mark")
	mark.custom_minimum_size.x = MARK_WIDTH
	mark.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	mark.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	mark.add_theme_font_size_override("font_size", SIZE_MARK)
	mark.add_theme_color_override("font_color", MenuTheme.BACKGROUND)
	var place: Label = line.get_node("Number")
	place.custom_minimum_size.x = NUMBER_WIDTH
	MenuText.show_raw(place, str(number))
	var id: Label = line.get_node("Id")
	id.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	id.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	_lines.append(id)
	$Players.add_child(line)


func _write_entry() -> void:
	super()
	var items := PackedStringArray()
	if not _ids.text.strip_edges().is_empty():
		for item in _ids.text.split(","):
			items.append(item.strip_edges())
	var filled := items.size() - items.count("")
	var to_correct := filled < items.size() or filled > PLACES
	MenuText.show_raw(_count, tr(&"ROOM_STEAM_LIST_TO_CORRECT") if to_correct else _count_text(filled))
	for place in PLACES:
		_write_place(place, items)
	# The line after the last place: an empty item with its number, else how many are too many, else
	# (an empty place before) the identifier it pushed there.
	var blank := items.find("", PLACES)
	_lines[PLACES].get_parent().visible = items.size() > PLACES
	if blank < 0 and filled > PLACES:
		_write_line(PLACES, "+%d" % (filled - PLACES), tr(&"ROOM_STEAM_IDS_EXTRA") % PLACES, true, true)
	else:
		_write_place(PLACES, items, maxi(blank, PLACES))


func _count_text(filled: int) -> String:
	match filled:
		0:
			return tr(&"ROOM_STEAM_COUNT_NONE")
		1:
			return tr(&"ROOM_STEAM_COUNT_ONE")
	return tr(&"ROOM_STEAM_COUNT") % filled


## Line `line` shows the item of rank `rank` (its own by default).
func _write_place(line: int, items: PackedStringArray, rank := line) -> void:
	var there := rank < items.size()
	var blank := there and items[rank].is_empty()
	var words := tr(&"ROOM_STEAM_IDS_BLANK") if blank else (items[rank] if there else EMPTY_PLACE)
	_write_line(line, str(rank + 1), words, there, blank)


func _write_line(line: int, number: String, words: String, bright: bool, to_correct: bool) -> void:
	var labels := _lines[line].get_parent().get_children()
	for i in 3:
		var label: Label = labels[i]
		MenuText.show_raw(label, [MARK if to_correct else "", number, words][i])
		if to_correct:
			label.add_theme_font_override("font", MenuTheme.bold_font())
		else:
			label.remove_theme_font_override("font")
		if i == 0:
			label.add_theme_stylebox_override("normal", _mark_block if to_correct else StyleBoxEmpty.new())
			continue
		# The number of a right line is quieter than its identifier.
		var light: bool = to_correct or (bright and i == 2)
		label.add_theme_color_override("font_color", MenuTheme.TEXT if light else MenuTheme.TEXT_DIM)


## A list pasted with one identifier per line, or with spaces or semicolons, is written with commas.
## Two commas in a row stay: an identifier is missing there. One identifier comes without any.
func _pasted(text: String) -> String:
	var list := RegEx.create_from_string(" *[,;] *| +").sub(super(text), ",", true)
	return list if _several(list) else list.replace(",", "")


static func _several(list: String) -> bool:
	return list.split(",", false).size() > 1


## A selection is replaced. Else several identifiers are the new list, and one is a friend to add at
## the end, wherever the caret is.
func _write_paste(field: LineEdit, pasted: String) -> void:
	var before := "" if _several(pasted) else field.text
	var after := ""
	if field.has_selection():
		before = field.text.left(field.get_selection_from_column())
		after = field.text.substr(field.get_selection_to_column())
	field.deselect()
	before += _missing_comma(before, pasted)
	after = _missing_comma(pasted, after) + after
	field.text = before + pasted + after
	field.caret_column = before.length() + pasted.length()


## "," if the two would be read as one identifier once side by side.
static func _missing_comma(left: String, right: String) -> String:
	var ends := [left.strip_edges().right(1), right.strip_edges().left(1)]
	return "" if "" in ends or "," in ends else ","


func _launch_attempt(sim: SimDisplay) -> Dictionary:
	return Launch.room_steam(sim, _ids.text, "", "", arena)


func _id_attempt(sim: SimDisplay) -> Dictionary:
	return Launch.room_steam(sim, "", "")


func _entry_field() -> LineEdit:
	return _ids


func _entry_caption() -> Label:
	return $Form/IdsCaption


func _empty_caption() -> String:
	return tr(&"ROOM_STEAM_IDS_EMPTY")


func _remembered_entry() -> String:
	return _settings.group_ids()


func _remember_entry(text: String) -> void:
	_settings.remember_group_ids(text)


func _arenas() -> Array[String]:
	return Reglages.GROUP_ARENAS


func _remembered_arena() -> String:
	return _settings.group_arena()


func _remember_arena(value: String) -> void:
	_settings.remember_group_arena(value)

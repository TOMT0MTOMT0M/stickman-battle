extends "res://menus/menu_steam_screen.gd"
## PROVISIONAL Steam group screen (spec 008, task 7): the list of identifiers, then launch. Same
## function as `--room=steam --ids=<list>` (launch.gd); the file variant stays on the command line.
##
## The field cannot show eight identifiers: the Players column says how many are in the list and
## writes each one in full on its own line, in the order of the list. Nothing to focus or scroll, so
## it reads the same with the keyboard, the mouse and the gamepad. An item is shown as typed, even
## wrong: only the bridge judges it. An empty item (two commas in a row, a last comma) keeps its place
## and is counted, as the bridge reads it. A longer list has one more line, which says what is wrong
## after the last place.

## Lines of the column (a group is 2 to 8, spec 006).
const PLACES := 8
const LINE_HEIGHT := 42.0
const NUMBER_WIDTH := 44.0
const SIZE_COUNT := 32
const SIZE_ID := 30
const EMPTY_PLACE := "—"

## The identifier labels, first place first, then the one of the line after the last place.
var _lines: Array[Label] = []

@onready var _ids: LineEdit = $Form/Ids
@onready var _count: Label = $Players/Count


func _ready() -> void:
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
	for column in ["Number", "Id"]:
		var label := Label.new()
		label.name = column
		label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
		label.size_flags_vertical = Control.SIZE_FILL
		label.add_theme_font_size_override("font_size", SIZE_ID)
		line.add_child(label)
	var place: Label = line.get_node("Number")
	place.custom_minimum_size.x = NUMBER_WIDTH
	place.add_theme_color_override("font_color", MenuTheme.TEXT_DIM)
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
	MenuText.show_raw(_count, tr(&"ROOM_STEAM_COUNT") % [items.size(), PLACES])
	for place in PLACES:
		var filled := place < items.size()
		var text := items[place] if filled else EMPTY_PLACE
		MenuText.show_raw(_lines[place], tr(&"ROOM_STEAM_IDS_BLANK") if text.is_empty() else text)
		_lines[place].add_theme_color_override("font_color", MenuTheme.TEXT if filled else MenuTheme.TEXT_DIM)
	_write_beyond(items)


## The line after the last place, hidden when there is nothing there: the first empty item, with its
## number, else how many identifiers are too many.
func _write_beyond(items: PackedStringArray) -> void:
	var line: Control = _lines[PLACES].get_parent()
	line.visible = items.size() > PLACES
	if not line.visible:
		return
	var blank := items.find("", PLACES)
	MenuText.show_raw(line.get_node("Number"), str(blank + 1) if blank >= 0 else "+%d" % (items.size() - PLACES))
	MenuText.show_raw(_lines[PLACES], tr(&"ROOM_STEAM_IDS_BLANK") if blank >= 0
			else tr(&"ROOM_STEAM_IDS_EXTRA") % PLACES)


## A list pasted with one identifier per line, or with spaces or semicolons, is written with commas.
## Two commas in a row stay: an identifier is missing there.
func _pasted(text: String) -> String:
	return RegEx.create_from_string(" *[,;] *| +").sub(super(text), ",", true)


## Friends pasted one by one: a number never joins its neighbour, the missing comma is added.
func _joined(before: String, pasted: String, after: String) -> String:
	if RegEx.create_from_string("[0-9]\\s*$").search(before) != null and not pasted.begins_with(","):
		pasted = "," + pasted
	if RegEx.create_from_string("^\\s*[0-9]").search(after) != null and not pasted.ends_with(","):
		pasted += ","
	return pasted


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

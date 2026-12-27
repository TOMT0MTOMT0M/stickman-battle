extends "res://menus/menu_dev_screen.gd"
## Base of the two PROVISIONAL Steam screens (duel and group). Nodes the scene must have, under
## Form: Arena (a `menu_option_row.gd` choice), Launch, ShowId (Button), OwnId (Label), Back
## (Button), and the caption of the entry field, above it.
##
## The own Steam identifier comes from the bridge only (`steam_id` of a launch result: asking for
## it initialises Steam), so only a press on ShowId or on Launch with the list empty can show it;
## nothing here calls Steam when the screen opens. Once the bridge has given it, ShowId copies it
## to the clipboard. Without the `steam` feature the bridge refuses with its own text and no
## identifier is ever shown: it is never invented.
##
## The last entry the bridge accepted is remembered by `Reglages` (spec 008, criterion 47) and fills
## the field when the screen opens; the focus is then on Launch. Never printed: it is personal.
##
## The arena row (spec 016): Left and Right, Enter, A or a click change it. It is remembered like the
## entry, after an accepted launch only. Every player has to choose the same one.
##
## The entry is only shown, never judged (the bridge does that): while the field is empty, its caption
## says what to put in it.

const MenuOptionRow := preload("res://menus/menu_option_row.gd")
const Reglages := preload("res://reglages.gd")

## Longest text a paste reads: eight identifiers take 143 characters, a whole web page is cut.
const PASTE_MAX := 1024
## Characters nobody sees, brought by a chat or a web page (first and last of each range). Left in,
## the bridge refuses a number that looks right.
const INVISIBLE := [[0x200B, 0x200F], [0x202A, 0x202E], [0x2060, 0x2060], [0xFEFF, 0xFEFF]]

## The chosen arena, as written in the settings file and given to launch.gd.
var arena := Launch.FLAT_ARENA
## The own identifier the bridge gave, "" until it did.
var steam_id := ""
var _settings: Node
## The entry as last shown, and the catalogue key the scene gives to the caption.
var _shown_entry := ""
var _context_menu_taken := false
## What the Paste of the right click does, decided when that menu opens.
var _context_menu_replaces := false
var _caption_key := ""

@onready var _arena_row: Button = $Form/Arena
@onready var _launch_button: Button = $Form/Launch
@onready var _show_id: Button = $Form/ShowId
@onready var _own_id: Label = $Form/OwnId
@onready var _back_button: Button = $Form/Back


func _ready() -> void:
	super()
	for button in [_launch_button, _show_id]:
		button.add_to_group(Launch.GROUP)
	_launch_button.pressed.connect(func(): _try_launch(_launch_attempt, _launch_button))
	_show_id.pressed.connect(_on_show_id)
	_back_button.pressed.connect(func(): menu.pop())
	_own_id.add_theme_font_size_override("font_size", SIZE_CAPTION)
	_settings = get_node_or_null(^"/root/Reglages")
	if _settings != null:
		_entry_field().text = _remembered_entry()
		arena = _remembered_arena()
	_arena_row.kind = MenuOptionRow.KIND_CHOICE
	_arena_row.stepped.connect(_step_arena)
	_arena_row.pressed.connect(_step_arena.bind(1))
	_show_arena()
	_caption_key = _entry_caption().text
	_write_entry()


## The text of the field changes by typing, by the paste of the gamepad (which emits nothing) and
## by code: it is compared rather than listened to.
func _process(_delta: float) -> void:
	if _entry_field().text != _shown_entry:
		_write_entry()


func initial_focus() -> Control:
	return _entry_field() if _entry_field().text.is_empty() else _launch_button


## Enter in the field goes to Launch, past the arena: paste, Enter, Enter launches as it is.
func _submitted(_field: LineEdit) -> void:
	_launch_button.grab_focus()


## A field reached with the arrows is focused without being edited: Godot's LineEdit would then take
## Enter as "edit" and ignore Ctrl+V. Here Enter goes on, and Ctrl+V replaces the whole entry, like A
## on the gamepad. While the player is writing, Ctrl+V pastes at the caret as everywhere.
func _field_input(event: InputEvent, field: LineEdit) -> void:
	if event is InputEventKey and event.pressed and event.is_action(&"ui_paste", true):
		field.accept_event()
		# A held Ctrl+V pastes once.
		if not event.echo:
			_paste(field, _paste_replaces(field))
		return
	if event.is_pressed() and (event.is_action(&"ui_menu") \
			or (event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_RIGHT)):
		_take_context_menu(field)
	if event is InputEventKey and event.pressed and not event.echo and not field.is_editing() \
			and event.is_action(&"ui_text_submit", true):
		field.edit()
	super(event, field)


## True if a paste replaces the whole field: when the player is not writing in it.
func _paste_replaces(field: LineEdit) -> bool:
	return not field.is_editing()


## Pastes over the selection, or over everything. LineEdit's own paste is not used: it removes the
## line breaks, so a list of one identifier per line became a single number.
func _paste(field: LineEdit, everything: bool) -> void:
	var text := _pasted(clipboard_source.call())
	if text.is_empty():
		return
	var from := field.caret_column
	var to := from
	if everything:
		from = 0
		to = field.text.length()
	elif field.has_selection():
		from = field.get_selection_from_column()
		to = field.get_selection_to_column()
	text = _joined(field.text.left(from), text, field.text.substr(to))
	field.deselect()
	if to > from:
		field.delete_text(from, to)
	field.caret_column = from
	field.insert_text_at_caret(text)


## `text` as it is written between `before` and `after`, what stays in the field around it.
func _joined(_before: String, text: String, _after: String) -> String:
	return text


## What the clipboard gives, on one line: every blank is a space, none around, nothing invisible.
func _pasted(text: String) -> String:
	var line := ""
	for character in text.left(PASTE_MAX):
		var code := character.unicode_at(0)
		if INVISIBLE.any(func(ends: Array) -> bool: return code >= ends[0] and code <= ends[1]):
			continue
		line += " " if code in Reglages.BLANKS else character
	return line.strip_edges()


## The Paste of the right click goes the same way as Ctrl+V; the rest of the menu is LineEdit's. Taken
## when the menu is about to open: asking for it creates it, with text fields of its own.
func _take_context_menu(field: LineEdit) -> void:
	# Now: the click that opens the menu puts the field in edition.
	_context_menu_replaces = _paste_replaces(field)
	if _context_menu_taken:
		return
	_context_menu_taken = true
	var popup := field.get_menu()
	for connection in popup.id_pressed.get_connections():
		popup.id_pressed.disconnect(connection["callable"])
	popup.id_pressed.connect(func(id: int):
		if id == LineEdit.MENU_PASTE:
			_paste(field, _context_menu_replaces)
		else:
			field.menu_option(id))


## What the keys do on the focused control, and nothing else: Enter goes on from the field, and
## presses a button; the arena row is changed. The bar asks again when the focus moves.
func help_actions() -> Array:
	var focused := get_viewport().gui_get_focus_owner() if is_inside_tree() else null
	if focused == null or not is_ancestor_of(focused):
		focused = initial_focus()
	if focused == _entry_field():
		return [&"choose", &"change", &"next", &"paste", &"back"]
	if focused == _arena_row:
		return [&"choose", &"change", &"back"]
	return [&"choose", &"confirm", &"back"]


## The field of the screen: the opponent, or the list of the group.
func _entry_field() -> LineEdit:
	return null


## The label above the field.
func _entry_caption() -> Label:
	return null


## What the caption says while the field is empty: what to put in it (translated).
func _empty_caption() -> String:
	return ""


## Shows the entry as it is now: here the caption, brighter while something is missing.
func _write_entry() -> void:
	_shown_entry = _entry_field().text
	var empty := _shown_entry.strip_edges().is_empty()
	var caption := _entry_caption()
	MenuText.show_raw(caption, _empty_caption() if empty else tr(_caption_key))
	caption.add_theme_color_override("font_color", MenuTheme.TEXT if empty else MenuTheme.TEXT_DIM)


## What `Reglages` kept for this screen.
func _remembered_entry() -> String:
	return ""


## Gives `Reglages` an entry the bridge accepted.
func _remember_entry(_text: String) -> void:
	pass


## The arenas of the mode, the default first.
func _arenas() -> Array[String]:
	return [Launch.FLAT_ARENA]


## What `Reglages` kept of the arena for this screen.
func _remembered_arena() -> String:
	return Launch.FLAT_ARENA


## Gives `Reglages` the arena of an accepted launch.
func _remember_arena(_value: String) -> void:
	pass


func _step_arena(direction: int) -> void:
	var arenas := _arenas()
	arena = arenas[posmod(arenas.find(arena) + direction, arenas.size())]
	# The refusal of the previous choice no longer applies.
	_show_message("")
	_show_arena()


## The value of the row, written by code (again when the language changes).
func _show_arena() -> void:
	var label := tr(&"ARENA_FLAT")
	match arena:
		"ledges":
			label = tr(&"ARENA_LEDGES")
		"hanging_roof":
			label = tr(&"ARENA_HANGING_ROOF")
	_arena_row.show_value(label)


## The launch function of the mode, with the fields as they are (set by the screen).
func _launch_attempt(_sim: SimDisplay) -> Dictionary:
	return {}


## The same function with every field empty: the bridge then gives the own identifier only.
func _id_attempt(_sim: SimDisplay) -> Dictionary:
	return {}


func _on_show_id() -> void:
	if not steam_id.is_empty():
		_show_message(tr(&"STEAM_COPIED") if clipboard_sink.call(steam_id) else "")
		return
	# Not a launch: the result is the identifier alone (or a refusal), and no game starts.
	_try_launch(_id_attempt, _show_id)


func _after_attempt(result: Dictionary) -> void:
	# `duel` is true only when a game starts with what was typed: never a refusal, never the own
	# identifier alone (empty field, or ShowId).
	if _settings != null and result.get("ok", false) and result.get("duel", false):
		_remember_entry(_entry_field().text)
		_remember_arena(arena)
	var id := str(result.get("steam_id", ""))
	if id.is_empty():
		return
	steam_id = id
	_write_id()


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		_write_id()
		_show_arena()
		_write_entry()


## The two texts written by code once the bridge gave the identifier.
func _write_id() -> void:
	if steam_id.is_empty():
		return
	MenuText.show_raw(_own_id, tr(&"STEAM_OWN_ID") % steam_id)
	_show_id.text = tr(&"STEAM_COPY_ID")

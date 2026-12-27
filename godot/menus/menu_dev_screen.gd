extends "res://menus/menu_screen.gd"
## Base of the PROVISIONAL development screens (spec 008, tasks 6 and 7): the launch list and the
## three entry forms. Same look as the main menu (list on the left, bold entries, the selected one
## bigger, the shared grid behind), no mock-up exists for them. Nodes the
## scene must have: Title, Sub, Message (a Label). A screen shows a bridge message with
## `_show_message` (shown as is, never translated) and a launch with `_try_launch`.
##
## Text fields never trap the focus: Godot's LineEdit swallows Escape (real key), the Down key and
## the gamepad cancel button, so the field handles them itself (`_field_input`).

const MenuTheme := preload("res://menus/menu_theme.gd")
const MenuText := preload("res://menus/menu_text.gd")
const Launch := preload("res://launch.gd")
const InputSource := preload("res://menus/input_source.gd")
const MenuVeil := preload("res://menus/menu_veil.gd")
const Reglages := preload("res://reglages.gd")

const SIZE_TITLE := 72
const SIZE_SUB := 28
const SIZE_CAPTION := 28
const SIZE_OTHER := 44
const SIZE_SELECTED := 52

## Where a paste comes from, and where a copy goes (true if it got there). A test puts its own here:
## it never touches the player's clipboard.
var clipboard_source: Callable = clipboard_text
var clipboard_sink: Callable = copy_to_clipboard


func _ready() -> void:
	var bold := MenuTheme.bold_font()
	$Title.add_theme_font_override("font", bold)
	$Title.add_theme_font_size_override("font_size", SIZE_TITLE)
	$Sub.add_theme_color_override("font_color", MenuTheme.TEXT_DIM)
	$Sub.add_theme_font_size_override("font_size", SIZE_SUB)
	$Message.add_theme_font_size_override("font_size", SIZE_SUB)
	$Message.visible = false
	_style_tree(self, bold)


## Enter in a text field: the focus goes to the next control.
func _submitted(field: LineEdit) -> void:
	_move(field, SIDE_BOTTOM)


func _style_tree(node: Node, bold: Font) -> void:
	if node is Button:
		_style_button(node, bold)
	elif node is LineEdit:
		node.gui_input.connect(_field_input.bind(node))
		node.text_submitted.connect(func(_text): _submitted(node))
	elif node is Label and String(node.name).ends_with("Caption"):
		node.add_theme_color_override("font_color", MenuTheme.TEXT_DIM)
		node.add_theme_font_size_override("font_size", SIZE_CAPTION)
	for child in node.get_children():
		_style_tree(child, bold)


## Same recipe as the main menu: bold, left aligned, no vertical margin (the row height is the
## fixed minimum height of the scene), no slab under the mouse (MenuRoot selects what is hovered),
## and the selected entry is bigger.
func _style_button(button: Button, bold: Font) -> void:
	button.add_theme_font_override("font", bold)
	button.add_theme_font_size_override("font_size", SIZE_OTHER)
	for state in ["normal", "focus", "disabled"]:
		var box: StyleBoxFlat = button.get_theme_stylebox(state).duplicate()
		box.content_margin_top = 0
		box.content_margin_bottom = 0
		button.add_theme_stylebox_override(state, box)
	button.add_theme_stylebox_override("hover", button.get_theme_stylebox("normal"))
	button.add_theme_stylebox_override("pressed", button.get_theme_stylebox("normal"))
	button.focus_entered.connect(button.add_theme_font_size_override.bind("font_size", SIZE_SELECTED))
	button.focus_exited.connect(button.add_theme_font_size_override.bind("font_size", SIZE_OTHER))


## Over a running game, the same veil as the in-game menu, behind everything: without it the
## game's light platforms cross the text. `color` is darker on the pages whose labels need it.
## Nothing is added when there is no game.
func _veil_over_game(color := MenuTheme.VEIL) -> void:
	if menu == null or menu.get("game") == null:
		return
	var veil := MenuVeil.new()
	veil.name = "Veil"
	veil.color = color
	add_child(veil)
	move_child(veil, 0)


## Shows a bridge message as is (not translated, not rewritten); an empty text hides the line.
func _show_message(text: String) -> void:
	MenuText.show_raw($Message, text)
	$Message.visible = not text.is_empty()


## One launch attempt with a NEW SimDisplay (a refusal leaves nothing behind). `attempt` is a
## Callable taking the display and returning the dictionary of a function of launch.gd. A game
## that started is handed to the menu, which fades to black and then shows it (this screen lets go
## of its reference); anything else shows the bridge's message as is, without a fade, and puts the
## focus back on `button`. Returns true if a game is starting. Nothing is tried while one already is.
func _try_launch(attempt: Callable, button: Control) -> bool:
	if menu.is_entering_game():
		return false
	var sim := SimDisplay.new()
	var result: Dictionary = attempt.call(sim)
	_after_attempt(result)
	if Launch.started(result):
		menu.launch_game(sim, result)
		return true
	_show_message(str(result.get("message", "")))
	# A refusal (not the Steam identifier alone, which is `ok`): the soft buzz.
	if not result.get("ok", false) and menu.has_method("refused"):
		menu.refused()
	button.grab_focus()
	return false


## The clipboard, "" where the display server has none (a headless run: Godot would print an
## error for each access).
static func clipboard_text() -> String:
	return DisplayServer.clipboard_get() if DisplayServer.has_feature(DisplayServer.FEATURE_CLIPBOARD) else ""


## Puts `text` in the clipboard. False where there is none.
static func copy_to_clipboard(text: String) -> bool:
	if not DisplayServer.has_feature(DisplayServer.FEATURE_CLIPBOARD):
		return false
	DisplayServer.clipboard_set(text)
	return true


## Called with every result of `_try_launch`, started or not (the Steam screens keep the
## identifier the bridge gives).
func _after_attempt(_result: Dictionary) -> void:
	pass


## What the keys do on the selected control: in a field Enter goes to the next one and A pastes, a
## button is pressed. The bar asks again when the focus moves.
func help_actions() -> Array:
	return [&"choose", &"confirm", &"back"] if _selected() is Button else [&"choose", &"next", &"paste", &"back"]


## The selected control of this screen, or the one it selects when it opens.
func _selected() -> Control:
	var focused := get_viewport().gui_get_focus_owner() if is_inside_tree() else null
	return focused if focused != null and is_ancestor_of(focused) else initial_focus()


## Focus moves in the direction of `side` (the neighbours are the stack's, edges included).
func _move(from: Control, side: Side) -> void:
	var next := from.find_valid_focus_neighbor(side)
	if next != null:
		next.grab_focus()


## A text field handed keys that Godot's LineEdit would swallow: back closes the screen, up and
## down leave the field. On the gamepad, A pastes the clipboard (T8: typing with a gamepad is not
## solved here; the keyboard's own Ctrl+V works too).
func _field_input(event: InputEvent, field: LineEdit) -> void:
	if event is InputEventKey:
		# A field reached with the arrows is selected but not being edited: a typed character starts
		# the edition, and the field takes it. Not an echo: a letter held to scroll the list may
		# walk into a field, and must write nothing there.
		if event.pressed and not event.echo and event.unicode > 32 and field.editable and not field.is_editing():
			field.edit()
		# ZQSD are letters here, never navigation: the arrows leave the field.
		if event.physical_keycode in InputSource.LETTER_BINDINGS.values():
			return
	if event.is_action_pressed(&"ui_cancel"):
		field.accept_event()
		menu.pop()
	elif event.is_action_pressed(&"ui_down"):
		field.accept_event()
		_move(field, SIDE_BOTTOM)
	elif event.is_action_pressed(&"ui_up"):
		field.accept_event()
		_move(field, SIDE_TOP)
	elif event is InputEventJoypadButton and event.pressed and event.button_index == JOY_BUTTON_A:
		field.accept_event()
		_paste(field)


## Pastes the clipboard in `field`. Nothing in it but blanks (or a picture) changes nothing.
func _paste(field: LineEdit) -> void:
	var text := _pasted(clipboard_source.call())
	if not _is_blank(text):
		_write_paste(field, text)


## What the field takes from the text of the clipboard.
func _pasted(text: String) -> String:
	return text


## Here a paste is the whole entry.
func _write_paste(field: LineEdit, text: String) -> void:
	field.text = text
	field.caret_column = text.length()


static func _is_blank(text: String) -> bool:
	for character in text:
		if character.unicode_at(0) not in Reglages.BLANKS:
			return false
	return true

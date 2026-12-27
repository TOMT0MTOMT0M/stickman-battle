extends HBoxContainer
## The one help bar of the menus (style guide: bottom left, light gray). Shows the actions the top
## screen declares (`help_actions()`), with the keyboard names OR the gamepad buttons depending on
## the last device, never both. Hidden when the stack is empty or the screen declares nothing.

const MenuTheme := preload("res://menus/menu_theme.gd")
const MenuKeyCap := preload("res://menus/menu_key_cap.gd")

const FONT_SIZE := 28
const SPACING := 40
## Bar position and height on the 1920 x 1080 base.
const POSITION := Vector2(100.0, 1000.0)
const HEIGHT := 56.0

## What an action shows. `label`: catalogue key of the word. `keyboard` / `gamepad`: the shown key
## (catalogue key of its name) and the event that must be bound in the InputMap (checked by
## menu_input_test.gd), or null when the action does not exist on that device.
## Gamepad glyphs: `button` is a lettered disc, `text` a framed name.
static var ACTIONS := {
	&"confirm": {
		"label": &"HELP_CONFIRM",
		"keyboard": {"name": &"HELP_KEY_ENTER", "action": &"ui_accept", "key": KEY_ENTER},
		"gamepad": {"name": &"HELP_PAD_A", "action": &"ui_accept", "button": JOY_BUTTON_A, "disc": true},
	},
	&"back": {
		"label": &"HELP_BACK",
		"keyboard": {"name": &"HELP_KEY_ESCAPE", "action": &"ui_cancel", "key": KEY_ESCAPE},
		"gamepad": {"name": &"HELP_PAD_B", "action": &"ui_cancel", "button": JOY_BUTTON_B, "disc": true},
	},
	&"choose": {
		"label": &"HELP_CHOOSE",
		"keyboard": {"name": &"HELP_KEY_UP_DOWN", "action": &"ui_down", "key": KEY_DOWN},
		"gamepad": {"name": &"HELP_PAD_UP_DOWN", "action": &"ui_down", "button": JOY_BUTTON_DPAD_DOWN},
	},
	&"change": {
		"label": &"HELP_CHANGE",
		"keyboard": {"name": &"HELP_KEY_LEFT_RIGHT", "action": &"ui_right", "key": KEY_RIGHT},
		"gamepad": {"name": &"HELP_PAD_LEFT_RIGHT", "action": &"ui_right", "button": JOY_BUTTON_DPAD_RIGHT},
	},
	&"next": {
		"label": &"HELP_NEXT",
		"keyboard": {"name": &"HELP_KEY_ENTER", "action": &"ui_accept", "key": KEY_ENTER},
		"gamepad": null,
	},
	&"paste": {
		"label": &"HELP_PASTE",
		"keyboard": {"name": &"HELP_KEY_PASTE", "action": &"", "key": KEY_V},
		"gamepad": {"name": &"HELP_PAD_A", "action": &"ui_accept", "button": JOY_BUTTON_A, "disc": true},
	},
}

var _stack: Node
var _source: Node
## What is drawn now: an array of [shown key text, label text] pairs (for tests).
var shown: Array = []
## The actions drawn now, as the screen gave them.
var _wanted: Array = []


func setup(stack: Node, source: Node) -> void:
	_stack = stack
	_source = source
	_stack.changed.connect(refresh)
	_source.changed.connect(func(_device): refresh())
	# A key may do something else on another control of the same screen.
	get_viewport().gui_focus_changed.connect(_on_focus_changed)
	refresh()


func _init() -> void:
	name = "HelpBar"
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_theme_constant_override("separation", SPACING)
	position = POSITION
	size = Vector2(1720.0, HEIGHT)
	# Above the screens that are added to the same parent later.
	z_index = 1


## The words are written by code: written again when the language changes. Deferred: the bar cannot
## free its items while the engine is walking them to tell them the news.
func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and _stack != null:
		refresh.call_deferred()


func _on_focus_changed(_control: Control) -> void:
	if _actions_of_top() != _wanted:
		refresh()


## The device whose keys are shown.
func device() -> StringName:
	return _source.last


func refresh() -> void:
	for child in get_children():
		remove_child(child)
		child.free()
	shown.clear()
	_wanted = _actions_of_top()
	visible = false
	if _stack == null or _stack.is_empty() or _wanted.is_empty():
		return
	var pad: bool = _source.last == &"gamepad"
	var words := _words()
	var keys := {}
	for id in _wanted:
		var spec: Dictionary = ACTIONS[id]
		var glyph = spec["gamepad"] if pad else spec["keyboard"]
		# One key, one word: on the gamepad A confirms and pastes, and the first declared wins.
		if glyph == null or keys.has(glyph["name"]):
			continue
		keys[glyph["name"]] = true
		var key_text: String = words[glyph["name"]]
		var label_text: String = words[spec["label"]]
		_add_item(key_text, glyph.get("disc", false), label_text)
		shown.append([key_text, label_text])
	visible = not shown.is_empty()


## Every text of the bar, translated (the catalogue keys are written out so the key sweep of
## menu_text_test.gd sees them).
func _words() -> Dictionary:
	return {
		&"HELP_CONFIRM": tr(&"HELP_CONFIRM"),
		&"HELP_BACK": tr(&"HELP_BACK"),
		&"HELP_CHOOSE": tr(&"HELP_CHOOSE"),
		&"HELP_CHANGE": tr(&"HELP_CHANGE"),
		&"HELP_NEXT": tr(&"HELP_NEXT"),
		&"HELP_PASTE": tr(&"HELP_PASTE"),
		&"HELP_KEY_ENTER": tr(&"HELP_KEY_ENTER"),
		&"HELP_KEY_ESCAPE": tr(&"HELP_KEY_ESCAPE"),
		&"HELP_KEY_UP_DOWN": tr(&"HELP_KEY_UP_DOWN"),
		&"HELP_KEY_LEFT_RIGHT": tr(&"HELP_KEY_LEFT_RIGHT"),
		&"HELP_KEY_PASTE": tr(&"HELP_KEY_PASTE"),
		&"HELP_PAD_A": tr(&"HELP_PAD_A"),
		&"HELP_PAD_B": tr(&"HELP_PAD_B"),
		&"HELP_PAD_UP_DOWN": tr(&"HELP_PAD_UP_DOWN"),
		&"HELP_PAD_LEFT_RIGHT": tr(&"HELP_PAD_LEFT_RIGHT"),
	}


func _actions_of_top() -> Array:
	if _stack == null or _stack.is_empty():
		return []
	var top: Node = _stack.top()
	return top.help_actions() if top.has_method("help_actions") else [&"confirm", &"back"]


func _add_item(key_text: String, disc: bool, label_text: String) -> void:
	var item := HBoxContainer.new()
	item.mouse_filter = Control.MOUSE_FILTER_IGNORE
	item.add_theme_constant_override("separation", 12)
	var cap := MenuKeyCap.new()
	cap.setup(key_text, disc)
	item.add_child(cap)
	var label := Label.new()
	label.text = label_text
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	label.add_theme_font_size_override("font_size", FONT_SIZE)
	label.add_theme_color_override("font_color", MenuTheme.TEXT_DIM)
	item.add_child(label)
	add_child(item)

extends "res://menus/menu_screen.gd"
## PROVISIONAL end-of-game prompt (spec 008, task 9; the real content waits for Hugo, H6 and H7).
## A small card at the top left, under the speed counter of the game, no plain background: the middle
## belongs to the big texts of the HUD and the right to the ping (online_hud.gd), so the HUD texts,
## the floor and the stickmen standing on it stay visible (one jumping up there can pass behind).
## One button leaves the game. `setup({"error": true})` is the same
## prompt over the error screen of main.gd (desynchronisation, session error), which this
## screen does not change: only the way back to the menu is added. Over an error (a refusal too),
## the card takes that message and sits in the middle: title, message and button together.
## `setup({"panic": true})`: the simulation panicked (criterion 32). Same card in the middle, a
## sentence for the player instead of the technical text (it is in the log), and one button that
## closes the game: nothing leads back to the menus.

const MenuTheme := preload("res://menus/menu_theme.gd")
const SIZE_TEXT := 32
const SIZE_BUTTON := 34
## Top left corner of the card, in px of the WINDOW: the HUD is placed from there (main.gd), not from
## the 16:9 zone of the menus. 32 is the left margin of its texts, 90 is under the speed counter.
const CARD_POSITION := Vector2(32.0, 90.0)
## Margins inside the card and above and below the button text: two lines in little height.
const CARD_PADDING := 16.0
const BUTTON_PADDING := 4.0

## After a panic, seconds during which no new press counts: the card opens in the middle of a game,
## and a player mashing a button must not close the program before reading it.
const GUARD := 1.0

var error := false
var panic := false
## What is left of GUARD (always 0 without a panic).
var guard := 0.0
## True once the card holds the message of the error screen, in the middle of the window.
var _centred := false

@onready var _text: Label = $Card/Box/Text
@onready var _back: Button = $Card/Box/Back


func setup(params: Dictionary) -> void:
	panic = bool(params.get("panic", false))
	error = panic or bool(params.get("error", false))
	guard = GUARD if panic else 0.0


func _ready() -> void:
	var bold := MenuTheme.bold_font()
	_write_text()
	_text.add_theme_font_override("font", bold)
	_text.add_theme_font_size_override("font_size", SIZE_TEXT)
	_back.add_theme_font_override("font", bold)
	_back.add_theme_font_size_override("font_size", SIZE_BUTTON)
	_back.pressed.connect(_leave)
	_slim()
	_take_the_message()
	if not _centred:
		# Deferred: the interface is centred again after this signal.
		get_viewport().size_changed.connect(_place_card, CONNECT_DEFERRED)
		_place_card()


func _process(delta: float) -> void:
	guard = maxf(guard - delta, 0.0)


## The message of main.gd's error screen moves into the card, which goes to the middle. The screen
## itself is centred in the window (menu_root.tscn), so an anchor is enough.
func _take_the_message() -> void:
	var game: Node = menu.get("game") if menu != null else null
	var label: Label = game.get("_error_label") if game != null else null
	var shown := error and label != null and label.visible
	if not shown and not panic:
		return
	_centred = true
	if shown:
		game.get_node("ErrorLayer").visible = false
	var message: Label = $Card/Box/Message
	if not panic:
		message.text = label.text
	message.visible = true
	_text.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_back.alignment = HORIZONTAL_ALIGNMENT_CENTER
	_back.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	var card: Control = $Card
	card.set_anchors_preset(Control.PRESET_CENTER)
	card.offset_left = 0.0
	card.offset_top = 0.0
	card.offset_right = 0.0
	card.offset_bottom = 0.0
	card.grow_horizontal = Control.GROW_DIRECTION_BOTH
	card.grow_vertical = Control.GROW_DIRECTION_BOTH


## The boxes of the theme, with small vertical margins.
func _slim() -> void:
	var card: PanelContainer = $Card
	var panel: StyleBox = card.get_theme_stylebox("panel").duplicate()
	panel.content_margin_top = BUTTON_PADDING
	panel.content_margin_bottom = BUTTON_PADDING
	panel.content_margin_left = CARD_PADDING
	panel.content_margin_right = CARD_PADDING
	card.add_theme_stylebox_override("panel", panel)
	for state in ["normal", "hover", "pressed", "focus"]:
		var box: StyleBox = _back.get_theme_stylebox(state).duplicate()
		box.content_margin_top = BUTTON_PADDING
		box.content_margin_bottom = BUTTON_PADDING
		_back.add_theme_stylebox_override(state, box)


## Puts the card at its place in the window, just wide and high enough for its texts.
func _place_card() -> void:
	# A deferred call can arrive after the screen was closed.
	if _centred or not is_inside_tree():
		return
	var card: Control = $Card
	card.position = get_viewport_rect().position + CARD_POSITION - get_global_rect().position
	card.reset_size()


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		_write_text()
		# Once the labels have their new size.
		_place_card.call_deferred()


func _write_text() -> void:
	if error:
		_text.text = tr(&"GAME_OVER_STOPPED_TEXT")
	if panic:
		$Card/Box/Message.text = tr(&"GAME_OVER_PANIC_TEXT")
		_back.text = tr(&"GAME_OVER_QUIT")


func _input(event: InputEvent) -> void:
	if guard <= 0.0:
		return
	if event.is_action_pressed(&"ui_accept", true) or event.is_action_pressed(&"ui_cancel", true) \
			or (event is InputEventMouseButton and event.pressed):
		get_viewport().set_input_as_handled()


## Escape, B and the right click do what the button does (one press, echoes ignored). The stack
## cannot pop its last screen, so back is handled here.
func _unhandled_input(event: InputEvent) -> void:
	if is_visible_in_tree() and event.is_action_pressed(&"ui_cancel"):
		get_viewport().set_input_as_handled()
		_leave()


func _leave() -> void:
	if panic:
		menu.quit_game()
	else:
		menu.leave_game()


func initial_focus() -> Control:
	return _back


## The card is at the top left (in the middle over an error).
func leaves_low_place_free() -> bool:
	return true


## No help bar: the card is all this screen shows over the game.
func help_actions() -> Array:
	return []

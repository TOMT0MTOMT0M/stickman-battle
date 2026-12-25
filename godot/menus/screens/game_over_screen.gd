extends "res://menus/menu_screen.gd"
## PROVISIONAL end-of-game prompt (spec 008, task 9; the real content waits for Hugo, H6 and H7).
## A small card at the top left, under the speed counter of the game, no plain background: the middle
## belongs to the big texts of the HUD and the right to the ping (online_hud.gd), so the HUD texts,
## the floor and the stickmen standing on it stay visible (one jumping up there can pass behind).
## One button leaves the game. `setup({"error": true})` is the same
## prompt over the error screen of main.gd (panic, desynchronisation, session error), which this
## screen does not change: only the way back to the menu is added.

const MenuTheme := preload("res://menus/menu_theme.gd")
const SIZE_TEXT := 32
const SIZE_BUTTON := 34
## Top left corner of the card, in px of the WINDOW: the HUD is placed from there (main.gd), not from
## the 16:9 zone of the menus. 32 is the left margin of its texts, 90 is under the speed counter.
const CARD_POSITION := Vector2(32.0, 90.0)
## Margins inside the card and above and below the button text: two lines in little height.
const CARD_PADDING := 16.0
const BUTTON_PADDING := 4.0

var error := false

@onready var _text: Label = $Card/Box/Text
@onready var _back: Button = $Card/Box/Back


func setup(params: Dictionary) -> void:
	error = bool(params.get("error", false))


func _ready() -> void:
	var bold := MenuTheme.bold_font()
	_write_text()
	_text.add_theme_font_override("font", bold)
	_text.add_theme_font_size_override("font_size", SIZE_TEXT)
	_back.add_theme_font_override("font", bold)
	_back.add_theme_font_size_override("font_size", SIZE_BUTTON)
	_back.pressed.connect(_leave)
	_slim()
	# Deferred: the interface is centred again after this signal.
	get_viewport().size_changed.connect(_place_card, CONNECT_DEFERRED)
	_place_card()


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
	if not is_inside_tree():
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


## Escape, B and the right click do what the button does (one press, echoes ignored). The stack
## cannot pop its last screen, so back is handled here.
func _unhandled_input(event: InputEvent) -> void:
	if is_visible_in_tree() and event.is_action_pressed(&"ui_cancel"):
		get_viewport().set_input_as_handled()
		_leave()


func _leave() -> void:
	menu.leave_game()


func initial_focus() -> Control:
	return _back


## No help bar: the card is all this screen shows over the game.
func help_actions() -> Array:
	return []

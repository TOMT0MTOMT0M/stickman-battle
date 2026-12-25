extends "res://menus/menu_screen.gd"
## PROVISIONAL end-of-game prompt (spec 008, task 9; the real content waits for Hugo, H6 and H7).
## A thin card at the top, no plain background, between the top line of the HUD (score, clock,
## players left) and the big text of the end of a Last Stand round, so the HUD texts, the floor and
## the stickmen stay visible. One button leaves the game. `setup({"error": true})` is the same
## prompt over the error screen of main.gd (panic, desynchronisation, session error), which this
## screen does not change: only the way back to the menu is added.

const MenuTheme := preload("res://menus/menu_theme.gd")
const SIZE_TEXT := 24
const SIZE_BUTTON := 24
## Top and height of the card, in px from the top of the WINDOW: the HUD is placed from there
## (sabre_hud.gd, last_stand_hud.gd, online_hud.gd), not from the 16:9 zone of the menus. The lines
## above end at about 117, the big text of a Last Stand starts at about 170.
const CARD_TOP := 120.0
const CARD_HEIGHT := 44.0
const CARD_PADDING := 20.0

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


## The boxes of the theme, without their vertical margins: the card has little room.
func _slim() -> void:
	var card: PanelContainer = $Card
	var panel: StyleBox = card.get_theme_stylebox("panel").duplicate()
	panel.content_margin_top = 2
	panel.content_margin_bottom = 2
	panel.content_margin_left = CARD_PADDING
	panel.content_margin_right = CARD_PADDING
	card.add_theme_stylebox_override("panel", panel)
	for state in ["normal", "hover", "pressed", "focus"]:
		var box: StyleBox = _back.get_theme_stylebox(state).duplicate()
		box.content_margin_top = 0
		box.content_margin_bottom = 0
		_back.add_theme_stylebox_override(state, box)


func _place_card() -> void:
	var card: Control = $Card
	var top := get_viewport_rect().position.y + CARD_TOP - get_global_rect().position.y
	card.offset_top = top
	card.offset_bottom = top + CARD_HEIGHT


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		_write_text()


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

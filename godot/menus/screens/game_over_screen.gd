extends "res://menus/menu_screen.gd"
## PROVISIONAL end-of-game prompt (spec 008, task 9; the real content waits for Hugo, H6 and H7).
## A small card at the bottom, no plain background: the online HUD (ping, forfeit banner) and the
## frozen game stay readable. One button leaves the game. `setup({"error": true})` is the same
## prompt over the error screen of main.gd (panic, desynchronisation, session error), which this
## screen does not change: only the way back to the menu is added.

const MenuTheme := preload("res://menus/menu_theme.gd")
const SIZE_TEXT := 32
const SIZE_BUTTON := 34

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


## No help bar: the card sits at the bottom of the screen, where the bar would be.
func help_actions() -> Array:
	return []

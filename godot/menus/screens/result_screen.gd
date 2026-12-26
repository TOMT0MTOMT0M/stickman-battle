extends "res://menus/menu_screen.gd"
## PROVISIONAL result screen of a local match (spec 008, criterion 31, second half; Hugo, answer
## 58): rematch, change game, back to the menu. Opened by MenuRoot a moment after the bridge says
## the match is over, never online. The winner and the ranking are the ones the HUD already shows in
## the upper half of the window: this is only a row of three buttons under the floor of both games
## (the Sabre floor is at 946 px of 1080), with no veil and no help bar, so nothing of the end is
## hidden.

const MenuTheme := preload("res://menus/menu_theme.gd")
const Launch := preload("res://launch.gd")

const SIZE_OTHER := 36
const SIZE_SELECTED := 42
## Margins above and below the card and the button text: the row has little height.
const PADDING := 4.0
## Seconds after the opening during which no new press counts: a player mashing a button at the end
## of the match does not validate a choice he has not seen.
const GUARD := 0.4

## What is left of GUARD.
var guard := GUARD

@onready var _rematch: Button = $Card/Row/Rematch
@onready var _change: Button = $Card/Row/ChangeGame
@onready var _menu_button: Button = $Card/Row/MainMenu


func _ready() -> void:
	var bold := MenuTheme.bold_font()
	var card: PanelContainer = $Card
	var panel: StyleBox = card.get_theme_stylebox("panel").duplicate()
	panel.content_margin_top = PADDING
	panel.content_margin_bottom = PADDING
	card.add_theme_stylebox_override("panel", panel)
	# Left and right wrap too, as the lists do (MenuStack handles up, down and Tab).
	_rematch.focus_neighbor_left = _rematch.get_path_to(_menu_button)
	_menu_button.focus_neighbor_right = _menu_button.get_path_to(_rematch)
	for button: Button in [_rematch, _change, _menu_button]:
		button.add_theme_font_override("font", bold)
		button.add_theme_font_size_override("font_size", SIZE_OTHER)
		for state in ["normal", "focus"]:
			var box: StyleBox = button.get_theme_stylebox(state).duplicate()
			box.content_margin_top = PADDING
			box.content_margin_bottom = PADDING
			button.add_theme_stylebox_override(state, box)
		# The mouse selects (focus) instead of painting the hover slab, as in the other lists.
		button.add_theme_stylebox_override("hover", button.get_theme_stylebox("normal"))
		button.add_theme_stylebox_override("pressed", button.get_theme_stylebox("normal"))
		button.focus_entered.connect(button.add_theme_font_size_override.bind("font_size", SIZE_SELECTED))
		button.focus_exited.connect(button.add_theme_font_size_override.bind("font_size", SIZE_OTHER))
	_rematch.add_to_group(Launch.GROUP)
	_rematch.pressed.connect(func(): menu.rematch())
	_change.pressed.connect(func(): menu.change_game())
	_menu_button.pressed.connect(func(): menu.leave_to_main_menu())


func _process(delta: float) -> void:
	guard = maxf(guard - delta, 0.0)


## A press that began before the screen never reaches a button (a release alone does nothing);
## this eats the new presses of the first moment.
func _input(event: InputEvent) -> void:
	if guard <= 0.0:
		return
	if event.is_action_pressed(&"ui_accept", true) or event.is_action_pressed(&"ui_cancel", true) \
			or (event is InputEventMouseButton and event.pressed):
		get_viewport().set_input_as_handled()


## Escape, B and the right click go back to the main menu. The stack cannot pop its last screen,
## so back is handled here.
func _unhandled_input(event: InputEvent) -> void:
	if is_visible_in_tree() and event.is_action_pressed(&"ui_cancel"):
		get_viewport().set_input_as_handled()
		menu.leave_to_main_menu()


func initial_focus() -> Control:
	return _rematch


func help_actions() -> Array:
	return []

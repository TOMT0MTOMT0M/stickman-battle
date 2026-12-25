extends "res://menus/menu_screen.gd"
## Title screen (mock-up 09, spec 008 task 15): the logo and "press any key". Any new key press,
## gamepad button or mouse click opens the main menu, once. A key held since before the screen
## opened sends only echoes, which are ignored. Back (ui_cancel or a right click) asks to
## quit the game and does not count as "any key", nor does F11 (the full screen key, MenuRoot).

const MenuTheme := preload("res://menus/menu_theme.gd")

@onready var _prompt: Label = $Prompt


func _ready() -> void:
	_prompt.add_theme_font_override("font", MenuTheme.bold_font())
	_prompt.add_theme_font_size_override("font_size", 44)


func help_actions() -> Array:
	return []


func _input(event: InputEvent) -> void:
	if not is_visible_in_tree():
		return
	if _is_back(event):
		get_viewport().set_input_as_handled()
		menu.push(&"quit_game")
	elif _is_fresh_press(event) and not event.is_action(&"ui_cancel"):
		get_viewport().set_input_as_handled()
		menu.push(&"main_menu")


## A new press of back: Escape or B (`is_action_pressed` ignores echoes), or a right click.
static func _is_back(event: InputEvent) -> bool:
	if event is InputEventMouseButton:
		return event.pressed and event.button_index == MOUSE_BUTTON_RIGHT
	return event.is_action_pressed(&"ui_cancel")


static func _is_fresh_press(event: InputEvent) -> bool:
	if event is InputEventKey:
		return event.pressed and not event.echo and event.physical_keycode != KEY_F11
	if event is InputEventMouseButton:
		# The wheel is sent as a pressed mouse button: scrolling is not a press.
		return event.pressed and event.button_index in [MOUSE_BUTTON_LEFT, MOUSE_BUTTON_MIDDLE]
	return event is InputEventJoypadButton and event.pressed

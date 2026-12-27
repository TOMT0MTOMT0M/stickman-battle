extends "res://menus/menu_screen.gd"
## Main menu (mock-up 10, spec 008 task 15). Five entries; the selected one is bigger and white
## (the theme gives the white and the left bar). Play online opens the provisional launch screen,
## solo opens the Solo screen, profile and pass open "coming soon" with their name, options opens the options. The mouse over an entry selects it (MenuRoot
## gives it the focus): one look for mouse, keyboard and gamepad.
## The language flag, top right, is not one of the entries (the list wraps without it): Right from
## an entry goes to it, Left or Down goes back to the entry that was left.

const MenuTheme := preload("res://menus/menu_theme.gd")
const MenuStack := preload("res://menus/menu_stack.gd")

## Entry font sizes, in px. The row height is fixed (108 px in the scene), so the list does not
## jump when the selection moves.
const SIZE_SELECTED := 76
const SIZE_OTHER := 56
const SIZE_NAME := 40

## What each entry opens: button name -> [screen id, params].
const ENTRIES := {
	&"Online": [&"launch", {}],
	&"Solo": [&"solo", {}],
	&"Profile": [&"coming_soon", {"section": "MAIN_PROFILE"}],
	&"Pass": [&"coming_soon", {"section": "MAIN_PASS"}],
	&"Options": [&"options", {}],
}

@onready var _list: VBoxContainer = $List
@onready var _flag: Button = $Flag


func _ready() -> void:
	var bold := MenuTheme.bold_font()
	for button: Button in _list.get_children():
		button.add_theme_font_override("font", bold)
		button.add_theme_font_size_override("font_size", SIZE_OTHER)
		# No vertical margin: the height of a row is then the line height, and the fixed minimum
		# height of the scene (the selected size) wins, so no row changes size with the focus.
		for state in ["normal", "focus"]:
			var box: StyleBoxFlat = button.get_theme_stylebox(state).duplicate()
			box.content_margin_top = 0
			box.content_margin_bottom = 0
			button.add_theme_stylebox_override(state, box)
		# The mouse selects (focus) instead of painting the hover slab.
		button.add_theme_stylebox_override("hover", button.get_theme_stylebox("normal"))
		# Hovering gives the focus, so a hovered entry is drawn as the selected one.
		button.add_theme_color_override("font_hover_color", MenuTheme.SELECTED)
		button.add_theme_color_override("font_hover_pressed_color", MenuTheme.SELECTED)
		button.add_theme_stylebox_override("pressed", button.get_theme_stylebox("normal"))
		button.focus_entered.connect(_size_of.bind(button, SIZE_SELECTED))
		button.focus_exited.connect(_size_of.bind(button, SIZE_OTHER))
		var target: Array = ENTRIES[button.name]
		button.pressed.connect(func(): menu.push(target[0], target[1]))
		button.focus_neighbor_right = button.get_path_to(_flag)
		button.focus_entered.connect(_return_to.bind(button))
	$Card/Row/Name.add_theme_font_override("font", bold)
	$Card/Row/Name.add_theme_font_size_override("font_size", SIZE_NAME)
	_flag.add_to_group(MenuStack.OUTSIDE_LIST)
	_flag.focus_neighbor_top = NodePath(".")
	_flag.focus_neighbor_right = NodePath(".")
	_return_to($List/Online)


## Where the flag sends the focus back.
func _return_to(entry: Button) -> void:
	_flag.focus_neighbor_left = _flag.get_path_to(entry)
	_flag.focus_neighbor_bottom = _flag.get_path_to(entry)


func initial_focus() -> Control:
	return $List/Online


## Focuses the entry that opens the screen `id`, if there is one.
func focus_entry(id: StringName) -> void:
	for button: Button in _list.get_children():
		if ENTRIES[button.name][0] == id:
			button.grab_focus()


func _size_of(button: Button, size: int) -> void:
	button.add_theme_font_size_override("font_size", size)

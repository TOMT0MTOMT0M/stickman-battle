extends "res://menus/menu_screen.gd"
## "Coming soon" screen shared by the main menu entries that do not exist yet (solo, profile, pass,
## options). `setup({"section": "<catalogue key>"})` gives the name shown as the title; without it
## the provisional title of the catalogue stays. One focused Back button.

const MenuTheme := preload("res://menus/menu_theme.gd")

## The catalogue key of the section, "" when none was given (read by the tests).
var section := ""

@onready var _title: Label = $Box/Title
@onready var _back: Button = $Box/Back


func setup(params: Dictionary) -> void:
	section = str(params.get("section", ""))


func _ready() -> void:
	if section != "":
		_title.text = section
	_title.add_theme_font_override("font", MenuTheme.bold_font())
	_title.add_theme_font_size_override("font_size", 72)
	_back.pressed.connect(func(): menu.pop())


func initial_focus() -> Control:
	return _back

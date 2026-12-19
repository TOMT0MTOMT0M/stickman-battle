extends "res://menus/menu_screen.gd"
## PROVISIONAL (task 2): the menu root screen with one focusable button. Task 6 fills it with
## the launch modes. Texts come from the catalogue (keys in the scene).

@onready var _open: Button = $Box/Open


func _ready() -> void:
	_open.pressed.connect(func(): menu.push(&"placeholder"))


func initial_focus() -> Control:
	return _open

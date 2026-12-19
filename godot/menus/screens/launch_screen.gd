extends "res://menus/menu_screen.gd"
## PROVISIONAL (task 2): the menu root screen with one focusable button. Task 6 fills it with
## the launch modes. Hard-coded texts until the catalogue exists (task 4).

@onready var _open: Button = $Box/Open


func _ready() -> void:
	_open.pressed.connect(func(): menu.push(&"placeholder"))


func initial_focus() -> Control:
	return _open

extends "res://menus/menu_dev_screen.gd"
## The question before closing the game, asked by "back" on the title screen (spec 008, criterion 6;
## Hugo, answer 55). The focus starts on "stay"; back closes this screen (the stack does it).


func _ready() -> void:
	super()
	$List/Stay.pressed.connect(func(): menu.pop())
	$List/Quit.pressed.connect(func(): menu.quit_game())


func initial_focus() -> Control:
	return $List/Stay


func help_actions() -> Array:
	return [&"choose", &"confirm", &"back"]

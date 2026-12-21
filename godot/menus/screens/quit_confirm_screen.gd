extends "res://menus/menu_dev_screen.gd"
## The question before leaving a game from the in-game menu (spec 008, task 19; Hugo, answer 59:
## leaving is immediate, with a confirmation). The focus starts on "stay", so a double press on the
## in-game menu does not leave. What leaving does to the others (forfeit, bot) is the net's side.


func _ready() -> void:
	super()
	$Veil.color = MenuTheme.VEIL
	$List/Stay.pressed.connect(func(): menu.pop())
	$List/Quit.pressed.connect(func(): menu.leave_game())


func initial_focus() -> Control:
	return $List/Stay


func help_actions() -> Array:
	return [&"choose", &"confirm", &"back"]

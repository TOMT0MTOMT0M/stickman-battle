extends "res://menus/menu_screen.gd"
## PROVISIONAL (task 2): a test screen with two buttons, to exercise focus, edges and back.
## Replaced by real screens in tasks 6 and 7. Hard-coded texts until the catalogue (task 4).

## How many times each button was activated (read by the tests).
var activations := {&"one": 0, &"two": 0}


func _ready() -> void:
	$Box/One.pressed.connect(func(): activations[&"one"] += 1)
	$Box/Two.pressed.connect(func(): activations[&"two"] += 1)

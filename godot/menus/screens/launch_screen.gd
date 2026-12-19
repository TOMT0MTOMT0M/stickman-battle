extends "res://menus/menu_dev_screen.gd"
## PROVISIONAL launch screen (spec 008, tasks 6 and 7): the development tools that replace the
## command line arguments. The two local modes start a game right here, through the functions of
## launch.gd (the same code as the arguments of main.gd). The GDD says the game is online only:
## the local modes are development tools and say so in their label.

@onready var _sandbox: Button = $List/Sandbox
@onready var _sabre: Button = $List/Sabre
@onready var _back: Button = $List/Back


func _ready() -> void:
	super()
	for button in [_sandbox, _sabre]:
		button.add_to_group(Launch.GROUP)
	_sandbox.pressed.connect(func(): _try_launch(func(sim): return Launch.sandbox(sim, 0), _sandbox))
	_sabre.pressed.connect(func(): _try_launch(Launch.sabre_local, _sabre))
	_back.pressed.connect(func(): menu.pop())


func initial_focus() -> Control:
	return _sandbox

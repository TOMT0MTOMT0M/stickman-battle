extends "res://menus/menu_dev_screen.gd"
## PROVISIONAL launch screen (spec 008, tasks 6 and 7): the development tools that replace the
## command line arguments. The two local modes start a game right here, through the functions of
## launch.gd (the same code as the arguments of main.gd). The GDD says the game is online only:
## the local modes are development tools and say so in their label. The three network modes open
## their own entry form.

@onready var _sandbox: Button = $List/Sandbox
@onready var _sabre: Button = $List/Sabre
@onready var _back: Button = $List/Back

## What each network entry opens: button name -> screen id.
const FORMS := {&"DuelSteam": &"duel_steam", &"RoomUdp": &"room_udp", &"RoomSteam": &"room_steam"}


func _ready() -> void:
	super()
	for button in [_sandbox, _sabre]:
		button.add_to_group(Launch.GROUP)
	_sandbox.pressed.connect(func(): _try_launch(func(sim): return Launch.sandbox(sim, 0), _sandbox))
	_sabre.pressed.connect(func(): _try_launch(Launch.sabre_local, _sabre))
	for name in FORMS:
		get_node("List/%s" % name).pressed.connect(func(): menu.push(FORMS[name]))
	_back.pressed.connect(func(): menu.pop())


func help_actions() -> Array:
	return [&"choose", &"confirm", &"back"]


func initial_focus() -> Control:
	return _sandbox

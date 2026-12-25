extends "res://menus/menu_dev_screen.gd"
## PROVISIONAL launch screen (spec 008, tasks 6 and 7): the development tools that replace the
## command line arguments. The two local modes start a game right here, through the functions of
## launch.gd (the same code as the arguments of main.gd). The GDD says the game is online only:
## the local modes are development tools and say so in their label. The three network modes open
## their own entry form.

@onready var _sandbox: Button = $List/Sandbox
@onready var _sabre: Button = $List/Sabre
@onready var _last_stand: Button = $List/LastStand
@onready var _flow: Button = $List/Flow
@onready var _back: Button = $List/Back

## What each network entry opens: button name -> screen id.
const FORMS := {&"DuelSteam": &"duel_steam", &"RoomUdp": &"room_udp", &"RoomSteam": &"room_steam"}


func _ready() -> void:
	super()
	for button in [_sandbox, _sabre, _last_stand, _flow]:
		button.add_to_group(Launch.GROUP)
	_sandbox.pressed.connect(func(): _try_launch(func(sim): return Launch.sandbox(sim, 0), _sandbox))
	_sabre.pressed.connect(func(): _try_launch(Launch.sabre_local, _sabre))
	# A fresh display each time: the bridge's toggle then always opens Last Stand (never the
	# sandbox, as F8 does from inside a Last Stand). Same player count as F8.
	_last_stand.pressed.connect(func(): _try_launch(
			func(sim): return Launch.last_stand_local(sim, Launch.last_stand_players()), _last_stand))
	_flow.pressed.connect(func(): menu.launch_flow())
	for name in FORMS:
		get_node("List/%s" % name).pressed.connect(func(): menu.push(FORMS[name]))
	_back.pressed.connect(func(): menu.pop())


func help_actions() -> Array:
	return [&"choose", &"confirm", &"back"]


func initial_focus() -> Control:
	return _sandbox

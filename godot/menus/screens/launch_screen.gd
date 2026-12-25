extends "res://menus/menu_dev_screen.gd"
## PROVISIONAL "play online" screen (spec 008, tasks 6, 7 and 39, criterion 47): the online games
## by their name (each opens its own entry form), then the same two games on this PC, then the
## development tools, then back. The two local games and the sandbox start right here, through the
## functions of launch.gd (the same code as the arguments of main.gd).
## The exported game has no development tool: the nodes of the group DEV_TOOL are freed, so they
## are neither seen nor reached. A new tool is one button of the scene in that group.

## Scene group of the development tools.
const DEV_TOOL := &"dev_tool"
## What each network entry opens: button name -> screen id.
const FORMS := {&"DuelSteam": &"duel_steam", &"RoomUdp": &"room_udp", &"RoomSteam": &"room_steam"}

## True in the exported game. A test imposes it with the screen parameter `exported`.
var _exported := OS.has_feature("template")

@onready var _sandbox: Button = $List/Sandbox
@onready var _sabre: Button = $List/Sabre
@onready var _last_stand: Button = $List/LastStand
@onready var _flow: Button = $List/Flow
@onready var _back: Button = $List/Back


func setup(params: Dictionary) -> void:
	_exported = params.get("exported", _exported)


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
	if _exported:
		for tool in $List.get_children().filter(func(node): return node.is_in_group(DEV_TOOL)):
			$List.remove_child(tool)
			tool.free()


func help_actions() -> Array:
	return [&"choose", &"confirm", &"back"]


func initial_focus() -> Control:
	return $List/DuelSteam

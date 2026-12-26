extends "res://menus/menu_dev_screen.gd"
## PROVISIONAL "play online" screen (spec 008, tasks 6, 7 and 39, criterion 47): the online games
## by their name (each opens its own entry form), then the development tools, then back. The
## sandbox starts right here, through the functions of launch.gd (the same code as the arguments of
## main.gd). The games played alone are on the Solo screen.
## The exported game has no development tool: the nodes of the group DEV_TOOL are freed, so they
## are neither seen nor reached. A new tool is one button of the scene in that group.

const Build := preload("res://build.gd")
## Scene group of the development tools.
const DEV_TOOL := &"dev_tool"
## What each network entry opens: button name -> screen id.
const FORMS := {&"DuelSteam": &"duel_steam", &"RoomUdp": &"room_udp", &"RoomSteam": &"room_steam"}

@onready var _sandbox: Button = $List/Sandbox
@onready var _back: Button = $List/Back


func _ready() -> void:
	super()
	_sandbox.add_to_group(Launch.GROUP)
	_sandbox.pressed.connect(func(): _try_launch(func(sim): return Launch.sandbox(sim, 0), _sandbox))
	for name in FORMS:
		get_node("List/%s" % name).pressed.connect(func(): menu.push(FORMS[name]))
	_back.pressed.connect(func(): menu.pop())
	if Build.exported:
		for tool in $List.get_children().filter(func(node): return node.is_in_group(DEV_TOOL)):
			$List.remove_child(tool)
			tool.free()


func help_actions() -> Array:
	return [&"choose", &"confirm", &"back"]


func initial_focus() -> Control:
	return $List/DuelSteam

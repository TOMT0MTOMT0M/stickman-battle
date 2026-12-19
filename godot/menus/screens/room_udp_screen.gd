extends "res://menus/menu_dev_screen.gd"
## PROVISIONAL local UDP group screen (spec 008, task 7): slot, own address and the list of every
## player's address (loopback only; the bridge refuses anything else). Same function as
## `--room=udp --slot --local --peers` (launch.gd), the three fields are passed as typed.

@onready var _slot: LineEdit = $Form/Slot
@onready var _local: LineEdit = $Form/Local
@onready var _peers: LineEdit = $Form/Peers
@onready var _launch_button: Button = $Form/Launch
@onready var _back_button: Button = $Form/Back


func _ready() -> void:
	super()
	_launch_button.add_to_group(Launch.GROUP)
	_launch_button.pressed.connect(func():
		_try_launch(func(sim): return Launch.room_udp(sim, _slot.text, _local.text, _peers.text),
				_launch_button))
	_back_button.pressed.connect(func(): menu.pop())


func initial_focus() -> Control:
	return _slot

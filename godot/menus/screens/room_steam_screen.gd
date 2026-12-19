extends "res://menus/menu_steam_screen.gd"
## PROVISIONAL Steam group screen (spec 008, task 7): the list of identifiers, then launch. Same
## function as `--room=steam --ids=<list>` (launch.gd); the file variant stays on the command line.

@onready var _ids: LineEdit = $Form/Ids


func _launch_attempt(sim: SimDisplay) -> Dictionary:
	return Launch.room_steam(sim, _ids.text, "")


func _id_attempt(sim: SimDisplay) -> Dictionary:
	return Launch.room_steam(sim, "", "")


func initial_focus() -> Control:
	return _ids

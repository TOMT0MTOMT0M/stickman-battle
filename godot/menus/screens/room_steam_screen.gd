extends "res://menus/menu_steam_screen.gd"
## PROVISIONAL Steam group screen (spec 008, task 7): the list of identifiers, then launch. Same
## function as `--room=steam --ids=<list>` (launch.gd); the file variant stays on the command line.

@onready var _ids: LineEdit = $Form/Ids


func _launch_attempt(sim: SimDisplay) -> Dictionary:
	return Launch.room_steam(sim, _ids.text, "")


func _id_attempt(sim: SimDisplay) -> Dictionary:
	return Launch.room_steam(sim, "", "")


func _entry_field() -> LineEdit:
	return _ids


func _remembered_entry() -> String:
	return _settings.group_ids()


func _remember_entry(text: String) -> void:
	_settings.remember_group_ids(text)

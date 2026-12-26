extends "res://menus/menu_steam_screen.gd"
## PROVISIONAL Steam duel screen (spec 008, task 7): the identifier of the opponent, then launch.
## Same function as `--duel=steam --peer=<id>` (launch.gd), the field is passed as typed.

@onready var _peer: LineEdit = $Form/Peer


func _launch_attempt(sim: SimDisplay) -> Dictionary:
	return Launch.duel_steam(sim, _peer.text)


func _id_attempt(sim: SimDisplay) -> Dictionary:
	return Launch.duel_steam(sim, "")


func _entry_field() -> LineEdit:
	return _peer


func _remembered_entry() -> String:
	return _settings.duel_peer()


func _remember_entry(text: String) -> void:
	_settings.remember_duel_peer(text)

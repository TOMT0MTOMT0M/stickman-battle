extends "res://menus/menu_steam_screen.gd"
## PROVISIONAL Steam duel screen (spec 008, task 7): the identifier of the opponent, then launch.
## Same function as `--duel=steam --peer=<id>` (launch.gd), the field is passed as typed.

@onready var _peer: LineEdit = $Form/Peer


func _launch_attempt(sim: SimDisplay) -> Dictionary:
	return Launch.duel_steam(sim, _peer.text)


func _id_attempt(sim: SimDisplay) -> Dictionary:
	return Launch.duel_steam(sim, "")


func initial_focus() -> Control:
	return _peer

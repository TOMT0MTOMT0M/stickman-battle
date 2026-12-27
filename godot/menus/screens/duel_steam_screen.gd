extends "res://menus/menu_steam_screen.gd"
## PROVISIONAL Steam duel screen (spec 008, task 7): the identifier of the opponent, then launch.
## Same function as `--duel=steam --peer=<id>` (launch.gd), the field is passed as typed.

@onready var _peer: LineEdit = $Form/Peer


func _launch_attempt(sim: SimDisplay) -> Dictionary:
	return Launch.duel_steam(sim, _peer.text, arena)


func _id_attempt(sim: SimDisplay) -> Dictionary:
	return Launch.duel_steam(sim, "")


func _entry_field() -> LineEdit:
	return _peer


## One identifier: a paste is always the whole of it.
func _paste_replaces(_field: LineEdit) -> bool:
	return true


func _entry_caption() -> Label:
	return $Form/PeerCaption


func _empty_caption() -> String:
	return tr(&"DUEL_STEAM_PEER_EMPTY")


func _remembered_entry() -> String:
	return _settings.duel_peer()


func _remember_entry(text: String) -> void:
	_settings.remember_duel_peer(text)


func _arenas() -> Array[String]:
	return Reglages.DUEL_ARENAS


func _remembered_arena() -> String:
	return _settings.duel_arena()


func _remember_arena(value: String) -> void:
	_settings.remember_duel_arena(value)

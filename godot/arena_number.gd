extends RefCounted
## The arenas of an online game: from the name of the settings file to the number the bridge takes
## (`start_duel_steam`, `start_room_steam`; spec 016, ADR 0025). The numbers are those of
## `SabreArenaId` and `LastStandArenaId` in `sb_sim`: never changed, never given to another arena.
## The lists are the bridge's (`arena_names`), where the rank of a name is its number.

static var DUEL := _numbers(1)
static var GROUP := _numbers(2)
## Any other name, one of the other game included: launch.gd refuses it without calling the bridge.
const UNKNOWN := -1


## `game`: 1 for the Sabre, 2 for Last Stand.
static func _numbers(game: int) -> Dictionary:
	var numbers := {}
	for arena in SimDisplay.arena_names(game):
		numbers[arena] = numbers.size()
	return numbers


## `numbers`: DUEL or GROUP.
static func of(numbers: Dictionary, arena: String) -> int:
	return numbers.get(arena, UNKNOWN)

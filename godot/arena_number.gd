extends RefCounted
## The arenas of an online game: from the name of the settings file to the number the bridge takes
## (`start_duel_steam`, `start_room_steam`; spec 016, ADR 0025). The numbers are those of
## `SabreArenaId` and `LastStandArenaId` in `sb_sim`: never changed, never given to another arena.

const DUEL := {"flat": 0, "ledges": 1}
const GROUP := {"flat": 0, "hanging_roof": 1}
## Any other name, one of the other game included. No game has this arena: the bridge refuses it
## with its own text, before Steam.
const UNKNOWN := -1


## `numbers`: DUEL or GROUP.
static func of(numbers: Dictionary, arena: String) -> int:
	return numbers.get(arena, UNKNOWN)

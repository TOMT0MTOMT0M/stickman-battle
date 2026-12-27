extends RefCounted
## Shared launch code (ADR 0018, section 3). One function per mode, called by BOTH the command
## line arguments (main.gd) and the menu screens: the two paths are the same code. Each function
## calls ONE method of the bridge and returns its dictionary untouched; nothing is checked here
## (the bridge reads, checks and decides), so a refusal reads the same wherever it comes from. One
## exception: the bridge takes the number of an arena, so an unknown name is refused here.
## A refusal leaves the SimDisplay untouched (no half-started game, no socket bound).

## Group of the menu buttons that start a game: a test that walks every button of every screen
## skips them (it would start a game, or call Steam).
const GROUP := &"launches"

## What `SimDisplay.start` refuses (it only says yes or no): the one text main.gd always pushed.
const SANDBOX_REFUSED := "SimDisplay.start refused its parameters"

const ArenaNumber := preload("res://arena_number.gd")

## The arena of an online game that chose none, and the refusal of a name its game does not have.
const FLAT_ARENA := "flat"
const UNKNOWN_ARENA := "cette arène n'existe pas dans ce jeu. Choisis une autre arène, puis relance la partie."

## "At random" (spec 016): a choice of the local games, never the name of an arena. Refused online.
const RANDOM_ARENA := "random"
const RANDOM_ONLINE := "« Au hasard » se joue en local seulement. Choisis une arène, la même sur tous les PC, puis relance la partie."


## Local sandbox on `arena` (0 test arena, 1 test track). {ok, message}; message empty if ok.
static func sandbox(sim: SimDisplay, arena: int) -> Dictionary:
	var ok := sim.start(1, 1, arena)
	return {"ok": ok, "message": "" if ok else SANDBOX_REFUSED}


## Local Sabre, or back to the sandbox if the Sabre is shown (what F4 does). {ok, message}.
static func sabre_local(sim: SimDisplay) -> Dictionary:
	return sim.toggle_sabre()


## Local Last Stand of `players` (2 to 8), or back to the sandbox if it is shown (what F8 does).
## {ok, message}.
static func last_stand_local(sim: SimDisplay, players: int) -> Dictionary:
	return sim.toggle_last_stand(players)


## Local game on a new arena, by name, or `random` (`--arena=<nom>`, spec 016). `online_asked`: the
## command line also asks for an online game, which the bridge refuses. {ok, message}.
static func arena_local(sim: SimDisplay, name: String, online_asked: bool) -> Dictionary:
	var last_stand_asked := false
	for arg in OS.get_cmdline_user_args():
		last_stand_asked = last_stand_asked or arg.begins_with("--last-stand-players=")
	return sim.start_arena(name, last_stand_players(), online_asked, last_stand_asked)


## Local Sabre (`game` 1) or Last Stand (`game` 2, of `players`) on the arena `choice`: one of
## `local_arenas(game)`. The rematch gives `sim.arena_choice()` back: a chosen arena returns,
## `random` draws again. {ok, message}.
static func game_local(sim: SimDisplay, game: int, choice: String, players: int) -> Dictionary:
	return sim.start_local(game, choice, players)


## What a local game of `game` offers, in the order of the screen: at random, the flat arena, then
## every other one. The list is the bridge's.
static func local_arenas(game: int) -> PackedStringArray:
	return PackedStringArray([RANDOM_ARENA]) + SimDisplay.arena_names(game)


## Number of players of the local Last Stand: `--last-stand-players=<n>` after `--`, else the
## bridge's default (8). Text that is not an integer gives -1, which the bridge refuses with its
## own message. Shared by F8 (main.gd) and the launch screen.
static func last_stand_players() -> int:
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--last-stand-players="):
			var text := arg.substr("--last-stand-players=".length())
			return int(text) if text.is_valid_int() else -1
	return SimDisplay.default_last_stand_players()


## UDP duel on the loopback. The three texts are the command line ones, as is. {ok, message}.
static func duel_udp(sim: SimDisplay, slot: String, local: String, peer: String) -> Dictionary:
	return sim.start_duel_udp(slot, local, peer)


## Steam duel, or (empty `peer`) the own Steam identifier only. {ok, message, duel, steam_id}.
## An empty `peer` initialises Steam. `arena`: a name of `ArenaNumber.DUEL`; both players must
## choose the same, or the bridge refuses the game before its first step (spec 016). The result also
## has `asked_arena`, the number the bridge received, and `arena`, the number of the arena of the
## game that started (-1 without a game).
static func duel_steam(sim: SimDisplay, peer: String, arena := FLAT_ARENA) -> Dictionary:
	if arena == RANDOM_ARENA:
		return {"ok": false, "message": RANDOM_ONLINE}
	var number := ArenaNumber.of(ArenaNumber.DUEL, arena)
	if number == ArenaNumber.UNKNOWN:
		return {"ok": false, "message": UNKNOWN_ARENA}
	return sim.start_duel_steam(peer, number)


## UDP group of 2 to 8 on the loopback; `peers` lists every address, in slot order. `game`: text
## of `--room-game`, empty for Last Stand (the menus never give it). {ok, message}.
static func room_udp(sim: SimDisplay, slot: String, local: String, peers: String,
		game := "") -> Dictionary:
	return sim.start_room_udp(slot, local, peers, game)


## Steam group from a list of identifiers or a file of identifiers. Same result as `duel_steam`,
## `arena` being a name of `ArenaNumber.GROUP`.
static func room_steam(sim: SimDisplay, ids: String, ids_file: String, game := "",
		arena := FLAT_ARENA) -> Dictionary:
	if arena == RANDOM_ARENA:
		return {"ok": false, "message": RANDOM_ONLINE}
	var number := ArenaNumber.of(ArenaNumber.GROUP, arena)
	if number == ArenaNumber.UNKNOWN:
		return {"ok": false, "message": UNKNOWN_ARENA}
	return sim.start_room_steam(ids, ids_file, game, number)


## True if the result is a game that started: `ok`, and `duel` when the bridge says it (an
## identifier alone is `ok` with `duel` false: no game).
static func started(result: Dictionary) -> bool:
	return result.get("ok", false) and result.get("duel", true)

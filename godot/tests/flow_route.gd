extends RefCounted
## Plays a written route on a course of Flow, through FlowDisplay (spec 007): the routes that the
## tests of the simulation finish, crates/sb_sim/tests/parkour/routes/. Same format and same rules
## as crates/sb_sim/tests/parkour/route.rs: one cue per line, "conditions : keys", one cue per step.
## For the tests and the pictures only: it reads the player and presses keys, it decides nothing
## in the game.

const ROUTES := "res://../crates/sb_sim/tests/parkour/routes/%d-%s.txt"
## As TAP_STEPS of route.rs.
const TAP_STEPS := 12
const UNITS_PER_PIXEL := 256
const HELD := 1 << 30

var _cues: Array = []
var _next := 0
var _since := 0
var _h := 0
var _v := 0
var _jump_left := 0


## `kind`: "safe" or "fast".
func _init(course: int, kind: String) -> void:
	var path := ProjectSettings.globalize_path(ROUTES % [course, kind])
	for line in FileAccess.get_file_as_string(path).split("\n"):
		line = line.strip_edges()
		if not line.is_empty() and not line.begins_with("#"):
			var parts := line.split(":")
			_cues.append([parts[0].split(" ", false), parts[1].split(" ", false)])


func cues_left() -> int:
	return _cues.size() - _next


## The input of the next step of `sim`: to call before each step of the run.
func press(sim: FlowDisplay) -> void:
	var step := sim.step_count()
	_jump_left = maxi(_jump_left - 1, 0)
	var jump := false
	var dash := false
	if _next < _cues.size() and _all_hold(_cues[_next][0], sim.test_player_state(), step - _since):
		_since = step
		for key: String in _cues[_next][1]:
			match key:
				"left":
					_h = -1
				"right":
					_h = 1
				"still":
					_h = 0
				"up":
					_v = -1
				"down":
					_v = 1
				"level":
					_v = 0
				"jump":
					jump = true
					_jump_left = TAP_STEPS
				"hold":
					jump = true
					_jump_left = HELD
				"release":
					_jump_left = 0
				"dash":
					dash = true
				_:
					push_error("unknown key: %s" % key)
		_next += 1
	sim.test_set_input(_h, _v, 2 if jump else (1 if _jump_left > 0 else 0), 2 if dash else 0)


func _all_hold(conditions: PackedStringArray, me: Dictionary, waited: int) -> bool:
	for word in conditions:
		var number := word.substr(2).to_int()
		var holds := false
		match word.left(2):
			"x>":
				holds = me["x"] > number * UNITS_PER_PIXEL
			"x<":
				holds = me["x"] < number * UNITS_PER_PIXEL
			"y>":
				holds = me["y"] > number * UNITS_PER_PIXEL
			"y<":
				holds = me["y"] < number * UNITS_PER_PIXEL
			"t>":
				holds = waited > number
			_:
				holds = me[word]
		if not holds:
			return false
	return true

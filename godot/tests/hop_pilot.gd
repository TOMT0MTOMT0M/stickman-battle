extends RefCounted
## Joueur écrit de Hop pour les tests et les captures (spec 017, tâche 6) : il ne lit que ce qui est
## dessiné (`SimDisplay.hop_scene`), comme un joueur, et impose l'entrée du joueur 1. Il saute 23 pas
## avant un laser bas, sauf si une herse passe avant, et se baisse sous la herse. Prévu pour un pas
## par image. Ce n'est pas une partie jouée à la main.

const JUMP_AHEAD := 23.0
const CROUCH_AHEAD := 14.0

var _sim: SimDisplay
## Angle au plan de chaque laser (clé : son nombre de traits) au dernier pas lu.
var _angles := {}
var _step := -1


func _init(sim: SimDisplay) -> void:
	_sim = sim


## Pas restants avant le passage de chaque laser, lus sur le dessin. INF : il s'éloigne ou s'arrête.
func _arrivals() -> Dictionary:
	var out := {1: INF, 3: INF}
	var scene := _sim.hop_scene()
	if scene.is_empty():
		return out
	var floor_y: float = scene["floor"].position.y
	var depth := 0.0
	for point: Vector2 in _sim.hop_disc():
		depth = maxf(depth, floor_y - point.y)
	var seen := {}
	for half: Dictionary in scene["halves"]:
		var bars: int = half["bars"].size()
		var tip: Vector2 = half["plumb"][1]
		seen[bars] = asin(clampf(absf(tip.y - floor_y) / depth, 0.0, 1.0))
	for bars in seen:
		if _angles.has(bars) and seen[bars] < _angles[bars]:
			out[bars] = seen[bars] / (_angles[bars] - seen[bars])
	_angles = seen
	return out


## À appeler avant chaque image : l'entrée du pas qui vient. `crouch` à false : il reste debout sous
## la herse, donc elle l'élimine. `walk` : -1, 0 ou 1.
func act(walk := 0, crouch := true) -> void:
	if _sim.step_count() == _step:
		return
	_step = _sim.step_count()
	var arrivals := _arrivals()
	var low: float = arrivals[1]
	var high: float = arrivals[3]
	var on_ground := _sim.player_feet_px(0).y >= _sim.solids_px()[0].position.y - 0.5
	var jump := on_ground and low <= JUMP_AHEAD and high > low
	var down := crouch and not jump and high <= CROUCH_AHEAD
	_sim.test_set_input(walk, 1 if down else 0, 2 if jump else 0, 0)

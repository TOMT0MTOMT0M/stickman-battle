extends RefCounted
## Entrées d'un match gagné debout sur la poutre des Corniches (sabre_texts_test.gd et captures) :
## J2 ne fait rien ; J1 gagne deux manches au sol, touche `touches` à la troisième, monte par la
## corniche de gauche, puis attend le chrono sur la poutre. Appeler `play` avant chaque pas.

## Pas de la troisième manche où J1 part toucher J2. Une seule touche tôt : les murs se referment
## avant la fin. Deux touches tardives : ils n'ont pas bougé.
var touches := [0]

var _frame := 0
var _round_start := 0
var _round := ""
var _done := 0
var _on_ledge := false
var _airborne := 0


func play(sim: SimDisplay) -> void:
	_frame += 1
	var hud := sim.sabre_hud()
	if hud["round_text"] != _round:
		_round = hud["round_text"]
		_round_start = _frame
	if hud["score_0"] < 2:
		_attack(sim)
		return
	var lost: int = sim.player_touch_bar(1)["empty"].size()
	if lost < touches.size():
		if _frame - _round_start >= touches[lost]:
			_attack(sim)
		else:
			sim.test_set_input(0, 0, 0, 0)
		return
	_climb(sim)


func _attack(sim: SimDisplay) -> void:
	var gap := sim.player_feet_px(1).x - sim.player_feet_px(0).x
	var near := absf(gap) <= 60.0
	sim.test_set_input(0 if near else int(signf(gap)), 0, 0, 0)
	sim.test_set_action(2 if near and _frame % 30 == 0 else 0)


func _climb(sim: SimDisplay) -> void:
	var feet := sim.player_feet_px(0)
	var solids := sim.solids_px()
	var ledge: Rect2 = solids[4]
	var beam: Rect2 = solids[6]
	var grounded := false
	for solid in [solids[3], ledge, beam]:
		grounded = grounded or (is_equal_approx(feet.y, solid.position.y)
				and feet.x > solid.position.x - 14.0 and feet.x < solid.end.x + 14.0)
	_airborne = 0 if grounded else _airborne + 1
	_on_ledge = _on_ledge or (grounded and is_equal_approx(feet.y, ledge.position.y))
	var h := 0
	var jump := 0
	if grounded and is_equal_approx(feet.y, beam.position.y):
		h = int(signf(beam.get_center().x - feet.x)) if absf(beam.get_center().x - feet.x) > 12.0 else 0
	elif _on_ledge:
		# Élan, saut au bord, double saut une fois passé le sommet (plus tôt, il s'accroche au plafond).
		h = int(signf(beam.get_center().x - feet.x))
		jump = 0 if grounded and feet.x < ledge.end.x - 14.0 else 1
		if (grounded and jump == 1) or _airborne == 40:
			jump = 2
	elif grounded:
		# Au pied de la corniche, juste à droite de son bout.
		var foot := ledge.end.x + 34.0
		h = int(signf(foot - feet.x)) if absf(foot - feet.x) > 12.0 else 0
		jump = 2 if h == 0 else 0
	else:
		jump = 1
		h = -1 if feet.y < ledge.position.y else 0
	sim.test_set_input(h, 0, jump, 0)

extends RefCounted
## Entrées d'un double saut depuis le milieu du Toit suspendu (top_texts_test.gd et captures) : le
## joueur 1 va à côté du toit, y monte en deux sauts, marche jusqu'au milieu, puis saute deux fois
## tout droit. Les autres ne font rien. Appeler `play` avant chaque pas.

## Vrai dès le premier saut depuis le milieu du toit.
var jumping := false
## Vrai quand le joueur redescend de son second saut : le pas d'avant était le plus haut.
var over := false

var _last_y := INF
var _still := 0
var _air_jumped := false
## Le second saut monte (sa première image montre encore la descente du premier).
var _climbing := false
## Appui au pas d'avant : la position affichée a un pas de retard, ne pas appuyer deux fois.
var _pressed := false


func play(sim: SimDisplay) -> void:
	var feet := sim.player_feet_px(0)
	var floors: Array = sim.last_stand_platform()["floors"]
	var platform: Rect2 = floors[0]
	var roof: Rect2 = floors[1]
	var rising := feet.y < _last_y
	_still = _still + 1 if feet.y == _last_y else 0
	_last_y = feet.y
	var on_roof := _still > 0 and is_equal_approx(feet.y, roof.position.y)
	var on_platform := _still > 0 and is_equal_approx(feet.y, platform.position.y)
	if _still > 0:
		_air_jumped = false
	var middle := roof.get_center().x
	var h := 0
	var jump := 1
	if jumping:
		_climbing = _climbing or (_air_jumped and rising)
		over = over or (_climbing and not rising)
	elif on_roof:
		h = _toward(middle - feet.x)
		jump = 0
		if h == 0 and _still > 20:
			jumping = true
			jump = 2
	elif on_platform:
		# À 40 px du bout du toit, du côté où l'on est.
		var side := -1.0 if feet.x < middle else 1.0
		h = _toward(middle + side * (roof.size.x / 2.0 + 40.0) - feet.x)
		jump = 1 if _pressed else (2 if h == 0 and _still > 10 else 0)
	elif feet.y < roof.position.y:
		h = int(signf(middle - feet.x))
	# Second saut au sommet du premier.
	if _still == 0 and not rising and not _air_jumped and not on_platform and (jumping or not on_roof) \
			and jump == 1:
		_air_jumped = true
		jump = 2
	_pressed = jump == 2
	sim.test_set_input(h, 0, jump, 0)


func _toward(gap: float) -> int:
	return 0 if absf(gap) < 12.0 else int(signf(gap))

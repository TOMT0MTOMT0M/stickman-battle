extends SceneTree
## Place des textes du Sabre (sabre_hud.gd, spec 016), en 16:9, 16:10 et 21:9.
##
## 1. Score et ligne « MANCHE 1   0:45 » : entiers dans l'écran, l'un sous l'autre, et de l'air
##    au-dessus du cadre, sur l'arène plate et aux Corniches.
## 2. Grand texte (« JOUEUR n GAGNE LE MATCH ») et ligne « J2 TOI » dessous : ni sur un solide, ni
##    sur un joueur debout sur un sol ; place d'avant sur l'arène plate. Mêmes règles sur les
##    schémas du Puits et du Dojo (spec 016), qui ne sont pas encore dans le jeu.
## 3. Un vrai match gagné debout sur la poutre des Corniches : le texte ne touche pas le vainqueur,
##    et il tient entre les murs refermés.
## Lancer : godot --headless --path godot --script res://tests/sabre_texts_test.gd

const Launch := preload("res://launch.gd")
const SabreHud := preload("res://sabre_hud.gd")
const BeamWin := preload("res://tests/sabre_beam_win.gd")

const STEP := 1.0 / 60.0
const SIZES := [Vector2i(1920, 1080), Vector2i(1920, 1200), Vector2i(2560, 1080)]
## Le texte le plus long du pont (sabre_display.rs).
const WINNER := "JOUEUR 1 GAGNE LE MATCH"
## Air demandé entre la ligne du chrono et le cadre, en px d'écran. Avant la correction : 2.
const AIR := 16.0
## Hauteur d'une capitale de la police par défaut, en part de la taille.
const CAPITAL := 0.72
## Haut du texte de la partie en ligne (online_hud.gd).
const ONLINE_TOP := 580.0
## Un joueur debout avec sa barre de touches, en px de simulation (sabre_display.rs : 96 + 22).
const STANDING := 120.0

var failures := 0
var sections_done := 0
var font: Font


func _init() -> void:
	await process_frame
	font = ThemeDB.fallback_font
	for arena in ["flat", "ledges"]:
		for size: Vector2i in SIZES:
			await _texts_fit(arena, size)
	_coming_arenas()
	_win_on_the_beam()
	_check(sections_done == 8, "every part of the test ran to its end (%d of 8)" % sections_done)
	if failures == 0:
		print("sabre texts ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


func _open(arena: String) -> SimDisplay:
	var sim := SimDisplay.new()
	var result := Launch.sabre_local(sim) if arena == "flat" else Launch.arena_local(sim, arena, false)
	_check(result["ok"] and sim.game_id() == 1, "%s: the arena opens" % arena)
	return sim


## `rect`, en px de simulation, à l'écran : le calcul de la caméra, refait ici.
func _on_screen(sim: SimDisplay, view: Vector2, rect: Rect2) -> Rect2:
	var zoom := sim.game_zoom()
	return Rect2(view / 2.0 + (rect.position - sim.camera_center_px(view / zoom)) * zoom,
			rect.size * zoom)


## Le grand texte et la ligne « TOI » dessous, tels que le HUD les écrit.
func _block(baseline: float, cx: float, size: int) -> Rect2:
	var width := font.get_string_size(WINNER, HORIZONTAL_ALIGNMENT_LEFT, -1, size).x
	var text := Rect2(cx - width / 2.0, baseline - CAPITAL * size, width, CAPITAL * size)
	var you: Rect2 = SabreHud.you_line(font, {"you": 1}, cx, baseline)["rect"]
	_check(you.position.y > baseline + 0.2 * size, "the line of the local player is under the text")
	return text.merge(you.grow(2.0))


# --- 1 et 2, sur les arènes du jeu ---

func _texts_fit(arena: String, size: Vector2i) -> void:
	root.size = size
	await process_frame
	var view := root.get_visible_rect().size
	_check(view == Vector2(size), "%s: the view is %s" % [size, view])
	var what := "%s, %s" % [arena, size]
	var sim := _open(arena)
	var frame := _on_screen(sim, view, sim.frame_px())
	_check(SabreHud.ROUND_BASELINE + AIR <= frame.position.y,
			"%s: room between the round line (%s) and the frame (%s)"
			% [what, SabreHud.ROUND_BASELINE, frame.position.y])
	_check(SabreHud.ROUND_BASELINE - CAPITAL * SabreHud.ROUND_SIZE >= SabreHud.SCORE_BASELINE + 8.0,
			"%s: room between the score and the round line" % what)
	_check(SabreHud.SCORE_BASELINE - CAPITAL * SabreHud.SCORE_SIZE >= 12.0,
			"%s: the score is whole in the screen" % what)
	var shown: Array[Rect2] = SabreHud.shown_solids(sim, view)
	var solids := sim.solids_px()
	_check(shown.size() == solids.size() and shown.size() == (4 if arena == "flat" else 7),
			"%s: %d solids" % [what, shown.size()])
	for i in shown.size():
		_check(shown[i].is_equal_approx(_on_screen(sim, view, solids[i])), "%s: solid %d" % [what, i])
		# Les deux premiers solides sont les murs, sur toute la hauteur : SabreHud compte dessus.
		_check((shown[i].size.y > frame.size.y / 2.0) == (i < 2), "%s: walls first (%d)" % [what, i])
	var baseline: float = SabreHud.banner_baseline(shown, view.x / 2.0, sim.game_zoom())
	if arena == "flat":
		_check(baseline == 480.0, "%s: the text has not moved: %s" % [what, baseline])
		var gap := shown[1].position.x - shown[0].end.x
		_check(SabreHud.banner_size(font, WINNER, gap, baseline) == 84, "%s: the text is 84 px high: %s"
				% [what, SabreHud.banner_size(font, WINNER, gap, baseline)])
	_clear(shown, baseline, view.x / 2.0, sim.game_zoom(), what)
	sections_done += 1


## Le texte et la ligne « TOI » ne touchent ni un solide ni un joueur debout, où qu'il soit sur un
## sol, et restent au-dessus du texte de la partie en ligne.
func _clear(solids: Array[Rect2], baseline: float, cx: float, zoom: float, what: String) -> void:
	var gap := solids[1].position.x - solids[0].end.x
	var block := _block(baseline, cx, SabreHud.banner_size(font, WINNER, gap, baseline))
	_check(block.end.y < ONLINE_TOP, "%s: above the online text (%s)" % [what, block])
	for i in solids.size():
		_check(not block.intersects(solids[i]), "%s: the text on solid %d (%s, %s)"
				% [what, i, block, solids[i]])
		if i >= 2:
			var player := Rect2(solids[i].position - Vector2(0.0, STANDING * zoom),
					Vector2(solids[i].size.x, STANDING * zoom))
			_check(not block.intersects(player), "%s: the text on a player standing on solid %d (%s, %s)"
					% [what, i, block, player])


# --- 2, sur les schémas des arènes à venir ---

func _coming_arenas() -> void:
	# [largeur du cadre, solides intérieurs], en px de simulation, spec 016.
	var plans := {
		"le Puits": [832.0, [Rect2(316, 432, 200, 16), Rect2(316, 248, 200, 16)]],
		"le Dojo": [1312.0, [Rect2(556, 432, 200, 16), Rect2(16, 272, 240, 16),
				Rect2(1056, 272, 240, 16)]],
	}
	var zoom := SimDisplay.display_zoom()
	for name: String in plans:
		var width: float = plans[name][0]
		var rects := [Rect2(0, 0, 16, 632), Rect2(width - 16, 0, 16, 632), Rect2(0, 0, width, 16),
				Rect2(0, 616, width, 16)]
		rects.append_array(plans[name][1])
		var shown: Array[Rect2] = []
		for rect: Rect2 in rects:
			shown.append(Rect2(Vector2(960, 540) + (rect.position - Vector2(width, 632) / 2.0) * zoom,
					rect.size * zoom))
		_clear(shown, SabreHud.banner_baseline(shown, 960.0, zoom), 960.0, zoom, name)
	sections_done += 1


# --- 3. un vrai match ---

func _win_on_the_beam() -> void:
	var sim := _open("ledges")
	var win := BeamWin.new()
	for i in 20000:
		if sim.match_over():
			break
		win.play(sim)
		sim.update(STEP, null)
	var view := Vector2(1920, 1080)
	var beam: Rect2 = sim.solids_px()[6]
	var feet := sim.player_feet_px(0)
	_check(sim.match_over() and sim.sabre_hud()["banner"] == WINNER, "J1 wins: %s" % sim.sabre_hud())
	_check(is_equal_approx(feet.y, beam.position.y) and feet.x > beam.position.x and feet.x < beam.end.x,
			"J1 stands on the beam: %s, %s" % [feet, beam])
	var shown: Array[Rect2] = SabreHud.shown_solids(sim, view)
	var baseline: float = SabreHud.banner_baseline(shown, 960.0, sim.game_zoom())
	var gap := shown[1].position.x - shown[0].end.x
	_check(gap < 1000.0, "the walls have moved: %s" % gap)
	var block := _block(baseline, 960.0, SabreHud.banner_size(font, WINNER, gap, baseline))
	var player := _on_screen(sim, view, sim.player_box_px(0))
	_check(not block.intersects(player), "the text on the winner (%s, %s)" % [block, player])
	_clear(shown, baseline, 960.0, sim.game_zoom(), "walls closed")
	sections_done += 1

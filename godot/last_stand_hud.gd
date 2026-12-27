extends Node2D
## Temps restant, joueurs en jeu et classement du Last Stand, sur le calque d'interface. Tout vient
## de SimDisplay.last_stand_hud() (crates/sb_godot/src/last_stand_display.rs), qui ne lit que
## RoundView et ContenderView : ici on ne fait que placer du texte. Rien n'est dessiné hors du
## Last Stand, et rien d'autre sur l'aire de jeu (guide de style). Couleurs : texte d'interface
## clair et gris, couleur du joueur pour le gagnant et le classement ; la mort subite est en blanc
## (guide de style) ; ni rouge-orangé (danger) ni jaune (objectif). En ligne, à la fin de la
## manche, la ligne du joueur local porte le repère « c'est toi » (you_mark.gd).

const YouMark := preload("res://you_mark.gd")
const SabreHud := preload("res://sabre_hud.gd")
const TEXT := Color("#F2F2F2")
const DIM := Color("#8A90A0")
## Le temps puis « 8 joueurs en jeu » : les lignes et les tailles du haut de l'écran du Sabre.
const CLOCK_BASELINE := SabreHud.SCORE_BASELINE
const CLOCK_SIZE := SabreHud.SCORE_SIZE
const IN_PLAY_BASELINE := SabreHud.ROUND_BASELINE
const IN_PLAY_SIZE := SabreHud.ROUND_SIZE
## Ces deux textes s'effacent quand un joueur passe derrière eux (double saut depuis le toit, coup
## vers le haut) : opacité au plus bas, et distance en px d'écran où ils commencent à pâlir.
const PASSING_ALPHA := 0.25
const PASSING_AIR := 48.0
## Classement de fin de manche : une ligne par joueur, du premier au dernier (H). Hauteurs en px
## d'écran (1080p) : le titre a sa ligne de base à 230 (capitales de 84 pt, sommet vers 170) ; les
## lignes font 60 px, tous les 64, de 250 à 502 au plus, au-dessus des têtes des stickmen (vers
## 532) et de la plateforme (642). Il n'y a la place que pour 4 lignes de cette taille : à partir
## de 5 joueurs, deux colonnes, la première à gauche. En 16:10 le terrain descend de 60 px et le
## texte non ; en 21:9 seule la largeur change.
## Sur une arène qui n'est pas plate (spec 016), un sol est là-haut : le classement passe sous la
## plateforme, à RANK_UNDER px de son bas à l'écran (haut à 700 en 16:9, fin à 952), et y reste
## même quand ce sol a disparu. En 16:10 il commence à 760 et finit à 1 012.
const BANNER_Y := 230.0
const RANK_TOP := 250.0
const RANK_UNDER := 40.0
const RANK_LINE := 64.0
const RANK_HEIGHT := 60.0
const RANK_BASELINE := 48.0
const RANK_SIZE := 52
const RANK_ROWS := 4
const RANK_COLUMN := 420.0

var sim: SimDisplay
## Opacité des textes du haut au dernier dessin (lue par top_texts_test.gd).
var top_alpha := 1.0


func _draw() -> void:
	if sim == null:
		return
	var hud := sim.last_stand_hud()
	if hud.is_empty():
		return
	var font := ThemeDB.fallback_font
	var cx := get_viewport_rect().size.x / 2.0
	# En haut au centre : le temps, ou « MORT SUBITE » en blanc à sa place.
	var sudden: bool = hud["sudden_death"]
	top_alpha = passing_alpha(sim, get_viewport_rect().size, top_place(font, hud, cx))
	_text(font, Vector2(cx - 300.0, CLOCK_BASELINE), hud["clock"], CLOCK_SIZE,
			Color(TEXT if sudden else DIM, top_alpha), 600.0)
	_text(font, Vector2(cx - 200.0, IN_PLAY_BASELINE), hud["in_play"], IN_PLAY_SIZE,
			Color(DIM, top_alpha), 400.0)
	var banner: String = hud["banner"]
	if banner.is_empty():
		return
	var slot: int = hud["banner_slot"]
	var color := TEXT if slot < 0 else sim.slot_color(slot)
	_text(font, Vector2(cx - 600.0, BANNER_Y), banner, 84, color, 1200.0)
	for line in ranking_lines(font, hud, cx, ranking_top(sim, get_viewport_rect().size)):
		var rect: Rect2 = line["rect"]
		var baseline := rect.position.y + RANK_BASELINE
		_text(font, Vector2(rect.position.x, baseline), line["text"], RANK_SIZE,
				sim.slot_color(line["slot"]), rect.size.x)
		if line.has("you"):
			YouMark.draw(self, font, line["you"], RANK_SIZE, baseline)


## Ce que couvrent les deux textes du haut, autour de l'abscisse `cx`.
static func top_place(font: Font, hud: Dictionary, cx: float) -> Rect2:
	var width := maxf(
			font.get_string_size(hud["clock"], HORIZONTAL_ALIGNMENT_LEFT, -1, CLOCK_SIZE).x,
			font.get_string_size(hud["in_play"], HORIZONTAL_ALIGNMENT_LEFT, -1, IN_PLAY_SIZE).x)
	# 0,72 : hauteur d'une capitale ; 0,25 : descente du « j ».
	var top := CLOCK_BASELINE - 0.72 * CLOCK_SIZE
	return Rect2(cx - width / 2.0, top, width, IN_PLAY_BASELINE + 0.25 * IN_PLAY_SIZE - top)


## Opacité des textes qui couvrent `place` (px d'écran), dans une fenêtre de taille `view` : pleine,
## puis de moins en moins à l'approche d'un joueur dessiné, jusqu'à PASSING_ALPHA quand il les touche.
static func passing_alpha(display: SimDisplay, view: Vector2, place: Rect2) -> float:
	var zoom := display.game_zoom()
	var corner := display.camera_center_px(view / zoom) - view / zoom / 2.0
	var nearest := PASSING_AIR
	for slot in display.player_count():
		if not display.player_drawn(slot):
			continue
		var box := display.player_box_px(slot)
		var shown := Rect2((box.position - corner) * zoom, box.size * zoom)
		var gap := (place.position - shown.end).max(shown.position - place.end).max(Vector2.ZERO)
		nearest = minf(nearest, gap.length())
	return remap(nearest, 0.0, PASSING_AIR, PASSING_ALPHA, 1.0)


## Le haut du classement, dans une fenêtre de taille `view`.
static func ranking_top(display: SimDisplay, view: Vector2) -> float:
	if display.arena_number() == 0:
		return RANK_TOP
	var zoom := display.game_zoom()
	var camera := display.camera_center_px(view / zoom)
	var platform: Rect2 = display.last_stand_platform()["platform"]
	return view.y / 2.0 + (platform.end.y - camera.y) * zoom + RANK_UNDER


## Ce que couvre le classement affiché sous la plateforme (les textes et la place du repère « c'est
## toi »), dans une fenêtre de taille `view` ; vide s'il n'est pas affiché, ou s'il est en haut
## (arène plate).
static func low_ranking(display: SimDisplay, view: Vector2) -> Rect2:
	var hud := display.last_stand_hud()
	if display.arena_number() == 0 or hud.is_empty() or str(hud["banner"]).is_empty():
		return Rect2()
	var font := ThemeDB.fallback_font
	var place := Rect2()
	for line in ranking_lines(font, hud, view.x / 2.0, ranking_top(display, view)):
		var rect: Rect2 = line["rect"]
		var drawn := YouMark.outline(font, line["text"], RANK_SIZE, rect.get_center().x,
				rect.position.y, rect.size.y).grow(YouMark.WIDTH)
		place = place.merge(drawn) if place.has_area() else drawn
	return place


## Les lignes du classement autour de l'abscisse `cx`, à partir de la hauteur `top` : `slot`, `text`, `rect` (la place de la
## ligne, texte au centre) et, pour le joueur local seulement, `you` (son contour).
static func ranking_lines(font: Font, hud: Dictionary, cx: float,
		top := RANK_TOP) -> Array[Dictionary]:
	var ranking: Array = hud["ranking"]
	var columns := 1 if ranking.size() <= RANK_ROWS else 2
	var rows := ceili(float(ranking.size()) / columns)
	var lines: Array[Dictionary] = []
	for i in ranking.size():
		var slot: int = ranking[i]["slot"]
		var rect := Rect2(cx - RANK_COLUMN * columns / 2.0 + RANK_COLUMN * (i / rows),
				top + RANK_LINE * (i % rows), RANK_COLUMN, RANK_HEIGHT)
		var line := {"slot": slot, "text": "%d.  J%d" % [ranking[i]["place"], slot + 1], "rect": rect}
		if slot == hud["you"]:
			line["you"] = YouMark.outline(font, line["text"], RANK_SIZE, rect.get_center().x,
					rect.position.y, rect.size.y)
		lines.append(line)
	return lines


func _text(font: Font, at: Vector2, text: String, size: int, color: Color, width: float) -> void:
	draw_string(font, at, text, HORIZONTAL_ALIGNMENT_CENTER, width, size, color)

extends Node2D
## Temps restant, joueurs en jeu et classement du Last Stand, sur le calque d'interface. Tout vient
## de SimDisplay.last_stand_hud() (crates/sb_godot/src/last_stand_display.rs), qui ne lit que
## RoundView et ContenderView : ici on ne fait que placer du texte. Rien n'est dessiné hors du
## Last Stand, et rien d'autre sur l'aire de jeu (guide de style). Couleurs : texte d'interface
## clair et gris, couleur du joueur pour le gagnant et le classement ; la mort subite est en blanc
## (guide de style) ; ni rouge-orangé (danger) ni jaune (objectif). En ligne, à la fin de la
## manche, la ligne du joueur local porte le repère « c'est toi » (you_mark.gd).

const Bands := preload("res://bands.gd")
const YouMark := preload("res://you_mark.gd")
const SabreHud := preload("res://sabre_hud.gd")
const TEXT := Color("#F2F2F2")
const DIM := Color("#8A90A0")
## Le temps puis « 8 joueurs en jeu » : les lignes et les tailles du haut de l'écran du Sabre.
const CLOCK_BASELINE := SabreHud.SCORE_BASELINE
const CLOCK_SIZE := SabreHud.SCORE_SIZE
const IN_PLAY_BASELINE := SabreHud.ROUND_BASELINE
const IN_PLAY_SIZE := SabreHud.ROUND_SIZE
## Classement de fin de manche : une ligne par joueur, du premier au dernier (H). Hauteurs en px
## d'écran (1080p) : le titre a sa ligne de base à 230 (capitales de 84 pt, sommet vers 170) ; les
## lignes font 60 px, tous les 64, de 250 à 502 au plus, au-dessus des têtes des stickmen (vers
## 532) et de la plateforme (642). Il n'y a la place que pour 4 lignes de cette taille : à partir
## de 5 joueurs, deux colonnes, la première à gauche. En 16:10 le terrain descend de 60 px et le
## texte non ; en 21:9 seule la largeur change.
## Sur une arène qui n'est pas plate (spec 016), un sol est là-haut : le classement passe sous la
## plateforme, à RANK_UNDER px de son bas à l'écran (haut à 698 en 16:9, fin à 950), et y reste
## même quand ce sol a disparu. En 16:10 il commence à 758 et finit à 1 010.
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

## Le temps et le compte de joueurs sont dessinés par main.gd, dans le monde, DERRIÈRE les joueurs
## (`draw_top`). En 16:10, la bande du haut les couvrirait à moitié : ce morceau-là est redessiné
## ici, au même endroit, coupé au bord de la bande, où aucun joueur ne se montre.
var _in_band := Control.new()


func _init() -> void:
	_in_band.clip_contents = true
	_in_band.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_in_band.draw.connect(func() -> void: draw_top(_in_band, sim, get_viewport_rect().size.x / 2.0))
	add_child(_in_band)


## À appeler à chaque image, à la place de `queue_redraw`.
func refresh() -> void:
	var view := get_viewport_rect().size
	_in_band.size = Vector2(view.x, maxf((view.y - Bands.zone_size().y) / 2.0, 0.0))
	_in_band.visible = _in_band.size.y > 0.0
	_in_band.queue_redraw()
	queue_redraw()


## En haut au centre, autour de l'abscisse `cx` : le temps, ou « MORT SUBITE » en blanc à sa place,
## puis les joueurs en jeu. `canvas` est en px d'écran.
static func draw_top(canvas: Object, display: SimDisplay, cx: float) -> void:
	var hud := display.last_stand_hud()
	if hud.is_empty():
		return
	var font := ThemeDB.fallback_font
	_text(canvas, font, Vector2(cx - 300.0, CLOCK_BASELINE), hud["clock"], CLOCK_SIZE,
			TEXT if hud["sudden_death"] else DIM, 600.0)
	_text(canvas, font, Vector2(cx - 200.0, IN_PLAY_BASELINE), hud["in_play"], IN_PLAY_SIZE, DIM, 400.0)


func _draw() -> void:
	if sim == null:
		return
	var hud := sim.last_stand_hud()
	if hud.is_empty():
		return
	var font := ThemeDB.fallback_font
	var cx := get_viewport_rect().size.x / 2.0
	var banner: String = hud["banner"]
	if banner.is_empty():
		return
	var slot: int = hud["banner_slot"]
	var color := TEXT if slot < 0 else sim.slot_color(slot)
	_text(self, font, Vector2(cx - 600.0, BANNER_Y), banner, 84, color, 1200.0)
	for line in ranking_lines(font, hud, cx, ranking_top(sim, get_viewport_rect().size)):
		var rect: Rect2 = line["rect"]
		var baseline := rect.position.y + RANK_BASELINE
		_text(self, font, Vector2(rect.position.x, baseline), line["text"], RANK_SIZE,
				sim.slot_color(line["slot"]), rect.size.x)
		if line.has("you"):
			YouMark.draw(self, font, line["you"], RANK_SIZE, baseline)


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


static func _text(canvas: Object, font: Font, at: Vector2, text: String, size: int, color: Color,
		width: float) -> void:
	canvas.draw_string(font, at, text, HORIZONTAL_ALIGNMENT_CENTER, width, size, color)

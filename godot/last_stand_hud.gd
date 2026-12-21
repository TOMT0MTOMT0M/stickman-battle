extends Node2D
## Temps restant, joueurs en jeu et classement du Last Stand, sur le calque d'interface. Tout vient
## de SimDisplay.last_stand_hud() (crates/sb_godot/src/last_stand_display.rs), qui ne lit que
## RoundView et ContenderView : ici on ne fait que placer du texte. Rien n'est dessiné hors du
## Last Stand, et rien d'autre sur l'aire de jeu (guide de style). Couleurs : texte d'interface
## clair et gris, couleur du joueur pour le gagnant et le classement ; la mort subite est en blanc
## (guide de style) ; ni rouge-orangé (danger) ni jaune (objectif).

const TEXT := Color("#F2F2F2")
const DIM := Color("#8A90A0")
## Classement de fin de manche : une ligne par joueur, du premier au dernier (H). Hauteurs en px
## d'écran (1080p) : le titre a sa ligne de base à 230 (capitales de 84 pt, sommet vers 170, sous
## le « 1 joueur en jeu » qui finit vers 115) ; la première ligne a la sienne à 285 (sommet vers
## 265, 35 px sous le titre) ; 8 lignes de 26 pt tous les 32 px finissent à 285 + 7 x 32 = 509
## (jambage à 515), au-dessus des têtes des stickmen (vers 532) et de la plateforme (642).
const BANNER_Y := 230.0
const RANK_TOP := 285.0
const RANK_LINE := 32.0
const RANK_SIZE := 26

var sim: SimDisplay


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
	_text(font, Vector2(cx - 300.0, 72.0), hud["clock"], 56, TEXT if sudden else DIM, 600.0)
	_text(font, Vector2(cx - 200.0, 108.0), hud["in_play"], 30, DIM, 400.0)
	var banner: String = hud["banner"]
	if banner.is_empty():
		return
	var slot: int = hud["banner_slot"]
	var color := TEXT if slot < 0 else sim.slot_color(slot)
	_text(font, Vector2(cx - 600.0, BANNER_Y), banner, 84, color, 1200.0)
	var row := 0
	for line: Dictionary in hud["ranking"]:
		var text := "%d.  J%d" % [line["place"], int(line["slot"]) + 1]
		_text(font, Vector2(cx - 150.0, RANK_TOP + RANK_LINE * row), text,
				RANK_SIZE,
				sim.slot_color(line["slot"]), 300.0)
		row += 1


func _text(font: Font, at: Vector2, text: String, size: int, color: Color, width: float) -> void:
	draw_string(font, at, text, HORIZONTAL_ALIGNMENT_CENTER, width, size, color)

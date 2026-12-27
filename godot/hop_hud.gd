extends Node2D
## Temps, joueurs en jeu, mort subite et classement de Hop, sur le calque d'interface. Tout vient du
## pont (crates/sb_godot/src/hop_display.rs, `hud_dict`), qui ne lit que les vues du jeu : ici on ne
## fait que placer du texte. Rien n'annonce le prochain passage (spec 017). Couleurs : texte
## d'interface clair et gris, couleur du joueur pour le gagnant et le classement ; ni rouge-orangé
## (danger) ni jaune (objectif). Les mots sont dans le catalogue des textes (menus/menu_text.gd).

const MenuText := preload("res://menus/menu_text.gd")
const YouMark := preload("res://you_mark.gd")
const TEXT := Color("#F2F2F2")
const DIM := Color("#8A90A0")
## Fond des classements : à la fin, les lasers arrêtés passent derrière lui.
const PANEL := Color("#1E2230", 0.85)
const BANNER_Y := 230.0
## Classement de fin, au centre : 8 lignes au plus, de 262 à 646, au-dessus des têtes (vers 682).
const END := {"top": 262.0, "width": 460.0, "line": 48.0, "size": 34}
## Classement en direct d'un éliminé, en haut à gauche : 8 lignes s'arrêtent à 340, au-dessus du
## passage de la herse (vers 360 de ce côté).
const LIVE := {"top": 36.0, "width": 360.0, "line": 38.0, "size": 27}
const LIVE_LEFT := 40.0
## Dans une ligne, en part de la taille du texte : la ligne de base sous le milieu, puis les
## colonnes du joueur et du temps.
const BASELINE := 0.36
const PLAYER_COLUMN := 1.65
const TIME_COLUMN := 3.7

## Le dictionnaire du pont, posé avant chaque queue_redraw ; vide hors de Hop : rien n'est dessiné.
var hud: Dictionary = {}


func _ready() -> void:
	MenuText.install()


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED:
		queue_redraw()


func _draw() -> void:
	if hud.is_empty():
		return
	var font := ThemeDB.fallback_font
	var cx := get_viewport_rect().size.x / 2.0
	_text(font, cx, 72.0, hud["clock"], 56, TEXT)
	var survivors: int = hud["survivors"]
	if survivors == 1:
		_text(font, cx, 108.0, tr(&"HOP_SURVIVORS_ONE"), 30, DIM)
	elif survivors >= 0:
		_text(font, cx, 108.0, _with(tr(&"HOP_SURVIVORS"), survivors), 30, DIM)
	if hud["sudden_death"]:
		_text(font, cx, 160.0, tr(&"HOP_SUDDEN_DEATH"), 48, TEXT)
	var lines := rows(hud, cx)
	if not lines.is_empty():
		draw_rect(lines[0]["rect"].merge(lines[-1]["rect"]), PANEL)
	for row in lines:
		_row(font, row)
	var winner: int = hud["winner"]
	if winner >= 0:
		_text(font, cx, BANNER_Y, _with(tr(&"HOP_WINNER"), winner + 1), 84, SimDisplay.slot_color(winner))
	elif hud["draw"]:
		_text(font, cx, BANNER_Y, tr(&"HOP_DRAW"), 84, TEXT)
	elif not str(hud["time"]).is_empty():
		_text(font, cx, BANNER_Y, hud["time"], 112, TEXT)


## Les lignes du classement : `slot`, `place`, `time`, `rect` (la place de la ligne), `size` (celle
## du texte) et `you`.
static func rows(from: Dictionary, cx: float) -> Array[Dictionary]:
	var shape: Dictionary = END if from["over"] else LIVE
	var width: float = shape["width"]
	var left := cx - width / 2.0 if from["over"] else LIVE_LEFT
	var out: Array[Dictionary] = []
	for line: Dictionary in from["ranking"]:
		var top: float = shape["top"] + shape["line"] * out.size()
		out.append({"slot": line["slot"], "place": line["place"], "time": line["time"],
				"rect": Rect2(left, top, width, shape["line"]), "size": shape["size"],
				"you": line["slot"] == from["you"]})
	return out


func _row(font: Font, row: Dictionary) -> void:
	var rect: Rect2 = row["rect"]
	var size: int = row["size"]
	var color := SimDisplay.slot_color(row["slot"])
	var at := Vector2(rect.position.x + YouMark.PADDING, rect.get_center().y + BASELINE * size)
	# Un survivant n'a pas encore de place ni de temps.
	if row["place"] > 0:
		_left(font, at, "%d." % row["place"], size, color)
	_left(font, at + Vector2(PLAYER_COLUMN * size, 0.0), _with(tr(&"HOP_PLAYER"), row["slot"] + 1),
			size, color)
	_left(font, at + Vector2(TIME_COLUMN * size, 0.0), row["time"], size, color)
	if row["you"]:
		YouMark.draw(self, font, rect, size, at.y)


## Le nombre à sa place dans un texte du catalogue. Pas `%` : un texte absent serait une erreur.
static func _with(text: String, number: int) -> String:
	return text.replace("%d", str(number))


func _left(font: Font, at: Vector2, text: String, size: int, color: Color) -> void:
	draw_string(font, at, text, HORIZONTAL_ALIGNMENT_LEFT, -1, size, color)


## Un texte centré sur l'abscisse `cx`.
func _text(font: Font, cx: float, y: float, text: String, size: int, color: Color) -> void:
	draw_string(font, Vector2(cx - 600.0, y), text, HORIZONTAL_ALIGNMENT_CENTER, 1200.0, size, color)

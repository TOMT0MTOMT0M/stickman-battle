extends Node2D
## Scores, chrono et textes du Sabre, sur le calque d'interface. Tout vient de
## SimDisplay.sabre_hud() (crates/sb_godot/src/sabre_display.rs), qui ne lit que MatchView et
## FighterView : ici on ne fait que placer du texte. Rien n'est dessiné hors du Sabre. Couleurs :
## texte d'interface clair et gris, couleur du joueur pour son score et le texte de fin ; ni
## rouge-orangé (danger) ni jaune (objectif).

const TEXT := Color("#F2F2F2")
const DIM := Color("#8A90A0")

var sim: SimDisplay


func _draw() -> void:
	if sim == null:
		return
	var hud := sim.sabre_hud()
	if hud.is_empty():
		return
	var font := ThemeDB.fallback_font
	var cx := get_viewport_rect().size.x / 2.0
	# Manches gagnées : « 0 - 0 », chaque nombre dans la couleur de son joueur.
	_text(font, Vector2(cx - 90.0, 72.0), str(hud["score_0"]), 56, sim.slot_color(0), 80.0)
	_text(font, Vector2(cx - 40.0, 72.0), "-", 56, DIM, 80.0)
	_text(font, Vector2(cx + 10.0, 72.0), str(hud["score_1"]), 56, sim.slot_color(1), 80.0)
	_text(font, Vector2(cx - 200.0, 108.0), "%s   %s" % [hud["round_text"], hud["clock"]], 30, DIM, 400.0)
	var banner: String = hud["banner"]
	if not banner.is_empty():
		var slot: int = hud["banner_slot"]
		var color := TEXT if slot < 0 else sim.slot_color(slot)
		_text(font, Vector2(cx - 600.0, 480.0), banner, 84, color, 1200.0)


func _text(font: Font, at: Vector2, text: String, size: int, color: Color, width: float) -> void:
	draw_string(font, at, text, HORIZONTAL_ALIGNMENT_CENTER, width, size, color)

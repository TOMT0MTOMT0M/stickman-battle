extends Node2D
## Chrono, compte à rebours et temps final de Flow, sur le calque d'interface. Tous les textes
## viennent de FlowDisplay.hud() (crates/sb_godot/src/parkour_display.rs) : ici on les place.
## Texte d'interface clair et gris ; ni rouge-orangé (danger) ni jaune (objectif).

const TEXT := Color("#F2F2F2")
const DIM := Color("#8A90A0")

var sim: FlowDisplay
## Nom des touches de Recommencer, posé par flow.gd.
var restart_keys := ""


func _draw() -> void:
	if sim == null:
		return
	var hud := sim.hud(restart_keys)
	if hud.is_empty():
		return
	var cx := get_viewport_rect().size.x / 2.0
	_text(Vector2(cx - 300.0, 72.0), hud["clock"], 56, TEXT, 600.0)
	_text(Vector2(cx - 300.0, 300.0), hud["countdown"], 160, TEXT, 600.0)
	_text(Vector2(cx - 600.0, 230.0), hud["banner"], 84, TEXT, 1200.0)
	_text(Vector2(cx - 600.0, 330.0), hud["final_time"], 84, TEXT, 1200.0)
	_text(Vector2(cx - 600.0, 390.0), hud["reminder"], 30, DIM, 1200.0)


func _text(at: Vector2, text: String, size: int, color: Color, width: float) -> void:
	if text.is_empty():
		return
	draw_string(ThemeDB.fallback_font, at, text, HORIZONTAL_ALIGNMENT_CENTER, width, size, color)

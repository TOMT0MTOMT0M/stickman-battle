extends Node2D
## Chrono, compte à rebours, temps final et record de Flow, sur le calque d'interface. Les valeurs
## viennent de FlowDisplay.hud() (crates/sb_godot/src/parkour_display.rs), les mots des catalogues :
## ici on les place. Texte d'interface clair et gris ; ni rouge-orangé (danger) ni jaune
## (objectif).

const TEXT := Color("#F2F2F2")
const DIM := Color("#8A90A0")
## (P) Contour de la couleur du fond : invisible sur lui, il garde le texte lisible devant un bloc
## clair du parcours, et la grille ne le touche pas.
const OUTLINE := Color("#1E2230")
const OUTLINE_SIZE := 12
## Le rappel de Recommencer : la seule action proposée à l'arrivée.
const REMINDER_SIZE := 44

var sim: FlowDisplay
## Nom de la touche de Recommencer du dernier appareil, posé par flow.gd.
var restart_key := ""


## Les textes affichés (vides : pas dessinés), ou {} sans partie.
func texts() -> Dictionary:
	if sim == null:
		return {}
	var hud := sim.hud()
	if hud.is_empty():
		return {}
	var finished: bool = hud["finished"]
	var record := ""
	if hud["new_record"]:
		record = tr(&"FLOW_NEW_RECORD")
	elif not hud["record_time"].is_empty():
		record = tr(&"FLOW_RECORD") % hud["record_time"]
	# Le message sur le record se lit avant de partir et à l'arrivée, pas pendant la course.
	var waiting: bool = finished or not hud["countdown"].is_empty()
	return {
		"clock": hud["clock"],
		"countdown": hud["countdown"],
		"banner": tr(&"FLOW_FINISH") if finished else "",
		"final_time": hud["final_time"],
		"record": record,
		"reminder": tr(&"FLOW_RESTART_HINT") % restart_key if finished else "",
		"notice": _notice(hud["notice"]) if waiting else "",
	}


func _notice(key: String) -> String:
	match key:
		"FLOW_RECORD_DAMAGED":
			return tr(&"FLOW_RECORD_DAMAGED")
		"FLOW_RECORD_OUTDATED":
			return tr(&"FLOW_RECORD_OUTDATED")
		"FLOW_RECORD_NEWER":
			return tr(&"FLOW_RECORD_NEWER")
		"FLOW_RECORD_UNREADABLE":
			return tr(&"FLOW_RECORD_UNREADABLE")
		"FLOW_RECORD_UNVERIFIED":
			return tr(&"FLOW_RECORD_UNVERIFIED")
		"FLOW_RECORD_NOT_SAVED":
			return tr(&"FLOW_RECORD_NOT_SAVED")
		"FLOW_RECORD_REFUSED":
			return tr(&"FLOW_RECORD_REFUSED")
	return ""


func _draw() -> void:
	var shown := texts()
	if shown.is_empty():
		return
	var cx := get_viewport_rect().size.x / 2.0
	_text(Vector2(cx - 300.0, 72.0), shown["clock"], 56, TEXT, 600.0)
	_text(Vector2(cx - 300.0, 300.0), shown["countdown"], 160, TEXT, 600.0)
	_text(Vector2(cx - 600.0, 230.0), shown["banner"], 84, TEXT, 1200.0)
	_text(Vector2(cx - 600.0, 330.0), shown["final_time"], 84, TEXT, 1200.0)
	_text(Vector2(cx - 600.0, 390.0), shown["record"], 40, TEXT, 1200.0)
	_text(Vector2(cx - 600.0, 460.0), shown["reminder"], REMINDER_SIZE, TEXT, 1200.0)
	_text(Vector2(cx - 800.0, 520.0), shown["notice"], 28, DIM, 1600.0)


func _text(at: Vector2, text: String, size: int, color: Color, width: float) -> void:
	if text.is_empty():
		return
	draw_string_outline(ThemeDB.fallback_font, at, text, HORIZONTAL_ALIGNMENT_CENTER, width, size,
			OUTLINE_SIZE, OUTLINE)
	draw_string(ThemeDB.fallback_font, at, text, HORIZONTAL_ALIGNMENT_CENTER, width, size, color)

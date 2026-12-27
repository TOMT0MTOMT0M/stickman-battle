extends Node2D
## Chrono, compte à rebours, temps final, record et aide de Flow, sur le calque d'interface. Les
## valeurs viennent de FlowDisplay.hud() (crates/sb_godot/src/parkour_display.rs), les mots des
## catalogues : ici on les place. Texte d'interface clair ; ni rouge-orangé (danger) ni jaune
## (objectif).

const FlowColors := preload("res://flow_colors.gd")
const FlowHelp := preload("res://flow_help.gd")

const TEXT := Color("#F2F2F2")
## (P) Contour de la couleur du fond : invisible sur lui, il garde le texte lisible devant un bloc
## clair du parcours, et la grille ne le touche pas.
const OUTLINE := FlowColors.BACKGROUND
const OUTLINE_SIZE := 12

## Chaque texte : ligne de base (px d'écran depuis le haut) et taille. À l'arrivée, le temps
## d'abord : il est le plus grand et le plus haut.
const LINES := {
	"clock": [72.0, 56],
	"countdown": [300.0, 160],
	"final_time": [236.0, 110],
	"banner": [322.0, 56],
	"record": [402.0, 52],
	"notice": [466.0, 34],
}
## Haut des pastilles de l'aide ; plus bas quand un message est au-dessus.
const HELP_Y := 442.0
const HELP_UNDER_NOTICE_Y := 502.0
## Fond plein du message, qui est plus petit que les autres textes.
const NOTICE_PAD := Vector2(20.0, 8.0)

var sim: FlowDisplay
## Noms des touches du dernier appareil, posés par flow.gd. `menu_key` est vide sans menu.
var restart_key := ""
var menu_key := ""
var gamepad := false
var _help := FlowHelp.new()
var _help_now: Array = []


func _init() -> void:
	add_child(_help)


## Les textes affichés (vides : pas dessinés), et `help`, des paires [touche, mot] ; ou {} sans
## partie.
func texts() -> Dictionary:
	if sim == null:
		return {}
	var hud := sim.hud()
	if hud.is_empty():
		return {}
	var finished: bool = hud["finished"]
	var notice: String = hud["notice"]
	var help: Array = []
	if finished:
		help.append([restart_key, tr(&"FLOW_HELP_RESTART")])
		if not menu_key.is_empty():
			help.append([menu_key, tr(&"FLOW_HELP_MENU")])
	# Un record pas encore écrit se dit à l'arrivée dans la ligne du record, à sa place.
	var unsaved := finished and notice == "FLOW_RECORD_NOT_SAVED"
	# Le message sur le record se lit avant de partir et à l'arrivée, pas pendant la course.
	var waiting: bool = finished or not hud["countdown"].is_empty()
	return {
		"clock": hud["clock"],
		"countdown": hud["countdown"],
		"banner": tr(&"FLOW_FINISH") if finished else "",
		"final_time": hud["final_time"],
		"record": _record(hud, unsaved),
		"notice": _notice(notice) if waiting and not unsaved else "",
		"help": help,
	}


func _record(hud: Dictionary, unsaved: bool) -> String:
	if hud["new_record"]:
		if unsaved:
			return _notice("FLOW_RECORD_NOT_SAVED")
		if hud["beaten_time"].is_empty():
			return tr(&"FLOW_NEW_RECORD")
		return tr(&"FLOW_NEW_RECORD_OVER") % hud["beaten_time"]
	if hud["record_time"].is_empty():
		return ""
	return (tr(&"FLOW_RECORD_KEPT_NOT_SAVED") if unsaved else tr(&"FLOW_RECORD")) % hud["record_time"]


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


## À chaque image, après la simulation.
func update() -> void:
	var shown := texts()
	place_help(shown.get("help", []), not shown.get("notice", "").is_empty())
	queue_redraw()


func place_help(items: Array, under_notice: bool) -> void:
	var now := [items, under_notice, gamepad, get_viewport_rect().size.x]
	if now == _help_now:
		return
	_help_now = now
	_help.show_items(items, gamepad)
	_help.place(get_viewport_rect().size.x / 2.0, HELP_UNDER_NOTICE_Y if under_notice else HELP_Y)


func help() -> FlowHelp:
	return _help


func _draw() -> void:
	var shown := texts()
	if shown.is_empty():
		return
	var cx := get_viewport_rect().size.x / 2.0
	var font := ThemeDB.fallback_font
	if not shown["notice"].is_empty():
		var size: int = LINES["notice"][1]
		var width := font.get_string_size(shown["notice"], HORIZONTAL_ALIGNMENT_LEFT, -1, size).x
		var top: float = LINES["notice"][0] - font.get_ascent(size)
		var back := StyleBoxFlat.new()
		back.bg_color = OUTLINE
		back.set_corner_radius_all(12)
		draw_style_box(back, Rect2(cx - width / 2.0, top, width, font.get_height(size)).grow_individual(
				NOTICE_PAD.x, NOTICE_PAD.y, NOTICE_PAD.x, NOTICE_PAD.y))
	for line: String in LINES:
		_text(cx, LINES[line][0], shown[line], LINES[line][1])


func _text(cx: float, y: float, text: String, size: int) -> void:
	if text.is_empty():
		return
	var at := Vector2(cx - 900.0, y)
	draw_string_outline(ThemeDB.fallback_font, at, text, HORIZONTAL_ALIGNMENT_CENTER, 1800.0, size,
			OUTLINE_SIZE, OUTLINE)
	draw_string(ThemeDB.fallback_font, at, text, HORIZONTAL_ALIGNMENT_CENTER, 1800.0, size, TEXT)

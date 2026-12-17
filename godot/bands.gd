extends Node2D
## Bandes autour de la zone de jeu (critère 30), dessinées par-dessus le monde, hors caméra.
##
## Godot peint en noir, à sa façon, les bandes du mode d'étirement `keep` : ni
## `default_clear_color` ni RenderingServer.set_default_clear_color() n'y changent rien (vérifié
## en 4.7.2 sur capture). On passe donc l'étirement en `expand` (project.godot) : la fenêtre est
## entièrement rendue par le viewport, et ce nœud recouvre ce qui dépasse de la zone de base
## 1920x1080. La zone montrée reste la même à toutes les résolutions ; seules les bandes changent.

## Posée par main.gd (BACKGROUND), pour qu'il n'y ait qu'une seule définition de la couleur.
var color := Color.MAGENTA


func _ready() -> void:
	get_viewport().size_changed.connect(queue_redraw)


## Taille de la zone de jeu, en px d'écran logiques : la taille de base du projet.
static func zone_size() -> Vector2:
	return Vector2(
		ProjectSettings.get_setting("display/window/size/viewport_width"),
		ProjectSettings.get_setting("display/window/size/viewport_height"))


func _draw() -> void:
	var view := get_viewport_rect().size
	var margin := ((view - zone_size()) / 2.0).max(Vector2.ZERO)
	draw_rect(Rect2(0, 0, margin.x, view.y), color)
	draw_rect(Rect2(view.x - margin.x, 0, margin.x, view.y), color)
	draw_rect(Rect2(0, 0, view.x, margin.y), color)
	draw_rect(Rect2(0, view.y - margin.y, view.x, margin.y), color)

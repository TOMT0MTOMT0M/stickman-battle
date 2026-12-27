extends Node2D
## Fond d'une arène à thème, derrière tout ce que dessine son parent. Un nœud à part : Godot garde
## ses commandes de dessin, et la trame n'est recalculée que si l'arène, le cadre, le zoom ou la
## taille de la fenêtre changent. Le parent ne doit alors plus remplir le cadre, sinon il le recouvre.

const ArenaDecor := preload("res://arena_decor.gd")

var _decor := ArenaDecor.Decor.NONE
var _frame := Rect2()
var _zoom := 1.0
var _stretch := 1.0


func _init() -> void:
	show_behind_parent = true


## À appeler quand l'arène affichée change ; sans changement, rien n'est redessiné. Rend vrai si
## un nouveau dessin est demandé.
func show_arena(decor: ArenaDecor.Decor, frame: Rect2, zoom: float, stretch := 1.0) -> bool:
	if decor == _decor and frame == _frame and zoom == _zoom and stretch == _stretch:
		return false
	_decor = decor
	_frame = frame
	_zoom = zoom
	_stretch = stretch
	queue_redraw()
	return true


func _draw() -> void:
	ArenaDecor.draw_background(self, _decor, _frame, _zoom, _stretch)

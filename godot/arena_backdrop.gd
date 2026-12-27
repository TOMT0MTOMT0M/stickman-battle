extends Node2D
## Fond d'une arène à thème, derrière tout ce que dessine son parent. Un nœud à part : Godot garde
## ses commandes de dessin, et la trame n'est recalculée que si l'arène, le cadre, le zoom ou la
## taille de la fenêtre changent. Le parent ne doit alors plus remplir le cadre, sinon il le recouvre.

const ArenaDecor := preload("res://arena_decor.gd")

var _decor := ArenaDecor.Decor.NONE
var _frame := Rect2()
var _zoom := 1.0


func _init() -> void:
	show_behind_parent = true


## Le viewport peut changer en cours de route : on suit celui où l'on se trouve.
func _enter_tree() -> void:
	get_viewport().size_changed.connect(queue_redraw)


func _exit_tree() -> void:
	get_viewport().size_changed.disconnect(queue_redraw)


## Vrais pixels par px logique (1 en 1080p, 2/3 en 720p) là où `item` est dessiné : les traits fins
## du décor se calent dessus. Sans effet sur la partie.
static func pixel_stretch(item: CanvasItem) -> float:
	return item.get_viewport().get_stretch_transform().get_scale().x


## À appeler quand l'arène affichée change ; sans changement, rien n'est redessiné. Rend vrai si
## un nouveau dessin est demandé.
func show_arena(decor: ArenaDecor.Decor, frame: Rect2, zoom: float) -> bool:
	if decor == _decor and frame == _frame and zoom == _zoom:
		return false
	_decor = decor
	_frame = frame
	_zoom = zoom
	queue_redraw()
	return true


func _draw() -> void:
	ArenaDecor.draw_background(self, _decor, _frame, _zoom, pixel_stretch(self))

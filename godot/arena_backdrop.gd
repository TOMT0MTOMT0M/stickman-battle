extends Node2D
## Fond d'une arène à thème, derrière tout ce que dessine son parent. Un nœud à part : Godot garde
## ses commandes de dessin, et la trame n'est recalculée que si l'arène, le cadre, le zoom ou la
## taille de la fenêtre changent. Le parent ne doit alors plus remplir le cadre, sinon il le recouvre.
##
## Il porte aussi la trame des bandes d'un écran qui n'est pas 16:9, sur sa propre couche : au-dessus
## des bandes (10, main.tscn), sous le HUD (15, main.gd).

const ArenaDecor := preload("res://arena_decor.gd")
const Bands := preload("res://bands.gd")
const MARGIN_LAYER := 11

var _decor := ArenaDecor.Decor.NONE
var _frame := Rect2()
var _zoom := 1.0
var _margins := Node2D.new()


func _init() -> void:
	show_behind_parent = true
	var layer := CanvasLayer.new()
	layer.layer = MARGIN_LAYER
	add_child(layer)
	layer.add_child(_margins)
	_margins.draw.connect(func() -> void: draw_margins(_margins))


## Le viewport peut changer en cours de route : on suit celui où l'on se trouve.
func _enter_tree() -> void:
	get_viewport().size_changed.connect(_redraw)


func _exit_tree() -> void:
	get_viewport().size_changed.disconnect(_redraw)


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
	_redraw()
	return true


## La trame des bandes, dans la fenêtre du moment. `canvas` : le nœud de la couche du dessus, ou un
## enregistreur (arena_decor_test.gd).
func draw_margins(canvas: Object) -> void:
	ArenaDecor.draw_margins(canvas, _decor, _frame, _zoom, get_viewport_rect().size,
			Bands.zone_size(), pixel_stretch(self))


func _redraw() -> void:
	queue_redraw()
	_margins.queue_redraw()


func _draw() -> void:
	ArenaDecor.draw_background(self, _decor, _frame, _zoom, pixel_stretch(self))

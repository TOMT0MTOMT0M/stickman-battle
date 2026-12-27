extends CanvasGroup
## Le fantôme de Flow (spec 007, critère 31) : le stickman du record, à côté du joueur. Aucune
## règle ici : sa position et sa pose viennent de FlowDisplay, comme celles du joueur.
##
## Un CanvasGroup, parce que le stickman est fait de traits et de disques qui se recouvrent :
## tracés un à un en transparence, ils feraient des taches aux articulations. Ici le corps est
## tracé opaque, puis tout le groupe est rendu transparent d'un coup.
##
## À placer entre le décor et le joueur : le joueur reste au-dessus de son fantôme.

const StickmanDraw := preload("res://stickman_draw.gd")

var _body := Node2D.new()
var _skeleton := {}
var _color := Color.WHITE
var _far_color := Color.WHITE


func _init() -> void:
	name = &"Ghost"
	visible = false
	add_child(_body)
	_body.draw.connect(_draw_body)


## Une fois : l'opacité (celle du pont) et les couleurs du joueur à qui est le record.
func setup(opacity: float, color: Color, far_color: Color) -> void:
	self_modulate.a = opacity
	_color = color
	_far_color = far_color


## À chaque image, le dictionnaire de FlowDisplay ; vide : pas de fantôme.
func show_skeleton(skeleton: Dictionary) -> void:
	_skeleton = skeleton
	visible = not skeleton.is_empty()
	if visible:
		_body.queue_redraw()


func _draw_body() -> void:
	StickmanDraw.draw_skeleton(_body, _skeleton, _color, _far_color)

extends Node2D
## Un calque que son propriétaire dessine : `paint` reçoit ce nœud et y trace. Sert à main.gd quand
## une partie de l'image doit passer au-dessus d'une autre, ou s'effacer d'un bloc (Hop).

var paint: Callable


func _draw() -> void:
	if paint.is_valid():
		paint.call(self)

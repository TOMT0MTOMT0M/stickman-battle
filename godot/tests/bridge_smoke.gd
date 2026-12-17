extends SceneTree
## Vérifie que Godot charge la bibliothèque Rust et lui parle.
## ClassDB plutôt que SimBridge : le script compile même si le pont manque.


func _init() -> void:
	var steps: Variant = null
	if ClassDB.class_exists(&"SimBridge"):
		steps = ClassDB.class_call_static(&"SimBridge", &"steps_per_second")
	if steps == 60:
		print("bridge ok")
		quit(0)
	else:
		printerr("bridge broken: steps_per_second returned ", steps)
		quit(1)

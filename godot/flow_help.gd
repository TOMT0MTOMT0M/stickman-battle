extends "res://menus/menu_help_bar.gd"
## L'aide de Flow à l'arrivée : Recommencer et le menu, chacun avec sa touche dans une pastille,
## comme la barre d'aide des menus. Les touches sont celles que le joueur a réglées ; flow.gd les
## donne, pour le dernier appareil utilisé seulement. Un fond plein la garde lisible devant un bloc
## clair du parcours.

const FlowColors := preload("res://flow_colors.gd")
const LABEL_SIZE := 36
const PAD := Vector2(24.0, 10.0)


func _init() -> void:
	super()
	name = "FlowHelp"
	visible = false


## `items` : des paires [touche, mot]. `round` : une manette, où un nom d'un caractère est un rond.
func show_items(items: Array, round: bool) -> void:
	for child in get_children():
		remove_child(child)
		child.free()
	shown = items.duplicate(true)
	visible = not items.is_empty()
	for item: Array in items:
		_add_item(item[0], round and item[0].length() == 1, item[1])
		var label: Label = get_child(-1).get_child(-1)
		label.add_theme_font_size_override("font_size", LABEL_SIZE)
		label.add_theme_color_override("font_color", MenuTheme.TEXT)


## Centrée en `x`, son haut en `y`.
func place(x: float, y: float) -> void:
	size = get_combined_minimum_size()
	position = Vector2(x - size.x / 2.0, y)
	queue_redraw()


## Avec son fond.
func box() -> Rect2:
	return Rect2(position, size).grow_individual(PAD.x, PAD.y, PAD.x, PAD.y)


func _draw() -> void:
	var back := StyleBoxFlat.new()
	back.bg_color = FlowColors.BACKGROUND
	back.set_corner_radius_all(12)
	draw_style_box(back, Rect2(-PAD, size + 2.0 * PAD))

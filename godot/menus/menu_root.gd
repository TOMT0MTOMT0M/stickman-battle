extends Node
## Root of the menu interface (ADR 0018). Owns the stack. Everything is drawn on a CanvasLayer
## (layer 16: above the HUD, below the error screen) so the game camera cannot move the controls.

const MenuStack := preload("res://menus/menu_stack.gd")
const MenuScreens := preload("res://menus/menu_screens.gd")
const MenuText := preload("res://menus/menu_text.gd")

@onready var _stack: Node = $Stack
@onready var _ui_root: Control = $Layer/UiRoot


func _ready() -> void:
	MenuText.install()
	_ui_root.theme = preload("res://menus/menu_theme.gd").build()
	_stack.host = _ui_root
	_stack.menu = self
	_stack.push(MenuScreens.ROOT)


func push(id: StringName, params := {}) -> Control:
	return _stack.push(id, params)


func pop() -> bool:
	return _stack.pop()


func stack() -> Node:
	return _stack


func ui_root() -> Control:
	return _ui_root


## One press, one action: keyboard echoes of accept and cancel never reach the screens. The
## gamepad sends none. Arrows keep Godot's repeat (scrolling a list).
func _input(event: InputEvent) -> void:
	if _stack.is_empty() or not (event is InputEventKey and event.echo):
		return
	if event.is_action(&"ui_accept") or event.is_action(&"ui_cancel"):
		get_viewport().set_input_as_handled()

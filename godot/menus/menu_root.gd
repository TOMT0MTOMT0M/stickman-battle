extends Node
## Root of the menu interface (ADR 0018). Owns the stack. Everything is drawn on a CanvasLayer
## (layer 16: above the HUD, below the error screen) so the game camera cannot move the controls.

const MenuStack := preload("res://menus/menu_stack.gd")
const MenuScreens := preload("res://menus/menu_screens.gd")
const MenuText := preload("res://menus/menu_text.gd")

@onready var _stack: Node = $Stack
@onready var _ui_root: Control = $Layer/UiRoot
@onready var _background: Control = $Layer/Background
@onready var _game_host: Node = $GameHost

const MainScene := preload("res://main.tscn")

## The scene of the running game (main.tscn, adopted) and its display; null without a game.
var game: Node = null
var sim: SimDisplay = null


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


## A game starts: `display` was launched by a function of launch.gd and `result` is what it
## returned. The stack is emptied, main.tscn is instantiated as a child, given the display BEFORE
## add_child (it then launches nothing itself), and the menu background goes away. The caller
## lets go of its own reference to `display`.
func start_game(display: SimDisplay, result: Dictionary) -> Node:
	assert(game == null, "a game is already running")
	_stack.reset()
	game = MainScene.instantiate()
	game.adopt_display(display, result)
	sim = display
	_game_host.add_child(game)
	_background.visible = false
	return game


func stack() -> Node:
	return _stack


func ui_root() -> Control:
	return _ui_root


## One press, one action: keyboard echoes of accept and cancel never reach the screens. The
## gamepad sends none. Arrows keep Godot's repeat (scrolling a list). Exception: a character typed
## in a text field repeats (a held Space is a space there, not a validation).
func _input(event: InputEvent) -> void:
	if _stack.is_empty() or not (event is InputEventKey and event.echo):
		return
	if event.is_action(&"ui_accept") or event.is_action(&"ui_cancel"):
		if event.unicode >= 32 and _typing():
			return
		get_viewport().set_input_as_handled()


## True if the focus is in a text field that takes characters.
func _typing() -> bool:
	var owner := get_viewport().gui_get_focus_owner()
	return (owner is LineEdit and owner.editable) or (owner is TextEdit and owner.editable)

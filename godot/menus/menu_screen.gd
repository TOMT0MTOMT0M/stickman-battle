extends Control
## Base class of a menu screen (ADR 0018, section 1). A screen never implements "back": the
## MenuStack does. A screen does not know the stack: it goes through `menu`.

## The key of MenuScreens.LIST, set by the stack before add_child.
var screen_id: StringName
## The MenuRoot (or any node with push/pop), set by the stack: menu.push(id, params), menu.pop().
var menu: Node


## Called before add_child. `{}` must always work.
func setup(_params: Dictionary) -> void:
	pass


## The actions the help bar shows for this screen, in order (ids of MenuHelpBar.ACTIONS). An empty
## list hides the bar. The bar writes the key names itself.
func help_actions() -> Array:
	return [&"confirm", &"back"]


## True if nothing of this screen is at the bottom of the window (neither the help bar nor a card):
## over a game, its passing message then keeps its usual place, under the floor.
func leaves_low_place_free() -> bool:
	return false


## The control focused when the screen opens or comes back. Never null (criterion 4): a screen
## without any focusable control makes itself focusable.
func initial_focus() -> Control:
	var found := focusables(self)
	if not found.is_empty():
		return found[0]
	focus_mode = Control.FOCUS_ALL
	return self


## True if `control` can take the focus right now.
static func can_focus(control: Control) -> bool:
	if control == null or not control.is_visible_in_tree() or control.focus_mode != Control.FOCUS_ALL:
		return false
	if control is BaseButton and control.disabled:
		return false
	if control is LineEdit and not control.editable:
		return false
	return true


## Focusable controls under `root`, in tree order.
static func focusables(root: Node) -> Array[Control]:
	var out: Array[Control] = []
	_collect(root, out)
	return out


static func _collect(node: Node, out: Array[Control]) -> void:
	if node is Control and can_focus(node):
		out.append(node)
	for child in node.get_children():
		_collect(child, out)

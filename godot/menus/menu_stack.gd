extends Node
## The stack of menu screens (ADR 0018, section 1). Testable without MenuRoot: give it a `host`
## (where screens are added; defaults to the stack itself) and an optional `menu` (what screens
## see as their `menu`; defaults to the stack, which has push and pop).
## Only the top screen is visible. The scene of a game is never touched here: no pause.

const MenuScreens := preload("res://menus/menu_screens.gd")
const MenuScreen := preload("res://menus/menu_screen.gd")

## One setting for the edges of every screen (criterion 7): true = the focus wraps from the last
## control to the first and back, false = it stops. It governs the arrows, the D-pad and Tab.
## True: the lists wrap (Hugo, 20/12, answer 55; spec 008, criterion 7).
const WRAP_FOCUS := true

signal changed

var host: Node
var menu: Node

## Entries: {"id": StringName, "node": Control, "focus": Control or null, "edges": Array of the
## controls whose edge neighbour this stack set}.
var _entries: Array[Dictionary] = []


func is_empty() -> bool:
	return _entries.is_empty()


func depth() -> int:
	return _entries.size()


func top() -> Control:
	return null if _entries.is_empty() else _entries[-1]["node"]


func ids() -> Array[StringName]:
	var out: Array[StringName] = []
	for e in _entries:
		out.append(e["id"])
	return out


func push(id: StringName, params := {}) -> Control:
	if not MenuScreens.LIST.has(id):
		push_error("MenuStack.push: unknown screen %s" % id)
		return null
	return push_scene(id, load(MenuScreens.LIST[id]) as PackedScene, params)


## Opens `packed` as the screen `id` (tests build their own screens this way).
func push_scene(id: StringName, packed: PackedScene, params := {}) -> Control:
	var screen := packed.instantiate() as Control
	if screen == null:
		push_error("MenuStack.push_scene: %s is not a Control" % id)
		return null
	if not _entries.is_empty():
		var below: Dictionary = _entries[-1]
		below["focus"] = _focus_owner_in(below["node"])
		below["node"].visible = false
	screen.set("screen_id", id)
	screen.set("menu", menu if menu != null else self)
	screen.call("setup", params)
	(host if host != null else self).add_child(screen)
	screen.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	_entries.append({"id": id, "node": screen, "focus": null, "edges": []})
	_apply_edges(_entries[-1])
	changed.emit()
	_focus_initial(screen)
	return screen


## Closes the top screen. False if only the root (or nothing) is left.
func pop() -> bool:
	if _entries.size() <= 1:
		return false
	var gone: Dictionary = _entries.pop_back()
	_release(gone["node"])
	var below: Dictionary = _entries[-1]
	below["node"].visible = true
	var remembered: Control = below["focus"]
	if is_instance_valid(remembered) and MenuScreen.can_focus(remembered):
		remembered.grab_focus()
	else:
		_focus_initial(below["node"])
	changed.emit()
	return true


## Closes everything.
func reset() -> void:
	while not _entries.is_empty():
		var gone: Dictionary = _entries.pop_back()
		_release(gone["node"])
	changed.emit()


## The edges are set again just before a navigation key is handled (this `_input` runs before the
## interface sees the event): a screen can show or hide controls after it opened, so the first and
## last control are the ones of THIS moment. Nothing is polled.
func _input(event: InputEvent) -> void:
	if _entries.is_empty():
		return
	for action in [&"ui_up", &"ui_down", &"ui_left", &"ui_right", &"ui_focus_next", &"ui_focus_prev"]:
		if event.is_action(action):
			_apply_edges(_entries[-1])
			return


## Back: one `ui_cancel` press closes one screen. `is_action_pressed` ignores echoes.
func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed(&"ui_cancel") and _entries.size() > 1:
		pop()
		get_viewport().set_input_as_handled()


func _release(node: Control) -> void:
	if node.get_parent() != null:
		node.get_parent().remove_child(node)
	node.queue_free()


func _focus_owner_in(screen: Control) -> Control:
	var owner := get_viewport().gui_get_focus_owner()
	return owner if owner != null and screen.is_ancestor_of(owner) else null


func _focus_initial(screen: Control) -> void:
	var target: Control = screen.call("initial_focus")
	if target == null:
		# A custom screen broke the contract: fall back instead of leaving no focus.
		target = MenuScreen.focusables(screen).front() if not MenuScreen.focusables(screen).is_empty() else screen
		push_error("MenuStack: screen %s returned no initial focus" % screen.get("screen_id"))
	target.grab_focus()


## Applies WRAP_FOCUS (neighbours up and down, Tab and Shift+Tab) to the top and bottom of a screen (first and last focusable control in tree
## order). Godot's own search is kept between them. What this stack set before is cleared first,
## so a control that stopped being an edge is a normal control again.
func _apply_edges(entry: Dictionary) -> void:
	var screen: Control = entry["node"]
	var set_before: Array = entry["edges"]
	for control in set_before:
		if is_instance_valid(control):
			control.focus_neighbor_top = NodePath()
			control.focus_neighbor_bottom = NodePath()
			control.focus_next = NodePath()
			control.focus_previous = NodePath()
	set_before.clear()
	var list := MenuScreen.focusables(screen)
	if list.is_empty():
		return
	var first := list[0]
	var last := list[-1]
	if WRAP_FOCUS:
		first.focus_neighbor_top = first.get_path_to(last)
		last.focus_neighbor_bottom = last.get_path_to(first)
		first.focus_previous = first.get_path_to(last)
		last.focus_next = last.get_path_to(first)
	else:
		first.focus_neighbor_top = first.get_path_to(first)
		last.focus_neighbor_bottom = last.get_path_to(last)
		first.focus_previous = first.get_path_to(first)
		last.focus_next = last.get_path_to(last)
	set_before.append(first)
	set_before.append(last)

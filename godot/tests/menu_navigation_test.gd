extends SceneTree
## Menu stack and navigation by simulated input actions and keys (spec 008, criteria 1 and 4 to 8;
## ADR 0018, section 1 and 4). No display, no real duration: events are flushed by hand.
## Run: godot --headless --path godot --script res://tests/menu_navigation_test.gd

const MenuStack := preload("res://menus/menu_stack.gd")
const MenuScreen := preload("res://menus/menu_screen.gd")
const MenuScreens := preload("res://menus/menu_screens.gd")
const MenuRootScene := preload("res://menus/menu_root.tscn")

var failures := 0


func _init() -> void:
	await process_frame
	await _stack_alone()
	await _back_and_edges()
	await _reachability()
	await _one_press_one_action()
	if failures == 0:
		print("menu navigation ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


# --- injection ---

func _action(name: StringName, down: bool) -> void:
	var e := InputEventAction.new()
	e.action = name
	e.pressed = down
	Input.parse_input_event(e)
	Input.flush_buffered_events()


func _tap(name: StringName) -> void:
	_action(name, true)
	_action(name, false)
	await process_frame


func _key(code: Key, down: bool, echo := false) -> void:
	var e := InputEventKey.new()
	e.keycode = code
	e.physical_keycode = code
	e.pressed = down
	e.echo = echo
	Input.parse_input_event(e)
	Input.flush_buffered_events()


func _focus() -> Control:
	return root.gui_get_focus_owner()


# --- helpers ---

## A screen made of `count` buttons, built in code (the real screens are not needed here).
func _fabricate(count: int) -> PackedScene:
	var screen := Control.new()
	screen.set_script(MenuScreen)
	screen.name = "Fab"
	var box := VBoxContainer.new()
	box.name = "Box"
	screen.add_child(box)
	box.owner = screen
	for i in count:
		var b := Button.new()
		b.name = "B%d" % i
		b.text = "b%d" % i
		box.add_child(b)
		b.owner = screen
	var packed := PackedScene.new()
	packed.pack(screen)
	screen.free()
	return packed


func _open_menu() -> Node:
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	return menu


func _close_menu(menu: Node) -> void:
	root.remove_child(menu)
	menu.free()
	await process_frame


# --- criterion 1: A, B, back to A ---

func _stack_alone() -> void:
	var stack := MenuStack.new()
	root.add_child(stack)
	var fab := _fabricate(2)
	var a := stack.push_scene(&"a", fab)
	await process_frame
	_check(_focus() == a.get_node("Box/B0"), "A opens with its first control focused")
	await _tap(&"ui_down")
	var a_second: Control = a.get_node("Box/B1")
	_check(_focus() == a_second, "ui_down moves to the second button")
	var b := stack.push_scene(&"b", fab)
	await process_frame
	_check(not a.visible and b.visible, "only B is visible above A")
	_check(_focus() == b.get_node("Box/B0"), "B takes its own initial focus")
	_check(stack.ids() == [&"a", &"b"], "ids lists the stack")
	_check(stack.pop(), "pop closes B")
	await process_frame
	_check(a.visible and not is_instance_valid(b), "A is visible again and B is freed")
	_check(_focus() == a_second, "A gets back the control that had the focus")
	_check(not stack.pop(), "pop on the last screen is refused")
	stack.reset()
	_check(stack.is_empty(), "reset empties the stack")
	root.remove_child(stack)
	stack.free()


# --- criteria 6 and 7: back and edges ---

func _back_and_edges() -> void:
	var menu := await _open_menu()
	var stack: Node = menu.stack()
	_check(stack.ids() == [MenuScreens.ROOT], "the menu opens on the root screen")
	# Opening the test screen goes through the root screen's button.
	menu.stack().top().get_node("Box/Open").pressed.emit()
	await process_frame
	_check(stack.ids() == [MenuScreens.ROOT, &"placeholder"], "the root button opens a screen")
	var screen: Control = stack.top()
	var first: Control = screen.get_node("Box/One")
	var last: Control = screen.get_node("Box/Two")
	_check(_focus() == first, "the test screen starts on its first button")
	# Edges: one setting, read from the stack, the same on every screen.
	await _tap(&"ui_up")
	_check(_focus() == (last if MenuStack.WRAP_FOCUS else first), "top edge follows WRAP_FOCUS")
	first.grab_focus()
	last.grab_focus()
	await _tap(&"ui_down")
	_check(_focus() == (first if MenuStack.WRAP_FOCUS else last), "bottom edge follows WRAP_FOCUS")
	# Back.
	await _tap(&"ui_cancel")
	_check(stack.ids() == [MenuScreens.ROOT], "ui_cancel closes the top screen")
	_check(_focus() == stack.top().get_node("Box/Open"), "the root screen has its focus back")
	await _tap(&"ui_cancel")
	_check(stack.ids() == [MenuScreens.ROOT] and _focus() != null, "ui_cancel on the root does nothing")
	# Depth: back reaches the root in at most depth - 1 presses.
	for i in 3:
		menu.push(&"placeholder")
	await process_frame
	var depth: int = stack.depth()
	var presses := 0
	while stack.depth() > 1 and presses < depth:
		await _tap(&"ui_cancel")
		presses += 1
	_check(stack.depth() == 1 and presses <= depth - 1, "back reaches the root in depth - 1 presses")
	await _close_menu(menu)


# --- criterion 5: every interactive control reachable by the four arrows ---

func _reachability() -> void:
	var menu := await _open_menu()
	for id in MenuScreens.LIST:
		if id != MenuScreens.ROOT:
			menu.push(id)
		await process_frame
		var screen: Control = menu.stack().top()
		var start: Control = _focus()
		_check(start != null and screen.is_ancestor_of(start), "%s: a control of the screen has the focus" % id)
		var seen := {start: true}
		var queue: Array[Control] = [start]
		while not queue.is_empty():
			var from: Control = queue.pop_front()
			for dir in [&"ui_up", &"ui_down", &"ui_left", &"ui_right"]:
				from.grab_focus()
				await _tap(dir)
				var now := _focus()
				if now != null and not seen.has(now):
					seen[now] = true
					queue.append(now)
		for control in _interactive(screen):
			_check(seen.has(control), "%s: %s is reachable with the arrows" % [id, control.name])
		if id != MenuScreens.ROOT:
			menu.pop()
	await _close_menu(menu)


func _interactive(node: Node) -> Array[Control]:
	var out: Array[Control] = []
	if node is Control and node.is_visible_in_tree() and (node is BaseButton or node is LineEdit \
			or node is Range or node is ItemList or node is TextEdit):
		if MenuScreen.can_focus(node):
			out.append(node)
		elif not (node is BaseButton and node.disabled):
			out.append(node)
	for child in node.get_children():
		out.append_array(_interactive(child))
	return out


# --- criterion 8: one press, one action ---

func _one_press_one_action() -> void:
	var menu := await _open_menu()
	var stack: Node = menu.stack()
	var screen: Control = menu.push(&"placeholder")
	await process_frame
	var first: Control = screen.get_node("Box/One")
	_check(_focus() == first, "the test screen starts on its first button")
	# The root swallows the echoes: nothing downstream (a probe in _unhandled_input) sees them.
	# Godot's own buttons already ignore echoes, so this is the only way to see the root work.
	var probe_script := GDScript.new()
	probe_script.source_code = "extends Node\nvar seen := 0\nfunc _unhandled_input(e):\n\tif e is InputEventKey and e.echo:\n\t\tseen += 1\n"
	probe_script.reload()
	var probe := Node.new()
	probe.set_script(probe_script)
	root.add_child(probe)
	_key(KEY_ENTER, true, true)
	_key(KEY_ESCAPE, true, true)
	_check(probe.seen == 0, "echoes of accept and cancel are swallowed by the root (%d seen)" % probe.seen)
	root.remove_child(probe)
	probe.free()
	# Echoes of accept do nothing.
	for i in 5:
		_key(KEY_ENTER, true, true)
	_check(screen.activations[&"one"] == 0, "echoes of accept activate nothing")
	# One press, one activation, however long the key is held.
	_key(KEY_ENTER, true)
	for i in 5:
		_key(KEY_ENTER, true, true)
	_key(KEY_ENTER, false)
	await process_frame
	_check(screen.activations[&"one"] == 1, "a held accept activates once")
	# Accept still held when a screen opens: nothing is validated in the new screen.
	stack.pop()
	await process_frame
	var launch_button: Control = stack.top().get_node("Box/Open")
	_check(_focus() == launch_button, "the root button has the focus")
	_key(KEY_ENTER, true)
	var next: Control = menu.push(&"placeholder")
	await process_frame
	for i in 3:
		_key(KEY_ENTER, true, true)
	_key(KEY_ENTER, false)
	await process_frame
	_check(next.activations[&"one"] == 0 and next.activations[&"two"] == 0,
			"accept held while a screen opens validates nothing there")
	# A held back closes one screen only.
	menu.push(&"placeholder")
	menu.push(&"placeholder")
	await process_frame
	var depth: int = stack.depth()
	_key(KEY_ESCAPE, true)
	for i in 5:
		_key(KEY_ESCAPE, true, true)
	_key(KEY_ESCAPE, false)
	await process_frame
	_check(stack.depth() == depth - 1, "a held back closes only one screen")
	await _close_menu(menu)

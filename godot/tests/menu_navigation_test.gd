extends SceneTree
## Menu stack and navigation by simulated input actions and keys (spec 008, criteria 1 and 4 to 8;
## ADR 0018, section 1 and 4). No display, no real duration: events are flushed by hand.
## Run: godot --headless --path godot --script res://tests/menu_navigation_test.gd

const MenuStack := preload("res://menus/menu_stack.gd")
const MenuScreen := preload("res://menus/menu_screen.gd")
const MenuScreens := preload("res://menus/menu_screens.gd")
const MenuRootScene := preload("res://menus/menu_root.tscn")
const InputSourceScript := preload("res://menus/input_source.gd")

var failures := 0


func _init() -> void:
	await process_frame
	await _stack_alone()
	await _back_and_edges()
	await _reachability()
	await _edges_follow_visibility()
	await _one_press_one_action()
	await _space_repeats_in_a_text_field()
	await _right_click_and_text_fields()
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


## Like `_fabricate`, with a script that counts the activations of each button (`activations`,
## one entry per button, in order).
func _fabricate_counting(count: int, hidden := []) -> PackedScene:
	var screen := Control.new()
	var script := GDScript.new()
	script.source_code = 'extends "res://menus/menu_screen.gd"\nvar activations: Array[int] = []\n' \
			+ 'func _ready() -> void:\n\tfor i in $Box.get_child_count():\n\t\tactivations.append(0)\n' \
			+ '\t\t$Box.get_child(i).pressed.connect(func(): activations[i] += 1)\n'
	script.reload()
	screen.set_script(script)
	screen.name = "Fab"
	var box := VBoxContainer.new()
	box.name = "Box"
	screen.add_child(box)
	box.owner = screen
	for i in count:
		var b := Button.new()
		b.name = "B%d" % i
		b.text = "b%d" % i
		b.visible = not hidden.has(i)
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
	var fab := _fabricate_counting(2)
	stack.push_scene(&"fab", fab)
	await process_frame
	_check(stack.ids() == [MenuScreens.ROOT, &"fab"], "a screen opens above the root")
	var screen: Control = stack.top()
	var first: Control = screen.get_node("Box/B0")
	var last: Control = screen.get_node("Box/B1")
	_check(_focus() == first, "the test screen starts on its first button")
	# Edges: one setting, read from the stack, the same on every screen.
	await _tap(&"ui_up")
	_check(_focus() == (last if MenuStack.WRAP_FOCUS else first), "top edge follows WRAP_FOCUS")
	first.grab_focus()
	last.grab_focus()
	await _tap(&"ui_down")
	_check(_focus() == (first if MenuStack.WRAP_FOCUS else last), "bottom edge follows WRAP_FOCUS")
	# Back.
	await _pad_tap(JOY_BUTTON_B)
	_check(stack.ids() == [MenuScreens.ROOT], "ui_cancel closes the top screen")
	_check(_focus() == stack.top().initial_focus(), "the root screen has its focus back")
	await _pad_tap(JOY_BUTTON_B)
	_check(stack.ids() == [MenuScreens.ROOT, &"quit_game"] and _focus() != null, "ui_cancel on the root asks to quit")
	await _pad_tap(JOY_BUTTON_B)
	# Depth: back reaches the root in at most depth - 1 presses.
	for i in 3:
		stack.push_scene(&"fab", fab)
	await process_frame
	var depth: int = stack.depth()
	var presses := 0
	while stack.depth() > 1 and presses < depth:
		await _pad_tap(JOY_BUTTON_B)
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
		if id == &"result":
			screen.set("guard", 0.0)  # it also eats the arrows; menu_rematch_screen_test.gd covers it
		var start: Control = _focus()
		_check(start != null and (screen.is_ancestor_of(start) or start == screen),
				"%s: a control of the screen has the focus" % id)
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


# --- criterion 7, again: the edges follow what is shown ---

## A control shown or hidden after the screen opened moves the edges: the last visible control is
## the bottom edge now (with the focus not wrapping, down from it stays), the first likewise.
func _edges_follow_visibility() -> void:
	var menu := await _open_menu()
	var stack: Node = menu.stack()
	# Opened with the last control hidden: the bottom edge is b1. Shown later, b2 is reachable.
	var screen: Control = stack.push_scene(&"fab", _fabricate_counting(3, [2]))
	await process_frame
	var b0: Control = screen.get_node("Box/B0")
	var b1: Control = screen.get_node("Box/B1")
	var b2: Control = screen.get_node("Box/B2")
	b1.grab_focus()
	await _tap(&"ui_down")
	_check(_focus() == (b0 if MenuStack.WRAP_FOCUS else b1), "b2 hidden: b1 is the bottom edge")
	b2.visible = true
	await process_frame
	b1.grab_focus()
	await _tap(&"ui_down")
	_check(_focus() == b2, "b2 shown after the screen opened: down from b1 reaches it")
	await _tap(&"ui_down")
	_check(_focus() == (b0 if MenuStack.WRAP_FOCUS else b2), "...and b2 is the bottom edge now")
	b2.visible = false
	await process_frame
	b1.grab_focus()
	await _tap(&"ui_down")
	_check(_focus() == (b0 if MenuStack.WRAP_FOCUS else b1), "b2 hidden again: b1 is the bottom edge again")
	stack.pop()
	# Same at the top: opened with the first control hidden.
	screen = stack.push_scene(&"fab", _fabricate_counting(3, [0]))
	await process_frame
	b0 = screen.get_node("Box/B0")
	b1 = screen.get_node("Box/B1")
	b1.grab_focus()
	await _tap(&"ui_up")
	_check(_focus() == (screen.get_node("Box/B2") if MenuStack.WRAP_FOCUS else b1), "b0 hidden: b1 is the top edge")
	b0.visible = true
	await process_frame
	b1.grab_focus()
	await _tap(&"ui_up")
	_check(_focus() == b0, "b0 shown after the screen opened: up from b1 reaches it")
	await _close_menu(menu)


# --- criterion 8: one press, one action ---

func _one_press_one_action() -> void:
	var menu := await _open_menu()
	var stack: Node = menu.stack()
	var fab := _fabricate_counting(2)
	var screen: Control = stack.push_scene(&"fab", fab)
	await process_frame
	var first: Control = screen.get_node("Box/B0")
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
	_check(screen.activations[0] == 0, "echoes of accept activate nothing")
	# One press, one activation, however long the key is held.
	_key(KEY_ENTER, true)
	for i in 5:
		_key(KEY_ENTER, true, true)
	_key(KEY_ENTER, false)
	await process_frame
	_check(screen.activations[0] == 1, "a held accept activates once")
	# Accept held while another screen opens on top (criterion 8). Godot's buttons activate on
	# release, and only after seeing the press: the press below must not leak to the new screen
	# and the held key (echoes, then release) must validate nothing there. The last lines are the
	# control that makes the check able to fail: a new press and release DOES validate.
	var below: Control = stack.push_scene(&"below", fab)
	await process_frame
	var below_first: Control = below.get_node("Box/B0")
	_check(_focus() == below_first, "the screen below has the focus")
	_key(KEY_ENTER, true)
	_check(below.activations == [0, 0], "premise: a button validates on release, not on press")
	var above: Control = stack.push_scene(&"above", fab)
	await process_frame
	_check(_focus() == above.get_node("Box/B0"), "the screen opened with the key held has the focus")
	for i in 3:
		_key(KEY_ENTER, true, true)
	_key(KEY_ENTER, false)
	await process_frame
	_check(above.activations == [0, 0], "accept held while a screen opens validates nothing there")
	_check(below.activations == [0, 0], "...nor on the screen below")
	_key(KEY_ENTER, true)
	_key(KEY_ENTER, false)
	await process_frame
	_check(above.activations == [1, 0], "control: a new press validates the focused button")
	# A held back closes one screen only.
	stack.push_scene(&"fab", fab)
	stack.push_scene(&"fab", fab)
	await process_frame
	var depth: int = stack.depth()
	_key(KEY_ESCAPE, true)
	for i in 5:
		_key(KEY_ESCAPE, true, true)
	_key(KEY_ESCAPE, false)
	await process_frame
	_check(stack.depth() == depth - 1, "a held back closes only one screen")
	await _close_menu(menu)


# --- text fields: the focus is never trapped (criterion 28) and a held space repeats ---

## Space is a validation key (ui_accept), but in a text field it is a character: a held space
## repeats there. The same echo is still swallowed on a button.
func _space_repeats_in_a_text_field() -> void:
	var menu := await _open_menu()
	var stack: Node = menu.stack()
	var screen := Control.new()
	screen.set_script(MenuScreen)
	var box := VBoxContainer.new()
	box.name = "Box"
	screen.add_child(box)
	var field := LineEdit.new()
	field.name = "Field"
	box.add_child(field)
	var button := Button.new()
	button.name = "Button"
	box.add_child(button)
	var packed := PackedScene.new()
	for node in [box, field, button]:
		node.owner = screen
	packed.pack(screen)
	screen.free()
	var opened: Control = stack.push_scene(&"field", packed)
	await process_frame
	var line: LineEdit = opened.get_node("Box/Field")
	_check(_focus() == line, "the text field has the focus")
	_space(true, false)
	for i in 3:
		_space(true, true)
	_space(false, false)
	await process_frame
	_check(line.text == "    ", "a held space repeats in a text field (%d characters)" % line.text.length())
	# On a button the same echoes stay swallowed: nothing downstream sees them.
	opened.get_node("Box/Button").grab_focus()
	var probe_script := GDScript.new()
	probe_script.source_code = "extends Node\nvar seen := 0\nfunc _unhandled_input(e):\n\tif e is InputEventKey and e.echo:\n\t\tseen += 1\n"
	probe_script.reload()
	var probe := Node.new()
	probe.set_script(probe_script)
	root.add_child(probe)
	_space(true, true)
	_check(probe.seen == 0, "an echo of space is swallowed on a button")
	root.remove_child(probe)
	probe.free()
	await _close_menu(menu)


func _space(down: bool, echo: bool) -> void:
	var e := InputEventKey.new()
	e.keycode = KEY_SPACE
	e.physical_keycode = KEY_SPACE
	e.unicode = 32
	e.pressed = down
	e.echo = echo
	Input.parse_input_event(e)
	Input.flush_buffered_events()


## A real gamepad button (the menus bind A and B to ui_accept and ui_cancel at runtime).
func _pad_tap(button: JoyButton) -> void:
	InputSourceScript.bind_gamepad_actions()
	for down in [true, false]:
		var e := InputEventJoypadButton.new()
		e.button_index = button
		e.pressed = down
		Input.parse_input_event(e)
		Input.flush_buffered_events()
	await process_frame


# --- right click: back, except on a text field (it keeps its context menu) ---

func _right_click_at(base: Vector2) -> void:
	var at: Vector2 = root.get_final_transform() * base
	var move := InputEventMouseMotion.new()
	move.position = at
	move.global_position = at
	move.relative = Vector2(8.0, 8.0)
	Input.parse_input_event(move)
	Input.flush_buffered_events()
	await process_frame
	for down in [true, false]:
		var e := InputEventMouseButton.new()
		e.position = at
		e.global_position = at
		e.button_index = MOUSE_BUTTON_RIGHT
		e.pressed = down
		e.button_mask = 2 if down else 0
		Input.parse_input_event(e)
		Input.flush_buffered_events()
	await process_frame
	await process_frame


## A right click on a text field is the field's (no back, the focus stays); anywhere else it is
## back, even with the focus inside a field (like Escape).
func _right_click_and_text_fields() -> void:
	root.size = Vector2i(1152, 648)
	await process_frame
	var menu := await _open_menu()
	menu.push(&"main_menu")
	await process_frame
	menu.push(&"room_udp")
	await process_frame
	var screen: Control = menu.stack().top()
	var field: LineEdit = screen.get_node("Form/Slot")
	field.grab_focus()
	await process_frame
	await _right_click_at(field.get_global_rect().get_center())
	_check(menu.stack().ids() == [&"title", &"main_menu", &"room_udp"] and _focus() == field,
			"a right click on a text field stays with the field (%s)" % [menu.stack().ids()])
	_check(field.get_menu().visible, "the field's own context menu opened")
	field.get_menu().hide()
	await process_frame
	await _right_click_at(Vector2(1900.0, 540.0))
	_check(menu.stack().ids() == [&"title", &"main_menu"], "a right click elsewhere is back, with the focus in a field (%s)" % [menu.stack().ids()])
	await _right_click_at(Vector2(1900.0, 540.0))
	_check(menu.stack().ids() == [&"title"], "a right click on the main menu returns to the title screen (%s)" % [menu.stack().ids()])
	await _right_click_at(Vector2(1900.0, 540.0))
	_check(menu.stack().ids() == [&"title", &"quit_game"], "on the title screen a right click asks to quit (%s)" % [menu.stack().ids()])
	await _close_menu(menu)

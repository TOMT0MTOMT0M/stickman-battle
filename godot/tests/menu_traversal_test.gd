extends SceneTree
## Spec 008 task 10 (criteria 4 to 6 and 10): every screen of MenuScreens.LIST is walked with the
## gamepad alone, the keyboard alone and the mouse alone, with REAL events (InputEventJoypadButton,
## JoypadMotion, Key, MouseMotion, MouseButton), never InputEventAction.
## The walk is built from the list and from the controls of each screen, nothing is written per
## screen: a screen added to the list is walked without touching this file. The only things known
## by name are the two screens that need a running game (in_game, game_over), opened the way
## menu_return_test.gd does (a local sandbox; a fake game that reports the end).
## "quit_game" is opened by back on the title screen; the menus here never really close the program.
## Safety: a button of group Launch.GROUP (it starts a game or calls Steam) is never activated,
## except "Sandbox" which the in_game context presses once (local game, no network, no Steam).
## No display, no real duration (frames only).
## Run: godot --headless --path godot --script res://tests/menu_traversal_test.gd

const MenuRootScene := preload("res://menus/menu_root.tscn")
const MenuScreens := preload("res://menus/menu_screens.gd")
const MenuScreen := preload("res://menus/menu_screen.gd")
const MenuStack := preload("res://menus/menu_stack.gd")
const HelpBar := preload("res://menus/menu_help_bar.gd")
const Launch := preload("res://launch.gd")

const MODES := ["gamepad", "keyboard", "mouse"]
const DIRS := ["down", "right", "up", "left"]
const KEYS := {"down": KEY_DOWN, "up": KEY_UP, "left": KEY_LEFT, "right": KEY_RIGHT}
const PADS := {
	"down": JOY_BUTTON_DPAD_DOWN, "up": JOY_BUTTON_DPAD_UP,
	"left": JOY_BUTTON_DPAD_LEFT, "right": JOY_BUTTON_DPAD_RIGHT,
}
const BASE := Vector2(1920.0, 1080.0)

# A game that reports its end (same fakes as menu_return_test.gd).
const FAKE_SIM := "extends RefCounted\nvar status := \"running\"\nvar failure := \"\"\nvar over := false\nfunc match_over(): return over\nfunc online_status(): return status\nfunc failure_message(): return failure\nfunc write_report_on_exit():\n\treturn {\"message\": \"\"}\n"
const FAKE_GAME := "extends Node\nvar keys_enabled := true\n"

var failures := 0
## screen id -> mode -> short text of the table.
var cells := {}
## Lines printed under the table: what the walk found that is not a failure.
var notes: Array[String] = []
## screen id -> the names of the controls to activate, from the root (a "" step is "any key" on the
## root screen). Discovered by pressing the buttons, never written down.
var paths := {}
var _mouse_pos := Vector2(5.0, 5.0)


func _init() -> void:
	await process_frame
	# A 16:9 window that is not the base size: the mouse positions go through its scale. (The
	# headless default is 64 x 64, which would stretch the interface to a square.)
	root.size = Vector2i(1152, 648)
	await process_frame
	_check(root.get_visible_rect().size == BASE, "the test window shows the 1920 x 1080 base (%s)" % root.get_visible_rect().size)
	await _discover()
	for id in MenuScreens.LIST:
		cells[id] = {}
		_check(paths.has(id) or id in [&"in_game", &"game_over", &"result", &"quit_confirm", &"quit_game"],
				"screen %s is reachable from the root through its buttons (or is a game screen)" % id)
	for id in MenuScreens.LIST:
		for mode in MODES:
			await _screen_in_mode(id, mode)
	_print_table()
	if failures == 0:
		print("menu traversal ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


func _note(text: String) -> void:
	if not notes.has(text):
		notes.append(text)


# --- real events ---

func _send(event: InputEvent) -> void:
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func _key(code: Key, shift := false) -> void:
	for down in [true, false]:
		var e := InputEventKey.new()
		e.keycode = code
		e.physical_keycode = code
		e.shift_pressed = shift
		e.pressed = down
		_send(e)
	await process_frame


func _pad(button: JoyButton) -> void:
	for down in [true, false]:
		var e := InputEventJoypadButton.new()
		e.button_index = button
		e.pressed = down
		_send(e)
	await process_frame


func _stick(dir: String) -> void:
	var e := InputEventJoypadMotion.new()
	match dir:
		"down", "up":
			e.axis = JOY_AXIS_LEFT_Y
		_:
			e.axis = JOY_AXIS_LEFT_X
	e.axis_value = 1.0 if dir in ["down", "right"] else -1.0
	_send(e)
	await process_frame
	e = InputEventJoypadMotion.new()
	e.axis = JOY_AXIS_LEFT_Y if dir in ["down", "up"] else JOY_AXIS_LEFT_X
	e.axis_value = 0.0
	_send(e)
	await process_frame


## Window pixels of a point of the 1920 x 1080 interface (the window may be any size: the event
## is given back to the controls through the inverse of this transform).
func _to_window(p: Vector2) -> Vector2:
	return root.get_final_transform() * p


func _mouse_move(to: Vector2) -> void:
	var e := InputEventMouseMotion.new()
	e.position = _to_window(to)
	e.global_position = e.position
	e.relative = (to - _mouse_pos) * root.get_final_transform().get_scale()
	_mouse_pos = to
	_send(e)
	await process_frame


func _click(to: Vector2, button := MOUSE_BUTTON_LEFT) -> void:
	await _mouse_move(to)
	for down in [true, false]:
		var e := InputEventMouseButton.new()
		e.position = _to_window(to)
		e.global_position = e.position
		e.button_index = button
		e.pressed = down
		e.button_mask = (1 << (button - 1)) if down else 0
		_send(e)
	await process_frame


func _repeat(dir: String, count: int) -> Array:
	var out: Array = []
	for k in count:
		out.append(dir)
	return out


func _frames(count: int) -> void:
	for i in count:
		await process_frame


## One move of focus, in a mode ("mouse" has none: its walk is the hover).
func _nav(mode: String, dir: String) -> void:
	if mode == "gamepad":
		await _pad(PADS[dir])
	else:
		await _key(KEYS[dir])


func _cancel(mode: String) -> void:
	if mode == "gamepad":
		await _pad(JOY_BUTTON_B)
	else:
		await _key(KEY_ESCAPE)


func _activate(mode: String, ctrl: Control) -> void:
	match mode:
		"gamepad":
			await _pad(JOY_BUTTON_A)
		"keyboard":
			await _key(KEY_ENTER)
		_:
			await _click(ctrl.get_global_rect().get_center())
	await process_frame


# --- menus and contexts ---

func _open_menu() -> Node:
	var menu := MenuRootScene.instantiate()
	# The "yes, quit" button is clicked like any other: it must not close the test.
	menu.quit_call = func(): pass
	root.add_child(menu)
	await process_frame
	return menu


func _close(menu: Node) -> void:
	root.remove_child(menu)
	menu.free()
	# A few frames: the game scene's nodes leave before the next context.
	await _frames(6)


func _ids(menu: Node) -> Array:
	return menu.stack().ids()


func _focus() -> Control:
	return root.gui_get_focus_owner()


## The control a step names on the top screen ("" is the screen itself: any key).
func _step_control(menu: Node, step: String) -> Control:
	var top: Control = menu.stack().top()
	return top if step.is_empty() else top.get_node_or_null(step) as Control


## Replays `count` steps of a path with the keyboard (setup only: what is tested is done in a mode).
func _replay(menu: Node, steps: Array, count: int) -> void:
	for i in count:
		var ctrl := _step_control(menu, steps[i])
		if ctrl == null:
			_check(false, "path step %s exists" % steps[i])
			return
		ctrl.grab_focus()
		await process_frame
		await _key(KEY_ENTER)


## The interactive controls of a screen, whatever their focus mode (a button made unfocusable
## must show up as a failure, not disappear from the list).
func _interactive(screen: Control) -> Array[Control]:
	var out: Array[Control] = []
	_gather(screen, out)
	return out


func _gather(node: Node, out: Array[Control]) -> void:
	if node is Control and node.is_visible_in_tree():
		var kind: bool = node is BaseButton or node is LineEdit or node is TextEdit or node is Range \
				or node is ItemList or node is Tree
		var off: bool = (node is BaseButton and node.disabled) \
				or ((node is LineEdit or node is TextEdit) and not node.editable)
		if kind and not off:
			out.append(node)
	for child in node.get_children():
		_gather(child, out)


## Presses every button of every screen, from the root, to learn which button opens which screen.
## Breadth first; each press is made on a fresh menu replayed from the root. Buttons of
## Launch.GROUP are not pressed.
func _discover() -> void:
	paths[MenuScreens.ROOT] = []
	var queue: Array = [[]]
	while not queue.is_empty():
		var path: Array = queue.pop_front()
		var menu := await _open_menu()
		await _replay(menu, path, path.size())
		var top: Control = menu.stack().top()
		var steps: Array[String] = []
		var buttons := _interactive(top)
		if buttons.is_empty():
			steps.append("")
		for b in buttons:
			if b is BaseButton and not b.is_in_group(Launch.GROUP):
				steps.append(String(top.get_path_to(b)))
		var depth: int = menu.stack().depth()
		await _close(menu)
		for step in steps:
			var again := await _open_menu()
			await _replay(again, path, path.size())
			var ctrl := _step_control(again, step)
			ctrl.grab_focus()
			await process_frame
			await _key(KEY_ENTER)
			if again.stack().depth() == depth + 1:
				var child: StringName = again.stack().ids()[-1]
				if not paths.has(child):
					paths[child] = path + [step]
					queue.append(path + [step])
			await _close(again)


## A running context for `id`: {id, menu, screen, origin, before} or {} if it could not be built.
## `origin` is the control that had the focus on the screen below, which must get it back.
func _context(id: StringName, mode: String) -> Dictionary:
	var menu: Node
	var origin: Control = null
	if id == &"quit_game":
		menu = await _open_menu()
		origin = _focus()
		if mode == "mouse":
			await _click(Vector2(1900.0, 540.0), MOUSE_BUTTON_RIGHT)
		else:
			await _cancel(mode)
	elif id == &"quit_confirm":
		# Over the in-game menu: its "leave" button asks first.
		var below := await _context(&"in_game", mode)
		if below.is_empty():
			return {}
		menu = below["menu"]
		await process_frame
		var leave: Control = below["screen"].get_node("List/Leave")
		leave.grab_focus()
		await process_frame
		origin = _focus()
		await _activate(mode, leave)
	elif id == &"in_game":
		menu = await _open_menu()
		var to_launch: Array = paths.get(&"launch", [])
		await _replay(menu, to_launch, to_launch.size())
		var sandbox: Control = menu.stack().top().get_node_or_null("List/Sandbox")
		if sandbox == null:
			_check(false, "the launch screen has a Sandbox entry to open in_game")
			await _close(menu)
			return {}
		sandbox.grab_focus()
		await process_frame
		await _key(KEY_ENTER)
		menu.finish_transitions()
		await _frames(3)
		if menu.game == null:
			_check(false, "the sandbox started for in_game")
			await _close(menu)
			return {}
		if mode == "gamepad":
			await _pad(JOY_BUTTON_START)
		else:
			await _key(KEY_ESCAPE)
	elif id == &"game_over":
		menu = await _open_menu()
		var fake_game: Node = _script(FAKE_GAME)
		var fake_sim: Object = _script(FAKE_SIM)
		menu.get_node("GameHost").add_child(fake_game)
		menu.stack().reset()
		menu.game = fake_game
		menu.sim = fake_sim
		fake_sim.status = "disconnected"
		await _frames(3)
	elif id == &"result":
		menu = await _open_menu()
		var fake_game: Node = _script(FAKE_GAME)
		var fake_sim: Object = _script(FAKE_SIM)
		menu.get_node("GameHost").add_child(fake_game)
		menu.stack().reset()
		menu.game = fake_game
		menu.sim = fake_sim
		menu.result_delay = 0.0
		fake_sim.status = "offline"
		fake_sim.over = true
		await _frames(3)
		if menu.stack().top() != null:
			menu.stack().top().set("guard", 0.0)  # menu_result_test.gd covers the guard
	else:
		if not paths.has(id):
			return {}
		var path: Array = paths[id]
		menu = await _open_menu()
		if not path.is_empty():
			await _replay(menu, path, path.size() - 1)
			var last := _step_control(menu, path[-1])
			last.grab_focus()
			await process_frame
			origin = _focus()
			await _activate(mode, last)
	if _ids(menu).is_empty() or _ids(menu)[-1] != id:
		_check(false, "%s/%s: the context opens the screen (stack %s)" % [id, mode, _ids(menu)])
		await _close(menu)
		return {}
	menu.finish_transitions()
	await process_frame  # the containers lay their children out on the next frame
	return {"id": id, "menu": menu, "screen": menu.stack().top(), "origin": origin, "before": _ids(menu).duplicate()}


func _script(source: String) -> Object:
	var script := GDScript.new()
	script.source_code = source
	script.reload()
	return script.new()


# --- one screen, one mode ---

func _screen_in_mode(id: StringName, mode: String) -> void:
	var ctx := await _context(id, mode)
	var label := "%s/%s" % [id, mode]
	if ctx.is_empty():
		cells[id][mode] = "NOT OPENED"
		_check(false, "%s: could not be opened" % label)
		return
	var menu: Node = ctx["menu"]
	var screen: Control = ctx["screen"]
	var controls: Array[Control] = _interactive(screen)
	var own := not controls.is_empty()
	if not own:
		controls = [screen]  # a screen without a control holds the focus itself
	# (a) the initial focus exists and is visible (criterion 4)
	var focus := _focus()
	_check(focus != null and (focus == screen or screen.is_ancestor_of(focus)), "%s: the initial focus is on the screen" % label)
	if focus != null:
		_check(focus.is_visible_in_tree() and MenuScreen.can_focus(focus), "%s: the initial focus is visible and active" % label)
		var rect := focus.get_global_rect()
		_check(rect.size.x > 0.0 and rect.size.y > 0.0 and root.get_visible_rect().encloses(rect),
				"%s: the initial focus is drawn inside the window (visible area)" % label)
	for c in controls:
		_check(c.focus_mode == Control.FOCUS_ALL, "%s: %s can take the focus" % [label, screen.get_path_to(c)])
	var reached := 0
	var extra := ""
	var field_paths: Array[NodePath] = []
	for c in controls:
		if c is LineEdit and own:
			field_paths.append(screen.get_path_to(c))
	var control_paths: Array[NodePath] = []
	var button_paths: Array[NodePath] = []
	for c in controls:
		control_paths.append(screen.get_path_to(c))
	if mode == "mouse":
		reached = await _hover_all(label, controls)
	elif own:
		reached = await _walk(label, mode, controls)
	else:
		reached = 1 if _focus() == screen else 0
	# (f) the help bar
	_check_bar(label, mode, menu, screen)
	for c in controls:
		if c is BaseButton and not c.is_in_group(Launch.GROUP):
			button_paths.append(screen.get_path_to(c))
	# (d) back, from where the walk left the focus
	extra = await _back(label, mode, ctx)
	cells[id][mode] = "%d/%d%s" % [reached, controls.size(), extra]
	_check(reached == controls.size(), "%s: every control is reached (%d of %d)" % [label, reached, controls.size()])
	if is_instance_valid(menu) and menu.is_inside_tree():
		await _close(menu)
	# More contexts: back from each text field, back by the mouse.
	if mode != "mouse":
		for field_path in field_paths:
			await _back_from_field(label, mode, id, field_path)
	else:
		await _mouse_back(label, id, button_paths)
	if id == &"in_game" and mode == "gamepad":
		await _start_closes(label)


## Walks the focus with the keys or the pad. Returns the number of controls reached.
func _walk(label: String, mode: String, controls: Array[Control]) -> int:
	var start := _focus()
	var paths_from: Dictionary = {start: []}
	var order: Array[Control] = [start]
	var moved_off: Dictionary = {}
	# One long press of "down" first: each control once, no loop before all were reached.
	# The loop of "down" holds the list of the screen: a control of MenuStack.OUTSIDE_LIST (the
	# language flag) is beside it, reached by the other directions (the whole walk below).
	var listed := controls.filter(func(c: Control) -> bool: return not c.is_in_group(MenuStack.OUTSIDE_LIST))
	var chain: Array[Control] = [start]
	for i in controls.size() + 2:
		await _nav(mode, "down")
		var f := _focus()
		if f == chain[-1]:
			break
		if chain.has(f):
			_check(MenuStack.WRAP_FOCUS and chain.size() == listed.size()
					and listed.all(func(c: Control) -> bool: return chain.has(c)),
					"%s: down came back to %s before every control was reached" % [label, f.name])
			break
		chain.append(f)
	_check(MenuStack.WRAP_FOCUS or _focus() == chain[-1], "%s: the last control does not wrap (WRAP_FOCUS is false)" % label)
	for i in chain.size():
		if not paths_from.has(chain[i]):
			paths_from[chain[i]] = _repeat("down", i)
			order.append(chain[i])
	if mode == "gamepad":
		# The left stick makes the same chain as the D-pad.
		start.grab_focus()
		await process_frame
		var by_stick: Array[Control] = [start]
		for i in controls.size() + 1:
			await _stick("down")
			if _focus() == by_stick[-1] or by_stick.has(_focus()):
				break  # stopped at the end, or wrapped to the first
			by_stick.append(_focus())
		_check(by_stick == chain, "%s: the left stick walks the same chain as the D-pad" % label)
		await _stick("up")
		await _stick("up")
	# Then the other directions, from every control reached, until nothing new shows up.
	var cursor := 0
	while cursor < order.size():
		var node := order[cursor]
		cursor += 1
		for dir in DIRS:
			start.grab_focus()
			await process_frame
			for step in paths_from[node]:
				await _nav(mode, step)
			if _focus() != node:
				continue  # the path did not bring us back (a one-way move): skip this node
			await _nav(mode, dir)
			var f := _focus()
			if f != node and f != null:
				moved_off[node] = true
				if not paths_from.has(f):
					paths_from[f] = paths_from[node] + [dir]
					order.append(f)
	var reached := 0
	for c in controls:
		if paths_from.has(c):
			reached += 1
	# (c) nothing traps the focus: from every control some key leads somewhere else.
	if controls.size() > 1:
		for c in controls:
			if paths_from.has(c) and not moved_off.has(c):
				_check(false, "%s: the focus is trapped on %s (no direction leaves it)" % [label, c.name])
	# Tab, where the project keeps Godot's own ui_focus_next.
	if mode == "keyboard" and controls.size() > 1:
		start.grab_focus()
		await process_frame
		var seen: Array[Control] = [start]
		for k in controls.size() - 1:
			await _key(KEY_TAB)
			seen.append(_focus())
		var unique := true
		for c in controls:
			unique = unique and seen.count(c) == 1
		_check(unique, "%s: Tab reaches every control once in %d presses" % [label, controls.size() - 1])
		var last: Control = seen[-1]
		await _key(KEY_TAB)
		_check(_focus() == (start if MenuStack.WRAP_FOCUS else last),
				"%s: Tab at the last control follows WRAP_FOCUS (%s)" % [label, MenuStack.WRAP_FOCUS])
		last.grab_focus()
		await process_frame
		for k in controls.size() - 1:
			await _key(KEY_TAB, true)
		_check(_focus() == start, "%s: Shift+Tab walks back to the first control in %d presses" % [label, controls.size() - 1])
		await _key(KEY_TAB, true)
		_check(_focus() == (last if MenuStack.WRAP_FOCUS else start),
				"%s: Shift+Tab at the first control follows WRAP_FOCUS" % label)
	return reached


## The mouse reaches a control when the pointer over its centre is on it (hover).
func _hover_all(label: String, controls: Array[Control]) -> int:
	var reached := 0
	var focused := 0
	for c in controls:
		await _mouse_move(c.get_global_rect().get_center())
		if root.gui_get_hovered_control() == c:
			reached += 1
		if _focus() == c:
			focused += 1
	_check(focused == controls.size(), "%s: the hover selects every control (%d of %d)" % [label, focused, controls.size()])
	return reached


## (f) The bar shows the names of the last device, and only them.
func _check_bar(label: String, mode: String, menu: Node, screen: Control) -> void:
	var bar: Node = menu.ui_root().get_node("HelpBar")
	var device := "gamepad" if mode == "gamepad" else "keyboard"
	var expected: Array = []
	for action in screen.help_actions():
		var glyph = HelpBar.ACTIONS[action][device]
		if glyph != null:
			expected.append(menu.tr(glyph["name"]))
	var shown: Array = []
	for pair in bar.shown:
		shown.append(pair[0])
	_check(shown == expected, "%s: the help bar shows %s (%s)" % [label, expected, shown])
	_check(bar.visible == not expected.is_empty(), "%s: the bar is visible only with something to show" % label)
	if mode == "mouse" and not expected.is_empty():
		_note("with the mouse the help bar shows the keyboard names (%s): the mouse has no name of its own" % ", ".join(expected))


## (d) Back in a mode. Returns the text added to the table cell.
func _back(label: String, mode: String, ctx: Dictionary) -> String:
	var id: StringName = ctx["id"]
	var menu: Node = ctx["menu"]
	var screen: Control = ctx["screen"]
	var before: Array = ctx["before"]
	if mode == "mouse":
		return ""
	if id == MenuScreens.ROOT:
		await _cancel(mode)
		_check(_ids(menu) == [MenuScreens.ROOT, &"quit_game"], "%s: back on the root asks to quit (%s)" % [label, _ids(menu)])
		return ""
	await _cancel(mode)
	await process_frame
	var closed: bool = not is_instance_valid(screen) or not screen.is_inside_tree()
	_check(closed, "%s: back closes the screen" % label)
	_check_after_back(label, ctx)
	# Again, down to the root: no more presses than the depth, and nothing more on the root.
	var presses := 1
	if id not in [&"in_game", &"game_over", &"result", &"quit_confirm"]:
		while _ids(menu).size() > 1 and presses <= before.size():
			await _cancel(mode)
			presses += 1
		_check(_ids(menu) == [MenuScreens.ROOT] and presses == before.size() - 1,
				"%s: the root is reached in %d presses (depth %d, stack %s)" % [label, presses, before.size(), _ids(menu)])
		await _cancel(mode)
		_check(_ids(menu) == [MenuScreens.ROOT, &"quit_game"], "%s: one more back asks to quit" % label)
	return ""


## What must be true once the screen of `ctx` closed: the stack below, and the focus back where it was.
func _check_after_back(label: String, ctx: Dictionary) -> void:
	var id: StringName = ctx["id"]
	var menu: Node = ctx["menu"]
	var before: Array = ctx["before"]
	match id:
		&"in_game":
			_check(_ids(menu).is_empty() and menu.game != null and menu.game.keys_enabled,
					"%s: closing returns to the running game, which gets its keys back" % label)
		&"game_over":
			_check(_ids(menu) == [MenuScreens.ROOT] and menu.game == null,
					"%s: leaving goes to the root screen (stack %s)" % [label, _ids(menu)])
			_check(_focus() != null and menu.stack().top().is_ancestor_of(_focus()) or _focus() == menu.stack().top(),
					"%s: the root screen has the focus" % label)
		&"result":
			_check(_ids(menu) == [MenuScreens.ROOT, &"main_menu"] and menu.game == null,
					"%s: leaving goes to the main menu (stack %s)" % [label, _ids(menu)])
			_check(_focus() != null and menu.stack().top().is_ancestor_of(_focus()),
					"%s: the main menu has the focus" % label)
		_:
			_check(_ids(menu) == before.slice(0, before.size() - 1), "%s: the screen below is back (stack %s)" % [label, _ids(menu)])
			var origin: Control = ctx["origin"]
			if origin != null:
				_check(is_instance_valid(origin) and _focus() == origin and origin.is_visible_in_tree(),
						"%s: the focus is back on the control it left (%s)" % [label, origin.name if is_instance_valid(origin) else "freed"])


## Back with the focus in a text field, in a mode: the field must let go.
func _back_from_field(label: String, mode: String, id: StringName, field_path: NodePath) -> void:
	var ctx := await _context(id, mode)
	if ctx.is_empty():
		return
	var field: Control = ctx["screen"].get_node(field_path)
	field.grab_focus()
	await process_frame
	var text := "%s: back from the field %s" % [label, field.name]
	await _cancel(mode)
	await process_frame
	_check(not is_instance_valid(ctx["screen"]) or not ctx["screen"].is_inside_tree(), text + " closes the screen")
	_check_after_back(text, ctx)
	await _close(ctx["menu"])


## In the pad mode: Start closes the in-game menu as well.
func _start_closes(label: String) -> void:
	var ctx := await _context(&"in_game", "gamepad")
	if ctx.is_empty():
		return
	await _pad(JOY_BUTTON_START)
	await process_frame
	_check_after_back(label + " (Start)", ctx)
	await _close(ctx["menu"])


## The mouse way back: each button that is not a launch is clicked on a fresh screen; a right click
## too. Every screen but the root must close with the right click (the root is never left by it).
func _mouse_back(label: String, id: StringName, button_paths: Array[NodePath]) -> void:
	if id == MenuScreens.ROOT:
		var root_ctx := await _context(id, "mouse")
		if not root_ctx.is_empty():
			await _click(Vector2(1900.0, 540.0), MOUSE_BUTTON_RIGHT)
			await _frames(2)
			var ids := _ids(root_ctx["menu"])
			_check(ids == [MenuScreens.ROOT, &"quit_game"], "%s: a right click on the root asks to quit (%s)" % [label, ids])
			await _close(root_ctx["menu"])
		return
	var ways: Array[String] = []
	for path in button_paths:
		var ctx := await _context(id, "mouse")
		if ctx.is_empty():
			continue
		var button: Control = ctx["screen"].get_node(path)
		var button_name: StringName = button.name
		await _click(button.get_global_rect().get_center())
		await _frames(2)
		var left: bool = not is_instance_valid(ctx["screen"]) or not ctx["screen"].is_inside_tree()
		if left:
			ways.append(String(button_name))
			# "ChangeGame" is not a way back: it leads to the launch screen (menu_result_test.gd).
			if button_name not in [&"Quit", &"ChangeGame"] and (id != &"game_over" or button_name != &"Leave"):
				_check_after_back("%s: click on %s" % [label, button_name], ctx)
		await _close(ctx["menu"])
	var ctx := await _context(id, "mouse")
	if not ctx.is_empty():
		await _click(Vector2(1900.0, 540.0), MOUSE_BUTTON_RIGHT)
		await _frames(2)
		var closed: bool = not is_instance_valid(ctx["screen"]) or not ctx["screen"].is_inside_tree()
		_check(closed, "%s: a right click closes the screen" % label)
		if closed:
			ways.append("right click")
			_check_after_back("%s: right click" % label, ctx)
		await _close(ctx["menu"])
	# A click in the void does nothing (criterion 9; the root screen is any-key, so it is skipped).
	var void_ctx := await _context(id, "mouse")
	if not void_ctx.is_empty():
		await _click(Vector2(1900.0, 20.0))
		await _frames(2)
		_check(is_instance_valid(void_ctx["screen"]) and void_ctx["screen"].is_inside_tree() and _ids(void_ctx["menu"]) == void_ctx["before"],
				"%s: a click in the void does nothing" % label)
		await _close(void_ctx["menu"])
	_check(not ways.is_empty(), "%s: there is a way back with the mouse alone" % label)
	cells[id]["mouse"] += " back:" + "+".join(ways)


func _print_table() -> void:
	print("")
	print("screen x mode -> controls reached / controls (mouse: reached by hover)")
	print("%-12s | %-12s | %-12s | %s" % ["screen", "gamepad", "keyboard", "mouse"])
	for id in MenuScreens.LIST:
		print("%-12s | %-12s | %-12s | %s" % [id, cells[id].get("gamepad", "-"), cells[id].get("keyboard", "-"), cells[id].get("mouse", "-")])
	for note in notes:
		print("note: ", note)

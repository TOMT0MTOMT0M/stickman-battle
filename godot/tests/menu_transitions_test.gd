extends SceneTree
## Transitions of the menus (spec 008, criterion 45): the slide between screens (12 steps) and the
## fade to black into a game (18 steps). No display and no real clock: the test gives the
## transitions its own time.
## Run: godot --headless --path godot --script res://tests/menu_transitions_test.gd

const Launch := preload("res://launch.gd")
const MenuScreens := preload("res://menus/menu_screens.gd")
const MenuRootScene := preload("res://menus/menu_root.tscn")
const Transitions := preload("res://menus/menu_transitions.gd")

var failures := 0
var sections_done := 0
## The time of the transitions, in microseconds, and the start of the one being measured.
var _now := 1_000_000
var _from := 0


func _init() -> void:
	await process_frame
	await _durations_and_end_position()
	await _presses_during_a_slide()
	await _chained_screens()
	await _long_frame_and_time_scale()
	await _over_a_game()
	await _fade_into_a_game()
	await _fade_from_the_launch_screen()
	await _refusal_without_fade()
	await _decor_reaches_the_window_edges()
	# A script error ends a coroutine silently: every part counts itself when it reaches its end.
	_check(sections_done == 9, "every part of the test ran to its end (%d of 9)" % sections_done)
	if failures == 0:
		print("menu transitions ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


# --- helpers ---

func _open_menu() -> Node:
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	menu.transitions().clock = func() -> int: return _now
	return menu


func _close(menu: Node) -> void:
	root.remove_child(menu)
	menu.free()
	for i in 3:
		await process_frame


## The next time the transitions read is the start of what is measured.
func _mark() -> void:
	_from = _now


## Time `step` display steps after the mark, then one update.
func _at(menu: Node, step: int) -> void:
	_now = _from + step * 1_000_000 / 60
	menu.transitions().tick()


func _key(code: Key) -> void:
	for down in [true, false]:
		var e := InputEventKey.new()
		e.keycode = code
		e.physical_keycode = code
		e.pressed = down
		Input.parse_input_event(e)
		Input.flush_buffered_events()


func _click(at: Vector2) -> void:
	for down in [true, false]:
		var e := InputEventMouseButton.new()
		e.position = root.get_final_transform() * at
		e.global_position = e.position
		e.button_index = MOUSE_BUTTON_LEFT
		e.pressed = down
		e.button_mask = 1 if down else 0
		Input.parse_input_event(e)
		Input.flush_buffered_events()


func _focus() -> Control:
	return root.gui_get_focus_owner()


func _at_its_place(screen: Control) -> bool:
	return screen.offset_left == 0.0 and screen.offset_right == 0.0 and screen.position == Vector2.ZERO


# --- the slide ---

func _durations_and_end_position() -> void:
	var menu := await _open_menu()
	_check(Transitions.SLIDE_STEPS == 12 and Transitions.FADE_STEPS == 18, "12 and 18 steps")
	_check(Transitions.SLIDE_US == 200_000 and Transitions.FADE_US == 300_000, "0.2 s and 0.3 s")
	_check(_at_its_place(menu.stack().top()), "the first screen does not slide")

	_mark()
	var screen: Control = menu.push(&"main_menu")
	_check(screen.offset_left == Transitions.SLIDE_DISTANCE, "an opening screen starts on the right (%s)" % screen.offset_left)
	_check(_focus() == screen.initial_focus(), "the focus is there at the press")
	var last := screen.offset_left
	for step in range(1, Transitions.SLIDE_STEPS):
		_at(menu, step)
		_check(screen.offset_left > 0.0 and screen.offset_left < last, "step %d: moving left (%s)" % [step, screen.offset_left])
		_check(screen.size == menu.ui_root().size, "step %d: the size never changes" % step)
		last = screen.offset_left
	_at(menu, Transitions.SLIDE_STEPS)
	_check(_at_its_place(screen), "step 12: exactly at its place (%s)" % screen.position)

	# Back: the screen below comes from the left, the closed one is gone at once.
	var sub: Control = menu.push(&"coming_soon", {"section": "MAIN_SOLO"})
	_at(menu, 100)
	_mark()
	menu.pop()
	_check(not sub.is_inside_tree(), "back: the closed screen is gone at the press")
	_check(screen.visible and screen.offset_left == -Transitions.SLIDE_DISTANCE, "back: from the left (%s)" % screen.offset_left)
	_check(_focus() != null and screen.is_ancestor_of(_focus()), "back: the focus is on the screen below")
	_at(menu, 11)
	_check(screen.offset_left < 0.0, "back: still moving at step 11")
	_at(menu, 12)
	_check(_at_its_place(screen), "back: exactly at its place at step 12")
	await _close(menu)
	sections_done += 1


func _presses_during_a_slide() -> void:
	var menu := await _open_menu()
	_mark()
	var screen: Control = menu.push(&"main_menu")
	await process_frame  # the containers lay the list out
	_at(menu, 3)
	var first := _focus()
	_key(KEY_DOWN)
	_check(_focus() == screen.get_node("List").get_child(1) and first == screen.get_node("List").get_child(0),
			"one press moves the focus by one during a slide (%s)" % _focus())
	_key(KEY_UP)
	_key(KEY_ENTER)
	_check(menu.stack().ids() == [&"title", &"main_menu", &"launch"], "Enter acts at once, once (%s)" % [menu.stack().ids()])
	# Escape while that screen is still arriving: one screen closes.
	_key(KEY_ESCAPE)
	_check(menu.stack().ids() == [&"title", &"main_menu"], "back during an opening closes one screen (%s)" % [menu.stack().ids()])
	_check(_focus() == screen.get_node("List/Online"), "the focus is back on the entry left")

	# A click hits the button where it is drawn, not where it will be.
	_mark()
	menu.transitions().tick()
	_at(menu, 2)
	_check(screen.offset_left != 0.0, "the screen is still moving for the click")
	_click(screen.get_node("List/Options").get_global_rect().get_center())
	_check(menu.stack().ids() == [&"title", &"main_menu", &"options"], "a click during a slide hits the seen button (%s)" % [menu.stack().ids()])
	await _close(menu)
	sections_done += 1


func _chained_screens() -> void:
	var menu := await _open_menu()
	_mark()
	var main: Control = menu.push(&"main_menu")
	_at(menu, 5)
	_mark()
	var launch: Control = menu.push(&"launch")
	_check(_at_its_place(main) and not main.visible, "the covered screen is not left shifted")
	_check(launch.offset_left == Transitions.SLIDE_DISTANCE, "the new one starts its own slide")
	_at(menu, 5)
	_mark()
	menu.pop()
	_check(not launch.is_inside_tree(), "closed during its slide")
	_check(main.offset_left == -Transitions.SLIDE_DISTANCE, "and the one below slides back")
	_at(menu, 6)
	menu.push(&"launch")
	_check(_at_its_place(main), "reopened during the slide back: the screen below is at its place")
	menu.pop()
	_at(menu, 100)
	_check(_at_its_place(main) and main.visible, "at the end, the position of before")
	await _close(menu)
	sections_done += 1


func _long_frame_and_time_scale() -> void:
	var menu := await _open_menu()
	_mark()
	var screen: Control = menu.push(&"main_menu")
	_now += 10_000_000
	menu.transitions().tick()
	_check(_at_its_place(screen), "a very long frame ends the slide")

	Engine.time_scale = 0.0
	_mark()
	screen = menu.push(&"launch")
	_now = _from + Transitions.SLIDE_US
	# Not ticked by the test: the node's own frames read the clock.
	await process_frame
	await process_frame
	_check(_at_its_place(screen), "Engine.time_scale does not stop a slide")
	Engine.time_scale = 1.0
	await _close(menu)
	sections_done += 1


## The in-game menu opens and closes without sliding; its pages slide, their veil stays still.
func _over_a_game() -> void:
	var menu := await _open_menu()
	var display := SimDisplay.new()
	menu.start_game(display, Launch.sandbox(display, 0))
	display = null
	await process_frame
	_key(KEY_ESCAPE)
	_check(menu.stack().ids() == [&"in_game"] and _at_its_place(menu.stack().top()), "the in-game menu opens in place")
	_mark()
	var options: Control = menu.push(&"options")
	var veil: Control = options.get_node("Veil")
	_at(menu, 4)
	_check(options.offset_left > 0.0, "a page of the in-game menu slides")
	_check(veil.get_global_rect().position.x == menu.ui_root().get_global_rect().position.x,
			"its veil stays over the game (%s)" % veil.get_global_rect().position.x)
	_at(menu, 12)
	_check(_at_its_place(options) and veil.offset_left == 0.0, "page and veil at their place")
	menu.pop()
	_key(KEY_ESCAPE)
	_check(menu.stack().is_empty(), "the in-game menu closes at once")
	await _close(menu)
	sections_done += 1


# --- the fade ---

func _fade_into_a_game() -> void:
	var menu := await _open_menu()
	menu.push(&"launch")
	var black: ColorRect = menu.transitions().get_node("Black")
	_check(not black.visible, "no black on the menus")
	var display := SimDisplay.new()
	_mark()
	menu.launch_game(display, Launch.sandbox(display, 0))
	_check(menu.is_entering_game() and black.visible and black.modulate.a == 0.0, "the fade starts clear")
	var alpha := 0.0
	for step in range(1, Transitions.FADE_STEPS):
		_at(menu, step)
		await process_frame
		_check(black.modulate.a > alpha and black.modulate.a < 1.0, "step %d: darker (%s)" % [step, black.modulate.a])
		_check(menu.game == null and display.step_count() == 0, "step %d: no game step before black" % step)
		alpha = black.modulate.a
	_at(menu, Transitions.FADE_STEPS)
	_check(black.modulate.a == 1.0 and menu.game == null, "step 18: full black, the game not yet shown")
	_check(display.step_count() == 0, "no step played behind the black")
	await process_frame
	await process_frame
	_check(menu.game != null and not black.visible and not menu.is_entering_game(), "then the game, at once")
	_check(menu.sim == display and menu.stack().is_empty(), "the launched display is the one played")
	await _close(menu)

	# A very long frame, with the time scale at zero: black, then the game on the next frame.
	menu = await _open_menu()
	display = SimDisplay.new()
	Engine.time_scale = 0.0
	menu.launch_game(display, Launch.sandbox(display, 0))
	_now += 10_000_000
	menu.transitions().tick()
	_check(menu.transitions().get_node("Black").modulate.a == 1.0 and menu.game == null, "long frame: black first")
	await process_frame
	await process_frame
	_check(menu.game != null, "long frame: the fade is not stuck")
	Engine.time_scale = 1.0
	await _close(menu)
	sections_done += 1


## Enter hammered on the launch screen: one game, and no menu press reaches it.
func _fade_from_the_launch_screen() -> void:
	var menu := await _open_menu()
	menu.push(&"main_menu")
	menu.push(&"launch")
	await process_frame
	menu.stack().top().get_node("List/Sandbox").grab_focus()
	_mark()
	_key(KEY_ENTER)
	_check(menu.is_entering_game() and menu.game == null, "Enter starts the fade, not yet the game")
	var ids: Array = menu.stack().ids()
	var screen: Control = menu.stack().top()
	for step in [2, 6, 10, 17]:
		_at(menu, step)
		_key(KEY_ENTER)
		_key(KEY_ESCAPE)
		_key(KEY_DOWN)
		_click(screen.get_node("List/Sandbox").get_global_rect().get_center())
		screen.get_node("List/Sandbox").pressed.emit()
		await process_frame
	_check(menu.stack().ids() == ids and menu.game == null and menu.is_entering_game(),
			"presses during the fade do nothing (%s)" % [menu.stack().ids()])
	_at(menu, Transitions.FADE_STEPS)
	await process_frame
	await process_frame
	_check(menu.game != null and menu.stack().is_empty(), "one game, no screen")
	_check(menu.get_node("GameHost").get_child_count() == 1 and menu.sim.game_id() == 0,
			"launched once, the entry pressed first")
	var held: Dictionary = menu.game.get_node("InputReader").take_step()
	_check(not held["jump_pressed"] and not held["jump_held"] and held["h"] == 0 and held["v"] == 0,
			"no menu press leaks into the game (%s)" % held)
	await _close(menu)
	sections_done += 1


func _refusal_without_fade() -> void:
	var menu := await _open_menu()
	var screen: Control = menu.push(&"launch")
	await process_frame
	var button: Control = screen.get_node("List/Sandbox")
	var started: bool = screen._try_launch(func(_sim): return {"ok": false, "message": "no"}, button)
	_check(not started and not menu.is_entering_game(), "a refusal starts no fade")
	_check(not menu.transitions().get_node("Black").visible and menu.game == null, "a refusal shows no black")
	_check(screen.get_node("Message").visible and _focus() == button, "its message and the focus, as before")
	await _close(menu)
	sections_done += 1


# --- the decor of the main menu ---

## The floor reaches the right and bottom edges of the real window, the step its right edge, at
## rest and at both ends of the two slides. The window sizes of the criteria: 16:9, 16:10 (bands
## below) and 21:9 (bands on the sides).
func _decor_reaches_the_window_edges() -> void:
	var initial := root.size
	for entry in [[Vector2i(1920, 1080), Vector2(1920, 1080)], [Vector2i(1280, 800), Vector2(1920, 1200)],
			[Vector2i(2560, 1080), Vector2(2560, 1080)]]:
		root.size = entry[0]
		await process_frame
		_check(root.get_visible_rect().size == entry[1],
				"%s: the view is %s" % [entry[0], root.get_visible_rect().size])
		var menu := await _open_menu()
		_mark()
		var screen: Control = menu.push(&"main_menu")
		await process_frame
		for step in [0, 11, 12]:
			_at(menu, step)
			_check_decor(screen, "%s, opening, step %d" % [entry[0], step])
		menu.push(&"launch")
		_at(menu, 100)
		_mark()
		menu.pop()
		for step in [0, 11, 12]:
			_at(menu, step)
			_check_decor(screen, "%s, back, step %d" % [entry[0], step])
		await _close(menu)
	root.size = initial
	sections_done += 1


func _check_decor(screen: Control, what: String) -> void:
	var stage: Control = screen.get_node("Stage")
	var to_window := stage.get_global_transform_with_canvas()
	var window := root.get_visible_rect().end
	var floor_end: Vector2 = to_window * stage.floor_rect().end
	_check(floor_end.x >= window.x and floor_end.y >= window.y, "%s: the floor stops at %s" % [what, floor_end])
	var step_right := 0.0
	for point: Vector2 in stage.step_points():
		step_right = maxf(step_right, (to_window * point).x)
	_check(step_right >= window.x, "%s: the step stops at %s" % [what, step_right])
	# Only the decor bleeds: the platform starts where it did.
	_check(stage.floor_rect().position == Vector2(stage.PLATFORM_X, stage.FLOOR_Y), "%s: the platform moved" % what)

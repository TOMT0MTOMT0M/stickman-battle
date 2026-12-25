extends SceneTree
## Menu sounds: how many sounds each action asks (one per action, none when the code moves the
## focus). Counted through MenuRoot.sound_played, nothing is listened to. No display, no clock.
## Run: godot --headless --path godot --script res://tests/menu_sounds_test.gd

const MenuRootScene := preload("res://menus/menu_root.tscn")
const MenuStack := preload("res://menus/menu_stack.gd")

var failures := 0
var _heard := {&"move": 0, &"confirm": 0, &"back": 0, &"transition": 0, &"error": 0}
var _mouse := Vector2.ZERO


func _init() -> void:
	await process_frame
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	menu.sound_played.connect(func(s: StringName): _heard[s] += 1)
	_check(menu.get_node_or_null("Sound_move") is AudioStreamPlayer, "one player per sound under MenuRoot")
	_check((menu.get_node("Sound_move") as AudioStreamPlayer).stream is AudioStream, "the files are loaded")

	menu.push(&"main_menu")
	await process_frame
	_expect("opening a screen (the slide)", 0, 0, 0, 1)

	await _key(KEY_DOWN)
	_expect("arrow down", 1, 0, 0)
	for i in 3:
		await _key(KEY_DOWN)
	_reset()
	# At the end of the list the focus wraps (one move sound) or stays (none): MenuStack.WRAP_FOCUS.
	var wrap: bool = MenuStack.WRAP_FOCUS
	await _key(KEY_DOWN)
	_expect("arrow down at the end of the list", 1 if wrap else 0, 0, 0)
	await _back_to_the_last_entry(menu)
	await _key(KEY_DOWN, true)
	_expect("held key echo at the end of the list", 1 if wrap else 0, 0, 0)
	await _back_to_the_last_entry(menu)
	await _key(KEY_TAB)
	_expect("Tab at the end of the list", 1 if wrap else 0, 0, 0)
	await _back_to_the_last_entry(menu)
	await _key(KEY_UP)
	_expect("arrow up", 1, 0, 0)

	await _key(KEY_ENTER)
	_expect("validate that opens a screen", 0, 1, 0, 1)
	_check(menu.stack().ids() == [&"title", &"main_menu", &"coming_soon"], "the screen opened")

	await _key(KEY_ESCAPE)
	_expect("Escape closes a screen", 0, 0, 1, 1)
	_check(menu.stack().ids() == [&"title", &"main_menu"], "the screen closed")

	await _key(KEY_ENTER)
	_reset()
	await _click(Vector2(100, 100), MOUSE_BUTTON_RIGHT)
	_expect("right click closes a screen", 0, 0, 1, 1)
	_check(menu.stack().ids() == [&"title", &"main_menu"], "the right click went back")

	# Back on the title opens the quit question: a screen opens, the slide sound alone.
	menu.pop()
	await process_frame
	_reset()
	await _key(KEY_ESCAPE)
	_expect("Escape on the root screen", 0, 0, 0, 1)

	# A refused launch asks the soft buzz, once; a stack that fills or empties is silent.
	menu.refused()
	_check(_heard[&"error"] == 1, "a refusal makes one error sound: %d" % _heard[&"error"])
	_reset()
	menu.stack().reset()
	menu.push(&"title")
	_expect("emptying then filling the stack", 0, 0, 0)
	for sound in [&"error", &"transition"]:
		_check(menu.get_node_or_null("Sound_%s" % sound) is AudioStreamPlayer, "a player for %s" % sound)
		_check(menu.get_node("Sound_%s" % sound).stream is AudioStream, "%s is loaded" % sound)
		_check(menu.get_node("Sound_%s" % sound).bus == &"Effets", "%s is on the effects bus" % sound)

	if failures == 0:
		print("menu sounds ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


## Puts the focus back on the last entry by code (silent, like an opening screen), so the next
## step starts from the end of the list whatever WRAP_FOCUS does.
func _back_to_the_last_entry(menu: Node) -> void:
	menu.stack().top().get_node("List/Options").grab_focus()
	await process_frame
	_reset()


func _reset() -> void:
	for k in _heard:
		_heard[k] = 0


## The sounds heard since the last check, then a reset.
func _expect(what: String, move: int, confirm: int, back: int, transition := 0) -> void:
	_check(_heard[&"move"] == move and _heard[&"confirm"] == confirm and _heard[&"back"] == back \
			and _heard[&"transition"] == transition and _heard[&"error"] == 0,
			"%s: move %d, confirm %d, back %d, transition %d (wanted %d, %d, %d, %d)" % [what,
			_heard[&"move"], _heard[&"confirm"], _heard[&"back"], _heard[&"transition"], move,
			confirm, back, transition])
	_reset()


func _send(event: InputEvent) -> void:
	Input.parse_input_event(event)
	Input.flush_buffered_events()


func _key(code: Key, echo := false) -> void:
	for down in ([true] if echo else [true, false]):
		var e := InputEventKey.new()
		e.keycode = code
		e.physical_keycode = code
		e.pressed = down
		e.echo = echo
		_send(e)
	await process_frame


func _click(to: Vector2, button: MouseButton) -> void:
	for down in [true, false]:
		var e := InputEventMouseButton.new()
		e.position = to
		e.global_position = to
		e.button_index = button
		e.pressed = down
		e.button_mask = (1 << (button - 1)) if down else 0
		_send(e)
	await process_frame

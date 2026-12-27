extends Node
## Root of the menu interface (ADR 0018). Owns the stack. Everything is drawn on a CanvasLayer
## (layer 16: above the HUD, below the error screen) so the game camera cannot move the controls.

const MenuStack := preload("res://menus/menu_stack.gd")
const MenuScreens := preload("res://menus/menu_screens.gd")
const MenuText := preload("res://menus/menu_text.gd")
const InputSource := preload("res://menus/input_source.gd")
const MenuScreen := preload("res://menus/menu_screen.gd")
const HelpBar := preload("res://menus/menu_help_bar.gd")
const Touches := preload("res://touches.gd")
const Transitions := preload("res://menus/menu_transitions.gd")
const Launch := preload("res://launch.gd")

@onready var _stack: Node = $Stack
@onready var _ui_root: Control = $Layer/UiRoot
@onready var _background: Control = $Layer/Background
@onready var _game_host: Node = $GameHost

## Menu sounds (provisional files of art/elevenlabs). One player per sound, children of this node.
## A missing file means no sound and no error. Same names as in `sound_played`.
const SOUND_FILES := {
	&"move": "res://sons/menu_deplacement.wav",
	&"confirm": "res://sons/menu_valider.wav",
	&"back": "res://sons/menu_retour.wav",
	# The refusal of a launch (the bridge said no): a soft buzz, never a loud one.
	&"error": "res://sons/menu_erreur.wav",
	# One screen replaces another (a screen opens or closes while another stays under it).
	&"transition": "res://sons/menu_transition.wav",
}
## Bus of the menu sounds (default_bus_layout.tres).
const BUS_EFFECTS := &"Effets"
## Actions of the menus: an event of one of them belongs to the open in-game menu, even when it is
## also the key of Pause.
const MENU_ACTIONS := [&"ui_accept", &"ui_cancel", &"ui_up", &"ui_down", &"ui_left", &"ui_right",
		&"ui_focus_next", &"ui_focus_prev"]
## Screens that close on back while alone on the stack (the end prompts, the in-game menu).
const CLOSING_ALONE := [&"game_over", &"in_game", &"result"]
## The final states of `online_status` that are errors, not departures.
const FAILED := ["desynchronized", "failed"]
## Numbers of `SimDisplay.game_id` of the two games that have a result screen.
const GAME_SABRE := 1
const GAME_LAST_STAND := 2

## Emitted for every menu sound asked (also without a file): tests count them instead of listening.
signal sound_played(sound: StringName)

var _players := {}
## Number of screens on the stack after the last change, to tell a screen that opens or closes
## (transition) from the stack that empties or fills (a game starts or ends: silent).
var _depth := 0
## What the last real event of this frame was, so a focus change gets at most one sound: &"move"
## (navigation key or mouse hover), &"confirm", &"back", or &"" (the code moved the focus: silent).
## Cleared at the end of the frame.
var _cause := &""
## [gamepad, axis] of the triggers currently pulled (Pause on a trigger: one press per pull).
var _pulled := {}

const MainScene := preload("res://main.tscn")
const FlowScene := preload("res://flow.tscn")

## The scene of the running game (main.tscn, adopted) and its display; null without a game.
var game: Node = null
## Typed loosely on purpose: the end-of-game rule only needs `online_status`, `failure_message` and
## `write_report_on_exit`, so a test can give it a fake that returns each final state.
var sim = null
## What closes the program once the player confirmed (a test puts its own, to stay alive).
var quit_call := func(): get_tree().quit()
## The slide between screens and the fade into a game (menu_transitions.gd).
var _transitions: CanvasLayer
## The last device and the cursor (input_source.gd).
var _source: Node
## True once the end-of-game screen was opened for this game (it opens once).
var _ended := false
## The card of a panic is open: nothing replaces it.
var _panic_shown := false
## Seconds the end of a local match stays on screen alone before the result screen (a test
## shortens it).
var result_delay := 2.0
## Seconds the match has been over without any screen open.
var _over_for := 0.0
## Seconds "J2 left" stays on screen before the online screen (a test shortens it).
var left_delay := 3.0
## True while the result screen of an online match is open, and for how long it has said that a
## player left.
var _online_result := false
var _left_for := 0.0
## The screens above the title when the running game was launched: "change game" stacks them
## again. Empty when the game was not launched from a screen.
var _came_from: Array[StringName] = []
## The entry of the last of them that launched the game.
var _came_from_entry := NodePath()
## The course chosen on the Solo screen, kept between visits; 0: none yet.
var flow_course := 0
## True while several screens are stacked at once: no slide, no sound.
var _rebuilding := false


func _ready() -> void:
	MenuText.install()
	_ui_root.theme = preload("res://menus/menu_theme.gd").build()
	_stack.host = _ui_root
	_stack.menu = self
	_stack.changed.connect(_isolate_game)
	_stack.changed.connect(_on_stack_changed)
	# Events eaten by a key capture never reach `_is_pause_press`: what it remembers of the
	# triggers is read again whenever a screen opens or closes, and forgotten with an unplugged pad.
	_stack.changed.connect(_read_triggers)
	Input.joy_connection_changed.connect(_forget_pad)
	_setup_sounds()
	# Before `_setup_input`: InputSource stays the last child and sees every event first; this
	# layer comes right after it, ahead of the screens, to eat the events of a fade.
	_transitions = Transitions.new()
	add_child(_transitions)
	# The menu loop is the autoload's: it does not restart when a screen replaces another, nor
	# when the player comes back from a game (see Musique).
	_music_to(&"menu")
	_setup_input()
	_stack.push(MenuScreens.ROOT)


func _setup_sounds() -> void:
	for sound in SOUND_FILES:
		var player := AudioStreamPlayer.new()
		player.name = "Sound_%s" % sound
		player.bus = BUS_EFFECTS
		player.process_mode = Node.PROCESS_MODE_ALWAYS
		player.max_polyphony = 2
		var path: String = SOUND_FILES[sound]
		if ResourceLoader.exists(path):
			player.stream = load(path) as AudioStream
		add_child(player)
		_players[sound] = player
	get_viewport().gui_focus_changed.connect(_on_focus_changed)


## A launch was refused (the bridge's message is on the screen): the soft buzz, once.
func refused() -> void:
	_play(&"error")


## A screen opened or closed over another one still on the stack: the slide, and its sound.
## Filling an empty stack (the root screen, the in-game menu) and emptying it (a game starts,
## the in-game menu closes) show at once, in silence.
func _on_stack_changed() -> void:
	var depth: int = _stack.depth()
	if not _rebuilding and _depth >= 1 and depth >= 1 and depth != _depth:
		_play(&"transition")
		_transitions.slide_in(_stack.top(), depth > _depth)
	else:
		_transitions.finish_slide()
	_depth = depth


## Asks the music autoload for `track` (nothing if the project does not load it).
func _music_to(track: StringName) -> void:
	var music := get_node_or_null(^"/root/Musique")
	if music != null:
		music.play_track(track)


func _exit_tree() -> void:
	for player: AudioStreamPlayer in _players.values():
		player.stop()
	var viewport := get_viewport()
	if viewport != null and viewport.gui_focus_changed.is_connected(_on_focus_changed):
		viewport.gui_focus_changed.disconnect(_on_focus_changed)


## A menu sound on request: the options page plays one when the effects volume changes, so the
## player hears the new level. Same player, same signal as the others.
func play_sound(sound: StringName) -> void:
	_play(sound)


func _play(sound: StringName) -> void:
	sound_played.emit(sound)
	var player: AudioStreamPlayer = _players.get(sound)
	# Headless (tests, servers): no audio device, and a playback still running at exit is a leak.
	if player != null and player.stream != null and DisplayServer.get_name() != "headless":
		player.play()


## Only a focus change that follows a navigation event of this frame makes a sound: an opening
## screen (focus set by code), the end of a list (no change) and a held key that moves nothing
## stay silent.
func _on_focus_changed(_control: Control) -> void:
	if _cause == &"move":
		_play(&"move")


## Reads the event BEFORE the screens use it and decides the one sound of this action.
func _listen(event: InputEvent) -> void:
	if _stack.is_empty():
		return
	var cause := &""
	if event is InputEventMouseMotion:
		cause = &"move"
	elif event.is_action_pressed(&"ui_cancel", false):
		if _stack.depth() > 1 or _stack.ids()[0] in CLOSING_ALONE:
			cause = &"back"
	elif _stack.ids() == [&"in_game"] and _is_menu_key(event, false):
		cause = &"back"  # Start closes the in-game menu like Escape: same sound
	elif event.is_action_pressed(&"ui_accept", false):
		if _is_live_button(get_viewport().gui_get_focus_owner()):
			cause = &"confirm"
	elif event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		if _is_live_button(get_viewport().gui_get_hovered_control()):
			cause = &"confirm"
	else:
		for action in [&"ui_up", &"ui_down", &"ui_left", &"ui_right", &"ui_focus_next", &"ui_focus_prev"]:
			if event.is_action_pressed(action, true):
				cause = &"move"
	if cause == &"":
		return
	_cause = cause
	if cause != &"move":
		_play(cause)
	_clear_cause.call_deferred()


func _clear_cause() -> void:
	_cause = &""


static func _is_live_button(control: Control) -> bool:
	return control is BaseButton and not control.disabled and control.is_visible_in_tree()


## Gamepad bindings of the ui_* actions (once, only when the menus exist), the last-device source
## (the LAST child of this node, so it sees every event before the screens consume it) and the
## shared help bar.
func _setup_input() -> void:
	InputSource.bind_gamepad_actions()
	var source := InputSource.new()
	source.name = "InputSource"
	add_child(source)
	_source = source
	InputSource.bind_letter_keys()
	_stack.changed.connect(func(): source.menus_open = not _stack.is_empty())
	var bar := HelpBar.new()
	_ui_root.add_child(bar)
	bar.setup(_stack, source)


func push(id: StringName, params := {}) -> Control:
	return _stack.push(id, params)


func pop() -> bool:
	return _stack.pop()


## Closes the program (confirmed on the quit_game screen) the way closing the window does: every
## node gets the close request first (main.gd writes the report of an online game on it), which
## `SceneTree.quit` alone would not send.
func quit_game() -> void:
	get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)
	quit_call.call()


## The mouse over a control selects it, on every screen (Hugo, answer 56). Only a real motion does:
## a screen that opens or changes under a still (or hidden) cursor keeps its focus.
func _select_hovered() -> void:
	# A key or a button pressed since the motion, in the same frame: it has the last word.
	if _source.keys_last:
		return
	var hovered := get_viewport().gui_get_hovered_control()
	var top: Control = _stack.top()
	if top != null and hovered != null and top.is_ancestor_of(hovered) and MenuScreen.can_focus(hovered):
		hovered.grab_focus()


## The player entered a game from a menu: the screen fades to black, then `start_game` runs.
## `display` is launched but not stepped until then. A second call during the fade does nothing.
func launch_game(display: SimDisplay, result: Dictionary) -> void:
	if not _transitions.is_fading():
		_transitions.fade_then(start_game.bind(display, result))


## True from the launch until the game is there: nothing else may be launched.
func is_entering_game() -> bool:
	return _transitions.is_fading()


## Ends the slide or the fade now (tests that do not care about them).
func finish_transitions() -> void:
	_transitions.finish()


func transitions() -> CanvasLayer:
	return _transitions


## A game starts: `display` was launched by a function of launch.gd and `result` is what it
## returned. The stack is emptied, main.tscn is instantiated as a child, given the display BEFORE
## add_child (it then launches nothing itself), and the menu background goes away. The caller
## lets go of its own reference to `display`.
func start_game(display: SimDisplay, result: Dictionary) -> Node:
	assert(game == null, "a game is already running")
	_remember_origin()
	_stack.reset()
	game = MainScene.instantiate()
	game.adopt_display(display, result)
	sim = display
	game.flow_requested.connect(_swap_to_flow, CONNECT_DEFERRED)
	_game_host.add_child(game)
	_background.visible = false
	_ended = false
	_panic_shown = false
	_over_for = 0.0
	_online_result = false
	_music_to(&"combat")
	return game


## Flow en solo (écran SOLO), sur le parcours `course` (0 : celui des tests) : sa scène, avec le
## même fondu et le même menu de partie que les autres jeux.
func launch_flow(course := 0) -> void:
	if not _transitions.is_fading():
		_transitions.fade_then(start_flow.bind(course))


func start_flow(course := 0) -> Node:
	assert(game == null, "a game is already running")
	_remember_origin()
	_stack.reset()
	game = FlowScene.instantiate()
	game.adopted = true
	game.course = course
	game.keys_last = _source.last == InputSource.KEYBOARD_MOUSE
	sim = game.sim
	game.closed.connect(leave_game, CONNECT_DEFERRED)
	_game_host.add_child(game)
	_background.visible = false
	_ended = false
	_panic_shown = false
	_over_for = 0.0
	_online_result = false
	_music_to(&"combat")
	return game


## A launch from a screen: what is above the title is where "change game" returns. A rematch or
## F9 launches with no screen open and keeps what was remembered.
func _remember_origin() -> void:
	var ids: Array = _stack.ids()
	if ids.size() > 1:
		_came_from.assign(ids.slice(1))
		var entry := get_viewport().gui_get_focus_owner()
		var screen: Control = _stack.top()
		_came_from_entry = screen.get_path_to(entry) if entry != null and screen.is_ancestor_of(entry) else NodePath()


## F9 dans une partie lancée par le menu.
func _swap_to_flow() -> void:
	leave_game()
	start_flow()


## --- In-game menu and leaving the game (ADR 0018, points 4 and 7; spec 008, tasks 8 and 9) ---

## Closes the in-game menu: the game gets its keys back, nothing is held.
func close_game_menu() -> void:
	_stack.reset()


## Back to the menu: the report of a group is written (once: the bridge knows), the stack is
## emptied, the game scene leaves the tree and the last reference to the SimDisplay goes with it
## (host, session, socket), then the root screen opens with its initial focus. Never after a panic:
## this is the only way to another game, so nothing starts again in this process (criterion 32).
func leave_game() -> void:
	if game == null or _panicked():
		return
	_drop_game()
	_background.visible = true
	_music_to(&"menu")
	_stack.push(MenuScreens.ROOT)


## The end of the running game scene: report, empty stack, scene and display gone.
func _drop_game() -> void:
	var result: Dictionary = sim.write_report_on_exit()
	if not str(result["message"]).is_empty():
		print(result["message"])
	var settings := get_node_or_null(^"/root/Reglages")
	if settings != null:
		settings.remember_steam_language()
	_stack.reset()
	var gone := game
	_ended = false
	game = null
	sim = null
	_game_host.remove_child(gone)
	gone.queue_free()


## --- Result screen (spec 008, criteria 31 and 31 bis; Hugo, answer 58) ---

## Rematch: the same game with the same number of players, through the functions of launch.gd (a
## new display, so the same draw), behind the same fade as a launch.
func rematch() -> void:
	if game == null or is_entering_game():
		return
	var display := SimDisplay.new()
	var result := {}
	match sim.game_id():
		GAME_SABRE:
			result = Launch.sabre_local(display)
		GAME_LAST_STAND:
			result = Launch.last_stand_local(display, sim.player_count())
	if not Launch.started(result):
		push_warning("MenuRoot.rematch: refused: %s" % result)
		refused()
		return
	_transitions.fade_then(_restart.bind(display, result))


func _restart(display: SimDisplay, result: Dictionary) -> void:
	_drop_game()
	start_game(display, result)


## Change game: back to the screen the game was launched from, with the menus under it. A game
## launched without a screen returns to Solo, where the local games are, or to the online screen.
func change_game() -> void:
	var screens: Array[StringName] = [&"main_menu", &"launch" if _online_result else &"solo"]
	if not _came_from.is_empty():
		screens = _came_from.duplicate()
	_leave_to(screens, _came_from_entry)


## Online, the bridge tells the others first: the game is left when it says "bye" (a moment later).
func leave_to_main_menu() -> void:
	if not (_online_result and sim.leave_rematch()):
		_leave_to([&"main_menu"])


## "Leave the game" of the in-game menu. Before the result screen of an online match, but once the
## match is over, it is the same choice as "Back to menu" there: the others are told first, the
## result screen says it, and the main menu follows.
func quit_match() -> void:
	if sim != null and sim.has_method("leave_rematch") and sim.leave_rematch():
		_stack.reset()
		_over_for = result_delay
	else:
		leave_game()


## The player wants a rematch of an online match. The bridge counts the votes.
func accept_rematch() -> void:
	sim.accept_rematch()


## The end of an online match, as the bridge tells it (criterion 31 bis). The result screen opens
## after `result_delay`, like after a local match, and closes when the next match runs. Once a
## player left, the online screen comes back by itself. True while there is a result to show.
func _follow_rematch(delta: float) -> bool:
	var state: String = sim.rematch_state() if sim.has_method("rematch_state") else ""
	if state.is_empty():
		if _online_result:
			_online_result = false
			_over_for = 0.0
			_stack.reset()
		return false
	if state == "bye":
		_leave_to([&"main_menu"])
	elif _online_result:
		_left_for = _left_for + delta if state == "left" else 0.0
		if _left_for >= left_delay:
			change_game()
	elif _stack.is_empty():
		_over_for += delta
		if _over_for >= result_delay:
			_online_result = true
			_left_for = 0.0
			push(&"result", {"online": true})
	return true


## Leaves the game and stacks `screens` over the root, at once and in silence. The focus goes to
## `entry` of the last one, if it is there (criterion 7).
func _leave_to(screens: Array[StringName], entry := NodePath()) -> void:
	if game == null or is_entering_game() or _panicked():
		return
	_rebuilding = true
	leave_game()
	for id in screens:
		# The entry that leads to the next screen keeps the focus, so that "back" returns to it.
		var below: Control = _stack.top()
		if below.has_method("focus_entry"):
			below.focus_entry(id)
		push(id)
	var left := _stack.top().get_node_or_null(entry) as Control if not entry.is_empty() else null
	if left != null and MenuScreen.can_focus(left):
		left.grab_focus()
	_rebuilding = false


## One condition drives the isolation of the game: a menu screen is open. The reader ignores every
## event (and lets go of what was held) and main.gd ignores its development keys.
func _isolate_game() -> void:
	if game == null:
		return
	var open: bool = not _stack.is_empty()
	var reader := game.get_node_or_null("InputReader")
	if reader != null:
		reader.set_suspended(open)
	game.keys_enabled = not open
	# Where the game may write its passing message (a test's fake game has none).
	if &"low_place_free" in game:
		game.low_place_free = open and _stack.top().leaves_low_place_free()
	# The bridge decides what an open menu does to the game: pause offline, nothing online.
	if sim != null and sim.has_method("set_menu_open"):
		sim.set_menu_open(open)


## The end of a game (ADR 0018, point 7): `disconnected` opens the end screen once, over the online
## HUD that stays readable. A desynchronisation or a session error keep the existing error screen
## of main.gd and get the same way back to the menu (criterion 31). A panic opens the same card
## with one way out, closing the game (criterion 32). `interrupted` is a wait (the other host may come back): no screen. Anything
## open (the in-game menu) is closed first. Offline, a match that is over opens the result screen.
func _process(delta: float) -> void:
	if game == null or _follow_rematch(delta):
		return
	var panicked := _panicked()
	# An end screen is already open: only a panic replaces it, its button would do nothing any more.
	if _panic_shown or (_ended and not panicked):
		return
	var status: String = sim.online_status()
	var failed: bool = not panicked and status in FAILED
	if not failed and not panicked and status != "disconnected":
		if status == "offline":
			_watch_result(delta)
		return
	_ended = true
	_panic_shown = panicked
	_stack.reset()
	_hide_dev_measure()
	# "Synchronising...", said at the launch, must not stay next to "the match has stopped".
	if panicked and game.has_method("hide_notice"):
		game.hide_notice()
	push(&"game_over", {"panic": true} if panicked else {"error": failed})


## The simulation panicked: no game may start again in this process, whatever the game was. The
## bridge says it. A display without `panicked` has no session that fails: any failure is a panic.
func _panicked() -> bool:
	if sim == null:
		return false
	if sim.has_method("panicked"):
		return sim.panicked()
	return not sim.failure_message().is_empty() and sim.online_status() not in FAILED


## The development measure of the game never stays on an end screen (a test's fake game has none).
func _hide_dev_measure() -> void:
	if game.has_method("hide_dev_measure"):
		game.hide_dev_measure()


## The bridge says when a local match is over (never online, in a playback or after a panic). The
## screen comes after `result_delay`, once, so the end can be read; an open menu delays it.
func _watch_result(delta: float) -> void:
	if not (sim.has_method("match_over") and sim.match_over()):
		_over_for = 0.0
	elif _stack.is_empty():
		_over_for += delta
		if _over_for >= result_delay:
			_ended = true
			if game.has_method("hide_notice"):
				game.hide_notice()
			_hide_dev_measure()
			push(&"result")


func _unhandled_input(event: InputEvent) -> void:
	if game == null:
		return
	if _stack.is_empty():
		if _is_menu_key(event, false) and sim.failure_message().is_empty() and not _ended:
			push(&"in_game")
			# The same event must not close what it just opened.
			get_viewport().set_input_as_handled()
	elif _stack.ids() == [&"in_game"] and _is_menu_key(event, true):
		close_game_menu()
		get_viewport().set_input_as_handled()


## Escape (keyboard) or Start (gamepad), a new press. `closing` also accepts ui_cancel (back).
func _is_menu_key(event: InputEvent, closing: bool) -> bool:
	if event is InputEventKey and event.physical_keycode == KEY_ESCAPE:
		return event.pressed and not event.echo
	if event is InputEventJoypadButton and event.button_index == JOY_BUTTON_START:
		return event.pressed
	return closing and event.is_action_pressed(&"ui_cancel")


func stack() -> Node:
	return _stack


func ui_root() -> Control:
	return _ui_root


## One press, one action: keyboard echoes of accept and cancel never reach the screens. The
## gamepad sends none. Arrows keep Godot's repeat (scrolling a list). Exception: a character typed
## in a text field repeats (a held Space is a space there, not a validation).
func _input(event: InputEvent) -> void:
	# Deferred: the interface has not moved its hover yet. Queued before `_listen`, so the sound of
	# this focus change is still known. A held button is a drag (a slider), not a hover.
	if event is InputEventMouseMotion and event.button_mask == 0 and event.relative != Vector2.ZERO \
			and _source != null and not _source.keys_last:
		_select_hovered.call_deferred()
	if _pause_key(event):
		return
	_listen(event)
	# F11 belongs to main.gd while a game scene exists, to this root otherwise (never both).
	if game == null and event is InputEventKey and event.pressed and not event.echo \
			and event.physical_keycode == KEY_F11:
		var settings := get_node_or_null(^"/root/Reglages")
		if settings != null:
			# The option follows, and is saved: one truth for F11 and the options screen.
			settings.toggle_fullscreen()
		else:
			var window := get_window()
			window.mode = Window.MODE_WINDOWED if window.mode == Window.MODE_FULLSCREEN else Window.MODE_FULLSCREEN
		return
	if _is_back_click(event):
		_click_back()
		return
	if _stack.is_empty() or not (event is InputEventKey and event.echo):
		return
	if event.is_action(&"ui_accept") or event.is_action(&"ui_cancel"):
		if event.unicode >= 32 and _typing():
			return
		get_viewport().set_input_as_handled()


## The Pause key of the settings (ADR 0020, point 5), on top of Escape and Start which always work
## (`_unhandled_input`). Read here because a mouse button would otherwise stop at the interface.
## With the in-game menu open it closes it, unless the menus use that key (arrows, Enter, A, a
## left or right click): nobody can be locked out of the menu. True if the event was used.
func _pause_key(event: InputEvent) -> bool:
	# Always read: it follows the triggers.
	if not _is_pause_press(event) or game == null or _is_menu_key(event, false):
		return false
	if _stack.is_empty():
		if _ended or not sim.failure_message().is_empty():
			return false
		push(&"in_game")
	elif _stack.ids() == [&"in_game"] and not _is_menu_input(event):
		_play(&"back")
		close_game_menu()
	else:
		return false
	get_viewport().set_input_as_handled()
	return true


## A new press of the key or button bound to Pause, on the keyboard or the gamepad.
func _is_pause_press(event: InputEvent) -> bool:
	var settings := get_node_or_null(^"/root/Reglages")
	if settings == null:
		return false
	var keyboard := Touches.parse(settings.binding_of(Touches.KEYBOARD, &"pause"))
	var gamepad := Touches.parse(settings.binding_of(Touches.GAMEPAD, &"pause"))
	if event is InputEventKey:
		return event.pressed and not event.echo and keyboard.get("type") == "key" \
				and event.physical_keycode == keyboard["code"]
	if event is InputEventMouseButton:
		return event.pressed and keyboard.get("type") == "mouse" and event.button_index == keyboard["code"]
	if event is InputEventJoypadButton:
		return event.pressed and gamepad.get("type") == "button" and event.button_index == gamepad["code"]
	if event is InputEventJoypadMotion and event.axis in Touches.TRIGGER_AXES:
		# The crossing of 0.5, once, as in the bridge.
		var id := [event.device, event.axis]
		var pulled: bool = event.axis_value > 0.5
		var crossed: bool = pulled and not _pulled.has(id)
		if pulled:
			_pulled[id] = true
		else:
			_pulled.erase(id)
		return crossed and gamepad.get("type") == "axis" and event.axis == gamepad["code"]
	return false


## The triggers pulled right now, from the engine.
func _read_triggers() -> void:
	_pulled.clear()
	for device in 8:
		for axis in Touches.TRIGGER_AXES:
			if Input.get_joy_axis(device, axis) > 0.5:
				_pulled[[device, axis]] = true


func _forget_pad(device: int, connected: bool) -> void:
	if not connected:
		for axis in Touches.TRIGGER_AXES:
			_pulled.erase([device, axis])


## True if the menus use this event themselves.
func _is_menu_input(event: InputEvent) -> bool:
	if event is InputEventMouseButton:
		return event.button_index in [MOUSE_BUTTON_LEFT, MOUSE_BUTTON_RIGHT]
	for action in MENU_ACTIONS:
		if event.is_action(action):
			return true
	return false


## True if the focus is in a text field that takes characters.
func _typing() -> bool:
	var owner := get_viewport().gui_get_focus_owner()
	return (owner is LineEdit and owner.editable) or (owner is TextEdit and owner.editable)


## A right click (a new press) is back on every screen but the root, and only while a screen is
## open: during a game with no menu it is the game's own button and the menus ignore it. The root
## screen reads it itself (it asks to quit the game), and a right click on a text field
## stays with the field (its context menu: copy, paste), so it never traps or steals the focus.
func _is_back_click(event: InputEvent) -> bool:
	if not (event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_RIGHT):
		return false
	if _stack.is_empty() or _stack.ids() == [MenuScreens.ROOT]:
		return false
	var hovered := get_viewport().gui_get_hovered_control()
	return not (hovered is LineEdit or hovered is TextEdit)


## Sends `ui_cancel` (a press, then its release) and swallows the click: the screens, the stack
## and the in-game menu then handle it with the very code that handles Escape and B. The event
## is an action, not a mouse button, so it cannot come back here.
func _click_back() -> void:
	get_viewport().set_input_as_handled()
	for down in [true, false]:
		var back := InputEventAction.new()
		back.action = &"ui_cancel"
		back.pressed = down
		Input.parse_input_event(back)

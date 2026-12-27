extends "res://menus/menu_screen.gd"
## PROVISIONAL result screen (spec 008, criterion 31, second half; Hugo, answer 58): rematch, change
## game, back to the menu. Opened by MenuRoot a moment after the bridge says the match is over.
## `setup({"online": true})` is the screen of an online match (criterion 31 bis): rematch and back to
## the menu only, and a line that says who accepted, who is awaited or who left. The bridge counts
## the votes; this screen shows its state and passes the choice on.
## The winner and the ranking are the ones the HUD already shows in the upper half of the window:
## this is only a row of buttons under the floor of both games
## (the Sabre floor is at 946 px of 1080), with no veil and no help bar, so nothing of the end is
## hidden.

const MenuTheme := preload("res://menus/menu_theme.gd")
const Launch := preload("res://launch.gd")

const SIZE_OTHER := 36
const SIZE_SELECTED := 42
## Margins above and below the card and the button text: the row has little height.
const PADDING := 4.0
const SIZE_STATUS := 22
## Nothing is chosen before this many seconds in a row without any new press, from the opening on: a
## player still mashing his buttons at the end of the match (his jump is "Rematch", his parry "Back to
## menu") does not validate a choice he has not seen, for everybody online. A key or a stick held down
## is no new press, so it never blocks the screen. Once it ran out, the screen is live for good.
const GUARD := 0.4
## What the guard keeps from the menu; the moves too, so the focus stays where it is expected.
const EATEN: Array[StringName] = [&"ui_accept", &"ui_cancel", &"ui_left", &"ui_right", &"ui_up",
		&"ui_down", &"ui_focus_next", &"ui_focus_prev"]

## What is left of GUARD, whole again at each press as long as it runs.
var guard := GUARD
var online := false
## The state of the bridge the texts were written for.
var _shown := []

@onready var _rematch: Button = $Card/Row/Rematch
@onready var _change: Button = $Card/Row/ChangeGame
@onready var _menu_button: Button = $Card/Row/MainMenu
@onready var _status: Label = $Card/Row/Status


func setup(params: Dictionary) -> void:
	online = bool(params.get("online", false))


func _ready() -> void:
	var bold := MenuTheme.bold_font()
	var card: PanelContainer = $Card
	var panel: StyleBox = card.get_theme_stylebox("panel").duplicate()
	panel.content_margin_top = PADDING
	panel.content_margin_bottom = PADDING
	card.add_theme_stylebox_override("panel", panel)
	# Left and right wrap too, as the lists do (MenuStack handles up, down and Tab).
	_rematch.focus_neighbor_left = _rematch.get_path_to(_menu_button)
	_menu_button.focus_neighbor_right = _menu_button.get_path_to(_rematch)
	for button: Button in [_rematch, _change, _menu_button]:
		button.add_theme_font_override("font", bold)
		button.add_theme_font_size_override("font_size", SIZE_OTHER)
		for state in ["normal", "focus"]:
			var box: StyleBox = button.get_theme_stylebox(state).duplicate()
			box.content_margin_top = PADDING
			box.content_margin_bottom = PADDING
			button.add_theme_stylebox_override(state, box)
		# The mouse selects (focus) instead of painting the hover slab, as in the other lists.
		button.add_theme_stylebox_override("hover", button.get_theme_stylebox("normal"))
		button.add_theme_stylebox_override("pressed", button.get_theme_stylebox("normal"))
		button.focus_entered.connect(button.add_theme_font_size_override.bind("font_size", SIZE_SELECTED))
		button.focus_exited.connect(button.add_theme_font_size_override.bind("font_size", SIZE_OTHER))
	_rematch.add_to_group(Launch.GROUP)
	_change.visible = not online
	_status.visible = online
	_status.add_theme_font_override("font", bold)
	_status.add_theme_font_size_override("font_size", SIZE_STATUS)
	# Online, the button keeps the focus once pressed: a second press does nothing.
	_rematch.pressed.connect(func(): menu.accept_rematch() if online else menu.rematch())
	_change.pressed.connect(func(): menu.change_game())
	_menu_button.pressed.connect(_leave)
	if online:
		_follow()


func _process(delta: float) -> void:
	guard = maxf(guard - delta, 0.0)
	if online:
		_follow()


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready() and online:
		_shown = []
		_follow()


## Writes the state of the bridge, when it changed.
func _follow() -> void:
	var sim: Object = menu.sim
	if sim == null:
		return
	var state: String = sim.rematch_state()
	var now := [state, sim.rematch_slots(), sim.rematch_accepted()]
	if now == _shown:
		return
	var had_left: bool = not _shown.is_empty() and _shown[0] == "left"
	_shown = now
	var lines := PackedStringArray()
	match state:
		"waiting":
			lines.append(tr(&"RESULT_WAITING") % _names(now[1]))
		"starting":
			lines.append(tr(&"RESULT_STARTING"))
		"leaving", "bye":
			lines.append(tr(&"RESULT_LEAVING"))
		"left":
			match now[1].size():
				0:
					lines.append(tr(&"RESULT_REMATCH_FAILED"))
				1:
					lines.append(tr(&"RESULT_LEFT_ONE") % _names(now[1]))
				_:
					lines.append(tr(&"RESULT_LEFT_MANY") % _names(now[1]))
	if state in ["vote", "waiting"] and not now[2].is_empty():
		lines.append(tr(&"RESULT_ACCEPTED") % _names(now[2]))
	var written := "\n".join(lines)
	_status.text = written
	if state == "left" and not had_left:
		# One way out, under another name: a press meant for the old buttons does not count.
		guard = GUARD
		_rematch.visible = false
		_menu_button.text = tr(&"RESULT_CONTINUE")
		_menu_button.grab_focus()


## "J2, J3": the names the HUD of the game gives.
static func _names(slots: PackedInt32Array) -> String:
	var names := PackedStringArray()
	for slot in slots:
		names.append("J%d" % (slot + 1))
	return ", ".join(names)


## Back to the main menu; to the online screen once another player left.
func _leave() -> void:
	if online and menu.sim != null and menu.sim.rematch_state() == "left":
		menu.change_game()
	else:
		menu.leave_to_main_menu()


## A press that began before the screen never reaches a button (a release alone does nothing); this
## eats the presses made during the guard. Any other key goes on to the game (F5, F11).
func _input(event: InputEvent) -> void:
	if guard <= 0.0:
		return
	if event.is_pressed() and not event.is_echo() and (event is InputEventKey
			or event is InputEventJoypadButton or event is InputEventMouseButton):
		guard = maxf(guard, GUARD)
	if event is InputEventMouseButton and event.pressed:
		get_viewport().set_input_as_handled()
		return
	for action in EATEN:
		if event.is_action_pressed(action, true):
			get_viewport().set_input_as_handled()
			return


## Escape, B and the right click go back to the main menu. The stack cannot pop its last screen,
## so back is handled here.
func _unhandled_input(event: InputEvent) -> void:
	if is_visible_in_tree() and event.is_action_pressed(&"ui_cancel"):
		get_viewport().set_input_as_handled()
		_leave()


func initial_focus() -> Control:
	# Already gone when the screen opens: only one button is left.
	return _rematch if _rematch.visible else _menu_button


func help_actions() -> Array:
	return []

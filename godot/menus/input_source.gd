extends Node
## Last input device of the menus (ADR 0018, point 8). Reads REAL events in `_input` (before the
## interface can consume them): keyboard and mouse, or gamepad. The help bar and the key icons
## follow it, never both on one screen. Also owns the runtime gamepad and ZQSD bindings of the menu
## actions, and hides the mouse cursor while the menus are driven by keys or a gamepad.

signal changed(device: StringName)

const KEYBOARD_MOUSE := &"keyboard_mouse"
const GAMEPAD := &"gamepad"

## A stick or trigger axis switches to the gamepad only from this absolute value: the same as the
## dead zone of the ui_* actions (0.5), so a motion that navigates a menu also switches, and drift
## or noise below it does nothing.
const AXIS_THRESHOLD := 0.5
## A mouse motion is real from this much relative movement (viewport units, i.e. 1920 x 1080 pixels). Zero-relative motions (the
## window moving under the cursor, a warp, a synthetic move) and sub-pixel jitter are ignored.
const MOUSE_MIN_MOTION := 2.0

## Buttons added to the ui_* actions when the menus open: A validates, B goes back (south and east
## buttons, Xbox layout; Godot maps Sony Cross and Circle to the same indices).
const PAD_BINDINGS := {
	&"ui_accept": JOY_BUTTON_A,
	&"ui_cancel": JOY_BUTTON_B,
}

## ZQSD on top of the arrows (Hugo, answer 56), by physical position: the keys labelled W, A, S, D on
## a QWERTY keyboard, so Z, Q, S, D on a French one. A text field keeps them as letters.
const LETTER_BINDINGS := {
	&"ui_up": KEY_W,
	&"ui_left": KEY_A,
	&"ui_down": KEY_S,
	&"ui_right": KEY_D,
}

## True while a menu screen is open (set by MenuRoot): the cursor is only ever hidden then.
var menus_open := false:
	set(value):
		menus_open = value
		_apply_cursor()
## True from a keyboard or gamepad press until the next real mouse motion or click.
var keys_last := false
## What this node last asked of the cursor (a headless display has none to read back).
var cursor_hidden := false

## Valid until a real event says otherwise (provisional).
var last: StringName = KEYBOARD_MOUSE


## Adds the gamepad buttons of PAD_BINDINGS to the InputMap, once (a button already bound is not
## added again, so reopening the menu root never doubles them). The D-pad and the left stick are
## already bound to ui_up/down/left/right by Godot, with a dead zone of 0.5. Returns how many
## bindings were added.
static func bind_gamepad_actions() -> int:
	var added := 0
	for action in PAD_BINDINGS:
		var button: JoyButton = PAD_BINDINGS[action]
		if _has_button(action, button):
			continue
		var event := InputEventJoypadButton.new()
		event.button_index = button
		InputMap.action_add_event(action, event)
		added += 1
	return added


## Adds the keys of LETTER_BINDINGS to the InputMap, once. Returns how many bindings were added.
static func bind_letter_keys() -> int:
	var added := 0
	for action in LETTER_BINDINGS:
		var code: Key = LETTER_BINDINGS[action]
		if InputMap.action_get_events(action).any(
				func(e): return e is InputEventKey and e.physical_keycode == code):
			continue
		var event := InputEventKey.new()
		event.physical_keycode = code
		InputMap.action_add_event(action, event)
		added += 1
	return added


static func _has_button(action: StringName, button: JoyButton) -> bool:
	for event in InputMap.action_get_events(action):
		if event is InputEventJoypadButton and event.button_index == button:
			return true
	return false


func _input(event: InputEvent) -> void:
	var device := device_of(event)
	if device == &"":
		return
	# The same threshold as the device: a still or drifting mouse brings nothing back.
	keys_last = not (event is InputEventMouse)
	_apply_cursor()
	if device != last:
		last = device
		changed.emit(device)


func _exit_tree() -> void:
	menus_open = false


## Hidden in a menu driven by keys or a gamepad, visible otherwise (in a game: as before).
func _apply_cursor() -> void:
	var hidden := menus_open and keys_last
	if hidden == cursor_hidden:
		return
	cursor_hidden = hidden
	if DisplayServer.has_feature(DisplayServer.FEATURE_MOUSE):
		Input.mouse_mode = Input.MOUSE_MODE_HIDDEN if hidden else Input.MOUSE_MODE_VISIBLE


## Which device a real event proves, or &"" if it proves nothing.
static func device_of(event: InputEvent) -> StringName:
	if event is InputEventKey:
		return KEYBOARD_MOUSE if event.pressed else &""
	if event is InputEventMouseButton:
		return KEYBOARD_MOUSE if event.pressed else &""
	if event is InputEventMouseMotion:
		return KEYBOARD_MOUSE if event.relative.length() >= MOUSE_MIN_MOTION else &""
	if event is InputEventJoypadButton:
		return GAMEPAD if event.pressed else &""
	if event is InputEventJoypadMotion:
		# Sticks (axes 0 to 3) either way; triggers (4, 5) only pulled, since some drivers rest at -1.
		var axis: int = event.axis
		var value: float = event.axis_value
		var pulled := value >= AXIS_THRESHOLD if axis >= JOY_AXIS_TRIGGER_LEFT else absf(value) >= AXIS_THRESHOLD
		return GAMEPAD if pulled else &""
	return &""

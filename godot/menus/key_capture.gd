extends Node
## Capture d'une touche (ADR 0020, point 6 ; spec 008, tâche 27). Tant qu'elle dure, ce nœud prend
## TOUS les événements dans `_input` et les marque traités : la partie, F11, le clic droit « retour »
## et le changement de périphérique de la barre d'aide ne les voient pas. Il doit donc être le
## dernier enfant du MenuRoot (Godot appelle `_input` du dernier enfant au premier).
##
## Il ne change rien lui-même : il dit ce qui a été appuyé (`done`) ou pourquoi c'est refusé
## (`refused`, la capture continue).

const Touches := preload("res://touches.gd")

## La capture est finie : la liaison choisie, ou "" (annulée, rien ne change).
signal done(binding: String)
## Une touche refusée (raison de `Touches.refusal`) ; la capture continue.
signal refused(reason: StringName, binding: String)

## Sans appui pendant ce temps, la capture s'annule (H, ADR 0020).
const TIMEOUT := 5.0
const TRIGGER_THRESHOLD := 0.5
const DEVICE_COUNT := 8

var active := false
## Vrai tant que ce qui a validé la ligne (`ui_accept` ou un clic) est encore tenu : il n'est pas
## pris pour la nouvelle touche. Un stick ou une autre touche tenus ne bloquent rien.
var waiting := false
var device := Touches.KEYBOARD
var action := &""
var remaining := 0.0
## [manette, axe] des gâchettes tirées au départ : elles doivent repasser au repos.
var _held_triggers := {}
## Dernière touche prise par une capture et pas encore relâchée : ses répétitions restent
## avalées, sinon une touche de menu tenue (flèches, ZQSD) quitterait la ligne.
var _held_key := KEY_NONE


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	Input.joy_connection_changed.connect(_on_joy_connection_changed)


func start(new_device: String, new_action: StringName) -> void:
	device = new_device
	action = new_action
	remaining = TIMEOUT
	_held_triggers.clear()
	for pad in DEVICE_COUNT:
		for axis in Touches.TRIGGER_AXES:
			if Input.get_joy_axis(pad, axis) > TRIGGER_THRESHOLD:
				_held_triggers[[pad, axis]] = true
	active = true
	waiting = _validation_held()


static func _validation_held() -> bool:
	if Input.is_action_pressed(&"ui_accept"):
		return true
	for button in Touches.MOUSE_BUTTONS:
		if Input.is_mouse_button_pressed(button):
			return true
	return false


func cancel() -> void:
	_finish("")


func _finish(binding: String) -> void:
	if not active:
		return
	active = false
	done.emit(binding)


func _process(delta: float) -> void:
	if not active:
		return
	if waiting and not _validation_held():
		waiting = false
	remaining -= delta
	if remaining <= 0.0:
		cancel()


func _input(event: InputEvent) -> void:
	if event is InputEventKey and _held_key != KEY_NONE and event.physical_keycode == _held_key:
		if not event.pressed or (not event.echo and not active):
			_held_key = KEY_NONE
		elif event.echo:
			get_viewport().set_input_as_handled()
			return
	if not active:
		return
	if event is InputEventKey and event.pressed and not event.echo:
		_held_key = event.physical_keycode
	get_viewport().set_input_as_handled()
	_note_trigger(event)
	if _is_cancel(event):
		# La ligne Pause : Échap ou Start lui rendent sa touche par défaut.
		if action == &"pause":
			_finish(Touches.DEFAULTS[device][&"pause"])
		else:
			cancel()
		return
	if waiting:
		waiting = _validation_held()
		return
	var binding := _binding_of(event)
	if binding.is_empty():
		return
	remaining = TIMEOUT
	var reason := Touches.refusal(device, action, binding)
	if reason != &"":
		refused.emit(reason, binding)
		return
	_finish(binding)


## Échap (clavier) ou Start (manette) annulent, quel que soit le périphérique de la capture : on
## ne reste jamais bloqué.
func _is_cancel(event: InputEvent) -> bool:
	if event is InputEventKey:
		return event.pressed and not event.echo \
				and (event.physical_keycode == KEY_ESCAPE or event.keycode == KEY_ESCAPE)
	return event is InputEventJoypadButton and event.pressed and event.button_index == JOY_BUTTON_START


## La liaison que propose cet événement, ou "" s'il ne compte pas : un autre périphérique, un
## relâchement, une répétition, un stick, la croix.
func _binding_of(event: InputEvent) -> String:
	if device == Touches.KEYBOARD:
		if event is InputEventKey:
			return Touches.make("key", event.physical_keycode) if event.pressed and not event.echo else ""
		if event is InputEventMouseButton:
			return Touches.make("mouse", event.button_index) if event.pressed else ""
		return ""
	if event is InputEventJoypadButton:
		if not event.pressed or (event.button_index >= JOY_BUTTON_DPAD_UP
				and event.button_index <= JOY_BUTTON_DPAD_RIGHT):
			return ""
		return Touches.make("button", event.button_index)
	if event is InputEventJoypadMotion and event.axis in Touches.TRIGGER_AXES:
		if event.axis_value > TRIGGER_THRESHOLD and not _held_triggers.has([event.device, event.axis]):
			# Une seule fois par appui.
			_held_triggers[[event.device, event.axis]] = true
			return Touches.make("axis", event.axis)
	return ""


## Une gâchette revenue au repos peut être capturée de nouveau.
func _note_trigger(event: InputEvent) -> void:
	if event is InputEventJoypadMotion and event.axis_value <= TRIGGER_THRESHOLD:
		_held_triggers.erase([event.device, event.axis])


func _notification(what: int) -> void:
	if what == NOTIFICATION_APPLICATION_FOCUS_OUT or what == NOTIFICATION_WM_WINDOW_FOCUS_OUT:
		if active:
			cancel()


func _on_joy_connection_changed(_pad: int, connected: bool) -> void:
	if not connected and device == Touches.GAMEPAD and active:
		cancel()

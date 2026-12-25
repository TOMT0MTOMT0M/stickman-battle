extends CanvasLayer
## Transitions of the menus (spec 008, criterion 45): the screen that arrives slides in (12 steps),
## and entering a game fades to black (18 steps). No blur, no particle.
##
## The slide is only drawn: the stack, the focus, the inputs and the sounds have already changed
## when it starts, and a button is hit where it is seen (the Control itself moves, horizontally, so
## a click can never fall on another row). The closed screen is not shown.
##
## The fade holds the game back: nothing of it runs until the screen is black. While it lasts this
## layer eats every key, button and pointer event, so nothing reaches a menu or the game.
##
## Time is display time read from `clock`, in microseconds: `Engine.time_scale` does not touch it,
## and a very long frame simply ends the transition. Tests replace `clock` and call `tick`.

const MenuTheme := preload("res://menus/menu_theme.gd")

## Display steps of one second (the steps of the spec).
const STEPS_PER_SECOND := 60
const SLIDE_STEPS := 12
const FADE_STEPS := 18
const SLIDE_US := SLIDE_STEPS * 1_000_000 / STEPS_PER_SECOND
const FADE_US := FADE_STEPS * 1_000_000 / STEPS_PER_SECOND

## Provisional choices, to be confirmed by Hugo (docs/decisions-jour.md, 25/12):
## how far from its place a screen starts, in px of the 1920 x 1080 zone,
const SLIDE_DISTANCE := 480.0
## the side it comes from when it opens (+1: right) and when the player goes back to it (-1: left).
const SIDE_OPEN := 1.0
const SIDE_BACK := -1.0

## Above the menus (16), under nothing a menu needs.
const LAYER := 18

var clock: Callable = Time.get_ticks_usec

var _black := ColorRect.new()
var _screen: Control = null
var _side := 0.0
var _slide_from := 0
## What starts the game once the screen is black; invalid when no fade is running.
var _enter := Callable()
var _fade_from := 0
## The frame at which the screen got fully black, -1 before.
var _black_frame := -1


func _init() -> void:
	name = "Transitions"
	layer = LAYER
	process_mode = Node.PROCESS_MODE_ALWAYS
	_black.name = "Black"
	_black.color = MenuTheme.FADE
	_black.visible = false
	add_child(_black)
	_black.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)


## Slides `screen` to its place: from the right when it just opened, from the left when the player
## came back to it. A slide still running is ended first.
func slide_in(screen: Control, opening: bool) -> void:
	finish_slide()
	_screen = screen
	_side = SIDE_OPEN if opening else SIDE_BACK
	_slide_from = clock.call()
	_place(_side * SLIDE_DISTANCE)


## Puts the sliding screen at its place now.
func finish_slide() -> void:
	if is_instance_valid(_screen):
		_place(0.0)
	_screen = null


func is_fading() -> bool:
	return _enter.is_valid()


## Fades to black, then calls `enter` (once) and shows what it put there at once.
func fade_then(enter: Callable) -> void:
	assert(not is_fading(), "a fade is already running")
	_enter = enter
	_fade_from = clock.call()
	_black_frame = -1
	_black.modulate.a = 0.0
	_black.visible = true


## Ends every transition now: the screen is at its place, a game being faded to starts.
func finish() -> void:
	finish_slide()
	if is_fading():
		_end_fade()


## Moves the transitions to the time of `clock`.
func tick() -> void:
	var now: int = clock.call()
	if _screen != null:
		var t := clampf(float(now - _slide_from) / SLIDE_US, 0.0, 1.0)
		if t >= 1.0 or not is_instance_valid(_screen):
			finish_slide()
		else:
			# Ease out: fast at first, soft on arrival.
			_place(roundf(_side * SLIDE_DISTANCE * (1.0 - t) * (1.0 - t)))
	if is_fading():
		var t := clampf(float(now - _fade_from) / FADE_US, 0.0, 1.0)
		_black.modulate.a = t
		if t < 1.0:
			return
		# The game starts on a LATER frame: the full black is drawn once, even after a long frame.
		if _black_frame < 0:
			_black_frame = Engine.get_process_frames()
		elif Engine.get_process_frames() > _black_frame:
			_end_fade()


func _end_fade() -> void:
	var enter := _enter
	_enter = Callable()
	_black.visible = false
	enter.call()


## The offsets move together, so the size never changes and 0 is exactly the place the screen had.
## A veil over a running game (a child named Veil) stays still while its screen slides.
func _place(offset: float) -> void:
	_screen.offset_left = offset
	_screen.offset_right = offset
	var veil := _screen.get_node_or_null(^"Veil") as Control
	if veil != null:
		veil.offset_left = -offset
		veil.offset_right = -offset


func _process(_delta: float) -> void:
	tick()


## Nothing passes during a fade, except F11 (full screen), which MenuRoot reads.
func _input(event: InputEvent) -> void:
	if not is_fading() or (event is InputEventKey and event.physical_keycode == KEY_F11):
		return
	get_viewport().set_input_as_handled()

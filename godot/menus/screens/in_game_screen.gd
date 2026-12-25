extends "res://menus/menu_dev_screen.gd"
## The in-game menu (spec 008, tasks 8 and 19; Hugo, answers 57 and 59, series 2, 38 and 39).
## Opened by MenuRoot over a running game, on a veil made of a theme colour. Three entries: resume
## (close this screen), options, and leave the game, which asks first. What the menu does to the
## game is the bridge's decision: offline it pauses, online it goes on (the stickman gets no more
## commands, its fall continues). "Ask for a pause" (private party, a vote) waits for the lobbies.

var _paused := false

@onready var _resume: Button = $List/Resume
@onready var _options: Button = $List/Options
@onready var _leave: Button = $List/Leave


func _ready() -> void:
	super()
	$Veil.color = MenuTheme.VEIL
	# The subtitle says which of the two it is.
	var game_sim = menu.get("sim") if menu != null else null
	_paused = game_sim != null and game_sim.has_method("can_pause") and game_sim.can_pause()
	_write_sub()
	_resume.pressed.connect(func(): menu.close_game_menu())
	_options.pressed.connect(func(): menu.push(&"options"))
	_leave.pressed.connect(func(): menu.push(&"quit_confirm"))


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		_write_sub()


func _write_sub() -> void:
	if _paused:
		$Sub.text = tr(&"IN_GAME_PAUSED")


func initial_focus() -> Control:
	return _resume


func help_actions() -> Array:
	return [&"choose", &"confirm", &"back"]

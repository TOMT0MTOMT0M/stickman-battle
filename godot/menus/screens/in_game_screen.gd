extends "res://menus/menu_dev_screen.gd"
## PROVISIONAL in-game menu (spec 008, task 8; its real content waits for Hugo, H5). Opened by
## MenuRoot over a running game, on a veil made of a theme colour. The game is NOT paused: online
## it never waits (GDD). Three entries: resume (close this screen), options (spec 008, answer 57: the game goes on behind them) and leave the game.

@onready var _resume: Button = $List/Resume
@onready var _options: Button = $List/Options
@onready var _leave: Button = $List/Leave


func _ready() -> void:
	super()
	$Veil.color = MenuTheme.VEIL
	_resume.pressed.connect(func(): menu.close_game_menu())
	_options.pressed.connect(func(): menu.push(&"options"))
	_leave.pressed.connect(func(): menu.leave_game())


func initial_focus() -> Control:
	return _resume


func help_actions() -> Array:
	return [&"choose", &"confirm", &"back"]

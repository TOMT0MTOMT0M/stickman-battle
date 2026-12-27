extends "res://menus/menu_dev_screen.gd"
## PROVISIONAL Solo screen (spec 008, criterion 43, without the three record tables of the GDD):
## Flow, the course to run (a setting of Flow, not a game: menu_setting_row.gd), the two trainings,
## back. The choice of the course only says which
## number FlowDisplay starts; the list comes from the bridge.

const MenuSettingRow := preload("res://menus/menu_setting_row.gd")

var _courses := FlowDisplay.playable_courses()

@onready var _flow: Button = $List/Flow
@onready var _course: MenuSettingRow = $List/Course
@onready var _sabre: Button = $List/Sabre
@onready var _last_stand: Button = $List/LastStand


## `courses`: other numbers than the ones of the bridge (tests and captures of a longer list).
func setup(params: Dictionary) -> void:
	_courses = params.get("courses", _courses)


func _ready() -> void:
	super()
	if menu.flow_course not in _courses:
		menu.flow_course = _courses[0]
	for button in [_flow, _sabre, _last_stand]:
		button.add_to_group(Launch.GROUP)
	_flow.pressed.connect(func(): menu.launch_flow(menu.flow_course))
	_course.set_choice_count(_courses.size())
	_course.stepped.connect(_step)
	_course.pressed.connect(_step.bind(1))
	_sabre.pressed.connect(func(): _try_launch(Launch.sabre_local, _sabre))
	# A fresh display each time: the bridge's toggle then always opens Last Stand. Same player
	# count as F8.
	_last_stand.pressed.connect(func(): _try_launch(
			func(sim): return Launch.last_stand_local(sim, Launch.last_stand_players()), _last_stand))
	$List/Back.pressed.connect(func(): menu.pop())
	_show_course()


## A setting row has its own look, smaller than the games.
func _style_button(button: Button, bold: Font) -> void:
	if not button is MenuSettingRow:
		super(button, bold)


func _notification(what: int) -> void:
	if what == NOTIFICATION_TRANSLATION_CHANGED and is_node_ready():
		_show_course()


func _step(direction: int) -> void:
	var index := posmod(_courses.find(menu.flow_course) + direction, _courses.size())
	menu.flow_course = _courses[index]
	_show_course()


func _show_course() -> void:
	_course.show_value(_course_name(menu.flow_course))


func _course_name(number: int) -> String:
	match number:
		1:
			return tr(&"SOLO_COURSE_1")
		2:
			return tr(&"SOLO_COURSE_2")
		3:
			return tr(&"SOLO_COURSE_3")
	return tr(&"SOLO_COURSE_TEST")


func help_actions() -> Array:
	if _courses.size() < 2:
		return [&"choose", &"confirm", &"back"]
	return [&"choose", &"change", &"confirm", &"back"]


func initial_focus() -> Control:
	return $List/Flow

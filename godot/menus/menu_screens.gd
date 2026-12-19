extends RefCounted
## The one list of menu screens (ADR 0018, section 1). Every .tscn in res://menus/screens/ must be
## listed here and every path here must exist: menu_screens_test.gd checks both ways.

## Screen id -> scene path. Add a screen = one scene, one script, one line here.
const LIST := {
	&"launch": "res://menus/screens/launch_screen.tscn",
	# PROVISIONAL (task 2): a second screen so that push, back and focus can be tested.
	# Task 6 and 7 replace it with the real launch screens.
	&"placeholder": "res://menus/screens/placeholder_screen.tscn",
}

## The screen the menu opens on. Back never leaves it.
const ROOT := &"launch"

extends RefCounted
## The one list of menu screens (ADR 0018, section 1). Every .tscn in res://menus/screens/ must be
## listed here and every path here must exist: menu_screens_test.gd checks both ways.

## Screen id -> scene path. Add a screen = one scene, one script, one line here.
const LIST := {
	&"title": "res://menus/screens/title_screen.tscn",
	&"main_menu": "res://menus/screens/main_menu_screen.tscn",
	&"coming_soon": "res://menus/screens/coming_soon_screen.tscn",
	# PROVISIONAL (task 6): reached from "play online"; the development launch tools.
	&"launch": "res://menus/screens/launch_screen.tscn",
}

## The screen the menu opens on. Back never leaves it.
const ROOT := &"title"

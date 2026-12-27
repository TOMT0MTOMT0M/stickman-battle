extends RefCounted
## The name of an arena, or of the choice "at random", as the menus show it (spec 016). The
## catalogue key follows from the name ("ledges": ARENA_LEDGES), so an arena added to the bridge
## needs a text in each .po and no code. menu_text_test.gd fails while one is missing.


static func key(arena: String) -> StringName:
	return StringName("ARENA_" + arena.to_upper())


## A name without a text is shown as it is: wrong on the screen, never taken for another arena.
static func label(arena: String) -> String:
	var text := String(TranslationServer.translate(key(arena)))
	return arena if text == String(key(arena)) else text

extends RefCounted
## The colour that stands for the local player in the menus (a player is always shown by their
## colour, style guide). PROVISIONAL: slot 0 (cyan, ADR 0005) until the profile can store a
## colour choice. The colours come from the bridge, like in the game.

const SLOT := 0


static func color() -> Color:
	return SimDisplay.slot_color(SLOT)


static func far_color() -> Color:
	return SimDisplay.slot_far_color(SLOT)

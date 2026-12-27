extends SceneTree
## Gap with the record and medals of Flow (spec 007, criteria 32 and 33): the texts and colours of
## the overlay, from values made here. The values themselves are tested in parkour_splits.rs.
## Run: godot --headless --path godot --script res://tests/flow_splits_test.gd

const SplitsHud := preload("res://parkour_splits_hud.gd")

var failures := 0


func _init() -> void:
	var hud := SplitsHud.new()
	root.add_child(hud)
	_check(hud.texts()["gap"] == "" and hud.texts()["medals"].is_empty(), "nothing without values")

	hud.values = {"gap": "\u22120,32 s", "gap_behind": false, "medals": []}
	_check(hud.texts()["gap"] == "\u22120,32 s", "the gap as it comes")
	_check(hud.texts()["gap_color"] == SplitsHud.TEXT, "faster than the record: white")
	_check(hud.texts()["medals"].is_empty(), "no creator time, no medal")
	hud.values = {"gap": "+0,32 s", "gap_behind": true, "medals": []}
	_check(hud.texts()["gap_color"] == SplitsHud.DIM, "slower: grey")
	# Interface text is white or grey: no hue, so neither danger, nor goal, nor a player.
	for color: Color in [SplitsHud.TEXT, SplitsHud.DIM]:
		_check(color.s < 0.2, "%s is not a colour with a meaning" % color)
	for letter in "\u2212+0123456789,: s?":
		_check(ThemeDB.fallback_font.has_char(letter.unicode_at(0)), "the font has '%s'" % letter)

	var keys := ["FLOW_MEDAL_CREATOR", "FLOW_MEDAL_GOLD", "FLOW_MEDAL_SILVER", "FLOW_MEDAL_BRONZE"]
	var medals: Array = []
	for key: String in keys:
		medals.append({"key": key, "time": "???", "reached": key == "FLOW_MEDAL_BRONZE"})
	hud.values = {"gap": "", "gap_behind": false, "medals": medals}
	var rows: Array = hud.texts()["medals"]
	_check(rows.size() == 4, "four times to beat")
	for i in rows.size():
		_check(rows[i] == [hud.tr(keys[i]), "???", i == 3], "row %d (%s)" % [i, rows[i]])
	await process_frame
	await process_frame
	hud.free()
	if failures == 0:
		print("flow splits ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1

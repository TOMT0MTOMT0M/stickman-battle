extends SceneTree
## Gap with the record and medals of Flow (spec 007, criteria 32 and 33): the texts and colours of
## the overlay, from values made here. The values themselves are tested in parkour_splits.rs.
## Run: godot --headless --path godot --script res://tests/flow_splits_test.gd

const SplitsHud := preload("res://parkour_splits_hud.gd")
const ParkourHud := preload("res://parkour_hud.gd")
const MenuText := preload("res://menus/menu_text.gd")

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
	_nothing_overlaps(medals.size())
	if failures == 0:
		print("flow splits ok")
	quit(1 if failures > 0 else 0)


## Everything at once, in the three languages, at 16:9, 16:10 and 21:9 (the window is stretched:
## its height is 1080 or its width 1920): no text touches another, nor the medals.
func _nothing_overlaps(medal_count: int) -> void:
	MenuText.install()
	var time := "0:59,999"
	var alone := {"clock": [time], "countdown": ["3"], "notice": [], "record": [], "banner": [],
			"final_time": [time], "gap": ["+59,99 s"]}
	var help := ParkourHud.new()
	root.add_child(help)
	for locale in ["fr", "en", "es"]:
		TranslationServer.set_locale(locale)
		alone["banner"] = [help.tr(&"FLOW_FINISH")]
		alone["record"] = [help.tr(&"FLOW_NEW_RECORD_OVER") % time, help.tr(&"FLOW_RECORD_NOT_SAVED"),
				help.tr(&"FLOW_RECORD_KEPT_NOT_SAVED") % time]
		alone["notice"] = ["DAMAGED", "OUTDATED", "NEWER", "UNREADABLE", "UNVERIFIED", "REFUSED"].map(
				func(end: String) -> String: return help._notice("FLOW_RECORD_" + end))
		for width in [1920.0, 2520.0, 2560.0]:
			var medals := SplitsHud.medals_box(width, medal_count)
			for moment: Array in [["clock", "gap"], ["clock", "countdown", "notice"],
					["gap", "final_time", "banner", "record", "notice"], ["gap", "final_time", "banner", "record"]]:
				var boxes := {"medals": medals}
				for line: String in moment:
					boxes[line] = _widest(line, alone[line], width / 2.0)
				if "final_time" in moment:
					var noticed := "notice" in moment
					help.gamepad = false
					help.place_help([[help.tr(&"BIND_ESCAPE"), help.tr(&"FLOW_HELP_RESTART")],
							[help.tr(&"BIND_ESCAPE"), help.tr(&"FLOW_HELP_MENU")]], noticed)
					help.help().place(width / 2.0, help.HELP_UNDER_NOTICE_Y if noticed else help.HELP_Y)
					boxes["help"] = help.help().box()
				_check_boxes(boxes, "%s, %d px, %s" % [locale, width, moment])
	help.free()


func _check_boxes(boxes: Dictionary, where: String) -> void:
	var names := boxes.keys()
	for i in names.size():
		for j in range(i + 1, names.size()):
			var a: Rect2 = boxes[names[i]]
			var b: Rect2 = boxes[names[j]]
			_check(not a.intersects(b), "%s: %s %s touches %s %s" % [where, names[i], a, names[j], b])


## The box of the widest of `texts` on a line, with its outline. Heights over and under the base
## line, in parts of the size: figures, or words with accents on capitals. The notice has a panel.
func _widest(line: String, texts: Array, cx: float) -> Rect2:
	var base: float = SplitsHud.GAP_Y if line == "gap" else ParkourHud.LINES[line][0]
	var size: int = SplitsHud.GAP_SIZE if line == "gap" else ParkourHud.LINES[line][1]
	var font := ThemeDB.fallback_font
	var width := 0.0
	for text: String in texts:
		_check(not text.is_empty(), "a text for %s" % line)
		width = maxf(width, font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, size).x)
	if line == "notice":
		var pad: Vector2 = ParkourHud.NOTICE_PAD
		return Rect2(cx - width / 2.0, base - font.get_ascent(size), width, font.get_height(size)) \
				.grow_individual(pad.x, pad.y, pad.x, pad.y)
	var figures := line in ["clock", "countdown", "final_time", "gap"]
	var over := (0.76 if figures else 0.98) * size
	var under := (0.15 if figures else 0.25) * size
	return Rect2(cx - width / 2.0, base - over, width, over + under).grow(ParkourHud.OUTLINE_SIZE / 2.0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1

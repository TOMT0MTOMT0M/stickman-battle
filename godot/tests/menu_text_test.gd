extends SceneTree
## Menu text catalogue (spec 008, criteria 20 and 21; ADR 0018, section 6): every text control of
## every screen holds a key present in the catalogue, no key is unused, no literal text is left in
## the screens, the provisional texts are listed, and another catalogue changes the labels.
## Run: godot --headless --path godot --script res://tests/menu_text_test.gd

const MenuScreens := preload("res://menus/menu_screens.gd")
const MenuText := preload("res://menus/menu_text.gd")
const MenuRootScene := preload("res://menus/menu_root.tscn")
const Launch := preload("res://launch.gd")
const ArenaText := preload("res://menus/arena_text.gd")
const SCREENS_DIR := "res://menus/screens"
const TEXT_PROPERTIES := ["text", "placeholder_text", "tooltip_text"]

var failures := 0


func _init() -> void:
	MenuText.install()
	_loading()
	_keys_used_and_present()
	_no_literal_in_screens()
	_provisional_list()
	_raw_text_is_not_translated()
	await _test_catalogue_changes_labels()
	if failures == 0:
		print("menu text ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


## Mechanisms of ADR 0018 point 6: loaded without import, `#.` tolerated, French selected.
func _loading() -> void:
	_check(MenuText.catalogue() != null, "the .po loads without import")
	_check(TranslationServer.get_locale().begins_with("fr"), "locale is fr")
	_check(TranslationServer.translate(&"LAUNCH_TITLE") != "LAUNCH_TITLE", "TranslationServer translates a key")
	_check(not MenuText.keys().is_empty(), "the catalogue has keys")


## Instantiates every screen of the list and returns {screen id: [[node path, property, value]]}.
func _texts_of_screens() -> Dictionary:
	var out := {}
	for id in MenuScreens.LIST:
		var screen: Control = load(MenuScreens.LIST[id]).instantiate()
		var found: Array = []
		_collect(screen, screen, found)
		out[id] = found
		screen.free()
	return out


func _collect(screen: Node, node: Node, found: Array) -> void:
	if node is Control:
		for property in TEXT_PROPERTIES:
			if property in node and str(node.get(property)) != "":
				found.append([str(screen.get_path_to(node)), property, str(node.get(property))])
	for child in node.get_children():
		_collect(screen, child, found)


## Criterion 20, both ways: each key of a screen is in the catalogue; each key of the catalogue
## is used by a screen (scene `text` or a `tr(&"KEY")` in a script of the menus).
func _keys_used_and_present() -> void:
	var used := {}
	var texts := _texts_of_screens()
	var count := 0
	for id in texts:
		for entry in texts[id]:
			count += 1
			used[entry[2]] = true
			_check(MenuText.has_key(StringName(entry[2])),
				"%s: %s.%s = \"%s\" is not a catalogue key" % [id, entry[0], entry[1], entry[2]])
	# nom_touche.gd (names of the keys), Flow and main.gd live outside the menus: the sweep reads
	# them too.
	for path in _files(["res://menus"], ["gd"]) + ["res://nom_touche.gd", "res://flow.gd",
			"res://parkour_hud.gd", "res://parkour_splits_hud.gd", "res://main.gd"]:
		var source := FileAccess.get_file_as_string(path)
		var regex := RegEx.create_from_string('tr\\(&?"([A-Z0-9_]+)"\\)')
		for found in regex.search_all(source):
			used[found.get_string(1)] = true
			_check(MenuText.has_key(StringName(found.get_string(1))), "%s: tr key %s is not in the catalogue" % [path, found.get_string(1)])
	_check(count > 0, "at least one text control was found")
	# The arenas come from the bridge and their keys from their names: each has a text in every
	# language, and an unknown one is not taken for another.
	for game in [1, 2]:
		var arenas := Launch.local_arenas(game)
		_check(arenas.size() > 2, "game %d: arenas to name (%s)" % [game, arenas])
		for arena in arenas:
			used[String(ArenaText.key(arena))] = true
			for code in MenuText.LANGUAGES:
				_check(MenuText.has_key(ArenaText.key(arena), code) and not String(
						MenuText.catalogue(code).get_message(ArenaText.key(arena))).is_empty(),
						"the arena %s has no text %s in %s" % [arena, ArenaText.key(arena), code])
			_check(ArenaText.label(arena) == String(TranslationServer.translate(ArenaText.key(arena))), "%s is named" % arena)
	_check(ArenaText.label("moon") == "moon", "an arena without a text shows its name")
	for key in MenuText.keys():
		_check(used.has(key), "catalogue key %s is used by no screen" % key)


## No literal text in the screens: scenes hold keys only, scripts never assign `.text = "..."`.
func _no_literal_in_screens() -> void:
	var assign := RegEx.create_from_string('\\b(text|placeholder_text|tooltip_text)\\s*=\\s*"')
	var call := RegEx.create_from_string('\\b(set_text|show_raw)\\s*\\(\\s*"')
	for path in _files([SCREENS_DIR], ["gd", "tscn"]):
		var source := FileAccess.get_file_as_string(path)
		if path.ends_with(".gd"):
			_check(assign.search(source) == null and call.search(source) == null, "%s assigns a literal text" % path)
		else:
			# A scene text must be a key: MAJUSCULES_AVEC_TIRETS_BAS.
			var keyed := RegEx.create_from_string('(?m)^(text|placeholder_text|tooltip_text) = "(.*)"$')
			for found in keyed.search_all(source):
				_check(RegEx.create_from_string("^[A-Z][A-Z0-9_]*$").search(found.get_string(2)) != null,
					"%s: \"%s\" is not a key" % [path, found.get_string(2)])


func _files(dirs: Array, extensions: Array) -> Array[String]:
	var out: Array[String] = []
	for dir in dirs:
		for file in DirAccess.get_files_at(dir):
			if extensions.has(file.get_extension()):
				out.append(dir + "/" + file)
		for sub in DirAccess.get_directories_at(dir):
			out.append_array(_files([dir + "/" + sub], extensions))
	return out


## What Hugo has to replace (criterion 20). Every key in the list exists; printing is the output.
func _provisional_list() -> void:
	var list := MenuText.provisional_keys()
	print("provisional texts (%d):" % list.size())
	for key in list:
		_check(MenuText.has_key(StringName(key)), "provisional key %s is in the catalogue" % key)
		print("  ", key, " = ", MenuText.catalogue().get_message(StringName(key)))
	_check(not list.is_empty(), "the provisional list is not empty")


## A bridge message (already French) is shown as is, even if it looks like a key.
func _raw_text_is_not_translated() -> void:
	var label := Label.new()
	MenuText.show_raw(label, "LAUNCH_TITLE")
	_check(label.atr(label.text) == "LAUNCH_TITLE", "show_raw: not translated")
	var normal := Label.new()
	normal.text = "LAUNCH_TITLE"
	_check(normal.atr(normal.text) != "LAUNCH_TITLE", "a normal label is translated")
	label.free()
	normal.free()


## Criterion 21: another catalogue (locale xx, made here) changes the buttons, screens untouched.
func _test_catalogue_changes_labels() -> void:
	var other := Translation.new()
	other.locale = "xx"
	var changed := {}
	for key in MenuText.keys():
		changed[key] = "<" + key + ">"
		other.add_message(StringName(key), StringName(changed[key]))
	TranslationServer.add_translation(other)
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	var button: Label = menu.stack().top().get_node("Prompt")
	var before := button.atr(button.text)
	TranslationServer.set_locale("xx")
	var after := button.atr(button.text)
	_check(before != after and after == changed["TITLE_PRESS_ANY_KEY"], "the test catalogue changes the prompt label (%s -> %s)" % [before, after])
	# A missing key shows itself: the test sees it through has_key, not on screen.
	_check(not MenuText.has_key(&"NO_SUCH_KEY"), "a missing key is detected")
	TranslationServer.set_locale(MenuText.LOCALE)
	_check(button.atr(button.text) == before, "back to French restores the label")
	TranslationServer.remove_translation(other)
	root.remove_child(menu)
	menu.free()
	await process_frame

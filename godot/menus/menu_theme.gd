extends RefCounted
## Thème unique des menus (spec 008, tâche 3, ADR 0018 point 5). Construit par script, appliqué
## une seule fois à la racine de l'interface (`UiRoot`). PROVISOIRE et remplaçable : Hugo change
## l'apparence (H9) en modifiant ce seul fichier.
##
## Seules couleurs permises : les sept couleurs d'interface déjà dans `main.gd` et `online_hud.gd`.
## Aucune couleur de joueur (ADR 0005), aucun rouge-orangé (danger), aucun jaune (objectif).
## Le focus ne tient pas à la couleur seule : barre épaisse à gauche (règle commune du guide de
## style). Un thème Godot ne règle pas la taille de police par état : « plus grand » est donc
## laissé à la tâche d'écrans (variation de type), non inventé ici.

# Origine dans le code : main.gd::BACKGROUND.
const BACKGROUND := Color("#1E2230")
# Origine : main.gd::SOLID, online_hud.gd::TEXT.
const TEXT := Color("#F2F2F2")
# Origine : main.gd::BODY_BOX, online_hud.gd::DIM.
const TEXT_DIM := Color("#8A90A0")
## (P) Réglage qui n'a qu'une valeur (menu_setting_row.gd) : entre TEXT_DIM et DISABLED, contraste
## de 3 pour 1 sur le fond.
const SINGLE_VALUE := Color("#666C7E")
# Origine : main.gd::FLASH_GRAY_EMPTY, TOUCH_LOST.
const DISABLED := Color("#505668")
# Origine : main.gd::GRID.
const BORDER := Color("#394058")
# Origine : main.gd::BLADE.
const HOVER := Color("#D9DEE8")
# Origine : main.gd::HIT_FLASH (blanc pur).
const SELECTED := Color("#FFFFFF")
# The veil of the in-game menu over the game: the background colour, translucent (dark enough to
# read the entries, light enough to see the game).
const VEIL := Color(BACKGROUND, 0.78)
# Darker, for the options pages over a game (OPTIONS, sound, image): the platforms crossed the labels.
const VEIL_DENSE := Color(BACKGROUND, 0.93)
## The fade into a game (spec 008, criterion 45): plain black, no colour with a meaning.
const FADE := Color(0.0, 0.0, 0.0)

## Taille de texte par défaut, en px sur la base 1920 x 1080 (provisoire : T5 est ouverte).
const FONT_SIZE := 32
## Épaisseur de la barre de sélection, à gauche.
const BAR_WIDTH := 8
const MARGIN := 16
## Strength of the bold face (FontVariation.variation_embolden), chosen on captures.
const BOLD_EMBOLDEN := 0.7


static var _bold: Font = null


## Bold face of the title screen and the main menu (style guide: rounded bold sans-serif). No font
## file is allowed in the repository yet (decision pending), so it is the fallback font with an
## emboldened outline. Only for titles and menu entries: the theme font stays the plain fallback.
static func bold_font() -> Font:
	if _bold == null:
		var variation := FontVariation.new()
		variation.base_font = ThemeDB.fallback_font
		variation.variation_embolden = BOLD_EMBOLDEN
		_bold = variation
	return _bold


static func build() -> Theme:
	var theme := Theme.new()
	theme.default_font = ThemeDB.fallback_font
	theme.default_font_size = FONT_SIZE

	theme.set_color("font_color", "Label", TEXT)

	var normal := _box(Color(BACKGROUND, 0.0), BORDER, 0)
	var hover := _box(BORDER, BORDER, 0)
	var pressed := _box(BORDER, HOVER, 0)
	var disabled := _box(Color(BACKGROUND, 0.0), BORDER, 0)
	var focus := _box(Color(BACKGROUND, 0.0), SELECTED, BAR_WIDTH)

	for type in ["Button", "CheckBox", "CheckButton", "OptionButton", "MenuButton"]:
		theme.set_stylebox("normal", type, normal)
		theme.set_stylebox("hover", type, hover)
		theme.set_stylebox("pressed", type, pressed)
		theme.set_stylebox("disabled", type, disabled)
		theme.set_stylebox("focus", type, focus)
		theme.set_color("font_color", type, TEXT_DIM)
		theme.set_color("font_hover_color", type, HOVER)
		theme.set_color("font_pressed_color", type, HOVER)
		theme.set_color("font_focus_color", type, SELECTED)
		theme.set_color("font_hover_pressed_color", type, HOVER)
		theme.set_color("font_disabled_color", type, DISABLED)
		theme.set_color("icon_normal_color", type, TEXT_DIM)
		theme.set_color("icon_hover_color", type, HOVER)
		theme.set_color("icon_pressed_color", type, HOVER)
		theme.set_color("icon_focus_color", type, SELECTED)
		theme.set_color("icon_disabled_color", type, DISABLED)

	var field_normal := _box(BACKGROUND, BORDER, 0)
	field_normal.set_border_width_all(2)
	# Godot draws the focus box OVER the normal one: the bar of the buttons and a white frame in place
	# of the gray one (P). "This is you" is a white outline around the line of a player, without the bar.
	var field_focus := _box(BACKGROUND, SELECTED, BAR_WIDTH)
	field_focus.set_border_width_all(2)
	field_focus.border_width_left = BAR_WIDTH
	field_focus.draw_center = false
	theme.set_stylebox("normal", "LineEdit", field_normal)
	theme.set_stylebox("focus", "LineEdit", field_focus)
	theme.set_stylebox("read_only", "LineEdit", field_normal)
	# A theme has no focus colour for a LineEdit, and pure white means "selected": typed text keeps
	# the plain text colour, the bar tells which field is selected.
	theme.set_color("font_color", "LineEdit", TEXT)
	theme.set_color("font_selected_color", "LineEdit", BACKGROUND)
	theme.set_color("font_uneditable_color", "LineEdit", DISABLED)
	theme.set_color("font_placeholder_color", "LineEdit", TEXT_DIM)
	theme.set_color("caret_color", "LineEdit", SELECTED)
	theme.set_color("selection_color", "LineEdit", HOVER)
	theme.set_color("clear_button_color", "LineEdit", TEXT_DIM)
	theme.set_color("clear_button_color_pressed", "LineEdit", SELECTED)

	theme.set_stylebox("panel", "ItemList", field_normal)
	theme.set_stylebox("focus", "ItemList", focus)
	theme.set_stylebox("selected", "ItemList", hover)
	theme.set_stylebox("selected_focus", "ItemList", focus)
	theme.set_stylebox("cursor", "ItemList", hover)
	theme.set_stylebox("cursor_unfocused", "ItemList", hover)
	theme.set_color("font_color", "ItemList", TEXT_DIM)
	theme.set_color("font_hovered_color", "ItemList", HOVER)
	theme.set_color("font_selected_color", "ItemList", SELECTED)
	theme.set_color("guide_color", "ItemList", BORDER)

	var panel := _box(BACKGROUND, BORDER, 0)
	panel.set_border_width_all(2)
	theme.set_stylebox("panel", "Panel", panel)
	theme.set_stylebox("panel", "PanelContainer", panel)
	theme.set_stylebox("panel", "PopupPanel", panel)
	theme.set_stylebox("panel", "PopupMenu", panel)
	theme.set_stylebox("hover", "PopupMenu", hover)
	theme.set_color("font_color", "PopupMenu", TEXT_DIM)
	theme.set_color("font_hover_color", "PopupMenu", SELECTED)
	theme.set_color("font_disabled_color", "PopupMenu", DISABLED)
	theme.set_color("font_separator_color", "PopupMenu", TEXT_DIM)
	return theme


static func _box(fill: Color, border: Color, bar_left: int) -> StyleBoxFlat:
	var box := StyleBoxFlat.new()
	box.bg_color = fill
	box.border_color = border
	box.border_width_left = bar_left
	box.set_content_margin_all(MARGIN)
	# Même marge intérieure avec ou sans barre : le contenu ne bouge pas quand le focus arrive.
	box.content_margin_left = MARGIN + BAR_WIDTH - bar_left
	box.shadow_size = 0
	return box

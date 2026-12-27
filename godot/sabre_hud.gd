extends Node2D
## Scores, chrono et textes du Sabre, sur le calque d'interface. Tout vient de
## SimDisplay.sabre_hud() (crates/sb_godot/src/sabre_display.rs), qui ne lit que MatchView et
## FighterView : ici on ne fait que placer du texte. Rien n'est dessiné hors du Sabre. Couleurs :
## texte d'interface clair et gris, couleur du joueur pour son score et le texte de fin ; ni
## rouge-orangé (danger) ni jaune (objectif). En ligne, à la fin du match, une ligne sous le texte
## du gagnant dit quel joueur on est, avec le repère « c'est toi » (you_mark.gd). Le grand texte
## évite les solides affichés et les joueurs debout dessus, sans connaître le nom de l'arène.

const YouMark := preload("res://you_mark.gd")
const TEXT := Color("#F2F2F2")
const DIM := Color("#8A90A0")
## Score puis « MANCHE 1   0:45 » : lignes de base en px d'écran. En 16:9 et 21:9, le cadre commence
## à 110 : il reste 20 px d'air au-dessus de lui.
const SCORE_BASELINE := 56.0
const SCORE_SIZE := 56
const ROUND_BASELINE := 90.0
const ROUND_SIZE := 30
## Le grand texte : sa ligne de base quand rien ne gêne. Ailleurs il monte, jamais plus bas : dessous
## il y a le texte de la partie en ligne (sommet vers 585).
const BANNER_BASELINE := 480.0
const BANNER_SIZE := 84
const BANNER_WIDTH := 1200.0
## Largeur au plus du grand texte quand il est remonté : il est alors à la hauteur de la carte de fin
## en ligne (game_over_screen.gd, en haut à gauche, jusqu'à x 411) et reste à 24 px d'elle.
const RAISED_WIDTH := 1050.0
## Air autour du grand texte, et pas de la recherche de sa place, en px d'écran.
const BANNER_AIR := 12.0
const BANNER_STEP := 2.0
## Hauteur d'un joueur debout, barre de touches comprise, en px de simulation.
const STANDING := 122.0
## Les deux premiers solides du Sabre sont les murs, qui avancent (`solids_px`).
const WALLS := 2
## La ligne « J2 TOI » : son haut, sous la ligne de base du texte du gagnant.
const YOU_UNDER := 28.0
const YOU_HEIGHT := 60.0
const YOU_BASELINE := 48.0
const YOU_SIZE := 52

var sim: SimDisplay


func _draw() -> void:
	if sim == null:
		return
	var hud := sim.sabre_hud()
	if hud.is_empty():
		return
	var font := ThemeDB.fallback_font
	var cx := get_viewport_rect().size.x / 2.0
	# Manches gagnées : « 0 - 0 », chaque nombre dans la couleur de son joueur.
	_text(font, Vector2(cx - 90.0, SCORE_BASELINE), str(hud["score_0"]), SCORE_SIZE, sim.slot_color(0), 80.0)
	_text(font, Vector2(cx - 40.0, SCORE_BASELINE), "-", SCORE_SIZE, DIM, 80.0)
	_text(font, Vector2(cx + 10.0, SCORE_BASELINE), str(hud["score_1"]), SCORE_SIZE, sim.slot_color(1), 80.0)
	_text(font, Vector2(cx - 200.0, ROUND_BASELINE), "%s   %s" % [hud["round_text"], hud["clock"]],
			ROUND_SIZE, DIM, 400.0)
	var banner: String = hud["banner"]
	if banner.is_empty():
		return
	var solids := shown_solids(sim, get_viewport_rect().size)
	var baseline := banner_baseline(solids, cx, sim.game_zoom())
	var slot: int = hud["banner_slot"]
	var color := TEXT if slot < 0 else sim.slot_color(slot)
	var size := banner_size(font, banner, solids[1].position.x - solids[0].end.x, baseline)
	_text(font, Vector2(cx - BANNER_WIDTH / 2.0, baseline), banner, size, color, BANNER_WIDTH)
	var you := you_line(font, hud, cx, baseline)
	if not you.is_empty():
		var rect: Rect2 = you["rect"]
		var you_baseline := rect.position.y + YOU_BASELINE
		draw_string(font, Vector2(rect.position.x + YouMark.PADDING, you_baseline),
				you["text"], HORIZONTAL_ALIGNMENT_LEFT, -1, YOU_SIZE, sim.slot_color(you["slot"]))
		YouMark.draw(self, font, rect, YOU_SIZE, you_baseline)


## Les solides affichés, en px d'écran, dans une fenêtre de taille `view`, dans l'ordre du pont.
static func shown_solids(display: SimDisplay, view: Vector2) -> Array[Rect2]:
	var zoom := display.game_zoom()
	var corner := display.camera_center_px(view / zoom) - view / zoom / 2.0
	var out: Array[Rect2] = []
	for solid in display.solids_px():
		out.append(Rect2((solid.position - corner) * zoom, solid.size * zoom))
	return out


## La ligne de base du grand texte : la plus proche de BANNER_BASELINE, en montant, où ni lui ni la
## ligne « TOI » (sa place est toujours gardée) ne passent sur un solide ou un joueur debout dessus.
## Si la place manque partout, celle qui déborde le moins. Les murs ne comptent pas : ils ne jouent
## que sur la taille du texte, sa place ne change donc pas pendant un match.
static func banner_baseline(solids: Array[Rect2], cx: float, zoom: float) -> float:
	var top := BANNER_SIZE * 0.72 + BANNER_AIR
	var bottom := YOU_UNDER + YOU_HEIGHT + YouMark.WIDTH / 2.0 + BANNER_AIR
	var fixed := solids.slice(WALLS)
	var best := BANNER_BASELINE
	var least := INF
	var baseline := BANNER_BASELINE
	while baseline > top and least > 0.0:
		var block := Rect2(cx - BANNER_WIDTH / 2.0, baseline - top, BANNER_WIDTH, top + bottom)
		var hidden := 0.0
		for solid: Rect2 in fixed:
			var taken := solid.grow_side(SIDE_TOP, STANDING * zoom)
			# Au carré : dans une place trop juste, le texte se centre au lieu de mordre d'un côté.
			hidden += block.intersection(taken).size.y ** 2.0
		if hidden < least:
			least = hidden
			best = baseline
		baseline -= BANNER_STEP
	return best


## La taille du grand texte posé à `baseline` : BANNER_SIZE, ou moins pour tenir dans `gap`, l'écart
## entre les murs, et, remonté, dans RAISED_WIDTH.
static func banner_size(font: Font, text: String, gap: float, baseline: float) -> int:
	var room := gap - 2.0 * BANNER_AIR
	if baseline < BANNER_BASELINE:
		room = minf(room, RAISED_WIDTH)
	var width := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, BANNER_SIZE).x
	return mini(BANNER_SIZE, floori(BANNER_SIZE * room / width))


## La ligne du joueur local, centrée sur `cx`, sous le grand texte posé à `baseline` : `slot`,
## `text`, `rect` (son contour). Vide si le pont ne donne pas de joueur local (`you`).
static func you_line(font: Font, hud: Dictionary, cx: float, baseline := BANNER_BASELINE) -> Dictionary:
	var slot: int = hud["you"]
	if slot < 0:
		return {}
	var text := "J%d" % (slot + 1)
	var rect := YouMark.outline(font, text, YOU_SIZE, cx, baseline + YOU_UNDER, YOU_HEIGHT)
	rect.position.x = cx - rect.size.x / 2.0
	return {"slot": slot, "text": text, "rect": rect}


func _text(font: Font, at: Vector2, text: String, size: int, color: Color, width: float) -> void:
	draw_string(font, at, text, HORIZONTAL_ALIGNMENT_CENTER, width, size, color)

extends SceneTree
## Le repère « c'est toi » de la fin d'un match en ligne, et la taille du classement (spec 008,
## critère 31). Sans affichage : on relit ce que les deux HUD vont dessiner.
##
## 1. Mise en page du classement, de 2 à 8 joueurs, en 16:9, 16:10 et 21:9 : lignes deux fois plus
##    grosses qu'avant, sous le texte du gagnant, au-dessus d'un gagnant debout sur la plateforme,
##    jamais sous la carte des vrais écrans : le résultat (en local, et en ligne avec son texte le
##    plus haut) et la fin de partie (en ligne, quand un joueur part pendant le match).
##    Au Toit suspendu (spec 016) : sous la plateforme, sans toucher un sol.
## 2. Last Stand en UDP à 8 hôtes dans ce processus (127.0.0.1), joué jusqu'à la fin : chaque hôte
##    marque sa ligne et elle seule, rien avant la fin ; le replay écrit par un hôte ne marque rien.
## 3. Sabre en UDP à 2 hôtes, joué jusqu'à la fin : même chose, sous le texte du gagnant.
## 4. En local, à la fin d'un Last Stand et d'un Sabre : aucun repère.
##
## Borné en images (MAX_FRAMES), jamais en durée.
## Lancer : godot --headless --path godot --script res://tests/match_end_you_test.gd

const Launch := preload("res://launch.gd")
const LastStandHud := preload("res://last_stand_hud.gd")
const SabreHud := preload("res://sabre_hud.gd")
const YouMark := preload("res://you_mark.gd")
const MenuRootScene := preload("res://menus/menu_root.tscn")

const STEP := 1.0 / 60.0
const MAX_FRAMES := 30000
const BASE := Vector2(1920.0, 1080.0)
const SIZES := [Vector2i(1920, 1080), Vector2i(1920, 1200), Vector2i(2560, 1080)]
## Taille du classement avant ce changement, en pt.
const OLD_RANK_SIZE := 26
const Main := preload("res://main.gd")

var failures := 0
var sections_done := 0
var font: Font


func _init() -> void:
	await process_frame
	font = ThemeDB.fallback_font
	await _ranking_fits()
	await _last_stand_online()
	await _sabre_online()
	_local_matches()
	_check(sections_done == 4, "every part of the test ran to its end (%d of 4)" % sections_done)
	if failures == 0:
		print("match end you ok")
	quit(1 if failures > 0 else 0)


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("FAIL ", what)
		failures += 1


# --- lecture des HUD ---

## Emplacements marqués « TOI » par le HUD du Last Stand.
func _marked(hud: Dictionary) -> Array:
	return LastStandHud.ranking_lines(font, hud, 960.0).filter(func(line): return line.has("you")) \
			.map(func(line): return line["slot"])


## Emplacement marqué « TOI » par le HUD du Sabre, -1 sans repère.
func _marked_sabre(hud: Dictionary) -> int:
	return SabreHud.you_line(font, hud, 960.0).get("slot", -1)


func _ended(hud: Dictionary) -> bool:
	return "GAGNE" in str(hud["banner"])


## Un classement de `players` joueurs, le dernier emplacement premier, vu par l'emplacement `you`.
func _fake_hud(players: int, you: int) -> Dictionary:
	var ranking := []
	for i in players:
		ranking.append({"place": i + 1, "slot": players - 1 - i})
	return {"ranking": ranking, "you": you}


# --- 1. la mise en page ---

func _ranking_fits() -> void:
	_check(LastStandHud.RANK_SIZE >= 2 * OLD_RANK_SIZE, "the ranking is twice as big as before")
	for arena in ["flat", "hanging_roof"]:
		await _ranking_fits_on(arena)
	sections_done += 1


func _ranking_fits_on(arena: String) -> void:
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	menu.result_delay = 0.0
	var display := SimDisplay.new()
	menu.start_game(display, Launch.last_stand_local(display, 8) if arena == "flat"
			else Launch.arena_local(display, arena, false))
	var roofed := display.arena_number() != 0
	_check(roofed == (arena != "flat"), "%s: the arena is shown" % arena)
	# Le haut d'un joueur debout sur la plateforme, et la plateforme, comptés depuis la caméra.
	var zoom := display.game_zoom()
	var camera: Vector2 = display.camera_center_px(BASE / zoom)
	var platform: Rect2 = display.last_stand_platform()["platform"]
	var floors: Array = display.last_stand_platform()["floors"]
	var head := platform.position.y - display.player_box_px(0).size.y
	for size: Vector2i in SIZES:
		root.size = size
		for screen: Array in [["local result", &"result", {}], ["online result", &"result", {"online": true}],
				["game over", &"game_over", {"error": false}]]:
			menu.stack().reset()
			menu.push(screen[1], screen[2])
			menu.finish_transitions()
			if screen[2].has("online"):
				# Deux lignes : qui est attendu, qui a accepté. La partie locale n'a pas de vote.
				var status: Label = menu.stack().top().get_node("Card/Row/Status")
				_check(status.visible, "%s: the online screen has its status" % size)
				status.text = "%s\n%s" % [status.tr(&"RESULT_WAITING") % "J5, J6, J7, J8",
						status.tr(&"RESULT_ACCEPTED") % "J2, J3, J4"]
			for i in 3:
				await process_frame
			var view := root.get_visible_rect().size
			var node: Control = menu.stack().top().get_node("Card")
			var card := node.get_global_transform_with_canvas() * Rect2(Vector2.ZERO, node.size)
			_check(card.has_area(), "%s, %s: the card is measured" % [size, screen[0]])
			var head_y := view.y / 2.0 + (head - camera.y) * zoom
			var top := LastStandHud.ranking_top(display, view)
			# Les sols à l'écran, au départ : le toit est encore là.
			var shown_floors := floors.map(func(f: Rect2):
				return Rect2(view / 2.0 + (f.position - camera) * zoom, f.size * zoom))
			if not roofed:
				_check(top == LastStandHud.RANK_TOP, "%s: the flat arena has not moved" % size)
			for players in range(2, 9):
				for you in players:
					var what := "%s, %s, %s, %d players, J%d" % [arena, size, screen[0], players, you + 1]
					if roofed:
						_check_under(_fake_hud(players, you), view, top, shown_floors, card, what)
					else:
						_check_layout(_fake_hud(players, you), view, head_y, card, what)
	menu.leave_game()
	root.remove_child(menu)
	menu.free()
	root.size = Vector2i(BASE)
	for i in 30:
		await process_frame


## Spec 016 : sous la plateforme, sans toucher un sol ni la carte, et au-dessus de la phrase du
## bas (main.gd), qui descend avec le terrain en 16:10.
func _check_under(hud: Dictionary, view: Vector2, top: float, floors: Array, card: Rect2,
		what: String) -> void:
	var lines := LastStandHud.ranking_lines(font, hud, view.x / 2.0, top)
	_check(lines.size() == hud["ranking"].size(), "%s: one line per player" % what)
	for i in lines.size():
		var rect: Rect2 = lines[i]["rect"].grow(YouMark.WIDTH)
		_check(rect.position.x >= 0.0 and rect.end.x <= view.x, "%s: line %d in the window" % [what, i])
		for floor_rect: Rect2 in floors:
			_check(not rect.intersects(floor_rect), "%s: line %d on a floor (%s, %s)"
					% [what, i, rect, floor_rect])
		_check(rect.position.y > floors[0].end.y, "%s: line %d under the platform" % [what, i])
		_check(not rect.intersects(card), "%s: line %d not under the card (%s, %s)"
				% [what, i, rect, card])
		_check(rect.end.y < view.y, "%s: line %d in the screen" % [what, i])
		_check(rect.end.y < Main.NOTICE_Y + Main.notice_shift(view.y),
				"%s: line %d above the notice (%s)" % [what, i, rect])


func _check_layout(hud: Dictionary, view: Vector2, head_y: float, card: Rect2, what: String) -> void:
	var lines := LastStandHud.ranking_lines(font, hud, view.x / 2.0)
	_check(lines.size() == hud["ranking"].size(), "%s: one line per player" % what)
	_check(_marked(hud) == [hud["you"]], "%s: this line and no other is marked" % what)
	for i in lines.size():
		var rect: Rect2 = lines[i]["rect"]
		var box: Rect2 = lines[i].get("you", rect)
		_check(rect.encloses(box), "%s: the outline stays in its line (%s in %s)" % [what, box, rect])
		_check(rect.position.x >= 0.0 and rect.end.x <= view.x, "%s: line %d in the window" % [what, i])
		_check(rect.position.y >= LastStandHud.BANNER_Y + YouMark.WIDTH,
				"%s: line %d under the winner text" % [what, i])
		_check(rect.end.y + YouMark.WIDTH < head_y,
				"%s: line %d above a standing winner (%s, head at %s)" % [what, i, rect, head_y])
		_check(not rect.grow(YouMark.WIDTH).intersects(card),
				"%s: line %d not under the card (%s, %s)" % [what, i, rect, card])
		for other in i:
			_check(not rect.intersects(lines[other]["rect"]), "%s: lines %d and %d" % [what, other, i])


# --- hôtes en UDP ---

## `count` ports libres distincts de 127.0.0.1, relâchés juste avant le lancement.
func _addresses(count: int) -> PackedStringArray:
	var sockets: Array[PacketPeerUDP] = []
	var out := PackedStringArray()
	for i in count:
		var socket := PacketPeerUDP.new()
		socket.bind(0, "127.0.0.1")
		sockets.append(socket)
		out.append("127.0.0.1:%d" % socket.get_local_port())
	for socket in sockets:
		socket.close()
	return out


## Un port sondé peut avoir été repris entre-temps : au plus 5 essais, avec de nouveaux ports.
func _launch(players: int, game: String) -> Array[SimDisplay]:
	var hosts: Array[SimDisplay] = []
	for attempt in 5:
		hosts.clear()
		var addrs := _addresses(players)
		for slot in players:
			var sim := SimDisplay.new()
			var result: Dictionary
			if game == "sabre":
				result = sim.start_duel_udp(str(slot), addrs[slot], addrs[1 - slot])
			else:
				result = sim.start_room_udp(str(slot), addrs[slot], ",".join(addrs))
			if not result["ok"]:
				print("launch of host %d refused: %s" % [slot, result["message"]])
				break
			hosts.append(sim)
		if hosts.size() == players:
			return hosts
	_check(false, "the %d hosts launch" % players)
	hosts.clear()
	return hosts


## Fait avancer les hôtes d'une image : courte pause tant qu'ils se synchronisent.
func _advance(hosts: Array[SimDisplay], frame: int) -> void:
	for sim in hosts:
		sim.update(STEP, null)
	if hosts.any(func(sim): return sim.online_status() != "running"):
		OS.delay_msec(2)
		await process_frame
	elif frame % 10 == 0:
		await process_frame


# --- 2. Last Stand en ligne, puis son replay ---

func _last_stand_online() -> void:
	var hosts := _launch(8, "last_stand")
	if hosts.is_empty():
		return
	var early := 0
	var frame := 0
	while frame < MAX_FRAMES and not hosts.all(func(sim): return _ended(sim.last_stand_hud())):
		frame += 1
		for sim in hosts:
			# Tout le monde marche à droite : ils tombent un par un, il en reste un.
			sim.test_set_input(1, 0, 0, 0)
		await _advance(hosts, frame)
		for sim in hosts:
			var hud := sim.last_stand_hud()
			if not _ended(hud) and hud["you"] != -1:
				early += 1
	_check(early == 0, "nobody is marked before the end (%d)" % early)
	# Les derniers pas se confirment, et le replay montrera la fin.
	for i in 60:
		await _advance(hosts, i)
	for slot in 8:
		var hud := hosts[slot].last_stand_hud()
		_check(_ended(hud) and hud["ranking"].size() == 8, "host %d: the round is over: %s" % [slot, hud])
		_check(_marked(hud) == [slot], "host %d: its line is marked: %s" % [slot, _marked(hud)])
	var dir := ProjectSettings.globalize_path("user://match_end_you_%d" % OS.get_process_id())
	var saved := hosts[3].save_recording(dir)
	_check(saved["ok"], "the replay is written: %s" % saved["message"])
	_playback_marks_nobody(dir)
	sections_done += 1


func _playback_marks_nobody(dir: String) -> void:
	var local := SimDisplay.new()
	_check(local.start(1, 1, 0) and local.toggle_playback(dir)["ok"], "the replay opens")
	var end_shown := false
	for i in MAX_FRAMES:
		if not local.is_playing_back():
			break
		var hud := local.last_stand_hud()
		if _ended(hud):
			end_shown = true
			if not _marked(hud).is_empty():
				_check(false, "nobody is marked in a playback: %s" % [_marked(hud)])
				break
		local.update(STEP, null)
	_check(end_shown, "the playback shows the end of the round")
	for name in DirAccess.get_files_at(dir):
		DirAccess.remove_absolute(dir.path_join(name))
	DirAccess.remove_absolute(dir)


# --- 3. Sabre en ligne ---

## J1 va au contact et frappe toutes les 30 images ; J2 ne fait rien.
func _attack(sim: SimDisplay, frame: int) -> void:
	var gap := sim.player_feet_px(1).x - sim.player_feet_px(0).x
	var near := absf(gap) <= 60.0
	sim.test_set_input(0 if near else int(signf(gap)), 0, 0, 0)
	sim.test_set_action(2 if near and frame % 30 == 0 else 0)


func _sabre_online() -> void:
	var hosts := _launch(2, "sabre")
	if hosts.is_empty():
		return
	var early := 0
	var frame := 0
	hosts[1].test_set_input(0, 0, 0, 0)
	while frame < MAX_FRAMES and not hosts.all(func(sim): return _ended(sim.sabre_hud())):
		frame += 1
		_attack(hosts[0], frame)
		await _advance(hosts, frame)
		for sim in hosts:
			var hud := sim.sabre_hud()
			if not _ended(hud) and hud["you"] != -1:
				early += 1
	_check(early == 0, "nobody is marked before the end of the match (%d)" % early)
	for slot in 2:
		var hud := hosts[slot].sabre_hud()
		_check(_ended(hud), "host %d: the match is over: %s" % [slot, hud])
		_check(_marked_sabre(hud) == slot, "host %d: marked as J%d: %s" % [slot, slot + 1, hud])
		var line := SabreHud.you_line(font, hud, 960.0)
		_check(line.get("text", "") == "J%d" % (slot + 1), "host %d: the line says who: %s" % [slot, line])
		var rect: Rect2 = line.get("rect", Rect2())
		# Texte du gagnant : ligne de base à 480 ; texte de la partie en ligne : sommet vers 580.
		_check(rect.position.y > 480.0 + YouMark.WIDTH and rect.end.y < 580.0
				and is_equal_approx(rect.get_center().x, 960.0), "host %d: under the winner: %s" % [slot, rect])
	sections_done += 1


# --- 4. en local ---

func _local_matches() -> void:
	var stand := SimDisplay.new()
	stand.toggle_last_stand(2)
	stand.test_set_input(-1, 0, 0, 0)
	for i in 3000:
		if stand.match_over():
			break
		stand.update(STEP, null)
	var hud := stand.last_stand_hud()
	_check(_ended(hud) and hud["ranking"].size() == 2, "a local round is over: %s" % hud)
	_check(_marked(hud).is_empty(), "nobody is marked in a local round")
	var sabre := SimDisplay.new()
	sabre.toggle_sabre()
	for i in MAX_FRAMES:
		if sabre.match_over():
			break
		_attack(sabre, i)
		sabre.update(STEP, null)
	hud = sabre.sabre_hud()
	_check(_ended(hud) and _marked_sabre(hud) == -1, "nobody is marked in a local match: %s" % hud)
	sections_done += 1

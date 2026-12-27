extends SceneTree
## Son de la parade sous rollback (spec 012, critère 6 ; spec 005, critère 5 ; ADR 0011, section 3) :
## une parade réussie traversée par une correction fait un son et un seul, jamais oublié ni doublé.
##
## Deux hôtes reliés par UDP sur 127.0.0.1, comme duel_udp_test.gd : A (`main.gd`, joueur 0) attaque,
## B (joueur 1) pare. On compte les sons lancés par A, on n'écoute rien.
##
## Rien ne dépend de l'horloge ni de la vitesse de la machine :
## - les boutons sont une fonction du pas de chaque hôte (`_set_buttons`), jamais du temps ni de
##   ce que l'hôte voit : la partie confirmée est toujours la même, au pas près ;
## - le retard est compté en pas : A garde `lead` pas d'avance sur B (`EXCHANGES`), donc il prédit
##   les `lead - 2` derniers pas de B (2 pas de délai d'entrée) et les rejoue quand ils arrivent.
##
## Un échange tous les 60 pas (`P`, le pas de l'attaque ; la lame sort au pas P + 9) :
## - sur place (`STILL`) : B pare au pas P + 8. À partir de 4 pas d'avance, A ne le sait pas encore et
##   prédit une touche, dont la correction fait une parade ; à 3 pas d'avance, il montre la parade
##   tout de suite. Dans les deux cas, le bouton relâché au pas P + 9 fait rejouer la parade déjà
##   sonnée ;
## - en marchant (`WALKING`) : B pare au pas P + 2 en revenant vers A, et s'arrête au pas P + 9. A, qui le
##   voit encore marcher, met la parade au pas P + 9 ; une seule correction la met au pas P + 10 (B
##   s'arrête en glissant). C'est là que la règle de l'ADR 0006 (hors ligne) sonnerait deux fois ;
## - annulée puis rétablie (`RESTORED`) : pareil, mais B lâche sa direction un seul pas, au pas P + 7. A
##   montre la parade au pas P + 9 ; une correction l'annule (B paraît s'arrêter hors de portée), la
##   suivante la rétablit : un repère qui reviendrait à la parade d'avant sonnerait deux fois.
## Run: godot --headless --path godot --script res://tests/parry_sound_rollback_test.gd

const STEP := 1.0 / 60.0
## Un bouton donné à l'hôte qui a joué `f` pas joue au pas `f + 1`, plus 2 pas de délai d'entrée.
const BUTTON_DELAY := 3
const PERIOD := 60
const FIRST_ATTACK := 120
## A marche 31 pas vers B (9 px par pas), puis un seul pas (3 px) : de 400 à 118 px d'écart. La lame
## touche sous 124 px (110 de portée et 14 de demi-corps). En marchant, au pas P + 9, B est à 122,5 px
## s'il marche encore et à 124 px s'il s'arrête : c'est ce qui décide du pas de la parade.
const WALK := [30, 61]
const WALK_TAP := 75
enum { STILL, WALKING, RESTORED }
## [avance de A en pas, ce que B fait]. `RESTORED` demande au moins 5 pas d'avance : A doit montrer la
## parade avant de savoir que B a lâché sa direction.
const EXCHANGES := [
	[3, STILL], [4, WALKING], [4, STILL], [5, RESTORED], [5, WALKING], [5, STILL], [6, RESTORED],
	[6, WALKING], [6, STILL], [7, RESTORED], [7, WALKING], [7, STILL], [8, RESTORED], [8, WALKING],
	[8, STILL], [9, RESTORED], [9, WALKING],
]
## L'avance change loin de toute parade, à ce pas de la période.
const LEAD_CHANGE := 30
const LAST_STEP := FIRST_ATTACK + PERIOD * 17
## Un son trouvé par une correction part au plus une fenêtre de prédiction (8 pas) après la parade.
const LATEST_SOUND := 9
## Bornes en tours de boucle : un blocage échoue, une machine lente attend.
const MAX_SYNC_TOURS := 20000
const MAX_TOURS := 20000

var _failed := false
## Vrai quand `_play` est allé jusqu'au bout : une erreur de script, là ou avant, arrête la fonction
## sans rien dire d'autre.
var _reported := false
var _main: Node
var _a: SimDisplay
var _b: SimDisplay
## Dernier pas pour lequel les boutons de chaque hôte ont été donnés.
var _given := [-1, -1]


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("parry sound rollback test failed: ", what)
		_failed = true


func _run() -> void:
	await process_frame
	if await _launch() and await _synchronize():
		await _play()
	_check(_reported, "the exchanges are played and checked to the end")
	if _main != null:
		_main.silence()
	# Same as game_loop_test.gd: no sound left playing at exit.
	for i in 40:
		await process_frame
		OS.delay_msec(5)
	if _failed:
		quit(1)
	else:
		print("parry sound rollback ok")
		quit(0)


## Deux hôtes neufs sur deux ports libres ; un port repris entre-temps donne un nouvel essai.
func _launch() -> bool:
	for attempt in 3:
		_main = load("res://main.tscn").instantiate()
		root.add_child(_main)
		await process_frame
		_main.set_process(false)
		_a = _main._sim
		_b = SimDisplay.new()
		var probes := [PacketPeerUDP.new(), PacketPeerUDP.new()]
		var addresses: Array[String] = []
		for probe: PacketPeerUDP in probes:
			probe.bind(0, "127.0.0.1")
			addresses.append("127.0.0.1:%d" % probe.get_local_port())
		for probe: PacketPeerUDP in probes:
			probe.close()
		if _main._start_duel_from_arguments(PackedStringArray(["--duel=udp", "--slot=0",
				"--local=" + addresses[0], "--peer=" + addresses[1]])) \
				and _b.start_duel_udp("1", addresses[1], addresses[0])["ok"]:
			return true
		_main.queue_free()
		_main = null
		await process_frame
	_check(false, "both hosts launch")
	return false


## La poignée de main de GGRS a besoin de temps réel (renvois) ; aucun pas n'est joué.
func _synchronize() -> bool:
	for tour in MAX_SYNC_TOURS:
		_main._process(0.0)
		_b.update(0.0, null)
		if _a.online_status() == "running" and _b.online_status() == "running":
			_check(_a.step_count() == 0 and _b.step_count() == 0, "no step before the handshake ends")
			return true
		OS.delay_msec(1)
	_check(false, "the handshake ends (%s / %s)" % [_a.online_status(), _b.online_status()])
	return false


func _exchange_at(step: int) -> int:
	return clampi((step - FIRST_ATTACK + PERIOD - LEAD_CHANGE) / PERIOD, 0, EXCHANGES.size() - 1)


## Les boutons de `slot` pour le pas qu'ils joueront, donnés une fois par pas.
func _set_buttons(sim: SimDisplay, slot: int) -> void:
	if sim.step_count() == _given[slot]:
		return
	_given[slot] = sim.step_count()
	var step := sim.step_count() + BUTTON_DELAY
	var exchange := _exchange_at(step)
	var at := step - FIRST_ATTACK - PERIOD * exchange
	var kind: int = EXCHANGES[exchange][1]
	var h := 0
	if slot == 0:
		h = 1 if step >= WALK[0] and step < WALK[1] or step == WALK_TAP else 0
	elif kind == WALKING:
		# 8 pas en arrière, puis 8 pas vers A, le dernier au pas P + 8.
		if at >= -20 and at < -12:
			h = 1
		elif at >= 1 and at < 9:
			h = -1
	elif kind == RESTORED:
		# Le même trajet en arrière et vers A : 7 pas, un pas relâché, un pas.
		if at >= -20 and at < -11 and at != -13:
			h = 1
		elif at >= 0 and at < 9 and at != 7:
			h = -1
	sim.test_set_input(h, 0, 0, 0)
	if slot == 0 and at == 0:
		sim.test_set_action(2)
	if slot == 1 and at == (8 if kind == STILL else 2):
		sim.test_set_parry(2)


func _play() -> void:
	# Ce que A a joué : le pas affiché quand chaque son est parti.
	var sounds: Array[int] = []
	var sounds_b := 0
	# Par parade confirmée (son pas) : vue par A, vue par B.
	var real := {}
	var real_b := {}
	# Pas de parade que A a montrés, confirmés ou non ; ceux qu'un rollback a rejoués ; ceux
	# rejoués alors que leur son était déjà parti.
	var shown := {}
	var crossed := {}
	var crossed_after_sound := {}
	# Pas des parades que A a montrées puis perdues : la vue est revenue à une bien plus ancienne.
	var cancelled := {}
	var last_parried := 0
	var tours := 0
	while mini(_a.online_confirmed_steps(), _b.online_confirmed_steps()) < LAST_STEP and tours < MAX_TOURS:
		tours += 1
		_set_buttons(_a, 0)
		_set_buttons(_b, 1)
		# Un seul des deux avance ; l'autre a une image sans pas dû (il reçoit et renvoie).
		var lead: int = EXCHANGES[_exchange_at(_a.step_count())][0]
		var a_moves := _a.step_count() - _b.step_count() < lead
		var before := _a.step_count()
		var replayed_before := _a.online_replayed_total()
		var played_before: int = _main._parry_sounds_played
		var launched_before: int = _main.launches.get(&"parade", 0)
		var sounds_before := sounds.size()
		_main._process(STEP if a_moves else 0.0)
		var played: int = _main._parry_sounds_played - played_before
		_check(_main.launches.get(&"parade", 0) - launched_before == played,
				"step %d: one launch of the sound per event" % _a.step_count())
		for i in played:
			sounds.append(_a.step_count())
		var parried: int = _a.fighter_view(1).get("parried_at", 0)
		if parried < last_parried - 8:
			cancelled[last_parried] = true
		last_parried = parried
		if parried > 0:
			shown[parried] = true
			# Le rollback de ce tour a rejoué le pas de la parade, et l'y revoit.
			var replayed := _a.online_replayed_total() - replayed_before
			if parried <= before and before < parried + replayed:
				crossed[parried] = true
				if sounds_before > 0 and sounds[sounds_before - 1] >= parried - 1:
					crossed_after_sound[parried] = true
			if parried <= _a.online_confirmed_steps():
				real[parried] = true
		_b.update(0.0 if a_moves else STEP, null)
		if _b.take_parry_sound(1):
			sounds_b += 1
		var parried_b: int = _b.fighter_view(1).get("parried_at", 0)
		if parried_b > 0 and parried_b <= _b.online_confirmed_steps():
			real_b[parried_b] = true
		if _a.failure_message() != "" or _b.failure_message() != "" \
				or "disconnected" in [_a.online_status(), _b.online_status()]:
			break
		# A devait avancer et n'a pas bougé (paquet perdu, attente conseillée) : on laisse passer du
		# temps réel, pour que le renvoi arrive avant la borne en tours.
		if a_moves and _a.step_count() == before:
			OS.delay_msec(1)
		if a_moves and _a.step_count() % 8 == 0:
			await process_frame
	_check(tours < MAX_TOURS and _a.online_confirmed_steps() >= LAST_STEP,
			"the whole script is confirmed (%d steps, %d tours, %s / %s %s %s)" % [_a.online_confirmed_steps(),
			tours, _a.online_status(), _b.online_status(), _a.failure_message(), _b.failure_message()])

	# La partie confirmée est celle du scénario : une parade par échange, à son pas, aucune touche.
	var expected: Array[int] = []
	var moved := 0
	var restored := 0
	for i in EXCHANGES.size():
		var kind: int = EXCHANGES[i][1]
		var at := FIRST_ATTACK + PERIOD * i + (9 if kind == STILL else 10)
		expected.append(at)
		# A a d'abord montré cette parade un pas trop tôt, puis l'a perdue avant de la retrouver.
		if kind == WALKING and shown.has(at - 1) and not cancelled.has(at - 1):
			moved += 1
		if kind == RESTORED and cancelled.has(at - 1):
			restored += 1
	_check(real.keys() == expected, "confirmed parries on A: %s, expected %s" % [real.keys(), expected])
	_check(real_b.keys() == expected, "confirmed parries on B: %s, expected %s" % [real_b.keys(), expected])
	for slot in 2:
		_check(_b.fighter_view(slot).get("hit_at", -1) == 0, "no confirmed touch on player %d" % slot)

	# Les cas qui comptent ont eu lieu, sinon le test ne prouve rien.
	var crossed_real := expected.filter(func(at): return crossed.has(at)).size()
	var crossed_twice := expected.filter(func(at): return crossed_after_sound.has(at)).size()
	_check(crossed_real >= 3, "confirmed parries crossed by a rollback: %d" % crossed_real)
	_check(crossed_twice >= 3, "parries replayed after their sound: %d" % crossed_twice)
	_check(moved >= 3, "parries moved to another step by a correction: %d" % moved)
	_check(restored >= 3, "parries cancelled by a correction, then restored: %d" % restored)

	# Un son et un seul par parade confirmée, et aucun autre.
	for at in expected:
		var heard := sounds.filter(func(s): return s >= at - 1 and s <= at + LATEST_SOUND)
		_check(heard.size() == 1, "parry at step %d: %d sounds (shown at steps %s)" % [at, heard.size(), heard])
	_check(sounds.size() == expected.size(), "%d sounds on A for %d parries" % [sounds.size(), expected.size()])
	_check(sounds_b == expected.size(), "%d sounds on B for %d parries" % [sounds_b, expected.size()])
	print("parry sounds: %d confirmed parries, %d crossed by a rollback, %d replayed after their sound, %d moved by a correction, %d cancelled then restored, %d sounds, A replayed %d steps, B %d, %d tours"
			% [real.size(), crossed_real, crossed_twice, moved, restored, sounds.size(),
			_a.online_replayed_total(), _b.online_replayed_total(), tours])
	_reported = true

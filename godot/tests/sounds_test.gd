extends SceneTree
## Sons de la spec 012 sans affichage : les bus, le routage, la polyphonie, chaque déclencheur du
## sabre, du mouvement et de la partie (une fois par événement, jamais deux pour un même pas), les
## voix de l'annonceur (langue du jeu), la musique (pas de redémarrage, tension à 600 pas). On
## compte les sons lancés (`_sounds.played`), on n'écoute rien. Les cas de rollback sont dans les
## tests de `online_loop.rs` (les mêmes signaux, la même règle).
## Run: godot --headless --path godot --script res://tests/sounds_test.gd

const STEP := 1.0 / 60.0
const Launch := preload("res://launch.gd")
const GameSounds := preload("res://game_sounds.gd")
const MenuRootScene := preload("res://menus/menu_root.tscn")

var _failed := false
var _main: Node
var _sim: SimDisplay
var _music: Node


func _init() -> void:
	_run()


func _check(ok: bool, what: String) -> void:
	if not ok:
		printerr("sounds test failed: ", what)
		_failed = true


func _frame(delta: float = STEP) -> void:
	_main._process(delta)
	await process_frame


func _frames(count: int, delta: float = STEP) -> void:
	for i in count:
		await _frame(delta)


func _played(sound: String) -> int:
	return _main._sounds.played[sound if sound.begins_with("voice:") else StringName(sound)]


## Une partie neuve : un Sabre local (joueur 1 aux commandes), compteurs de sons à zéro.
func _new_sabre() -> void:
	_sim.test_clear_input()
	_main._start_game(0)
	_sim.toggle_sabre()
	_main._after_new_game()
	for key in _main._sounds.played:
		_main._sounds.played[key] = 0
	_main._sounds.announcements.clear()
	for counter in ["_jump_sounds_played", "_landing_sounds_played", "_dash_sounds_played",
			"_elimination_sounds_played", "_round_end_sounds_played", "_round_start_sounds_played",
			"_hit_sounds_played", "_parry_sounds_played"]:
		_main.set(counter, 0)


func _run() -> void:
	await process_frame
	_music = root.get_node_or_null("Musique")
	_check(_music != null, "the Musique autoload exists")
	_main = load("res://main.tscn").instantiate()
	root.add_child(_main)
	await process_frame
	_main.set_process(false)
	_sim = _main._sim

	_buses()
	_routing()
	_voices()
	_burst()
	_announcer_queue()
	await _movement()
	await _sabre_actions()
	await _announcer_and_match()
	await _music_and_tension()
	await _menu_music()

	# Same as game_loop_test.gd: no sound left playing at exit.
	_main.silence()
	await _frames(40)
	if _failed:
		quit(1)
	else:
		print("sounds ok")
		quit(0)


# --- bus ---

func _buses() -> void:
	for name in [&"Master", &"Musique", &"Effets", &"Annonceur"]:
		_check(AudioServer.get_bus_index(name) >= 0, "bus %s exists" % name)
	for name in [&"Musique", &"Effets", &"Annonceur"]:
		var bus := AudioServer.get_bus_index(name)
		_check(AudioServer.get_bus_send(bus) == &"Master", "%s is under Master" % name)
	# Master: the safety limiter, only for 8 players triggering everything at once.
	var limiter: AudioEffectHardLimiter = null
	for i in AudioServer.get_bus_effect_count(0):
		if AudioServer.get_bus_effect(0, i) is AudioEffectHardLimiter:
			limiter = AudioServer.get_bus_effect(0, i)
	_check(limiter != null and is_equal_approx(limiter.ceiling_db, -0.5), "Master: hard limiter at -0.5 dB")
	# Music: a light compressor keyed on the effects bus.
	var compressor: AudioEffectCompressor = null
	var music_bus := AudioServer.get_bus_index(&"Musique")
	for i in AudioServer.get_bus_effect_count(music_bus):
		var effect := AudioServer.get_bus_effect(music_bus, i)
		if effect is AudioEffectCompressor and effect.sidechain == &"Effets":
			compressor = effect
	_check(compressor != null, "Musique: a compressor")
	# The music also steps back under the announcer: a second compressor keyed on that bus.
	var under_voice: AudioEffectCompressor = null
	for i in AudioServer.get_bus_effect_count(music_bus):
		var effect := AudioServer.get_bus_effect(music_bus, i)
		if effect is AudioEffectCompressor and effect.sidechain == &"Annonceur":
			under_voice = effect
	_check(under_voice != null, "Musique: a compressor keyed on the announcer bus")
	if under_voice != null:
		var cut := (-1.0 - under_voice.threshold) * (1.0 - 1.0 / under_voice.ratio)
		_check(cut > 0.0 and cut <= 4.0, "the voice takes at most 4 dB off the music: %s" % cut)
	if compressor != null:
		_check(compressor.sidechain == &"Effets", "sidechain on the effects bus")
		_check(compressor.ratio >= 2.0 and compressor.ratio <= 3.0, "ratio 2 to 3: %s" % compressor.ratio)
		_check(compressor.attack_us <= 1000.0, "fast attack: %s us" % compressor.attack_us)
		_check(is_equal_approx(compressor.release_ms, 150.0), "release 150 ms")
		# At most 4 dB of reduction for the loudest combat peak (-1 dBFS).
		var reduction := (-1.0 - compressor.threshold) * (1.0 - 1.0 / compressor.ratio)
		_check(reduction > 0.0 and reduction <= 4.0, "at most 4 dB of reduction: %s" % reduction)


# --- routage, polyphonie, temps ---

func _routing() -> void:
	for player: AudioStreamPlayer in [_main._sound_player, _main._hit_player, _main._parry_player,
			_main._jump_player, _main._landing_player, _main._dash_player, _main._ding_player,
			_main._elimination_player, _main._round_end_player, _main._round_start_player]:
		_check(player.bus == &"Effets", "%s is on the effects bus" % player.name)
	for player: AudioStreamPlayer in [_main._hit_player, _main._parry_player]:
		_check(player.max_polyphony >= 4, "touch and parry play 4 at once")
	for player: AudioStreamPlayer in [_main._jump_player, _main._landing_player, _main._dash_player]:
		_check(player.max_polyphony >= 8, "movement plays 8 at once")
	for name in [&"coup", &"plongeant", &"parade_ratee", &"choc", &"etourdi"]:
		var player: AudioStreamPlayer = _main._sounds.get_node("Sound_%s" % name)
		_check(player.max_polyphony >= 4 and player.bus == &"Effets" and player.stream != null,
				"%s: 4 at once, effects bus, loaded" % name)
	for name in [&"double_saut", &"glissade", &"saut_mural", &"pas"]:
		var player: AudioStreamPlayer = _main._sounds.get_node("Sound_%s" % name)
		_check(player.max_polyphony >= 8 and player.bus == &"Effets" and player.stream != null,
				"%s: 8 at once, effects bus, loaded" % name)
	for i in 2:
		var voice: AudioStreamPlayer = _main._sounds.get_node("Voice_%d" % i)
		_check(voice.bus == &"Annonceur", "announcer player %d is on the announcer bus" % i)
	# The footsteps vary (3 files, pitch +-5 %), the combat sounds never do.
	var steps: AudioStreamRandomizer = _main._sounds.get_node("Sound_pas").stream
	_check(steps.streams_count == 3 and is_equal_approx(steps.random_pitch, 1.05), "3 footsteps, +-5 %")
	_check(_main._sounds.get_node("Sound_coup").stream is AudioStreamWAV, "one file for a sword stroke")
	_check(_main._sounds.get_node("Sound_plongeant").stream is AudioStreamWAV,
			"one file for a plunging stroke")
	# Neither the hit stop (a phase of the simulation) nor a slowdown can stop or bend a sound.
	var all: Array = _main.get_children().filter(func(n): return n is AudioStreamPlayer)
	all.append_array(_main._sounds.get_children())
	for player: AudioStreamPlayer in all:
		_check(player.process_mode == Node.PROCESS_MODE_ALWAYS and player.pitch_scale == 1.0,
				"%s: no pause, pitch 1" % player.name)
	_check(Engine.time_scale == 1.0, "the game never touches the time scale")
	# The sound files are plain PCM, no decoding before the attack.
	for path in ["res://sons/touche.wav", "res://sons/coup.wav", "res://sons/plongeant.wav",
			"res://sons/pas_1.wav",
			"res://sons/annonce_prets_fr.wav", "res://sons/menu_erreur.wav"]:
		var wav := load(path) as AudioStreamWAV
		_check(wav != null and wav.format == AudioStreamWAV.FORMAT_16_BITS, "%s is 16-bit PCM" % path)
	for track in [&"menu", &"combat", &"tension"]:
		_check(_music.has_stream(track) and _music.stream_of(track).loop, "music %s loops" % track)
	_check(ProjectSettings.get_setting("audio/driver/output_latency") == 10, "output latency 10 ms")


# --- annonceur ---

func _voices() -> void:
	var old := TranslationServer.get_locale()
	for pair in [["fr", "fr"], ["fr_FR", "fr"], ["en", "en"], ["es", "es"], ["es_MX", "es"],
			["de", "en"], ["ja", "en"]]:
		TranslationServer.set_locale(pair[0])
		_check(GameSounds.language() == pair[1], "locale %s speaks %s, got %s" % [pair[0], pair[1],
				GameSounds.language()])
	for key in GameSounds.VOICES:
		for lang in GameSounds.LANGUAGES:
			var path := GameSounds.voice_path(key, lang)
			_check(ResourceLoader.exists(path), "%s exists" % path)
	TranslationServer.set_locale(old)


# --- mouvement ---

func _movement() -> void:
	# A run: one footstep per foot contact (every 12 steps from the 6th of the run), never twice
	# for a step however many frames or steps come.
	_new_sabre()
	await _frames(30)  # the neutral phase: nothing moves
	_check(_played("pas") == 0, "no footstep standing still")
	_sim.test_set_input(1, 0, 0, 0)
	await _frames(45)
	var steps := _played("pas")
	_check(steps >= 3 and steps <= 4, "a run of 45 steps: footsteps %d" % steps)
	print("footsteps in a run of 45 steps: ", steps)
	await _frame(0.0)
	await _frame(STEP / 4.0)
	_check(_played("pas") == steps, "several frames for one step, no second footstep")
	await _frame(3.0 * STEP)
	_check(_played("pas") <= steps + 1, "3 steps in one frame: at most one footstep")
	_sim.test_set_input(0, 0, 0, 0)

	# A jump, then a double jump in the air: two different sounds, one each.
	_new_sabre()
	await _frames(30)
	_sim.test_set_input(0, 0, 2, 1)
	await _frame()
	_sim.test_set_input(0, 0, 1, 1)
	await _frames(14)
	_check(_main._jump_sounds_played == 1 and _played("double_saut") == 0, "a jump: one jump sound")
	_sim.test_set_input(0, 0, 2, 1)
	await _frame()
	_sim.test_set_input(0, 0, 1, 1)
	await _frames(6)
	_check(_played("double_saut") == 1 and _main._jump_sounds_played == 1,
			"a double jump: its own sound, not a second jump sound (%d, %d)" % [_played("double_saut"),
			_main._jump_sounds_played])
	await _frames(10)
	_check(_played("double_saut") == 1, "once")
	_sim.test_set_input(0, 0, 0, 0)
	await _frames(120)

	# A slide: down while running, one sound at the start.
	_new_sabre()
	await _frames(30)
	_sim.test_set_input(1, 0, 0, 0)
	await _frames(30)
	_sim.test_set_input(1, 1, 0, 0)
	await _frames(5)
	_check(_played("glissade") == 1, "a slide: one sound (%d)" % _played("glissade"))
	await _frames(10)
	_check(_played("glissade") == 1, "the slide goes on, no second sound")
	_sim.test_set_input(0, 0, 0, 0)
	await _frames(60)


# --- sabre ---

func _attack() -> void:
	_sim.test_set_action(2)
	await _frame()
	_sim.test_set_action(0)


func _sabre_actions() -> void:
	_new_sabre()
	await _frames(30)
	_sim.test_set_input(0, 0, 0, 0)
	await _attack()
	_check(_played("coup") == 0, "nothing while the blade is being prepared")
	await _frames(9)
	_check(_played("coup") == 1, "the stroke sounds when the blade comes out: %d" % _played("coup"))
	_check(_played("plongeant") == 0, "a stroke on the ground does not plunge")
	await _frame(0.0)
	await _frame(STEP / 4.0)
	await _frames(6)
	_check(_played("coup") == 1, "once for the whole stroke")
	await _frames(40)
	await _attack()
	await _frames(10)
	_check(_played("coup") == 2, "a second stroke, a second sound: %d" % _played("coup"))
	await _frames(60)
	await _plunge()
	# A parry with nothing to parry.
	_check(_played("parade_ratee") == 0, "no missed parry yet")
	_sim.test_set_parry(2)
	await _frame()
	_sim.test_set_parry(0)
	await _frames(14)
	_check(_played("parade_ratee") == 1, "a parry in the void: one sound (%d)" % _played("parade_ratee"))
	await _frames(30)
	_check(_played("parade_ratee") == 1, "once")
	_check(_played("etourdi") == 0 and _played("choc") == 0, "no stun and no clash with nobody to fight")
	_sim.test_clear_input()


# A stroke in the air: `plongeant` alone, in the frame where the blade is drawn plunging.
func _plunge() -> void:
	_new_sabre()
	await _frames(30)
	_sim.test_set_input(0, 0, 2, 0)
	await _frame()
	_sim.test_set_input(0, 0, 1, 0)
	await _attack()
	var guard := 0
	while _played("plongeant") + _played("coup") == 0 and guard < 30:
		guard += 1
		_sim.test_set_input(0, 0, 1, 0)
		await _frame()
	_check(_played("plongeant") == 1 and _played("coup") == 0,
			"a stroke in the air: the plunge alone (%d, %d)" % [_played("plongeant"), _played("coup")])
	var blade: PackedVector2Array = _sim.player_skeleton(0)["blade"]
	_check(is_equal_approx(blade[0].x, blade[1].x) and blade[1].y > blade[0].y,
			"the same frame draws the blade down")
	await _frame(0.0)
	await _frame(STEP / 4.0)
	await _frames(20)
	_check(_played("plongeant") == 1 and _played("coup") == 0, "once for the whole plunge")
	_sim.test_set_input(0, 0, 0, 0)
	await _frames(90)
	await _plunge_switches()
	# Two players at the same step (the local game drives one only): one launch of each sound.
	var plunges: int = _main._sounds.launches[&"plongeant"]
	var strokes: int = _main._sounds.launches[&"coup"]
	_main._fire_all({&"plongeant": 2, &"coup": 1})
	_check(_main._sounds.launches[&"plongeant"] == plunges + 1
			and _main._sounds.launches[&"coup"] == strokes + 1, "one launch of each sound")
	_check(is_equal_approx(_main._sounds.get_node("Sound_plongeant").volume_db, 3.0),
			"2 plunges: +3 dB")


# The sound follows the pose at the step the blade comes out, not at the press.
func _plunge_switches() -> void:
	# Pressed in the air, landed during the preparation: a stroke on the ground.
	_new_sabre()
	await _frames(30)
	var floor_y: float = _sim.player_feet_px(0).y
	_sim.test_set_input(0, 0, 2, 0)
	await _frame()
	_sim.test_set_input(0, 0, 0, 0)
	var guard := 0
	while not (_sim.player_velocity_px(0).y > 0.0 and floor_y - _sim.player_feet_px(0).y < 30.0) \
			and guard < 90:
		guard += 1
		await _frame()
	_check(_sim.player_feet_px(0).y < floor_y, "still in the air at the press")
	await _attack()
	_check(_sim.player_feet_px(0).y < floor_y and _played("coup") + _played("plongeant") == 0,
			"the preparation starts in the air")
	await _frames(20)
	_check(_played("coup") == 1 and _played("plongeant") == 0,
			"landed before the blade comes out: a plain stroke (%d, %d)" % [_played("plongeant"),
			_played("coup")])
	await _frames(90)
	# Pressed on the ground, jumped before the blade comes out: a plunge.
	_new_sabre()
	await _frames(30)
	_check(is_equal_approx(_sim.player_feet_px(0).y, floor_y), "on the ground at the press")
	_sim.test_set_input(0, 0, 0, 0)
	await _attack()
	_sim.test_set_input(0, 0, 2, 0)
	await _frame()
	_sim.test_set_input(0, 0, 1, 0)
	_check(_played("coup") + _played("plongeant") == 0, "the jump comes before the blade")
	await _frames(20)
	_check(_played("plongeant") == 1 and _played("coup") == 0,
			"jumped before the blade comes out: the plunge (%d, %d)" % [_played("plongeant"),
			_played("coup")])
	_sim.test_set_input(0, 0, 0, 0)
	await _frames(90)


# --- annonceur et partie ---

## Le joueur 1 poursuit le joueur 2 immobile et le frappe, jusqu'à ce que `done` soit vrai ou que
## `limit` images soient passées.
func _chase(done: Callable, limit: int) -> void:
	var guard := 0
	var count := 0
	while not done.call() and guard < limit:
		guard += 1
		var gap: float = _sim.player_feet_px(1).x - _sim.player_feet_px(0).x
		var close := absf(gap) < 90.0
		_sim.test_set_input(0 if close else signi(int(gap)), 0, 0, 0)
		count += 1
		if close and count % 40 == 0:
			_sim.test_set_action(2)
		else:
			_sim.test_set_action(0)
		await _frame()
	_sim.test_set_input(0, 0, 0, 0)


func _phase() -> int:
	return _sim.match_view().get("phase", -1)


func _announcer_and_match() -> void:
	TranslationServer.set_locale("fr")
	_new_sabre()
	await _frame()
	_check(_played("voice:prets") == 1 and _played("voice:partez") == 0, "Ready? at the start of the neutral phase")
	await _frames(40)
	_check(_played("voice:prets") == 1, "Ready? once")
	_check(_played("voice:partez") == 1 and _main._round_start_sounds_played == 1, "Go! at the start of the round")
	_check(_main._sounds._voice(&"partez").resource_path == "res://sons/annonce_partez_fr.wav",
			"the voice follows the language of the game")
	# A whole match: rounds are won by touches until the match is over.
	await _chase(func(): return _phase() == 3, 6000)
	_check(_phase() == 3, "the match is over")
	await _frames(40)
	var rounds: int = _main._round_start_sounds_played
	_check(rounds >= 2, "at least 2 rounds: %d" % rounds)
	print("match: %d rounds, %d K.O., %d touches" % [rounds, _played("voice:ko"), _main._hit_sounds_played])
	_check(_played("voice:prets") == 1, "Ready? only at the first round: %d" % _played("voice:prets"))
	_check(_played("voice:ko") == rounds and _main._elimination_sounds_played == rounds,
			"K.O. and the ding with each winning touch: %d, %d for %d" % [_played("voice:ko"),
			_main._elimination_sounds_played, rounds])
	_check(_main._round_end_sounds_played == rounds - 1, "the last round end is the victory: %d" % _main._round_end_sounds_played)
	_check(_played("victoire") == 1 and _played("voice:victoire") == 1, "one victory, in sound and voice")
	_check(_played("voice:mort_subite") == 0, "no sudden death")
	var log: Array[Dictionary] = _main._sounds.announcements
	_no_overlap(log)
	_check(log[-1]["key"] == &"victoire" and log[-2]["key"] == &"ko" and log[-1]["start"] >= log[-2]["end"] - 0.001,
			"Victory! waits for the end of K.O.")
	_check(_main._hit_sounds_played >= 3, "touches were heard: %d" % _main._hit_sounds_played)
	# In English and Spanish too.
	for lang in ["en", "es"]:
		TranslationServer.set_locale(lang)
		_check(_main._sounds._voice(&"ko").resource_path == "res://sons/annonce_ko_%s.wav" % lang, "voice in %s" % lang)
	TranslationServer.set_locale("fr")

	# Sudden death: nobody touches for the whole round, the clock ties.
	_new_sabre()
	await _frames(2000)
	_check(_played("voice:mort_subite") == 0, "no sudden death before the end of the clock")
	await _frames(800)
	_check(_sim.match_view()["sudden_death"], "the clock tied: sudden death")
	_check(_played("voice:mort_subite") == 1, "Sudden death! announced once: %d" % _played("voice:mort_subite"))
	await _frames(100)
	_check(_played("voice:mort_subite") == 1, "still once")
	_no_overlap(_main._sounds.announcements)


# --- musique ---

func _music_and_tension() -> void:
	# Music: combat while a game runs, tension at 600 steps left, combat again with the next round.
	_new_sabre()
	_music.play_track(&"combat")
	var starts_before: int = _music.starts
	await _frames(100)
	_check(_music.current == &"combat" and _music.starts == starts_before, "combat music, no restart")
	while _sim.match_view()["round_steps_left"] > 601:
		await _frame()
	_check(_music.current == &"combat", "601 steps left: still the combat loop")
	await _frame()
	await _frame()
	_check(_sim.match_view()["round_steps_left"] <= 600, "600 steps left")
	_check(_music.current == &"tension" and _music.starts == starts_before + 1,
			"tension at 600 steps: %s, %d starts" % [_music.current, _music.starts - starts_before])
	await _frames(100)
	_check(_music.starts == starts_before + 1, "the tension loop does not restart")
	# The round ends (a touch brings the clock to the next round): back to the combat loop.
	await _chase(func(): return _phase() == 2 or _phase() == 3, 3000)
	await _frames(2)
	_check(_phase() == 2, "the next round (neutral phase)")
	_check(_music.current == &"combat", "the next round: the combat loop again (%s)" % _music.current)
	_check(_music.starts == starts_before + 2, "one more start for the way back")
	# A match decided in sudden death: the match is over, no tension left.
	_music.match_update(0, true, 0)
	_check(_music.current == &"tension", "sudden death: tension")
	_music.match_update(0, true, 3)
	_check(_music.current == &"combat", "the match is over (Over): back to the combat loop, no tension")
	_music.match_update(0, true, 0)
	_check(_music.current == &"tension", "sudden death again: tension")


## 8 jumps in the same frame: one launch, raised by min(3, 10 log10 n) dB, not 8 added in phase.
func _burst() -> void:
	_check(is_equal_approx(GameSounds.burst_boost_db(1), 0.0), "one instance: no boost")
	_check(is_equal_approx(GameSounds.burst_boost_db(2), 3.0) and is_equal_approx(GameSounds.burst_boost_db(8), 3.0),
			"2 and 8 instances: +3 dB")
	_main.launches.clear()
	_main._fire_all({&"saut": 8, &"touche": 2, &"parade": 1})
	_check(_main.launches[&"saut"] == 1 and is_equal_approx(_main.last_boost_db[&"saut"], 3.0),
			"8 jumps in one frame: one launch at +3 dB")
	_check(is_equal_approx(_main._jump_player.volume_db, 3.0), "the player is raised by 3 dB")
	_check(_main.launches[&"touche"] == 1 and _main.launches[&"parade"] == 1, "one launch each")
	_check(is_equal_approx(_main._parry_player.volume_db, 0.0), "a single event is not raised")
	var launches_before: int = _main._sounds.launches[&"pas"]
	_main._fire_all({&"pas": 8, &"coup": 8, &"choc": 1})
	_check(_main._sounds.launches[&"pas"] == launches_before + 1, "8 footsteps in one frame: one launch")
	_check(is_equal_approx(_main._sounds.get_node("Sound_pas").volume_db, -4.0 + 3.0), "footsteps: -4 dB base, +3 dB")
	_check(is_equal_approx(_main._sounds.get_node("Sound_coup").volume_db, 3.0), "8 strokes: +3 dB")
	_check(is_equal_approx(_main._sounds.get_node("Sound_choc").volume_db, 0.0), "one clash: no boost")
	_check(_main._sounds.played[&"coup"] >= 8, "all 8 events are counted")
	# The next frame with one event goes back to the base level.
	_main._fire_all({&"saut": 1})
	_check(is_equal_approx(_main._jump_player.volume_db, 0.0), "the boost does not stick")
	_new_sabre()


## Two announcements never play at once, except during the 30 ms fade of one that "Go!" cuts.
func _no_overlap(log: Array[Dictionary]) -> void:
	for i in range(1, log.size()):
		var before := log[i - 1]
		var after := log[i]
		var overlap: float = before["end"] - after["start"]
		var allowed: float = GameSounds.CUT_FADE_S + 0.001 if after["key"] == &"partez" else 0.001
		_check(overlap <= allowed, "%s then %s overlap by %s s" % [before["key"], after["key"], overlap])


func _announcer_queue() -> void:
	var voice: Node = _main._sounds
	voice.reset_announcer()
	voice.announcements.clear()
	voice.speak(&"ko")
	voice.advance(0.1)
	voice.speak(&"victoire")
	voice.speak(&"mort_subite")  # the newest waiting one replaces the older one
	voice.advance(0.1)
	_check(voice.announcements.size() == 1, "the others wait for the end of K.O.")
	voice.advance(1.0)
	_check(voice.announcements.size() == 2 and voice.announcements[1]["key"] == &"mort_subite",
			"then the most recent one plays, the older one is dropped")
	voice.advance(0.1)
	voice.speak(&"partez")  # always on time, cuts the one in progress
	_check(voice.announcements.size() == 3 and voice.announcements[2]["key"] == &"partez", "Go! plays at once")
	_check(is_equal_approx(voice.announcements[1]["end"] - voice.announcements[2]["start"], GameSounds.CUT_FADE_S),
			"the cut announcement fades out in 30 ms")
	voice.advance(3.0)
	_check(voice.announcements.size() == 3, "nothing is left waiting after Go!")
	voice.speak(&"victoire")
	voice.advance(0.01)
	voice.speak(&"ko")
	voice.advance(2.0)
	_check(voice.announcements.size() == 5 and voice.announcements[4]["key"] == &"ko", "an idle announcer starts at once")
	_no_overlap(voice.announcements)


func _menu_music() -> void:
	# The menu loop belongs to the autoload: no restart from one screen to the next.
	_music.play_track(&"menu")
	var menu := MenuRootScene.instantiate()
	root.add_child(menu)
	await process_frame
	_check(_music.current == &"menu", "the menus play the menu loop")
	var starts: int = _music.starts
	menu.push(&"main_menu")
	await process_frame
	menu.push(&"coming_soon")
	await process_frame
	menu.pop()
	await process_frame
	menu.pop()
	await process_frame
	_check(_music.current == &"menu" and _music.starts == starts, "screens come and go: the menu loop never restarts")
	_music.play_track(&"menu")
	_check(_music.starts == starts, "asking again for the same track does nothing")
	root.remove_child(menu)
	menu.queue_free()
	await process_frame

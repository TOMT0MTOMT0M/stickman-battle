extends RefCounted
## Sons provisoires du Sabre, produits par le code (aucun fichier audio) : une touche (claquement
## de bruit qui s'éteint) et une parade (tintement aigu). Les réglages sont ici, en constantes (H).

const MIX_RATE := 22050
const VOLUME := 0.3
const HIT_DURATION := 0.09
const PARRY_DURATION := 0.14
const PARRY_HZ := 880.0


## Bruit pseudo-aléatoire fixe (suite congruentielle), qui s'éteint : le même son à chaque fois.
static func make_hit() -> AudioStreamWAV:
	var count := int(MIX_RATE * HIT_DURATION)
	var data := PackedByteArray()
	data.resize(count * 2)
	var seed_value := 12345
	for i in count:
		seed_value = (seed_value * 1103515245 + 12345) & 0x7fffffff
		var noise := float(seed_value % 2001) / 1000.0 - 1.0
		var t := float(i) / count
		data.encode_s16(i * 2, int(noise * (1.0 - t) * VOLUME * 32767.0))
	return _stream(data)


static func make_parry() -> AudioStreamWAV:
	var count := int(MIX_RATE * PARRY_DURATION)
	var data := PackedByteArray()
	data.resize(count * 2)
	for i in count:
		var t := float(i) / count
		var wave := sin(TAU * PARRY_HZ * float(i) / MIX_RATE)
		data.encode_s16(i * 2, int(wave * (1.0 - t) * VOLUME * 32767.0))
	return _stream(data)


static func _stream(data: PackedByteArray) -> AudioStreamWAV:
	var stream := AudioStreamWAV.new()
	stream.format = AudioStreamWAV.FORMAT_16_BITS
	stream.mix_rate = MIX_RATE
	stream.stereo = false
	stream.data = data
	return stream

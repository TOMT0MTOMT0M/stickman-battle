extends RefCounted
## Son court du dash refusé faute de place, produit par le code (aucun fichier audio) : un
## bourdonnement carré qui descend et s'éteint. Les réglages sont ici, en constantes (H).

const MIX_RATE := 22050
const DURATION := 0.12
const START_HZ := 220.0
const END_HZ := 110.0
const VOLUME := 0.3


static func make() -> AudioStreamWAV:
	var count := int(MIX_RATE * DURATION)
	var data := PackedByteArray()
	data.resize(count * 2)
	var phase := 0.0
	for i in count:
		var t := float(i) / count
		phase += lerpf(START_HZ, END_HZ, t) / MIX_RATE
		var square := 1.0 if fposmod(phase, 1.0) < 0.5 else -1.0
		data.encode_s16(i * 2, int(square * (1.0 - t) * VOLUME * 32767.0))
	var stream := AudioStreamWAV.new()
	stream.format = AudioStreamWAV.FORMAT_16_BITS
	stream.mix_rate = MIX_RATE
	stream.stereo = false
	stream.data = data
	return stream

"""Mesures et traitement des sons (spec 012) : sonie, crête vraie, écrêtage, facteur de crête,
attaque. numpy et scipy seulement ; ffmpeg pour décoder et pour encoder la musique en Ogg.

Sonie : filtre K et puissance de l'EBU R128 / UIT-R BS.1770. Pour un effet ou une voix, on prend
la sonie la plus forte sur une fenêtre glissante de 100 ms : la fenêtre « momentanée » de 400 ms
noie un coup de 50 ms dans le silence qui suit et sous-estime les sons secs. Pour la musique, la sonie intégrée (blocs
de 400 ms, portes absolue à -70 LUFS et relative à -10 LU).

On ne compresse et on ne limite jamais : si le gain voulu ferait passer la crête vraie au-dessus
du plafond, on baisse le gain. Ainsi aucun son traité ne peut saturer.
"""

from __future__ import annotations

import subprocess
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.signal import lfilter, resample_poly

RATE = 44100
# Écart à la crête du seuil d'attaque : un souffle 30 dB sous la crête n'est pas l'attaque.
ONSET_BELOW_PEAK_DB = 30.0
# Échantillons à pleine échelle (ou au-delà) dans la source, en fraction : au-delà, écrêté.
CLIP_LEVEL = 0.999


def db(x: float) -> float:
    return float(20.0 * np.log10(max(x, 1e-12)))


def decode(path: Path, channels: int) -> np.ndarray:
    """Décode n'importe quel fichier en flottants 44,1 kHz, forme (échantillons, canaux)."""
    r = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", str(path), "-f", "f32le", "-ac", str(channels),
         "-ar", str(RATE), "-"],
        capture_output=True, check=True,
    )
    return np.frombuffer(r.stdout, dtype="<f4").astype(np.float64).reshape(-1, channels)


def _biquads(fs: int) -> list[tuple[np.ndarray, np.ndarray]]:
    """Filtre K : étagère haute (+4 dB vers 1,5 kHz) puis passe-haut (38 Hz)."""
    out = []
    g, q, fc = 4.0, 1 / np.sqrt(2), 1500.0
    a = 10 ** (g / 40)
    w = 2 * np.pi * fc / fs
    al = np.sin(w) / (2 * q)
    c = np.cos(w)
    b = [a * ((a + 1) + (a - 1) * c + 2 * np.sqrt(a) * al),
         -2 * a * ((a - 1) + (a + 1) * c),
         a * ((a + 1) + (a - 1) * c - 2 * np.sqrt(a) * al)]
    aa = [(a + 1) - (a - 1) * c + 2 * np.sqrt(a) * al,
          2 * ((a - 1) - (a + 1) * c),
          (a + 1) - (a - 1) * c - 2 * np.sqrt(a) * al]
    out.append((np.array(b) / aa[0], np.array(aa) / aa[0]))
    q, fc = 0.5, 38.0
    w = 2 * np.pi * fc / fs
    al = np.sin(w) / (2 * q)
    c = np.cos(w)
    b = [(1 + c) / 2, -(1 + c), (1 + c) / 2]
    aa = [1 + al, -2 * c, 1 - al]
    out.append((np.array(b) / aa[0], np.array(aa) / aa[0]))
    return out


def _kpower(x: np.ndarray, fs: int) -> np.ndarray:
    """Puissance filtrée K, sommée sur les canaux (poids 1 pour gauche et droite)."""
    y = x
    for b, a in _biquads(fs):
        y = lfilter(b, a, y, axis=0)
    return (y ** 2).sum(axis=1)


def _block_means(p: np.ndarray, fs: int, step_s: float, win_s: float = 0.4) -> np.ndarray:
    win = int(win_s * fs)
    if len(p) < win:
        p = np.concatenate([p, np.zeros(win - len(p))])
    c = np.concatenate([[0.0], np.cumsum(p)])
    step = max(1, int(step_s * fs))
    starts = np.arange(0, len(p) - win + 1, step)
    return (c[starts + win] - c[starts]) / win


def loudness_short_max(x: np.ndarray, fs: int = RATE) -> float:
    """Sonie la plus forte sur 100 ms (pas de 5 ms), en LUFS."""
    m = _block_means(_kpower(x, fs), fs, 0.005, 0.1).max()
    return float(-0.691 + 10 * np.log10(max(m, 1e-20)))


def loudness_integrated(x: np.ndarray, fs: int = RATE) -> float:
    blocks = _block_means(_kpower(x, fs), fs, 0.1)
    lk = -0.691 + 10 * np.log10(np.maximum(blocks, 1e-20))
    kept = blocks[lk > -70]
    if len(kept) == 0:
        return -70.0
    rel = -0.691 + 10 * np.log10(kept.mean()) - 10
    kept = blocks[(lk > -70) & (lk > rel)]
    return float(-0.691 + 10 * np.log10(kept.mean()))


def true_peak_db(x: np.ndarray) -> float:
    return db(float(np.abs(resample_poly(x, 4, 1, axis=0)).max()))


def clip_fraction(x: np.ndarray) -> float:
    return float((np.abs(x) >= CLIP_LEVEL).mean())


def onset_index(x: np.ndarray, below_db: float = ONSET_BELOW_PEAK_DB) -> int:
    env = np.abs(x).max(axis=1)
    peak = env.max()
    if peak <= 0:
        return 0
    return int(np.argmax(env >= peak * 10 ** (-below_db / 20)))


def near_peak_density(x: np.ndarray) -> float:
    """Part des échantillons actifs à moins de 6 dB de la crête. Un coup propre : quelques %.
    Un son écrasé ou saturé (crête aplatie, puis lissée par le MP3) : bien plus."""
    a = np.abs(x).max(axis=1)
    p = a.max()
    n = int(0.01 * RATE)
    act = [a[i:i + n] for i in range(0, len(a), n) if a[i:i + n].max() >= p * 0.01]
    if not act:
        return 0.0
    return float((np.concatenate(act) >= 0.5 * p).mean())


def pile_ratio(x: np.ndarray) -> float:
    """Échantillons dans les 10 % du haut (0,9 à 1 fois la crête) sur ceux de la tranche d'en
    dessous (0,8 à 0,9). Un son naturel s'amincit vers sa crête (rapport sous 1) ; un son écrêté
    s'entasse contre son plafond (rapport au-dessus de 1), même lissé par le MP3."""
    a = np.abs(x).max(axis=1)
    p = a.max()
    top = int((a >= 0.9 * p).sum())
    below = int(((a >= 0.8 * p) & (a < 0.9 * p)).sum())
    return top / max(below, 1)


def crest_db(x: np.ndarray) -> float:
    """Crête sur valeur efficace, mesurée sur la partie active (blocs de 10 ms à -40 dB de la
    crête au plus) : un son écrasé par un compresseur ou saturé a un facteur de crête bas."""
    mono = np.abs(x).max(axis=1)
    peak = mono.max()
    n = int(0.01 * RATE)
    blocks = [x[i:i + n] for i in range(0, len(x), n)]
    active = [b for b in blocks if np.abs(b).max() >= peak * 0.01]
    if not active:
        return 0.0
    a = np.concatenate(active)
    return db(peak) - db(float(np.sqrt((a ** 2).mean())))


def centroid_hz(x: np.ndarray) -> float:
    m = x.mean(axis=1)
    spec = np.abs(np.fft.rfft(m))
    f = np.fft.rfftfreq(len(m), 1 / RATE)
    return float((spec * f).sum() / max(spec.sum(), 1e-12))


def seam_jump(x: np.ndarray) -> float:
    """Saut d'échantillon à la jointure d'une boucle, en multiple de l'écart moyen entre deux
    échantillons voisins : vers 1, la boucle se raccorde sans clic ; à 10 et plus, on l'entend.
    (Un écart de niveau entre la fin et le début ne dit rien : un temps fort tombe souvent au début.)"""
    typical = float(np.abs(np.diff(x, axis=0)).mean())
    return float(np.abs(x[0] - x[-1]).max() / max(typical, 1e-12))


def measure(x: np.ndarray, loop: bool = False) -> dict:
    env = np.abs(x).max(axis=1)
    return {
        "duration": round(len(x) / RATE, 3),
        "lufs_100ms": round(loudness_short_max(x), 1),
        "lufs_i": round(loudness_integrated(x), 1) if len(x) >= 3 * RATE else None,
        "true_peak": round(true_peak_db(x), 2),
        "crest": round(crest_db(x), 1),
        "clip": round(clip_fraction(x), 5),
        "peak": round(float(np.abs(x).max()), 3),
        "density": round(near_peak_density(x), 4),
        "pile": round(pile_ratio(x), 2),
        "onset_ms": round(1000 * onset_index(x) / RATE, 1),
        "peak_ms": round(1000 * int(np.argmax(env)) / RATE, 1),
        # Attaque perçue : temps pour atteindre -6 dB de la crête. Un « ting » métallique y est en
        # 1 ms, même si sa crête exacte arrive 40 ms plus tard sur une résonance.
        "attack_ms": round(1000 * int(np.argmax(env >= env.max() * 0.5)) / RATE, 1),
        "centroid": round(centroid_hz(x)),
        "flatness": round(flatness(x), 3),
        "seam": round(seam_jump(x), 1) if loop else None,
    }


def flatness(x: np.ndarray) -> float:
    """Platitude spectrale (0 = une note pure, 1 = un bruit blanc), sur les 100 ms du début :
    un « ting » métallique est tonal, un souffle ne l'est pas."""
    m = x[: int(0.1 * RATE)].mean(axis=1)
    spec = np.abs(np.fft.rfft(m * np.hanning(len(m)))) + 1e-12
    return float(np.exp(np.log(spec).mean()) / spec.mean())


def shape(x: np.ndarray, kind: str, max_s: float | None, onset_db: float = ONSET_BELOW_PEAK_DB) -> np.ndarray:
    """Coupe la tête (sauf boucle), borne la durée, fond l'entrée et la sortie. `onset_db` : écart
    à la crête du seuil d'attaque (combat : 18 dB, pour qu'un frottement avant le claquement ne
    retarde pas le coup)."""
    if kind == "music":
        return x
    start = onset_index(x, onset_db)
    # Voix : 15 ms avant l'attaque pour ne pas manger une consonne douce ; effets : 0,5 ms.
    start = max(0, start - int((0.015 if kind == "voice" else 0.0005) * RATE))
    y = x[start:].copy()
    if max_s:
        y = y[: int(max_s * RATE)]
    # Queue : on coupe ce qui reste sous -60 dB de la crête.
    env = np.abs(y).max(axis=1)
    above = np.nonzero(env >= env.max() * 10 ** (-60 / 20))[0]
    if len(above):
        y = y[: above[-1] + 1]
    fin = min(int(0.0005 * RATE), len(y))
    y[:fin] *= np.linspace(0, 1, fin)[:, None]
    fout = min(int(0.04 * RATE), len(y) // 4)
    if fout > 0:
        y[-fout:] *= np.linspace(1, 0, fout)[:, None]
    return y


def gain_for(m: dict, kind: str, target_lufs: float, ceiling_db: float) -> tuple[float, bool]:
    """Gain qui amène la sonie à la cible, plafonné par la crête vraie. Rend (gain, plafonné)."""
    loud = m["lufs_i"] if kind == "music" and m["lufs_i"] is not None else m["lufs_100ms"]
    g = target_lufs - loud
    over = m["true_peak"] + g - ceiling_db
    if over > 0:
        return g - over, True
    return g, False


def write(path: Path, x: np.ndarray, kind: str) -> None:
    pcm = np.clip(np.round(x * 32767), -32768, 32767).astype(np.int16)
    if kind == "music":
        tmp = path.with_suffix(".tmp.wav")
        wavfile.write(tmp, RATE, pcm)
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(tmp), "-c:a", "libvorbis",
                        "-q:a", "6", str(path)], check=True)
        tmp.unlink()
    else:
        wavfile.write(path, RATE, pcm[:, 0] if pcm.shape[1] == 1 else pcm)

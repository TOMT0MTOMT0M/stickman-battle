#!/usr/bin/env python3
"""
Génère les sons de Stickman Battle avec ElevenLabs (spec 012) : effets et boucles de musique par
l'API d'effets sonores, voix d'annonceur par la synthèse vocale.

Usage :
  python generate.py --list                 # sons, candidats, choix en place, crédits estimés
  python generate.py                        # complète chaque son à son nombre de candidats (n)
  python generate.py touche parade -n 6     # seulement ces sons, 6 candidats chacun
  python generate.py --dry-run              # montre les demandes sans appeler l'API
  python generate.py --reprocess            # refait les fichiers traités depuis les sources reçues
  python generate.py --auto-pick [--force]  # choisit sur mesures (README, « Choix ») et copie
  python generate.py --pick touche out/touche/xxx.wav [--slot 1]   # impose un choix
  python generate.py --page                 # out/ecoute.html : tous les candidats et leurs mesures
  python generate.py --sheet                # out/formes-*.png : formes d'onde, pour vérifier à l'œil

Clé : variable d'environnement ELEVENLABS_API_KEY (lue aussi dans le registre sous Windows).
Jamais affichée. Traitement : audio.py (coupe, sonie, crête vraie, jamais de compresseur).
"""

from __future__ import annotations

import argparse
import base64
import json
import os
import shutil
import sys
import urllib.error
import urllib.request
from datetime import datetime
from pathlib import Path

import audio

try:
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
except Exception:
    pass

HERE = Path(__file__).resolve().parent
PROMPTS = HERE / "prompts.json"
OUT = HERE / "out"
LOG = HERE / "generation-log.jsonl"
CHOICES = HERE / "choix.md"
GAME = HERE.parent.parent / "godot" / "sons"
SFX_API = "https://api.elevenlabs.io/v1/sound-generation?output_format=mp3_44100_128"
TTS_API = "https://api.elevenlabs.io/v1/text-to-speech/{voice}?output_format=mp3_44100_128"
SFX_MODEL = "eleven_text_to_sound_v2"
TTS_MODEL = "eleven_multilingual_v2"
CREDITS_PER_SECOND = 40
# Source saturée : plus de 5 % des échantillons actifs à moins de 6 dB de la crête ET entassée contre
# sa crête (audio.pile_ratio au-dessus de 1), que la crête dépasse 0 dBFS ou non. Les débordements du
# MP3 au-delà de 0 dBFS ne prouvent rien : presque toutes les sources en ont (l'API rend des niveaux
# au-delà de la pleine échelle, qu'on ramène sans perte en flottants). Un souffle est dense par
# nature, sans s'entasser.
SATURATED_DENSITY = 0.05
# Souffles de combat (coup, plongeant) : ils montent par nature, pas d'exigence d'attaque.
SLOW_ATTACK = ("coup", "plongeant")
# Combat : seuil d'attaque à 18 dB sous la crête (au lieu de 30) ; un frottement qui précède le
# claquement est coupé, le coup tombe sur le premier échantillon.
COMBAT_ONSET_DB = 18.0


def api_key() -> str:
    key = os.environ.get("ELEVENLABS_API_KEY", "")
    if not key and sys.platform == "win32":
        import winreg

        try:
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, "Environment") as k:
                key = winreg.QueryValueEx(k, "ELEVENLABS_API_KEY")[0]
        except OSError:
            key = ""
    if not key:
        sys.exit("ELEVENLABS_API_KEY absente.")
    return key


def load() -> dict:
    return json.loads(PROMPTS.read_text(encoding="utf-8"))


def ext(sound: dict) -> str:
    return ".ogg" if sound["kind"] == "music" else ".wav"


def channels(sound: dict) -> int:
    return 2 if sound["kind"] == "music" else 1


def wanted(sound: dict, cfg: dict) -> int:
    return len(cfg["voices"]) if sound["kind"] == "voice" else sound.get("n", 3)


def cost(sound: dict) -> float:
    if sound["kind"] == "voice":
        return len(sound["text"])
    return sound["duration"] * CREDITS_PER_SECOND


def post(url: str, payload: dict, key: str) -> bytes:
    req = urllib.request.Request(url, data=json.dumps(payload).encode(), method="POST",
                                 headers={"xi-api-key": key, "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=180) as r:
            return r.read()
    except urllib.error.HTTPError as e:
        raise RuntimeError(f"HTTP {e.code} : {e.read()[:300].decode(errors='replace')}") from None


def request(sound: dict, cfg: dict, index: int) -> tuple[str, dict]:
    if sound["kind"] == "voice":
        voice = cfg["voices"][index % len(cfg["voices"])]
        return TTS_API.format(voice=voice["id"]), {
            "text": sound["text"], "model_id": TTS_MODEL, "language_code": sound["lang"],
            "voice_settings": {"stability": 0.45, "similarity_boost": 0.8, "style": 0.35},
        }
    style = cfg["style"]["music" if sound["kind"] == "music" else "sfx"]
    return SFX_API, {
        "text": f"{sound['prompt']}, {style}", "model_id": SFX_MODEL,
        "duration_seconds": sound["duration"], "prompt_influence": 0.6 if sound["kind"] == "sfx" else 0.45,
        "loop": bool(sound.get("loop")),
    }


def process(raw: Path, sound: dict, cfg: dict) -> dict:
    """Source -> fichier traité à côté d'elle, plus ses mesures (.json). Rend les mesures."""
    fam = cfg["families"][sound["family"]]
    x = audio.decode(raw, channels(sound))
    src = audio.measure(x, loop=bool(sound.get("loop")))
    onset_db = (COMBAT_ONSET_DB if sound["family"] == "combat" and sound["id"] not in SLOW_ATTACK
                else audio.ONSET_BELOW_PEAK_DB)
    y = audio.shape(x, sound["kind"], sound.get("max_s"), sound.get("onset_db", onset_db))
    pre = audio.measure(y, loop=bool(sound.get("loop")))
    gain, capped = audio.gain_for(pre, sound["kind"], fam["lufs"], fam["ceiling"])
    y = y * 10 ** (gain / 20)
    out = raw.with_suffix(ext(sound))
    audio.write(out, y, sound["kind"])
    final = audio.measure(audio.decode(out, channels(sound)), loop=bool(sound.get("loop")))
    m = {"file": out.name, "source_clip": src["clip"], "source_crest": src["crest"],
         "source_peak": src["peak"], "source_density": src["density"], "source_pile": src["pile"], "gain": round(gain, 1), "capped": capped, **final}
    raw.with_suffix(".json").write_text(json.dumps(m), encoding="utf-8")
    return m


def generate(sound: dict, cfg: dict, key: str, index: int) -> None:
    url, payload = request(sound, cfg, index)
    data = post(url, payload, key)
    folder = OUT / sound["id"]
    folder.mkdir(parents=True, exist_ok=True)
    stamp = datetime.now().strftime("%Y%m%d-%H%M%S-%f")
    tag = f"-v{index % len(cfg['voices'])}" if sound["kind"] == "voice" else ""
    raw = folder / f"{stamp}{tag}.mp3"
    raw.write_bytes(data)
    m = process(raw, sound, cfg)
    with LOG.open("a", encoding="utf-8") as f:
        f.write(json.dumps({"id": sound["id"], "request": payload.get("text"), **m}) + "\n")
    print(f"  {sound['id']:22} {m['file']}  {fmt(m)}")


def fmt(m: dict) -> str:
    loud = (f"{m['lufs_i']} LUFS-I" if m.get("lufs_i") is not None and m["duration"] > 5
            else f"{m['lufs_100ms']} LUFS (100 ms)")
    return (f"{m['duration']} s, {loud}, crête {m['true_peak']} dBTP, crête/eff {m['crest']} dB, "
            f"début {m['onset_ms']} ms, -6 dB de la crête à {m['attack_ms']} ms, crête à {m['peak_ms']} ms, "
            f"source : crête {m['source_peak']}, densité {m['source_density']:.1%}"
            + (", gain plafonné" if m["capped"] else "") + (f", saut à la jointure x{m['seam']}" if m.get("seam") is not None else ""))


def candidates(sid: str) -> list[dict]:
    folder = OUT / sid
    if not folder.exists():
        return []
    out = []
    for j in sorted(folder.glob("*.json")):
        m = json.loads(j.read_text(encoding="utf-8"))
        m["path"] = folder / m["file"]
        if m["path"].exists():
            out.append(m)
    return out


def rejected(m: dict, sound: dict, cfg: dict) -> str | None:
    if m["source_density"] > SATURATED_DENSITY and m["source_pile"] > 1.0:
        return "source saturée"
    if m["crest"] < cfg["min_crest"][sound["kind"]]:
        return "trop compressé ou saturé"
    if sound["family"] == "combat" and sound["id"] not in SLOW_ATTACK and m["attack_ms"] > 5:
        return "attaque molle (plus de 5 ms pour arriver à -6 dB de la crête)"
    if m["duration"] < 0.03:
        return "vide"
    if sound["kind"] == "music" and m["seam"] is not None and m["seam"] > 10:
        return "jointure de boucle audible"
    return None


def score(m: dict, sound: dict, cfg: dict) -> float:
    """Plus haut = meilleur. Combat et menus : attaque la plus franche ; musique : dynamique et
    jointure ; voix : la voix préférée (la première) ; le reste : la dynamique la plus naturelle."""
    if sound["kind"] == "voice":
        return 1.0 if int(m["file"].split("-v")[-1].split(".")[0]) == cfg["announcer_voice"] else 0.0
    if sound["kind"] == "music":
        return m["crest"] - (m["seam"] or 0) / 2
    if sound["family"] in ("combat", "menus") or (sound["family"] == "partie" and sound["duration"] <= 0.7):
        return -m["attack_ms"] / 2 + m["crest"] / 2
    return m["crest"]


def ranked(sound: dict, cfg: dict) -> list[dict]:
    ok = [m for m in candidates(sound["id"]) if not rejected(m, sound, cfg)]
    return sorted(ok, key=lambda m: score(m, sound, cfg), reverse=True)


def target(sound: dict, slot: int) -> Path:
    name = sound["id"] if sound["variants"] == 1 else f"{sound['id']}_{slot}"
    return GAME / f"{name}{ext(sound)}"


def pick(sound: dict, src: Path, slot: int) -> None:
    GAME.mkdir(parents=True, exist_ok=True)
    dst = target(sound, slot)
    shutil.copyfile(src, dst)
    print(f"  {dst.name:28} <- {src.relative_to(HERE)}")


def write_choices(cfg: dict) -> None:
    rows = ["| Son | Famille | Fichier dans le jeu | Candidat | Mesures |", "|---|---|---|---|---|"]
    for s in cfg["sounds"]:
        in_game = {target(s, k).read_bytes(): target(s, k).name
                   for k in range(1, s["variants"] + 1) if target(s, k).exists()}
        for m in candidates(s["id"]):
            name = in_game.get(m["path"].read_bytes())
            if name:
                rows.append(f"| {s['id']} | {s['family']} | `{name}` | `{m['file']}` | {fmt(m)} |")
    CHOICES.write_text("# Choix des sons (généré par `generate.py --auto-pick`)\n\n"
                       "Mesures du fichier gardé : sonie (la plus forte sur 100 ms, ou LUFS-I = "
                       "intégrée pour la musique), crête vraie, facteur de crête (crête sur valeur "
                       "efficace de la partie active), position de l'attaque et de la crête depuis le "
                       "début du fichier, crête et densité près de la crête de la source (saturation).\n\n" + "\n".join(rows) + "\n",
                       encoding="utf-8")


def page(cfg: dict) -> Path:
    sections = []
    for s in cfg["sounds"]:
        in_game = {target(s, k).read_bytes(): target(s, k).name
                   for k in range(1, s["variants"] + 1) if target(s, k).exists()}
        items = []
        for m in candidates(s["id"]):
            data = m["path"].read_bytes()
            mime = "audio/ogg" if m["path"].suffix == ".ogg" else "audio/wav"
            why = rejected(m, s, cfg)
            tag = (f"<b>dans le jeu : {in_game[data]}</b>" if data in in_game
                   else f"<i>écarté : {why}</i>" if why else "")
            items.append(f"<div><code>{m['file']}</code> {tag}<br><small>{fmt(m)}</small><br>"
                         f"<audio controls preload=none {'loop' if s.get('loop') else ''} "
                         f"src='data:{mime};base64,{base64.b64encode(data).decode()}'></audio></div>")
        what = s.get("prompt") or f"« {s['text']} » ({s['lang']})"
        sections.append(f"<h2>{s['id']} <small>{s['family']}, {s['hook']}</small></h2><p>{what}</p>"
                        f"<div class=g>{''.join(items) or 'aucun candidat'}</div>")
    html = ("<!DOCTYPE html><meta charset=utf-8><title>Sons de Stickman Battle</title><style>"
            "body{font:14px system-ui;margin:16px;background:#1e2230;color:#eee}h2{margin:22px 0 2px}"
            "small{color:#9aa}p{color:#bbb;margin:0 0 6px}.g{display:flex;flex-wrap:wrap;gap:14px}"
            ".g div{max-width:430px}code{color:#9aa}b{color:#facc15}i{color:#f97316}</style>"
            "<h1>Sons de Stickman Battle (spec 012, ElevenLabs, plan gratuit)</h1>"
            "<p>En jaune : les fichiers dans le jeu. Changer un choix : <code>python generate.py "
            "--pick ID out/ID/fichier</code>.</p>" + "".join(sections))
    OUT.mkdir(exist_ok=True)
    path = OUT / "ecoute.html"
    path.write_text(html, encoding="utf-8")
    return path


def sheet(cfg: dict) -> list[Path]:
    import matplotlib

    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    paths = []
    for fam in cfg["families"]:
        sounds = [s for s in cfg["sounds"] if s["family"] == fam and candidates(s["id"])]
        if not sounds:
            continue
        cols = max(len(candidates(s["id"])) for s in sounds)
        fig, axes = plt.subplots(len(sounds), cols, figsize=(3.2 * cols, 1.5 * len(sounds)), squeeze=False)
        for r, s in enumerate(sounds):
            picked = {target(s, k).read_bytes() for k in range(1, s["variants"] + 1) if target(s, k).exists()}
            for c in range(cols):
                ax = axes[r][c]
                ax.axis("off")
                cands = candidates(s["id"])
                if c >= len(cands):
                    continue
                m = cands[c]
                x = audio.decode(m["path"], 1)[:, 0]
                t = [i / audio.RATE for i in range(len(x))]
                why = rejected(m, s, cfg)
                color = "#facc15" if m["path"].read_bytes() in picked else ("#f97316" if why else "#22d3ee")
                ax.plot(t, x, lw=0.4, color=color)
                ax.set_ylim(-1, 1)
                ax.set_title(f"{s['id']} #{c} {m['crest']}dB {m['lufs_100ms']}L {m['peak_ms']}ms", fontsize=7)
        fig.tight_layout()
        p = OUT / f"formes-{fam}.png"
        fig.savefig(p, dpi=80, facecolor="#1e2230")
        plt.close(fig)
        paths.append(p)
    return paths


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("ids", nargs="*")
    p.add_argument("-n", type=int)
    p.add_argument("--list", action="store_true")
    p.add_argument("--dry-run", action="store_true")
    p.add_argument("--auto-pick", action="store_true")
    p.add_argument("--force", action="store_true", help="avec --auto-pick : remplace les choix en place")
    p.add_argument("--pick", nargs=2, metavar=("ID", "FICHIER"))
    p.add_argument("--slot", type=int, default=1)
    p.add_argument("--page", action="store_true")
    p.add_argument("--sheet", action="store_true")
    p.add_argument("--reprocess", action="store_true")
    a = p.parse_args()
    cfg = load()
    by_id = {s["id"]: s for s in cfg["sounds"]}
    unknown = [i for i in a.ids + ([a.pick[0]] if a.pick else []) if i not in by_id]
    if unknown:
        sys.exit(f"Sons inconnus : {unknown}. Voir --list.")
    chosen = [by_id[i] for i in a.ids] if a.ids else cfg["sounds"]
    count = (lambda s: a.n) if a.n else (lambda s: wanted(s, cfg))

    if a.list:
        total = 0.0
        for s in chosen:
            have = len(candidates(s["id"]))
            total += max(0, count(s) - have) * cost(s)
            picked = [target(s, k).name for k in range(1, s["variants"] + 1) if target(s, k).exists()]
            print(f"{s['id']:24} {have}/{count(s)} candidats, choisis {picked or '-'}")
        print(f"crédits pour compléter : environ {total:.0f}")
        return
    if a.pick:
        pick(by_id[a.pick[0]], Path(a.pick[1]).resolve(), a.slot)
        write_choices(cfg)
        return
    if a.auto_pick:
        for s in chosen:
            best = ranked(s, cfg)
            if len(best) < s["variants"]:
                print(f"  {s['id']} : {len(best)} candidat(s) acceptable(s) pour {s['variants']} place(s)")
            for k, m in enumerate(best[: s["variants"]], start=1):
                if a.force or not target(s, k).exists():
                    pick(s, m["path"], k)
        write_choices(cfg)
        return
    if a.reprocess:
        for s in chosen:
            for raw in sorted((OUT / s["id"]).glob("*.mp3")) if (OUT / s["id"]).exists() else []:
                print(f"  {s['id']:22} {fmt(process(raw, s, cfg))}")
        return
    if a.page:
        print(page(cfg))
        return
    if a.sheet:
        for path in sheet(cfg):
            print(path)
        return

    key = "" if a.dry_run else api_key()
    for s in chosen:
        have = len(candidates(s["id"]))
        for i in range(have, count(s)):
            if a.dry_run:
                print(s["id"], request(s, cfg, i))
                continue
            try:
                generate(s, cfg, key, i)
            except RuntimeError as e:  # un candidat raté n'arrête pas les autres
                print(f"  {s['id']} : échec, {e}")


if __name__ == "__main__":
    main()

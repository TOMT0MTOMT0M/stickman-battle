#!/usr/bin/env python3
"""
Génère les sons provisoires de Stickman Battle avec l'API d'effets sonores d'ElevenLabs.

Usage :
  python generate.py --list                   # sons, crédits estimés, choix en place
  python generate.py -n 3                     # 3 candidats de chaque son qui en a moins de 3
  python generate.py touche parade -n 4       # seulement ces sons
  python generate.py --dry-run                # montre les prompts sans appeler l'API
  python generate.py --auto-pick              # choisit les premiers candidats des sons sans choix
  python generate.py --pick touche out/touche/xxx.wav [--slot 1]   # change un choix
  python generate.py --page                   # out/ecoute.html : tous les candidats, à écouter

Clé : variable d'environnement ELEVENLABS_API_KEY ; sous Windows, lue aussi dans les variables
de l'utilisateur (registre) si la session a été ouverte avant qu'on la pose. Jamais affichée.
Traitement (ffmpeg) : mono 44,1 kHz 16 bits, silence de tête coupé pour que l'attaque tombe
sur le premier échantillon, durée bornée, fondu de sortie, crête ramenée à peak_db.
"""

import argparse
import base64
import json
import os
import shutil
import subprocess
import sys
import urllib.error
import urllib.request
from datetime import datetime
from pathlib import Path

try:
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
except Exception:
    pass

HERE = Path(__file__).resolve().parent
PROMPTS = HERE / "prompts.json"
OUT = HERE / "out"
LOG = HERE / "generation-log.jsonl"
GAME = HERE.parent.parent / "godot" / "sons"
API = "https://api.elevenlabs.io/v1/sound-generation?output_format=mp3_44100_128"
CREDITS_PER_SECOND = 40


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


def run(args: list[str]) -> str:
    r = subprocess.run(args, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if r.returncode != 0:
        raise RuntimeError(r.stderr[-800:])
    return r.stderr


def probe_duration(path: Path) -> float:
    r = subprocess.run(
        ["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", str(path)],
        capture_output=True, text=True,
    )
    return float(r.stdout.strip())


def max_volume(path: Path) -> float:
    err = run(["ffmpeg", "-hide_banner", "-i", str(path), "-af", "volumedetect", "-f", "null", "-"])
    for line in err.splitlines():
        if "max_volume:" in line:
            return float(line.split("max_volume:")[1].split("dB")[0])
    raise RuntimeError("volumedetect sans max_volume")


def process(raw: Path, wav: Path, sound: dict) -> dict:
    """Coupe, borne, fond et normalise. Rend les mesures, pour le choix et le journal."""
    tmp = wav.with_suffix(".tmp.wav")
    # Seuil de tête relatif à la crête : un souffle 30 dB sous la crête n'est pas l'attaque.
    head = max(-45.0, max_volume(raw) - 30.0)
    trim = (
        f"silenceremove=start_periods=1:start_threshold={head:.1f}dB:start_silence=0,"
        f"atrim=0:{sound['max_s']},"
        "areverse,silenceremove=start_periods=1:start_threshold=-55dB:start_silence=0.01,areverse"
    )
    run(["ffmpeg", "-y", "-hide_banner", "-i", str(raw), "-ac", "1", "-ar", "44100", "-af", trim, str(tmp)])
    dur = probe_duration(tmp) if tmp.stat().st_size > 100 else 0.0
    if dur <= 0.0:
        raise RuntimeError(f"{raw.name} : rien au-dessus du seuil de tête, fichier vide")
    fade = min(0.04, dur / 4)
    gain = sound["peak_db"] - max_volume(tmp)
    af = f"afade=t=in:d=0.002,afade=t=out:st={max(0.0, dur - fade):.4f}:d={fade:.4f},volume={gain:.2f}dB"
    run(["ffmpeg", "-y", "-hide_banner", "-i", str(tmp), "-af", af, "-c:a", "pcm_s16le", str(wav)])
    tmp.unlink()
    return {"duration": round(probe_duration(wav), 3), "peak_db": round(max_volume(wav), 1)}


def generate(sound: dict, style: str, key: str) -> Path:
    text = f"{sound['prompt']}, {style}"
    body = json.dumps({"text": text, "duration_seconds": sound["duration"], "prompt_influence": 0.6}).encode()
    req = urllib.request.Request(API, data=body, method="POST",
                                 headers={"xi-api-key": key, "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=120) as r:
            data = r.read()
    except urllib.error.HTTPError as e:
        raise RuntimeError(f"HTTP {e.code} : {e.read()[:300].decode(errors='replace')}") from None
    folder = OUT / sound["id"]
    folder.mkdir(parents=True, exist_ok=True)
    stamp = datetime.now().strftime("%Y%m%d-%H%M%S-%f")
    raw = folder / f"{stamp}.mp3"
    raw.write_bytes(data)
    wav = raw.with_suffix(".wav")
    measures = process(raw, wav, sound)
    with LOG.open("a", encoding="utf-8") as f:
        f.write(json.dumps({"id": sound["id"], "file": wav.name, "text": text, **measures}) + "\n")
    print(f"  {sound['id']} -> {wav.relative_to(HERE)} {measures}")
    return wav


def candidates(sid: str) -> list[Path]:
    return sorted((OUT / sid).glob("*.wav")) if (OUT / sid).exists() else []


def target(sound: dict, slot: int) -> Path:
    name = sound["id"] if sound["variants"] == 1 else f"{sound['id']}_{slot}"
    return GAME / f"{name}.wav"


def pick(sound: dict, src: Path, slot: int) -> None:
    GAME.mkdir(parents=True, exist_ok=True)
    dst = target(sound, slot)
    shutil.copyfile(src, dst)
    print(f"  {dst.relative_to(HERE.parent.parent)} <- {src}")


def page(cfg: dict) -> Path:
    rows = []
    in_game = {f.read_bytes(): f.name for f in GAME.glob("*.wav")} if GAME.exists() else {}
    for s in cfg["sounds"]:
        players = "".join(
            f'<div><code>{c.name}</code>{" <b>dans le jeu : " + in_game[c.read_bytes()] + "</b>" if c.read_bytes() in in_game else ""}<br><audio controls preload="none" '
            f'src="data:audio/wav;base64,{base64.b64encode(c.read_bytes()).decode()}"></audio></div>'
            for c in candidates(s["id"])
        )
        rows.append(f"<h2>{s['id']} <small>({s['group']}, {s['hook']})</small></h2>"
                    f"<p>{s['prompt']}</p><div class=g>{players or 'aucun candidat'}</div>")
    html = ("<!DOCTYPE html><meta charset=utf-8><meta name=viewport content='width=device-width'>"
            "<title>Sons provisoires</title><style>body{font:15px system-ui;margin:16px;background:#111;color:#eee}"
            "h2{margin:24px 0 4px}small{color:#999;font-weight:400}p{color:#bbb;margin:0 0 8px}"
            ".g{display:flex;flex-wrap:wrap;gap:12px}code{font-size:12px;color:#999}b{color:#f5c518;font-size:12px}</style>"
            "<h1>Sons provisoires (ElevenLabs, plan gratuit)</h1>"
            "<p>En gras : les fichiers en place dans le jeu (godot/sons/). Rien n'a encore été écouté.</p>" + "".join(rows))
    path = OUT / "ecoute.html"
    OUT.mkdir(exist_ok=True)
    path.write_text(html, encoding="utf-8")
    return path


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("ids", nargs="*")
    p.add_argument("-n", type=int, default=3)
    p.add_argument("--list", action="store_true")
    p.add_argument("--dry-run", action="store_true")
    p.add_argument("--auto-pick", action="store_true")
    p.add_argument("--pick", nargs=2, metavar=("ID", "WAV"))
    p.add_argument("--slot", type=int, default=1)
    p.add_argument("--page", action="store_true")
    p.add_argument("--reprocess", action="store_true", help="refait les .wav depuis les .mp3, sans crédit")
    a = p.parse_args()
    cfg = load()
    by_id = {s["id"]: s for s in cfg["sounds"]}
    unknown = [i for i in a.ids + ([a.pick[0]] if a.pick else []) if i not in by_id]
    if unknown:
        sys.exit(f"Sons inconnus : {unknown}. Voir --list.")
    chosen = [by_id[i] for i in a.ids] if a.ids else cfg["sounds"]

    if a.list:
        total = 0
        for s in chosen:
            missing = max(0, a.n - len(candidates(s["id"])))
            total += missing * s["duration"] * CREDITS_PER_SECOND
            picked = [target(s, k).name for k in range(1, s["variants"] + 1) if target(s, k).exists()]
            print(f"{s['id']:18} {len(candidates(s['id']))} candidats, choisis {picked or '-'}, {s['hook']}")
        print(f"crédits pour compléter à {a.n} : environ {total:.0f}")
        return
    if a.pick:
        sound = by_id[a.pick[0]]
        if not 1 <= a.slot <= sound["variants"]:
            sys.exit(f"--slot doit aller de 1 à {sound['variants']} pour {sound['id']}.")
        pick(sound, Path(a.pick[1]).resolve(), a.slot)
        return
    if a.auto_pick:
        for s in chosen:
            for k, c in enumerate(candidates(s["id"])[: s["variants"]], start=1):
                if not target(s, k).exists():
                    pick(s, c, k)
        return
    if a.reprocess:
        for s in chosen:
            for raw in sorted((OUT / s["id"]).glob("*.mp3")):
                print(f"  {s['id']} {raw.stem} {process(raw, raw.with_suffix('.wav'), s)}")
        return
    if a.page:
        print(page(cfg))
        return

    key = "" if a.dry_run else api_key()
    for s in chosen:
        for _ in range(max(0, a.n - len(candidates(s["id"])))):
            if a.dry_run:
                print(f"{s['id']}: {s['prompt']}, {cfg['style']} ({s['duration']} s)")
                continue
            try:
                generate(s, cfg["style"], key)
            except RuntimeError as e:  # un candidat raté n'arrête pas les autres
                print(f"  {s['id']} : échec, {e}")


if __name__ == "__main__":
    main()

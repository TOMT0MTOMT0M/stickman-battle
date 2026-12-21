"""Génère des planches d'animation de référence avec Gemini, puis les assemble en GIF.

Les prompts viennent de docs/animations/prompts-gemini.md (blocs ```text id=...```).
La clé est lue dans la variable GEMINI_API_KEY ou dans le fichier .env (ignoré par git).
Sortie : target/animations-gemini/ (hors dépôt). Les GIF ne sont qu'une référence :
l'animation est refaite en code ensuite.

    python scripts/animations/gemini_gif.py idle-run garde-coup
    python scripts/animations/gemini_gif.py --all
    python scripts/animations/gemini_gif.py --prompts-only --all   (prompts complets à coller dans Gemini, sans appel)
"""

import base64
import json
import math
import os
import re
import sys
import urllib.error
import urllib.request
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
PROMPTS = ROOT / "docs" / "animations" / "prompts-gemini.md"
OUT = ROOT / "target" / "animations-gemini"
MODEL = os.environ.get("GEMINI_IMAGE_MODEL", "gemini-3-pro-image")
ENDPOINT = f"https://generativelanguage.googleapis.com/v1beta/models/{MODEL}:generateContent"
SWORD_IDS = {"garde", "garde-coup", "garde-parade", "parade-ratee", "coup-etourdi",
             "garde-choc", "saut-plongeant", "touche", "desarme"}
LOOP_IDS = {"idle", "garde"}
REF_STICKMAN = ROOT / "art" / "nanobanana" / "refs" / "01.jpg"
REF_MOVES = ROOT / "art" / "nanobanana" / "refs" / "02.jpg"
REF_SWORD = ROOT / "docs" / "animations" / "refs-gemini" / "04-poses-sabre-en-jeu.png"


def refs_for(ident: str) -> list[Path]:
    return [REF_STICKMAN, REF_SWORD if ident in SWORD_IDS else REF_MOVES]


def image_part(path: Path) -> dict:
    mime = "image/png" if path.suffix == ".png" else "image/jpeg"
    return {"inlineData": {"mimeType": mime,
                           "data": base64.b64encode(path.read_bytes()).decode("ascii")}}
FRAME_MS = 83  # environ 12 images par seconde : assez pour juger le mouvement
# Grille et format d'image selon le nombre d'images de la planche.
GRIDS = {8: (4, 2, "16:9"), 10: (5, 2, "21:9"), 12: (4, 3, "4:3")}


def api_key() -> str:
    key = os.environ.get("GEMINI_API_KEY")
    env = ROOT / ".env"
    if not key and env.exists():
        for line in env.read_text(encoding="utf-8").splitlines():
            if line.startswith("GEMINI_API_KEY="):
                key = line.split("=", 1)[1].strip()
    if not key:
        sys.exit("GEMINI_API_KEY manquante (variable d'environnement ou .env)")
    return key


def blocks() -> dict[str, str]:
    text = PROMPTS.read_text(encoding="utf-8")
    return {m.group(1): m.group(2).strip()
            for m in re.finditer(r"```text id=([\w-]+)\n(.*?)```", text, re.S)}


def prompt_for(ident: str, all_blocks: dict[str, str]) -> tuple[str, int]:
    specific = all_blocks[ident]
    frames = int(re.search(r"(\d+) frames", specific).group(1))
    cols, rows, _ = GRIDS[frames]
    if ident in SWORD_IDS:
        specific = all_blocks["sword"] + "\n\n" + specific
    style = all_blocks["style"]
    return style.format(frames=frames, cols=cols, rows=rows, specific=specific), frames


def generate(prompt: str, aspect: str, key: str, refs: list[Path]) -> bytes:
    body = {
        "contents": [{"parts": [image_part(r) for r in refs] + [{"text": prompt}]}],
        "generationConfig": {
            "responseModalities": ["IMAGE"],
            "imageConfig": {"aspectRatio": aspect, "imageSize": "2K"},
        },
    }
    request = urllib.request.Request(
        ENDPOINT, data=json.dumps(body).encode("utf-8"), method="POST",
        headers={"Content-Type": "application/json", "x-goog-api-key": key})
    try:
        with urllib.request.urlopen(request, timeout=300) as response:
            data = json.load(response)
    except urllib.error.HTTPError as error:
        sys.exit(f"Gemini a refusé : {error.code} {error.read().decode('utf-8', 'replace')[:500]}")
    for part in data["candidates"][0]["content"]["parts"]:
        if "inlineData" in part:
            return base64.b64decode(part["inlineData"]["data"])
    sys.exit(f"Pas d'image dans la réponse : {json.dumps(data)[:500]}")


def to_gif(sheet_path: Path, ident: str, frames: int) -> Path:
    cols, rows, _ = GRIDS[frames]
    sheet = Image.open(sheet_path).convert("RGB")
    cell_w, cell_h = sheet.width / cols, sheet.height / rows
    cells = []
    for i in range(frames):
        x, y = (i % cols) * cell_w, (i // cols) * cell_h
        cell = sheet.crop((round(x), round(y), round(x + cell_w), round(y + cell_h)))
        cell.save(OUT / f"{ident}-{i + 1:02d}.png")
        cells.append(cell)
    gif = OUT / f"{ident}.gif"
    cells[0].save(gif, save_all=True, append_images=cells[1:], duration=FRAME_MS,
                  loop=0, disposal=2)
    if ident not in LOOP_IDS:
        # Une courte pause sur la dernière image pour lire la fin de la transition.
        durations = [FRAME_MS] * (frames - 1) + [500]
        cells[0].save(gif, save_all=True, append_images=cells[1:], duration=durations,
                      loop=0, disposal=2)
    return gif


def main() -> None:
    all_blocks = blocks()
    idents = [i for i in all_blocks if i not in ("style", "sword")]
    args = sys.argv[1:]
    prompts_only = "--prompts-only" in args
    args = [a for a in args if a != "--prompts-only"]
    wanted = idents if args == ["--all"] else args
    unknown = [w for w in wanted if w not in idents]
    if not wanted or unknown:
        sys.exit(f"Inconnus : {unknown}. Choix : {', '.join(idents)} ou --all")
    OUT.mkdir(parents=True, exist_ok=True)
    key = None if prompts_only else api_key()
    for ident in wanted:
        prompt, frames = prompt_for(ident, all_blocks)
        (OUT / f"{ident}.prompt.txt").write_text(prompt, encoding="utf-8")
        if prompts_only:
            print(f"{ident}: {OUT / (ident + '.prompt.txt')}")
            continue
        sheet = OUT / f"{ident}.png"
        sheet.write_bytes(generate(prompt, GRIDS[frames][2], key, refs_for(ident)))
        print(f"{ident}: {to_gif(sheet, ident, frames)}")


if __name__ == "__main__":
    main()

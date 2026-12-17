#!/usr/bin/env python3
"""
Génère les prototypes visuels de Stickman Battle avec Nano Banana (API Gemini).

Usage :
  python generate.py --list                       # jobs, références, variantes, état
  python generate.py 01 -n 4                      # 4 images du job 01
  python generate.py --pick 01 out/01/xxx.png     # fixe ta référence 01 (copie dans refs/01.png)
  python generate.py --lot 1 -n 2                 # tout le lot 1
  python generate.py 07 --variant 2 -n 3          # 3 images du thème 2 de Sword Art
  python generate.py --all --skip-existing        # reprend là où ça s'est arrêté
  python generate.py 06 --dry-run                 # affiche le prompt sans appeler l'API

Références : un job qui cite une référence (ex. 01) exige refs/01.png, que tu
choisis avec --pick. --auto-ref prend à la place l'image la plus récente de out/01/.
Clé API : GEMINI_API_KEY (variable d'environnement ou fichier .env à côté du script).
"""

import argparse
import json
import mimetypes
import os
import random
import shutil
import sys
import time
from datetime import datetime
from pathlib import Path

try:  # consoles Windows redirigées vers un fichier
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    sys.stderr.reconfigure(encoding="utf-8", errors="replace")
except Exception:
    pass

HERE = Path(__file__).resolve().parent
PROMPTS = HERE / "prompts.json"
OUT = HERE / "out"
REFS = HERE / "refs"
LOG = HERE / "generation-log.jsonl"
IMG_EXT = (".png", ".jpg", ".jpeg", ".webp")

DEFAULT_MODEL = "gemini-3-pro-image"  # Nano Banana Pro
LOTS = {
    "1": ["01", "02", "03", "04", "05"],
    "2": ["06", "07", "08"],
    "3": ["09", "10", "11", "12", "13", "14"],
    "4": ["15", "16"],
}
RETRY_CODES = {429, 500, 502, 503, 504}
BACKOFF = [15, 45, 90]  # secondes, + un peu d'aléa


def load_env():
    env = HERE / ".env"
    if env.exists():
        for line in env.read_text(encoding="utf-8").splitlines():
            line = line.strip()
            if line and not line.startswith("#") and "=" in line:
                k, v = line.split("=", 1)
                os.environ.setdefault(k.strip(), v.strip().strip('"').strip("'"))


def images_in(d):
    return [p for p in d.iterdir() if p.suffix.lower() in IMG_EXT] if d.is_dir() else []


def find_ref(ref_id, auto):
    for ext in IMG_EXT:
        p = REFS / f"{ref_id}{ext}"
        if p.exists():
            return p
    if auto:
        imgs = images_in(OUT / ref_id)
        if imgs:
            return max(imgs, key=lambda p: p.stat().st_mtime)  # la plus récente, pas la première
    return None


def build_parts(cfg, job, variant, refs, types):
    """Texte et images entrelacés : chaque image est précédée de son rôle."""
    roles = cfg.get("ref_roles", {})
    head = [cfg["style"], "", job["prompt"]]
    if variant:
        head += ["", variant]
    text_rules = cfg.get("text_rules")
    if text_rules and job.get("has_text"):
        head += ["", text_rules]
    parts = ["\n".join(head)]
    if refs:
        parts.append("Reference images follow. Use each one ONLY for the role stated just before it; "
                     "the scene itself is defined by the text above.")
        for i, (rid, path) in enumerate(refs, start=1):
            parts.append(f"Reference image {i} — {roles.get(rid, 'visual style reference')}.")
            if types is not None:
                mime = mimetypes.guess_type(path.name)[0] or "image/png"
                parts.append(types.Part.from_bytes(data=path.read_bytes(), mime_type=mime))
            else:
                parts.append(f"[image: {path.relative_to(HERE)}]")
    parts.append(cfg["negative"])
    return parts


def check_prompts(cfg):
    """Signale les guillemets cassés (nombre impair, ou guillemet collé dans un mot comme player"s)."""
    import re
    for j in cfg["jobs"]:
        for s in [j["prompt"]] + j.get("variants", []):
            if s.count('"') % 2 or re.search(r'\w"\w', s):
                print(f"[{j['id']}] ⚠ guillemets suspects dans prompts.json : vérifie ce job")
                break


def already_done(job, vi):
    return any(f"-v{vi}-" in p.name for p in images_in(OUT / job["id"]))


def call_api(client, types, model, parts, aspect, size):
    from google.genai import errors

    img_cfg = {"aspect_ratio": aspect}
    if size:
        img_cfg["image_size"] = size
    attempt = 0
    while True:
        config = types.GenerateContentConfig(
            response_modalities=["TEXT", "IMAGE"],
            image_config=types.ImageConfig(**img_cfg),
        )
        try:
            return client.models.generate_content(model=model, contents=parts, config=config)
        except errors.APIError as e:
            msg = str(e)
            if e.code == 400 and "image_size" in img_cfg and "size" in msg.lower():
                print("  ! taille refusée par ce modèle : nouvel essai sans --size")
                img_cfg.pop("image_size")
                continue
            if e.code in RETRY_CODES and attempt < len(BACKOFF):
                wait = BACKOFF[attempt] + random.uniform(0, 5)
                print(f"  ! {e.code} ({'quota' if e.code == 429 else 'serveur'}) — nouvel essai dans {wait:.0f} s")
                time.sleep(wait)
                attempt += 1
                continue
            print(f"  ✗ erreur {e.code} : {msg[:300]}")
            return None
        except Exception as e:  # réseau
            if attempt < len(BACKOFF):
                wait = BACKOFF[attempt]
                print(f"  ! {e.__class__.__name__} — nouvel essai dans {wait} s")
                time.sleep(wait)
                attempt += 1
                continue
            print(f"  ✗ abandon : {e}")
            return None


def save_response(resp, job, vi, k):
    saved, texts, reasons = [], [], []
    for cand in (resp.candidates or []):
        if cand.finish_reason:
            reasons.append(str(cand.finish_reason))
        for part in ((cand.content.parts if cand.content else None) or []):
            if getattr(part, "inline_data", None) and part.inline_data.data:
                d = OUT / job["id"]
                d.mkdir(parents=True, exist_ok=True)
                stamp = datetime.now().strftime("%Y%m%d-%H%M%S")
                ext = mimetypes.guess_extension(part.inline_data.mime_type or "image/png") or ".png"
                path = d / f"{job['id']}-{job['name']}-v{vi}-{stamp}-{k}{len(saved)}{ext}"
                path.write_bytes(part.inline_data.data)
                saved.append(path)
            elif getattr(part, "text", None):
                texts.append(part.text)
    if resp.prompt_feedback and getattr(resp.prompt_feedback, "block_reason", None):
        reasons.append(f"prompt bloqué : {resp.prompt_feedback.block_reason}")
    return saved, texts, reasons


def main():
    ap = argparse.ArgumentParser(description="Prototypes visuels Stickman Battle via Nano Banana")
    ap.add_argument("ids", nargs="*", help="ids des jobs (ex : 01 02)")
    ap.add_argument("--all", action="store_true", help="tous les jobs, dans l'ordre")
    ap.add_argument("--lot", choices=sorted(LOTS), help="un lot entier")
    ap.add_argument("-n", type=int, default=1, help="images par job ou par variante (défaut 1)")
    ap.add_argument("--variant", type=int, help="une seule variante (1, 2, 3…)")
    ap.add_argument("--model", default=DEFAULT_MODEL, help=f"modèle (défaut {DEFAULT_MODEL})")
    ap.add_argument("--size", default="2K", help="1K, 2K ou 4K ; '' pour laisser le modèle choisir")
    ap.add_argument("--skip-existing", action="store_true", help="saute une variante qui a déjà une image")
    ap.add_argument("--auto-ref", action="store_true", help="sans refs/<id>, prend l'image la plus récente de out/<id>/")
    ap.add_argument("--allow-missing-refs", action="store_true", help="génère même si une référence manque")
    ap.add_argument("--pick", nargs=2, metavar=("ID", "FICHIER"), help="copie FICHIER en refs/ID.png")
    ap.add_argument("--list", action="store_true", help="liste les jobs et leur état")
    ap.add_argument("--dry-run", action="store_true", help="affiche le prompt sans appeler l'API")
    args = ap.parse_args()

    cfg = json.loads(PROMPTS.read_text(encoding="utf-8"))
    jobs = {j["id"]: j for j in cfg["jobs"]}
    check_prompts(cfg)

    if args.pick:
        rid, src = args.pick
        src = Path(src)
        if rid not in jobs or not src.is_file():
            sys.exit(f"--pick : id inconnu ou fichier introuvable ({rid}, {src})")
        REFS.mkdir(exist_ok=True)
        for old in REFS.glob(f"{rid}.*"):
            old.unlink()
        dst = REFS / f"{rid}{src.suffix.lower()}"
        shutil.copyfile(src, dst)
        print(f"Référence {rid} → {dst.relative_to(HERE)}")
        return

    if args.list:
        for j in cfg["jobs"]:
            v = len(j.get("variants", [])) or 1
            n = len(images_in(OUT / j["id"]))
            ref = "oui" if find_ref(j["id"], False) else "-"
            print(f"{j['id']}  {j['name']:<24} refs={','.join(j['refs']) or '-':<8} "
                  f"variantes={v}  images={n:<3} choisie={ref}")
        return

    ids = list(jobs) if args.all else (LOTS[args.lot] if args.lot else args.ids)
    if not ids:
        ap.print_help()
        return
    unknown = [i for i in ids if i not in jobs]
    if unknown:
        sys.exit(f"Jobs inconnus : {unknown}. Fais --list.")

    client = types = None
    if not args.dry_run:
        load_env()
        if not os.environ.get("GEMINI_API_KEY"):
            sys.exit("GEMINI_API_KEY manquante : exporte-la ou crée un fichier .env (GEMINI_API_KEY=...).")
        from google import genai
        from google.genai import types as _types
        types = _types
        client = genai.Client(api_key=os.environ["GEMINI_API_KEY"])

    for jid in ids:
        job = jobs[jid]
        refs, missing = [], []
        for r in job["refs"]:
            p = find_ref(r, args.auto_ref)
            refs.append((r, p)) if p else missing.append(r)
        if missing:
            hint = " ".join(f"--pick {m} <image>" for m in missing)
            if not (args.allow_missing_refs or args.dry_run):
                print(f"[{jid}] ✗ référence(s) manquante(s) {missing} : choisis-les d'abord ({hint}), "
                      f"ou relance avec --auto-ref / --allow-missing-refs. Job sauté.")
                continue
            print(f"[{jid}] ⚠ référence(s) manquante(s) {missing}, je continue sans.")

        variants = job.get("variants") or [None]
        for vi, variant in enumerate(variants, start=1):
            if args.variant and vi != args.variant:
                continue
            label = f" variante {vi}/{len(variants)}" if variant else ""
            if args.skip_existing and already_done(job, vi):
                print(f"[{jid}] {job['name']}{label} — déjà générée, sautée")
                continue
            parts = build_parts(cfg, job, variant, refs, types)
            if args.dry_run:
                print(f"--- [dry-run] {jid}{label} ---")
                print("\n".join(p for p in parts if isinstance(p, str)), "\n")
                continue
            for k in range(args.n):
                print(f"[{jid}] {job['name']}{label} — image {k + 1}/{args.n}")
                resp = call_api(client, types, args.model, parts, job.get("aspect", "16:9"), args.size or None)
                if resp is None:
                    continue
                saved, texts, reasons = save_response(resp, job, vi, k)
                for p in saved:
                    print(f"  → {p.relative_to(HERE)}")
                if not saved:
                    print(f"  ! aucune image. {' | '.join(reasons)} {' '.join(texts)[:300]}")
                usage = getattr(resp, "usage_metadata", None)
                with LOG.open("a", encoding="utf-8") as f:
                    f.write(json.dumps({
                        "time": datetime.now().isoformat(timespec="seconds"),
                        "job": jid, "variant": vi, "model": args.model, "size": args.size,
                        "refs": [str(p.relative_to(HERE)) for _, p in refs],
                        "files": [str(p.relative_to(HERE)) for p in saved],
                        "finish": reasons, "text": " ".join(texts)[:500],
                        "tokens": getattr(usage, "total_token_count", None) if usage else None,
                        "prompt": "\n".join(p for p in parts if isinstance(p, str)),
                    }, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()

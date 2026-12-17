#!/usr/bin/env python3
"""Régénère prompts-a-coller.md (version copier-coller pour l'app Gemini) à partir de prompts.json."""
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
c = json.loads((HERE / "prompts.json").read_text(encoding="utf-8"))
roles = c["ref_roles"]
J = {j["id"]: j for j in c["jobs"]}
order = ["01", "03", "04", "07", "02", "05", "06", "08", "09", "10", "11", "12", "13", "14", "15", "16"]

out = ["# Prompts à coller dans Gemini (Nano Banana)", "",
       "Mode d'emploi :",
       "- Un nouveau chat par image : un chat qui a déjà généré d'autres images dérive vers elles. Pour retoucher une image, reste dans son chat.",
       "- Joins les images de référence indiquées, dans l'ordre, AVANT d'envoyer le prompt.",
       "- Ordre conseillé : 01 → choisis ta planche → 03 et 04 → 07 → le reste.",
       "- Si Gemini répond par du texte au lieu d'une image, ajoute : « Génère l'image maintenant. »", ""]
for jid in order:
    j = J[jid]
    variants = j.get("variants") or [None]
    for vi, v in enumerate(variants, 1):
        out.append(f"## {jid} — {j['name']}" + (f" (variante {vi}/{len(variants)})" if v else ""))
        out.append("")
        out.append("Images à joindre, dans cet ordre : " + ", ".join(f"ta {r} choisie" for r in j["refs"])
                   if j["refs"] else "Aucune image à joindre.")
        out.append("")
        body = [f"Generate one image, aspect ratio {j.get('aspect', '16:9')}, landscape.", "", c["style"], "", j["prompt"]]
        if v:
            body += ["", v]
        if j.get("has_text"):
            body += ["", c["text_rules"]]
        if j["refs"]:
            body += ["", "The attached images are references, in this order:"]
            body += [f"- Attached image {i}: {roles.get(r, 'visual style reference')}." for i, r in enumerate(j["refs"], 1)]
            body.append("Use each reference ONLY for its stated role; the scene is defined by the text above.")
        body += ["", c["negative"]]
        out += ["```", *body, "```", ""]
(HERE / "prompts-a-coller.md").write_text("\n".join(out), encoding="utf-8")
print("prompts-a-coller.md régénéré")

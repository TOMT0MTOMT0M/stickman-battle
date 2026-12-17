# Prototypes visuels — Nano Banana

16 images pour fixer la DA de Stickman Battle, en 4 lots. Les décisions tirées de ces images sont dans docs/guide-de-style.md.

## Installation (une fois)

```bash
python -m venv .venv
# Windows : .venv\Scripts\activate    Linux/Mac : source .venv/bin/activate
pip install google-genai
```

Crée un fichier `.env` à côté du script :

```
GEMINI_API_KEY=ta_cle_ici
```

La clé se crée sur Google AI Studio. La génération d'images est payante à l'usage : lance `-n 1` d'abord.

## Workflow

L'ordre compte : la planche du stickman (01) sert de référence aux autres images. Un job qui cite une référence refuse de tourner tant que tu ne l'as pas choisie.

1. `python generate.py 01 -n 4` : 4 versions de la planche.
2. `python generate.py --pick 01 out/01/<la-meilleure>.png` : elle devient `refs/01.png`.
3. `python generate.py --lot 1 -n 2` : kit de mouvement, code couleur, sabre, mort.
4. `--pick 03 …` et `--pick 04 …` : ils servent aux jeux.
5. `python generate.py --lot 2` : Flow (2 thèmes), Sword Art (3 thèmes), Last Stand.
6. Lot 3 dans l'ordre : 09, puis `--pick 09 …`, puis 10, puis `--pick 10 …`, puis 11 à 14.
7. `python generate.py --lot 4`.

Après une coupure, `--skip-existing` reprend sans régénérer ce qui existe déjà.

## Commandes utiles

| Commande | Effet |
| --- | --- |
| `python generate.py --list` | les 16 jobs, leurs références, le nombre d'images et la référence choisie |
| `python generate.py 07 --variant 2 -n 3` | 3 images du thème 2 de Sword Art |
| `python generate.py 06 --dry-run` | le prompt complet, sans appeler l'API |
| `python generate.py 11 --model gemini-3.1-flash-image` | Nano Banana 2, moins cher, pour itérer vite |
| `python generate.py 09 --size 4K` | sortie en 4K |
| `--auto-ref` | sans `refs/<id>`, prend l'image la plus récente de `out/<id>/` |
| `--allow-missing-refs` | génère même sans référence |

Modèle par défaut : `gemini-3-pro-image` (Nano Banana Pro), le plus fiable pour le texte à l'écran.

Le script réessaie seul sur les erreurs de quota (429) et de serveur (5xx), avec une attente croissante. Il abandonne tout de suite sur une erreur qui ne passera pas (clé invalide, modèle inconnu). Si un modèle refuse la taille demandée, il réessaie sans.

## Modifier un prompt

Tout est dans `prompts.json` :

- `style` : le bloc commun ajouté à chaque image (trait, palette, règle des couleurs). Change-le ici, pas dans chaque job.
- `negative` : ce qu'on interdit partout.
- `ref_roles` : le rôle de chaque image de référence. Chaque image est envoyée précédée de son rôle, pour que le modèle ne prenne d'elle que ce qu'il faut.
- `text_rules` : les règles de texte ajoutées aux jobs qui affichent du texte.
- `jobs[].prompt` : la scène ; `jobs[].variants` : une image par variante de thème ; `jobs[].refs` : les images de référence.

Chaque génération est notée dans `generation-log.jsonl` : prompt exact, références, fichiers, raison de fin et tokens consommés.

## Limites

Nano Banana garde mal un trait parfaitement régulier d'une image à l'autre. Ces images servent à trancher la direction artistique. Les vrais assets seront dessinés par le code.

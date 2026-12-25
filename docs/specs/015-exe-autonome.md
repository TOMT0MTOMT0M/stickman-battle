# 015 — Un `.exe` autonome pour Windows

## But

Tom lance **une commande** et obtient un dossier à double-cliquer, sans Godot ni Rust à côté. Ce dossier servira au launcher.

```
bash scripts/dev/export-windows.sh
```

Il sort dans `.studio/export/stickman-battle-<commit>/` (hors de git) :

```
StickmanBattle.exe   jeu et moteur, données intégrées (environ 113 Mo)
sb_godot.dll         les règles en Rust, avec Steam (environ 5 Mo)
steam_api64.dll      (0,3 Mo)
version.txt          commit, SIM_VERSION, date
```

Double-clic : le jeu ouvre les menus. Les arguments restent possibles après `--`.

## Comment

Le script exporte une **copie** du commit (`git archive HEAD godot`) dans un dossier de travail sous `target/export/`. Dans la copie seulement : les deux `.dll` dans `bin/`, un `.gdextension` qui pointe dessus (avec `[dependencies]` pour `steam_api64.dll`), le preset, et l'écran de démarrage sans logo Godot. Une seule compilation, en release, avec la feature `steam` et `+crt-static` ; l'éditeur charge la même `.dll` pendant l'export.

Essai du 25 décembre 2026 : cette voie marche. Un `.gdextension` qui pointe hors de `res://` donne un export au code 0 dont le jeu ne démarre pas.

## Critères de réussite

1. La commande unique produit les quatre fichiers, et rien d'autre. Elle s'arrête avec un message si l'arbre a des changements non commités, si le modèle d'export manque, ou si le dossier de ce commit existe déjà (`--refaire` le remplace). Un export raté ne laisse aucun dossier.
2. Le journal de l'export ne contient ni `ERROR` ni `WARNING`.
3. `dumpbin /dependents` sur `sb_godot.dll` ne montre ni `VCRUNTIME140.dll` ni `api-ms-win-crt-*`.
4. Copié dans un dossier neuf, avec un `PATH` réduit à Windows et un `APPDATA` isolé : démarrage sans ligne `ERROR`, sur l'écran titre (vu sur une image du mode Movie Maker).
5. Le jeu exporté trouve les 3 catalogues de textes et les 57 sons. `tests/` et `tools/` n'y sont pas.
6. Dans le jeu exporté, `-- --box` (comme `--duel`, `--room`, `--track`) lance la partie directe. Depuis Godot, sans `--menu`, le bac à sable s'ouvre comme avant ; un test couvre les deux cas.
7. `cargo build`, `scripts/ci/godot-smoke.sh` et la CI passent sans changement de leurs commandes. `stickman_battle.gdextension` et `project.godot` ne changent pas.
8. Réglages, replays, rapports et journaux vont dans `%APPDATA%\Godot\app_userdata\Stickman Battle` : le dossier du jeu peut être remplacé en entier.
9. Les propriétés du `.exe` donnent « Stickman Battle », version 0.1.0.0.
10. À la main (Tom) : démarrage sur un PC sans outils de développement, puis un duel Steam entre deux PC avec le même dossier.

## Fichiers touchés

- `scripts/dev/export-windows.sh` (nouveau).
- `scripts/dev/export/export_presets.cfg` (nouveau) : preset versionné ; le script y écrit le chemin du modèle.
- `godot/main.gd` : `_wants_menu` ouvre les menus aussi quand `OS.has_feature("template")`.
- `godot/tests/menu_launch_test.gd`.

Le modèle d'export est cherché dans `export_templates_4.7.2/4.7.2.stable/`, à côté de `GODOT4_BIN` ; `SB_EXPORT_TEMPLATE` donne un autre chemin. Rien n'est installé ni téléchargé.

## Choix (P)

| (P) | Choix | Alternative |
| --- | --- | --- |
| 1 | Export d'une copie du commit : aucun fichier de travail ne change | `.gdextension` suivi vers `res://bin/`, preset dans `godot/`, `.dll` copiées dans `godot/bin/` |
| 2 | Données dans le `.exe` : le `.exe` et ses données ne peuvent pas diverger | `.pck` à côté ; à reprendre si un antivirus bloque le `.exe` |
| 3 | `+crt-static` pour ce build | Livrer `vcruntime140.dll` dans le dossier |
| 4 | Le jeu exporté et le jeu lancé depuis Godot partagent réglages et replays | Un dossier propre au jeu exporté |
| 5 | `version.txt` dans le dossier | La seule liste du launcher |
| 6 | Démarrage : fond `#1E2230` sans logo ; l'icône reste celle de Godot | Tom fournit une icône (`.ico`) et une image |

## Hors périmètre

Le launcher, l'installateur, la signature (Windows préviendra au premier lancement), la mise à jour, Linux, l'export en CI.

**Versions entre deux PC.** Un groupe compare `SIM_VERSION` et `PROTOCOL` à la connexion. Le duel ne compare rien à la connexion. L'export ne change ni l'un ni l'autre ; les deux joueurs doivent avoir le même dossier. Ajouter la comparaison au duel est une autre tâche.

## Décision durable

Le format du dossier, le runtime statique et l'export par copie méritent **un ADR** (le launcher en dépend ; il complète le point 6 de l'ADR 0012). Pas encore écrit.

## Tâches

1. Preset versionné et script (critères 1 à 3, 8, 9).
2. Menus au double-clic et test (critères 6 et 7).
3. Vérification du dossier exporté (critères 4 et 5), relecture, puis essai de Tom (critère 10).

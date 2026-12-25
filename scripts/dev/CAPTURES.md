# Prendre une capture sans gêner Tom

Une seule porte : `scripts/dev/capture-fenetre.sh`. La fenêtre s'ouvre sur l'Acer, sans prendre le
focus, sans son, une seule à la fois sur le PC. Ne lance jamais Godot avec fenêtre autrement.

```bash
export GODOT4_BIN='T:\tools\godot\Godot_v4.7.2-stable_win64_console.exe'
cargo build && "$GODOT4_BIN" --headless --path godot --import     # une fois par arbre
bash scripts/dev/capture-fenetre.sh --essai-a-blanc -- res://main.tscn   # contrôles, rien ne s'ouvre
bash scripts/dev/capture-fenetre.sh -- res://tools/capture_run.tscn \
  --write-movie T:/chemin/absolu/run.png --fixed-fps 60
bash scripts/dev/capture-menus.sh [dossier] [--size=1280x800]
```

Options avant `--` : `--taille LxH` (1600x900 ; 1920x1080 au plus), `--duree` en secondes (60),
`--ips` (60), `--arbre dossier` (défaut : l'arbre git courant). Après `--`, seuls passent une scène
`res://`, `--write-movie`, `--fixed-fps`, `--quit-after`, `--scene`, `--script`, `--verbose`,
`--print-fps`, `--disable-vsync`, puis après un second `--` les arguments de l'outil. Un chemin
relatif pour `--write-movie` part de `godot/` : donne un chemin absolu.

Refus (code 2) : Acer absent, principal ou déplacé ; taille trop grande ; argument interdit ;
capture déjà en cours ; `T:/stick/.studio/TOM-JOUE` sans `CAPTURES-PERMISES` (ces deux fichiers
sont posés par le producteur, jamais par toi). Code 3 : la fenêtre a gêné, Godot a été arrêté.
Code 4 : durée dépassée.

## Comment ça tient (Godot 4.7.2)

`godot/override.cfg` est écrit pour la durée de la capture, puis retiré (ignoré par git). Un test
headless lancé dans le même arbre pendant ce temps le lit aussi.

- `no_focus` est lu avant la création de la fenêtre
  ([main.cpp, l. 2723](https://github.com/godotengine/godot/blob/4.7.2-stable/main/main.cpp#L2723)) :
  style `WS_EX_NOACTIVATE` dès la création, affichage par `SW_SHOWNA` sans `SetForegroundWindow`
  ([display_server_windows.cpp, l. 2627](https://github.com/godotengine/godot/blob/4.7.2-stable/platform/windows/display_server_windows.cpp#L2627),
  [l. 1964](https://github.com/godotengine/godot/blob/4.7.2-stable/platform/windows/display_server_windows.cpp#L1964)).
- Jamais de fenêtre sans bordure : ce drapeau est appliqué avant `no_focus` et fait un `SW_SHOW`
  ([l. 2898](https://github.com/godotengine/godot/blob/4.7.2-stable/platform/windows/display_server_windows.cpp#L2898)).
- `window/size/mode=0` est nécessaire : `--windowed` ne l'emporte pas sur le plein écran du projet.
- `--position` compte depuis le coin haut gauche de l'ensemble des écrans et l'emporte sur
  `--screen` ([l. 8009](https://github.com/godotengine/godot/blob/4.7.2-stable/platform/windows/display_server_windows.cpp#L8009)).
- Godot retire `--position` et `--windowed` de ses arguments : `reglages.gd` ne les voit pas. Les
  captures utilisent donc un dossier utilisateur à part (`%APPDATA%/StickmanCapture`), sans
  réglages enregistrés. Les réglages et la sauvegarde de Tom ne sont ni lus ni écrits.
- Un outil ne doit pas remettre la fenêtre en `(0, 0)` (c'est l'écran principal) ni rappeler
  `window_set_mode` ([l. 2759](https://github.com/godotengine/godot/blob/4.7.2-stable/platform/windows/display_server_windows.cpp#L2759),
  qui active la fenêtre). `measure.gd` le fait encore : c'est une mesure qui exige le focus, à ne
  lancer que quand Tom ne joue pas.
- Godot se met en priorité haute : le script la rabaisse en boucle et le limite à un quart des
  cœurs.

Écartés : `--headless` ne rend rien ; une fenêtre minimisée ou cachée risque de ne rien dessiner ;
un rendu hors écran demanderait de réécrire chaque outil.

## Essai réel de dix secondes (avec Tom, une fois)

Le producteur pose `CAPTURES-PERMISES`. Tom lance son jeu en plein écran sur le BenQ et joue.

```bash
bash scripts/dev/capture-fenetre.sh --duree 20 -- res://main.tscn --quit-after 600
```

À observer : la fenêtre apparaît sur l'Acer seulement ; le jeu de Tom garde le clavier, la souris
et la manette, sans à-coup ni scintillement ; aucun son ; rien ne clignote dans la barre des
tâches ; la fenêtre se ferme seule. La sortie donne le focus avant, pendant et après (le même), la
position de la fenêtre (gauche supérieure à 1920) et un code 0.

## Pas encore prouvé

Tout ce qui précède vient du code de Godot et de tests sans fenêtre. Restent à voir à l'essai :

- le focus et l'affichage réels, et le comportement avec le jeu de Tom en plein écran exclusif ;
- la manette : Godot la lit même sans focus. Tom ne la perd pas, mais ses gestes peuvent bouger la
  capture (et, dans un menu, relâcher le confinement de la souris : le script arrête alors tout) ;
- les images de `--write-movie` dans cette configuration.

## Tests

`python scripts/dev/test_capture_fenetre.py` : essai à blanc, refus et nettoyage, avec des écrans
simulés et un faux Godot. Aucune fenêtre.

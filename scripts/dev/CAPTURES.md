# Prendre une capture sans gêner Tom

Une seule porte : `scripts/dev/capture-fenetre.sh`. La fenêtre s'ouvre sur l'Acer, sans prendre le
focus et **sans son**. Ne lance jamais Godot avec fenêtre autrement.

- **Permission** : seulement si `T:/stick/.studio/CAPTURES-PERMISES` existe, que Tom joue ou non.
  C'est le producteur qui le pose et le retire, jamais toi. S'il est retiré en cours de route, la
  capture s'arrête.
- **Deux fenêtres au plus à la fois sur le PC**, et **jamais deux dans le même arbre**
  (`override.cfg` est par arbre). La capture de trop est refusée tout de suite : réessaie plus tard.

Une fois par arbre, avant la première capture :

```bash
export GODOT4_BIN='T:\tools\godot\Godot_v4.7.2-stable_win64_console.exe'
cargo build && "$GODOT4_BIN" --headless --path godot --import
```

Contrôles seuls, rien ne s'ouvre :

```bash
bash scripts/dev/capture-fenetre.sh --essai-a-blanc -- res://main.tscn
```

Menus (un PNG par écran, dans le dossier donné) :

```bash
bash scripts/dev/capture-menus.sh T:/stick/.studio/captures/menus --size=1280x800
```

Scène (le jeu ou un outil, 600 images puis fermeture) :

```bash
bash scripts/dev/capture-fenetre.sh --duree 20 -- res://main.tscn --quit-after 600
```

Arènes nouvelles (spec 016), au départ et quand elles changent, une image par moment (Les Corniches,
Le Toit suspendu à 8). `--replay=<dossier d'un replay de Last Stand au Toit suspendu>` ajoute la fin
de cette manche, `toit-8-fin.png` :

```bash
bash scripts/dev/capture-fenetre.sh --taille 1920x1080 --duree 120 -- \
  --script res://tools/capture_arenas.gd -- --out=T:/stick/.studio/captures/arenes
```

Fin d'un match de Sabre local, arène plate et Les Corniches, le vainqueur debout sur la poutre, murs
ouverts puis refermés (`--shots=<nom>,<nom>` pour n'en prendre que certaines) :

```bash
bash scripts/dev/capture-fenetre.sh --taille 1920x1080 --duree 150 -- \
  --script res://tools/capture_sabre_end.gd -- --out=T:/stick/.studio/captures/arenes-textes/apres
```

Film (le dossier doit exister ; `.png` donne une image par pas, `.avi` un seul fichier) :

```bash
mkdir -p T:/stick/.studio/captures/film
bash scripts/dev/capture-fenetre.sh --duree 120 -- res://tools/capture_run.tscn \
  --write-movie T:/stick/.studio/captures/film/run.png --fixed-fps 60
```

Options avant `--` : `--taille LxH` (1600x900 ; 1920x1080 au plus), `--duree` en secondes (60),
`--ips` (60), `--arbre dossier` (défaut : l'arbre git courant). Après `--`, seuls passent une scène
`res://`, `--write-movie`, `--fixed-fps`, `--quit-after`, `--scene`, `--script`, `--verbose`,
`--print-fps`, `--disable-vsync`, puis après un second `--` les arguments de l'outil. Un chemin
relatif pour `--write-movie` part de `godot/` : donne un chemin absolu.

Refus (code 2) : permission absente ; Acer absent, principal ou déplacé ; taille trop grande ;
argument interdit ; même arbre ou deux captures déjà en cours. Code 3 : la fenêtre a gêné, Godot a
été arrêté. Code 4 : durée dépassée.

Pendant une capture, **ne lance pas le jeu normalement depuis le même arbre** : il lirait
`godot/override.cfg` (fenêtre sur l'Acer, sans focus, sans tes réglages).

Si le script est **tué net** (fin de processus, session fermée), Godot meurt avec lui et les places
se libèrent seules, mais `godot/override.cfg` reste : le jeu lancé depuis cet arbre garde le même
comportement. La capture suivante dans cet arbre le retire (même refusée faute de place ; l'essai à
blanc le signale seulement). Sinon, supprime `godot/override.cfg` à la main. Les fichiers
`*.verrou` de `%LOCALAPPDATA%/stickman-capture` restent, c'est voulu.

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
  captures utilisent donc un dossier utilisateur à part (`%APPDATA%/StickmanCapture-1` ou `-2`), sans
  réglages enregistrés. Les réglages et la sauvegarde de Tom ne sont ni lus ni écrits.
- Un outil ne doit pas remettre la fenêtre en `(0, 0)` (c'est l'écran principal) ni rappeler
  `window_set_mode` ([l. 2759](https://github.com/godotengine/godot/blob/4.7.2-stable/platform/windows/display_server_windows.cpp#L2759),
  qui active la fenêtre). `measure.gd` le fait encore : c'est une mesure qui exige le focus, à ne
  lancer que quand Tom ne joue pas.
- Godot se met en priorité haute : le script la rabaisse en boucle et le limite à un quart des
  cœurs.

Écartés : `--headless` ne rend rien ; une fenêtre minimisée ou cachée risque de ne rien dessiner ;
un rendu hors écran demanderait de réécrire chaque outil.

## Essai réel

Réussi le 25/12 à 23 h 44 : fenêtre sur l'Acer, focus jamais pris, 240 images, code 0.

Pas encore vu en vrai :

- deux fenêtres en même temps ;
- la manette : Godot la lit même sans focus. Tom ne la perd pas, mais ses gestes peuvent bouger la
  capture (et, dans un menu, relâcher le confinement de la souris : le script arrête alors tout).

## Tests

`python scripts/dev/test_capture_fenetre.py` : essai à blanc, refus, places et nettoyage, avec des écrans
simulés et un faux Godot. Aucune fenêtre.

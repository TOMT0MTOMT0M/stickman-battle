# Captures des menus

Captures de la spec 008 (critère 34), générées le 19 décembre 2026 avec Godot 4.7.2.

**Ce sont des écrans provisoires** : le design final attend les réponses de Hugo (H1 à H18). Ces images montrent le squelette (pile d'écrans, thème, focus), pas l'interface définitive.

Fichiers : `<écran>.png` (focus initial), `<écran>-focus-<n>.png` (n-ième contrôle focalisé), 1920 × 1080. La barre d'aide est en version clavier. États non capturés : barre d'aide en version manette, refus de lancement affiché, menu de partie et invite de fin par-dessus une vraie partie (ici ils sont pris seuls, sans partie derrière).

## Régénérer

```
cargo build
GODOT4_BIN='chemin/vers/Godot_console.exe' bash scripts/dev/capture-menus.sh [dossier]
```

Le script parcourt `MenuScreens.LIST` : un écran ajouté est capturé sans le modifier. Il ouvre une fenêtre brièvement et refuse de tourner avec `--headless`. Pour ajouter un état, ajouter une ligne à `STATES` dans `godot/tools/capture_menus.gd`.

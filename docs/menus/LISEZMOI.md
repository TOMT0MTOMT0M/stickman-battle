# Captures des menus

Captures de la spec 008 (critère 34), générées le 19 décembre 2026 avec Godot 4.7.2.

**Ce sont des écrans provisoires** : le design final attend les réponses de Hugo (H1 à H18). Ces images montrent le squelette (pile d'écrans, thème, focus), pas l'interface définitive.

Fichiers : `<écran>.png` (focus initial), `<écran>-focus-<n>.png` (n-ième contrôle focalisé), 1920 × 1080. La barre d'aide est en version clavier. États non capturés : barre d'aide en version manette, refus de lancement affiché, menu de partie et invite de fin par-dessus une vraie partie (ici ils sont pris seuls, sans partie derrière).

**1280 × 800 (Steam Deck)** : `--size=1280x800` rend la vraie fenêtre de cette taille, avec l'étirement du projet (`canvas_items`, `expand`) : zone 16:9 de 1280 × 720 au centre, 40 px de marge en haut et en bas. Les fichiers sont dans `1280x800/` (mêmes noms). Le fond des menus couvre toute la fenêtre, donc les marges ne se distinguent pas du fond : on voit seulement que rien d'utile n'en sort. Pas d'écran de Steam Deck réel derrière ces images.

## La grille du fond

Écran posé, elle ne barre aucun texte : un tiret qui toucherait un texte visible (marge de 12 px), un repère à moins de 30 px d'un texte et une suite de moins de quatre tirets entre deux trous ne sont pas dessinés (`godot/menus/menu_background.gd`, une seule règle pour tous les écrans, rien à déclarer dans un écran). Pendant le glissement d'un écran (0,2 s), la grille a déjà sa forme d'arrivée et ne bouge pas : le texte qui glisse peut croiser quelques tirets. Elle ne change pas non plus quand la sélection se déplace. Les traits sont calés sur des pixels d'écran entiers. Ailleurs elle est à 60 % du gris des cadres (contraste avec le fond 1,28, contre 1,54 avant le 27 décembre 2026) (P). Les images de ce dossier datent d'avant ce changement. Le test est `godot/tests/menu_background_test.gd`.

## Régénérer

```
cargo build
GODOT4_BIN='chemin/vers/Godot_console.exe' bash scripts/dev/capture-menus.sh [dossier] [--size=1280x800]
```

Le script parcourt `MenuScreens.LIST` : un écran ajouté est capturé sans le modifier. Il ouvre une fenêtre brièvement et refuse de tourner avec `--headless`. Pour ajouter un état, ajouter une ligne à `STATES` dans `godot/tools/capture_menus.gd`.

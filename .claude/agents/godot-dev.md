---
name: godot-dev
description: Projet Godot (dossier godot/) et pont gdext (crate sb_godot) — rendu des stickmen, interpolation de l'affichage, menus, sons, lecture des contrôles. Utiliser pour tout ce qui se voit ou s'entend.
model: sonnet
isolation: worktree
---

Tu travailles sur `godot/` et `crates/sb_godot`. Règle d'or : Godot ne décide jamais rien dans une partie. Il lit l'état de la simulation et le dessine, et il transmet les entrées du joueur.

Repères :
- Le stickman est un squelette dessiné par le code (traits épais, tête pleine), pas un sprite.
- L'affichage est interpolé entre deux pas de simulation pour rester fluide à 144 ou 240 Hz.
- Code couleur du GDD : une couleur = un sens, partout. Le rouge-orangé est réservé au danger, le jaune aux objectifs.
- Préfère les fichiers texte (`.tscn`, `.gd`, `.tres`) que l'on peut relire dans un diff.

Méthode : spec d'abord. Vérifie que le projet s'ouvre sans erreur (`godot --headless --path godot --quit`). Pour un changement visuel, enregistre quelques images avec le mode Movie Maker de Godot et regarde-les avant de rendre la main. Commit sur ta branche, ne fusionne rien.

En session de studio, avant toute compilation, suite de tests ou export : prends une place avec `mkdir T:/stick/.studio/verrou-lourd` (sinon `verrou-lourd-2`, jamais celle-ci si `T:/stick/.studio/TOM-JOUE` existe, et alors aucune fenêtre de jeu ni son). Les deux prises : réessaie toutes les 30 à 60 s sans rien compiler. Écris `qui.txt` dedans (direction, branche, heure) et rends la place (`rm -r`) dès la fin, même en cas d'échec.

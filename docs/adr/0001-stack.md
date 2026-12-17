# 0001 — Stack : simulation Rust, affichage Godot 4

- Statut : Accepté
- Date : 2026-12-17
- Décideurs : Tom (tech lead, code)

## Contexte

Le GDD impose une simulation déterministe à pas fixe, du rollback pour les duels et les jeux à 8, les services gratuits de Steam, et une stack adaptée à Claude Code. Le comparatif de Hugo (16/12) retient Rust + GGRS + steamworks-rs pour la logique et le réseau, et Bevy pour l'affichage.

## Décision

- Logique : simulation maison en Rust (`sb_sim`), en entiers, à 60 pas par seconde. Rollback GGRS (`sb_net`), Steam via la crate `steamworks`.
- Affichage, son, menus, contrôles, traductions : Godot 4 (dernière version stable, figée pour le projet), relié à la simulation par `gdext` (`sb_godot`).

## Alternatives écartées

- Bevy : un seul langage et pas de pont, mais l'API change à chaque version. Claude écrirait souvent du code périmé, et les menus, traductions et l'interface sont encore jeunes. Écarté par Tom.
- Godot seul en GDScript ou C# avec rollback maison : déterminisme des nombres à virgule difficile à garantir, et rollback à écrire nous-mêmes.
- Unity + Photon Quantum : service payant selon le nombre de joueurs connectés.

## Conséquences

- Facile : menus, traductions, remappage, manettes, audio et thèmes de chaque mini-jeu. API stable, donc moins d'erreurs de Claude. Godot se lance en ligne de commande et sans affichage pour les tests.
- Difficile : deux langages et un pont à maintenir (`gdext` est encore en 0.x). On n'y fait passer que l'état à dessiner et les entrées. La bibliothèque Rust doit être compilée pour chaque plateforme à l'export.
- Règle : aucune règle de jeu côté Godot, ni sa physique ni son horloge.

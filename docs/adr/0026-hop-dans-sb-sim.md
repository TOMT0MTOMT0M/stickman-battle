# 0026 — Hop : des rendez-vous tirés au fil de l'eau

- Statut : Proposé
- Date : 2026-12-27
- Décideurs : Tom (tech lead) ; Hugo pour la géométrie, à son retour

## Contexte

Hop fait tourner un ou deux lasers, avec feintes et changements de sens. Il faut le même motif pour tous, jamais de motif infranchissable, et un état petit que le rollback copie à chaque pas. Le solo n'a pas de limite de temps : on ne peut pas tout calculer d'avance.

Si on simule des vitesses de rotation, le moment du passage est une conséquence. Le garantir franchissable demande alors de prédire la rencontre de deux lasers qui accélèrent.

## Décision

On tire d'abord **le moment des passages**, puis on en déduit la rotation.

- La simulation tient une seule suite croissante de passages (pas, laser, trajet), tirée au fil de l'eau avec le `Rng` de la partie, quatre passages d'avance. Les écarts minimaux s'appliquent au tirage.
- L'angle d'un laser est une fonction entière pure de son passage précédent, du suivant et du trajet. Il n'est jamais accumulé.
- Un laser ne tue qu'au pas où il est dans le plan des joueurs, le même pour tous.
- Le tirage ne lit jamais les joueurs.
- La règle « Bas tenu au sol = baissé » vit dans `games/hop.rs`. `movement.rs` ne change pas.

## Alternatives écartées

- **Simuler les vitesses et tester la collision à chaque pas.** Plus naturel, et les réglages se pensent en vitesse. Rejeté : « toujours possible » ne se prouve plus, il se constate. On perd la liberté de laisser naître des motifs imprévus.
- **Tout calculer au départ depuis la graine.** Plus simple à relire. Rejeté : le solo est sans limite, et la table alourdirait l'état copié ou demanderait un partage hors de l'état.
- **Une bibliothèque de motifs écrits à la main.** Meilleur contrôle du rythme. Rejeté pour l'instant : c'est du contenu à produire, et les raccords entre motifs demandent les mêmes règles d'écart. On perd des enchaînements signés.
- **Un réglage d'accroupi dans `KitTuning`.** Plus propre si un second jeu en a besoin. Rejeté : il toucherait un fichier partagé par tous les jeux pour un seul usage. À revoir au deuxième.

## Conséquences

- « Toujours possible » devient une propriété du tirage, testable sur des milliers de graines sans jouer.
- Un rollback n'a rien de spécial à refaire : file, `Rng` et pas suffisent à redonner les angles.
- Feintes et demi-tours sont des formes de trajet : en ajouter une ne change pas les règles d'écart, sauf si elle réduit le préavis de 24 pas.
- La vitesse de rotation est un résultat : on règle un rythme, pas des degrés par seconde.
- Dans les replays (tâche 4, faite) : jeu 4, sans options, `SIM_VERSION` 14. `verify_survival` (`sb_replay`) rend le temps tenu d'un solo et refuse, avant de jouer un pas, plus d'un joueur, une autre graine que `HOP_SOLO_SEED` ou plus d'une heure (P) : un solo n'a pas de fin, il faut borner ce qu'on accepte de rejouer. Une heure, parce qu'au plafond, avec 40 pas entre deux passages, cela fait environ 5 400 passages sans une faute : personne ne devrait l'atteindre. Un solo plus long perd son record : il est refusé, pas ramené à une heure. Alternative : le plafond de 24 h de l'ADR 0008 ; aucun temps refusé, mais un petit fichier peut coûter des millions de pas à vérifier.
- Changer un réglage ou l'ordre des tirages change tous les motifs : `SIM_VERSION` monte et les records repartent.

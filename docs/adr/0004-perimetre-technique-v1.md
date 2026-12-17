# 0004 — OneTap, Arcane et Project D à la sortie, en dernière vague

- Statut : Accepté
- Date : 2026-12-17
- Décideurs : Tom (code), à la demande de Hugo (design)

## Contexte

Trois jeux du catalogue sortent du cadre « simulation 2D vue de côté » : OneTap et Arcane (vue à la première personne, en 3D) et Project D (course de voitures vue de dessus, avec poussée et drift). Hugo les veut à la sortie, quitte à la retarder.

## Décision

1. Les trois jeux sont dans la version de sortie, mais construits en dernière vague, après les jeux 2D qui réutilisent le kit de mouvement.
2. Project D reste dans la simulation 2D (vue de dessus) : physique de voiture arcade en entiers (position, angle, vitesse, adhérence latérale pour le drift), collisions entre voitures en cercles ou boîtes.
3. OneTap et Arcane demandent une simulation 3D déterministe en entiers (vecteurs 3D, tirs instantanés par rayons contre des capsules, arènes faites de boîtes), avec le même rollback GGRS. L'affichage passe par la 3D de Godot.
4. Un test technique FPS est fait tôt, juste après le jalon 4 (groupe à 8 en ligne) : un stickman 3D qui court et tire en rollback à 8. Il sert à mesurer le vrai coût avant de s'engager sur un calendrier.

## Conséquences

- La date de sortie dépend du résultat du test technique FPS.
- Les deux FPS partagent leur simulation 3D : Arcane s'appuie sur OneTap (projectiles et sorts en plus).
- Le reste du catalogue n'est pas touché.

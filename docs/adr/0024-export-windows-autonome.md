# 0024 : Export Windows autonome (un dossier à double-cliquer)

- Statut : Accepté par le producteur à la place de Tom (25/12/2026) ; à relire par Hugo
- Date : 2026-12-25
- Décideurs : le producteur à la place de Tom (tech lead)

## Contexte

Le launcher installe un jeu en téléchargeant un `.zip` et en lançant un `.exe`. La spec 015 produit ce dossier par une commande. Cet ADR **complète le point 6 de l'ADR 0012** (bibliothèque Steam à côté du pont) sans le remplacer : en développement, `scripts/steam/` copie toujours `steam_api64.dll` dans `target/` ; l'identifiant 480 ne change pas.

**Constaté** veut dire : vu à l'essai du 25/12 (spec 015). **Supposé** : pas encore essayé.

## Décision

1. **Le dossier, contrat avec le launcher.** Windows 64 bits, quatre fichiers et rien d'autre : `StickmanBattle.exe` (moteur et données), `sb_godot.dll` (règles, avec Steam), `steam_api64.dll`, `version.txt`. `version.txt` : une ligne `clé=valeur` par clé, `commit`, `sim_version`, `protocol`, `date`, `game_version` (la version de l'espace de travail Cargo). Règle (P) : on ajoute des clés, on n'en retire pas, et le launcher ignore une clé inconnue. Le dossier se remplace **en entier** ; le jeu n'y écrit rien : réglages, replays, rapports et journaux vont dans `%APPDATA%\Godot\app_userdata\Stickman Battle`. Exception : un `--report-file` relatif, donné exprès, écrit dans le dossier de lancement.
2. **Export d'une copie du commit** (`git archive HEAD godot`, sous `target/export/`). `stickman_battle.gdextension` et `project.godot` suivis ne changent pas ; seule la copie reçoit les deux `.dll` dans `bin/`, un `.gdextension` vers `res://bin/` (avec `[dependencies]` pour `steam_api64.dll`) et le preset. Constaté : cette voie marche ; un chemin hors de `res://` donne un export au code 0 dont le jeu ne démarre pas.
3. **`+crt-static` pour ce seul build**, dans un dossier de compilation à part : `cargo build`, les tests et la CI gardent leurs commandes et leur cache. Constaté (`dumpbin`) : la `.dll` ainsi compilée ne demande plus que des bibliothèques de Windows et `steam_api64.dll`, alors que la `.dll` habituelle demande aussi `VCRUNTIME140.dll` et `api-ms-win-crt-*`.
4. **Données dans le `.exe`** : le programme et ses données ne peuvent pas diverger.
5. **Le jeu exporté ouvre les menus sans argument** (`OS.has_feature("template")`), (P). Depuis Godot, rien ne change ; les arguments après `--` restent possibles. Ce point complète l'ADR 0018, point 2.
6. **Versions figées** : modèles d'export 4.7.2, ceux de l'éditeur, déjà sur le disque. Le script ne télécharge ni n'installe rien et s'arrête s'ils manquent.

## Alternatives écartées

- **Modifier le `.gdextension` suivi** (vers `res://bin/`, preset et `.dll` dans `godot/`) : on perd un script plus court, sans copie. Écartée : un fichier de travail changerait, et l'export dépendrait de ce qui traîne dans l'arbre et non du commit.
- **Livrer `vcruntime140.dll`** : on perd un build identique à celui de tous les jours. Écartée : un fichier de plus, et sa bonne version à suivre.
- **`.pck` à côté du `.exe`** : on perd un fichier plus banal pour un antivirus. À reprendre si un antivirus bloque le `.exe` ; cela change le point 1, donc cet ADR et le launcher.

## Conséquences

- Facile : une commande, un dossier par commit, et le launcher n'a que quatre noms à connaître.
- Le script demande `dumpbin` pour contrôler les dépendances des trois binaires, et s'arrête sans lui.
- Godot lit un `override.cfg` posé à côté du `.exe`, et peut y charger du code : d'où le remplacement du dossier **entier** par le launcher.
- Fichier **non signé** : Windows avertit au premier lancement.
- Réglages et replays sont **partagés** avec le jeu lancé depuis Godot, sur le même PC.
- Deux joueurs doivent avoir **le même dossier**. Un groupe compare `SIM_VERSION` et `PROTOCOL` à la connexion ; le duel ne compare rien. Confié à la direction réseau, hors de cet ADR.
- Le numéro donné par la commande de publication du launcher peut différer de `game_version` : `commit` fait foi pour savoir quel jeu est dans le dossier.
- Hors du champ : Linux, l'export en CI, la signature, l'installateur.
- **Pas encore essayé** : un PC sans outils de développement ; l'affichage, le son et le vrai double-clic du dossier livré (contrôlé sans fenêtre) ; Steam dans le jeu exporté (identifiant affiché, duel entre deux PC) ; un antivirus.

## Points ouverts pour Hugo

L'icône et l'image de démarrage (spec 015, choix 6) ; le partage des réglages et des replays entre les deux façons de lancer le jeu (choix 4).

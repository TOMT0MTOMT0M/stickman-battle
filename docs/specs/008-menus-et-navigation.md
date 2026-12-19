# 008 — Menus et navigation (début du jalon 6)

> **Statut** : écrite en autonomie le 19 décembre 2026 par l'architecte. **Validée par Tom le 19 décembre 2026** ; les questions pour Hugo restent ouvertes. Exception décidée par Tom le 19 décembre 2026 : les jalons 4 et 5 ne sont pas « finis » (les règles du Roi et la piste design du Parkour attendent Hugo, absent jusqu'au lundi 21 décembre 2026), on prépare quand même les menus du jalon 6. Seule la **piste technique** (tâches 1 à 12, aucune décision de game design, contenu provisoire et remplaçable) peut partir avant la validation. Tout le reste attend la validation de cette spec et les réponses de Hugo. Aucun choix provisoire n'est pris à sa place : un critère qui dépend d'une question ouverte est marqué « attend Hn » ou « attend Tn » et n'est pas codé avant la réponse. Chaque PR fusionnée sans Hugo est ajoutée à `docs/a-relire-hugo.md`.

> **Choix de départ pris le 19 décembre 2026 pour lancer la piste technique** (Tom a demandé de la lancer sans attendre ; chacun est réversible et reste une question ouverte ci-dessous) : T2 : `main.tscn` reste la scène principale, le menu ne s'ouvre qu'avec l'argument `--menu`, la CI n'est pas modifiée et les tests de menus se lancent à la main. T4 : police de repli de Godot, barre d'aide en texte, aucun fichier de police ajouté. T5 : l'interface reste dans la zone 16:9. T6 : catalogue de textes dès maintenant, français seul. T7 : les touches de développement ne changent pas. T10 : captures rangées dans `docs/menus/`. T12 : l'ADR part en « Proposé » et les tâches suivantes n'attendent pas sa relecture.

## But

Le dev obtient un squelette d'interface qui marche entièrement à la manette, au clavier et à la souris : une pile d'écrans avec retour, un focus toujours défini, un thème unique tiré de la palette existante, et un écran de lancement **provisoire** qui remplace les arguments de ligne de commande en appelant exactement les mêmes chemins du pont. Il est prouvé sans affichage (navigation par entrées simulées) et montré par des captures. Rien du design final n'est décidé : quand Hugo répondra, ses écrans se branchent sur ce squelette sans le défaire. C'est le début du « fini quand » du jalon 6 (« lobby avec code à 6 lettres, enchaînement des 3 jeux, points, podium », `docs/gdd/Equipe outils et jalons.pdf`, p. 3). Le lobby à code et le reste du jalon n'en font pas partie (question T3).

Sources (page entre parenthèses) :

- `docs/gdd/Stickman Battle - Game Design Document.pdf` : piliers « Zéro temps mort » (p. 1) ; code couleur unique, pas de flou ni de particules (p. 2) ; « Interface réduite à l'essentiel », écran de règles de 10 s, podium, lobby, code de 6 lettres, 3 langues, « Écrans et menus (paquet 35) » (p. 3) ; « Suite des écrans (paquet 36) », Échap en ligne, options, « musique partout, menus compris » (p. 4) ; réglages « config low » (p. 5) ; schéma de contrôles, remappage, « Tous les menus se naviguent entièrement à la manette, et les icônes de touches suivent le périphérique utilisé en dernier » (p. 5 et 6) ; VSync et limiteur d'images (p. 7) ; « Une soirée entre potes » (p. 25) ; services Steam (p. 28) ; « Jeu en ligne uniquement » et contenu du prototype (p. 29).
- `docs/gdd/Equipe outils et jalons.pdf` : jalon 6 (p. 3) ; budget sons et musique (p. 1). `docs/gdd/Roadmap avant le code.pdf` : étape 5 « carte des écrans et maquettes papier » (p. 2), paquets 6 et 7 (p. 5). `docs/gdd/Dossier de janvier.pdf` : logo et musiques encore ouverts (p. 2). `docs/gdd/Fiches du prototype.pdf` : « Recommencer et Pause sont des touches de menu à part », stick en 8 directions (p. 1). `docs/gdd/Planche des fonds.html` : fond n° 3 retenu, motifs grille, points ou diagonales ; elle charge les polices Outfit et Inter.
- `docs/guide-de-style.md` (Tom, 17 décembre, relecture des maquettes) : règles communes de l'interface, tableau des écrans, fond « menus » #1E2230 ; maquettes 09 à 14 dans `art/nanobanana/refs/`.
- ADR 0001 (Godot 4 pour menus, traductions, remappage, thèmes ; version figée), 0002 (panique : jamais de reprise sur un état douteux), 0003 (zoom 130/96 : propre au jeu, pas à l'interface), 0005 (palette, danger et objectif), 0010 et 0014 (déconnexion), 0012 (un client Steam par processus), 0013 (parade sur B et clic droit).
- Specs 006 (tâche 20, lancement `--room=…`) et 007 (touches provisoires en attendant les menus, question H17). `docs/decisions-jour.md` : F4 à F7, l'identifiant Steam à taper et le ping figurent comme « un menu, au jalon 6 ».

Vocabulaire. Un **écran** est une scène d'interface placée dans la pile. La **pile** garde l'ordre d'ouverture ; **retour** ferme l'écran du dessus. Le **focus** est le contrôle qui reçoit la validation. Un texte **provisoire** est écrit pour que l'écran fonctionne, et Hugo le remplacera. **(H)** sur une limite chiffrée marque une valeur de test à resserrer, jamais une valeur de jeu.

### Ce que le GDD fixe sur les menus

| Sujet | Ce qui est fixé | Page |
|---|---|---|
| Navigation | Tous les menus se naviguent entièrement à la manette. Les icônes de touches suivent le périphérique utilisé en dernier. Le guide de style ajoute : jamais les deux jeux d'icônes sur un même écran | GDD p. 6 ; guide |
| Sélection | L'élément sélectionné est plus grand, en blanc pur, avec une barre épaisse à gauche ; les autres sont plus petits et atténués. Barre d'aide « Ⓐ VALIDER Ⓑ RETOUR » en bas | guide, règles communes ; maquette 10 |
| Écran titre | Logo et « appuie sur une touche ». Logo définitif seulement quand le nom sera fixé | GDD p. 3 ; guide |
| Menu principal | Jouer en ligne (party privée ou publique), Solo, Profil, Pass cosmétique, Options ; drapeau en haut qui change la langue (un clic montre les deux autres) | GDD p. 3 |
| Langues | Français, anglais, espagnol au lancement ; les libellés doivent tenir dans la version la plus longue | GDD p. 3 ; guide |
| Lobby | Liste des joueurs, sans terrain ; code de 6 lettres ou invitation Steam ; chat texte ; couleur choisie parmi 8, premier arrivé premier servi ; alerte de ping au-delà de 150 ms ; jamais de ralliement en cours de soirée | GDD p. 3 et 4 |
| Options | Son, image, touches, sensibilité, mode daltonien. Réglages « config low » proposés : modes daltoniens, teinte du danger, épaisseur des traits, fond clair ou sombre, sons d'alerte renforcés. VSync désactivable, limiteur d'images réglable. Aucun réglage ne donne un avantage | GDD p. 4, 5, 7 |
| Touches | Tout est remappable, clavier-souris et manette. ZQSD par défaut avec détection du QWERTY. Recommencer et Pause sont des touches de menu | GDD p. 5 ; fiches p. 1 |
| En partie | Échap ouvre un menu **sans mettre le jeu en pause** en ligne ; en party privée une option permet quand même la pause | GDD p. 4 |
| Après un jeu | Classement provisoire (« design soigné »), puis après le podium un récap (XP, défis) et retour au lobby avec le même groupe | GDD p. 3 et 4 |
| Autres écrans | Solo (3 classements, entraînement contre des bots), profil au clic sur un joueur, pass, tuto facultatif au premier lancement, règles de 10 s avant chaque jeu | GDD p. 3 et 4 |
| Fond et son | Fond gris foncé teinté, motif léger (n° 3 de la planche). Musique partout, menus compris. Voix d'annonceur dans les 3 langues | GDD p. 4 |
| Zéro temps mort | Moins de 30 s entre le lancement du jeu et la première partie | GDD p. 1 |

**Ce que le GDD ne fixe pas** : le parcours exact entre écrans, les textes, la mise en page de chaque écran, le contenu de chaque réglage, les sons de menu, les transitions, ce que montre l'écran titre en dehors du logo, ce que fait « retour » sur le premier écran, le contenu du menu de partie. Tout cela est dans les questions pour Hugo. Le GDD dit aussi « Jeu en ligne uniquement : pas de jeu en local sur un même écran » (p. 29) : le bac à sable et le Sabre locaux de l'écran de lancement sont donc des outils de développement, pas le produit.

### Ce que le jeu fait aujourd'hui

| Sujet | Aujourd'hui | Où |
|---|---|---|
| Scène principale | `main.tscn` est la partie elle-même (lecteur d'entrées, caméra, bandes, couche d'erreur). Aucun menu, aucun thème, aucune police dans le dépôt (police de repli de Godot), aucune action d'entrée dans `project.godot` (les actions `ui_*` sont celles de Godot par défaut). | `godot/main.tscn`, `project.godot` |
| Lancement | Arguments après `--` : `--duel=udp\|steam` (`--slot`, `--local`, `--peer`), `--room=udp\|steam` (`--slot`, `--local`, `--peers`, `--ids`, `--ids-file`), `--track`, `--box`, `--anim-kit`, `--report-file`, `--quit-after`, `--provoke-panic`. Sans eux, le bac à sable local démarre seul. Un refus du pont laisse le jeu local avec le message à l'écran et dans la sortie. | `main.gd` |
| Pont | `SimDisplay` : `start`, `toggle_sabre`, `start_duel_udp`, `start_duel_steam`, `start_room_udp`, `start_room_steam` rendent un dictionnaire (`ok`, `message`, et pour Steam `duel`, `steam_id`). `online_status` dit `synchronizing`, `running`, `interrupted`, `disconnected`, `desynchronized`, `failed`. Un refus ne laisse rien à moitié lancé. | `display.rs` |
| Fin et remplacement | Une partie en ligne qui n'est pas dans un état final ne se remplace pas (`start` rend faux). Aucune fonction pour la quitter : le seul moyen est de fermer la fenêtre (le relevé s'écrit alors). Le bac à sable n'a pas de fin ; le Sabre a une phase « fini ». | `host.rs`, `main.gd` |
| Panique | Écran d'erreur « Relancez le jeu » ; rien ne repart (ADR 0002). | `main.gd` |
| Touches de développement | F1 boîte, F2 arène, F3 vitesse, F4 Sabre local, F5 enregistrer, F6 relire, F7 kit d'animation, F11 plein écran. | `main.gd` |
| Entrées de jeu | `InputReader` lit les événements bruts dans `_input` et ne marque rien comme traité : Espace, Maj, A et B de la manette servent au jeu **et** à `ui_accept` ou `ui_cancel`. Positions physiques (ZQSD en AZERTY). Liaisons écrites en dur : pas de remappage. | `input_reader.rs`, `input.rs` |
| Fenêtre | Base 1920 × 1080, étirement `canvas_items`, `expand`, plein écran au lancement. Des bandes (`bands.gd`) recouvrent ce qui dépasse la zone 16:9, couleur #1E2230. | `project.godot`, `bands.gd` |
| Couleurs d'interface déjà dans le code | #1E2230 fond, #F2F2F2 texte et sol, #8A90A0 gris d'interface, #394058 repères, #505668 gris sombre, #D9DEE8 acier clair, blanc pur. Les textes en ligne ne sont jamais rouge-orangé ni jaune. | `main.gd`, `online_hud.gd` |
| Tests et captures | Godot sans affichage dans `godot/tests/` (`godot-smoke.sh` en lance une partie, mais pas `room_udp_test.gd` ni `room_udp_8_test.gd`). Captures : outils de `godot/tools/` à lancer **avec** une fenêtre (le rendu sans affichage ne donne pas d'image). | `scripts/ci/godot-smoke.sh`, `capture_kits.gd` |

## Hors périmètre

- Lobby à code de 6 lettres, invitation Steam, liste d'amis, chat, choix de couleur, alerte de ping, enchaînement des jeux, vote, points, barème, podium, récap, écran des règles de 10 s : jalon 6, autres specs (T3).
- Remappage des touches et stockage des réglages : les liaisons sont écrites en dur dans `input.rs`, c'est un travail du pont qui a sa propre spec (H15, H16).
- Profil, pass, XP, titres, cosmétiques, Solo et ses tableaux, entraînement et bots, tuto. Tournoi.
- Traductions anglaise et espagnole, voix d'annonceur, musique, sons de menu, logo, animations de transition (H8, H11, H12).
- Toute règle de jeu : Godot passe du texte au pont, le pont vérifie et décide (CLAUDE.md). Aucune pause décidée côté Godot.
- `sb_sim`, `sb_net`, `sb_replay`, `SIM_VERSION`, replays figés. Toute montée de version de crate ou de Godot (4.7). Bevy.
- Lancer Steam dans une tâche automatique : jamais. Les tests n'appellent une entrée Steam qu'avec des valeurs refusées avant l'initialisation de Steam, comme `duel_steam_test.gd`.
- Modifier la CI : `godot-smoke.sh` ne change qu'après la réponse de Tom (T2).
- Modifier un ADR accepté. L'ADR de cette spec est nouveau, au statut Proposé.

## Critères de réussite

« attend Hn / Tn » : le critère n'est pas codé avant la réponse, et aucune valeur provisoire n'est prise à la place de Hugo ou de Tom. Les noms de fichiers sont indicatifs, fixés par l'ADR de la tâche 1.

### Piste technique : peut partir avant la validation

**Pile, focus et retour**

1. Pile d'écrans : après avoir ouvert A puis B puis fermé B, A est de nouveau le seul écran visible et son contrôle qui avait le focus le reprend ; B est libéré. Test sans affichage.
2. Liste unique : chaque scène du dossier des écrans est inscrite dans une liste, et chaque écran de la liste existe. Un test les parcourt toutes ; un écran ajouté sans être inscrit fait échouer le test.
3. Chaque écran s'ouvre depuis la racine en passant par ses boutons, sans ligne `ERROR` ni `WARNING` dans la sortie (même contrôle que `godot-smoke.sh`).
4. Aucun écran sans focus initial : à l'ouverture, et au retour sur un écran, un seul contrôle visible, actif et interactif a le focus. Vérifié sur tous les écrans de la liste.
5. Atteignabilité : depuis le focus initial, avec seulement `ui_up`, `ui_down`, `ui_left`, `ui_right`, on atteint chaque contrôle interactif visible et actif de l'écran (boutons, cases, sélecteurs, champs). Le test les énumère et échoue sur un contrôle inaccessible.
6. Retour toujours possible : `ui_cancel` ferme l'écran du dessus et rend le précédent, sur tous les écrans sauf la racine ; en le répétant on atteint la racine en au plus autant d'appuis que la profondeur. Aucun écran n'est un cul-de-sac. Sur la racine : attend H3 (le test vérifie seulement qu'il n'y a ni erreur ni sortie du jeu).
7. Bords de la liste : le comportement en haut et en bas d'un écran (le focus boucle ou s'arrête) est un seul réglage, le même sur tous les écrans, et le test le lit au lieu de le supposer. Valeur : attend H3.
8. Un appui, une action : les répétitions de touche (`echo`) sont ignorées. Ouvrir un écran avec la touche de validation encore tenue ne valide rien dans le nouvel écran. Un retour tenu ne ferme qu'un écran.

**Trois périphériques**

9. Mêmes actions au clavier (flèches, Entrée, Échap), à la manette (croix, stick gauche au-delà de la zone morte, A, B) et à la souris (clic gauche sur un contrôle : focus puis activation ; clic dans le vide : rien). Testé avec de vrais événements (touche, bouton et mouvement de manette, bouton de souris) et non seulement des actions simulées. Les liaisons par défaut de Godot sont relues dans l'InputMap par le test, pas supposées. Survol de la souris : attend H4.
10. Chaque écran se parcourt entièrement avec la manette seule (critères 4 à 6 rejoués avec des événements de manette), et entièrement avec le clavier seul. Aucun écran n'exige la souris.
11. Dernier périphérique : une seule source dit si le dernier événement venait du clavier-souris ou de la manette ; la barre d'aide (valider, retour) montre les noms de touches de ce périphérique, jamais un mélange. Texte provisoire, noms écrits en toutes lettres, sans icône (H10). Test : souris, puis manette, puis clavier, puis deux événements dans la même image (le dernier gagne).

**Isolement des entrées**

12. Un écran qui capte la navigation n'envoie rien au jeu : tant qu'il est ouvert au-dessus d'une partie, `InputReader.take_step` rend l'entrée vide après des appuis de navigation (Espace, A et B servent au jeu comme au menu, voir le tableau ci-dessus). Une direction tenue à l'ouverture puis relâchée pendant le menu ne laisse aucune entrée fantôme à la fermeture. Ce que fait le stickman pendant le menu (immobile ou non) : attend H5 ; ce critère ne prouve que le mécanisme.
13. Aucun élément d'interface n'est ajouté en permanence sur l'aire de jeu (GDD p. 3) : sans menu ouvert ni fin de partie, le nombre de contrôles visibles ajoutés par cette spec à la scène de partie est nul.

**Thème, police, taille**

14. Un seul thème, appliqué à la racine de l'interface. Aucune scène ni aucun script des écrans ne redéfinit une couleur ou une taille de police (aucun `theme_override_*` ni `add_theme_*_override`) : test de balayage du dossier des écrans.
15. Palette : chaque couleur du thème figure dans une liste écrite dans le test : les couleurs d'interface déjà dans le code (#1E2230, #F2F2F2, #8A90A0, #394058, #505668, #D9DEE8, blanc pur) et, si besoin, les 8 couleurs de l'ADR 0005. Aucune nouvelle couleur sans changer cette liste, donc sans relecture.
16. Une couleur = un sens : aucune couleur du thème ne tombe dans la zone rouge, orange, ambre ou jaune (teinte HSV de 340° à 65° avec saturation d'au moins 25 %), et le thème ne contient aucune couleur de joueur. Les messages d'erreur sont en blanc ou gris clair (guide : « jamais de rouge, d'orange, d'ambre ni de jaune dans l'interface »).
17. Styles d'état : pour chaque type de contrôle (bouton, case, sélecteur, champ, liste), le style « focus » existe et diffère de « normal » et de « désactivé » ; la sélection se lit sans la couleur seule, selon les règles communes du guide (plus grande, blanc pur, barre épaisse à gauche, les autres atténuées). Le rendu exact attend H9. Vérifié par le test des styles et par les captures du critère 32.
18. Police : le thème désigne une seule police, et tous les textes l'utilisent. Aucun fichier de police n'est ajouté avant la réponse T4. Les caractères français et espagnol (é è ê à ç œ ñ ¿ ¡) ont un glyphe dans cette police (`has_char`), sinon le test échoue.
19. Taille : l'interface est dessinée pour la base 1920 × 1080 de `project.godot` (le zoom 130/96 de l'ADR 0003 ne concerne que le jeu). À chaque taille de fenêtre testée, aucun contrôle visible ne dépasse la fenêtre. Tailles et zone (16:9 comme les bandes du jeu, ou étendue) : attend T5.

**Textes**

20. Catalogue unique : aucun texte littéral dans les scènes et scripts des écrans, seulement des clés. Chaque texte provisoire est marqué comme tel (marque fixée par l'ADR) ; un test affiche la liste des textes provisoires restants, qui est la liste de ce que Hugo doit remplacer. Attend T6 (sans catalogue : les textes en dur sont marqués par un préfixe commun, même test).
21. Un catalogue de test d'une autre langue change le libellé d'un bouton sans toucher à l'écran. Aucune traduction réelle n'est écrite (H8).

**Lancement provisoire**

22. L'écran de lancement (racine provisoire, marqué comme tel) offre cinq entrées : bac à sable local, Sabre local, duel Steam, groupe UDP local, groupe Steam par liste d'identifiants. Chacune appelle **la même fonction du pont** que l'argument équivalent, avec les mêmes textes bruts, et ne contrôle aucune valeur en GDScript. Test : pour des valeurs refusées (champs vides, adresse hors de la boucle locale, port pris, identifiant faux, liste absente), le dictionnaire rendu par l'écran est égal, champ par champ, à celui de l'argument.
23. Un seul code de lancement : les arguments de ligne de commande et l'écran appellent la même fonction par mode. `main.gd` ne garde aucune copie de la logique.
24. Les arguments restent valides et inchangés : avec l'un des arguments de lancement ou de réglage listés dans le tableau (`--duel`, `--room`, `--track`, `--box`, `--anim-kit`, `--report-file`, `--quit-after`, `--provoke-panic`), la partie démarre directement, sans menu, avec les mêmes messages, sorties et codes de sortie. `main.tscn` garde son contrat : les tests l'instancient et lisent ses champs. Ces tests passent **sans modification** : `bridge_smoke`, `display_smoke`, `input_reader_test`, `skeleton_test`, `anim_kit_test`, `game_loop_test`, `panic_test`, `recording_test`, `playback_test`, `sabre_local_test`, `duel_steam_test`, `duel_udp_test`, `room_udp_test`, `room_udp_8_test`. Sans argument, le jeu s'ouvre sur l'écran de lancement ; un argument pour retrouver le démarrage direct actuel : attend T2.
25. Erreurs affichées : un refus du pont s'affiche **tel quel** (texte identique, rien de réécrit) sur l'écran, en gris clair, et le focus revient sur le contrôle qui a lancé. Rien n'est à moitié lancé : aucune partie n'a démarré, aucun socket n'est resté lié (le même lancement avec une adresse valide réussit juste après). Test sur le groupe UDP en boucle locale (ports donnés par le système, comme `room_udp_test.gd`).
26. Identifiant Steam : l'écran affiche l'identifiant rendu par le pont (`steam_id`) et peut le copier dans le presse-papiers (remplace `--duel=steam` seul et `--room=steam` seul). Obtenir l'identifiant initialise Steam : à la main seulement, jamais en test automatique.
27. Aucun appel Steam à l'ouverture d'un écran : seul l'appui sur une entrée Steam appelle le pont. Dans un build sans la feature `steam`, les entrées Steam restent présentes et affichent le message du pont.
28. Champs de saisie : un champ ne piège jamais le focus (`ui_up`, `ui_down` et `ui_cancel` en sortent, au clavier comme à la manette), et la valeur peut venir du presse-papiers. La saisie de texte à la manette n'est pas résolue ici : T8.

**Retour au menu**

29. Menu de partie : Échap, pendant une partie, ouvre un écran par-dessus sans arrêter ni mettre en pause la partie en ligne (GDD p. 4). Provisoire : deux entrées, « Reprendre » et « Retour au menu » ; le contenu réel attend H5. Pas de pause côté Godot.
30. Quitter une partie : « Retour au menu » écrit le relevé d'un groupe (une seule fois), libère la scène de partie, donc sa session et son socket, et ouvre la racine avec son focus initial. Pour les autres joueurs, c'est ce qui arrive quand on ferme la fenêtre : aucune règle nouvelle (H7). Test : deux hôtes en UDP dans un processus, l'un quitte ; son port est libre (un nouveau lancement sur la même adresse réussit) ; l'autre finit par passer à `interrupted` (borné en images, comme `duel_udp_test.gd`).
31. Fin d'une partie en ligne : quand `online_status` est final (`disconnected`, `desynchronized`, `failed`), les textes du HUD en ligne restent affichés et une invite provisoire propose de revenir au menu ; la valider fait comme le critère 30. Testé avec un faux objet qui rend chaque état final ; le cas réel (hôte libéré) est celui du critère 30. La fin d'un Sabre ou d'une manche hors soirée : attend H6.
32. Relance dans le même processus : après un retour au menu, un autre mode se lance (local, puis UDP). Après **une panique** : l'écran d'erreur existant reste, le menu de partie ne propose aucune nouvelle partie (ADR 0002). Quitter une partie Steam puis en relancer une dans le même processus (un seul client Steam par processus, ADR 0012) : non démontré, à la main (T9).

**Tests, captures, non-régression**

33. Les tests sont des scripts `godot/tests/menu_*.gd` lancés sans affichage (`"$GODOT4_BIN" --headless --path godot --script res://tests/menu_….gd`), code de sortie 0 ou 1 comme les existants, aucune ligne `ERROR` ni `WARNING`. Aucun ne dépend de l'horloge réelle, sauf ceux qui jouent l'UDP, bornés par un nombre d'images. Ils n'entrent dans `godot-smoke.sh` qu'après T2.
34. Captures : `godot/tools/capture_menus.gd` (outil de développement, hors CI) écrit dans un dossier donné un PNG de 1920 × 1080 par écran de la liste et par état : focus initial, un autre focus, message d'erreur visible, barre d'aide clavier et manette. Lancé avec `--headless`, il s'arrête avec un message clair au lieu d'écrire des images vides. Les captures se relisent à l'œil (Tom) ; les ranger dans le dépôt : T10.
35. Non-régression : `git diff main -- crates Cargo.lock` est vide (sauf décision contraire de l'ADR, alors `cargo test -p sb_godot` et Clippy passent) ; `bash scripts/ci/godot-smoke.sh` passe sans modification ; `config/features` de `project.godot` reste `4.7`. Les sommes figées, `SIM_VERSION` et les replays de référence ne bougent pas. Les seuls changements de `project.godot` sont ceux nommés par l'ADR.
36. Mesure affichée, sans limite affirmée : temps entre le démarrage du processus et le premier focus de la racine, et nombre de lignes `ERROR` ou `WARNING` (zéro attendu). Chiffres notés dans la PR (GDD p. 1 : moins de 30 s entre le lancement et la première partie).

### Piste design : attend la validation de la spec et les réponses citées

Aucun de ces points n'est codé avant sa réponse. Chacun se branche sur la pile, le thème et le catalogue de la piste technique.

| # | Élément | Ce que le GDD fixe | Ce qui manque | Attend |
|---|---|---|---|---|
| 37 | Écran titre | Logo et « appuie sur une touche » (p. 3) | Ce qu'il montre d'autre, quelle touche le passe, logo (nom final non fixé) | H1, H2 |
| 38 | Menu principal | Les 5 entrées et le drapeau (p. 3) | Parcours, sous-écrans « party privée ou publique », sort des entrées qui n'existent pas encore | H1, H18 |
| 39 | Langue | FR, EN, ES, drapeau en haut (p. 3) | Textes, traductions, qui traduit | H8, T6 |
| 40 | Options | Liste des rubriques (p. 4), réglages « config low » (p. 5), VSync et limiteur (p. 7) | Contenu de chaque réglage, ce qui s'applique tout de suite, remappage (spec ou ADR à part) | H15, H16, H17 |
| 41 | Lobby à code | Code de 6 lettres, invitation Steam, chat, couleurs, ping (p. 3, 4, 25) | Tout le réseau et Steam : spec à part | T3 |
| 42 | Règles d'un jeu, classement provisoire, podium, récap | Écrans et maquettes 12 à 14 (p. 3, 4, 25 ; guide) | Dépendent du mode Soirée : points, enchaînement | spec Soirée, H6 |
| 43 | Solo | Records en 3 classements, entraînement (p. 4) | Dépend de la spec 007 et des bots | spec 007, H18 |
| 44 | Profil, pass, tuto | Existence (p. 3, 4) | Aucune règle de progression écrite | H18, H19 |
| 45 | Sons, musique, transitions | « Musique partout, menus compris » (p. 4) | Liste des sons, budget, transitions | H11, H12 |
| 46 | Menu de partie réel | Échap sans pause en ligne (p. 4) | Contenu, comportement en local | H5 |

## Cas limites

| Cas | Comportement attendu |
|---|---|
| Manette branchée ou débranchée pendant un menu | Le focus reste ; clavier et souris continuent ; la barre d'aide passe au dernier périphérique utilisé ; aucune erreur |
| Plusieurs manettes | La navigation répond à toutes ; aucune n'a la priorité (comme le jeu : les manettes sont lues par appareil) |
| Aucune souris (Steam Deck, manette seule) | Tout reste atteignable (critère 10) |
| Appui sur la touche de validation qui a passé l'écran précédent, tenue | Ne valide rien dans l'écran suivant (critère 8) |
| Écran sans contrôle actif (tout désactivé) | Le test échoue : un écran a toujours un contrôle qui reçoit le focus |
| Bouton désactivé | Jamais focalisable ; la navigation le saute |
| Texte plus long que son contrôle | Renvoi à la ligne ou ellipse, jamais hors de la fenêtre (critère 19) |
| Champ de saisie avec le focus | `ui_up`, `ui_down` et `ui_cancel` en sortent ; la validation ne ferme pas l'écran |
| Fenêtre qui perd le focus (Alt-Tab) | Rien ne se passe dans le menu ; à son retour le focus est celui d'avant ; le jeu en dessous suit la règle existante de l'`InputReader` (tout relâché) |
| Direction tenue au moment d'ouvrir le menu de partie | Aucune entrée fantôme à la fermeture (critère 12) |
| Échap pendant la synchronisation d'une partie en ligne | Le menu de partie s'ouvre ; « Retour au menu » annule la mise en relation et libère le socket |
| Partie en ligne en état final | HUD existant conservé, invite de retour ajoutée (critère 31) ; la partie ne se relance pas toute seule |
| Panique de la simulation | Écran d'erreur actuel ; pas de nouvelle partie dans le processus (critère 32) |
| Refus du pont (liste d'identifiants absente, identifiant faux, port pris, relecture en cours) | Message du pont affiché tel quel sur l'écran de lancement ; rien de lancé |
| Build sans la feature `steam` | Entrées Steam présentes, message du pont (« compilez avec la feature `steam` ») ; aucun appel Steam |
| `--duel=udp` | Reste par argument seulement : outil de test, hors de l'écran (T7) |
| Argument inconnu ou `--room` sans valeur | Même message qu'aujourd'hui, jeu local ; l'écran de lancement ne s'ouvre pas |
| Deux lancements à la suite sur la même adresse | Le second réussit une fois le premier quitté (critère 30) |
| Touches F1 à F7 et F11 | Inchangées dans la scène de partie ; sans effet dans les menus (T7) |
| Fenêtre de 1280 × 800 (Steam Deck) ou 2560 × 1080 | Aucun contrôle hors de la fenêtre ; tailles exactes : T5 |
| Plein écran au lancement (`window/size/mode=3`) | Les menus l'héritent ; F11 reste actif |
| Langue sans glyphe (caractère espagnol absent de la police) | Le test de police échoue avant que le défaut n'arrive à l'écran |

## Tests attendus

- **Godot sans affichage**, `godot/tests/` (noms indicatifs, un par grand thème) : `menu_screens_test.gd` (critères 1 à 4, 14 à 21 : pile, liste, focus initial, thème, palette, police, catalogue) ; `menu_navigation_test.gd` (critères 5 à 11 : atteignabilité, retour, bords, un appui une action, trois périphériques avec de vrais événements, dernier périphérique, champs) ; `menu_launch_test.gd` (critères 22 à 28 : parité écran et arguments sur valeurs refusées, erreurs affichées, aucun appel Steam) ; `menu_return_test.gd` (critères 12, 13, 29 à 32 : isolement des entrées, menu de partie, quitter, état final avec faux objet, deux hôtes UDP, relance). Précédents : `display_smoke.gd`, `input_reader_test.gd`, `room_udp_test.gd`, `duel_steam_test.gd`.
- **Captures** : `godot/tools/capture_menus.gd`, avec fenêtre, relues par Tom (critères 17 et 34).
- **Non-régression des existants** : les 14 scripts du critère 24 et `godot-smoke.sh` sans modification ; `cargo test -p sb_godot` et Clippy si l'ADR décide de toucher au pont.
- **Déterminisme, synchronisation GGRS, replays de référence** : cette spec ne touche pas à `sb_sim`, `sb_net` ni `sb_replay`. Preuve : `git diff main -- crates Cargo.lock` vide ; les tests et sommes figées existants passent sans changement (`cargo test -p sb_sim -p sb_net -p sb_replay`, lancés une fois par le `test-runner` à la tâche 12).
- **À la main** (jamais comptés vérifiés) : critère 26 (identifiant Steam), critère 32 (quitter puis relancer une partie Steam), deux PC.

## Découpage

ADR à écrire par l'architecte, statut Proposé, avant le code de sa tâche : « écrans, pile, thème et catalogue » (tâche 1, numéro indicatif 0018). Il donne au moins une alternative et ce qu'on perd en la rejetant. Alternatives déjà connues, à départager :

| Choix | Alternative | Ce qu'on perd en la rejetant |
|---|---|---|
| Une scène par écran, une pile qui les garde, une liste unique | Un seul écran de menu qui montre et cache des panneaux | Moins de fichiers et un seul focus à gérer. Mais navigation, retour et tests ne s'isolent plus par écran : le test « chaque écran s'ouvre » n'a plus d'objet |
| Une scène par écran, une pile | Changer la scène entière à chaque écran | Le plus simple. On perd le retour et la superposition (le menu de partie par-dessus une partie qui tourne, critère 29) |
| L'écran de lancement crée un `SimDisplay`, tente le lancement, le passe à la scène de partie s'il réussit | L'écran passe une demande à `main.tscn`, qui lance et affiche l'erreur dans un jeu local, comme aujourd'hui | Aucune modification de la façon dont `main.gd` possède son `SimDisplay`. On perd l'erreur affichée **dans le menu** et « rien à moitié lancé » : le joueur atterrirait dans un bac à sable après un refus |
| Thème en fichier texte `.tres` | Thème construit par un script | Réglage visuel direct. On perd le test simple de la palette sur du code et des diffs lisibles |
| Catalogue de textes de Godot (clés), dès maintenant | Textes en dur marqués provisoires | Un seul passage à faire quand les 3 langues arriveront. On perd la rapidité du provisoire (T6) |
| Scène de partie libérée au retour (la session tombe avec elle) | Fonction du pont « quitter la partie en ligne » | Rien à écrire côté Rust. On perd l'état explicite de la session et on dépend du cycle de vie de Godot (à prouver, critère 30) |

### Piste technique : peut partir avant la validation

Une PR par tâche, relue par le `reviewer` contre la spec avant d'être finie. Les tâches 2 et 3 touchent des fichiers différents et peuvent avancer ensemble ; ensuite deux agents au plus en parallèle.

| # | Tâche | Agent | Dépend de | Taille (≤ 1/2 journée) | Vérification |
|---|---|---|---|---|---|
| 1 | **(piste technique)** ADR « écrans, pile, thème, catalogue » : organisation des scènes, pile, liste unique, scène principale et arguments, passage du `SimDisplay`, isolement des entrées, thème, catalogue, cycle de vie de la partie | `architecte` | — | 1/2 j | ADR relu par Tom ; couvre les mécanismes des critères 1 à 36 |
| 2 | **(piste technique)** Pile d'écrans, liste unique, racine vide, focus, retour, bords, un appui une action, aiguillage du démarrage selon les arguments | `godot-dev` | 1, T2 | 1/2 j | critères 1 à 8, 24 (démarrage) ; `menu_screens_test`, `menu_navigation_test` |
| 3 | **(piste technique)** Thème, styles d'état, test de palette et de teinte, police du thème, test de glyphes, tailles testées | `godot-dev` | 1 | 1/2 j | critères 14 à 19 ; `menu_screens_test` |
| 4 | **(piste technique)** Catalogue de textes, marque « provisoire », liste des textes provisoires, catalogue de test | `godot-dev` | 1, T6 | 1/4 j | critères 20 et 21 |
| 5 | **(piste technique)** Dernier périphérique, barre d'aide en texte, trois périphériques par vrais événements | `godot-dev` | 2, 3, 4 | 1/2 j | critères 9 à 11 |
| 6 | **(piste technique)** Code de lancement partagé : une fonction par mode, appelée par les arguments ; entrées bac à sable et Sabre de l'écran de lancement | `godot-dev` | 2, 3, 4 | 1/2 j | critères 22 (local), 23, 24 ; les 14 tests existants sans modification |
| 7 | **(piste technique)** Écrans de saisie : duel Steam, groupe UDP, groupe Steam ; erreurs affichées ; identifiant Steam et presse-papiers ; champs qui ne piègent pas le focus | `godot-dev` | 6 | 1/2 j | critères 22 (réseau), 25 à 28 ; `menu_launch_test` |
| 8 | **(piste technique)** Menu de partie (Échap) par-dessus la partie, isolement des entrées du jeu, aucune entrée fantôme | `godot-dev` | 2, 3, 6 | 1/2 j | critères 12, 13, 29 ; `menu_return_test` |
| 9 | **(piste technique)** Cycle de vie : quitter, relevé écrit une fois, socket libéré, invite en état final, relance dans le processus, panique | `godot-dev` | 7, 8 | 1/2 j | critères 30 à 32 (hors Steam) ; `menu_return_test` avec deux hôtes UDP |
| 10 | **(piste technique)** Parcours complet de tous les écrans par manette seule, clavier seul et souris | `godot-dev` | 7, 8 | 1/4 j | critères 4 à 6, 10 sur la liste complète |
| 11 | **(piste technique)** Script de captures de chaque écran et état | `godot-dev` | 7, 8 | 1/4 j | critère 34 ; lancé avec une fenêtre |
| 12 | **(piste technique)** Exécution complète : `godot-smoke.sh` inchangé, les 4 scripts de tests de menus, captures, `cargo test -p sb_sim -p sb_net -p sb_replay`, mesure du critère 36, relevé des lignes `ERROR` et `WARNING` | `test-runner` | 9, 10, 11 | 1/4 j | critères 33 à 36 ; rapport dans la PR |

### Piste design : attend la validation de la spec et les réponses citées

À découper plus finement quand le contenu existera : aucune tâche n'est taillée sur un écran dont Hugo n'a pas décrit le contenu.

| # | Tâche | Agent | Dépend de | Taille (≤ 1/2 journée) | Vérification |
|---|---|---|---|---|---|
| 13 | Spec ou ADR « lobbies à code » (réseau, Steam, hôte qui part, jamais en cours de soirée) | `architecte` | T3, H1 | 1/2 j | relue par Tom et Hugo |
| 14 | ADR « réglages et remappage des touches » : stockage, lecture par le pont, conflits de touches | `architecte` | H15, H16, H17 | 1/2 j | relu par Tom et Hugo |
| 15 | Écran titre | `godot-dev` | 2 à 4, H1, H2, nom et logo | 1/2 j | critère 37 ; captures relues par Hugo |
| 16 | Menu principal | `godot-dev` | 2 à 4, H1, H18 | 1/2 j | critère 38 ; captures |
| 17 | Langue et drapeau | `godot-dev` | 4, H8, T6 | 1/2 j | critère 39 |
| 18 | Options, première tranche (son, image, VSync, limiteur) | `godot-dev` | 14, H15 | 1/2 j | critère 40 ; à découper ensuite |
| 19 | Menu de partie réel | `godot-dev` | 8, H5, H7 | 1/2 j | critère 46 |
| 20 | Sons, musique, transitions | `godot-dev` | H11, H12 | à découper | critère 45 |
| 21 | Écrans après un jeu, Solo, profil, pass, tuto | `godot-dev` | spec Soirée, spec 007, H6, H18, H19 | à découper | critères 42 à 44 |

## Questions pour Hugo

Chaque critère cité attend la réponse ; rien n'est décidé à ta place.

1. **Liste et parcours des écrans.** Les maquettes 09 à 14 (validées le 17 décembre, `docs/guide-de-style.md`) font-elles foi pour la liste et la mise en page des écrans du jalon 6, ou attend-on la « carte des écrans et maquettes papier » de l'étape 5 de la roadmap (p. 2), qui n'est pas dans le dépôt ? « Jouer en ligne (party privée ou party publique) » (GDD p. 3) : un sous-écran, ou deux entrées du menu ?
2. **Écran titre.** En plus du logo et de « appuie sur une touche » (GDD p. 3), que montre-t-il ? Quelles touches le passent (toute touche, la souris, la manette) ? Le logo attend le nom final (SkillStick à vérifier) : quel texte met-on en attendant ?
3. **Retour et bords.** Sur le premier écran, « retour » ne fait rien, ou propose de quitter le jeu ? Au bout d'une liste, le focus boucle-t-il ou s'arrête-t-il ? Sur quel contrôle retombe-t-on en revenant à un écran ?
4. **Clavier et souris.** La navigation au clavier se fait-elle aux flèches seulement, ou aussi à ZQSD (position physique) ? Le survol de la souris donne-t-il le focus, ou seul le clic compte ? Le curseur est-il visible dans les menus et caché en partie ?
5. **Menu de partie (Échap).** Quelles entrées (le GDD, p. 4, ne le dit pas) ? Le stickman reste-t-il immobile pendant que le menu est ouvert, ou garde-t-on les touches du jeu ? En local (hors ligne), Échap met-il en pause ? L'option de pause « si un joueur a un souci » en party privée : qui la déclenche et comment ?
6. **Fin d'une partie hors soirée.** Après un duel au sabre, une manche de Roi ou un essai (Versus libre, Record solo), quel écran voit-on, et que propose-t-il (rejouer, retour) ? Le GDD décrit seulement la suite d'une Soirée (classement provisoire, podium, récap, lobby).
7. **Quitter en plein jeu.** Quitter volontairement une partie en ligne vaut-il une déconnexion comme fermer la fenêtre (duel : pause de 60 s puis forfait, fiches p. 6 ; groupe : un bot, GDD p. 3), ou un départ immédiat avec un autre effet ? Faut-il demander confirmation ?
8. **Textes et langues.** Qui écrit les libellés définitifs, avec quel ton (le GDD tutoie : « appuie sur une touche ») ? Qui traduit en anglais et en espagnol, et quand ? Les textes provisoires de cette spec en français, listés par un test, te conviennent-ils comme base ?
9. **Apparence de la sélection.** Les règles du guide (plus grande, blanc pur, barre épaisse à gauche) valent-elles pour tous les contrôles (cases, sélecteurs, champs, listes, lignes de joueurs) ? Dans la maquette du lobby, le contour cyan de la première ligne est-il la sélection ou « c'est toi » ? Fond des menus : « grille ou points » (guide), lequel ?
10. **Icônes de touches.** Dessinées par toi ou textes en lettres (« ENTRÉE », « A ») ? Un jeu d'icônes par famille de manette (A et B pour Xbox, croix et rond pour PlayStation : GDD p. 5), et lesquels ? En attendant, la barre d'aide est du texte.
11. **Sons de menu et musique.** Quels sons (navigation, validation, retour, erreur) ? La musique des menus (GDD p. 4 : « partout, menus compris »), qui la choisit et avec quel budget (30 € par mois, `Equipe et outils`, p. 1) ?
12. **Transitions.** Aucune, ou lesquelles ? Le GDD veut des « animations fluides » (p. 2) mais interdit flou et particules.
13. **Écrans sans maquette.** Solo, profil, pass, options et récap n'ont pas de maquette (guide). Dans quel ordre les veux-tu, et lesquels sont indispensables au jalon 6 ?
14. **Langue.** Le drapeau en haut (GDD p. 3) : même place sur tous les écrans, ou seulement au menu principal ? Langue choisie au premier lancement ou détectée ?
15. **Options : contenu.** Pour chaque rubrique (son, image, touches, sensibilité, daltonien, p. 4) : quels réglages précis (volumes séparés ? plein écran, VSync, limiteur d'images ? sensibilité de quoi ?), lesquels s'appliquent tout de suite, lesquels à la prochaine partie ? Le « choix de la teinte danger » (GDD p. 5) contredit-il « une seule teinte réservée » (p. 2) ?
16. **Touches remappables.** Recommencer et Pause sont des touches de menu à part (fiches p. 1) : sont-elles remappables comme les autres ? Que fait-on quand deux actions prennent la même touche ? Un bouton « tout réinitialiser » ?
17. **Détection du QWERTY.** Le jeu lit les touches par position physique (ZQSD sur un clavier AZERTY, WASD sur un QWERTY). Est-ce ce que « détection automatique du QWERTY » (GDD p. 5) veut dire, ou attends-tu un réglage visible ?
18. **Entrées sans contenu.** Au jalon 6, que fait le menu principal des entrées qui n'existent pas encore (Profil, Pass, Solo) : cachées, grisées, avec un texte « bientôt » ?
19. **Tuto et règles.** Le tuto facultatif du premier lancement et l'écran de règles de 10 s sont-ils au jalon 6 ou après ?

## Questions pour Tom

1. **Validation.** Valides-tu cette spec, y compris l'exception du 19 décembre (menus préparés avant la fin des jalons 4 et 5) ? Que faut-il corriger avant de lancer la piste technique ?
2. **CI et scène principale.** Les tests de menus entrent-ils dans `scripts/ci/godot-smoke.sh` (une ligne `run` par script, quelques secondes chacun, `menu_return_test` joue l'UDP et prend un `timeout` comme `duel_udp_test.gd`), dans un script à part, ou restent-ils à la main ? La scène principale du projet devient-elle l'écran de lancement (alors `run --quit-after 10` du script teste le menu et non plus la partie : il faudrait passer `res://main.tscn` à la main), ou garde-t-on `main.tscn` et ajoute-t-on un argument qui ouvre le menu ? Sans argument, le jeu s'ouvre-t-il sur le menu, et un argument (par exemple `--no-menu`, nom indicatif) garde-t-il le bac à sable direct pour toi ? Rien dans la CI ne change avant ta réponse.
3. **Lobbies à code.** Dans cette spec ou une autre ? Ma recommandation : une spec à part (009) : elle touche `sb_net` et les lobbies Steam de l'app 480 (partagés avec tous les testeurs), le passage d'un code à un lobby, l'hôte qui part, et elle demande la relecture réseau. Cette spec-ci s'arrête avant.
4. **Police.** Aucune police dans le dépôt : la planche des fonds de Hugo cite Outfit et Inter (Google Fonts, licences à vérifier avant tout ajout), le guide demande une sans-serif arrondie et grasse « provisoire ». On garde la police de repli de Godot jusqu'à la réponse de Hugo (critère 18), ou on ajoute Outfit maintenant (un fichier binaire dans le dépôt : à ta décision, avec sa licence notée dans le dépôt) ? Les caractères Ⓐ et Ⓑ du guide risquent de manquer à la police de repli (à vérifier) : barre d'aide en texte ou en formes dessinées ?
5. **Résolution et échelle.** La base est 1920 × 1080 en `canvas_items` et `expand`, avec des bandes sombres autour de la zone 16:9 (`bands.gd`). L'interface reste-t-elle dans la zone 16:9 comme le jeu, ou s'étend-elle sur toute la fenêtre ? Quelles tailles de fenêtre faut-il tester (1280 × 800 pour un Steam Deck : « presque rien » à coûter pour le GDD p. 28, « sans importance » pour Hugo, roadmap p. 4) ? Taille minimale de texte ? Les menus s'ouvrent-ils en plein écran comme le jeu aujourd'hui (`window/size/mode=3`, gênant pour le dev) ?
6. **Catalogue de textes dès maintenant** (clés de Godot, français seul), ou textes en dur marqués provisoires et un seul passage plus tard ? Je recommande le catalogue : l'ajouter après touche chaque écran, et le GDD impose trois langues (p. 3).
7. **Outils de développement.** F4 (Sabre), F5 et F6 (replays), F7 (kit d'animation), l'identifiant Steam à taper et le ping figurent dans `docs/decisions-jour.md` comme « un menu au jalon 6 ». Restent-ils des touches de développement (cette spec ne les touche pas), ou deviennent-ils des entrées de menu ? `--duel=udp` et `--room=udp` : dans l'écran de lancement, ou seulement par arguments ? (Cette spec garde le duel UDP hors de l'écran.)
8. **Saisie à la manette.** Les champs provisoires (identifiants Steam, adresses) se remplissent au clavier ou par collage du presse-papiers ; à la manette seule on ne peut pas taper. Suffisant pour un écran de développement, ou veux-tu un clavier d'écran ?
9. **Quitter, puis relancer par Steam.** Il n'y a qu'un client Steam par processus (ADR 0012) : l'essai « quitter une partie Steam, en relancer une » se fait à la main sur deux PC avec un compte Steam chacun. Quand, et avec qui ?
10. **Captures.** Les ranger dans le dépôt (`docs/menus/` par exemple, comme `docs/animations/captures-jeu/`) ou seulement les produire à la demande ?
11. **Relecture.** La tâche 9 (libérer la session en ligne, relevé, socket) touche le cycle de vie du réseau sans toucher `sb_net` : une relecture normale, ou la relecture à 3 relecteurs des PR réseau ? Jusqu'au 21 décembre, tu es le seul relecteur humain.
12. **ADR.** Peux-tu relire l'ADR de la tâche 1 avant que les tâches 2 à 11 ne commencent ? Il fixe la scène principale, le passage du `SimDisplay` et le cycle de vie de la partie, que les 10 tâches suivantes supposent.

## Réponses de Tom (19 décembre 2026)

Tom a accepté toutes les recommandations de Claude.

- **1** : spec validée.
- **9** : l'essai Steam à deux PC est remis à plus tard.
- **11** : pas de relecture réseau en plus pour la tâche 9.
- **12** : relecture de l'ADR 0018 mise de côté ; T-A tranchée : on garde le retour au menu après une désynchronisation ou une erreur de session.

- **2** : les tests de menus entrent dans `scripts/ci/godot-smoke.sh` ; `menu_return_test.gd` y passe par le même contrôle que `panic_test.gd` (ses deux lignes `ERROR` attendues), les tests qui jouent l'UDP sous `timeout` comme `duel_udp_test.gd`. Le menu reste derrière l'argument `--menu` jusqu'à la fin du jalon 6 ; `main.tscn` reste la scène principale.
- **3** : les lobbies à code feront l'objet d'une spec à part (009), relue comme une PR réseau.
- **4** : police de repli de Godot jusqu'à la réponse de Hugo ; aucun fichier de police ajouté. Les pastilles de manette sont dessinées par le code (le glyphe Ⓐ manque à la police de repli, constaté).
- **5** : l'interface reste dans la zone 16:9 ; elle est aussi vérifiée en 1280 × 800 (Steam Deck). Pour le développement, le jeu se lance en fenêtre avec l'option `--windowed` de Godot ; `project.godot` n'est pas changé.
- **6** : catalogue de textes, français seul (déjà en place).
- **7** : F4 à F7 restent des touches de développement ; le duel UDP reste par argument seulement.
- **8** : à la manette, coller le presse-papiers par A suffit pour ces écrans de développement ; pas de clavier d'écran.
- **10** : captures rangées dans `docs/menus/` (déjà en place).

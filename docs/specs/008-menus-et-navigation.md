# 008 — Menus et navigation (début du jalon 6)

> **Statut** : écrite en autonomie le 19 décembre 2026 par l'architecte. **Validée par Tom le 19 décembre 2026**. **Hugo a répondu le 20 décembre 2026** aux questions H1 à H19 (réponses 53 à 71 de `reponses-hugo-104.md`), au nom du jeu (72) et aux textes provisoires (73) : ses choix sont marqués « (Hugo, 20/12) » et chaque question plus bas porte sa réponse. Les « attend Hn » de H1 à H19 sont levés, sauf les trous écrits à la fin de la section « Questions pour Hugo ». La piste design n'attend donc plus ces réponses ; ses tâches restent à découper (voir « Décisions de Hugo » et le tableau des tâches). Exception décidée par Tom le 19 décembre 2026 : les jalons 4 et 5 ne sont pas « finis » (les règles du Roi et la piste design du Parkour attendent Hugo, absent jusqu'au lundi 21 décembre 2026), on prépare quand même les menus du jalon 6. Seule la **piste technique** (tâches 1 à 12, aucune décision de game design, contenu provisoire et remplaçable) peut partir avant la validation. Le reste attendait la validation de cette spec (donnée) et les réponses de Hugo (données le 20/12, voir ci-dessus). Aucun choix provisoire n'est pris à sa place : un critère qui dépend d'une question ouverte est marqué « attend Hn » ou « attend Tn » et n'est pas codé avant la réponse. Chaque PR fusionnée sans Hugo est ajoutée à `docs/a-relire-hugo.md`.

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
| Options | Son, image, touches, sensibilité, mode daltonien. Réglages « config low » : modes daltoniens, teinte du danger, épaisseur des traits, fond clair ou sombre, sons d'alerte renforcés (retenus par Hugo, 20/12, série 2, n° 33 : voir « Décisions de Hugo »). VSync désactivable, limiteur d'images réglable. Aucun réglage ne donne un avantage | GDD p. 4, 5, 7 |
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
| Lancement | Arguments après `--` : `--duel=udp\|steam` (`--slot`, `--local`, `--peer`), `--room=udp\|steam` (`--slot`, `--local`, `--peers`, `--ids`, `--ids-file`), `--track`, `--box`, `--anim-kit`, `--report-file`, `--quit-after`, `--provoke-panic`. Sans eux, le bac à sable local démarre seul. Un refus du pont laisse le jeu local avec le message à l'écran et dans la sortie (remplacé par la spec 003, critère 59 : pas d'arène, le message reste). | `main.gd` |
| Pont | `SimDisplay` : `start`, `toggle_sabre`, `start_duel_udp`, `start_duel_steam`, `start_room_udp`, `start_room_steam` rendent un dictionnaire (`ok`, `message`, et pour Steam `duel`, `steam_id`). `online_status` dit `synchronizing`, `running`, `interrupted`, `disconnected`, `desynchronized`, `failed`. Un refus ne laisse rien à moitié lancé. | `display.rs` |
| Fin et remplacement | Une partie en ligne qui n'est pas dans un état final ne se remplace pas (`start` rend faux). Aucune fonction pour la quitter : le seul moyen est de fermer la fenêtre (le relevé s'écrit alors). Le bac à sable n'a pas de fin ; le Sabre a une phase « fini ». | `host.rs`, `main.gd` |
| Panique | Écran d'erreur « Relancez le jeu » ; rien ne repart (ADR 0002). | `main.gd` |
| Touches de développement | F1 boîte, F2 arène, F3 vitesse, F4 Sabre local, F5 enregistrer, F6 relire, F7 kit d'animation, F11 plein écran. | `main.gd` |
| Entrées de jeu | `InputReader` lit les événements bruts dans `_input` et ne marque rien comme traité : Espace, Maj, A et B de la manette servent au jeu **et** à `ui_accept` ou `ui_cancel`. Positions physiques (ZQSD en AZERTY). Liaisons écrites en dur : pas de remappage. | `input_reader.rs`, `input.rs` |
| Fenêtre | Base 1920 × 1080, étirement `canvas_items`, `expand`, plein écran au lancement. Des bandes (`bands.gd`) recouvrent ce qui dépasse la zone 16:9, couleur #1E2230. | `project.godot`, `bands.gd` |
| Couleurs d'interface déjà dans le code | #1E2230 fond, #F2F2F2 texte et sol, #8A90A0 gris d'interface, #394058 repères, #505668 gris sombre, #D9DEE8 acier clair, blanc pur. Les textes en ligne ne sont jamais rouge-orangé ni jaune. | `main.gd`, `online_hud.gd` |
| Tests et captures | Godot sans affichage dans `godot/tests/` (`godot-smoke.sh` en lance une partie, mais pas `room_udp_test.gd` ni `room_udp_8_test.gd`). Captures : outils de `godot/tools/` à lancer **avec** une fenêtre (le rendu sans affichage ne donne pas d'image). | `scripts/ci/godot-smoke.sh`, `capture_kits.gd` |

## Hors périmètre

- Lobby à code de 6 lettres, invitation Steam, liste d'amis, chat, choix de couleur, alerte de ping, enchaînement des jeux, vote, points, barème, podium, récap, écran des règles de 10 s : jalon 6, autres specs (T3). L'écran de règles arrive à l'étape des menus ; le tuto vient plus tard (Hugo, 20/12, réponse 71).
- Remappage des touches et stockage des réglages : les liaisons sont écrites en dur dans `input.rs`, c'est un travail du pont qui a sa propre spec. Hugo a décidé le contenu (réponses 67 et 68, voir « Décisions de Hugo »).
- Profil, pass, XP, titres, cosmétiques, Solo et ses tableaux, entraînement et bots, tuto. Tournoi.
- Traductions anglaise et espagnole, voix d'annonceur, musique, sons de menu, logo, animations de transition (décidés par Hugo, 20/12, réponses 60, 63 et 64 : voir « Décisions de Hugo » ; hors de la piste technique).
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
6. Retour toujours possible : `ui_cancel` ferme l'écran du dessus et rend le précédent, sur tous les écrans sauf la racine ; en le répétant on atteint la racine en au plus autant d'appuis que la profondeur. Aucun écran n'est un cul-de-sac. Sur la racine, « retour » propose de quitter le jeu (Hugo, 20/12, réponse 55) : le test vérifie que la proposition s'ouvre, sans erreur et sans sortie du jeu tant qu'on ne la valide pas.
7. Bords de la liste : le comportement en haut et en bas d'un écran (le focus boucle ou s'arrête) est un seul réglage, le même sur tous les écrans, et le test le lit au lieu de le supposer. **Valeur : les listes bouclent (Hugo, 20/12, réponse 55).** Au retour sur un écran, le curseur revient sur le choix quitté (même réponse ; voir critère 4).
8. Un appui, une action : les répétitions de touche (`echo`) sont ignorées. Ouvrir un écran avec la touche de validation encore tenue ne valide rien dans le nouvel écran. Un retour tenu ne ferme qu'un écran.

**Trois périphériques**

9. Mêmes actions au clavier (flèches, Entrée, Échap), à la manette (croix, stick gauche au-delà de la zone morte, A, B) et à la souris (clic gauche sur un contrôle : focus puis activation ; clic dans le vide : rien). Testé avec de vrais événements (touche, bouton et mouvement de manette, bouton de souris) et non seulement des actions simulées. Les liaisons par défaut de Godot sont relues dans l'InputMap par le test, pas supposées. **Navigation au clavier : flèches et ZQSD ; le survol de la souris sélectionne ; le curseur se cache dès qu'on utilise le clavier ou la manette (Hugo, 20/12, réponse 56).**
10. Chaque écran se parcourt entièrement avec la manette seule (critères 4 à 6 rejoués avec des événements de manette), et entièrement avec le clavier seul. Aucun écran n'exige la souris.
11. Dernier périphérique : une seule source dit si le dernier événement venait du clavier-souris ou de la manette ; la barre d'aide (valider, retour) montre les noms de touches de ce périphérique, jamais un mélange. Texte provisoire, noms écrits en toutes lettres, sans icône : les icônes viendront du pack gratuit de Kenney (Xbox, PlayStation, clavier-souris ; Hugo, 20/12, réponse 62). Test : souris, puis manette, puis clavier, puis deux événements dans la même image (le dernier gagne).

**Isolement des entrées**

12. Un écran qui capte la navigation n'envoie rien au jeu : tant qu'il est ouvert au-dessus d'une partie, `InputReader.take_step` rend l'entrée vide après des appuis de navigation (Espace, A et B servent au jeu comme au menu, voir le tableau ci-dessus). Une direction tenue à l'ouverture puis relâchée pendant le menu ne laisse aucune entrée fantôme à la fermeture. **Le stickman reste immobile pendant le menu (Hugo, 20/12, réponse 57) : en ligne, il ne reçoit plus de commandes, mais sa chute continue (Hugo, 20/12, série 2, n° 39, choix A)**, ce qui est exactement le mécanisme de l'ADR 0018 (entrée vide, la simulation avance) ; ce critère ne prouve que le mécanisme. Aucune règle de jeu à poser.
13. Aucun élément d'interface n'est ajouté en permanence sur l'aire de jeu (GDD p. 3) : sans menu ouvert ni fin de partie, le nombre de contrôles visibles ajoutés par cette spec à la scène de partie est nul.

**Thème, police, taille**

14. Un seul thème, appliqué à la racine de l'interface. Aucune scène ni aucun script des écrans ne redéfinit une couleur ou une taille de police (aucun `theme_override_*` ni `add_theme_*_override`) : test de balayage du dossier des écrans.
15. Palette (le contour « c'est toi » est **blanc pur**, déjà dans cette liste : aucune couleur de plus, Hugo, 20/12, série 2, n° 17) : chaque couleur du thème figure dans une liste écrite dans le test : les couleurs d'interface déjà dans le code (#1E2230, #F2F2F2, #8A90A0, #394058, #505668, #D9DEE8, blanc pur) et, si besoin, les 8 couleurs de l'ADR 0005. Aucune nouvelle couleur sans changer cette liste, donc sans relecture.
16. Une couleur = un sens : aucune couleur du thème ne tombe dans la zone rouge, orange, ambre ou jaune (teinte HSV de 340° à 65° avec saturation d'au moins 25 %), et le thème ne contient aucune couleur de joueur. Les messages d'erreur sont en blanc ou gris clair (guide : « jamais de rouge, d'orange, d'ambre ni de jaune dans l'interface »).
17. Styles d'état : pour chaque type de contrôle (bouton, case, sélecteur, champ, liste), le style « focus » existe et diffère de « normal » et de « désactivé » ; la sélection se lit sans la couleur seule, selon les règles communes du guide (plus grande, blanc pur, barre épaisse à gauche, les autres atténuées). **La même règle de sélection vaut partout (Hugo, 20/12, réponse 61).** Le rendu exact se règle aux captures. Vérifié par le test des styles et par les captures du critère 32.
18. Police : le thème désigne une seule police, et tous les textes l'utilisent. Aucun fichier de police n'est ajouté avant la réponse T4. Les caractères français et espagnol (é è ê à ç œ ñ ¿ ¡) ont un glyphe dans cette police (`has_char`), sinon le test échoue.
19. Taille : l'interface est dessinée pour la base 1920 × 1080 de `project.godot` (le zoom 130/96 de l'ADR 0003 ne concerne que le jeu). À chaque taille de fenêtre testée, aucun contrôle visible ne dépasse la fenêtre. Tailles et zone (16:9 comme les bandes du jeu, ou étendue) : attend T5.

**Textes**

20. Catalogue unique : aucun texte littéral dans les scènes et scripts des écrans, seulement des clés. Chaque texte provisoire est marqué comme tel (marque fixée par l'ADR) ; un test affiche la liste des textes provisoires restants, qui est la liste de ce que Hugo doit remplacer. Attend T6 (sans catalogue : les textes en dur sont marqués par un préfixe commun, même test). **Les textes provisoires sont gardés comme base (Hugo, 20/12, réponse 73) ; Claude écrit les textes définitifs (tutoiement, court, un peu fun), Hugo les valide, Claude les traduit en anglais et en espagnol, des potes les relisent avant le Playtest (réponse 60). La marque « PROVISOIRE » d'un texte reste jusqu'à ce que Hugo valide ce texte (Hugo, 20/12, série 2, n° 40).**
21. Un catalogue de test d'une autre langue change le libellé d'un bouton sans toucher à l'écran. Aucune traduction réelle n'est écrite dans la piste technique (anglais et espagnol : voir réponse 60).

**Lancement provisoire**

22. L'écran de lancement (racine provisoire, marqué comme tel) offre cinq entrées : bac à sable local, Sabre local, duel Steam, groupe UDP local, groupe Steam par liste d'identifiants. Chacune appelle **la même fonction du pont** que l'argument équivalent, avec les mêmes textes bruts, et ne contrôle aucune valeur en GDScript. Test : pour des valeurs refusées (champs vides, adresse hors de la boucle locale, port pris, identifiant faux, liste absente), le dictionnaire rendu par l'écran est égal, champ par champ, à celui de l'argument.
23. Un seul code de lancement : les arguments de ligne de commande et l'écran appellent la même fonction par mode. `main.gd` ne garde aucune copie de la logique.
24. Les arguments restent valides et inchangés : avec l'un des arguments de lancement ou de réglage listés dans le tableau (`--duel`, `--room`, `--track`, `--box`, `--anim-kit`, `--report-file`, `--quit-after`, `--provoke-panic`), la partie démarre directement, sans menu, avec les mêmes messages, sorties et codes de sortie. `main.tscn` garde son contrat : les tests l'instancient et lisent ses champs. Ces tests passent **sans modification** : `bridge_smoke`, `display_smoke`, `input_reader_test`, `skeleton_test`, `anim_kit_test`, `game_loop_test`, `panic_test`, `recording_test`, `playback_test`, `sabre_local_test`, `duel_steam_test`, `duel_udp_test`, `room_udp_test`, `room_udp_8_test`. Sans argument, le jeu s'ouvre sur l'écran de lancement ; un argument pour retrouver le démarrage direct actuel : attend T2. **Exception** (25/12, spec 003, critère 59) : une partie en ligne refusée n'ouvre plus d'arène et son message reste ; les tests qui affirment le jeu local derrière un refus (`duel_steam_test`, `duel_udp_test`, `room_udp_test`, et `menu_launch_test`) changent sur ce seul point.
25. Erreurs affichées : un refus du pont s'affiche **tel quel** (texte identique, rien de réécrit) sur l'écran, en gris clair, et le focus revient sur le contrôle qui a lancé. Rien n'est à moitié lancé : aucune partie n'a démarré, aucun socket n'est resté lié (le même lancement avec une adresse valide réussit juste après). Test sur le groupe UDP en boucle locale (ports donnés par le système, comme `room_udp_test.gd`).
26. Identifiant Steam : l'écran affiche l'identifiant rendu par le pont (`steam_id`) et peut le copier dans le presse-papiers (remplace `--duel=steam` seul et `--room=steam` seul). Obtenir l'identifiant initialise Steam : à la main seulement, jamais en test automatique.
27. Aucun appel Steam à l'ouverture d'un écran : seul l'appui sur une entrée Steam appelle le pont. Dans un build sans la feature `steam`, les entrées Steam restent présentes et affichent le message du pont.
28. Champs de saisie : un champ ne piège jamais le focus (`ui_up`, `ui_down` et `ui_cancel` en sortent, au clavier comme à la manette), et la valeur peut venir du presse-papiers. La saisie de texte à la manette n'est pas résolue ici : T8.

**Jeux en ligne nommés et identifiants Steam retenus** (source : Tom, retour de jeu du 25/12)

47. L'écran « Jouer en ligne » (racine du critère 22) propose, dans cet ordre : « Sabre, duel à 2 » (écran du duel Steam, focus initial), « Last Stand, 2 à 8 » (écran du groupe Steam), les outils de développement (bac à sable, groupe UDP local, marqués « outil de dev »), « Retour ». « Entraînement Sabre » et « Entraînement Last Stand » (on y est seul aux commandes) sont sur l'écran SOLO, avec Flow (critère 43) **(P, choix du producteur du 26/12 : à voir par Tom et Hugo)**. Dans le jeu exporté (`Build.exported`, critère 48), les outils de développement n'existent pas. Les deux écrans Steam portent le nom de leur jeu en titre et disent en une phrase quoi faire. Les écrans « duel Steam » et « groupe Steam » sont préremplis avec la dernière saisie **acceptée** de chacun, deux valeurs séparées. Acceptée : le pont a répondu `ok` et une partie commence (`duel` vrai) avec un champ non vide. Un refus, « Voir mon identifiant » et un lancement champ vide n'écrivent rien. Rangement dans `user://settings.cfg` (`[steam] duel_peer`, `group_ids`), saisie telle que tapée sans les espaces autour ; hors des réglages, donc RÉINITIALISER ne l'efface pas ; ni lu ni écrit sans affichage. Valeur illisible, trop longue ou avec d'autres caractères que chiffres, « + », virgules et blancs : champ vide. Le champ reste modifiable ; rempli, le focus initial est sur le bouton de lancement, vide, sur le champ. Ces identifiants sont personnels : ni la console, ni un relevé, ni un test, ni une doc ne les reçoivent de ce code. Test : `menu_options_test.gd`, `settings_two_windows_test.gd`, `menu_launch_test.gd` (faux résultat du pont, identifiants inventés ; les deux jeux ouvrent leur écran ; jeu exporté imposé par `Build.exported`).
48. Jeu exporté : les raccourcis de développement F1 à F4 et F6 à F9 ne font rien, dans les menus, en partie, en pause et en fin de match ; l'argument `--dev-keys` (après `--`) les rend. Depuis l'éditeur ils marchent. F5 (écrire le replay, pour l'envoyer après un problème en ligne) et F11 (plein écran) restent pour tous (P). F5 répond aussi avec un écran de menu ouvert sur la partie (pause, fin, résultat) ; son message montre `%APPDATA%\…` et non le chemin complet, sauf hors de ce dossier. Une seule source dit si c'est le jeu exporté : `godot/build.gd`. Test : `dev_keys_test.gd`.

**Retour au menu**

29. Menu de partie : Échap, pendant une partie, ouvre un écran par-dessus sans arrêter ni mettre en pause la partie en ligne (GDD p. 4). Depuis la tâche 19 : « Reprendre », « Options » et « Quitter la partie » (avec confirmation). **Contenu réel (Hugo, 20/12, réponse 57 ; « Quitter » = quitter la partie, pas le jeu, Hugo, 20/12, série 2, n° 38, choix A) : Reprendre, Options et Quitter, plus « Demander une pause » en party privée (vote à la majorité, 60 s au plus, soit 3 600 pas) ; hors ligne, Échap met le jeu en pause.** Pas de pause décidée côté Godot : le vote et la pause hors ligne sont des règles du pont (tâche 19).
30. Quitter une partie : « Quitter la partie », puis « Oui, quitter » (le focus est sur « Non, rester »), écrit le relevé d'un groupe (une seule fois), libère la scène de partie, donc sa session et son socket, et ouvre la racine avec son focus initial. **Règle décidée par Hugo (20/12, réponse 59) : quitter est un départ immédiat, avec une confirmation ; en groupe un bot reprend le stickman, en duel c'est un forfait immédiat** (côté pont, pas côté Godot ; la confirmation est un écran). Test : deux hôtes en UDP dans un processus, l'un quitte ; son port est libre (un nouveau lancement sur la même adresse réussit) ; l'autre finit par passer à `interrupted` (borné en images, comme `duel_udp_test.gd`).
31. Fin d'une partie en ligne : quand `online_status` est final (`disconnected`, `desynchronized`, `failed`), les textes du HUD en ligne restent affichés et une invite provisoire propose de revenir au menu ; la valider fait comme le critère 30. Testé avec un faux objet qui rend chaque état final ; le cas réel (hôte libéré) est celui du critère 30. **Fin d'un Sabre ou d'une manche hors soirée (Hugo, 20/12, réponse 58) : écran de résultat avec Revanche (en duel, les deux joueurs doivent accepter), Changer de jeu, Retour au menu.** En ligne seulement, dès que le gagnant s'affiche, le HUD dit au joueur lequel il est : contour blanc et mot « TOI » (P) sur sa ligne du classement au Last Stand, sous le texte du gagnant au Sabre ; rien de tel en local ni en relecture.
    **31 bis. Revanche en ligne (retour de jeu de Tom, 25/12 ; règle tranchée par le producteur, d'après la réponse 58).** À la fin d'un match en ligne (Sabre à 2, Last Stand de 2 à 8 ; ni le bac à sable, ni une relecture), le même écran de résultat s'ouvre avec deux choix, « Revanche » et « Retour au menu », sans « Changer de jeu ».
    - **Ouverture** : quand la fin est **confirmée** chez ce joueur (jamais sur une fin prédite), après le même délai qu'en local.
    - **Accord** : quand tous les joueurs ont choisi « Revanche », un nouveau match repart avec les mêmes joueurs, aux mêmes places, sur un nouveau tirage commun. Celui qui a accepté lit qui a accepté et qui est attendu ; « Retour au menu » reste possible jusqu'au départ du match.
    - **Départ** (« Retour au menu », « Quitter la partie » du menu de partie après la fin, coupure, jeu fermé) : pas de revanche. Les autres lisent qui est parti, puis reviennent à l'écran en ligne sans quitter le jeu. Celui qui part revient au menu principal. Seuls ceux dont l'absence est sûre sont nommés ; dans le doute, « La revanche n'a pas pu s'ouvrir ».
    - **Aucun vote involontaire** : après la fin confirmée, les touches de jeu ne sont plus envoyées. Marteler ses touches à la fin ne choisit rien : l'écran de résultat, en ligne comme en local, n'écoute qu'après 0,4 s sans aucun nouvel appui. Une touche ou un stick tenu ne le bloque pas.
    - **Jamais « forfait »** sur une fin affichée, même seulement prédite, ni pendant qu'une revanche s'ouvre.
    - **Versions** : un jeu d'avant la revanche (0.1.3, mêmes règles) est refusé à la poignée de main, des deux côtés (`PROTOCOL`, spec 003, critère 58).
    - **Replay** : celui du match fini est complet, le même chez tous, et ne contient aucun vote.
    - Les règles (vote, accord, graine) sont dans le pont ; Godot affiche un état et transmet un choix. Mécanisme : ADR 0011, « Revanche en ligne ».
    - Tests : deux hôtes au Sabre, 3 et 8 au Last Stand, cartes de partie comprises, avec retard, gigue et pertes ; accord puis second match synchronisé sur une autre graine commune ; trois revanches de suite ; votes simultanés ; refus ; coupure pendant le vote ; derniers paquets perdus ; martèlement. Par Steam entre deux PC : à la main.
32. Relance dans le même processus : après un retour au menu, un autre mode se lance (local, puis UDP). Après **une panique** : l'écran d'erreur existant reste, le menu de partie ne propose aucune nouvelle partie (ADR 0002). Exception (P) : après une panique pendant la synchronisation d'une partie lancée par le menu, la carte « Retour au menu » reste proposée (spec 003, critère 59). Sur cet écran d'erreur ou de refus, la carte est au centre et porte le titre, le message et le bouton. Quitter une partie Steam puis en relancer une dans le même processus (un seul client Steam par processus, ADR 0012) : non démontré, à la main (T9).

**Tests, captures, non-régression**

33. Les tests sont des scripts `godot/tests/menu_*.gd` lancés sans affichage (`"$GODOT4_BIN" --headless --path godot --script res://tests/menu_….gd`), code de sortie 0 ou 1 comme les existants, aucune ligne `ERROR` ni `WARNING`. Aucun ne dépend de l'horloge réelle, sauf ceux qui jouent l'UDP, bornés par un nombre d'images. Ils n'entrent dans `godot-smoke.sh` qu'après T2.
34. Captures : `godot/tools/capture_menus.gd` (outil de développement, hors CI) écrit dans un dossier donné un PNG de 1920 × 1080 par écran de la liste et par état : focus initial, un autre focus, message d'erreur visible, barre d'aide clavier et manette. Lancé avec `--headless`, il s'arrête avec un message clair au lieu d'écrire des images vides. Les captures se relisent à l'œil (Tom) ; les ranger dans le dépôt : T10.
35. Non-régression : `git diff main -- crates Cargo.lock` est vide (sauf décision contraire de l'ADR, alors `cargo test -p sb_godot` et Clippy passent) ; `bash scripts/ci/godot-smoke.sh` passe sans modification ; `config/features` de `project.godot` reste `4.7`. Les sommes figées, `SIM_VERSION` et les replays de référence ne bougent pas. Les seuls changements de `project.godot` sont ceux nommés par l'ADR.
36. Mesure affichée, sans limite affirmée : temps entre le démarrage du processus et le premier focus de la racine, et nombre de lignes `ERROR` ou `WARNING` (zéro attendu). Chiffres notés dans la PR (GDD p. 1 : moins de 30 s entre le lancement et la première partie).

### Piste design : attend la validation de la spec et les réponses citées

Aucun de ces points n'est codé avant sa réponse. Chacun se branche sur la pile, le thème et le catalogue de la piste technique.

| # | Élément | Ce que le GDD fixe | Ce qui manque | Attend |
|---|---|---|---|---|
| 37 | Écran titre | Logo et « appuie sur une touche » (p. 3) | **Décidé (Hugo, 20/12, réponse 54)** : le logo, le stickman et « Appuie sur une touche » ; toute touche le passe sauf Échap ; SKILLSTICK provisoire (réponse 72) ; le stickman du I a les bras le long du corps | décidé |
| 38 | Menu principal | Les 5 entrées et le drapeau (p. 3) | **Décidé (Hugo, 20/12, réponses 53 et 70)** : maquettes 09 à 14 font foi ; « Jouer en ligne » ouvre un sous-écran party privée ou publique ; une entrée pas faite ouvre une page « À venir » | décidé |
| 39 | Langue | FR, EN, ES, drapeau en haut (p. 3) | **Décidé (Hugo, 20/12, réponses 60 et 66)** : drapeau seulement au menu principal, langue détectée via Steam ; Claude écrit et traduit, Hugo valide | T6 (catalogue : fait) |
| 40 | Options | Liste des rubriques (p. 4), réglages « config low » (p. 5), VSync et limiteur (p. 7) | **Décidé (Hugo, 20/12, réponses 67, 68, 69)** : contenu complet dans « Décisions de Hugo » ; remappage : ADR à part (tâche 14) | décidé |
| 41 | Lobby à code | Code de 6 lettres, invitation Steam, chat, couleurs, ping (p. 3, 4, 25) | Tout le réseau et Steam : spec à part. Contour « c'est toi » (Hugo, 20/12, réponse 61), **blanc (Hugo, 20/12, série 2, n° 17, choix B)** | T3 |
| 42 | Règles d'un jeu, classement provisoire, podium, récap | Écrans et maquettes 12 à 14 (p. 3, 4, 25 ; guide) | Dépendent du mode Soirée : points, enchaînement. Écran de règles à l'étape des menus (réponse 71) ; récap indispensable à cette étape (réponse 65) ; écran de résultat hors soirée : réponse 58 | spec Soirée |
| 43 | Solo | Records en 3 classements, entraînement (p. 4) | Dépend de la spec 007 et des bots. Ordre : après Options et Récap (réponse 65) ; en attendant, « À venir » (réponse 70) | spec 007 |
| 44 | Profil, pass, tuto | Existence (p. 3, 4) | Aucune règle de progression écrite. Ordre : Profil puis Pass, après Solo (réponse 65) ; « À venir » en attendant (réponse 70) ; tuto plus tard (réponse 71) | — |
| 45 | Sons, musique, transitions | « Musique partout, menus compris » (p. 4) | **Décidé (Hugo, 20/12, réponses 63 et 64 ; série 2, n° 41 et 42)** : sons tic / clac / tic grave / bzz ; glissement de 0,2 s (12 pas) entre menus, fondu au noir de 0,3 s (18 pas) pour entrer dans un jeu ; budget de 30 € au plus pour les sons et la musique, ressources gratuites pour l'instant ; musique : voir « Décisions de Hugo » | décidé |
| 46 | Menu de partie réel | Échap sans pause en ligne (p. 4) | **Décidé (Hugo, 20/12, réponse 57)** : critère 29 | décidé |

### Décisions de Hugo (20/12) par écran

Réponses 53 à 73 de `reponses-hugo-104.md`, reprises ici pour la piste design. Les durées sont aussi en pas (60 pas/s).

- **Liste des écrans (53).** Les maquettes 09 à 14 font foi pour la liste et la mise en page. « Jouer en ligne » ouvre un sous-écran : party privée ou party publique.
- **Écran titre (54).** Logo, stickman et « Appuie sur une touche ». Toute touche le passe, sauf Échap. SKILLSTICK reste provisoire (réponse 72). Le stickman du I a les bras le long du corps.
- **Retour, bords, curseur (55).** « Retour » sur le premier écran propose de quitter. Les listes bouclent. Le curseur revient sur le choix quitté.
- **Clavier et souris (56).** Flèches et ZQSD. Le survol de la souris sélectionne. Le curseur se cache dès qu'on utilise le clavier ou la manette.
- **Menu Échap (57).** Reprendre, Options, Quitter, et « Demander une pause » en party privée (vote à la majorité, 60 s au plus, 3 600 pas). Le stickman reste immobile pendant le menu. Hors ligne, Échap met en pause. (« Aucune commande » : en l'air ou en glissade, la gravité et l'élan continuent. Confirmé par Hugo, 20/12, série 2, n° 39 : la chute continue.)
- **Écran de résultat hors soirée (58).** Revanche (en duel, les deux joueurs doivent accepter), Changer de jeu, Retour au menu. **Après une partie à plusieurs hors soirée (série 2, n° 37) : la revanche est proposée et se fait si la majorité accepte ; ceux qui refusent retournent au menu.**
- **Quitter (59).** Départ immédiat : un bot reprend en groupe, forfait immédiat en duel. Une confirmation est demandée.
- **Textes (60, 73).** Claude écrit (tutoiement, court, un peu fun) et Hugo valide. Claude traduit en anglais et en espagnol, des potes relisent avant le Playtest. Les textes provisoires actuels sont gardés comme base. **La marque « PROVISOIRE » reste jusqu'à ce que Hugo valide le texte (série 2, n° 40, choix A).**
- **Apparence (61).** La même règle de sélection partout. Un contour dans le salon veut dire « c'est toi » : il est **blanc** (série 2, n° 17, choix B ; Hugo disait cyan à la réponse 61). Le fond des menus est une grille.
- **Icônes (62).** Pack gratuit de Kenney : Xbox, PlayStation, clavier-souris.
- **Sons et musique (63).** Tic (naviguer), clac (valider), tic grave (revenir), bzz (erreur). Claude propose 3 ou 4 musiques libres de droits, Hugo choisit. Hugo peut acheter des packs de sons si besoin : **budget de 30 € au plus pour les sons et la musique, mais pour l'instant on reste sur des ressources gratuites (Hugo, 20/12, série 2, n° 41)**.
- **Transitions (64).** Glissement de 0,2 s (12 pas) entre les menus, fondu au noir pour entrer dans un jeu, **de 0,3 s, soit 18 pas (série 2, n° 42)**.
- **Ordre des écrans (65).** Options, Récap, Solo, Profil, Pass. Indispensables à l'étape des menus : Options et Récap.
- **Langue (66).** Le drapeau n'apparaît que sur le menu principal. La langue est détectée via Steam. **Si Steam est dans une autre langue que FR, EN, ES, le jeu se met en anglais (série 2, n° 36, choix A).** Tant que le jeu utilise l'identifiant de test 480, cette langue n'est connue qu'après une ouverture de Steam par une partie en ligne, jamais au lancement : `steam_language()` rend "" tant que Steam n'a pas été ouvert pour une partie ; le menu choisit alors la langue (spec 008, tâche 17) (ADR 0012, complément du 25 décembre 2026).
- **Options (67).** Son : général, musique, effets, annonceur. Image : plein écran, résolution, synchronisation verticale, limite de FPS, affichage des FPS et du ping. Touches : tout remappable. Sensibilité : souris (Flick, OneTap, Arcane, avec un convertisseur CS/Valorant) et zone morte de la manette. Daltonisme : 3 modes. **Précisé dans la 2e série (20/12) : n° 33, la « config low » entre dans les options (dans Image, une partie « Lisibilité » avec l'épaisseur des traits et le fond clair ou sombre ; dans Son, des sons d'alerte renforcés) ; n° 34, les trois modes sont protanopie, deutéranopie et tritanopie, chacun change la palette des joueurs et la teinte du danger, les formes de tête restent en plus ; n° 35, Flick (stand de tir), OneTap (FPS à l'arme) et Arcane (FPS à la magie) sont les trois jeux où l'on vise à la souris, avec une seule sensibilité pour les trois et un convertisseur depuis la sensibilité CS ou Valorant.** Tout s'applique tout de suite. On peut choisir la teinte du danger, mais une seule à la fois (cela lève la contradiction avec « une seule teinte réservée »).
- **Touches (68, 69).** Recommencer et Pause sont remappables. Deux actions sur la même touche : leurs touches sont échangées automatiquement. Bouton « tout réinitialiser ». AZERTY et QWERTY sont gérés automatiquement, sans réglage visible.
- **Entrées pas faites (70).** Elles ouvrent une page « À venir ».
- **Règles et tuto (71).** L'écran de règles arrive à l'étape des menus, le tuto plus tard.
- **Nom (72).** SKILLSTICK reste provisoire. Vérifier les marques (EUIPO, INPI, USPTO) avant la page Steam.

## Cas limites

| Cas | Comportement attendu |
|---|---|
| Entrée du menu principal sans contenu (Solo, Profil, Pass…) | Ouvre une page « À venir » (Hugo, 20/12, réponse 70) |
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
| Partie en ligne coupée après la fin du match | Écran de résultat : « … est parti », puis écran en ligne (critère 31 bis), pas l'invite de fin de partie |
| Partie en ligne en état final avant la fin du match | HUD existant conservé, invite de retour ajoutée (critère 31) ; la partie ne se relance pas toute seule |
| Panique de la simulation | Écran d'erreur actuel ; pas de nouvelle partie dans le processus (critère 32) |
| Refus du pont (liste d'identifiants absente, identifiant faux, port pris, relecture en cours) | Message du pont affiché tel quel sur l'écran de lancement ; rien de lancé |
| Build sans la feature `steam` | Entrées Steam présentes, message du pont (« compilez avec la feature `steam` ») ; aucun appel Steam |
| `--duel=udp` | Reste par argument seulement : outil de test, hors de l'écran (T7) |
| `--duel` ou `--room` sans valeur, ou avec une valeur inconnue | Refus d'une partie en ligne : pas d'arène, le message reste (spec 003, critère 59) ; l'écran de lancement ne s'ouvre pas |
| Autre argument inconnu | Comme aujourd'hui, jeu local ; l'écran de lancement ne s'ouvre pas |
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

Les réponses de Hugo du 20/12 lèvent les dépendances H1 à H19 du tableau ci-dessous (sauf les trous de la section « Questions pour Hugo »). Elles ne dispensent pas de découper : aucune tâche n'est taillée sur un écran dont le contenu n'est pas décrit. La partie locale de l'écran de résultat hors soirée est faite (tâche 21) ; sa partie en ligne (accord des joueurs) reste à découper. Reste à découper : la pause par vote, la partie en ligne de l'écran de résultat hors soirée, l'écran de règles (étape des menus) ; Options et Récap sont les deux indispensables. Le remappage (tâche 14) a désormais son contenu : échange automatique, « tout réinitialiser », Recommencer et Pause remappables, AZERTY et QWERTY automatiques.

| # | Tâche | Agent | Dépend de | Taille (≤ 1/2 journée) | Vérification |
|---|---|---|---|---|---|
| 13 | Spec ou ADR « lobbies à code » (réseau, Steam, hôte qui part, jamais en cours de soirée) | `architecte` | T3, H1 | 1/2 j | relue par Tom et Hugo |
| 14 | ADR « réglages et remappage des touches » : stockage, lecture par le pont, conflits de touches. **Écrit le 21/12 : ADR 0020, statut « Accepté » pour les touches (points 1 à 7 et zone morte), points 9 et 10 en attente** ; suite découpée dans « Suite des options » | `architecte` | H15, H16, H17 | 1/2 j | relu par Tom et Hugo |
| 15 | Écran titre | `godot-dev` | 2 à 4, H1, H2, nom et logo | 1/2 j | critère 37 ; captures relues par Hugo |
| 16 | Menu principal | `godot-dev` | 2 à 4, H1, H18 | 1/2 j | critère 38 ; captures |
| 17 | Langue et drapeau | `godot-dev` | 4, H8, T6 | 1/2 j | critère 39. **Fait le 25/12 (PR 156 et `feat/008-langue-detectee`)** : trois catalogues, drapeau sélectionnable au menu principal, changement tout de suite, choix enregistré. Textes anglais et espagnols PROVISOIRES (Hugo valide, relecture humaine avant le Playtest). La langue au premier lancement est codée aussi (`6cd8340`) |
| 18 | Options, première tranche (son, image, VSync, limiteur) | `godot-dev` | 14, H15 | 1/2 j | critère 40 ; à découper ensuite. **Première tranche faite le 21/12 (Son et Image, sans ADR 14 : réglages en `ConfigFile`, voir `docs/decisions-jour.md`)** ; reste touches, sensibilité, zone morte, daltonisme, lisibilité, sons d'alerte |
| 19 | Menu de partie réel | `godot-dev` | 8, H5, H7 | 1/2 j | critère 46. **Fait le 21/12, sauf « Demander une pause »** : le vote en party privée dépend des lobbies (tâche 13), à faire avec eux ; règle du pont, 60 s au plus (3 600 pas). Le forfait immédiat et le bot au départ volontaire (réponse 59) sont côté réseau et ne sont pas faits : aujourd'hui les autres voient une déconnexion |
| 20 | Sons, musique, transitions. **Transitions : tâche 38.** Sons de menu et musique : codés le 21/12 (spec 012) ; ce qui reste est suivi dans la spec 012 | `godot-dev` | H11, H12 | à découper | critère 45 |
| 21 | Écrans après un jeu, Solo, profil, pass, tuto | `godot-dev` | spec Soirée, spec 007, H6, H18, H19 | à découper | critères 42 à 44. **Fait le 25/12, seulement le résultat d'un Sabre ou d'un Last Stand local (critère 31, seconde moitié)** : Revanche, Changer de jeu, Retour au menu, 2 s après la fin du match (textes PROVISOIRES). **Fait le 26/12 (critère 43, sans les trois tableaux de records ; textes et mise en page PROVISOIRES)** : « SOLO » ouvre un écran avec FLOW, la ligne PARCOURS, ENTRAÎNEMENT SABRE, ENTRAÎNEMENT LAST STAND et RETOUR ; les deux entraînements ne sont plus sous JOUER EN LIGNE ; « Changer de jeu » revient à l'écran d'où la partie a été lancée (SOLO sans écran). **Revanche en ligne (critère 31 bis) : tâche ajoutée le 25/12**, `sb_godot` et `godot/` seulement, rien dans `sb_net` ni `sb_sim`. Restent : le récap, les tableaux de Solo, Profil, Pass, tuto |

### Suite des options (ADR 0020, découpée le 21/12)

Rien ne part avant que Tom ait validé l'ADR 0020 et que `feat/008-options-son-image` soit fusionnée. Chaque tâche est aussi relue par le `reviewer`. « Smoke » : `bash scripts/ci/godot-smoke.sh`, où chaque nouveau test est ajouté.

**Touches et manette**

| # | Tâche | Agent | Fichiers | Dépend de | Taille | Vérification |
|---|---|---|---|---|---|---|
| 22 | Liaisons et zone morte réglables dans le pont : `set_bindings`, `set_dead_zone`, `release_all` à chaque changement, stick ou croix pour se déplacer | `godot-dev` | `crates/sb_godot/src/input.rs`, `input_reader.rs`, `godot/tests/input_reader_test.gd` | ADR 0020 | 1/2 j | tests existants verts **sans modification** ; table invalide refusée et l'ancienne gardée ; touche tenue pendant un changement : relâchée ; mêmes gestes avec d'autres touches : mêmes `StepInput` ; `cargo test -p sb_godot`, clippy |
| 23 | Règles des touches, en fonctions pures : actions, défauts, touches réservées, échange, réparation | `godot-dev` | `godot/touches.gd`, `godot/tests/touches_test.gd` (nouveaux), smoke | ADR 0020 | 1/2 j | chaque échange laisse une touche par action ; exception Pause ; liaison absente, réservée ou en double réparée sans perdre les autres ; les défauts donnent les mêmes `StepInput` que le lecteur sans table (contrôle à finir en 26) |
| 24 | Enregistrement des touches, de la zone morte et de la version ; ligne illisible ignorée seule | `godot-dev` | `godot/reglages.gd`, `godot/tests/menu_options_test.gd` | 23 | 1/2 j | fichier d'avant sans version : son et image gardés ; une ligne abîmée ne fait perdre qu'elle ; contenu binaire : défauts, sans plantage ; RÉINITIALISER de la liste ne touche pas aux touches |
| 25 | Nom d'une liaison : lettre du clavier, clics, boutons Xbox ou PlayStation | `godot-dev` | `godot/nom_touche.gd`, `godot/tests/nom_touche_test.gd` (nouveaux), catalogues `.po`, smoke | ADR 0020 | 1/2 j | dire d'abord ce que rend `keyboard_get_label_from_physical` en `--headless` ; aucun nom vide ; les 3 langues ; essai à la main en AZERTY et en QWERTY |
| 26 | Branchement : `main.gd` pousse la table et la zone morte ; Pause lue par `MenuRoot`, Échap et Start toujours actifs | `godot-dev` | `godot/main.gd`, `godot/menus/menu_root.gd`, `godot/tests/menu_input_test.gd` | 22, 24 | 1/2 j | remapper le saut change le `StepInput` lu ; Pause déplacée : la nouvelle touche et Échap ouvrent le menu, une seule fois par appui ; gâchette comprise |
| 27 | Capture d'une touche | `godot-dev` | `godot/menus/key_capture.gd`, `godot/tests/key_capture_test.gd` (nouveaux), catalogues `.po`, smoke | 23, 25 | 1/2 j | une vérification par ligne du tableau du point 6 de l'ADR ; le clic droit capturé ne ferme pas la page ; F11 ne change pas l'affichage pendant la capture |
| 28 | Page TOUCHES : lignes du dernier périphérique, message d'échange, TOUT RÉINITIALISER | `godot-dev` | `godot/menus/screens/controls_screen.*` (nouveaux), `options_screen.gd`, `menu_screens.gd`, `menu_option_row.gd`, catalogues `.po` | 24, 25, 27 | 1/2 j | parcours automatique (critère 2) au clavier, à la souris et à la manette ; changer de périphérique change toute la page ; aucune ligne Recommencer ni sensibilité ; captures relues par Tom |
| 29 | Zone morte et choix stick ou croix sur la page, à la manette seulement | `godot-dev` | `controls_screen.*`, `reglages.gd`, catalogues `.po` | 26, 28 | 1/4 j | 10 à 60 % par 5 ; effet immédiat en jeu, aucun dans les menus |
| 30 | Passage complet des touches | `test-runner` | aucun | 26, 28, 29 | 1/2 j | tests, clippy, garde-fous, smoke ; sommes figées et replay de référence inchangés ; à la main : tout remapper, relancer le jeu, jouer un Sabre |

**État des touches au 21/12** (tâches 23, 24, 27 à 29 et 26 codées ; tâche 25 complétée le 25/12 : noms des touches en anglais et en espagnol, PR 156 ; à la main, AZERTY et QWERTY restent à essayer).

- **Tâche 30, fait** : tests, et en vraie fenêtre avec un dossier de données à part, événements simulés : tout remapper au clavier depuis la page, quitter, relancer (tout est gardé), réinitialiser, relancer (défauts).
- **Tâche 30, reste** : jouer un Sabre et un Last Stand local avec les nouvelles touches ; à la main au vrai clavier, AZERTY et QWERTY ; avec une vraie manette Xbox et PlayStation (boutons, gâchettes, zone morte, stick ou croix, débranchement, noms affichés).
- **Gâchette tenue à la fermeture du menu** : elle comptait comme un nouvel appui (défaut déjà présent sur `main`), corrigé. Reste le même cas au retour du focus de la fenêtre.

**Couleurs, lisibilité et sons**

| # | Tâche | Agent | Fichiers | Dépend de | Taille | Vérification |
|---|---|---|---|---|---|---|
| 31 | Une couleur par rôle, **sans rien changer à l'écran** | `godot-dev` | `crates/sb_godot/src/palette.rs`, `godot/apparence.gd` (nouveaux), `skeleton.rs`, `display.rs`, `main.gd`, `sabre_hud.gd`, `online_hud.gd`, `stickman_draw.gd`, `menus/menu_player.gd` | ADR 0020 | 1/2 j | captures avant et après identiques ; `skeleton_test`, `sabre_local_test`, `menu_theme_test` verts ; aucune couleur en dur dans les scripts de dessin du jeu |
| 32 | Simulation des trois daltonismes, test « une couleur = un sens », planches de propositions (joueurs et danger) | `godot-dev` | `palette.rs`, `godot/tools/capture_palettes.gd` (nouveau) | 31 | 1/2 j | formule et source de la simulation citées ; le test échoue sur une teinte de danger confondue avec un joueur ; planches montrées à Hugo (H4 de l'ADR) |
| 33 | Mode daltonien : réglage, page et application immédiate | `godot-dev` | `reglages.gd`, `apparence.gd`, `palette.rs`, page IMAGE, catalogues `.po`, `godot/tests/menu_options_test.gd` | 32, **couleurs validées par Hugo** | 1/2 j | sans mode : palette exacte de l'ADR 0005 ; le changement se voit sans relancer ; ADR 0005 complété par l'`architecte` |
| 34 | Formes de tête (rond, carré, triangle, losange) selon le tableau de l'ADR 0005, en mode daltonien seulement (guide de style) | `godot-dev` | `stickman_draw.gd`, `apparence.gd`, `godot/tests/skeleton_test.gd` | 33 | 1/2 j | sans mode : toutes les têtes rondes ; chaque forme tient dans la boîte ; la forme suit la couleur, pas le numéro du joueur ; captures des 8 couleurs dans les trois modes |
| 35 | Épaisseur des traits | `godot-dev` | `apparence.gd`, `stickman_draw.gd`, `reglages.gd`, page IMAGE, catalogues `.po` | 31, T2 et H5 de l'ADR | 1/4 j | plafond de 5,7 px de simulation ; poses et boîte inchangées ; captures des poses de garde |
| 36 | Fond clair | `godot-dev` | `apparence.gd`, `palette.rs`, `main.gd`, HUD, `reglages.gd`, page IMAGE | 32, H6 de l'ADR | 1/2 j | sols noirs ; lame, flash et textes lisibles ; le test « une couleur = un sens » passe aussi sur fond clair |

**Avec leur premier jeu, pas avant**

| Réglage | Attend |
|---|---|
| Ligne Recommencer | le Parkour jouable (spec 007) |
| Teinte du danger au choix | le premier danger dessiné, et la tâche 32 |
| Sons d'alerte renforcés : bus `Alertes` | le premier son qui annonce un danger |
| Sensibilité et convertisseur | Flick, après un ADR sur la visée dans les entrées |

**En parallèle** (deux agents à la fois au plus)

1. **22 et 23** : aucun fichier commun, sauf la liste du smoke.
2. **24 et 25**, puis **26 et 27** : même chose. 25 peut aussi partir dès le début.
3. **28, 29, 30** : l'une après l'autre.
4. **31** peut partir dès le début, mais **jamais en même temps que 26** : les deux modifient `main.gd`. **32** suit 31 et peut se faire à côté de n'importe quelle tâche de touches, 22 comprise.
5. **33, 34, 35, 36** : l'une après l'autre (`apparence.gd`, `reglages.gd`). 33, 35 et 36 ne se font pas non plus en même temps que 24 et 29 (`reglages.gd`).

Les catalogues `.po` sont modifiés par plusieurs tâches : chacune ajoute ses clés en un seul bloc, pour des fusions simples.

### Navigation à finir et transitions (découpée le 25/12)

Aucune règle nouvelle : ce sont des restes des critères 6, 9 et 45. Les numéros 37 et 38 sont ici des tâches, pas les critères 37 et 38. Chaque tâche est relue par le `reviewer`.

| # | Tâche | Agent | Fichiers | Dépend de | Taille | Vérification |
|---|---|---|---|---|---|---|
| 37 | Navigation à finir (critère 6, réponses 55 et 56). « Retour » (Échap ou B) sur l'écran titre propose de **quitter le jeu**, avec confirmation ; aujourd'hui il ne fait rien, et `quit_confirm` sert à quitter la **partie** : suivre son modèle (focus sur rester (choix technique)) sans changer ce qu'il fait. ZQSD, par position physique, en plus des flèches. Curseur caché dès qu'on utilise le clavier ou la manette, montré quand la souris bouge (choix technique) (`input_source.gd` ne distingue pas aujourd'hui le clavier de la souris). ZQSD ne gêne ni la saisie dans un champ ni la capture d'une touche (`menu_dev_screen.gd` quitte un champ sur `ui_up` et `ui_down`) | `godot-dev` | `godot/menus/screens/title_screen.gd`, confirmation (écran inscrit dans `menu_screens.gd`), `input_source.gd`, `menu_dev_screen.gd`, `text/menu_fr.po`, tests | rien | 1/2 j | `menu_title_test`, `menu_navigation_test`, `menu_traversal_test`, `menu_input_test.gd`, `menu_sounds_test.gd`, `menu_return_test.gd` sans affichage (les attentes « retour ne fait rien sur le titre » changent), et `menu_screens_test` (liste d'exceptions à compléter pour le nouvel écran) : le jeu ne se ferme pas tant que la confirmation n'est pas validée ; taper z, q, s, d dans un champ écrit la lettre et garde le focus ; une capture de la confirmation ; curseur essayé à la main |
| 38 | Transitions : partie « transitions » de la tâche 20 (critère 45, réponse 64 et série 2, n° 42). Glissement de 0,2 s (12 pas) entre les menus, fondu au noir de 0,3 s (18 pas) pour entrer dans un jeu, sans bloquer ni doubler un appui. Ni flou ni particules. Le son de glissement existe déjà (`menu_transition`) : pas de second son. L'ADR 0018 laisse le mécanisme à choisir au codage ; les critères 1, 4 et 8 restent vrais | `godot-dev` | `godot/menus/menu_stack.gd`, `menu_root.gd`, `godot/tests/menu_transitions_test.gd` (nouveau), `scripts/ci/godot-smoke.sh` | 37 (l'une après l'autre : la 38 change la pile d'écrans que les tests de la 37 parcourent) | 1/2 j | test sans affichage et sans horloge réelle : durées, focus, un appui = une action pendant le glissement ; les tests de menus existants verts ; puis une courte suite d'images notée par le `juge` |

Points à poser à Hugo (aucune réponse prise à sa place) :

1. Tâche 38 : les 18 pas du fondu sont-ils le total (noircir puis découvrir le jeu), ou seulement le passage au noir ?
2. Tâche 38 : dans quel sens glissent les écrans, à l'ouverture et au retour ? Le menu Échap, ouvert sur une partie, glisse-t-il aussi ?
3. Tâche 38 : au retour d'un jeu vers le menu, fondu ou coupure ? La réponse 64 ne parle que de l'entrée dans un jeu.
4. Tâche 37 : si le joueur remappe ses touches de déplacement, les menus suivent-ils, ou restent-ils sur ZQSD (réponse 56) ? La tâche garde ZQSD par position physique.
5. Tâche 37 : le curseur doit-il aussi se cacher pendant une partie ? La réponse 56 ne le dit pas. La tâche ne touche que les menus.

### Jeux en ligne nommés et identifiants Steam retenus (25/12)

Source : Tom, retour de jeu du 25/12 (`docs/playtests/2026-12-25-duel-steam-avec-un-ami.md`, retour 3).

| # | Tâche | Agent | Fichiers | Dépend de | Taille | Vérification |
|---|---|---|---|---|---|---|
| 39 | Nommer les jeux sur « Jouer en ligne » et sur les deux écrans Steam, retirer les outils de développement du jeu exporté ; retenir le dernier identifiant Steam accepté (duel) et la dernière liste acceptée (groupe), préremplir et donner le focus au lancement (critère 47) | `godot-dev` | `godot/reglages.gd`, `godot/menus/menu_steam_screen.gd`, les écrans Steam et de lancement, catalogues `.po`, tests | 7 | 1/4 j | les trois scripts du critère 47 sans affichage ; à la main : relancer un duel Steam à deux PC |
| 40 | Couper F1 à F4 et F6 à F8 dans le jeu exporté, sauf avec `--dev-keys` (F5 reste) ; une seule source pour « jeu exporté » (critère 48) | `godot-dev` | `godot/build.gd` (nouveau), `main.gd`, `launch_screen.gd`, tests, smoke | 39, 21 | 1/4 j | `dev_keys_test.gd` sans affichage ; à la main : F1 à F8 sur le `.exe`, et F5 en partie en ligne |

## Questions pour Hugo

Hugo a répondu le 20/12 (réponses 53 à 73 de `reponses-hugo-104.md`) ; chaque réponse est sous sa question et reportée dans les critères et dans « Décisions de Hugo ».

1. **Liste et parcours des écrans.** Les maquettes 09 à 14 (validées le 17 décembre, `docs/guide-de-style.md`) font-elles foi pour la liste et la mise en page des écrans du jalon 6, ou attend-on la « carte des écrans et maquettes papier » de l'étape 5 de la roadmap (p. 2), qui n'est pas dans le dépôt ? « Jouer en ligne (party privée ou party publique) » (GDD p. 3) : un sous-écran, ou deux entrées du menu ?
   **Réponse de Hugo (20/12)** : Les maquettes 09 à 14 font foi. « Jouer en ligne » ouvre un sous-écran : party privée ou party publique. (Réponse 53)
2. **Écran titre.** En plus du logo et de « appuie sur une touche » (GDD p. 3), que montre-t-il ? Quelles touches le passent (toute touche, la souris, la manette) ? Le logo attend le nom final (SkillStick à vérifier) : quel texte met-on en attendant ?
   **Réponse de Hugo (20/12)** : Écran titre : le logo, le stickman et « Appuie sur une touche ». Toute touche le passe sauf Échap. SKILLSTICK reste provisoire. Le stickman du I a les bras le long du corps. (Réponse 54.) Nom du jeu : SKILLSTICK reste provisoire ; vérifier les marques (EUIPO, INPI, USPTO) avant la page Steam. (Réponse 72)
3. **Retour et bords.** Sur le premier écran, « retour » ne fait rien, ou propose de quitter le jeu ? Au bout d'une liste, le focus boucle-t-il ou s'arrête-t-il ? Sur quel contrôle retombe-t-on en revenant à un écran ?
   **Réponse de Hugo (20/12)** : « Retour » sur le premier écran propose de quitter. Les listes bouclent. Le curseur revient sur le choix qu'on avait quitté. (Réponse 55)
4. **Clavier et souris.** La navigation au clavier se fait-elle aux flèches seulement, ou aussi à ZQSD (position physique) ? Le survol de la souris donne-t-il le focus, ou seul le clic compte ? Le curseur est-il visible dans les menus et caché en partie ?
   **Réponse de Hugo (20/12)** : On navigue avec les flèches et ZQSD. Le survol de la souris sélectionne. Le curseur se cache dès qu'on utilise le clavier ou la manette. (Réponse 56)
5. **Menu de partie (Échap).** Quelles entrées (le GDD, p. 4, ne le dit pas) ? Le stickman reste-t-il immobile pendant que le menu est ouvert, ou garde-t-on les touches du jeu ? En local (hors ligne), Échap met-il en pause ? L'option de pause « si un joueur a un souci » en party privée : qui la déclenche et comment ?
   **Réponse de Hugo (20/12)** : Le menu Échap contient Reprendre, Options et Quitter, plus « Demander une pause » en party privée (vote à la majorité, 60 s au plus). Le stickman reste immobile pendant le menu. Hors ligne, Échap met en pause. (Réponse 57)
   **2e série (20/12, n° 39, A)** : en ligne, le stickman ne reçoit plus de commandes, mais sa chute continue. **N° 38 (A)** : « Quitter » veut dire quitter la partie.
6. **Fin d'une partie hors soirée.** Après un duel au sabre, une manche de Roi ou un essai (Versus libre, Record solo), quel écran voit-on, et que propose-t-il (rejouer, retour) ? Le GDD décrit seulement la suite d'une Soirée (classement provisoire, podium, récap, lobby).
   **Réponse de Hugo (20/12)** : Écran de résultat hors soirée : Revanche (en duel, les deux doivent accepter), Changer de jeu, Retour au menu. (Réponse 58)
   **2e série (20/12, n° 37)** : après une partie à plusieurs hors soirée, la revanche est proposée et se fait si la majorité accepte ; ceux qui refusent retournent au menu.
7. **Quitter en plein jeu.** Quitter volontairement une partie en ligne vaut-il une déconnexion comme fermer la fenêtre (duel : pause de 60 s puis forfait, fiches p. 6 ; groupe : un bot, GDD p. 3), ou un départ immédiat avec un autre effet ? Faut-il demander confirmation ?
   **Réponse de Hugo (20/12)** : Quitter est un départ immédiat : le bot reprend en groupe, et c'est un forfait immédiat en duel. On demande une confirmation. (Réponse 59)
8. **Textes et langues.** Qui écrit les libellés définitifs, avec quel ton (le GDD tutoie : « appuie sur une touche ») ? Qui traduit en anglais et en espagnol, et quand ? Les textes provisoires de cette spec en français, listés par un test, te conviennent-ils comme base ?
   **Réponse de Hugo (20/12)** : Claude écrit les textes (tutoiement, court, un peu fun) et Hugo valide. Claude traduit en anglais et en espagnol, des potes relisent, avant le Playtest. (Réponse 60.) Les textes provisoires sont gardés. (Réponse 73)
9. **Apparence de la sélection.** Les règles du guide (plus grande, blanc pur, barre épaisse à gauche) valent-elles pour tous les contrôles (cases, sélecteurs, champs, listes, lignes de joueurs) ? Dans la maquette du lobby, le contour cyan de la première ligne est-il la sélection ou « c'est toi » ? Fond des menus : « grille ou points » (guide), lequel ?
   **Réponse de Hugo (20/12)** : La même règle de sélection vaut partout. Le contour cyan dans le salon veut dire « c'est toi ». Le fond des menus est une grille. (Réponse 61)
   **2e série (20/12, n° 17, B)** : le contour « c'est toi » est blanc, pas cyan.
10. **Icônes de touches.** Dessinées par toi ou textes en lettres (« ENTRÉE », « A ») ? Un jeu d'icônes par famille de manette (A et B pour Xbox, croix et rond pour PlayStation : GDD p. 5), et lesquels ? En attendant, la barre d'aide est du texte.
   **Réponse de Hugo (20/12)** : On prend un pack d'icônes gratuit (Kenney) : Xbox, PlayStation et clavier-souris. (Réponse 62)
11. **Sons de menu et musique.** Quels sons (navigation, validation, retour, erreur) ? La musique des menus (GDD p. 4 : « partout, menus compris »), qui la choisit et avec quel budget (30 € par mois, `Equipe et outils`, p. 1) ?
   **Réponse de Hugo (20/12)** : Sons : tic (naviguer), clac (valider), tic grave (revenir), bzz (erreur). Claude propose 3 ou 4 musiques libres de droits et Hugo choisit. **Hugo peut acheter des packs de sons si besoin.** (Réponse 63)
   **2e série (20/12, n° 41)** : 30 € au plus pour les sons et la musique, mais pour l'instant on reste sur des ressources gratuites.
12. **Transitions.** Aucune, ou lesquelles ? Le GDD veut des « animations fluides » (p. 2) mais interdit flou et particules.
   **Réponse de Hugo (20/12)** : Glissement de 0,2 s entre les menus, fondu au noir pour entrer dans un jeu. (Réponse 64)
   **2e série (20/12, n° 42)** : le fondu au noir dure 0,3 s.
13. **Écrans sans maquette.** Solo, profil, pass, options et récap n'ont pas de maquette (guide). Dans quel ordre les veux-tu, et lesquels sont indispensables au jalon 6 ?
   **Réponse de Hugo (20/12)** : Ordre : Options, Récap, Solo, Profil, Pass. Indispensables pour l'étape des menus : Options et Récap. (Réponse 65)
14. **Langue.** Le drapeau en haut (GDD p. 3) : même place sur tous les écrans, ou seulement au menu principal ? Langue choisie au premier lancement ou détectée ?
   **Réponse de Hugo (20/12)** : Le drapeau n'apparaît que sur le menu principal. La langue est détectée via Steam. (Réponse 66)
   **2e série (20/12, n° 36, A)** : si Steam est dans une autre langue, le jeu se met en anglais.
15. **Options : contenu.** Pour chaque rubrique (son, image, touches, sensibilité, daltonien, p. 4) : quels réglages précis (volumes séparés ? plein écran, VSync, limiteur d'images ? sensibilité de quoi ?), lesquels s'appliquent tout de suite, lesquels à la prochaine partie ? Le « choix de la teinte danger » (GDD p. 5) contredit-il « une seule teinte réservée » (p. 2) ?
   **Réponse de Hugo (20/12)** : Son : général, musique, effets, annonceur. Image : plein écran, résolution, synchronisation verticale, limite de FPS, affichage des FPS et du ping. Touches : tout remappable. Sensibilité : souris (Flick, OneTap, Arcane, avec un convertisseur CS/Valorant) et zone morte de la manette. Daltonisme : 3 modes. Tout s'applique tout de suite. On peut choisir la teinte du danger, mais une seule à la fois. (Réponse 67)
   **2e série (20/12, n° 33 à 35)** : « config low » dans les options (Lisibilité dans Image, sons d'alerte renforcés dans Son) ; modes protanopie, deutéranopie, tritanopie ; sensibilité unique pour Flick, OneTap et Arcane, avec convertisseur CS ou Valorant.
16. **Touches remappables.** Recommencer et Pause sont des touches de menu à part (fiches p. 1) : sont-elles remappables comme les autres ? Que fait-on quand deux actions prennent la même touche ? Un bouton « tout réinitialiser » ?
   **Réponse de Hugo (20/12)** : Recommencer et Pause sont remappables. Deux actions sur la même touche : leurs touches sont échangées automatiquement. Il y a un bouton « tout réinitialiser ». (Réponse 68)
17. **Détection du QWERTY.** Le jeu lit les touches par position physique (ZQSD sur un clavier AZERTY, WASD sur un QWERTY). Est-ce ce que « détection automatique du QWERTY » (GDD p. 5) veut dire, ou attends-tu un réglage visible ?
   **Réponse de Hugo (20/12)** : AZERTY et QWERTY sont gérés automatiquement, sans réglage visible. (Réponse 69)
18. **Entrées sans contenu.** Au jalon 6, que fait le menu principal des entrées qui n'existent pas encore (Profil, Pass, Solo) : cachées, grisées, avec un texte « bientôt » ?
   **Réponse de Hugo (20/12)** : Les entrées pas encore faites ouvrent une page « À venir ». (Réponse 70)
19. **Tuto et règles.** Le tuto facultatif du premier lancement et l'écran de règles de 10 s sont-ils au jalon 6 ou après ?
   **Réponse de Hugo (20/12)** : L'écran de règles arrive à l'étape des menus, et le tuto plus tard. (Réponse 71)

### Trous après les réponses de Hugo (questions ouvertes)

Rien n'est inventé : ces points ne sont pas dans les réponses. Les dix trous de la première série ont reçu leur réponse le 20/12 (2e série, `docs/questions/2026-12-20-reponses-hugo-serie2.md`) :

1. **« Config low » du GDD.** **Réponse de Hugo (n° 33)** : elle entre dans les options. Dans Image, une partie « Lisibilité » (épaisseur des traits, fond clair ou sombre) ; dans Son, des sons d'alerte renforcés.
2. **Daltonisme.** **Réponse de Hugo (n° 34)** : protanopie, deutéranopie et tritanopie. Chaque mode change la palette des joueurs et la teinte du danger ; les formes de tête restent en plus.
3. **Sensibilité.** **Réponse de Hugo (n° 35)** : Flick (stand de tir), OneTap (FPS à l'arme) et Arcane (FPS à la magie) sont les trois jeux où l'on vise à la souris. Une seule sensibilité pour les trois, avec un convertisseur depuis la sensibilité CS ou Valorant.
4. **Langue sans Steam.** **Réponse de Hugo (n° 36, A)** : si Steam est dans une autre langue, le jeu se met en anglais.
5. **Revanche hors duel.** **Réponse de Hugo (n° 37)** : après une partie à plusieurs hors soirée, la revanche est proposée et se fait si la majorité accepte ; ceux qui refusent retournent au menu.
6. **Quitter.** **Réponse de Hugo (n° 38, A)** : « Quitter » dans le menu Échap veut dire quitter la partie.
7. **Contour « c'est toi » et thème.** **Réponse de Hugo (n° 17, B)** : le contour est blanc. Le blanc pur est déjà dans la palette du thème (critères 15 et 16) : le trou disparaît.
8. **Marque « PROVISOIRE ».** **Réponse de Hugo (n° 40, A)** : elle reste jusqu'à ce que Hugo valide le texte.
9. **Sons et musique.** **Réponse de Hugo (n° 41)** : 30 € au plus pour les sons et la musique, mais pour l'instant on reste sur des ressources gratuites.
10. **Fondu au noir.** **Réponse de Hugo (n° 42)** : 0,3 s (18 pas).

Question 5 de la spec (stickman immobile pendant le menu Échap) : **réponse de Hugo (n° 39, A)** : en ligne, il ne reçoit plus de commandes, mais sa chute continue.

Restent ouverts après la 2e série (aucun ne bloque la piste technique) :

- **Daltonisme** : les couleurs exactes de la palette des joueurs et de la teinte du danger dans chacun des trois modes ne sont pas fixées (le guide donne les formes de tête, pas les couleurs de remplacement). À proposer avec des captures simulées.
- **Lisibilité** : valeurs de l'épaisseur des traits (au-delà de 6 px) et de la teinte du fond clair ; le fond clair doit rester compatible avec « sol blanc cassé » du guide (une couleur = un sens).
- **Sensibilité** : le détail du convertisseur (le jeu de départ, CS ou Valorant, est choisi par le joueur ? facteur exact) ; le GDD ne donne pas de plage.
- **Revanche à plusieurs** : « majorité » = plus de la moitié des joueurs présents ? Que devient la revanche si un joueur est déjà parti ? Combien de temps pour répondre ? **En attendant (P, 25/12, critère 31 bis)**, chaque choix avec son autre option :
  - accord de **tous** les joueurs, pas de la majorité (n° 37) : la majorité demande de repartir avec moins de joueurs, donc d'autres places ;
  - aucun temps limite pour répondre ; autre option : un compte à rebours ;
  - un joueur muet 5 s après la fin est tenu pour parti ; autre option : les 60 s de la partie en cours ;
  - pour se retrouver au match suivant, 10 s de poignée de main par machine, puis 5 s de silence : environ 15 s en tout à 3 joueurs ou plus, quand l'un renonce après l'autre ; autre option : 30 s, comme au premier lancement d'un groupe ;
  - « … est parti » reste 3 s, ou jusqu'à une validation, avant l'écran en ligne ; autre option : attendre la validation.
- **Langue au premier lancement** : (P, tranché par le producteur le 25/12) choix du joueur, puis langue de Steam si elle est connue, puis langue du système, l'anglais si elle n'est ni fr, ni en, ni es. Le jeu n'ouvre jamais Steam pour la lire. Alternative : français au premier lancement. **Codé le 25/12** (`feat/008-langue-detectee`, `6cd8340`, dans la branche du jour) : la langue de Steam est notée au retour d'une partie et sert au lancement suivant ; pas essayé avec une vraie partie Steam

## Questions pour Tom

1. **Validation.** Valides-tu cette spec, y compris l'exception du 19 décembre (menus préparés avant la fin des jalons 4 et 5) ? Que faut-il corriger avant de lancer la piste technique ?
2. **CI et scène principale.** Les tests de menus entrent-ils dans `scripts/ci/godot-smoke.sh` (une ligne `run` par script, quelques secondes chacun, `menu_return_test` joue l'UDP et prend un `timeout` comme `duel_udp_test.gd`), dans un script à part, ou restent-ils à la main ? La scène principale du projet devient-elle l'écran de lancement (alors `run --quit-after 10` du script teste le menu et non plus la partie : il faudrait passer `res://main.tscn` à la main), ou garde-t-on `main.tscn` et ajoute-t-on un argument qui ouvre le menu ? Sans argument, le jeu s'ouvre-t-il sur le menu, et un argument (par exemple `--no-menu`, nom indicatif) garde-t-il le bac à sable direct pour toi ? Rien dans la CI ne change avant ta réponse.
3. **Lobbies à code.** Dans cette spec ou une autre ? Ma recommandation : une spec à part (010, le numéro 009 étant pris par les réponses de Hugo à coder) : elle touche `sb_net` et les lobbies Steam de l'app 480 (partagés avec tous les testeurs), le passage d'un code à un lobby, l'hôte qui part, et elle demande la relecture réseau. Cette spec-ci s'arrête avant.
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
- **3** : les lobbies à code feront l'objet d'une spec à part (010, le numéro 009 étant pris par les réponses de Hugo à coder), relue comme une PR réseau.
- **4** : police de repli de Godot jusqu'à la réponse de Hugo ; aucun fichier de police ajouté. Les pastilles de manette sont dessinées par le code (le glyphe Ⓐ manque à la police de repli, constaté).
- **5** : l'interface reste dans la zone 16:9 ; elle est aussi vérifiée en 1280 × 800 (Steam Deck). Pour le développement, le jeu se lance en fenêtre avec l'option `--windowed` de Godot ; `project.godot` n'est pas changé.
- **6** : catalogue de textes, français seul (déjà en place).
- **7** : F4 à F7 restent des touches de développement ; le duel UDP reste par argument seulement.
- **8** : à la manette, coller le presse-papiers par A suffit pour ces écrans de développement ; pas de clavier d'écran.
- **10** : captures rangées dans `docs/menus/` (déjà en place).

# Duel au sabre entre deux PC par Steam — marche à suivre

> **À lire d'abord.** Le duel entre deux PC par Steam a été joué **une fois**, le 18 décembre 2026,
> à 2 PC (`docs/playtests/2026-12-18-premier-duel.md`), avec les règles de `SIM_VERSION` 2 et un
> dossier prêt à l'emploi, pas avec les commandes ci-dessous. **Pas depuis** : les règles ont changé
> (version actuelle : `SIM_VERSION` dans `crates/sb_sim/src/lib.rs`).
>
> N'ont pas été notés ce soir-là : la valeur du ping et l'avertissement au-dessus de 150 ms, F5 et
> `replay-check` sur un replay de duel réel, la coupure suivie du forfait à 60 s, la fenêtre sans
> focus, Steam fermé, le temps de synchronisation. La liste de l'étape 10 n'a pas été cochée.
>
> Pour jouer seul sur un PC : étapes 1 à 4, puis « Jouer seul sur un PC ».

Pour deux personnes, chacune sur son PC Windows, chacune avec son propre compte Steam. Les
commandes sont à taper dans **PowerShell**, une par bloc, **depuis le dossier du dépôt** (sauf
l'étape 2). Quand un bloc contient `<identifiant de l'autre>`, remplacez ce texte entier (chevrons
compris) par l'identifiant de l'autre joueur.

Vos identifiants Steam sont personnels : échangez-les en privé (message direct), et ne les écrivez
jamais dans un fichier du dépôt.

## 1. Prérequis, sur chaque PC

| Quoi | Version | Détail |
|---|---|---|
| Windows | 10 ou 11, 64 bits | |
| Git | toute version récente | <https://git-scm.com/download/win> |
| Rust | **1.100.1** | Installer `rustup` (<https://rustup.rs>, `rustup-init.exe`) en acceptant les choix par défaut, y compris les outils de compilation C++ de Visual Studio s'il les propose. Rien d'autre : la bonne version (1.100.1) s'installe d'elle-même au premier `cargo` dans le dépôt (fichier `rust-toolchain.toml`). |
| Godot | **4.7.2 stable**, Windows 64 bits, version standard (pas .NET) | Télécharger le zip sur <https://godotengine.org/download/archive/> (4.7.2-stable), le dézipper où vous voulez. Il contient deux `.exe` : prenez **`Godot_v4.7.2-stable_win64_console.exe`** (il affiche la sortie du jeu dans PowerShell). |
| Steam | à jour | **Lancé et connecté**, un compte différent sur chaque PC. Pas en « mode hors ligne ». |

Rien d'autre à installer :

- Le jeu Spacewar (identifiant 480) **n'a pas à être installé** : c'est le jeu de test public de
  Valve, que le jeu emprunte. Pendant le duel, vos amis Steam vous verront peut-être « en jeu :
  Spacewar ». Seulement si l'étape 5a échoue avec « Steam n'a pas pu s'initialiser », voir la
  section « Si ça ne marche pas ».
- Les deux comptes **n'ont pas besoin d'être amis** sur Steam.
- Aucun fichier `steam_appid.txt`, aucun port à ouvrir : tout passe par le relais de Steam.

Vérifier les versions (dans PowerShell, n'importe où) :

```powershell
git --version
```

```powershell
rustup --version
```

## 2. Récupérer le jeu (branche `main`)

Dans le dossier où vous voulez mettre le dépôt :

```powershell
git clone https://github.com/TOMT0MTOMT0M/stickman-battle.git
```

```powershell
cd stickman-battle
```

Si vous avez déjà le dépôt : `cd` dedans, puis

```powershell
git fetch origin
```

```powershell
git switch main
```

```powershell
git pull
```

**Les deux PC doivent être sur le même commit** (sinon les deux jeux ne calculent pas la même
partie). Comparez à voix haute les 7 premiers caractères affichés par :

```powershell
git log -1 --oneline
```

## 3. Compiler le jeu avec Steam

La première fois, cela prend plusieurs minutes (Rust 1.100.1 s'installe, puis tout se compile).

```powershell
cargo build -p sb_godot --features steam
```

Attendu : la dernière ligne commence par `Finished`. Attention : un simple `cargo build` (sans
`--features steam`) refait un jeu **sans** Steam ; il faudrait alors refaire cette étape et la
suivante.

## 4. Copier la bibliothèque Steam à côté du jeu

```powershell
powershell -ExecutionPolicy Bypass -File scripts\steam\copy-steam-lib.ps1
```

Attendu : `OK, copie : ...\steam_api64.dll` puis `vers ...\target\debug\steam_api64.dll`.
(`-ExecutionPolicy Bypass` ne vaut que pour cette commande : aucun réglage de Windows ne change.)

Puis indiquer à PowerShell où est Godot (adaptez le chemin ; à refaire dans chaque nouvelle
fenêtre PowerShell) :

```powershell
$godot = "C:\chemin\vers\Godot_v4.7.2-stable_win64_console.exe"
```

Et faire découvrir le jeu à Godot (une fois) :

```powershell
& $godot --headless --path godot --import
```

Godot 4.7.2 plante parfois à la fin du tout premier import (bug connu de Godot) : si la commande
se termine par une erreur ou « Segmentation fault », relancez-la une fois ; la seconde doit finir
normalement.

## 5. Dégrossissage sans le jeu

Ces vérifications n'utilisent pas Godot. Elles disent si Steam et le réseau marchent avant
d'essayer le jeu.

### 5a. Seul, Steam lancé (chacun sur son PC)

```powershell
cargo test -p sb_net --features steam --test steam_by_hand -- --ignored --nocapture a_la_main_steam_lance_donne_l_identifiant_du_joueur
```

Attendu : une ligne `Steam initialized for app 480; local Steam identifier: 7656119...` (17
chiffres : **c'est votre identifiant Steam**), puis `test result: ok. 1 passed`. Envoyez cet
identifiant à l'autre joueur, en privé.

### 5b. Seul, Steam fermé (facultatif, ce soir on peut le sauter)

Fermez Steam complètement (y compris l'icône près de l'horloge), puis :

```powershell
cargo test -p sb_net --features steam --test steam_by_hand -- --ignored --nocapture a_la_main_steam_ferme_rend_une_erreur_lisible
```

Attendu : `Steam is not running: start Steam, log in, then launch the game again (...)` puis
`test result: ok`. Relancez Steam et reconnectez-vous avant la suite.

### 5c. À deux : duel sans affichage par Steam

Sur chaque PC, avec l'identifiant **de l'autre** :

```powershell
$env:SB_STEAM_PEER = "<identifiant de l'autre>"
```

Puis, à moins de deux minutes d'écart entre les deux PC :

```powershell
cargo test -p sb_net --features steam --release --test steam_by_hand -- --ignored --nocapture a_la_main_duel_steam_entre_deux_pc
```

La première fois, la compilation en `--release` prend quelques minutes : lancez la commande sur les
deux PC, peu importe qui finit de compiler le premier, le test attend l'autre jusqu'à deux minutes.

Attendu, sur chaque PC :

- une ligne `local ... in slot 0, peer ... in slot 1, seed 0x...` (sur un PC `slot 0`, sur l'autre
  `slot 1`, et **la même graine `seed`** des deux côtés) ;
- environ 15 secondes plus tard : `600 confirmed steps in ..., ... steps replayed, ping Some(N) ms;
  checksum of step 600: 0x................ (the same on both PCs)` ;
- `test result: ok. 1 passed`.

**Comparez la somme `checksum of step 600` : elle doit être identique sur les deux PC.** Notez le
ping. Si ce test ne passe pas, le jeu ne passera pas non plus : voir « Si ça ne marche pas ».

## 6. Connaître son identifiant depuis le jeu

(Si vous l'avez déjà par l'étape 5a, passez à l'étape 7.)

```powershell
& $godot --path godot -- --duel=steam
```

Attendu : le jeu s'ouvre sur l'arène de test ; en haut à droite, `Ton identifiant Steam :
7656119...` ; en bas, `Ton identifiant Steam : ... Donne-le à l'autre joueur, tape le sien
sur l'écran « SABRE », puis lance.` L'identifiant n'est plus écrit dans PowerShell : recopiez-le depuis l'écran. Fermez le jeu (croix de la fenêtre).

## 7. Lancer le duel

Chacun, avec l'identifiant **de l'autre** (pas le sien), à peu près en même temps :

```powershell
& $godot --path godot -- --duel=steam --peer=<identifiant de l'autre>
```

Ce qu'on doit voir, dans l'ordre :

1. En bas : `Duel en ligne (Steam) : tu es ..., emplacement 0 ; adversaire .... Synchronisation
   en cours.` (`emplacement 0` chez l'un, `emplacement 1` chez l'autre). En haut à droite : `Ping :
   —` et `Ton identifiant Steam : ...`.
2. Au milieu : `Synchronisation avec l'adversaire…`. Le jeu attend l'autre aussi longtemps qu'il
   faut ; par le relais de Steam, quelques secondes après que les deux jeux sont lancés.
3. Le texte disparaît, l'arène du Sabre s'affiche, `MANCHE 1`, puis le combat. En haut à droite :
   `Ping : N ms`, mis à jour en continu. Au-dessus de 150 ms s'ajoute `Ping élevé : au-dessus de 150
   ms, le duel risque de saccader.`
4. L'emplacement 0 est le stickman **cyan**, à gauche, tourné vers la droite ; l'emplacement 1 est
   le **bleu**, à droite. Chacun dirige le sien.

Dans PowerShell, Steam écrit des lignes en anglais (`Setting breakpad minidump AppID = 480`,
`Assertion Failed: ... waited ... ms for lock`, et à la fermeture `Invalid pipe handle specified`,
`IPC call ... failed to read result code`) : c'est du bruit de Steam, déjà vu sans effet sur le PC
de Tom.

## 8. Les touches du Sabre

Touches par défaut. Elles se changent dans le menu (`--menu`), page OPTIONS puis TOUCHES.

| Action | Clavier et souris | Manette (positions Xbox) |
|---|---|---|
| Se déplacer | Q et D sur un clavier AZERTY (A et D en QWERTY) | Stick gauche (ou la croix, au choix dans TOUCHES) |
| Sauter | Espace | A |
| Attaquer | Clic gauche | X |
| Parer | Clic droit (appui seulement, tenir ne fait rien) | B |
| Dash (avec une direction gauche ou droite) | Maj | Gâchette droite |

Règles en bref (détail : `docs/fiche-sabre.md`) :

- 3 touches gagnent la manche, 3 manches gagnent le match. Chrono de 45 s par manche : à zéro,
  celui qui a le plus de touches restantes gagne ; à égalité, la prochaine touche gagne.
- Une seule garde, pas de bloc automatique. On ne pare jamais de dos.
- Parade réussie : l'attaquant est étourdi 0,5 s et **figé sur place** (ni déplacement, ni saut, ni
  attaque, ni parade, ni dash).
- Parade ratée : 0,3 s vulnérable et **immobile**.
- Deux coups actifs au même moment, dont au moins un qui touche : choc, les deux reculent, personne
  n'est touché.
- Après une touche, personne n'est replacé. Le touché est invincible 0,5 s (semi-transparent) ;
  attaquer met fin à cette invincibilité.
- Les murs se rapprochent (pendant 10 s, jusqu'à 400 px de large) : au premier départ, après 30 s
  de combat sans touche ; dès qu'il y a eu une touche dans la manche, 10 s sans nouvelle touche
  suffisent, même si les murs n'avaient pas encore bougé. Une touche les arrête où ils sont.

Fin du match : `JOUEUR 1 GAGNE LE MATCH` ou `JOUEUR 2 GAGNE LE MATCH` (le joueur 1 est
l'emplacement 0).

Autres touches pendant un duel :

Dans le `.exe`, **F5** (écrire le replay) et F11 marchent toujours ; F1 à F4 et F6 à F8 ne font rien sauf si le jeu est lancé avec `-- --dev-keys`. Depuis Godot, comme dans les commandes de ce document, toutes marchent. Les replays sont dans ce dossier, à coller dans la barre d'adresse de l'Explorateur : `%APPDATA%\Godot\app_userdata\Stickman Battle\replays`.

- **F5** écrit le replay du duel (seulement les pas confirmés par les deux PC). Message attendu :
  `Replay enregistré : C:\Users\<vous>\AppData\Roaming\Godot\app_userdata\Stickman
  Battle\replays\replay-AAAAMMJJ-HHMMSS.sbr` (heure UTC). Pendant la synchronisation : `Rien n'est
  écrit : la partie se synchronise, aucun pas n'est encore confirmé.`
- **F2, F4, F6, F8** sont refusés : `F2 est indisponible pendant une partie en ligne.` (de même pour F4,
  F6 et F8).
- **F3** cache ou montre la vitesse en haut à gauche, **F11** passe en plein écran.

Vérifier un replay (remplacez le chemin par celui affiché) :

```powershell
cargo run -p sb_replay --bin replay-check -- "C:\Users\<vous>\AppData\Roaming\Godot\app_userdata\Stickman Battle\replays\replay-AAAAMMJJ-HHMMSS.sbr"
```

## 9. Fin, coupure, forfait

- Fermer le jeu d'un côté : l'autre voit `Connexion interrompue : la partie est en pause.` puis
  `Forfait dans N s si l'adversaire ne revient pas.`, et au bout de 60 s `Victoire par forfait :
  l'adversaire s'est déconnecté.` Relancer le jeu ne permet pas de revenir dans la partie : les
  deux relancent un duel.
- Pour rejouer : fermez les deux jeux et relancez l'étape 7. Deux mêmes joueurs ont toujours le
  même tirage (connu, sans effet aujourd'hui : le Sabre n'a pas de hasard).

## 10. Liste de contrôle (spec 003)

Cochez ce qui est vu, notez le reste. Un duel a été joué le 18 décembre (règles de `SIM_VERSION` 2),
sans cocher cette liste ligne par ligne : tout est à vérifier avec la version actuelle.

| ✓ | Vérification | Résultat attendu |
|---|---|---|
| [ ] | 5a sur chaque PC | `test result: ok`, un identifiant de 17 chiffres |
| [ ] | 5c, duel sans affichage | `ok` des deux côtés, emplacements 0 et 1, même `seed`, **même `checksum of step 600`** ; noter le ping |
| [ ] | Identifiant affiché (critère 55) | En haut à droite, avec `--duel=steam` seul et pendant le duel |
| [ ] | Synchronisation (critère 55) | `Synchronisation avec l'adversaire…`, puis le combat ; noter le temps qu'elle prend |
| [ ] | Emplacements | Cyan à gauche chez les deux (emplacement 0 = le plus petit identifiant), chacun dirige le sien |
| [ ] | Ping (critère 48) | `Ping : —` pendant la synchronisation, puis `Ping : N ms` qui change en jeu ; noter la valeur ; avertissement seulement au-dessus de 150 ms |
| [ ] | Jeu fluide (critères 50 et 51) | Pas de saut visible des stickmen lors des corrections ; un son de touche ou de parade n'est pas joué deux fois |
| [ ] | Match complet | Touches, parades, manches, `JOUEUR n GAGNE LE MATCH` identique sur les deux écrans |
| [ ] | Fin de match en ligne (cas limite) | Le texte de fin reste ; le jeu ne plante pas, la session continue jusqu'à la fermeture |
| [ ] | Fenêtre sans focus (cas limite) | Cliquer hors du jeu pendant le combat : son stickman lâche les touches, le duel continue |
| [ ] | F5 (critère 47) | Pendant la synchronisation, `Rien n'est écrit…` ; en jeu, `Replay enregistré : …`, et `replay-check` accepte le fichier |
| [ ] | F2, F4, F6, F8 | Refusés avec `… est indisponible pendant une partie en ligne.` |
| [ ] | Coupure (critère 49) | Fermer un jeu : pause et compte à rebours chez l'autre, puis `Victoire par forfait` à 60 s |
| [ ] | Identifiant illisible | `--peer=abc` : `Duel refusé : identifiant Steam « abc » illisible…`, ni arène ni jeu derrière, le message reste |
| [ ] | Son propre identifiant | `Duel refusé : C'est ton propre identifiant Steam : il faut celui de l'autre joueur.` |
| [ ] | Deux versions différentes par Steam (critère 58) | Un PC avec une version aux règles différentes, qui a déjà cette vérification : aucun duel, l'arène se ferme et `Duel refusé : ton adversaire a les règles N, toi les M…` reste seul sur les **deux** écrans |
| [ ] | Les Corniches (spec 016) | Menu, écran `SABRE`, ligne `ARÈNE` : `Les Corniches` **sur les deux PC**, puis lancer. Un match entier, en laissant une fois les murs avancer : même arène et même gagnant des deux côtés, pas d'écran `Désynchronisation` |
| [ ] | Le Toit suspendu, à 2 (spec 016) | Menu, écran `LAST STAND`, `ARÈNE` : `Le Toit suspendu` sur les deux PC. Une manche où les deux tiennent plus de 50 s : le toit rétrécit, puis disparaît au même moment des deux côtés, pas d'écran `Désynchronisation` |
| [ ] | Deux arènes différentes (spec 016) | Un PC sur `Arène plate`, l'autre sur `Les Corniches` : aucun duel. Chacun lit `Duel refusé : ton adversaire joue sur …, tu joues sur …`, les deux arènes dans le bon sens |
| [ ] | Relance après ce refus | Sans fermer les jeux : retour au menu, un seul PC change d'arène, les deux relancent. La partie part du premier coup ; si l'un est encore refusé, relancer une fois et noter si ça passe |
| [ ] | Steam fermé (facultatif) | Steam fermé, étape 7 : `Duel refusé : Steam n'est pas lancé, ou le jeu ne le joint pas. Ouvre Steam, connecte-toi, puis relance le jeu.`, ni arène ni jeu derrière, le message reste |
| [ ] | Jeu sans Steam (facultatif) | Après un `cargo build` simple, étape 7 : `Duel refusé : cette version du jeu ne contient pas Steam : …` (puis refaire les étapes 3 et 4) |

## Jouer seul sur un PC

Faites d'abord les étapes 1 à 4. Steam n'a pas besoin d'être lancé.

**Un seul humain en local** : le clavier-souris et la manette dirigent le même stickman (le joueur
1). Les autres restent immobiles, il n'y a pas de bot. Pour s'affronter, il faut deux PC.

Ouvrir les menus :

```powershell
& $godot --path godot -- --menu
```

Appuyez sur une touche, choisissez JOUER EN LIGNE, puis ENTRAÎNEMENT SABRE ou ENTRAÎNEMENT LAST STAND
(ces écrans sont provisoires). Échap (manette : Start) ouvre le menu de partie : la partie locale est en pause,
REPRENDRE ou QUITTER LA PARTIE.

Sans les menus (le jeu s'ouvre sur le bac à sable, F4 lance le Sabre, F8 le Last Stand) :

```powershell
& $godot --path godot
```

Last Stand se joue à 8 par défaut. Pour un autre nombre (2 à 8), par exemple 4 ; vaut pour F8 et
pour le bouton du menu (ajoutez alors `--menu`) :

```powershell
& $godot --path godot -- --last-stand-players=4
```

Pour essayer une arène nouvelle (spec 016), en local et sans passer par les menus, ajoutez
`--arena=<nom>`. La partie s'ouvre directement, aucune touche à presser :

```powershell
& $godot --path godot -- --arena=ledges
```

| Nom | Arène | Jeu |
|---|---|---|
| `ledges` | Les Corniches | Sabre |
| `hanging_roof` | Le Toit suspendu | Last Stand, à 8 ou selon `--last-stand-players` |
| `flat` | Arène plate | Refusé : c'est déjà celle du jeu sans `--arena` (F4 ou F8) |

`--arena` est réservé au jeu local : avec `--duel` ou `--room`, il est refusé. En ligne, l'arène se
choisit dans les menus, ligne `ARÈNE` ; un duel lancé par la ligne de commande se joue sur l'arène
plate.

| Last Stand | Clavier et souris | Manette |
|---|---|---|
| Se déplacer | Q et D (A et D en QWERTY) | Stick gauche (ou la croix) |
| Sauter, double saut | Espace | A |
| Frapper | Clic gauche ; tenir pour charger, lâcher pour frapper | X, de même |
| Coup vers le haut (au sol ou en l'air) | Z en frappant (W en QWERTY) | Stick haut en frappant |
| Coup vers le bas (en l'air seulement ; au sol, coup normal) | S en frappant | Stick bas en frappant |
| Parer | Clic droit | B |
| Remonter après s'être accroché au rebord | Espace | A |

L'accroche au rebord est automatique (1 s au plus). Il n'y a pas de dash.

Touches utiles (sans menu ouvert) :

Dans le `.exe`, **F5** (écrire le replay) et F11 marchent toujours ; F1 à F4 et F6 à F8 ne font rien sauf si le jeu est lancé avec `-- --dev-keys`. Depuis Godot, comme dans les commandes de ce document, toutes marchent.

| Touche | Effet |
|---|---|
| F1 | Montre ou cache la boîte de collision |
| F2 | Bac à sable : change d'arène (test ou piste) |
| F3 | Montre ou cache la vitesse |
| F4 | Sabre local, ou retour au bac à sable |
| F5 | Enregistre le replay de la partie |
| F6 | Rejoue le dernier replay, ou arrête la relecture |
| F7 | Change le kit d'animation |
| F8 | Last Stand local, ou retour au bac à sable |
| F11 | Plein écran ou fenêtre |

## Last Stand en ligne (2 à 8 joueurs)

**Jamais essayé entre deux machines.** Déroulé complet : `docs/playtests/soiree-8-last-stand.md`.

Étapes 1 à 4 sur chaque PC, même commit, Steam lancé. Il faut un fichier avec l'identifiant Steam
de tous les joueurs (le vôtre compris), un par ligne, le même chez chacun, gardé **hors du dépôt**.
Tous lancent à moins de 30 secondes d'écart :

```powershell
& $godot --path godot -- --room=steam --ids-file=C:\chemin\vers\ids.txt
```

`--room=steam` seul affiche votre identifiant.

## Si ça ne marche pas

Dans tous les cas, notez : l'étape, le texte exact à l'écran, les dernières lignes de PowerShell
(copier-coller, en **masquant les identifiants Steam** si vous les partagez ailleurs qu'entre vous),
et `git log -1 --oneline` des deux PC.

**Godot affiche une erreur au lancement** (`Can't open dynamic library`, `SimDisplay` inconnu,
erreurs de `main.gd`) : la bibliothèque Steam n'est pas à côté du jeu, ou le jeu n'est pas
compilé. Refaire les étapes 3 et 4 dans l'ordre, puis l'import de l'étape 4.

**`Duel refusé : cette version du jeu ne contient pas Steam`** : un `cargo build` sans
`--features steam` est passé après l'étape 3. Refaire les étapes 3 et 4.

**`Steam n'est pas lancé, ou le jeu ne le joint pas`** : lancer Steam, se connecter, attendre que
la fenêtre de Steam soit prête, puis relancer le jeu. Steam ne doit pas être en « mode hors ligne ».

**`Steam n'a pas répondu au jeu`** : vérifier que Steam est connecté. Si
cela continue, ajouter Spacewar à votre bibliothèque Steam (gratuit) : dans le navigateur, ouvrir
`steam://install/480`, accepter dans Steam, puis relancer le jeu. Noter que cela a été nécessaire.

**`identifiant Steam « … » illisible` ou `« … » n'est pas l'identifiant Steam d'un joueur`** :
l'identifiant doit faire 17 chiffres (en général `7656119…`). Le « code ami » de Steam (8 à 10
chiffres) ne convient pas. Reprendre celui de l'étape 5a ou 6.

**`Duel refusé : ton adversaire a les règles N, toi les M`** : les deux PC n'ont
pas la même version du jeu, le duel ne démarre pas. Mettre les deux à jour (étape 2, puis 3 et 4),
relancer les deux. Face à une version trop ancienne pour le vérifier, un seul joueur lit ce message
(sans les numéros) ; l'autre reste sur `Synchronisation avec l'adversaire…`. C'est pareil, même entre
deux versions à jour, si les paquets de refus se perdent tous : cela dure jusqu'à ce que l'adversaire
relance.

**La synchronisation ne finit pas** (`Synchronisation avec l'adversaire…` plus d'une minute) :

1. Chacun a-t-il mis l'identifiant **de l'autre** ? (Avec celui d'une troisième personne, la
   synchronisation n'aboutit jamais. Son propre identifiant, lui, est refusé dès le lancement : si
   l'autre joueur lit ce refus, son jeu n'est pas dans le duel.)
2. Les deux PC sont-ils sur le même commit (`git log -1 --oneline`) ?
3. Steam est-il connecté des deux côtés, pas en mode hors ligne ?
4. Pare-feu : si Windows a demandé d'autoriser Godot, autorisez-le (réseaux privés). Un réseau
   d'entreprise ou d'école peut bloquer le relais de Steam (UDP) : essayer un partage de connexion.
5. Fermer les deux jeux, relancer les deux. Puis faire le test 5c : s'il échoue aussi, le problème
   est Steam ou le réseau, pas le jeu ; s'il passe, c'est le jeu (noter tout ce qui précède).

Pour les deux cas suivants, les fichiers `.sbr` sont dans `%APPDATA%\Godot\app_userdata\Stickman Battle\replays` (à coller dans l'Explorateur).
F5 répond aussi une fois l'écran de fin affiché.

**Écran d'erreur `Désynchronisation : les deux machines ne calculent plus la même partie (contrôle du
pas N).`** : c'est grave et important. Noter N. Sur les deux PC, appuyer sur F5 (le replay des pas
confirmés est écrit malgré l'erreur), puis envoyer à Tom : les deux fichiers `.sbr`, la sortie de
PowerShell des deux PC et les deux `git log -1 --oneline`.

**Écran `La simulation s'est arrêtée sur une erreur`** (panique) : copier le texte de l'écran et la
sortie de PowerShell, appuyer sur F5, envoyer le tout à Tom.

**Ça saccade beaucoup** : noter le ping affiché et le comparer à celui du test 5c. Le jeu tourne
en version de mise au point (debug) : c'est attendu qu'il soit plus lent qu'une version finale.

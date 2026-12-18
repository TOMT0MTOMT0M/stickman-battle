# Duel au sabre entre deux PC par Steam — marche à suivre

> **À lire d'abord.** Le duel entre deux PC par Steam n'a **jamais été joué**. Tout ce qui suit
> est à vérifier, étape par étape, et chaque résultat est à noter.
>
> Ce qui a été exécuté pour de vrai, le 18 décembre 2026, sur le PC de Tom seul (Steam lancé et
> connecté) : la compilation avec Steam, la copie de la bibliothèque, le test « Steam lancé » de
> l'étape 5, le jeu lancé avec `--duel=steam` (identifiant affiché), le jeu lancé contre un
> identifiant inventé (il reste en « Synchronisation avec l'adversaire… » sans erreur, avec et
> sans fenêtre), et les refus (identifiant illisible, identifiant égal au sien).
>
> Ce qui n'a jamais été exécuté : tout ce qui demande deux comptes Steam sur deux PC (étape 5c,
> étapes 7 à 10), et le message « Steam n'est pas lancé » dans le jeu.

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

## 2. Récupérer la branche (une fois)

Tom pousse d'abord la branche `feat/003-16-steam-duel` sur GitHub. Ensuite, dans le dossier où
vous voulez mettre le dépôt :

```powershell
git clone https://github.com/TOMT0MTOMT0M/stickman-battle.git
```

```powershell
cd stickman-battle
```

```powershell
git switch feat/003-16-steam-duel
```

Si vous avez déjà le dépôt : `cd` dedans, puis

```powershell
git fetch origin
```

```powershell
git switch feat/003-16-steam-duel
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

Attendu : le jeu s'ouvre sur l'arène de test ; en haut à droite, `Votre identifiant Steam :
7656119...` ; en bas, `Votre identifiant Steam : ... Donnez-le à l'autre joueur, puis relancez le
jeu avec --duel=steam --peer=<son identifiant>.` La même chose s'écrit dans PowerShell : copiez-la
de là. Fermez le jeu (croix de la fenêtre).

## 7. Lancer le duel

Chacun, avec l'identifiant **de l'autre** (pas le sien), à peu près en même temps :

```powershell
& $godot --path godot -- --duel=steam --peer=<identifiant de l'autre>
```

Ce qu'on doit voir, dans l'ordre :

1. En bas : `Duel en ligne (Steam) : vous êtes ..., emplacement 0 ; adversaire .... Synchronisation
   en cours.` (`emplacement 0` chez l'un, `emplacement 1` chez l'autre). En haut à droite : `Ping :
   —` et `Votre identifiant Steam : ...`.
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

| Action | Clavier et souris | Manette (positions Xbox) |
|---|---|---|
| Se déplacer | Q et D sur un clavier AZERTY (A et D en QWERTY) | Stick gauche |
| Garde basse | Tenir S (garde haute sinon) | Stick vers le bas |
| Sauter | Espace | A |
| Attaquer | Clic gauche | X |
| Parer | Clic droit ou Maj, **sans** direction | B ou gâchette droite, sans direction |
| Dash | Clic droit ou Maj **avec** gauche ou droite | B ou gâchette droite avec le stick à gauche ou à droite |

Règles en bref : une attaque tape au niveau de la garde (haute ou basse) ; changer de garde
pendant la préparation fait une feinte. Une garde au bon niveau bloque ; une parade au bon moment
désarme l'adversaire, et la contre-attaque qui suit touche. 3 touches gagnent la manche, 3 manches
gagnent le match ; le chrono fait 45 s par manche. Fin du match : `JOUEUR 1 GAGNE LE MATCH` ou
`JOUEUR 2 GAGNE LE MATCH` (le joueur 1 est l'emplacement 0).

Autres touches pendant un duel :

- **F5** écrit le replay du duel (seulement les pas confirmés par les deux PC). Message attendu :
  `Replay enregistré : C:\Users\<vous>\AppData\Roaming\Godot\app_userdata\Stickman
  Battle\replays\replay-AAAAMMJJ-HHMMSS.sbr` (heure UTC). Pendant la synchronisation : `Rien n'est
  écrit : le duel se synchronise, aucun pas n'est encore confirmé.`
- **F2, F4, F6** sont refusés : `F2 est indisponible pendant un duel en ligne.` (de même pour F4
  et F6).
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

Cochez ce qui est vu, notez le reste. Rien de cette liste n'a été vérifié entre deux PC.

| ✓ | Vérification | Résultat attendu |
|---|---|---|
| [ ] | 5a sur chaque PC | `test result: ok`, un identifiant de 17 chiffres |
| [ ] | 5c, duel sans affichage | `ok` des deux côtés, emplacements 0 et 1, même `seed`, **même `checksum of step 600`** ; noter le ping |
| [ ] | Identifiant affiché (critère 55) | En haut à droite et dans PowerShell, avec `--duel=steam` seul et pendant le duel |
| [ ] | Synchronisation (critère 55) | `Synchronisation avec l'adversaire…`, puis le combat ; noter le temps qu'elle prend |
| [ ] | Emplacements | Cyan à gauche chez les deux (emplacement 0 = le plus petit identifiant), chacun dirige le sien |
| [ ] | Ping (critère 48) | `Ping : —` pendant la synchronisation, puis `Ping : N ms` qui change en jeu ; noter la valeur ; avertissement seulement au-dessus de 150 ms |
| [ ] | Jeu fluide (critères 50 et 51) | Pas de saut visible des stickmen lors des corrections ; un son de touche ou de parade n'est pas joué deux fois |
| [ ] | Match complet | Touches, blocs, parades, manches, `JOUEUR n GAGNE LE MATCH` identique sur les deux écrans |
| [ ] | Fin de match en ligne (cas limite) | Le texte de fin reste ; le jeu ne plante pas, la session continue jusqu'à la fermeture |
| [ ] | Fenêtre sans focus (cas limite) | Cliquer hors du jeu pendant le combat : son stickman lâche les touches, le duel continue |
| [ ] | F5 (critère 47) | Pendant la synchronisation, `Rien n'est écrit…` ; en jeu, `Replay enregistré : …`, et `replay-check` accepte le fichier |
| [ ] | F2, F4, F6 | Refusés avec `… est indisponible pendant un duel en ligne.` |
| [ ] | Coupure (critère 49) | Fermer un jeu : pause et compte à rebours chez l'autre, puis `Victoire par forfait` à 60 s |
| [ ] | Identifiant illisible | `--peer=abc` : `Duel refusé, jeu local : --peer=abc : identifiant Steam illisible…`, le jeu local tourne |
| [ ] | Son propre identifiant | `Duel refusé, jeu local : --peer=... est votre propre identifiant Steam : donnez celui de l'autre joueur.` |
| [ ] | Steam fermé (facultatif) | Steam fermé, étape 7 : `Duel refusé, jeu local : Steam n'est pas lancé, ou ce jeu ne le joint pas : lancez Steam, connectez-vous, puis relancez le jeu (Steam : …).`, le jeu local tourne |
| [ ] | Jeu sans Steam (facultatif) | Après un `cargo build` simple, étape 7 : `Duel refusé, jeu local : ce binaire est compilé sans Steam. …` (puis refaire les étapes 3 et 4) |

## Si ça ne marche pas

Dans tous les cas, notez : l'étape, le texte exact à l'écran, les dernières lignes de PowerShell
(copier-coller, en **masquant les identifiants Steam** si vous les partagez ailleurs qu'entre vous),
et `git log -1 --oneline` des deux PC.

**Godot affiche une erreur au lancement** (`Can't open dynamic library`, `SimDisplay` inconnu,
erreurs de `main.gd`) : la bibliothèque Steam n'est pas à côté du jeu, ou le jeu n'est pas
compilé. Refaire les étapes 3 et 4 dans l'ordre, puis l'import de l'étape 4.

**`Duel refusé, jeu local : ce binaire est compilé sans Steam`** : un `cargo build` sans
`--features steam` est passé après l'étape 3. Refaire les étapes 3 et 4.

**`Steam n'est pas lancé, ou ce jeu ne le joint pas`** : lancer Steam, se connecter, attendre que
la fenêtre de Steam soit prête, puis relancer le jeu. Steam ne doit pas être en « mode hors ligne ».

**`Steam n'a pas pu s'initialiser pour l'application 480`** : vérifier que Steam est connecté. Si
cela continue, ajouter Spacewar à votre bibliothèque Steam (gratuit) : dans le navigateur, ouvrir
`steam://install/480`, accepter dans Steam, puis relancer le jeu. Noter que cela a été nécessaire.

**`identifiant Steam illisible` ou `ce n'est pas l'identifiant Steam 64 bits d'un joueur`** :
l'identifiant doit faire 17 chiffres (en général `7656119…`). Le « code ami » de Steam (8 à 10
chiffres) ne convient pas. Reprendre celui de l'étape 5a ou 6.

**La synchronisation ne finit pas** (`Synchronisation avec l'adversaire…` plus d'une minute) :

1. Chacun a-t-il mis l'identifiant **de l'autre** ? (Si les deux ont mis le même, ou leur propre
   identifiant, la synchronisation n'aboutit jamais.)
2. Les deux PC sont-ils sur le même commit (`git log -1 --oneline`) ?
3. Steam est-il connecté des deux côtés, pas en mode hors ligne ?
4. Pare-feu : si Windows a demandé d'autoriser Godot, autorisez-le (réseaux privés). Un réseau
   d'entreprise ou d'école peut bloquer le relais de Steam (UDP) : essayer un partage de connexion.
5. Fermer les deux jeux, relancer les deux. Puis faire le test 5c : s'il échoue aussi, le problème
   est Steam ou le réseau, pas le jeu ; s'il passe, c'est le jeu (noter tout ce qui précède).

**Écran d'erreur `Désynchronisation : les deux machines ne calculent plus la même partie (contrôle du
pas N).`** : c'est grave et important. Noter N. Sur les deux PC, appuyer sur F5 (le replay des pas
confirmés est écrit malgré l'erreur), puis envoyer à Tom : les deux fichiers `.sbr`, la sortie de
PowerShell des deux PC et les deux `git log -1 --oneline`.

**Écran `La simulation s'est arrêtée sur une erreur`** (panique) : copier le texte de l'écran et la
sortie de PowerShell, appuyer sur F5, envoyer le tout à Tom.

**Ça saccade beaucoup** : noter le ping affiché et le comparer à celui du test 5c. Le jeu tourne
en version de mise au point (debug) : c'est attendu qu'il soit plus lent qu'une version finale.

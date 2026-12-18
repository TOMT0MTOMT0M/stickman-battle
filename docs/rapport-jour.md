# Rapport du jour, vendredi 18 décembre 2026 (jalon 3)

Le jalon 3 de Hugo, « Premier duel en ligne », est **codé en entier mais pas atteint** : les 19 tâches de la spec 003 sont dans `main`, et le duel entre deux PC par Steam **n'a jamais été joué**. Il reste à le faire à la main, avec la marche à suivre ci-dessous.

Ce qui a été prouvé sans deux PC :

- Le Sabre complet dans `sb_sim`, d'après sa fiche, avec un replay figé.
- Deux sessions P2P de GGRS qui jouent un match de Sabre entier avec de vraies prédictions fausses, en mémoire et en UDP sur la boucle locale, et qui confirment les mêmes pas.
- Le jeu lancé par Godot qui joue un duel UDP entre deux hôtes (test sans affichage : 600 pas confirmés égaux, plus de 500 pas rejoués).
- Les replays d'un duel écrits à partir des pas confirmés : deux hôtes écrivent deux fichiers égaux octet pour octet.
- Avec ton autorisation de 17 h, sur ton PC seul, Steam lancé : l'initialisation sous l'app 480, ton identifiant affiché dans le jeu, un duel contre un identifiant inventé qui reste en synchronisation sans planter, les refus.

Quatre réserves :

- **Tu n'as pas validé la spec 003** avant le découpage (tu avais demandé l'autonomie). Elle a été relue par le `reviewer` contre les ADR 0002, 0006, 0007 et 0008.
- **Les ADR 0009 à 0012 sont au statut « Proposé »** : c'est toi qui les acceptes ou les corriges.
- **Rien n'a été regardé en mouvement ni écouté** : ping, textes du duel, lissage, sons, kits d'animation. Seules des planches d'images fixes ont été regardées.
- **Aucun duel entre deux comptes Steam.**

Aucune version de crate ni de Godot n'a été montée. Une crate est entrée : `steamworks` =0.13.1, dans `sb_net` seulement, derrière la feature `steam` (ADR 0012). Seul l'identifiant d'application 480 est utilisé. Aucun compte créé, aucun force-push, aucune étape de CI retirée ni assouplie (deux étapes ajoutées).

## PR fusionnées

| PR | Tâche | Contenu | Relecture |
|---|---|---|---|
| 35 | Spec | Spec 003 (19 tâches), ADR 0009 à 0012 | `reviewer` |
| 36 | 1a | `KitTuning` : le kit prend ses valeurs d'un jeu de réglages, sans effet sur le bac à sable | `reviewer` |
| 37 | 6 | Transport en mémoire et `DuelSession`, vraies prédictions fausses | 3 relecteurs |
| 38 | 1b | Squelette du Sabre dans `sb_sim` | `reviewer` |
| 39 | 10 | Pont générique, Sabre local (F4) | `reviewer` |
| 40 | 7a | `take_confirmed` : les pas confirmés sortent de la session | 3 relecteurs |
| 41 | 2 | Garde, attaque, feinte, bloc, touche, arrêt sur image | `reviewer` |
| 43 | 11 | Affichage du Sabre | `reviewer` |
| 44 | 3 | Parade, désarmement, choc, ordre de résolution | `reviewer` |
| 45 | 7b | États de la session, interruption, forfait à 60 s, ping | 3 relecteurs |
| 46 | docs | Correction d'une ligne de `docs/a-relire-hugo.md` | aucune |
| 48 | 4 | Manches, chrono de 45 s, mort subite, fin de match | `reviewer` |
| 49 | 12a | Boucle en ligne du pont | 3 relecteurs |
| 50 | 8 | Transport UDP local | 3 relecteurs |
| 51 | 5 | Replay figé du Sabre (`sabre.sbr`) | `reviewer` |
| 52 | 9 | Sabre sous GGRS : synchronisation, match entier, coût | 3 relecteurs |
| 53 | 12b | Duel UDP lancé depuis Godot | 3 relecteurs |
| 54 | 15 | Transport Steam derrière la feature `steam` | 3 relecteurs |
| 55 | 13 | Replays des pas confirmés, ping, textes du duel | 3 relecteurs |
| 56 | 16 | Duel par Steam dans le jeu, script de copie, guide | 3 relecteurs |
| 58 | 14 | Corrections de rollback lissées, signaux joués une seule fois en ligne, sons provisoires de touche et de parade | 3 relecteurs, puis contre-relecture des corrections |
| 57 | Spec 004 | Kits d'animation de transition dans le jeu : souple par défaut, F7 passe au kit suivant | `reviewer` |

La PR 57 vient d'une demande de Tom en cours de journée (spec 004), hors jalon 3. Toutes sont dans `docs/a-relire-hugo.md`. Chaque fusion a attendu la CI verte sous Linux et Windows.

## PR ouvertes

| PR | Contenu | Pourquoi elle reste ouverte |
|---|---|---|
| 42 | Neuf kits d'animation proposés par trois agents, puis la passe « v2 » sans particules (`docs/animations/`) | Documents de travail à regarder : à toi de dire ce qui reste. |
| 47 | Changements du workflow après l'article de bonnes pratiques (`CLAUDE.md`, `SWARM.md`, agents) | Elle change tes règles de travail : à toi de la valider. |

Aucune tâche n'a échoué trois fois.

## Mesures

- Coût d'un rollback complet en release sous Windows (médiane) : Sabre 3,5 µs, arène 13,6 µs, piste 8,8 µs. Une image à 60 pas/s dure 16 667 µs.
- Duel UDP sur la boucle locale depuis Godot : 600 pas confirmés égaux des deux côtés, 532 pas rejoués par l'hôte qui prédit.
- Dernière série de tests du workspace : voir la PR la plus récente (plus de 700 tests, 0 échec).

## Décisions prises

Toutes sont détaillées dans `docs/decisions-jour.md` avec leur alternative. Les principales :

**Game design, provisoires, pour Hugo**

- Fiche du Sabre ambiguë : les choix les plus simples, marqués (H) dans la spec 003 (meneur au dernier pas du chrono, mort subite, ordre de résolution).
- Joueur déconnecté : pause, puis forfait après 60 s ; le forfait est un texte, pas un résultat de jeu.
- Avertissement de ping au-dessus de 150 ms : en jeu seulement, faute de lobby. GGRS ne mesure rien pendant la synchronisation.
- Deux sons provisoires (touche, parade), générés par le code.

**Technique, provisoires, pour Tom**

- Délai d'entrée de 2 pas, fenêtre de prédiction de 8 pas.
- Duel UDP limité à la boucle locale : pas de plan B entre deux PC sans Steam.
- Graine du duel Steam tirée des deux identifiants : même tirage à chaque revanche (sans effet au Sabre, à revoir avec le lobby du jalon 6).
- Forme de l'identifiant Steam vérifiée au lancement ; un code ami est refusé.
- Lissage : retour en 6 pas, aucun lissage au-delà de 96 px ; un signal sonore est rejoué s'il se déplace de plus de 8 pas. À régler au premier duel réel.
- Kits d'animation : kit souple par défaut, F7 passe au kit suivant, `--anim-kit=` au lancement (pas encore de menu de réglages).
- Relecture à 3 : le relecteur de conformité tourne sur Sonnet, les deux autres sur Opus.

## Risques connus, non traités

- **Message d'entrées hostile** : un adversaire malveillant peut faire paniquer le décodage des entrées de GGRS (`bitfield-rle` 0.2.1). Le jeu affiche un écran d'erreur au lieu de planter. À traiter avant toute sortie publique (ADR 0010 et 0012).
- **`steamworks`** : `init_app` écrit dans l'environnement du processus (sans risque sous Windows, non traité sous Linux) ; un `unreachable!` de la crate sur un code d'erreur inconnu.
- **Versions différentes** : rien ne compare les versions des deux jeux au lancement. Deux commits différents donnent au mieux une désynchronisation détectée en cours de partie.
- **`--peer` écrit avec une espace** au lieu du signe égal : l'identifiant n'est pas lu et le jeu affiche seulement le sien, sans erreur.
- **Flash de touche** d'un seul pas : il peut manquer quand la touche est découverte par un rollback.
- **Caméra** : elle suit le joueur de l'emplacement 0, donc l'adversaire sur l'autre PC.

## Marche à suivre pour le duel entre deux PC

Le guide complet, avec les textes attendus à chaque étape et la liste de contrôle, est `docs/duel-a-la-main.md`. En résumé, sur chaque PC (Windows, PowerShell, depuis le dossier du dépôt) :

1. Installer Git, Rust par `rustup` (avec les outils C++ proposés) et Godot 4.7.2 stable. Steam lancé et connecté, un compte différent par PC. Le dépôt est privé : Hugo doit y avoir accès.
2. Se mettre sur le même commit que l'autre et comparer `git log -1 --oneline`.
3. Compiler avec Steam : `cargo build -p sb_godot --features steam`. Un `cargo build` sans la feature écrase ce résultat.
4. Copier la bibliothèque Steam : `powershell -ExecutionPolicy Bypass -File scripts\steam\copy-steam-lib.ps1`, puis importer le projet : `& $godot --headless --path godot --import`.
5. Seul : le test `a_la_main_steam_lance_donne_l_identifiant_du_joueur` donne son identifiant Steam (17 chiffres). L'échanger en privé, ne jamais l'écrire dans le dépôt.
6. À deux, sans affichage : le test `a_la_main_duel_steam_entre_deux_pc` avec `$env:SB_STEAM_PEER` à l'identifiant de l'autre. Attendu : emplacements 0 et 1, même graine, **même somme du pas 600**. S'il échoue, le jeu échouera aussi.
7. Le duel : `& $godot --path godot -- --duel=steam --peer=<identifiant de l'autre>`, avec le signe égal.
8. Cocher la liste de contrôle du guide (synchronisation, emplacements, ping, match complet, F5 et `replay-check`, coupure et forfait) et noter chaque résultat.

En cas de désynchronisation : noter le pas affiché, appuyer sur F5 sur les deux PC et garder les deux fichiers `.sbr` avec la sortie de PowerShell.

Plan B sans Steam, sur un seul PC : deux fenêtres du jeu en UDP sur la boucle locale (`--duel=udp --slot=<0|1> --local=<adresse:port> --peer=<adresse:port>`, adresses en `127.0.0.1`).

## Ensuite

- Passer les ADR 0009 à 0012 en « Accepté », ou les corriger.
- Régler à la main, après le premier duel : délai d'entrée, lissage, fenêtre des signaux.
- Décider des PR 42 et 47.
- Hugo relit `docs/a-relire-hugo.md` à son retour, le lundi 21 décembre 2026.

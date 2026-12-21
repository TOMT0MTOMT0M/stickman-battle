# Soirée de test à 8 : Last Stand en ligne

Feuille de route de la soirée du jalon 4 (spec 006, critères 39 et 40). Elle sert à décider du plan B réseau (ADR 0016) : les seuils et la grille en viennent, avec les réponses de Hugo du 20 décembre 2026 (n° 22 à 25 et 27 à 32). Préparée le 21 décembre 2026, avant toute partie à plus de 2 PC.

## 0. Ce qui manque avant de fixer une date

| Point | État au 21/12/2026 | Bloque |
|---|---|---|
| **Last Stand en ligne** | `--room=udp` et `--room=steam` lancent le **bac à sable** (`room_header`, `crates/sb_godot/src/room.rs`). Last Stand ne se lance qu'en local (F8, écran de lancement) | **Oui** : sans lui, pas de soirée Last Stand |
| Poses des coups, de la charge, de la parade, de l'accroche (tâches 18 et 19) | Pas faites | **Oui pour juger le jeu** : on ne parera pas un coup qu'on ne voit pas. Non pour juger le réseau |
| Steam à 2 PC | Essai de `docs/duel-a-la-main.md` jamais rapporté | Oui : palier A |
| Steam à plus de 2 PC | Jamais essayé | Paliers B et C |
| Bot de remplacement (tâche 25) | Pas fait : un départ finit la partie de tous | Non : toléré dans le prototype (Hugo, réponse 22) |
| Relecture de l'ADR 0016 par Tom (seuils, grille, désaccord : T6) | À faire | Oui : les seuils se fixent avant, pas après |

Si Last Stand en ligne tarde, une soirée « réseau seul » sur le bac à sable donne G1 à G9, pas les questions aux joueurs (ADR 0016, question Tom 3).

## 1. Préparation

Une semaine avant :

- [ ] 8 joueurs, 8 PC Windows, 8 comptes Steam différents. Prévoir 1 ou 2 remplaçants.
- [ ] Un meneur (lance, tient l'heure) et un scribe (remplit les tableaux du point 7). Le scribe ne joue pas, si possible.
- [ ] Un salon vocal. Il sert aussi à dire « là, ça a sauté » : le scribe note l'heure.
- [ ] Un seul commit pour tous, sur une branche gelée jusqu'à la fin de la soirée. Deux commits différents se désynchronisent.
- [ ] Sur chaque PC, étapes 1 à 5a de `docs/duel-a-la-main.md` (en remplaçant la branche), **avant** le jour même : la première compilation est longue.
- [ ] Chaque joueur envoie son identifiant Steam au meneur, en privé. Le meneur renvoie à tous le même fichier `ids.txt` (un identifiant par ligne). **Ce fichier est personnel : hors du dépôt, supprimé après la soirée.**

La veille, sur un seul PC (Git Bash) :

```bash
bash scripts/dev/room-local.sh --headless 8 target/repetition 3600
bash scripts/dev/playtest-reports.sh target/repetition/releve-slot*.txt
```

Attendu : 8 lignes, `running`, 3 600 pas, aucune désynchronisation.

Le jour même, sur chaque PC :

- [ ] `git log -1 --oneline` lu à voix haute : les mêmes 7 caractères partout.
- [ ] Câble réseau si possible ; noter câble ou wifi. Téléchargements, mises à jour et diffusions vidéo coupés.
- [ ] Une manette au moins sur deux : le jeu doit être aussi bon à la manette qu'au clavier-souris.

## 2. Lancer une partie

Dans PowerShell, depuis le dossier du dépôt, tous à moins de 30 secondes d'écart (la synchronisation abandonne après 30 s) :

```powershell
& $godot --path godot -- --room=steam --ids-file=C:\chemin\vers\ids.txt
```

Le relevé des compteurs s'écrit seul à la fin de la session. **F5 avant de quitter** écrit aussi le replay et son relevé, dans `%APPDATA%\Godot\app_userdata\Stickman Battle\replays`. Pendant la soirée, tout le monde appuie sur F5 à la fin de chaque partie : une manche finie laisse la session ouverte, et la fin de session n'arrive qu'au départ du premier joueur.

## 3. Paliers

On ne passe au suivant que si le précédent est bon. Un palier raté arrête la montée, pas la soirée : on relève, on note, on joue à moins.

| Palier | Qui | À faire | Bon si |
|---|---|---|---|
| A | 2 PC (Tom et Hugo) | Étape 5c de `docs/duel-a-la-main.md`, puis 3 manches entières | Aucune désynchronisation ; mêmes sommes ; relevés récupérés |
| B | 3 ou 4 PC | 3 manches entières | Idem, et chaque lancement sous 30 s |
| C | 8 PC | La soirée, point 4 | Point 6 |

A et B se font un autre jour que C.

## 4. Déroulé de la soirée à 8 (environ 2 h)

| Quand | Quoi | À noter |
|---|---|---|
| 0:00 | Commit lu à voix haute, commandes expliquées, 5 min de Last Stand local (F8) | Clavier ou manette, câble ou wifi |
| 0:15 | **Partie 1, échauffement** : lancement à 8 | Temps de synchronisation, essais ratés (G9). Ne compte pas pour les questions |
| 0:25 | **Parties 2 à 6** : une manche entière chacune, F5 à la fin | Heure et joueur de chaque « ça a sauté » ; toute pause ; toute désynchronisation (G7) |
| 1:10 | **Les questions**, chacun par écrit, **avant** d'en parler et avant de montrer un chiffre | Point 7 |
| 1:20 | **Partie 7, départ voulu** : un joueur désigné ferme le jeu en pleine manche | Ce que voient les 7 autres. Attendu : la partie finit pour tous et nomme le bon joueur |
| 1:30 | **Partie 8, départ d'un éliminé** : un joueur déjà éliminé ferme le jeu | Attendu : même fin pour tous (prototype) |
| 1:35 | Si le temps le permet : 2 manches de plus, avec le joueur au pire ping remplacé | Les relevés changent-ils ? |
| 1:50 | Récolte des fichiers, tableau, première lecture | Points 5 et 6 |

Une désynchronisation : tout le monde **F5 tout de suite**, on note le pas affiché, on garde les 8 replays, puis on relance.

## 5. Relevés à récolter

Par partie et par machine : le relevé `.txt` et le replay `.sbr`. Le relevé écrit par F5 porte le nom du replay, suivi de `counters.txt` ; celui de fin de session s'appelle `counters-slot<i>-<secondes>.txt`. Les ranger dans `docs/playtests/AAAA-MM-JJ-soiree-8/partie-N/`, renommés `releve-slot0.txt` à `releve-slot7.txt` (la ligne `local_slot` donne le numéro). Les relevés ne contiennent que des emplacements : ni nom, ni identifiant Steam. Les réponses aux questions se rangent par J1 à J8, sans nom.

```bash
bash scripts/dev/playtest-reports.sh docs/playtests/AAAA-MM-JJ-soiree-8/partie-2/releve-slot*.txt
```

| # | Grandeur | Colonne du tableau, ou à la main |
|---|---|---|
| G1 | Part d'appels en attente | `attente%` |
| G2 | Plus longue pause | `pause_ms` |
| G3 | Pauses signalées (1 s de silence d'un pair) | `pauses` |
| G4 | Pas rejoués, profondeur | `rejoués/s`, `prof.` |
| G5 | Pire ping | `ping_max` (« ? » : jamais mesuré) |
| G6 | Débit envoyé, sans en-têtes | `Kio/s` |
| G7 | Désynchronisations | À la main : partie, pas |
| G8 | Parties arrêtées par un départ | À la main : partie, pas, voulu ou subi |
| G9 | Lancements | À la main : secondes, essais ratés |
| G10 | Réponses aux questions | À la main |

Pour vérifier une partie : les replays des 8 machines passent `cargo run -p sb_replay --bin replay-check -- <fichier>` et donnent le même classement.

## 6. Juger

### Seuils

« Compté » : les parties 2 à 6. Un joueur à plus de 150 ms de ping n'est pas compté pour juger le lag, il est seulement averti (Hugo, réponse 25). Mais son retard fait attendre les 7 autres : sa partie est notée à part, pas mélangée aux autres.

| # | Seuil | Tient | Pèse pour le plan B | Repère en mémoire (21/12) |
|---|---|---|---|---|
| S1 | Désynchronisation | 0 | C'est un bogue : on corrige, on refait la soirée | 0 |
| S2 | Attente, par machine, tous pings sous 150 ms | 1 % au plus | plus de 5 % | « bon » 0 %, « moyen » 0,5 % (1,5 % au pire tirage), « mauvais » 14 % |
| S3 | Accrocs visibles (pause de 1 s ou plus) | 1 au plus par manche | plus de 1 par manche | aucune ; plus longue attente : « moyen » 0,2 s, « mauvais » 0,6 s |
| S4 | Ping | 150 ms au plus | — (périmètre de S2 et S3) | profils à environ 67, 133 et 233 ms |
| S5 | Joueurs qui citent du lag | 0 ou 1 sur 8, et personne ne dit « c'est du hasard » | **2 ou plus : pas jouable** | — |
| S6 | Coût d'un rollback complet | sous 2 ms | au-dessus | 13 µs en release, 0,15 ms en debug (la version de la soirée) |
| S7 | Débit envoyé par machine | 64 Kio/s au plus | Surveillance seulement | 43 à 57 Kio/s, sans en-têtes |
| S8 | Partie coupée par un départ subi | Tolérée dans le prototype | Toute coupure, une fois le bot écrit | Fin pour tous (test) |
| S9 | Lancement à 8 | Synchronisé sous 30 s | Pas de chiffre | — |

Les repères viennent de `group_measures.rs` et `rollback_cost.rs` : réseau simulé, un seul PC, entrées d'un pilote. Ils servent à comparer, pas à juger.

Entre 1 % et 5 % d'attente, S2 ne tranche pas : ce sont S3 et S5 qui parlent.

### Grille de décision

D'abord, la soirée est-elle valable ? Au moins 3 parties comptées à 8, les 8 relevés de chacune, et 8 réponses écrites. Sinon, on la refait : on ne décide pas dessus.

| Ce qu'on lit | Ce qu'on fait |
|---|---|
| S1 raté | Ni l'un ni l'autre. Les replays servent à trouver le bogue, puis nouvelle soirée |
| S2, S3 et S5 tiennent | **Rester en rollback.** Reste la question du départ : bot (tâche 25), donc copie corrigée de GGRS ou plan B |
| S5 raté, S2 et S3 tiennent | La gêne vient des corrections, pas des attentes. Lire `rejoués/s` des joueurs concernés ; d'abord le lissage à l'écran, puis un délai d'entrée de 3 images. Le plan B n'enlève pas ces corrections |
| S2 ou S3 raté, un seul joueur en cause | Refaire 2 manches sans lui. Si tout tient : le lien de ce joueur est le problème, et le rollback fait payer tout le groupe. Argument pour le plan B, pas une décision |
| S2 ou S3 raté, plusieurs joueurs en cause | D'abord d'autres réglages (Hugo, réponse 31) : prédiction plus longue ou délai de 3 images, puis une soirée courte. Encore raté : **plan B**, pour ce jeu seulement (Hugo, réponse 30) |
| S9 raté souvent | Le maillage de 28 liens ne se monte pas : argument direct pour l'étoile du plan B |

Hugo et Tom décident ensemble. La décision s'écrit dans `docs/decisions-jour.md` et dans l'ADR 0016.

## 7. Feuilles à remplir

### Parties

| Partie | Heure | Synchro (s) | Essais ratés | Fin (normale, départ, désynchro) | Pas | Pire attente % (place) | Pire pause ms (place) | Pire ping (place) | Pire débit Kio/s | Remarques |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 (échauffement) | | | | | | | | | | |
| 2 | | | | | | | | | | |
| 3 | | | | | | | | | | |
| 4 | | | | | | | | | | |
| 5 | | | | | | | | | | |
| 6 | | | | | | | | | | |
| 7 (départ voulu) | | | | | | | | | | |
| 8 (éliminé qui part) | | | | | | | | | | |

### Joueurs

| Place | Câble ou wifi | Clavier ou manette | Fun ? | Frustrant ? | On relance ? | As-tu senti du lag ? | A cité le lag de lui-même | A dit « c'est du hasard » |
|---|---|---|---|---|---|---|---|---|
| J1 | | | | | | | | |
| J2 | | | | | | | | |
| J3 | | | | | | | | |
| J4 | | | | | | | | |
| J5 | | | | | | | | |
| J6 | | | | | | | | |
| J7 | | | | | | | | |
| J8 | | | | | | | | |

Poser les questions dans cet ordre : celle sur le lag en dernier, pour ne pas la souffler.

### Verdict

| Seuil | Relevé | Tient ? |
|---|---|---|
| S1 | | |
| S2 | | |
| S3 | | |
| S4 | | |
| S5 | | |
| S7 | | |
| S8 | | |
| S9 | | |

Décision : … Date : … Hugo : … Tom : …

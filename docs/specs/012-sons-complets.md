# 012 — Sons complets : direction sonore, effets, musique, annonceur

> **Statut** : écrite le 21 décembre 2026 à la demande de Tom (« refais les sons complets […] sons de menu, musique […] aucun son qui ultra sature […] gère les gains […] timings ultra précis en combat »), qui vaut validation. Remplace les sons provisoires du 19/12 (PR 112 à 114). Branche `feat/012-sons-complets`, depuis `main`. Affichage et son seulement : aucune règle de jeu ne change.

## But

Le joueur entend une identité sonore propre au jeu, moderne et nette, cohérente du menu au combat : un son court et distinct par événement, une musique partout, une voix d'annonceur. Rien ne sature, les niveaux sont réglés une fois pour toutes, et le son d'un coup tombe sur l'image du coup.

Sources : GDD (« Direction artistique et lisibilité » ; « Retours d'action sans effets visuels », point 1 ; paquets 37 et 38 ; game feel, paquets 42 à 44) ; `docs/gdd/Etude game feel.pdf` (son de touche, ding, éclatement grave) ; réponses de Hugo du 20/12, n° 63 (tic, clac, tic grave, bzz ; musiques proposées par Claude, choisies par Hugo) et n° 67 (volumes général, musique, effets, annonceur) ; `art/elevenlabs/README.md` (règles déjà suivies).

## Direction sonore : « bâtons et encre »

Le jeu montre des traits sur un fond sombre ; le son reprend cette matière au lieu des bruitages d'arcade habituels (synthés saturés, explosions).

- **Combat** : du bois sec et de l'acier fin. Touche = claquement de bâton de bois très sec avec un choc grave court dessous ; parade = acier fin, aigu, une seule note claire ; ding = note de verre ou de cloche pure ; élimination = choc grave puis une poignée de baguettes qui se brisent et s'éparpillent (l'éclatement en traits).
- **Mouvement** : des gestes de pinceau et de tissu, très légers (souffle de trait, frottement de feutre), présents mais discrets (paquet 37).
- **Menus** : feutre et bois sur papier, notes de verre douces ; tic, clac, tic grave, bzz (n° 63), le bzz restant doux.
- **Musique** : percussions de bois et de mains (claves, wood-blocks, marimba), basse ronde et profonde, nappes de verre ; moderne, posée, jamais saturée. Une boucle pour les menus, une pour le combat, une couche de tension pour les 10 dernières secondes (paquet 38).
- **Annonceur** : voix nette et sobre, en français, anglais et espagnol.
- Interdit : 8-bit, saturation, explosions, queues de réverbération longues.

## Hors périmètre

- Licence commerciale : le plan gratuit d'ElevenLabs est non commercial. Ces sons restent provisoires et ne partent pas dans une version Steam (`art/elevenlabs/README.md`). Plan payant : décision de Tom.
- La musique par l'API musique d'ElevenLabs (réservée aux plans payants) : les boucles sont faites avec l'API d'effets sonores, en mode boucle.
- Sons de jeux qui n'existent pas encore (Parkour hors l'objectif, Last Stand, Flow). Last Stand : suite proposée (P) le 27/12/2026, `012-sons-last-stand.md`.
- Sons de marque cosmétiques (paquet 38) ; écran d'options des volumes (spec 008) : seuls les bus sont créés.

## Critères de réussite

1. **Catalogue** : `art/elevenlabs/prompts.json` décrit chaque son (famille, prompt, durée, niveau, variantes, boucle), avec la direction commune ; `generate.py` sait générer des boucles et des voix.
2. **Pas de saturation** : chaque fichier gardé a une crête vraie sous −1 dBFS ; aucun candidat saturé (plus de 5 % des échantillons actifs à moins de 6 dB de la crête **et** entassés contre elle) ou trop compressé (facteur de crête sous 8 dB) n'est gardé. *Amendé le 21/12 après la génération* : les sources MP3 de l'API débordent presque toutes au-delà de 0 dBFS (jusqu'à +4 dB) sans être écrêtées, ces niveaux se ramènent sans perte en flottants ; « échantillons à pleine échelle » ne distingue donc pas un son saturé d'un son propre. Un souffle a un facteur de crête naturel de 8 à 11 dB, d'où 8 au lieu de 9.
3. **Gains** : niveaux par famille réglés sur la sonie (filtre K de l'EBU R128 : la plus forte sur 100 ms pour un effet ou une voix, intégrée pour la musique) et bornés par la crête vraie ; aucun compresseur ni limiteur sur les fichiers. Chaque son de combat, même plafonné par sa crête, est au moins aussi fort que la cible de la partie et de l'annonceur ; puis mouvement, puis menus ; la musique est sous la cible la plus basse des effets (test `test_sons`). Le tableau des niveaux est dans le README.
4. **Timing** : l'attaque de chaque son de combat est à moins de 2 ms du début du fichier, et il atteint −6 dB de sa crête en 5 ms au plus (sauf les souffles : coup, plongeant) ; le son part au pas où l'événement est prédit (ADR 0011) ; plusieurs touches rapprochées ne se coupent pas entre elles (polyphonie). **Branchement codé le 21/12** (tâche 3) : polyphonie 4 (combat) et 8 (mouvement), latence de sortie 10 ms, aucun lecteur lié à `Engine.time_scale` ; les mesures d'attaque des fichiers sont celles de la tâche 2.
5. **Choix** : le choix entre candidats est fait sur des mesures (attaque, crête, sonie, facteur de crête, brillance, durée) et listé dans le README ; une page d'écoute permet à Tom et Hugo de le changer.
6. **Branchement** : chaque son a son déclencheur dans le jeu, sans doublon sous rollback (ADR 0011) ; bus Musique, Effets, Annonceur sous Master (n° 67) ; musique en boucle sans coupure, couche de tension dans les 10 dernières secondes d'une manche. **Codé le 21/12** (tâche 3) : tout sauf ce que le tableau « Sons et branchement » de `art/elevenlabs/README.md` marque « Non » (désarmé, décompte, objectif, joueur qui rejoint : pas d'état ou d'événement à brancher). **Plongeant branché le 25/12** (PR 161) : au Sabre, il est joué à la place de `coup` quand l'attaque est dessinée en plongeant (même règle que la pose) ; (P), Hugo doit l'écouter ; alternative : les deux sons ensemble, ou `coup` seul.
7. **Annonceur** : « Prêts ? », « Partez ! », « K.O. ! », « Mort subite ! », « Victoire ! », « Record ! » dans les trois langues ; la langue suit celle du jeu. **Codé le 21/12** (tâche 3), sauf « Record ! » : il n'y a pas de record sur `main`.

## Cas limites

- **Rollback** : un son déjà joué pour un pas annulé n'est pas rejoué ; un son prédit à tort n'est pas coupé net (ADR 0011).
- **Arrêt sur image** : le son de touche n'est ni ralenti ni coupé par l'arrêt sur image ni par le ralenti de 0,5 s.
- **Fichier absent** : le son produit par le code (ou le silence) le remplace, sans erreur.
- **Deux joueurs qui sautent au même pas** : deux sons, sans saturation (crête du mixage sous 0 dB avec 8 joueurs).
- **Musique entre deux écrans** : pas de redémarrage de la boucle des menus d'un écran à l'autre.

## Choix

Techniques, durables, qui ne sont pas dans un ADR (tâche 3, 21 décembre 2026) :

- **Bus** (`godot/default_bus_layout.tres`) : `Master`, puis `Musique`, `Effets`, `Annonceur` dessous (n° 67). Chaque lecteur est sur son bus. Les menus sont sur `Effets`. Master porte un limiteur dur à -0,5 dB, filet de sécurité pour 8 joueurs qui déclenchent tout ensemble : les niveaux des fichiers sont réglés pour qu'il n'agisse jamais en jeu normal.
- **Sidechain** : `Musique` porte un compresseur dont le sidechain est le bus `Effets` (ratio 2,5, attaque 0,5 ms, relâchement 150 ms, seuil -6 dB : au plus 3 dB de réduction pour un pic de combat à -1 dB). La musique s'efface sous les coups sans pomper.
- **Autoload `Musique`** (`godot/musique.gd`) : un nœud persistant, donc la boucle des menus survit au changement de scène et d'écran. Un lecteur par piste, une seule jouée à la fois, fondus de 0,5 s (menus, combat) et 0,25 s (tension), insensibles à `Engine.time_scale`. La tension commence à `round_steps_left` ≤ 600 en combat ou arrêt sur image, ou en mort subite ; la manche suivante (phase neutre) ramène le combat. Sans affichage, les pistes ne sont pas jouées (un flux lu à la sortie compte comme une fuite) : l'état (`current`, `starts`) reste exact pour les tests.
- **Effets en PCM** : `compress/mode=0` pour tous les `.wav` (réglé aussi dans `importer_defaults` de `project.godot`), pour qu'aucun décodage ne retarde l'attaque. Les `.import` sont versionnés.
- **Un lecteur par son** : une annonce ne coupe pas la précédente (« Prêts ? » dure plus que la phase neutre de 24 pas), une touche ne coupe pas un coup.
- **Victoire à la place de la fin de manche** : quand le match passe à `Over`, `victoire.wav` et « Victoire ! » remplacent `fin_de_manche.wav`, qui tombe au même pas.
- **Choc** : les deux combattants portent `clashed_at` ; `main.gd` ne joue qu'un son si l'un des deux le signale.
- **Pas de course** : contact de pied à l'âge 6, 18, 30... de la pose `Run` (quart et trois quarts du cycle de 24 pas du dessin), numéro de pas = `pose_since` + âge du contact.
- **Double saut et saut mural** ont leur propre son : le son de saut ne part plus que pour la pose `Jump`.

## Tests attendus

- Script : test des mesures (crête vraie, écrêtage, facteur de crête, attaque) sur des signaux synthétiques.
- Fichiers : un test qui relit chaque `.wav` de `godot/sons/` et vérifie crête, attaque, format (mono 16 bits 44,1 kHz pour les effets ; stéréo pour la musique), sonie dans la plage de sa famille.
- Godot : tests sans affichage qui comptent les sons joués par événement, sous rollback compris ; bus présents ; boucle de musique sans redémarrage entre écrans.
- `cargo test -p sb_sim` et `cargo test -p sb_net -p sb_replay` passent sans fichier figé modifié.

## Découpage

| # | Tâche | Agent | Dépend de | Taille (≤ 1/2 journée) | Vérification |
|---|---|---|---|---|---|
| 1 | Catalogue, mesures (sonie, crête vraie, écrêtage), boucles et voix dans `generate.py` | Claude (principal) | — | 1/4 j | 1, 2 |
| 2 | Génération, choix sur mesures, normalisation, page d'écoute | Claude (principal) | 1 | 1/4 j | 2 à 5 |
| 3 | Branchement : nouveaux déclencheurs, bus, musique, annonceur, polyphonie | `godot-dev` | 2 | 1/2 j | 4, 6, 7 |
| 4 | Relecture | `reviewer` | 3 | 1/4 j | tous |

## Questions pour Hugo

Réponses de Hugo du 21/12/2026 (relecture des 10 PR) :

1. **Direction « bâtons et encre »** : validée sur le papier. Hugo écoute les MP3 que Tom lui envoie (il n'a que son téléphone) avant de la confirmer à l'oreille.
2. **Musique** : les boucles générées suffisent pour le prototype.
3. **Annonceur** : la voix de Daniel sera jugée sur les MP3.

## Questions pour Tom

1. **Licence** (décision de Hugo et Tom, 21/12/2026) : on prend le plan Starter d'ElevenLabs (environ 5 $ par mois) pendant un mois, juste avant le Playtest Steam, et on régénère tout à ce moment-là, pour 30 € au plus. D'ici là, les sons restent ceux du plan gratuit, non commerciaux.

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
- Sons de jeux qui n'existent pas encore (Parkour hors l'objectif, Last Stand, Flow).
- Sons de marque cosmétiques (paquet 38) ; écran d'options des volumes (spec 008) : seuls les bus sont créés.

## Critères de réussite

1. **Catalogue** : `art/elevenlabs/prompts.json` décrit chaque son (famille, prompt, durée, niveau, variantes, boucle), avec la direction commune ; `generate.py` sait générer des boucles et des voix.
2. **Pas de saturation** : chaque fichier gardé a une crête vraie sous −1 dBFS ; aucun candidat écrêté dans la source (plus de 0,05 % d'échantillons à pleine échelle) ou trop compressé (facteur de crête sous 9 dB pour un effet, 8 dB pour la musique) n'est gardé.
3. **Gains** : niveaux par famille réglés sur la sonie (LUFS, EBU R128 sur la durée du son) et bornés par la crête : combat le plus fort, puis partie et annonceur, puis mouvement, puis menus ; musique sous les effets. Le tableau des niveaux est dans le README.
4. **Timing** : l'attaque de chaque son de combat est à moins de 2 ms du début du fichier, et il atteint −6 dB de sa crête en 5 ms au plus (sauf les souffles et la chute) ; le son part au pas où l'événement est prédit (ADR 0011) ; plusieurs touches rapprochées ne se coupent pas entre elles (polyphonie).
5. **Choix** : le choix entre candidats est fait sur des mesures (attaque, crête, sonie, facteur de crête, brillance, durée) et listé dans le README ; une page d'écoute permet à Tom et Hugo de le changer.
6. **Branchement** : chaque son a son déclencheur dans le jeu, sans doublon sous rollback (ADR 0011) ; bus Musique, Effets, Annonceur sous Master (n° 67) ; musique en boucle sans coupure, couche de tension dans les 10 dernières secondes d'une manche.
7. **Annonceur** : « Prêts ? », « Partez ! », « K.O. ! », « Mort subite ! », « Victoire ! », « Record ! » dans les trois langues ; la langue suit celle du jeu.

## Cas limites

- **Rollback** : un son déjà joué pour un pas annulé n'est pas rejoué ; un son prédit à tort n'est pas coupé net (ADR 0011).
- **Arrêt sur image** : le son de touche n'est ni ralenti ni coupé par l'arrêt sur image ni par le ralenti de 0,5 s.
- **Fichier absent** : le son produit par le code (ou le silence) le remplace, sans erreur.
- **Deux joueurs qui sautent au même pas** : deux sons, sans saturation (crête du mixage sous 0 dB avec 8 joueurs).
- **Musique entre deux écrans** : pas de redémarrage de la boucle des menus d'un écran à l'autre.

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

1. La direction « bâtons et encre » (bois sec, acier fin, pinceau, verre) te va-t-elle, ou préfères-tu un son plus classique d'arcade ?
2. Musique : les boucles générées suffisent-elles pour le prototype, ou faut-il les 3 ou 4 musiques libres de droits prévues (n° 63) ?
3. Annonceur : quelle voix (grave, neutre, énergique) ?

## Questions pour Tom

1. Passer au plan Starter d'ElevenLabs (licence commerciale, API musique) avant la sortie ? Par défaut : non, sons provisoires.
</content>
</invoke>
<invoke name="mcp__ccd_turn__update_plan">
<parameter name="advance">true
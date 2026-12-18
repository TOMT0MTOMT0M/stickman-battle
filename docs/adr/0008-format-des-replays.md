# 0008 — Format des replays (`sb_replay`)

- Statut : Proposé (écrit en autonomie le 18 décembre 2026, à valider par Tom)
- Date : 2026-12-18
- Décideurs : Tom (tech lead)

## Contexte

Le jalon 2 demande que les replays se rejouent à l'identique. Un replay, c'est le tirage et les entrées (CLAUDE.md) : la simulation déterministe refait le reste. Le replay de référence de la spec 001 existe déjà, en texte, dans les tests de `sb_sim` ; il sert de garde-fou au kit et se relit dans un diff. Les fantômes du jalon 5 et les fichiers joints aux classements Steam auront besoin d'un format compact, lisible par une crate à part. Le format doit être fixé avant d'écrire `sb_replay`.

## Décision

Un replay est un fichier binaire, écrit et lu à la main (aucune dépendance), entiers en petit-boutiste. Extension `.sbr`.

| Partie | Contenu |
|---|---|
| En-tête | Magie `SBRP` (4 octets), version du format (`u16`, 1), `SIM_VERSION` (`u32`), numéro du jeu (`u8`, 0 = bac à sable), nombre de joueurs (`u8`), graine (`u64`), longueur des options (`u16`) puis les options du jeu (bac à sable : 1 octet, le numéro de l'arène), nombre de pas (`u32`), intervalle des points de contrôle (`u16`) |
| Entrées | Suite de plages : durée en pas (`u16`, jamais 0), puis un `u16` par joueur, le format compact `StepInput::to_bits` (ADR 0006). La somme des durées est le nombre de pas |
| Sommes | Une somme de contrôle (`u64`, ADR 0002) tous les `intervalle` pas, puis celle du dernier pas si elle n'y est pas déjà |
| Fin | FNV-1a 64 bits de tous les octets précédents |

- **Rejouer** : créer le jeu d'après l'en-tête, avancer pas à pas avec les entrées, comparer chaque somme. Le résultat est soit « identique », soit le premier point de contrôle faux, avec le pas, la somme attendue et la somme obtenue.
- **Refus avant de rejouer**, chacun avec une erreur à lui, jamais une panique : magie ou version de format inconnue, `SIM_VERSION` différente de celle de la crate, jeu ou arène inconnus, nombre de joueurs hors de 1 à 8, bits d'entrée invalides, fichier tronqué ou trop long, somme de fin fausse.
- **Enregistrer** : un enregistreur reçoit, pour chaque pas, les entrées et la somme de l'état après ce pas. Sous rollback, on ne lui donne que les pas confirmés, une fois chacun.
- Intervalle par défaut : 60 pas, soit une somme par seconde. Une heure à 8 joueurs sans compression de plages ferait 3,5 Mo ; avec les plages, un replay réel est bien plus petit.
- `sb_replay` dépend de `sb_sim` seulement, et connaît la liste des jeux (numéro → création). `sb_net` et `sb_godot` peuvent en dépendre, jamais l'inverse.

Le replay de référence de `sb_sim` garde son format texte et son test. Un test de `sb_replay` le convertit et le rejoue : les deux formats doivent donner les mêmes sommes.

## Alternatives écartées

- **Réutiliser le format texte du replay de référence** : on perd un seul format et des fichiers lisibles dans un diff. Écartée, car il est environ dix fois plus gros, lent à lire, et sa place est dans les tests de `sb_sim`, qui ne peut pas dépendre de `sb_replay`.
- **`serde` + `bincode`** : on perd du code d'écriture et de lecture en moins. Écartée, car le format dépendrait de la version de deux crates, alors qu'un replay doit rester lisible des mois plus tard ; `bincode` 1 n'est plus maintenu.
- **Stocker des états complets à intervalles (pour sauter dans le temps)** : on perd l'avance rapide dans un long replay. Écartée, car l'état n'a pas de format d'octets stable, et rejouer 3 600 pas prend quelques millisecondes.
- **Une somme à chaque pas** : on perd la localisation d'un écart au pas près. Écartée pour la taille (8 octets par pas, plus que les entrées) ; l'outil de vérification peut rejouer deux fois pour trouver le pas exact.

## Conséquences

- Facile : un replay tient en quelques kilo-octets, se vérifie sans Godot, et le même fichier sert de fantôme au jalon 5.
- Difficile : un replay ne survit pas à un changement de `SIM_VERSION`. C'est voulu (ADR 0002) : il est refusé avec un message clair au lieu de diverger. Les records et fantômes devront être rejoués ou effacés à chaque changement de règle, à décider au jalon 5.
- Changer le format demande de monter sa version (`u16`) et de garder la lecture de l'ancienne, ou de le dire dans un ADR.
- Risque accepté : la somme de fin détecte une corruption, pas une triche. Un replay fabriqué à la main mais cohérent est accepté ; la validation des records est un sujet du jalon 5.

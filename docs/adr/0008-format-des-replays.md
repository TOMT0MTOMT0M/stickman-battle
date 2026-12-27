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
| En-tête | Magie `SBRP` (4 octets), version du format (`u16`, 1), `SIM_VERSION` (`u32`), numéro du jeu (`u8`, 0 = bac à sable, 1 = Sabre, 2 = Last Stand, 3 = Parkour, 4 = Hop), nombre de joueurs (`u8`), graine (`u64`), longueur des options (`u16`) puis les options du jeu (bac à sable : 1 octet, le numéro de l'arène ; Sabre et Last Stand : aucune sur l'arène plate, sinon 1 octet, le numéro de l'arène, voir l'ADR 0025 ; Parkour : 9 octets, voir l'ADR 0023 ; Hop : aucune), nombre de pas (`u32`), intervalle des points de contrôle (`u16`) |
| Entrées | Suite de plages : durée en pas (`u16`, jamais 0), puis un `u16` par joueur, le format compact `StepInput::to_bits` (ADR 0006). La somme des durées est le nombre de pas |
| Points de contrôle | Tous les `intervalle` pas, puis après le dernier pas s'il n'y est pas déjà : la somme de contrôle de l'état (`u64`, ADR 0002), puis l'empreinte des pas (`u64`), le FNV-1a 64 bits des sommes de chacun des pas depuis le point précédent, octets en petit-boutiste. C'est le calcul du replay de référence de la spec 001 |
| Fin | Empreinte du fichier : FNV-1a 64 bits de tous les octets précédents |

- **Rejouer** : créer le jeu d'après l'en-tête, avancer pas à pas avec les entrées, comparer chaque point de contrôle. Le résultat est soit « identique », soit le premier point faux, avec le pas, les valeurs attendues et obtenues. Grâce à l'empreinte des pas, chaque pas compte, même quand l'écart disparaît avant le point suivant.
- **Refus avant de rejouer**, chacun avec une erreur à lui, jamais une panique, contrôlés dans cet ordre. Structure : magie ou version de format inconnue, fichier tronqué ou trop long, plage de durée 0 ou qui dépasse le nombre de pas, somme des durées différente du nombre de pas, intervalle de 0. À l'intérieur de la structure, l'ordre est celui de la lecture du fichier : un intervalle de 0 est donc signalé avant une plage fautive, et un fichier tronqué avant des octets en trop. Le fichier n'écrit pas le nombre de plages : une plage plus longue à elle seule que le replay « dépasse », un cumul qui dépasse alors que chaque plage tient est une « somme différente », et un cumul trop court fait lire la suite comme d'autres plages, refusées sur leur structure. Puis empreinte du fichier fausse. Puis contenu : `SIM_VERSION` différente de celle de la crate, jeu inconnu, longueur d'options inattendue pour le jeu, arène inconnue, nombre de joueurs hors de 1 à 8, nombre de joueurs qui n'est pas celui du jeu, bits d'entrée invalides. Cette avant-dernière erreur, ajoutée avec le Sabre (spec 003, critère 10, jeu numéro 1 à 2 joueurs exactement), donne le jeu, le nombre attendu et le nombre lu.
- **Enregistrer** : un enregistreur reçoit, pour chaque pas, les entrées et la somme de l'état après ce pas. Sous rollback, on ne lui donne que les pas confirmés, une fois chacun.
- Intervalle par défaut : 60 pas, soit un point de contrôle par seconde, jamais 0. Une heure à 8 joueurs avec une plage par pas ferait 3,9 Mo ; les plages regroupent les pas identiques, un replay réel est bien plus petit.
- `sb_replay` dépend de `sb_sim` seulement, et connaît la liste des jeux (numéro → création). `sb_net` et `sb_godot` peuvent en dépendre, jamais l'inverse.

Le replay de référence de `sb_sim` garde son format texte et son test. `sb_replay` sait lire ce format texte. Un test le convertit en recopiant ses sommes et ses empreintes, puis le rejoue : les deux formats doivent donner les mêmes valeurs. Les replays figés de `sb_replay` s'ajoutent à la procédure de changement de `SIM_VERSION` (ADR 0002).

## Alternatives écartées

- **Réutiliser le format texte du replay de référence** : on perd un seul format et des fichiers lisibles dans un diff. Écartée, car il est environ dix fois plus gros, lent à lire, et sa place est dans les tests de `sb_sim`, qui ne peut pas dépendre de `sb_replay`.
- **`serde` + `bincode`** : on perd du code d'écriture et de lecture en moins. Écartée, car le format dépendrait de la version de deux crates, alors qu'un replay doit rester lisible des mois plus tard ; `bincode` 1 n'est plus maintenu.
- **Stocker des états complets à intervalles (pour sauter dans le temps)** : on perd l'avance rapide dans un long replay. Écartée, car l'état n'a pas de format d'octets stable, et rejouer 3 600 pas prend quelques millisecondes.
- **Une somme à chaque pas** : on perd la localisation d'un écart au pas près. Écartée pour la taille (8 octets par pas, plus que les entrées) ; l'empreinte des pas détecte l'écart, et un intervalle plus court le localise mieux.
- **Une somme par point de contrôle, sans empreinte des pas** : on perd 8 octets par point en moins. Écartée, car un écart passager entre deux points passerait inaperçu, ce que le replay de référence de la spec 001 évite déjà.

## Conséquences

- Facile : un replay tient en quelques kilo-octets, se vérifie sans Godot, et le même fichier sert de fantôme au jalon 5.
- Difficile : un replay ne survit pas à un changement de `SIM_VERSION`. C'est voulu (ADR 0002) : il est refusé avec un message clair au lieu de diverger. Les records et fantômes devront être rejoués ou effacés à chaque changement de règle, à décider au jalon 5.
- Changer le format demande de monter sa version (`u16`) et de garder la lecture de l'ancienne, ou de le dire dans un ADR.
- Risque accepté : l'empreinte du fichier détecte une corruption, pas une triche. Un replay fabriqué à la main mais cohérent est accepté ; la validation des records est un sujet du jalon 5.

# 0007 — Branchement de GGRS sur la simulation (`sb_net`)

- Statut : Proposé (écrit en autonomie le 18 décembre 2026, à valider par Tom)
- Date : 2026-12-18
- Décideurs : Tom (tech lead)

## Contexte

Le jalon 2 demande que le test de synchronisation GGRS passe sur le kit de mouvement. L'ADR 0002 fige `ggrs` en 0.13.0 et prévoit son ajout à ce jalon. L'ADR 0006 annonce déjà trois pièces à écrire dans `sb_net` : une entrée sérialisable autour du `u16` compact, un `InputPredictor` qui n'invente pas d'appui, et l'élargissement de la somme de contrôle. Il reste à fixer leurs formes avant le code. Rien ici ne concerne Steam ni le transport : c'est le jalon 3.

Lu dans le code de `ggrs` 0.13.0 le 18 décembre 2026 :

- `Config` demande `Input`, `InputPredictor`, `State: Clone` et `Address`.
- Une session rend des requêtes `SaveGameState { cell, frame }`, `LoadGameState { cell, frame }` et `AdvanceFrame { inputs }`, à exécuter dans l'ordre.
- `SyncTestSession` revient en arrière de `check_distance` images à chaque image, les rejoue, et compare les sommes des états sauvegardés. Elle exige `check_distance < max_prediction`. Toutes ses entrées sont locales et confirmées : **elle n'appelle jamais le prédicteur.**
- `InputPredictor::predict(previous) -> I` est une fonction sans état. Sans entrée précédente, GGRS prend `I::default()`.

## Décision

`sb_net` contient quatre pièces, génériques sur le contrat `MiniGame` (ADR 0006), sans rien savoir du bac à sable :

1. **`NetInput(u16)`** : le format compact de `StepInput::to_bits`, avec `serde`. `NetInput::default()` vaut 0, soit `StepInput::default()`. À la lecture, des bits refusés par `StepInput::from_bits` donnent l'entrée vide : toutes les machines reçoivent les mêmes bits et appliquent la même règle, donc elles restent synchronisées.
2. **`HeldPredictor`** : répète la dernière entrée en remettant à 0 les trois bits `pressed` (4, 6 et 8). Directions et `held` sont gardés.
3. **`SbConfig<G>`** : `Input = NetInput`, `InputPredictor = HeldPredictor`, `State = G` (le jeu entier, cloné), `Address = PeerId(u64)`. `PeerId` est provisoire : le jalon 3 dira si c'est l'identifiant Steam.
4. **`apply_requests(game, players, requests) -> Result<(), RollbackError>`** et sa variante observée `apply_requests_observed` (plus bas) : les seules fonctions qui exécutent les requêtes, toutes deux sur la même fonction interne. L'appelant donne le nombre de joueurs : le trait `MiniGame` ne l'expose pas, et il ne change pas.
   - Sauvegarde : clone du jeu, avec `checksum() as u128`. L'image GGRS `f` est l'état après `f` pas : la fonction vérifie `frame == game.step()`.
   - Chargement : le jeu est remplacé par le clone sauvegardé. Une cellule vide est une erreur, un état dont `step()` n'est pas l'image demandée aussi.
   - Avance : nombre d'entrées comparé à `players`, entrées converties, puis `game.advance`. Un joueur `Disconnected` reçoit l'entrée vide.
   - Toute incohérence rend une erreur, et le jeu redevient celui d'avant l'appel, même si des requêtes du même appel avaient déjà tourné. Prix : un clone de plus par appel qui avance sans avoir chargé, donc à chaque image sans rollback. Ce coût est mesuré avec le reste (spec 002, critère 13).
   - Toute incohérence rend une erreur. L'appelant arrête la partie, comme pour une panique (ADR 0002) : jamais de reprise sur un état douteux.
   - Variante avec observateur (précisée par l'ADR 0010 pour `take_confirmed`) : `apply_requests_observed(game, players, requests, observer)` fait exactement la même chose, et appelle `observer(pas, entrées, somme)` une fois par avance, dans l'ordre des requêtes, avec `game.step()` après l'avance, les entrées converties (une par joueur) et la somme de l'état après l'avance. L'observateur n'entend que les pas que le jeu garde : il est appelé une fois toutes les requêtes passées sans erreur. En cas d'erreur, le jeu redevient celui d'avant l'appel et l'observateur n'est pas appelé du tout.

Réglages : `max_prediction` de 8 images (défaut de GGRS, valeur de `docs/recherches-2026-12.md`). Le test de synchronisation tourne avec `check_distance` de 2 et de 7, et un délai d'entrée de 0 et de 2 images.

Comme `SyncTestSession` n'exerce pas le prédicteur, un second test, sans GGRS dans la boucle, prouve la correction après une prédiction fausse : avancer avec des entrées prédites, recharger, rejouer avec les vraies entrées, et retrouver les sommes d'une partie jouée d'une traite.

Dépendances ajoutées à `sb_net` seulement : `ggrs = "=0.13.0"` sans feature, et `serde` (déjà tiré par `ggrs`) avec `derive`. Les tests de `sb_net` ajoutent `bincode = "=1.3.3"`, la version que `ggrs` verrouille déjà : c'est le format dans lequel GGRS envoie les entrées, et un test vérifie que `NetInput` y fait toujours 2 octets. `sb_sim` reste sans dépendance. `steamworks` n'est pas ajoutée.

## Alternatives écartées

- **Sauvegarder une copie d'octets de l'état plutôt qu'un clone** : on perd une sauvegarde sans allocation et un format prêt pour l'envoi d'état. Écartée, car l'état fait environ 550 octets et le clone est déjà testé ; à reprendre si la mesure du coût (spec 002) le demande.
- **`PredictRepeatLast` fourni par GGRS** : on perd du code en moins. Écartée dans l'ADR 0006 : il inventerait un saut ou un dash à chaque image prédite.
- **Un prédicteur avec état (fréquence des appuis)** : on perd de meilleures prédictions possibles. Écartée, car `predict` n'a pas d'état dans GGRS 0.13.0 et rien ne le justifie avant une mesure en ligne.
- **Panique sur des bits d'entrée invalides** : on perd la détection bruyante d'un bogue de sérialisation. Écartée, car une machine distante pourrait alors arrêter la partie des autres.
- **Session P2P sur un faux réseau en mémoire dès ce jalon** : on perd la preuve que GGRS lui-même appelle bien le prédicteur. Écartée ici, car cette session dépend de l'horloge (synchronisation, délais) et ouvre le sujet du transport. C'est la première tâche du jalon 3.

## Conséquences

- Facile : tout mini-jeu qui suit le contrat `MiniGame` passe par le même test de synchronisation, sans code réseau à lui. Le jalon 3 n'ajoute qu'un transport.
- Difficile : chaque sauvegarde alloue (le `Vec` des joueurs). À 8 sauvegardes par image au pire, le coût est mesuré par un test, pas supposé.
- Limite connue : le test de synchronisation ne voit qu'un état mal sauvegardé ou un calcul qui dépend d'autre chose que l'état et les entrées. Il ne voit pas une différence entre deux machines : c'est le rôle des sommes figées rejouées sous Windows et Linux (ADR 0002).
- Risque accepté : la feature `sync-send` de GGRS reste coupée. Si le jalon 3 fait tourner la session dans un autre fil que celui de Godot, il faudra l'activer ; le jeu est déjà `Send + Sync`.
- Le son du dash refusé joué deux fois après une correction (risque noté dans l'ADR 0006) et le lissage des corrections restent ouverts : ils ne se voient qu'avec de vraies prédictions fausses, donc au jalon 3.

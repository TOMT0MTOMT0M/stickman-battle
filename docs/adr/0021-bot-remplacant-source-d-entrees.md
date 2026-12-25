# 0021 — Le bot remplaçant est une source d'entrées, et GGRS n'apprend pas le départ

- Statut : Accepté. Validé par le producteur à la place de Tom (25/12/2026), à relire par Hugo à son retour. Points (P) à confirmer par Hugo. Règle encore « à prouver » dans un essai : l'ordre des accusations (règle B, tâche 9).
- Date : 2026-12-21, complété le 2026-12-25 (point 4, relecture, puis corrections après relecture)
- Décideurs : Tom (tech lead) ; Hugo pour les règles du bot (spec 013). Le 25/12/2026, le producteur a validé cette décision à la place de Tom, et tranché les trois questions de la spec 013 (n° 1, 4 et 10). Tom lui a délégué cette validation et confirmé la délégation le même jour (relayé par le producteur) ; il n'a pas relu l'ADR lui-même.

## Contexte

Hugo a décidé qu'en groupe un bot reprend tout de suite le stickman d'un joueur parti (réponses 22 et 24 du 20/12). Toutes les machines doivent faire commencer le bot au même pas, sinon elles divergent.

GGRS 0.13.0 ne le garantit pas. Chaque machine coupe le joueur à la dernière image qu'elle a reçue, puis GGRS ramène tout le monde au minimum. Quand les machines n'ont pas reçu autant de pas, celles qui en ont au moins 2 de plus que la moins servie paniquent (`docs/specs/006-experience-deconnexion.md`). Il n'y a pas de serveur pour trancher.

Cette décision est venue d'une lecture du code. La tâche 1 de la spec 013 a ensuite exécuté le point 3 (voir « Vérification »).

## Décision

1. **Le bot est une fonction pure de l'état**, dans `sb_sim` : `MiniGame::bot_input(slot)`. `sb_net` l'appelle juste avant `advance` et donne le résultat au jeu comme une entrée ordinaire. Le contrat gagne aussi `is_active(slot)`. Les deux ont une valeur par défaut. Le jeu ne sait pas quels emplacements sont des bots.
2. **Les survivants s'accordent sur l'image de reprise** par un canal de groupe à eux, hors de GGRS : la dernière image du joueur parti reçue par **au moins un** survivant (le maximum), plus une. La décision porte cette image **et les entrées** qui y mènent : celui qui les avait peut partir juste après. Deux rapports qui se contredisent arrêtent la session pour tous, avec une erreur nommée.
3. **GGRS n'apprend jamais le départ.** L'enveloppe du socket lui fournit les entrées manquantes, puis un marqueur à la place du joueur parti. `apply_requests` traduit ce marqueur en `bot_input`. Le marqueur diffère toujours de ce que GGRS a prédit : `HeldPredictor::predict` de la dernière entrée retenue, ou l'entrée vide s'il n'y en a pas. Il en faut donc deux. L'enveloppe efface aussi tout signalement de déconnexion venu d'un pair (`disconnected`, `disconnect_requested`), sinon GGRS déconnecte et peut paniquer. Ni `disconnect_player` ni les délais de déconnexion de GGRS ne servent dans une partie à bot.

4. **Un joueur éliminé n'est plus attendu, sans accord** : chaque machine met des entrées vides à sa place, grâce à `is_active`. Tant que sa machine répond, ses accusés de réception restent les vrais ; ils ne sont fabriqués qu'après son départ, ou après 100 entrées sans accusé. Dans ce dernier cas il est **abandonné, donc parti** : il entre dans l'ensemble des partis comme un joueur muet, et personne n'attend plus son rapport. Mais il ne sort du compte des humains que quand son **départ est établi** : son `Leave` est reçu, ou il n'a envoyé aucun message pendant tout le délai de silence. L'abandon seul ne finit donc aucune manche et ne désigne aucun vainqueur. Quatre garde-fous vont avec (spec 013, choix 2, 3 et 6, ajoutés le 25 décembre 2026) :
   - sa machine finit d'elle-même, avec une erreur nommée, avant que la file de GGRS ne déborde chez elle (écart de 112 images, sous la limite de 128) ;
   - un rapport ne porte que des entrées réellement reçues, jamais les entrées vides mises à sa place ;
   - chaque machine répète son dernier accusé tous les 4 passages de l'enveloppe, car GGRS ne décode que contre ses 16 dernières images reçues ;
   - quand un seul lien est coupé dans les deux sens, un éliminé cède toujours à un joueur en jeu. Une exception est acceptée : si le lien tombe avant que l'un ou l'autre ait confirmé l'élimination, le joueur en jeu peut être remplacé. Et quand un seul sens est coupé, c'est celui qu'on n'entend plus qui sort, quel que soit son emplacement.

Le duel garde son comportement (ADR 0010) : l'arrêt après 60 s, sans bot. Ce n'est pas encore le forfait que demande la fiche du duel (p. 6) ; il est hors de cette décision.

## Vérification (21 décembre 2026)

L'expérience `crates/sb_net/tests/injection_experiment.rs` exécute les points 3 et 4 sur GGRS 0.13.0, à 3, 5 et 8 joueurs, **en mémoire et avec un arbitre fiable joué par le test**. Les survivants ont les mêmes sommes entre eux et que la partie rejouée d'une traite, sans panique ni pas confirmé rejoué. Chaque règle écrite à cette date a un témoin qui échoue sans elle ; les garde-fous ajoutés au point 4 le 25 décembre n'en avaient pas encore. Depuis, la tâche 1b a exécuté la garde de file et l'accusé répété (à 4 passages, sans perte), avec témoins. La tâche 1c a exécuté les entrées réelles dans les rapports et l'abandon qui entre dans les partis, avec témoins, à 3, 5 et 8 joueurs ; ses preuves finales restent à rejouer (spec 013, « Tâche 1c : résultat »). L'ordre des accusations n'a pas été exécuté.

**Pas prouvé** : la négociation du point 2 entre machines, `Session`, UDP, Steam, de vraies machines, et le bot de Last Stand. Ces points restent à prouver par les tâches de la spec 013. Détail et limites : spec 013, « Tâche 1 : résultat ».

L'expérience a aussi montré qu'**une désynchronisation annoncée avec un joueur parti doit être ignorée** : il a pu confirmer des pas avec des entrées que personne d'autre n'a.

## Relecture du 25 décembre 2026

Lecture seule, rien n'a été lancé.

- La tâche 1 est faite et fusionnée (PR 140, contenue dans la PR 143). La CI lance l'essai sous Windows et Linux, en debug (`cargo test --locked --workspace`) et en release (`cargo test --locked -p sb_net -p sb_replay --release`). Aucun cas de l'essai n'est `#[ignore]` ; en debug, à 8 joueurs, un cas sur trois des séries longues seulement. Elle est verte sur la PR 143 et sur `main`.
- Les limites de GGRS 0.13.0 sur lesquelles repose le point 4 ont été relues dans son code : 128 entrées sans accusé (`PENDING_OUTPUT_SIZE`), 128 entrées en file (`INPUT_QUEUE_LENGTH`, avec un `assert!` qui panique), 16 images de référence au décodage (`2 * max_prediction`).
- Les règles manquantes de l'éliminé encore connecté sont écrites (point 4). **Elles viennent de cette lecture et n'avaient pas été exécutées à cette date.** Depuis : la garde de file et l'accusé répété, par la tâche 1b ; les entrées réelles et l'abandon, par la tâche 1c ; pas l'ordre des accusations (règle B, tâche 9).
- Seconde passe, le même jour, après relecture : le départ établi, la coupure à sens unique, la fenêtre de l'élimination, et la tâche 7b de la spec 013 (réception d'`Excluded`). Lu, non exécuté. Les deux PDF de Hugo ont été lus (fiches p. 6 et 7 ; GDD p. 3, 4, 20 et 26).

- Le filtre de `QualityReply` n'est pas dans cette décision : il est sorti de la spec 013, vers la spec 014. `dir-reseau` a montré la panique en duel (leur mesure) ; elle ne dépend pas du bot.

**Ce qui peut faire revoir la décision, bien qu'elle soit acceptée** : les tâches 1b et 1c de la spec 013 ont exécuté les règles du point 4 dans l'essai, sauf l'ordre des accusations (tâche 9), et n'en ont renversé aucune. Si la règle B échoue, corriger le point 4. La décision sera revue si la tranche verticale (3b) ou le premier essai Steam (8b) échoue.

## Alternatives écartées

- **Bot dans l'état et dans `advance`.** On perd un bot avec mémoire et un replay qui montre la reprise. Il coûterait un champ d'état, une information réseau dans la simulation, une montée de `SIM_VERSION`, et des replays cassés à chaque réglage du bot.
- **Bot joué par une seule machine.** On perd la tolérance à deux versions différentes du bot. Il faudrait élire cette machine et gérer son propre départ.
- **Copie corrigée de GGRS** (option 1 de l'ADR 0016). On perd un traitement sans message fabriqué. C'est une dépendance à maintenir, et l'accord sur l'image reste à écrire. C'était le repli si la tâche 1 échouait ; il redevient utile si la négociation ou `Session` montrent un défaut de l'injection.
- **Hôte qui décide** (plan B de l'ADR 0016). On perd une règle plus simple à raisonner. Tout le réseau change, et le départ de l'hôte devient le cas difficile.
- **Garder le minimum de GGRS.** Il oblige à revenir sur des pas confirmés : c'est la panique actuelle.
- **Abandon local d'un éliminé, sans l'ajouter aux partis** (point 4). On perd deux éliminés qui gardent le spectacle quand seul leur lien mutuel est coupé. Mais la machine qui abandonne jette les rapports de l'abandonné : elle ne pourrait plus décider d'aucun départ en l'attendant. Et un éliminé servi par une partie des machines fait paniquer GGRS chez lui.
- **Renvoyer nous-mêmes nos entrées à l'éliminé, au-delà des 128 de GGRS** (point 4). On perd un éliminé qui tient 3 s sans répondre, comme un joueur en jeu, au lieu de 1,67 s. Il faudrait un chemin de messages fabriqués de plus, à prouver dans l'essai. Écarté par le producteur à la place de Tom (spec 013, n° 10).
- **Laisser le pont attraper la panique de GGRS chez l'éliminé** (ADR 0002 et 0011), au lieu d'une garde de file. On perd une enveloppe plus simple, sans calcul d'écart. Mais l'erreur n'est plus nommée, et la spec 013 exclut toute panique (critère 12).

## Conséquences

- `SIM_VERSION`, les fichiers figés, le format des replays et la taille de l'état ne changent pas. Un replay garde les entrées jouées par le bot et reste juste après un réglage du bot.
- Le canal de groupe pourra porter le vote de pause.
- Un joueur éliminé cesse d'être attendu, sauf pendant une négociation, où son rapport compte encore tant qu'il n'est pas abandonné. Sa machine doit rattraper son retard. Elle perd le spectacle après 100 images (1,67 s) sans répondre à un joueur en jeu, même si un seul lien est en cause ; un joueur en jeu, lui, n'est remplacé qu'après 3 s. Elle le perd aussi si elle se fige deux fois plus d'une seconde coup sur coup.
- Sur un lien coupé, celui qui doit céder attend 30 ou 60 images avant d'accuser. Le jeu peut rester figé 0,5 s de plus qu'après le seul délai de silence, ou 1 s s'il ne reste aucun survivant en jeu (spec 013, critère 4 bis).
- Les règles de fin faute d'humains sont prises par le producteur (P), à confirmer par Hugo à son retour (spec 013, n° 2, 3, 4, 10 et 13) : chacune tient dans une fonction ou une constante à part. Deux spectateurs dont le lien mutuel tombe sortent tous les deux ; s'ils étaient les seuls autres humains, la manche du dernier joueur s'arrête.
- **Le dernier départ** (P, producteur ; écart avec la réponse n° 26 de Hugo ; n° 10 pour Hugo). Quand on passe de 2 humains à 1, seul ce dernier départ établi compte. Par `Leave` : le joueur restant gagne. Par silence, sans avoir quitté : « Connexion perdue », sans vainqueur ni classement. Raison : on ne peut pas savoir lequel des deux est en panne. Alternative : la victoire au joueur restant dans les deux cas.
- À la fin d'une manche, une machine retient son résultat tant qu'aucun autre humain n'a accusé ses entrées jusqu'au pas de fin : sans cela, un joueur coupé dans un seul sens annoncerait un autre vainqueur que les autres.
- `is_active` de Last Stand est faux pour tous dès la fin de la manche. La session distingue donc « éliminé confirmé » et « manche finie » par `ranking()` : après la fin, l'abandon à 100 et `Excluded` jouent encore, mais le classement sorti est acquis. Cas accepté : un vainqueur figé plus de 1,67 s avant d'avoir confirmé la fin finit exclu, sans voir le classement. Alternative écartée : `is_active` vrai après la fin pour ceux encore en jeu. Elle supprimerait ce cas accepté ; elle coûterait un contrat moins simple, et 3 s d'attente sur une scène finie quand un vainqueur part après la fin (le bot inutile s'évite par une condition). Le coût est faible ; choix du producteur (P), qui se change dans un terme de `is_active`. Lu dans le code, non exécuté (spec 013, choix 6).
- Sens unique et jeu figé par un autre départ : un éliminé qui n'entend plus un joueur en jeu peut le faire sortir. Accepté (spec 013, cas limites).
- `sb_net` ne lit plus seulement la forme privée des messages de GGRS 0.13.0, il en fabrique. Toute montée de GGRS doit repasser l'expérience de la tâche 1.
- Deux versions du jeu dont le bot diffère se désynchronisent dès qu'un bot joue. La détection arrête la partie ; il faudra exiger la même version à l'entrée du lobby.
- Un groupe coupé en deux moitiés donne deux parties et deux résultats. Accepté dans le prototype, à revoir avant un classement en ligne.
- Un joueur remplacé ne peut pas revenir dans le jeu en cours : il faudrait un format d'octets de l'état, absent (ADR 0007). **C'est un écart avec le GDD**, p. 3 : « les autres choisissent de faire une pause jusqu'à son retour ou de continuer sans lui ». La fiche p. 7 dit seulement que le bot joue « jusqu'à la fin du jeu ». À confirmer par Hugo (spec 013, question 7).
- Le bot n'est là que « le temps du jeu » (GDD p. 3) : il joue aussi les manches suivantes du même jeu (fiche p. 7 ; GDD p. 20). Ce que devient l'emplacement au jeu suivant n'est pas décidé. Si le jeu suivant ouvre une nouvelle session, un retour à ce moment ne demande pas ce format.

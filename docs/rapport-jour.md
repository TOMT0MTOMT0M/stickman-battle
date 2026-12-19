# Rapport du jour, samedi 19 décembre 2026 (jalon 4 sans Hugo, pistes techniques des jalons 5 et 6)

**Jalon 4 (« Groupe à 8 », spec 006) : pas fini.** Tout ce qui ne dépend pas de Hugo est dans `main` : le réseau de 2 à 8 joueurs, la déconnexion à N (option 3 de Tom), le lancement d'un groupe, le relevé des compteurs, les mesures à 8, les ADR du Roi et du plan B. **Aucune règle du Roi de la plateforme n'est codée** : pas une seule ne tient avec les seules valeurs de la fiche.

**Jalon 5 (« Parkour et records », spec 007) : préparé par exception de Tom.** La spec est fusionnée avec le statut « pas encore validée ». Sa piste technique (6 tâches dans `sb_replay`) est faite. Rien de ce qui touche aux règles, au classement ou à ce que voit le joueur n'est commencé.

**Jalon 6 (menus, spec 008) : commencé l'après-midi, sur décision de Tom.** La spec est fusionnée avec le statut « pas encore validée », l'ADR 0018 est « Proposé ». Le squelette des menus est dans `main`, derrière l'argument `--menu` : écran titre et menu principal d'après les maquettes 09 et 10, écran de lancement provisoire, manette et barre d'aide, menu de partie, retour au menu. Sans `--menu`, le jeu démarre comme avant. Les lobbies à code ne sont pas commencés (spec à part, réseau et Steam).

Quatre réserves :

- **Rien n'a été vu en mouvement ni joué à la main aujourd'hui.** Le seul essai « réel » est un lancement de 8 instances sans fenêtre sur ce PC (voir plus bas). Les menus n'ont été vus que sur des captures fixes.
- **Rien n'a jamais été joué à plus de 2 PC.** Le groupe à 3 ou plus n'existe qu'en tests et sur la boucle locale d'un seul PC.
- **Relecture allégée** (« mode radin ») : une seule relecture Sonnet par PR, pas de second passage après correction. La preuve est la CI (Windows et Linux, verte sur chaque PR fusionnée).
- **Le jeu de groupe est le bac à sable**, pas le Roi : toutes les mesures et tous les essais à 8 portent sur un jeu sans élimination ni coup.

Aucune version de crate ni de Godot montée. Aucun ADR accepté modifié (les ADR 0014 à 0017 sont « Proposé »). Kit de mouvement et zone de coup (110 px, 3 pas) inchangés, `SIM_VERSION` toujours 3. CI non modifiée, aucun force-push. PR 42 et 47 non touchées. Steam : aucun identifiant réel dans le dépôt. Un seul changement Rust pour les menus (`InputReader.set_suspended`, PR 103), sans effet quand aucun menu n'est ouvert. Le dossier de test n'a pas été refait (décision de Tom : quand Hugo le voudra).

## PR fusionnées aujourd'hui (session de jour)

Toutes ont leur ligne dans `docs/a-relire-hugo.md`.

| PR | Sujet | Spec |
|---|---|---|
| 77 | Lectures par pair, progression de la synchronisation, compteurs (déjà fusionnée à l'ouverture de la session) | 006, tâche 8 |
| 78 | ADR 0015 (Proposé) : le Roi dans `sb_sim`, ce que la fiche fixe et ce qui attend Hugo | 006, tâche 10 |
| 79 | Mesures à 8 sur le bac à sable (fenêtre pleine, rollbacks, débit) | 006, tâche 23 |
| 80 | Déconnexion à N : fin pour le groupe, bon joueur nommé, délai de synchronisation de 30 s | 006, tâche 7 |
| 81 | ADR 0016 (Proposé) : plan B réseau, seuils de bascule en hypothèses | 006, tâche 24 |
| 82 | Lancement d'un groupe à N (UDP local, liste d'identifiants Steam), écran de synchronisation, ping par joueur, textes de groupe | 006, tâche 20 (partie sans Roi) |
| 83 | Spec 007, pas encore validée | jalon 5 |
| 84 | Relevé des compteurs écrit par le pont, test Godot à 8 hôtes, script d'essai à 8, relevés de l'essai | 006, tâche 22 |
| 85 | Un test qui dépendait de l'horloge réelle n'affirme plus ce détail | 006, tâche 6 |
| 86 | ADR 0017 (Proposé) : fantôme et vérification des replays | 007, tâche 1 |
| 87 | `Replay::peek`, limites, liste unique des refus et leurs textes | 007, tâche 2 |
| 88 | Lecture d'un replay comme fantôme (`Ghost`) | 007, tâche 3 |
| 89 | Groupe : « déconnecté » au lieu d'un écran d'erreur quand un pair signale le départ en premier | 006, suite de la tâche 7 |
| 90 | Rejeu de vérification d'un record (`verify_replay`) | 007, tâche 4 |
| 91 | Outil `record-verify` | 007, tâche 5 |
| 92 | Non-régression et mesure de coût | 007, tâche 6 |
| 93 | Rapport du jour (première version) | — |
| 94 | Spec 008, pas encore validée | jalon 6 |
| 95 | ADR 0018 (Proposé) : écrans, pile, thème, catalogue de textes | 008, tâche 1 |
| 96 | Thème des menus, construit par script avec sept couleurs existantes | 008, tâche 3 |
| 97 | Pile d'écrans, racine des menus, argument `--menu` | 008, tâche 2 |
| 98 | Catalogue de textes en français, marque « PROVISOIRE » | 008, tâche 4 |
| 99 | Écran titre et menu principal d'après les maquettes 09 et 10 | 008, piste design avancée sur maquettes validées |
| 100 | Code de lancement partagé entre le menu et la ligne de commande ; écran de lancement provisoire | 008, tâche 6 |
| 101 | Écrans de saisie provisoires : duel Steam, groupe UDP local, groupe Steam | 008, tâche 7 |
| 102 | Manette dans les menus (A valide, B revient), dernier périphérique, barre d'aide | 008, tâche 5 |
| 103 | Menu de partie (Échap ou Start), entrées du jeu coupées sous un menu | 008, tâche 8 |
| 104 | Retour au menu, fin de partie, relance dans le même processus | 008, tâche 9 |
| 105 | Outil de captures et 29 captures dans `docs/menus/` | 008, tâche 11 |

## PR ouvertes

- **42** (kits d'animation) et **47** (changements de méthode) : non touchées, à ta décision.
- Aucune autre. Aucune tâche n'a échoué trois fois.

## Décisions prises (détail dans `docs/decisions-jour.md`)

- **Option 3 de Tom, appliquée** : à 3 joueurs ou plus, une déconnexion finit la session pour tout le groupe ; chaque joueur voit « déconnecté » avec le joueur nommé (J1 à J8). La politique « continuer » n'est pas codée (GGRS 0.13.0 panique chez les survivants). Noté dans l'ADR 0014 (toujours Proposé).
- **Délai maximal de synchronisation : 30 s** pour un groupe (critère 26), absent au duel. Le délai de déconnexion de groupe reste à 60 s : la question H10 n'est pas tranchée.
- **Le joueur attendu** après un blocage est lu dans les accusés de réception de GGRS, et non plus « le premier pair ».
- **Aucun choix (P) pris à la place de Hugo** cette fois.
- **Menus : choix de départ écrits en tête de la spec 008**, tous réversibles : le menu ne s'ouvre qu'avec `--menu` ; police de repli de Godot, aucun fichier de police ajouté ; interface dans une zone 16:9 ; français seulement ; CI non modifiée, tests de menus lancés à la main.
- **Après une panique**, l'écran d'erreur reste seul, sans retour au menu ni nouvelle partie (spec 008, critère 32). **Après une désynchronisation ou une erreur de session**, une invite « retour au menu » s'ajoute à l'écran d'erreur : c'est un écart avec l'ADR 0018, à confirmer par Tom.
- **`interrupted` n'ouvre aucun écran** : l'autre joueur peut revenir.
- Choix techniques de ma main, à valider : textes de groupe à partir de 3 joueurs (une salle à 2 garde les textes du duel, donc « forfait ») ; UDP de groupe limité à la boucle locale ; refus des identifiants Steam en double avant d'ouvrir Steam ; dans `record-verify`, un jeu est affiché par son numéro quand le format refuse le fichier, et une panique de la simulation sort en code 2.

## Ce que les tests et les mesures disent

- **Mesures à 8, en mémoire, bac à sable** (un seul PC) : bon réseau 0 % d'appels bloqués fenêtre pleine, 43 ko/s par joueur ; moyen 0,4 %, 51 ko/s ; mauvais 15 à 17 % (surestimé par le montage), 58 ko/s. Un rollback à 8 coûte 11 µs, un pas 1,5 µs. Ces chiffres ne disent rien du Roi.
- **Fantôme et vérification** (un seul PC, release) : vérifier 2 700 pas à 8 joueurs prend 3 à 4 ms. Aucune limite n'en est tirée.
- **Un replay falsifié de façon cohérente est accepté** par la vérification, et un test le dit : le rejeu prouve qu'une partie est rejouable, pas qu'un humain l'a jouée.

- **Bilan des menus (spec 008, tâche 12), sur `main` après la PR 105, un seul PC** : `cargo test -p sb_sim -p sb_net -p sb_replay` : 698 tests passés, 0 échec ; `godot-smoke.sh` inchangé : code 0 ; les huit tests `godot/tests/menu_*_test.gd` : code 0, aucune ligne `WARNING` ; aucune ligne `ERROR` sauf les deux attendues de `menu_return_test.gd` (la panique provoquée) ; lancement réel avec `--menu` : aucune ligne `ERROR` ni `WARNING`. **Pas mesuré** : le temps entre le démarrage et le premier focus (critère 36). **Pas fait comme tâche à part** : le parcours complet de tous les écrans à la manette, au clavier et à la souris (tâche 10) ; `menu_input_test.gd` le fait pour titre, menu principal et lancement, pas pour la souris ni pour tous les écrans.

## Essai sur ce PC : 8 instances en UDP sur la boucle locale

Lancé par `scripts/dev/room-local.sh`, sans fenêtre, 3 600 pas (60 s). Relevés dans `docs/playtests/2026-12-19-essai-8-local/`.

**Vu** : les 8 instances se synchronisent, arrivent à 3 600 pas confirmés et s'arrêtent seules en 62 s ; aucun rollback (aucune entrée de joueur) ; une instance a eu 4 appels bloqués (68 ms au plus) ; ping de 7 à 14 ms ; environ 38 ko/s envoyés par instance ; aucun identifiant ni adresse dans les relevés.

**Pas vu** : quoi que ce soit à l'écran ; une entrée de joueur, donc un rollback ; une déconnexion provoquée ; F5 et F6 en groupe ; une fenêtre fermée en cours de partie ; Steam ; plus d'un PC.

## Ce qui n'a jamais été vu en mouvement

- Tout l'affichage de groupe : écran de synchronisation (qui est prêt, qui manque), ping par joueur, textes « déconnecté » avec le joueur nommé, message d'erreur de groupe, attente de 30 s.
- Le fantôme : il n'est branché à aucun affichage (piste design de la spec 007).
- **Les menus** : vus seulement en captures fixes (`docs/menus/`, 29 images). Jamais parcourus à la main, **jamais avec une vraie manette** (événements injectés seulement), jamais avec Steam. Le menu de partie et l'invite de fin n'ont pas été capturés par-dessus une vraie partie finie.
- Tout ce que listait le rapport précédent sur le Sabre (parade, étourdi, touches sur une vraie manette, tenue du sabre, duel Steam avec les règles de la version 3) : rien n'a été rejoué. Le dossier de test n'a toujours pas été refait.

## Ce qui n'a jamais été joué à plus de 2 PC

- Un groupe de 3 à 8 par Steam : le socket pour N − 1 pairs et la liste d'identifiants ne sont prouvés que par la compilation et des tests sans Steam.
- Une déconnexion dans un vrai groupe. En particulier le correctif de la PR 89 : son branchement n'est couvert par aucun test de la suite (il dépend de l'horloge de GGRS) ; il a été vu une fois dans un essai local.
- Le délai de 30 s, le joueur accusé après un blocage, le débit et les rollbacks sous une vraie latence à 8.

## Défauts et trouvailles à connaître

1. **GGRS 0.13.0 panique** (« must load frame in the past ») chez une machine restée sans appel plus longtemps que le délai de déconnexion au moment d'un départ (processus gelé, mise en veille). Le pont attrape la panique : pas de crash, mais un écran d'échec. Hors de portée de notre code sans copie corrigée de GGRS.
2. **Test instable corrigé** (PR 85) : un test de l'expérience de déconnexion a échoué une fois sur la CI Windows, pour une raison d'horloge réelle. Deux autres tests du même fichier utilisent encore l'horloge de GGRS.
3. **Tests Godot de groupe hors CI** : `room_udp_test.gd` (3 hôtes) et `room_udp_8_test.gd` (8 hôtes) ne sont lancés qu'à la main ; je n'ai pas modifié la CI (question T4).
4. **Remarques de relecture non corrigées**, notées dans les PR 88, 91 et 92 : `rewind` du fantôme non gardé contre un jeu qui viole le contrat ; nom de fichier affiché sans filtrage par `record-verify` ; deux tests de garde fragiles.

5. **Menus** : les tests de menus ne sont pas dans la CI ; les états `disconnected`, `desynchronized` et `failed` du retour au menu ne sont couverts que par un faux objet ; ouvrir Steam, le fermer puis le rouvrir dans le même processus (afficher son identifiant puis lancer) n'est pas démontré ; `playback_test.gd` a bloqué une fois et échoué une fois quand plusieurs Godot tournaient en même temps sur ce PC, et passe seul.
6. **Menus, remarques de relecture non corrigées**, notées dans les PR 96 à 105 : sur les écrans de saisie la barre d'aide dit « A COLLER » alors que A valide sur un bouton ; à côté de l'invite de retour, l'écran d'erreur dit encore « Relancez le jeu. » ; coller à la manette avec un presse-papiers vide vide le champ ; un stick tenu pendant un menu revient au premier mouvement sans nouvel appui ; le nom « SKILLSTICK » est provisoire (marque à vérifier).

## Questions ouvertes pour Hugo

**Tout est rassemblé dans un PDF** de 104 questions en langage clair, avec maquettes et captures (`target/questions-hugo/questions-hugo.pdf`, hors dépôt, à lui donner par Tom). Les listes ci-dessous en sont l'origine.

**Bloquantes pour le Roi (aucune règle codée tant qu'elles restent ouvertes)** : les 14 questions de la spec 006 (`docs/specs/006-groupe-a-8.md`) : points et égalités (H1), kit du Roi (H2), rétrécissement 10 ou 15 s (H3), sens de « vers l'extérieur » (H4), zone et direction des coups (H5), coup chargé (H6), parade (H7), accroche au rebord (H8), contrôle en l'air après projection (H9), déconnexion à 8 (H10), manches (H11), cadre et éliminés (H12), seuils du « lag gênant » (H13), départs (H14).

**Dix trous de la fiche relevés par l'ADR 0015**, en plus :

1. Formule et orientation des places de départ.
2. Quel bouton pour la parade au Roi.
3. Ce que veut dire une vitesse « imposée » par une projection (remplace ou s'ajoute).
4. La ligne « coup normal » et la ligne « projection » de la fiche donnent-elles la même chose ?
5. Le « coup vers le bas en l'air » : existe-t-il au sol ?
6. Les « 3 s avant la chute » : de quoi parle-t-on exactement ?
7. Épaisseur de la plateforme (16 px) et hauteur de son dessus (560 px) : valeurs de la spec, pas de la fiche.
8. Peut-on s'accrocher sous la plateforme ?
9. La spec 006 se contredit sur un choix (P) : lequel vaut ?
10. Coyote time quand le sol disparaît sous un joueur au rétrécissement.

**Plan B réseau (ADR 0016)** : 10 questions, dont les seuils S1 à S9 qui ne sont que des hypothèses.

**Jalon 5 (spec 007)** : 18 questions, dont les dessins des 3 parcours, l'arrivée (ligne ou zone), la relance en solo, les médailles, quel fantôme et de quelle couleur, les tableaux Steam montrés, le versus (jalon 5 ou 6).

**Menus (spec 008)** : 19 questions, dont la liste des écrans (maquettes ou carte des écrans), l'écran titre, le contenu du menu de partie, la fin de partie hors soirée, l'apparence de la sélection, les icônes de touches, le drapeau de langue, les entrées sans contenu, le nom du jeu, et les 38 libellés provisoires.

**Toujours en attente** : la fiche du Sabre et le guide de style à mettre à jour ; la relecture de `docs/a-relire-hugo.md` (PR 78 à 105 ajoutées aujourd'hui).

## Questions ouvertes pour Tom

1. **Valider ou corriger la spec 007** : la piste design ne part pas sans cela.
2. **Accepter ou corriger les ADR « Proposé »** : 0014 (avec ses notes), 0015, 0016, 0017, et toujours 0008, 0009, 0011, 0012, 0013.
3. **Les 11 questions de la spec 006**, dont T1 (paramètre de vitesse dans le kit) et T7 (cadre du Roi), bloquantes pour le Roi, T3 (liste d'identifiants ou lobby minimal) et T8 (la soirée à 8 PC).
4. **T4, CI** : les tests à horloge réelle et les deux tests Godot de groupe vont-ils dans la CI, dans un job à part, ou restent-ils à la main ?
5. **GGRS** : fait-on une copie corrigée (panique des survivants en « continuer », panique de la machine gelée), ou reste-t-on à « une déconnexion finit la partie » ?
6. **Salle à 2 joueurs** lancée par `--room` : garde-t-elle les textes du duel (« forfait »), ou prend-elle ceux du groupe ?
7. **Délai de déconnexion de groupe** : 60 s aujourd'hui ; 10 s était le choix provisoire de la spec (lié à H10).
8. **Spec 007** : 13 questions, dont les classements de l'app 480 (publics et partagés), le fichier attaché à une entrée (`steamworks-sys` direct ou non), l'arrondi du temps, les limites de taille et de durée d'un replay téléchargé, le numéro de jeu du Parkour.
9. **Plan B (ADR 0016)** : 10 questions, dont qui tranche la bascule et sur quels seuils.
10. **Prochain essai réel** : un palier à 3 ou 4 PC par Steam avant la soirée à 8. À regarder : relevé `state disconnected` (et non `failed`) chez chaque survivant, bon joueur nommé, délai de 30 s.

11. **Valider ou corriger la spec 008 et l'ADR 0018**, avec les 12 questions pour Tom de la spec (T-A à T-F dans l'ADR), dont : le menu devient-il l'écran de démarrage (aujourd'hui seulement avec `--menu`) ; les tests de menus vont-ils dans la CI ; l'invite de retour après une désynchronisation ou une erreur.
12. **Pose du stickman du menu principal** : de profil au repos avec les membres du fond plus sombres (en place), ou de face.
13. **À essayer à la main** : les menus avec une vraie manette ; le chemin Steam par le menu (duel, groupe, afficher son identifiant puis lancer).

## État des jalons

**Jalon 4, spec 006 (24 tâches)**

- Faites : 1 à 10, 22, 23, 24, et la partie de la tâche 20 sans Roi (lancement à N, textes de groupe). La tâche 7 est faite selon l'option 3, donc sans « continuer ».
- En attente de Hugo (et de T1, T7) : 11 à 15 (règles du Roi), 16 (jeu 2 dans `sb_replay`), 17 à 19 (affichage et poses du Roi), le reste de la 20 (sons provisoires, commandes du Roi), 21 (match entier du Roi à 8).
- À refaire quand le Roi existera : les mesures de la tâche 23 (elles portent sur le bac à sable) et les seuils de l'ADR 0016.
- Reste aussi, sans Hugo : la soirée à plusieurs PC (T8), F5 et F6 vérifiés en groupe.

**Jalon 5, spec 007 (pas encore validée)**

- Piste technique faite : tâches 1 à 6 (critères 1 à 19), dans `sb_replay` seulement.
- Piste design (critères 20 à 41) : rien de commencé. Elle attend ta validation et les réponses de Hugo, dessins des parcours compris.

**Jalon 6, spec 008 (pas encore validée, 21 tâches)**

- Piste technique faite : tâches 1 à 9, 11 et 12 (ce rapport). La tâche 10 (parcours complet à la manette, au clavier et à la souris) n'est faite qu'en partie.
- Faits en avance sur la piste design, parce que les maquettes 09 et 10 sont validées : l'écran titre et le menu principal.
- En attente de Hugo : tâches 13 à 21 (contenu des écrans, salon, options, profil, fin de partie, apparence finale, textes définitifs).
- Pas commencé : les lobbies à code (spec à écrire, réseau et Steam).
- Peut avancer sans Hugo : la tâche 10 en entier, le passage des tests de menus dans la CI si Tom le décide, un essai à la main avec une manette et avec Steam.

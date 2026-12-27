# Sons de Stickman Battle (ElevenLabs)

Sons, boucles de musique et voix d'annonceur générés avec l'API d'ElevenLabs, avec le **plan gratuit** de Tom (spec 012, refaits le 21 décembre 2026 ; les candidats du 19/12 sont dans `out-19-12/`, non versionné).

> **Licence : non commerciale.** Le plan gratuit n'a aucune licence commerciale, et ElevenLabs demande de mentionner « elevenlabs.io » quand le contenu est publié. Ces sons servent au prototype et aux tests entre nous. **Ils ne doivent pas partir dans une version Steam** : il faudra les régénérer avec un plan payant ou les remplacer avant toute sortie publique. **Décidé le 21/12/2026 (Hugo et Tom)** : plan Starter (environ 5 $ par mois) pendant un mois, juste avant le Playtest Steam, et régénération de tout le catalogue à ce moment-là (`python generate.py` avec la clé du plan payant, puis `--auto-pick --force`), pour 30 € au plus. Il n'y a pas encore de `godot/export_presets.cfg` : quand on le créera, il devra exclure `sons/*` tant que ces fichiers sont là.

## Direction sonore : « bâtons et encre »

Le jeu montre des traits sur un fond sombre ; le son reprend cette matière au lieu des bruitages d'arcade habituels.

- **Combat** : bois sec et acier fin. Touche = claquement de bâtons de bois très sec, choc grave court dessous ; parade = acier fin, une note claire ; ding = cloche de verre pure ; élimination = choc grave puis baguettes qui se brisent et s'éparpillent (l'éclatement en traits).
- **Mouvement** : pinceau, feutre, tissu ; présent mais discret (GDD, paquet 37).
- **Menus** : feutre et bois sur papier, notes de verre douces (tic, clac, tic grave, bzz : Hugo, n° 63).
- **Musique** : percussions de bois et de mains, basse ronde, marimba, nappes de verre ; une boucle de menus, une de combat, une de tension (10 dernières secondes).
- **Annonceur** : voix sobre, français, anglais, espagnol.
- Interdit : 8-bit, saturation, explosions, longues réverbérations.

## Mode d'emploi

- **Clé** : variable d'environnement `ELEVENLABS_API_KEY` de l'utilisateur Windows (lue aussi dans le registre). Elle ne va jamais dans le dépôt.
- **Catalogue** : `prompts.json` (sons, familles, niveaux, voix).
- **Générer** : `python generate.py` complète chaque son à son nombre de candidats ; `--list` donne l'état et les crédits estimés.
- **Choisir** : `python generate.py --auto-pick --force` choisit sur mesures et écrit `choix.md` ; `--pick ID out/ID/fichier` impose un choix.
- **Écouter** : `python generate.py --page` écrit `out/ecoute.html` (candidats, mesures, raisons d'écart). `--sheet` dessine les formes d'onde.
- **Retraiter** : `--reprocess` refait tout depuis les sources reçues, sans crédit.
- **Tests des mesures** : `python -m unittest test_audio` ; **contrôle des fichiers du jeu** : `python -m unittest test_sons`.
- **Coût** : 40 crédits par seconde demandée (effets et boucles), 1 crédit par caractère (voix). Le plan gratuit donne 10 000 crédits par mois ; le catalogue complet en coûte environ 7 900. La musique par l'API musique est réservée aux plans payants : les boucles passent par l'API d'effets sonores (mode boucle, 22 s).

## Niveaux (spec 012, critère 3)

Sonie mesurée avec le filtre K de l'EBU R128 : la plus forte sur 100 ms pour un effet ou une voix, intégrée pour la musique. Le gain amène la sonie à la cible, **sauf** si la crête vraie dépasserait le plafond : le gain est alors baissé. Aucun compresseur ni limiteur n'est appliqué aux fichiers, donc rien ne peut saturer. Un coup très sec (facteur de crête élevé) reste ainsi sous sa cible : c'est voulu.

| Famille | Sonie visée | Plafond de crête vraie | Sens |
|---|---|---|---|
| Combat | −13 LUFS (100 ms) | −1 dBTP | décide de la manche, au-dessus de tout ; plafonné par sa crête, jamais sous −19 |
| Partie | −20 | −1 | départ, fin, victoire |
| Annonceur | −19 | −1 | au niveau de la partie, sous le combat |
| Mouvement | −22 | −3 | présent mais discret |
| Menus | −24 | −6 | discrets |
| Musique | −26 LUFS intégrés | −2 | sous les effets |

## Choix (spec 012, critère 5)

Un candidat est écarté si sa source est **saturée** (plus de 5 % des échantillons actifs à moins de 6 dB de la crête, et entassée contre sa crête : plus d'échantillons entre 0,9 et 1 fois la crête qu'entre 0,8 et 0,9 ; les débordements du MP3 au-delà de 0 dBFS ne comptent pas, presque toutes les sources en ont), s'il est **trop compressé** (facteur de crête sous 8 dB), vide, ou si une boucle **claque à la jointure**. Parmi les autres : combat, menus et signaux courts de partie, l'attaque la plus franche (temps pour arriver à −6 dB de la crête ; au combat, plus de 5 ms écarte le candidat, sauf pour les souffles : coup et plongeant) puis la dynamique ; boucles, la dynamique puis la jointure ; voix, celle de l'annonceur (`announcer_voice` : Daniel, la même pour toutes les annonces ; Brian traîne en français et en espagnol) ; le reste, la dynamique la plus naturelle. Le détail du choix, son par son, est dans `choix.md`. **Personne n'a encore écouté ces sons** : Tom et Hugo changent un choix à l'oreille avec `out/ecoute.html`.

### Les cinq sons du Last Stand (27 décembre 2026)

Choisis un par un avec `--pick`, sur mesures et formes d'onde ; **personne ne les a écoutés**. Le choix automatique ne convient pas ici : il préfère une attaque franche, donc un claquement.

- **`charge`** : grincement continu qui remplit presque toute la durée (0,36 s actives sur 0,43, contre 0,21 à 0,25 pour les autres grincements) et s'éclaircit du début à la fin (fréquence moyenne de 2 800 à 3 960 Hz). Son niveau, lui, ne monte pas. Les quatre premiers candidats étaient des grondements, sous 250 Hz.
- **`charge_pleine`** : le seul candidat à un seul cran ; les deux autres en ont deux.
- **`poussee`** : le seul souffle large et régulier ; six des sept autres candidats ont plus de 95 % de leur énergie sous 250 Hz (un grondement), et le septième démarre plus tard.
- **`poussee_chargee`** : un souffle large avec du poids dans le grave (58 % de l'énergie sous 250 Hz, contre 45 % pour `poussee`). Autre possibilité : `20261227-150109-061066`, bien plus grave, mais proche d'un choc sourd.
- **`retrecissement`** : le grincement le plus long et le plus régulier (0,49 s actives sur 0,6), sans choc grave ; ses à-coups s'espacent vers la fin.

`onset_db`, dans `prompts.json`, coupe la tête plus près de l'attaque pour `charge_pleine`, `poussee` et `poussee_chargee` : sans lui, un souffle très bas retardait leur attaque de 20 à 50 ms.

## Règles suivies

Elles viennent de recherches sur le son de jeu, adaptées à nos besoins. Elles complètent l'étude game feel de Hugo.

1. **L'attaque tombe sur la première image.** Un son qui arrive après le visuel, même de peu, détache le coup. Le script coupe donc le silence de tête par rapport à la crête. Un souffle 30 dB plus bas que la crête n'est pas l'attaque. Le jeu joue le son dès le pas prédit (ADR 0011).
2. **Les sons de combat sont uniques, sans variantes.** L'étude game feel demande un son de touche « très reconnaissable, l'équivalent du son de headshot », et Riot a dû revenir à son ancien son de headshot après les plaintes des joueurs. On ne fait donc tourner aucun fichier, et on ne change pas la hauteur au hasard, pour la touche, la parade, l'élimination et son ding.
3. **Un son par sens, et des familles qui ne se confondent pas.** C'est l'équivalent sonore de la règle « une couleur, un sens » :
   - **touche** : sec et claquant, un claquement avec un petit choc grave dessous (choix de l'étude) ;
   - **parade** : métallique et plus aigu ;
   - **ding** : aigu et pur, en plus quand le coup élimine ou marque ;
   - **élimination** : grave, puis l'éclatement en traits.
4. **Les sons fréquents ont des variantes et un niveau bas.** Le saut, l'atterrissage et le dash reviennent sans cesse ; un seul fichier lasse vite. Ils ont donc 2 ou 3 variantes, et une petite variation de hauteur (±5 %) quand ils seront branchés.
5. **La hiérarchie du mixage est fixée par la sonie de chaque fichier**, bornée par sa crête vraie (voir « Niveaux »). Ce qui décide de la manche s'entend par-dessus tout le reste ; les menus restent discrets.
6. **Les sons sont courts et secs, sans réverbération.** Une queue de son brouille le coup suivant : à 60 pas par seconde, un échange de Sabre dure quelques dixièmes de seconde. Chaque son a sa durée maximale, avec un fondu de sortie de 40 ms au plus.
7. **Le format est un WAV mono 16 bits à 44,1 kHz** pour les effets et les voix : Godot conseille le WAV pour les effets courts (peu de calcul, aucun délai de décodage). La musique est en Ogg Vorbis stéréo, en boucle.
8. **Les prompts sont courts et concrets, en anglais.** Une phrase décrit l'action. On y ajoute un style commun (`style` dans `prompts.json`) : son d'arcade stylisé, sec, sans musique ni voix. C'est la méthode que conseille ElevenLabs.

Le tri est fait sur des mesures : attaque à moins de 15 ms quand c'est possible, brillance (fréquence moyenne) cohérente avec la famille, durée. **Personne n'a encore écouté ces sons** : Tom et Hugo choisissent à l'oreille avec `out/ecoute.html`.

## Sons et branchement

Spec 012, tâche 3 (21 décembre 2026). Chaque son part au pas où le pont le signale, une fois par événement et sans doublon sous rollback (ADR 0011) ; `main.gd` le joue dans le même `_process` que l'image de ce pas. Tous les fichiers sont des WAV PCM sans compression (`compress/mode=0`, aucun décodage avant l'attaque), sauf les trois musiques, en Ogg Vorbis avec `loop=true`.

| Son | Fichier(s) | Branché ? | Déclencheur (pont : `display.rs`, signal : `view.rs`) | Bus |
|---|---|---|---|---|
| Touche | `touche.wav` | Oui | `take_hit_sound` (`hit_at`) | Effets |
| Parade | `parade.wav` | Oui | `take_parry_sound` (`parried_at`) | Effets |
| Coup de sabre | `coup.wav` | Oui | `take_attack_sound` (début de `Active`) | Effets |
| Parade dans le vide | `parade_ratee.wav` | Oui | `take_parry_missed_sound` (début de `ParryMissed`) | Effets |
| Choc de lames | `choc.wav` | Oui | `take_clash_sound` (`clashed_at`, un seul son pour les deux combattants) | Effets |
| Étourdi | `etourdi.wav` | Oui | `take_stunned_sound` (début de `Stunned`) | Effets |
| Désarmé | `desarme.wav` | Non | la vue de `main` n'a pas d'état « désarmé » distinct de `Stunned` (même numéro, même événement : l'épée arrachée est déjà `etourdi`) | |
| Coup plongeant | `plongeant.wav` | Oui | `take_attack_sound`, à la place de `coup` quand `is_plunge_attack` (Sabre : attaque dans les poses saut, double saut, chute ou saut mural, la règle qui choisit la pose ; toute autre pose, glissade murale et dash compris, garde `coup`). Le Last Stand garde `coup` : son coup vers le bas est un coup de pied | Effets |
| Dash refusé | `dash_refuse.wav` | Oui | `take_dash_refused_sound` | Effets |
| Ding d'élimination ou de point | `elimination_ding.wav` | Oui | `take_elimination_sound` (touche qui gagne la manche) | Effets |
| Élimination (grave, éclatement) | `elimination.wav` | Oui | idem, avec le ding | Effets |
| Saut | `saut_1..3` | Oui | `take_jump_sound` (pose `Jump` seule) ; variante au hasard, hauteur ±5 % | Effets |
| Double saut | `double_saut.wav` | Oui | `take_double_jump_sound` (pose `DoubleJump`) | Effets |
| Saut mural | `saut_mural.wav` | Oui | `take_wall_jump_sound` (pose `WallJump`) | Effets |
| Glissade | `glissade.wav` | Oui | `take_slide_sound` (début de `Slide`) | Effets |
| Atterrissage | `atterrissage_1..3` | Oui | `take_landing_sound` (`landed_at`) ; variante, ±5 % | Effets |
| Dash | `dash_1..2` | Oui | `take_dash_sound` (pose `Dash`) ; variante, ±5 % | Effets |
| Pas de course | `pas_1..3` | Oui | `take_footstep_sound` : un pas par contact de pied du cycle de course (`RUN_CYCLE_STEPS` = 24, donc tous les 12 pas, le premier à l'âge 6 de la pose `Run`) ; variante, ±5 %, -4 dB | Effets |
| Fin de manche | `fin_de_manche.wav` | Oui | `take_match_sounds` (`round_end`) ; remplacé par la victoire quand le match finit | Effets |
| Départ de manche | `depart.wav` | Oui | `take_match_sounds` (`round_start`) | Effets |
| Victoire | `victoire.wav` | Oui | `take_match_sounds` (`over`, le match passe à `Over`) | Effets |
| Décompte | `decompte.wav` | Oui, provisoire | Last Stand : `take_match_sounds` (`shrink`, annonce d'un rétrécissement). Pas de décompte au Sabre : la phase `Neutral` ne dure que 24 pas (0,4 s), « Prêts ? » et « Partez ! » l'occupent déjà | Effets |
| Last Stand : charge qui monte | `charge.wav` | Non : branchement à la tâche 7 de la spec (suite Last Stand) | `action == Charging`, à partir de 10 pas tenus ; fondu en 40 ms si la charge s'arrête | Effets |
| Last Stand : charge pleine | `charge_pleine.wav` | Non : branchement à la tâche 7 de la spec (suite Last Stand) | même charge, à 36 pas tenus | Effets |
| Last Stand : coup, moins de la moitié de la charge | `poussee.wav` | Non : branchement à la tâche 7 de la spec (suite Last Stand) | `strike_signal`, 20 pas tenus ou moins ; remplacera `coup.wav` | Effets |
| Last Stand : coup, moitié de la charge ou plus | `poussee_chargee.wav` | Non : branchement à la tâche 7 de la spec (suite Last Stand) | `strike_signal`, 21 pas tenus ou plus | Effets |
| Last Stand : annonce d'un rétrécissement | `retrecissement.wav` | Non : branchement à la tâche 7 de la spec (suite Last Stand) | `take_match_sounds` (`shrink`) ; remplacera `decompte.wav` | Effets |
| Objectif (Parkour) | `objectif.wav` | Non | pas de Parkour sur `main` | |
| Menus : déplacement, valider, retour | `menu_deplacement`, `menu_valider`, `menu_retour` | Oui | `MenuRoot` (focus, validation, retour) | Effets |
| Menu : refus | `menu_erreur.wav` | Oui | `MenuRoot.refused()`, appelé quand un lancement est refusé par le pont (`menu_dev_screen.gd::_try_launch`) | Effets |
| Menu : glissement | `menu_transition.wav` | Oui | `MenuRoot`, à chaque écran qui s'ouvre ou se ferme au-dessus d'un autre (pas quand la pile se vide ou se remplit) | Effets |
| Joueur qui rejoint | `joueur_rejoint.wav` | Non | aucun événement « un joueur rejoint le salon » n'existe côté menu ni pont : le lancement en ligne démarre la partie d'un coup, sans salon visible | |
| Musique des menus | `musique_menu.ogg` | Oui | autoload `Musique`, demandée par `MenuRoot` ; ne redémarre pas d'un écran à l'autre | Musique |
| Musique de combat | `musique_combat.ogg` | Oui | `Musique`, dès qu'une partie commence (fondu 0,5 s) et à chaque manche suivante | Musique |
| Musique de tension | `musique_tension.ogg` | Oui | `Musique.match_update` : `round_steps_left` ≤ 600 en combat, ou mort subite (fondu 0,25 s) | Musique |
| « Prêts ? » | `annonce_prets_{fr,en,es}` | Oui | `take_match_sounds` (`ready`, début de `Neutral`) | Annonceur |
| « Partez ! » | `annonce_partez_*` | Oui | `take_match_sounds` (`round_start`) | Annonceur |
| « K.O. ! » | `annonce_ko_*` | Oui | `take_elimination_sound`, avec le ding | Annonceur |
| « Mort subite ! » | `annonce_mort_subite_*` | Oui | `take_match_sounds` (`sudden_death`, première vue de la mort subite) | Annonceur |
| « Victoire ! » | `annonce_victoire_*` | Oui | `take_match_sounds` (`over`) | Annonceur |
| « Record ! » | `annonce_record_*` | Non | il n'y a pas de record sur `main` (Parkour) | |

Last Stand (spec 006, tâche 20, provisoire) réemploie `coup`, `touche`, `parade`, `elimination` avec son ding, `decompte` et « Mort subite ! », sans « K.O. ! ». En ligne, coup, touche et parade partent à la prédiction (ADR 0011) ; élimination, rétrécissement et mort subite attendent que leur pas soit confirmé.

La langue de l'annonceur est `TranslationServer.get_locale()` (fr, en ou es, anglais sinon). Si un fichier manque, `main.gd` garde le son produit par le code (touche, parade, dash refusé) ou le silence, sans erreur.

### Bus (`godot/default_bus_layout.tres`)

`Master` (limiteur dur à -0,5 dB, filet de sécurité qui n'agit que si 8 joueurs déclenchent tout en même temps), puis `Musique`, `Effets` et `Annonceur` dessous. `Musique` porte un compresseur en sidechain sur `Effets` (ratio 2,5, attaque 0,5 ms, relâchement 150 ms, seuil -6 dB : 3 dB de réduction au plus pour un pic de combat à -1 dB), pour que la musique s'efface sous les coups. Un second compresseur de `Musique`, en sidechain sur `Annonceur` (ratio 2,5, seuil -6 dB, relâchement 250 ms), baisse la musique d'environ 3 dB sous les annonces. Les curseurs de volume (spec 008, n° 67) agiront sur ces bus.

### Annonceur et sons simultanés

- Un seul canal d'annonceur avec une file d'une place : « Partez ! » part toujours à l'heure et fond l'annonce en cours en 30 ms ; les autres attendent la fin de la précédente, la plus récente remplaçant celle qui attend. « Prêts ? » n'est dit qu'à la première manche. « Victoire ! » attend la fin du K.O.
- Plusieurs joueurs qui déclenchent le même son dans la même image (8 sauts) : un seul lancement, monté de min(3, 10·log10 n) dB, au lieu de n instances additionnées en phase.

### Timing

- Le son part dans le `_process` de l'image du pas, comme l'image : aucune file d'attente.
- `audio/driver/output_latency` = 10 ms (15 par défaut).
- Polyphonie : 4 voix sur la touche, la parade, le choc, le coup et l'étourdi ; 8 sur le mouvement. Une touche n'en coupe pas une autre.
- Aucun lecteur ne dépend du temps du moteur : `process_mode` toujours actif, `pitch_scale` à 1, fondus de musique qui ignorent `Engine.time_scale`. L'arrêt sur image est une phase de la simulation, pas une pause de Godot : il ne touche pas aux sons.

## Sources

- ElevenLabs : [peut-on publier ce qu'on génère](https://elevenlabs.io/docs/help-center/legal/can-i-publish-the-content-i-generate-on-the-platform), [tarifs](https://elevenlabs.io/pricing), [API des effets sonores](https://elevenlabs.io/docs/api-reference/sound-generation), [écrire un prompt d'effet sonore](https://elevenlabs.io/docs/help-center/product/core-capabilities/sound-effects/how-do-i-prompt-for-sound-effects).
- Son des coups : [A Sound Effect, Mortal Kombat 1](https://www.asoundeffect.com/mortal-kombat-1-game-audio/), [Splice, son d'arme de jeu](https://splice.com/blog/design-weapon-sound-video-games/), [eXputer, coups lourds](https://exputer.com/features/what-makes-combat-hits-feel-heavy-action-games/).
- Niveaux : [Audiokinetic, mastering d'un jeu](https://audiokinetic.com/en/mastering-a-game-with-wwise-part1), [EBU R128](https://tech.ebu.ch/docs/r/r128v4_0.pdf).

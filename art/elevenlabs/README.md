# Sons de Stickman Battle (ElevenLabs)

Sons, boucles de musique et voix d'annonceur générés avec l'API d'ElevenLabs, avec le **plan gratuit** de Tom (spec 012, refaits le 21 décembre 2026 ; les candidats du 19/12 sont dans `out-19-12/`, non versionné).

> **Licence : non commerciale.** Le plan gratuit n'a aucune licence commerciale, et ElevenLabs demande de mentionner « elevenlabs.io » quand le contenu est publié. Ces sons servent au prototype et aux tests entre nous. **Ils ne doivent pas partir dans une version Steam** : il faudra les régénérer avec un plan payant (Starter suffit) ou les remplacer avant toute sortie publique. Il n'y a pas encore de `godot/export_presets.cfg` : quand on le créera, il devra exclure `sons/*` tant que ces fichiers sont là.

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
- **Coût** : 40 crédits par seconde demandée (effets et boucles), 1 crédit par caractère (voix). Le plan gratuit donne 10 000 crédits par mois ; le catalogue complet en coûte environ 7 500. La musique par l'API musique est réservée aux plans payants : les boucles passent par l'API d'effets sonores (mode boucle, 22 s).

## Niveaux (spec 012, critère 3)

Sonie mesurée avec le filtre K de l'EBU R128 : la plus forte sur 100 ms pour un effet ou une voix, intégrée pour la musique. Le gain amène la sonie à la cible, **sauf** si la crête vraie dépasserait le plafond : le gain est alors baissé. Aucun compresseur ni limiteur n'est appliqué aux fichiers, donc rien ne peut saturer. Un coup très sec (facteur de crête élevé) reste ainsi sous sa cible : c'est voulu.

| Famille | Sonie visée | Plafond de crête vraie | Sens |
|---|---|---|---|
| Combat | −13 LUFS (100 ms) | −1 dBTP | décide de la manche, au-dessus de tout |
| Partie | −16 | −1 | départ, fin, victoire |
| Annonceur | −15 | −1 | au niveau de la partie |
| Mouvement | −25 | −3 | présent mais discret |
| Menus | −27 | −6 | discrets |
| Musique | −21 LUFS intégrés | −2 | sous les effets |

## Choix (spec 012, critère 5)

Un candidat est écarté si sa source est **saturée** (décodée au-delà de la pleine échelle, plus de 5 % des échantillons actifs à moins de 6 dB de la crête, et entassée contre sa crête : plus d'échantillons entre 0,9 et 1 fois la crête qu'entre 0,8 et 0,9), s'il est **trop compressé** (facteur de crête sous 8 dB), vide, ou si une boucle **claque à la jointure**. Parmi les autres : combat, menus et signaux courts de partie, l'attaque la plus franche (temps pour arriver à −6 dB de la crête ; au combat, plus de 5 ms écarte le candidat, sauf pour les souffles et la chute) puis la dynamique ; boucles, la dynamique puis la jointure ; voix, la voix préférée (Brian, puis Daniel) ; le reste, la dynamique la plus naturelle. Le détail du choix, son par son, est dans `choix.md`. **Personne n'a encore écouté ces sons** : Tom et Hugo changent un choix à l'oreille avec `out/ecoute.html`.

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

| Son | Fichier(s) | Branché ? |
|---|---|---|
| Touche | `touche.wav` | Oui (`take_hit_sound`) |
| Parade | `parade.wav` | Oui (`take_parry_sound`) |
| Dash refusé | `dash_refuse.wav` | Oui (`take_dash_refused_sound`) |
| Ding d'élimination ou de point | `elimination_ding.wav` | Oui (`take_elimination_sound`, touche qui gagne la manche au Sabre) |
| Élimination (grave, éclatement) | `elimination.wav` | Oui (`take_elimination_sound`, avec le ding) |
| Saut, atterrissage, dash | `saut_1..3`, `atterrissage_1..3`, `dash_1..2` | Oui (`take_jump_sound`, `take_landing_sound`, `take_dash_sound` ; une variante au hasard, hauteur ±5 %) |
| Décompte, départ, fin de manche | `decompte`, `depart`, `fin_de_manche` | `depart` et `fin_de_manche` : oui (`take_match_sounds`). `decompte` : non, le neutre ne dure que 24 pas |
| Objectif (Parkour) | `objectif.wav` | Non : pas de Parkour sur `main` |
| Menus (déplacement, valider, retour) | `menu_deplacement`, `menu_valider`, `menu_retour` | Oui (`MenuRoot`, 19 décembre 2026) |

Si un fichier manque, `main.gd` garde le son produit par le code.

## Sources

- ElevenLabs : [peut-on publier ce qu'on génère](https://elevenlabs.io/docs/help-center/legal/can-i-publish-the-content-i-generate-on-the-platform), [tarifs](https://elevenlabs.io/pricing), [API des effets sonores](https://elevenlabs.io/docs/api-reference/sound-generation), [écrire un prompt d'effet sonore](https://elevenlabs.io/docs/help-center/product/core-capabilities/sound-effects/how-do-i-prompt-for-sound-effects).
- Son des coups : [A Sound Effect, Mortal Kombat 1](https://www.asoundeffect.com/mortal-kombat-1-game-audio/), [Splice, son d'arme de jeu](https://splice.com/blog/design-weapon-sound-video-games/), [eXputer, coups lourds](https://exputer.com/features/what-makes-combat-hits-feel-heavy-action-games/).
- Niveaux : [Audiokinetic, mastering d'un jeu](https://audiokinetic.com/en/mastering-a-game-with-wwise-part1), [EBU R128](https://tech.ebu.ch/docs/r/r128v4_0.pdf).

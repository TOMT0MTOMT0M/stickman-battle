# Sons provisoires (ElevenLabs)

Sons du prototype générés avec l'API d'effets sonores d'ElevenLabs, avec le **plan gratuit** de Tom.

> **Licence : non commerciale.** Le plan gratuit n'a aucune licence commerciale, et ElevenLabs demande de mentionner « elevenlabs.io » quand le contenu est publié. Ces sons servent au prototype et aux tests entre nous. **Ils ne doivent pas partir dans une version Steam** : il faudra les régénérer avec un plan payant (Starter, 6 $ par mois, suffit) ou les remplacer avant toute sortie publique. Il n'y a pas encore de `godot/export_presets.cfg` : quand on le créera, il devra exclure `sons/*` tant que ces fichiers sont là.

## Mode d'emploi

- **Clé** : variable d'environnement `ELEVENLABS_API_KEY` de l'utilisateur Windows. Le script la lit aussi dans le registre si la session a été ouverte avant. Elle ne va jamais dans le dépôt.
- **Prompts** : `prompts.json`. Pour chaque son, on y trouve la description envoyée, la durée demandée, la durée gardée, le niveau visé et le nombre de variantes.
- **Générer** :
  - `python generate.py -n 3` : 3 candidats par son, dans `out/` (non versionné).
  - `python generate.py --list` : candidats existants, choix en place, crédits estimés.
- **Écouter** : `python generate.py --page` écrit `out/ecoute.html`, avec tous les candidats.
- **Choisir** : `python generate.py --pick touche out/touche/xxx.wav` copie le candidat dans `godot/sons/`. Ajouter `--slot 2` pour une deuxième variante.
- **Retraiter** : `python generate.py --reprocess` refait les `.wav` depuis les `.mp3` reçus, sans dépenser de crédit.
- **Coût** : 40 crédits par seconde demandée. Le plan gratuit donne 10 000 crédits par mois ; les 15 sons à 3 candidats coûtent environ 1 200 crédits.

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
5. **La hiérarchie du mixage est fixée par la crête de chaque fichier.** Combat de −1 à −2 dB, partie de −4 à −6 dB, mouvement de −8 à −12 dB, menus de −12 à −16 dB. Ce qui décide de la manche s'entend par-dessus tout le reste ; les menus restent discrets.
6. **Les sons sont courts et secs, sans réverbération.** Une queue de son brouille le coup suivant : à 60 pas par seconde, un échange de Sabre dure quelques dixièmes de seconde. Chaque son a sa durée maximale, avec un fondu de sortie de 40 ms au plus.
7. **Le format est un WAV mono 16 bits à 44,1 kHz.** Godot conseille le WAV pour les effets courts : peu de calcul, aucun délai de décodage.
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

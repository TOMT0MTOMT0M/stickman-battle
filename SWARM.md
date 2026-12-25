# Essaims d'agents : quand et comment

Par défaut, une session sur Fable orchestre et délègue à des sous-agents qui ont chacun leur modèle et leur worktree (`.claude/agents/`). C'est déjà du travail en parallèle, et c'est le mode normal.

On travaille dans l'onglet Code de Claude Desktop. Il lit la même configuration que le terminal (`CLAUDE.md`, `.claude/`, hooks, skills) et affiche les sous-agents et les workflows dans son panneau des tâches. Seules les équipes d'agents (agent teams) n'y existent pas : on les remplace par des workflows dynamiques.

Quand plusieurs chantiers doivent avancer de front pendant des heures, on ouvre le studio (`/studio`, charte dans `docs/studio/README.md`) : un producteur, et une direction par domaine qui délègue aux mêmes agents.

Un essaim (workflow dynamique) coûte beaucoup plus de tokens : chaque agent consomme son propre quota. On le réserve aux moments où le parallèle rapporte vraiment. Ils sont listés ci-dessous, dans l'ordre où ils arrivent dans le projet.

## Réglages

- Modèle Fable dans le sélecteur sous la zone de saisie. Mode Auto ou Accept edits pour le code, Plan pour préparer une spec.
- Pour une session qui doit travailler à part (une tâche de code par exemple), activer « Worktree » avant de la démarrer.
- Les équipes d'agents n'existent que dans le terminal. On ne s'en sert pas : les moments 2 et 3 passent par des workflows dynamiques.
- Les workflows dynamiques se lancent avec le mot `ultracode` dans le prompt, ou en demandant « use a workflow ». On garde `/config workflowSizeGuideline=small` ou `medium` tant qu'on n'a pas mesuré le coût d'un essai.
- Avant un gros run : `/usage`, et passer les étapes simples sur Sonnet ou Haiku.

## 1. Jalon 1 : simulation et affichage en parallèle (2 agents)

Dès que la spec fixe l'état exposé par `sb_sim` à Godot (positions, poses, chronos), la simulation et l'affichage avancent en même temps.

```
La spec 001 est validée et l'interface d'état est fixée. Lance en parallèle sim-dev sur le kit de mouvement dans sb_sim, et godot-dev sur l'arène de test et le rendu du stickman en squelette, avec un état factice qui respecte l'interface. Chacun dans son worktree. Quand les deux ont fini, branche le vrai état sur le rendu, puis demande au reviewer de relire les deux contre la spec 001.
```

## 2. Relecture d'une PR critique (workflow, 3 relecteurs)

Pour toute PR qui touche au réseau, au rollback ou aux règles d'un jeu.

```
ultracode: relis la PR #<n> avec 3 relecteurs en parallèle, chacun en lecture seule et sur Opus (agent reviewer) :
- un sur le déterminisme de sb_sim (flottants, collections, horloge, tirage, taille de l'état) ;
- un sur le rollback et le réseau (sauvegarde et restauration de l'état, délai d'entrée, test de synchronisation) ;
- un sur la conformité aux fiches du prototype et à l'étude game feel (valeurs, durées en images, fenêtres), sur Sonnet.
Chacun rend ses points avec fichier et ligne, sans le style. Fais la synthèse et classe par gravité.
```

Les relecteurs n'ont ni shell ni git : la consigne leur donne la spec, le diff (`git diff main...`) et le résultat des tests (par `test-runner`). Ils ne lisent que ces fichiers, pas tout le dépôt : c'est ce qui borne leur coût. Une seule manche de relecture ; au tour suivant, seulement les points corrigés.

## 3. Chasse à une désynchronisation (workflow à hypothèses concurrentes)

Quand le test de synchronisation ou un replay de référence échoue et que la cause n'est pas évidente.

```
Le test de synchronisation échoue sur <jeu> à partir du pas <n>. ultracode: lance 4 enquêteurs en parallèle, chacun avec une hypothèse : ordre de parcours d'une collection, état non sauvegardé par le rollback, calcul dépendant de la plateforme, entrée appliquée au mauvais pas. Chacun cherche une preuve pour ou contre la sienne, sans rien corriger. Ensuite, un dernier agent confronte les quatre rapports et garde l'hypothèse qui tient. Écris le test qui la reproduit avant toute correction.
```

## 4. Production des mini-jeux, après le jalon 6 (workflow dynamique)

C'est là que l'essaim rapporte le plus : une trentaine de jeux qui suivent tous le même chemin. On fait une vague de 2 à 3 jeux à la fois, dans l'ordre des fiches de Hugo.

```
ultracode: pour chacun de ces jeux : <liste>, et en suivant le skill new-minigame :
1. l'architecte écrit la spec via /spec à partir du GDD, et s'arrête si une question de design reste ouverte ;
2. sim-dev code la simulation et ses tests dans un worktree, pendant que godot-dev code l'affichage dans un autre ;
3. test-runner lance le test de synchronisation sur 600 pas et enregistre un replay de référence ;
4. le reviewer relit contre la spec ;
5. une PR par jeu.
Arrête un jeu dès qu'une étape échoue deux fois de suite, et liste ce qui bloque.
```

Une fois que le run fait ce qu'on veut, on l'enregistre avec `s` dans `/workflows` sous le nom `vague-minijeux`, pour le relancer à chaque vague.

## 5. Audits périodiques (workflow dynamique, une fois par mois)

```
ultracode: audite chaque module de crates/sb_sim/src/games/ pour le déterminisme (flottants, HashMap, horloge, tirage hors graine, état trop gros), un agent par module, puis vérifie chaque point trouvé avec un second agent avant de le rapporter.
```

```
ultracode: pour chaque mini-jeu, enregistre 5 secondes en mode Movie Maker de Godot, puis fais vérifier chaque capture par un agent contre docs/guide-de-style.md : couleurs réservées, échelle du stickman, décor qui imite un signal de jeu, lisibilité à 8 joueurs.
```

## Consignes aux sous-agents

Les contraintes fixes (worktree, branche, pas de fusion, tests avant de rendre la main, signature des commits) sont dans `CLAUDE.md` et dans `.claude/agents/` : ne pas les répéter. La consigne dit seulement le but, la spec et ses critères, ce qui est propre à la tâche, et le moment où s'arrêter pour signaler un blocage plutôt que le contourner. Une procédure qui revient va dans un skill.

## Ce qu'on ne fait pas

- Un « studio » de dizaines d'agents permanents : plus de coordination, pas plus de qualité. Le studio de `docs/studio/README.md` est autre chose : quatre directions au plus, ouvertes pour une session à plusieurs chantiers, deux ou trois agents chacune, fermées à la fin.
- Deux agents qui modifient le même fichier en même temps : on découpe par crate ou par dossier.
- Un essaim pour une tâche séquentielle ou une petite correction : une session suffit.

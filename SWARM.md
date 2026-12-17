# Essaims d'agents : quand et comment

Par défaut, une session sur Fable orchestre et délègue à des sous-agents qui ont chacun leur modèle et leur worktree (`.claude/agents/`). C'est déjà du travail en parallèle, et c'est le mode normal.

Un essaim (équipe d'agents ou workflow dynamique) coûte beaucoup plus de tokens : chaque agent consomme son propre quota. On le réserve aux moments où le parallèle rapporte vraiment. Ils sont listés ci-dessous, dans l'ordre où ils arrivent dans le projet.

## Réglages

- Les équipes d'agents sont expérimentales et désactivées par défaut. On les active pour une seule session, sans toucher aux réglages du dépôt :
  `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1 claude --model fable`
  Une fois activées, un sous-agent que Claude nomme se lance comme coéquipier : c'est pour ça qu'on ne les laisse pas activées en permanence.
- Les workflows dynamiques se lancent avec le mot `ultracode` dans le prompt, ou en demandant « use a workflow ». On garde `/config workflowSizeGuideline=small` ou `medium` tant qu'on n'a pas mesuré le coût d'un essai.
- Avant un gros run : `/usage`, et passer les étapes simples sur Sonnet ou Haiku.

## 1. Jalon 1 : simulation et affichage en parallèle (2 agents)

Dès que la spec fixe l'état exposé par `sb_sim` à Godot (positions, poses, chronos), la simulation et l'affichage avancent en même temps.

```
La spec 001 est validée et l'interface d'état est fixée. Lance en parallèle sim-dev sur le kit de mouvement dans sb_sim, et godot-dev sur l'arène de test et le rendu du stickman en squelette, avec un état factice qui respecte l'interface. Chacun dans son worktree. Quand les deux ont fini, branche le vrai état sur le rendu, puis demande au reviewer de relire les deux contre la spec 001.
```

## 2. Relecture d'une PR critique (équipe de 3)

Pour toute PR qui touche au réseau, au rollback ou aux règles d'un jeu.

```
Crée une équipe de 3 relecteurs pour la PR #<n>, chacun en lecture seule et sur Opus :
- un sur le déterminisme de sb_sim (flottants, collections, horloge, tirage, taille de l'état) ;
- un sur le rollback et le réseau (sauvegarde et restauration de l'état, délai d'entrée, test de synchronisation) ;
- un sur la conformité aux fiches du prototype et à l'étude game feel (valeurs, durées en images, fenêtres).
Chacun rend ses points avec fichier et ligne, sans le style. Fais la synthèse et classe par gravité.
```

## 3. Chasse à une désynchronisation (équipe à hypothèses concurrentes)

Quand le test de synchronisation ou un replay de référence échoue et que la cause n'est pas évidente.

```
Le test de synchronisation échoue sur <jeu> à partir du pas <n>. Crée une équipe de 4 enquêteurs, chacun avec une hypothèse : ordre de parcours d'une collection, état non sauvegardé par le rollback, calcul dépendant de la plateforme, entrée appliquée au mauvais pas. Qu'ils essaient de réfuter les hypothèses des autres. Garde celle qui survit, puis écris le test qui la reproduit avant toute correction.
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
ultracode: pour chaque mini-jeu, enregistre 5 secondes en mode Movie Maker de Godot, puis fais vérifier chaque capture par un agent contre docs/guide-de-style : couleurs réservées, échelle du stickman, décor qui imite un signal de jeu, lisibilité à 8 joueurs.
```

## Ce qu'on ne fait pas

- Un « studio » de dizaines d'agents permanents : plus de coordination, pas plus de qualité.
- Deux agents qui modifient le même fichier en même temps : on découpe par crate ou par dossier.
- Un essaim pour une tâche séquentielle ou une petite correction : une session suffit.

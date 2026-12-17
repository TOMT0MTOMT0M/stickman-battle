# Session de lancement — prompts à copier

Ce soir : aucune ligne de code de jeu. On sort de la session avec l'ADR 0002, la spec 001 (jalon 1 : kit de mouvement) découpée en tâches, et les questions de design pour Hugo.

## Session 1 — Fable en orchestrateur, mode plan

Lancer depuis la racine du dépôt :

```
claude --model fable --permission-mode plan
```

Prompt :

```
On démarre Stickman Battle. Lis CLAUDE.md, les docs de Hugo dans docs/gdd/ (GDD, fiches du prototype, comparatif, roadmap, dossier de janvier), docs/guide-de-style.md, docs/recherches-2026-12.md et les ADR existants (0001 stack Godot + Rust, 0003 échelle et hitbox, 0004 périmètre v1).

Objectif de cette session : préparer le jalon 1, sans écrire de code.

1. Avec l'agent architecte, rédige via /adr l'ADR 0002 : les règles de déterminisme de sb_sim (virgule fixe ou entiers en sous-pixels comme dans les fiches, collections, tirage à graine, taille de l'état, 60 pas par seconde) et comment l'outillage les fait respecter (clippy, tests, CI Windows + Linux).
2. Relis les ADR 0001, 0003 et 0004 et signale ce qui contredit les docs de Hugo.
3. Via /spec, écris la spec 001 : le jalon 1 de Hugo (docs/gdd/Equipe outils et jalons.pdf). Le kit de mouvement dans sb_sim avec les valeurs exactes des fiches du prototype et les règles de mouvement de l'étude game feel (gravité réduite au sommet, correction de coin), et un affichage Godot minimal (arène de test, stickman dessiné en squelette, zoom de l'ADR 0003, clavier et manette). Découpe en tâches d'une demi-journée au plus (agent, dépendances, vérification). La première tâche crée le workspace Cargo, le projet Godot et la CI.
4. Relève les contradictions restantes entre les docs de Hugo. Classe-les : celles qui relèvent du design (questions pour Hugo) et celles qui sont techniques (propose une réponse, je trancherai).

Présente-moi le plan avant d'écrire quoi que ce soit.
```

## Session 1 bis — relecture (même session, après validation du plan)

```
Demande au reviewer de relire docs/specs/001-* contre les fiches du prototype de Hugo (kit de mouvement), le GDD (Besoins techniques imposés par le design) et les ADR 0001 et 0002. Ignore le style : seulement les manques, les contradictions et les critères non vérifiables.
```

## Clôture

```
Résume en 10 lignes ce qui a été décidé ce soir, ce qui reste ouvert, et la première tâche à lancer à la prochaine session. Puis crée une branche docs/kickoff, commit les ADR et la spec, et ouvre une PR vers main avec gh.
```

Puis `/usage` pour voir ce que la session a consommé.


## Réponses de Hugo du 17 décembre 2026

À prendre en compte dans la spec 001 et la liste des contradictions :

1. **Trails** : on peut ajouter des éléments de décor (murs intérieurs, zones hachurées), mais **pas de bonus jaunes à ramasser**. Les zones rouge-orangé vues sur la maquette ne sont pas tranchées : dans nos règles, le rouge-orangé veut dire danger, donc c'est soit une vraie règle de danger, soit à retirer.
2. **Dash** : même zone de touche que debout. Il est plus dur à toucher uniquement parce qu'il est rapide (voir ADR 0003).
3. **Flow** : **un seul fantôme à la fois**, choisi par le joueur, et **uniquement en mode solo**.
4. Hugo a pris note de la tête à 18 % et de la palette turquoise et rose.

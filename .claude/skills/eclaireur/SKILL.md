---
name: eclaireur
description: Envoyer l'éclaireur, l'aide d'une direction de Stickman Battle qui ne code pas le jeu - recherche web, lecture du code et des docs de Hugo, mini-essai jetable, choix entre deux pistes. À utiliser avant un lot sur une technique inconnue, après deux tentatives ratées du même défaut, ou quand un agent bute sur une question.
---

# Éclaireur

L'éclaireur est un agent d'aide, en plus des agents qui produisent. Il répond à une question ; il ne touche pas au jeu. Sa définition : `.claude/agents/eclaireur.md`.

## Quand l'envoyer

- **Avant** un lot qui repose sur ce que personne n'a encore pratiqué dans le projet : une fonction de GGRS, du relais Steam ou de la crate `steamworks`, de gdext, de Godot ; une façon de faire le rollback d'un état, un format de replay.
- **Après deux tentatives ratées** du même défaut : on arrête d'essayer et on fait chercher la cause. Pour une désynchronisation, préférer la chasse à hypothèses de `SWARM.md`.
- **Pour trancher** entre deux pistes avant d'en coder une.
- **Pour retrouver ce que disent les docs de Hugo** (GDD, fiches, étude game feel, réponses datées) sur un point précis, avec la page.

## Quand ne pas l'envoyer

- La réponse tient en deux ou trois appels d'outils : fais-le toi-même.
- Pour répondre à une question de design à la place de Hugo.
- Pour relire un changement (`reviewer`) ou noter une image (`juge`).
- Pour décider d'une architecture : c'est l'`architecte`, et un ADR.
- En permanence, « au cas où ».

## Comment

1. Écris **une** question, avec ce qui a été essayé, ce qui est exclu, et ce que tu feras de la réponse.
2. Lance l'agent `eclaireur` (Sonnet). Un seul à la fois par direction.
3. Sa note arrive dans `.studio/eclaireur/<sujet>.md`. Lis son degré de certitude : un point « supposé » n'est pas un fait.
4. Ce qui vaut pour tout le projet entre dans git par la branche du lot : `docs/recherches-<année>-<mois>.md`, ou l'ADR concerné.

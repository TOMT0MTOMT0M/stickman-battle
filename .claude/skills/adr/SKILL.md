---
name: adr
description: Consigne une décision technique durable dans docs/adr/ (Architecture Decision Record). Utiliser dès qu'on choisit une bibliothèque, un format, un protocole ou une règle d'architecture.
---

# Écrire un ADR

1. Regarde les ADR existants dans `docs/adr/` : numéro suivant, et vérifie qu'aucun ne traite déjà la question.
2. Crée `docs/adr/NNNN-titre-court.md` à partir de `docs/adr/0000-modele.md`.
3. Reste court (une page) : contexte, décision, alternatives écartées avec la raison, conséquences (ce que ça rend facile, ce que ça rend difficile).
4. Statut « Proposé ». Seul Tom passe un ADR en « Accepté ».
5. Si la décision en remplace une autre, passe l'ancien ADR en « Remplacé par NNNN » sans effacer son contenu.

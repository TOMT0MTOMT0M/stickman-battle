# Planches Gemini : poses à reprendre en code

Planches générées par Tom dans l'appli Gemini le 21/12/2026 avec les prompts de `docs/animations/prompts-gemini.md` et les références de ce dossier. Elles sont dans `planches/` (réduites à 1 400 px). Les numéros d'image se lisent de gauche à droite, puis de haut en bas.

Ce sont des **références visuelles** : on reprend les poses retenues dans les kits (`anim_kit.rs`, `sabre_display.rs`) en gardant les règles du guide de style (boîte du corps, durées, lame de 48 px ou 58 px pour le plongeant). Aucun choix de cette page ne change une règle de jeu.

| Planche | À reprendre | À ne pas reprendre ou à corriger en code |
| --- | --- | --- |
| Respiration | rien : faite directement en code (poitrine qui monte et descend, bras qui oscillent) | Gemini dessine une marche sur place |
| `idle-run` (arrêt → course) | 1 à 3 (poussée, buste très penché), 4, 5, 8, 9 (contact et pleine foulée) | 6, 10, 11 (passages tassés, membres éloignés devant) ; la boucle ne tombe pas juste : cycle interpolé par le kit |
| `run-stop` (course → arrêt) | 2 et 3 (pied planté loin devant, buste en arrière, bras devant) ; 4 (retour vers l'avant, à pousser un peu plus) | 5 à 8 presque identiques : une seule gardée, arrêt en 3 images |
| `idle-jump` (saut) | 2 (anticipation accroupie), 3 à 5 (détente étirée, bras en haut), 11 (écrasement, mains vers le sol) | 6 à 8 (on dirait une marche en l'air) : sommet refait plus suspendu |
| `jump-double` (double saut) | 4 et 5 (boule serrée), 6 et 7 (salto), 9 et 10 (réouverture étirée) | 8 (ouverture maladroite). Le salto complet n'a jamais été décidé : à valider avec Hugo, la boule seule suffit |
| `fall-land` (atterrissage) | 2 (chute, bras levés), 6 (écrasement) | l'écrasement doit tomber dès le contact ; retour à la pose debout en 3 ou 4 images avec un petit dépassement |
| `idle-dash` (dash, 2e version) | 3 à 7 (une seule ligne, jambes serrées, bras rabattus, poussière), 8 (freinage) | corps presque horizontal : l'inclinaison est limitée par la boîte debout de 28 × 96 (ADR 0003) ; dépasser la boîte serait une décision de Hugo |
| `run-slide` (glissade au sol) | 3 et 4 (chute vers le sol), 4 à 8 (accroupi bas, compact, pied devant), 9 et 10 (relevé en course) | la jambe tendue dépasse la largeur d'un stickman debout (boîte de 28 × 48) : la replier |
| `wall-slide-jump` (glissade au mur, saut mural) | 6 et 7 (ramassé contre le mur), 8 à 10 (poussée diagonale, bras lancés) ; dans 1 à 5 : main plaquée, bras libre ouvert, poussière | 1 à 5 : pieds à plat contre le mur, il a l'air de grimper ; jambes qui pendent le long du mur |
| `ceiling-hang` (accroche au plafond) | 1 et 9 (prise à deux mains), jambes en balancier, 10 (lâcher) | bras trop courts (tête contre le plafond) : pendre bras tendus ; la main qui avance doit aller attraper le plafond plus loin |
| Garde | rien : on garde la garde du jeu, validée par Hugo ; au plus un léger balancement en code | main à la hanche, épée dans la main du fond, jambes en marche |
| `garde-coup` (attaque) | 2 et 3 (préparation, épée loin en arrière), 5 à 7 (fente : jambes et buste), 8 à 11 (récupération) | 4 (bras et épée derrière la tête) ; bras du coup tendu à hauteur d'épaule : on garde le bras validé par Hugo (plus bas, plié) ; traînée gris foncé au lieu de claire |
| `garde-parade` (parade) | 2 à 5 (lame verticale d'un coup, tenue) | ajouter le léger pas en arrière du guide |
| `parade-ratee` (parade ratée) | 5 à 7 (déséquilibre vers l'avant, lame qui part vers le bas) | les pieds bougent (Hugo : immobile) ; bras libre au-delà des 6 px hors de la boîte ; déséquilibre à réduire (« léger ») |
| `coup-etourdi` (coup paré → étourdi) | 3 (épée arrachée), 4 à 10 (déséquilibre figé, lame basse en arrière) | pousser un peu plus le recul de la tête à l'impact |
| `garde-choc` (choc) | 2 (lame arrêtée net), 3 à 5 (corps qui part en arrière) | le recul lui-même vient de la simulation |
| `saut-plongeant` (plongeant) | 4 (prise à deux mains au sommet), 5 à 9 (lame le long de l'avant, pointe sous les pieds), 10 (réception accroupie) | lame à 58 px (guide) |
| `touche` (touché) | 2 (flash blanc, tête en arrière), 3 et 4 (repoussé, jambe en l'air) | 6 à 8 : assombri au lieu de transparent ; en jeu, c'est le clignotement codé qui s'applique |
| `desarme` (désarmé) | 3 (épée arrachée, bras projeté), 4 à 7 (titube) | 8 à 10 (poings levés) : une garde à mains nues suggère qu'on peut se battre sans épée ; pose à valider avec Hugo |

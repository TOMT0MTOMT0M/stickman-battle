# Kits d'animation de transition

Neuf propositions d'habillage pour les transitions entre les mouvements du stickman (déplacement et Sabre), écrites par trois agents qui n'ont pas communiqué entre eux. Aucune ne change une règle, une durée, une fenêtre ou une boîte : la preuve est à la fin de chaque `.md`. Les écoles, traités et maîtres cités dans les kits sont inventés, à la demande de Tom. Rien ici n'est classé ni choisi : c'est Tom qui choisit.

Chaque kit a trois fichiers : la fiche (`.md`), la page de démonstration (`.html`, à ouvrir directement dans un navigateur, sans réseau) et un gif qui enchaîne toutes ses transitions, le nom de chacune affiché en haut de l'image.

| Agent | Kit | Parti pris | Fiche | Démo | Gif |
|---|---|---|---|---|---|
| A | Encre de seiche | Le corps arrive tout de suite à sa pose ; la pose quittée reste dessous comme une empreinte d'encre qui fuse puis se rétracte en séchant. | [md](agent-a/kit-1-encre-seiche.md) | [html](agent-a/kit-1-encre-seiche.html) | [gif](gifs/agent-a-kit-1-encre-seiche.gif) |
| A | Chromatophores | Rien ne reste dans le monde : les membres se courbent puis se tendent en ressort, et des bandes sombres courent sur la peau depuis l'articulation qui mène le geste. | [md](agent-a/kit-2-chromatophores.md) | [html](agent-a/kit-2-chromatophores.html) | [gif](gifs/agent-a-kit-2-chromatophores.gif) |
| A | Papier plié | Un pantin de papier mouillé qui change de pose par crans (dépassement, rebond, pose exacte) et laisse un pli qui se détend à chaque articulation qui a tourné. | [md](agent-a/kit-3-papier-plie.md) | [html](agent-a/kit-3-papier-plie.html) | [gif](gifs/agent-a-kit-3-papier-plie.gif) |
| B | Aiguillage | La pose d'arrivée est posée entière à l'image 1, la dépasse un peu puis se verrouille en 4 images, avec des étincelles et des rails gris en traits droits. | [md](agent-b/kit-1-aiguillage.md) | [html](agent-b/kit-1-aiguillage.html) | [gif](gifs/agent-b-kit-1-aiguillage.gif) |
| B | Givre | Le squelette n'est jamais retouché : la transition passe par la matière autour du corps (haleine qui gèle et tombe, givre qui pousse sur l'immobile et casse au mouvement). | [md](agent-b/kit-2-givre.md) | [html](agent-b/kit-2-givre.html) | [gif](gifs/agent-b-kit-2-givre.gif) |
| B | Attelage | Le corps est un convoi : ce qui doit se lire de l'état d'arrivée est en place à l'image 1, les autres segments suivent avec une image de retard par rang. | [md](agent-b/kit-3-attelage.md) | [html](agent-b/kit-3-attelage.html) | [gif](gifs/agent-b-kit-3-attelage.gif) |
| C | Estomac | Le corps prend la pose d'arrivée à l'image 1 ; la tête, les bras libres et une « bulle d'estomac » arrivent après, sur des ressorts amortis. | [md](agent-c/kit-1-estomac.md) | [html](agent-c/kit-1-estomac.html) | [gif](gifs/agent-c-kit-1-estomac.gif) |
| C | Contremarche | Le corps reste exactement celui du jeu ; le passé reste derrière lui en escalier, par échos creux de la pose de départ qui descendent d'une marche toutes les deux images. | [md](agent-c/kit-2-contremarche.md) | [html](agent-c/kit-2-contremarche.html) | [gif](gifs/agent-c-kit-2-contremarche.gif) |
| C | Rampe | La main libre reste accrochée au point où elle était, comme à une rampe invisible, puis lâche ; la pointe du pied sonde le vide et chaque contact laisse une trace grise. | [md](agent-c/kit-3-rampe.md) | [html](agent-c/kit-3-rampe.html) | [gif](gifs/agent-c-kit-3-rampe.gif) |

## Comment les gifs sont faits

Chaque gif est une capture du canvas de la page de démonstration, telle que son auteur l'a écrite, pilotée par ses propres commandes (sélecteur, pause, image suivante) dans Chrome sans affichage. Une image du gif est une image de simulation, jouée à 30 ms, soit environ la moitié de la vitesse du jeu.

- Agents B et C : chaque transition est la boucle que joue la page, coupée à 90 images au plus (seule l'attente de l'agent C, longue de 300 images, est raccourcie).
- Agent A : les scénarios de ses pages sont longs ; le gif garde, pour chaque transition, la fenêtre où la page la signale comme active, avec 18 images avant et 30 après.
- Agents B et C en 640 px de large, agent A en 480 px (son fond quadrillé défile et pèse lourd).

## Points laissés ouverts par les auteurs

Les fichiers du projet ne donnent pas les poses du Sabre ni la longueur de la lame : chaque agent en propose une version (lame de 80 px pour A, 42 px pour B, 60 px pour C). Les états joués dans les démos sont imités en JavaScript à partir des valeurs des ADR et de la spec 003, pas produits par `sb_sim`. Chaque `.md` liste ses hypothèses.

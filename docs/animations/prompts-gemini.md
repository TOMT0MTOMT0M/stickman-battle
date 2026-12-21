# Prompts Gemini pour les animations de référence

But : obtenir de Gemini une **planche d'images clés** pour chaque transition « état de base → action → retour ». Le script `scripts/animations/gemini_gif.py` assemble ensuite la planche en GIF. Ce GIF n'est **qu'une référence visuelle** : l'animation est ensuite refaite en code (kits souple, sec et lourd, `anim_kit.rs` et `sabre_display.rs`). Les durées en jeu restent celles des fiches et du guide de style. Rien de ce qui sort de Gemini n'entre tel quel dans le jeu.

Les prompts sont en anglais, parce que le modèle d'image les suit mieux ainsi. Chaque prompt = le **bloc de style commun** + le bloc propre à la transition. Le script les colle automatiquement.

Utilisation (la clé est dans `.env`, ignoré par git, variable `GEMINI_API_KEY`) :

```powershell
python scripts/animations/gemini_gif.py idle-run garde-coup
```

```powershell
python scripts/animations/gemini_gif.py --all
```

Résultat dans `target/animations-gemini/` (hors dépôt) : la planche (`<id>.png`), les images découpées et le GIF (`<id>.gif`).

Images de référence à joindre à chaque prompt (le script les joint tout seul) :

| Image | Pour |
| --- | --- |
| `art/nanobanana/refs/01.jpg`, planche 01b du stickman, validée | toutes les animations |
| `art/nanobanana/refs/02.jpg`, kit de mouvement | le mouvement. Attention : la glissade au mur y est fausse (face au mur) et l'accroche est figée |
| `docs/animations/refs-gemini/04-poses-sabre-en-jeu.png`, capture du jeu validée par Hugo (série 2, n° 11) | le duel au sabre. Ne pas joindre l'ancienne planche 04 : gardes haute et basse supprimées, épées colorées, plongeant refusé |

Le prompt dit à Gemini de ne prendre que le style de ces images, et de suivre le texte de l'action quand une pose diffère.

Ce qui reste fixé par le guide de style, même pour un rendu plus soigné : proportions de la planche 01b (tête pleine à 18 %, trait de 6 px), membres du côté éloigné assombris de 30 %, une seule couleur de joueur, aucun rouge-orangé ni jaune, la boîte du corps (28 × 96 px de simulation debout, 28 × 48 en glissade), lame de 48 px (58 px pour le plongeant).

## Bloc de style commun

```text id=style
Create a single sprite sheet image for a 2D game animation reference.

REFERENCES: use the attached images only as the style reference for the character (proportions, line thickness, head size, colors, darker far-side limbs). When a pose in the attached images differs from the ACTION text below, follow the ACTION text. Do not copy the text labels of the attached images.

LAYOUT: exactly {frames} frames arranged in a grid of {cols} columns and {rows} rows, read left to right then top to bottom. Every cell is the same size, with the same camera, the same scale and the same ground line at the same height in every cell. The character stays centered horizontally in each cell unless the motion itself carries it forward. No borders, no frame numbers, no text, no labels, no arrows anywhere in the image.

BACKGROUND: perfectly flat solid color #1E2230 in every cell (no gradient, no texture, no shadow on the background). The ground, when needed, is a thin flat line in #F2F2F2.

CHARACTER: a minimalist stickman seen strictly from the side (profile), facing right. Proportions measured on the total height: solid round filled head about 18% of the height, a visible neck about 6%, one straight torso line about 37%, legs about 39% with a slight bend at the knee, arms about 33% from shoulder to hand with a visible elbow, a short foot line pointing forward. All limbs are lines of constant thickness (about 4.5% of the height) with rounded ends. Body color: cyan #22D3EE. The limbs on the far side are the same cyan darkened by about 30% (#1894A7), fully opaque, drawn behind the near limbs. No face, no clothes, no outline, no gradient, no glow. Only two colors on the character: #22D3EE and #1894A7. Never use red, orange or yellow anywhere.

ANIMATION STYLE: polished, snappy, readable at a glance, in the spirit of high-quality hand-keyed 2D animation: clear anticipation, strong silhouettes, arcs, overlap and follow-through, squash and stretch on the whole body (never on the head, which keeps its size). The pose changes immediately on the input, with no slow start. Keep every pose inside a narrow body-sized box: the body never gets much wider than a standing stickman, except arms that may stick out slightly.

{specific}
```

## Mouvement (état de base : debout, immobile)

```text id=idle
ACTION: idle breathing loop, standing still. 8 frames. Subtle: the chest rises and falls, the arms sway a little, the weight shifts slightly from one foot to the other. Frame 8 must loop seamlessly into frame 1.
```

```text id=idle-run
ACTION: from standing still to full-speed run, then two run cycles. 12 frames. Frames 1-3: lean forward and push off, reaching full speed by frame 3 (no slow start, no sliding). Frames 4-12: a fast, energetic run cycle with clear contact, down, passing and up poses, arms pumping opposite to the legs, torso leaning forward. The run cycle part must loop.
```

```text id=run-stop
ACTION: from full-speed run to standing still. 8 frames. A short, firm stop in 3 frames: the front foot plants, the body leans back slightly, then settles into the standing pose with a small overshoot and recovery. No long skid.
```

```text id=idle-jump
ACTION: from standing to a full jump and back to standing. 12 frames. Frame 1 standing; frame 2 crouch anticipation; frame 3 take-off with the whole body stretched upward and arms thrown up; frames 4-6 rising, body still stretched; frames 7-8 apex, slightly relaxed (a floaty moment); frames 9-10 falling, legs reaching down; frame 11 landing with a strong squash, hands toward the ground; frame 12 back to standing.
```

```text id=jump-double
ACTION: a first jump followed by a mid-air double jump. 10 frames. Frames 1-3: rising from a first jump, body stretched, arms up. Frame 4: the double jump starts and must be instantly readable: the stickman tucks into a tight ball, knees against the chest, arms around the knees. Frames 5-7: the ball does one full forward somersault while rising. Frames 8-10: it opens up again into a stretched rising pose. The ball is clearly different from the first jump.
```

```text id=fall-land
ACTION: falling then landing. 8 frames. Frames 1-3: falling, legs reaching down, arms up and out for balance. Frame 4: touch-down. Frames 5-6: strong squash, knees bent, hands toward the ground, body compressed. Frames 7-8: recover to standing with a slight overshoot.
```

```text id=idle-dash
ACTION: a fast horizontal dash from standing, then recovery. 10 frames. Frame 1 standing; frame 2 one-frame anticipation (slight crouch backward); frames 3-7 the dash: the whole body stretched into one straight line pointing forward, arms swept back, legs together, with 3 small round grey puffs of dust (#8A90A0) left behind at the feet; frames 8-10 braking and returning to standing. The character moves to the right across the cells during the dash.
```

```text id=run-slide
ACTION: from running to a ground slide, then standing up. 10 frames. Frames 1-2: running; frame 3: drop down; frames 4-8: sliding very low and compact, crouched (NOT lying down), feet first, knees bent, one hand trailing near the ground, the body no taller than half of the standing height and no wider than a standing stickman; frames 9-10: getting back up into a run.
```

```text id=wall-slide-jump
ACTION: sliding down a wall, then jumping off it. 10 frames. A vertical wall in flat #F2F2F2 stands at the right edge of every cell. Frames 1-5: the stickman slides down the wall, seen from the side (NOT facing the wall as if climbing): his back and shoulder toward the open space, the near hand pressed flat against the wall, knees slightly bent, small grey dust puffs (#8A90A0) coming off the wall. Frames 6-7: he coils against the wall. Frames 8-10: a strong, clear push away from the wall, body stretched diagonally up and to the left, arms thrown forward.
```

```text id=ceiling-hang
ACTION: hanging from a ceiling and moving hand over hand. 10 frames. A horizontal ceiling in flat #F2F2F2 runs along the top of every cell. Frame 1: grabbing the ceiling with both hands, body hanging below. Frames 2-9: moving to the right hand over hand, one arm reaching forward and gripping while the other releases, the body swinging slightly like a pendulum, legs following with a little delay. Frame 10: letting go and starting to fall.
```

## Duel au sabre (état de base : la garde)

Pour tout le duel, ajouter au personnage une lame : un trait droit gris très clair (#D9DEE8), longueur environ la moitié de la hauteur du stickman (48/96), avec une petite garde transversale. Ce bloc est ajouté automatiquement aux prompts du sabre.

```text id=sword
SWORD: the stickman holds a thin straight sword: a single light grey line (#D9DEE8) about half of the stickman's height long, with a tiny crossguard at the hand. The sword is a single straight line of constant thickness, slightly thinner than the limbs. The sword is held in the near hand unless told otherwise. GUARD POSE (base state): the sword hand just below the shoulder, the sword pointing forward and upward in a diagonal in front of the body, toward the opponent on the right; feet apart, knees slightly bent, free arm relaxed behind.
```

```text id=garde
ACTION: the guard as an idle loop. 8 frames. Light weight shifts, the sword tip moving very slightly, always readable as the same guard. Frame 8 must loop seamlessly into frame 1.
```

```text id=garde-coup
ACTION: guard, wind-up, strike, recovery, back to guard. 12 frames. Frame 1: guard. Frames 2-4: wind-up: the sword is pulled far back over the shoulder, body coiled, clearly different from the guard. Frame 5: the strike, an explosive forward slash at head-and-chest height with the arm extended but the elbow slightly bent, the torso leaning forward and the legs in a lunge; add a single subtle pale motion arc (#D9DEE8 at low opacity) behind the blade. Frames 6-7: the strike pose holds. Frames 8-11: recovery, the arm comes back, the body recenters. Frame 12: guard.
```

```text id=garde-parade
ACTION: guard, parry, back to guard. 8 frames. Frame 1: guard. Frame 2: the sword snaps to vertical in front of the body, blade up, with a slight step back. Frames 3-5: the parry holds, firm and readable. Frames 6-8: back to guard.
```

```text id=parade-ratee
ACTION: a missed parry. 10 frames. Frames 1-3: the parry pose (vertical sword in front of the body). Frames 4-9: nothing hit it: the stickman loses his balance slightly, stays in place without moving his feet, torso tipping, free arm flailing a little, sword drifting off line. Clearly vulnerable but different from a stun. Frame 10: back to guard.
```

```text id=coup-etourdi
ACTION: an attacker whose strike gets parried, then stunned. 12 frames. Frames 1-2: the strike pose (sword extended forward). Frame 3: the blade is knocked back hard: the arm flies back, the head and torso snap backward. Frames 4-10: a strong, unmistakable off-balance pose, frozen in place: knees buckling, torso bent back, sword arm thrown back and low, small wobble. It must never look like a wind-up. Frames 11-12: back to guard.
```

```text id=garde-choc
ACTION: two blades clash and the stickman is pushed back. 10 frames. Frame 1: strike pose. Frame 2: the clash: the blade stops dead, the torso and head recoil slightly. Frames 3-7: a fast backward slide on the ground, feet together, sliding to the left across the cells, the body leaning forward against the push. Frames 8-10: regaining the guard.
```

```text id=saut-plongeant
ACTION: a jump into a plunging attack. 10 frames. Frames 1-3: jumping up from the guard. Frame 4: at the apex, both hands grab the sword in front of the body. Frames 5-9: diving down, the sword held with both hands pointing straight down along the front of the body, the tip clearly below the feet; this sword is longer than usual (about 60% of the stickman's height). The blade never crosses the body. Frame 10: landing with a squash, sword tip touching the ground in front of the feet.
```

```text id=touche
ACTION: getting hit. 8 frames. Frame 1: guard. Frame 2: impact: the whole stickman flashes pure white (#FFFFFF), head thrown back, torso recoiling. Frames 3-5: pushed back to the left, off balance. Frames 6-8: recovering to guard; during these frames the stickman is semi-transparent (as if blinking), with no color change.
```

```text id=desarme
ACTION: being disarmed. 10 frames. Frames 1-2: guard. Frame 3: the sword is knocked out of the hand and spins away up and to the left (it may leave the cell). Frames 4-10: the stickman stands empty-handed, staggering a little, then raises both empty fists in a defensive stance.
```
</content>
</invoke>

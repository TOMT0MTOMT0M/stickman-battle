# Prompts à coller dans Gemini (Nano Banana)

Mode d'emploi :
- Un nouveau chat par image : un chat qui a déjà généré d'autres images dérive vers elles. Pour retoucher une image, reste dans son chat.
- Joins les images de référence indiquées, dans l'ordre, AVANT d'envoyer le prompt.
- Ordre conseillé : 01 → choisis ta planche → 03 et 04 → 07 → le reste.
- Si Gemini répond par du texte au lieu d'une image, ajoute : « Génère l'image maintenant. »

## 01 — planche-stickman

Aucune image à joindre.

```
Generate one image, aspect ratio 16:9, landscape.

Minimalist 2D competitive party game, clean flat vector look, crisp edges, high contrast, readable at a glance like a competitive 'low graphics settings' config. Characters are stickmen ONLY: thick uniform rounded stroke (about 5 px at 1080p), small solid filled round head (diameter about 18% of the total height), no face, no hands or feet details, no texture, no outline glow. A stickman is about 1/8 of the screen height. Backgrounds are a dark tinted gray with a subtle low-contrast pattern. Solid ground, walls and platforms are flat off-white (#F2F2F2). STRICT COLOR RULE: red-orange (#FF5A1F) is used ONLY for deadly hazards, and a hazard warning zone is drawn as a full-strength red-orange outline with a 30% red-orange fill inside; yellow (#FFD23F) is used ONLY for objectives and targets. Player colors: P1 cyan #22D3EE, P2 blue #3B82F6, P3 violet #8B5CF6, P4 magenta #EC4899, P5 green #22C55E, P6 teal #0EA5A4, P7 pink #F98BC2, P8 lavender #C4B5FD. Decor and UI NEVER use red, orange, amber or yellow hues. Scenery uses low-saturation tints of the background hue, clearly separated by value (a few steps lighter or darker than the background) with clean flat shapes, so the theme reads well while always staying quieter than the off-white platforms, the players, hazards and objectives. UI is white and grays. No particles, no blur, no bloom, no camera shake, no gradients on characters.

Character model sheet on a plain dark tinted gray background (#1E2230). The same stickman shown 5 times in a row, in cyan #22D3EE: front neutral, side idle, side running, side jumping, side crouching. Limbs are single thick strokes with a subtle bend at knees and elbows, small solid round head (about 18% of the total height), torso is one straight stroke. On the left, a thin white vertical ruler marking that the stickman is 130 px tall on a 1080 px tall screen (1/8 of the height). Small white sans-serif labels under each pose: "idle", "course", "saut", "accroupi". Clean technical turnaround sheet, generous spacing.

Avoid: 3D render, photorealism, painterly texture, realistic humans, faces on stickmen, blood, gore, lens flare, heavy glow, watermark, signature, any text not explicitly requested (no player name labels), misspelled words.
```

## 03 — code-couleur

Images à joindre, dans cet ordre : ta 01 choisie

```
Generate one image, aspect ratio 16:9, landscape.

Minimalist 2D competitive party game, clean flat vector look, crisp edges, high contrast, readable at a glance like a competitive 'low graphics settings' config. Characters are stickmen ONLY: thick uniform rounded stroke (about 5 px at 1080p), small solid filled round head (diameter about 18% of the total height), no face, no hands or feet details, no texture, no outline glow. A stickman is about 1/8 of the screen height. Backgrounds are a dark tinted gray with a subtle low-contrast pattern. Solid ground, walls and platforms are flat off-white (#F2F2F2). STRICT COLOR RULE: red-orange (#FF5A1F) is used ONLY for deadly hazards, and a hazard warning zone is drawn as a full-strength red-orange outline with a 30% red-orange fill inside; yellow (#FFD23F) is used ONLY for objectives and targets. Player colors: P1 cyan #22D3EE, P2 blue #3B82F6, P3 violet #8B5CF6, P4 magenta #EC4899, P5 green #22C55E, P6 teal #0EA5A4, P7 pink #F98BC2, P8 lavender #C4B5FD. Decor and UI NEVER use red, orange, amber or yellow hues. Scenery uses low-saturation tints of the background hue, clearly separated by value (a few steps lighter or darker than the background) with clean flat shapes, so the theme reads well while always staying quieter than the off-white platforms, the players, hazards and objectives. UI is white and grays. No particles, no blur, no bloom, no camera shake, no gradients on characters.

In-game screenshot, side view, whole arena visible on screen. Dark navy tinted background (#1B2233) with a faint diagonal line pattern. Off-white floating platforms. Eight stickmen in the eight player colors standing on different platforms, all clearly distinct. One red-orange spinning saw blade (deadly hazard) on a platform edge. A horizontal band of red-orange at 30% opacity across one platform: a warning that a laser will fire there in less than a second. One small yellow ring target floating above the center. At the very bottom, a slim legend strip with flat swatches and tiny white labels: "sol", "danger", "alerte", "objectif", then the 8 player colors labeled "J1" to "J8".

The attached images are references, in this order:
- Attached image 1: stickman design only: proportions, small round head (about 18% of height), stroke thickness. Ignore its background, labels and layout.
Use each reference ONLY for its stated role; the scene is defined by the text above.

Avoid: 3D render, photorealism, painterly texture, realistic humans, faces on stickmen, blood, gore, lens flare, heavy glow, watermark, signature, any text not explicitly requested (no player name labels), misspelled words.
```

## 04 — poses-sabre

Images à joindre, dans cet ordre : ta 01 choisie

```
Generate one image, aspect ratio 16:9, landscape.

Minimalist 2D competitive party game, clean flat vector look, crisp edges, high contrast, readable at a glance like a competitive 'low graphics settings' config. Characters are stickmen ONLY: thick uniform rounded stroke (about 5 px at 1080p), small solid filled round head (diameter about 18% of the total height), no face, no hands or feet details, no texture, no outline glow. A stickman is about 1/8 of the screen height. Backgrounds are a dark tinted gray with a subtle low-contrast pattern. Solid ground, walls and platforms are flat off-white (#F2F2F2). STRICT COLOR RULE: red-orange (#FF5A1F) is used ONLY for deadly hazards, and a hazard warning zone is drawn as a full-strength red-orange outline with a 30% red-orange fill inside; yellow (#FFD23F) is used ONLY for objectives and targets. Player colors: P1 cyan #22D3EE, P2 blue #3B82F6, P3 violet #8B5CF6, P4 magenta #EC4899, P5 green #22C55E, P6 teal #0EA5A4, P7 pink #F98BC2, P8 lavender #C4B5FD. Decor and UI NEVER use red, orange, amber or yellow hues. Scenery uses low-saturation tints of the background hue, clearly separated by value (a few steps lighter or darker than the background) with clean flat shapes, so the theme reads well while always staying quieter than the off-white platforms, the players, hazards and objectives. UI is white and grays. No particles, no blur, no bloom, no camera shake, no gradients on characters.

Using EXACTLY the stickman from the reference image, a sword-duel pose sheet in 2 rows, cyan #22D3EE stickmen on the top row and magenta #EC4899 on the bottom row, dark tinted gray background (#1E2230). Each holds a thin straight sword with a small crossguard. The guard height and the attack height must read at a glance from far away. Top row, 6 poses: "garde haute" (blade held horizontally just above the head, protecting it, knees slightly bent), "garde basse" (crouched, blade angled down in front of the shins, protecting the legs), "préparation haute" (wind-up: sword pulled far back over the shoulder, body coiled, clearly different from the high guard), "préparation basse" (wind-up: sword pulled back low behind the hip), "frappe haute" (horizontal slash at head height, arm fully extended), "frappe basse" (low sweeping slash at knee height). Bottom row, 3 poses: "parade" (blade held vertical in front of the body, slight lean back), "désarmé" (still holding the sword but knocked off balance: sword arm thrown up and back, chest open, leaning backward), "attaque plongeante" (mid-air above the ground, both hands driving the blade straight down below the feet). Labels below each pose in small white sans-serif.

The attached images are references, in this order:
- Attached image 1: stickman design only: proportions, small round head (about 18% of height), stroke thickness. Ignore its background, labels and layout.
Use each reference ONLY for its stated role; the scene is defined by the text above.

Avoid: 3D render, photorealism, painterly texture, realistic humans, faces on stickmen, blood, gore, lens flare, heavy glow, watermark, signature, any text not explicitly requested (no player name labels), misspelled words.
```

## 07 — sword-art-en-jeu (variante 1/3)

Images à joindre, dans cet ordre : ta 01 choisie, ta 04 choisie

```
Generate one image, aspect ratio 16:9, landscape.

Minimalist 2D competitive party game, clean flat vector look, crisp edges, high contrast, readable at a glance like a competitive 'low graphics settings' config. Characters are stickmen ONLY: thick uniform rounded stroke (about 5 px at 1080p), small solid filled round head (diameter about 18% of the total height), no face, no hands or feet details, no texture, no outline glow. A stickman is about 1/8 of the screen height. Backgrounds are a dark tinted gray with a subtle low-contrast pattern. Solid ground, walls and platforms are flat off-white (#F2F2F2). STRICT COLOR RULE: red-orange (#FF5A1F) is used ONLY for deadly hazards, and a hazard warning zone is drawn as a full-strength red-orange outline with a 30% red-orange fill inside; yellow (#FFD23F) is used ONLY for objectives and targets. Player colors: P1 cyan #22D3EE, P2 blue #3B82F6, P3 violet #8B5CF6, P4 magenta #EC4899, P5 green #22C55E, P6 teal #0EA5A4, P7 pink #F98BC2, P8 lavender #C4B5FD. Decor and UI NEVER use red, orange, amber or yellow hues. Scenery uses low-saturation tints of the background hue, clearly separated by value (a few steps lighter or darker than the background) with clean flat shapes, so the theme reads well while always staying quieter than the off-white platforms, the players, hazards and objectives. UI is white and grays. No particles, no blur, no bloom, no camera shake, no gradients on characters.

SCALE IS CRITICAL: characters are SMALL. Each stickman (head to feet) is only about one tenth of the screen height, around 100 px in a 1080 px frame: tiny compared with the arena, much smaller than you would usually draw a main character. Leave large empty spaces around and above them. In-game screenshot of a 1v1 sword duel, side view, 1920x1080 frame. The whole arena is visible and fills most of the screen: a flat off-white floor about 1730 px wide, closed by off-white walls on both sides and an off-white ceiling about 810 px above the floor, with a thin band of background visible around the arena. A cyan stickman in high guard on the left, a magenta stickman in low guard on the right, about 540 px apart, both holding thin one-stroke swords. Above each stickman, a small life bar of 3 segments in its color: cyan has 3 full segments, magenta has 2 full and 1 empty. HUD top center only: the round score "2 - 1" between a cyan dot and a magenta dot. Calm, tense, very readable.

Theme: a Japanese dojo at night, deep plum tinted background (#2A1E2C), unlit off-white paper lanterns and dark wooden beams as flat background shapes, a calligraphy scroll on the back wall.

TEXT RULES: render ONLY the texts written between double quotes, exactly as written, with French accents (é, è, ê, à, ô) preserved and no extra words. Use one clean bold sans-serif font. Any other text area (names, numbers not specified) must be short and plausible, never gibberish.

The attached images are references, in this order:
- Attached image 1: stickman design only: proportions, small round head (about 18% of height), stroke thickness. Ignore its background, labels and layout.
- Attached image 2: sword duel poses and sword drawing only. Ignore labels and layout.
Use each reference ONLY for its stated role; the scene is defined by the text above.

Avoid: 3D render, photorealism, painterly texture, realistic humans, faces on stickmen, blood, gore, lens flare, heavy glow, watermark, signature, any text not explicitly requested (no player name labels), misspelled words.
```

## 07 — sword-art-en-jeu (variante 2/3)

Images à joindre, dans cet ordre : ta 01 choisie, ta 04 choisie

```
Generate one image, aspect ratio 16:9, landscape.

Minimalist 2D competitive party game, clean flat vector look, crisp edges, high contrast, readable at a glance like a competitive 'low graphics settings' config. Characters are stickmen ONLY: thick uniform rounded stroke (about 5 px at 1080p), small solid filled round head (diameter about 18% of the total height), no face, no hands or feet details, no texture, no outline glow. A stickman is about 1/8 of the screen height. Backgrounds are a dark tinted gray with a subtle low-contrast pattern. Solid ground, walls and platforms are flat off-white (#F2F2F2). STRICT COLOR RULE: red-orange (#FF5A1F) is used ONLY for deadly hazards, and a hazard warning zone is drawn as a full-strength red-orange outline with a 30% red-orange fill inside; yellow (#FFD23F) is used ONLY for objectives and targets. Player colors: P1 cyan #22D3EE, P2 blue #3B82F6, P3 violet #8B5CF6, P4 magenta #EC4899, P5 green #22C55E, P6 teal #0EA5A4, P7 pink #F98BC2, P8 lavender #C4B5FD. Decor and UI NEVER use red, orange, amber or yellow hues. Scenery uses low-saturation tints of the background hue, clearly separated by value (a few steps lighter or darker than the background) with clean flat shapes, so the theme reads well while always staying quieter than the off-white platforms, the players, hazards and objectives. UI is white and grays. No particles, no blur, no bloom, no camera shake, no gradients on characters.

SCALE IS CRITICAL: characters are SMALL. Each stickman (head to feet) is only about one tenth of the screen height, around 100 px in a 1080 px frame: tiny compared with the arena, much smaller than you would usually draw a main character. Leave large empty spaces around and above them. In-game screenshot of a 1v1 sword duel, side view, 1920x1080 frame. The whole arena is visible and fills most of the screen: a flat off-white floor about 1730 px wide, closed by off-white walls on both sides and an off-white ceiling about 810 px above the floor, with a thin band of background visible around the arena. A cyan stickman in high guard on the left, a magenta stickman in low guard on the right, about 540 px apart, both holding thin one-stroke swords. Above each stickman, a small life bar of 3 segments in its color: cyan has 3 full segments, magenta has 2 full and 1 empty. HUD top center only: the round score "2 - 1" between a cyan dot and a magenta dot. Calm, tense, very readable.

Theme: a floating stone arena in a virtual sky. The arena is ONE flat stone slab hovering in an open night sky, with a slim stone pillar at each end as the walls and a thin stone lintel spanning above as the ceiling. Pillars and lintel are thin (about a quarter of a stickman's height thick), never a thick frame around the screen. Open sky and empty void are clearly visible all around and below the slab. Only the surfaces you stand on or bounce off are off-white: the top of the floor slab, the inner faces of the pillars, the underside of the lintel; the rest of the stone is dark slate. Background: deep plum tinted sky (#2A1F30) with a faint dot pattern, a few small floating rock islands far away, and faint thin grid lines on the horizon suggesting a virtual world, all in low-saturation tints.

TEXT RULES: render ONLY the texts written between double quotes, exactly as written, with French accents (é, è, ê, à, ô) preserved and no extra words. Use one clean bold sans-serif font. Any other text area (names, numbers not specified) must be short and plausible, never gibberish.

The attached images are references, in this order:
- Attached image 1: stickman design only: proportions, small round head (about 18% of height), stroke thickness. Ignore its background, labels and layout.
- Attached image 2: sword duel poses and sword drawing only. Ignore labels and layout.
Use each reference ONLY for its stated role; the scene is defined by the text above.

Avoid: 3D render, photorealism, painterly texture, realistic humans, faces on stickmen, blood, gore, lens flare, heavy glow, watermark, signature, any text not explicitly requested (no player name labels), misspelled words.
```

## 07 — sword-art-en-jeu (variante 3/3)

Images à joindre, dans cet ordre : ta 01 choisie, ta 04 choisie

```
Generate one image, aspect ratio 16:9, landscape.

Minimalist 2D competitive party game, clean flat vector look, crisp edges, high contrast, readable at a glance like a competitive 'low graphics settings' config. Characters are stickmen ONLY: thick uniform rounded stroke (about 5 px at 1080p), small solid filled round head (diameter about 18% of the total height), no face, no hands or feet details, no texture, no outline glow. A stickman is about 1/8 of the screen height. Backgrounds are a dark tinted gray with a subtle low-contrast pattern. Solid ground, walls and platforms are flat off-white (#F2F2F2). STRICT COLOR RULE: red-orange (#FF5A1F) is used ONLY for deadly hazards, and a hazard warning zone is drawn as a full-strength red-orange outline with a 30% red-orange fill inside; yellow (#FFD23F) is used ONLY for objectives and targets. Player colors: P1 cyan #22D3EE, P2 blue #3B82F6, P3 violet #8B5CF6, P4 magenta #EC4899, P5 green #22C55E, P6 teal #0EA5A4, P7 pink #F98BC2, P8 lavender #C4B5FD. Decor and UI NEVER use red, orange, amber or yellow hues. Scenery uses low-saturation tints of the background hue, clearly separated by value (a few steps lighter or darker than the background) with clean flat shapes, so the theme reads well while always staying quieter than the off-white platforms, the players, hazards and objectives. UI is white and grays. No particles, no blur, no bloom, no camera shake, no gradients on characters.

SCALE IS CRITICAL: characters are SMALL. Each stickman (head to feet) is only about one tenth of the screen height, around 100 px in a 1080 px frame: tiny compared with the arena, much smaller than you would usually draw a main character. Leave large empty spaces around and above them. In-game screenshot of a 1v1 sword duel, side view, 1920x1080 frame. The whole arena is visible and fills most of the screen: a flat off-white floor about 1730 px wide, closed by off-white walls on both sides and an off-white ceiling about 810 px above the floor, with a thin band of background visible around the arena. A cyan stickman in high guard on the left, a magenta stickman in low guard on the right, about 540 px apart, both holding thin one-stroke swords. Above each stickman, a small life bar of 3 segments in its color: cyan has 3 full segments, magenta has 2 full and 1 empty. HUD top center only: the round score "2 - 1" between a cyan dot and a magenta dot. Calm, tense, very readable.

Theme: a clearing in a bamboo forest at night, dark green tinted background (#1C2A24), bamboo stalks as flat vertical background shapes, a large pale moon.

TEXT RULES: render ONLY the texts written between double quotes, exactly as written, with French accents (é, è, ê, à, ô) preserved and no extra words. Use one clean bold sans-serif font. Any other text area (names, numbers not specified) must be short and plausible, never gibberish.

The attached images are references, in this order:
- Attached image 1: stickman design only: proportions, small round head (about 18% of height), stroke thickness. Ignore its background, labels and layout.
- Attached image 2: sword duel poses and sword drawing only. Ignore labels and layout.
Use each reference ONLY for its stated role; the scene is defined by the text above.

Avoid: 3D render, photorealism, painterly texture, realistic humans, faces on stickmen, blood, gore, lens flare, heavy glow, watermark, signature, any text not explicitly requested (no player name labels), misspelled words.
```

## 02 — kit-de-mouvement

Images à joindre, dans cet ordre : ta 01 choisie

```
Generate one image, aspect ratio 16:9, landscape.

Minimalist 2D competitive party game, clean flat vector look, crisp edges, high contrast, readable at a glance like a competitive 'low graphics settings' config. Characters are stickmen ONLY: thick uniform rounded stroke (about 5 px at 1080p), small solid filled round head (diameter about 18% of the total height), no face, no hands or feet details, no texture, no outline glow. A stickman is about 1/8 of the screen height. Backgrounds are a dark tinted gray with a subtle low-contrast pattern. Solid ground, walls and platforms are flat off-white (#F2F2F2). STRICT COLOR RULE: red-orange (#FF5A1F) is used ONLY for deadly hazards, and a hazard warning zone is drawn as a full-strength red-orange outline with a 30% red-orange fill inside; yellow (#FFD23F) is used ONLY for objectives and targets. Player colors: P1 cyan #22D3EE, P2 blue #3B82F6, P3 violet #8B5CF6, P4 magenta #EC4899, P5 green #22C55E, P6 teal #0EA5A4, P7 pink #F98BC2, P8 lavender #C4B5FD. Decor and UI NEVER use red, orange, amber or yellow hues. Scenery uses low-saturation tints of the background hue, clearly separated by value (a few steps lighter or darker than the background) with clean flat shapes, so the theme reads well while always staying quieter than the off-white platforms, the players, hazards and objectives. UI is white and grays. No particles, no blur, no bloom, no camera shake, no gradients on characters.

Using EXACTLY the stickman from the reference image (same proportions, stroke thickness and head), a pose sheet of 8 snappy key poses in 2 rows of 4, cyan #22D3EE on dark tinted gray (#1E2230), each pose labeled below in small white sans-serif: "saut (étirement)", "atterrissage (écrasement)", "dash" (with 3 small flat gray dust puffs behind, and a thin short white bar under the feet showing the dash cooldown, here empty), "glissade murale" (against an off-white wall), "saut mural", "glissade au sol", "accroche plafond" (under an off-white ceiling), "double saut". Strong readable silhouettes like fighting game key frames, at most 2 short motion lines per pose.

The attached images are references, in this order:
- Attached image 1: stickman design only: proportions, small round head (about 18% of height), stroke thickness. Ignore its background, labels and layout.
Use each reference ONLY for its stated role; the scene is defined by the text above.

Avoid: 3D render, photorealism, painterly texture, realistic humans, faces on stickmen, blood, gore, lens flare, heavy glow, watermark, signature, any text not explicitly requested (no player name labels), misspelled words.
```

## 05 — mort-en-eclats

Images à joindre, dans cet ordre : ta 01 choisie

```
Generate one image, aspect ratio 16:9, landscape.

Minimalist 2D competitive party game, clean flat vector look, crisp edges, high contrast, readable at a glance like a competitive 'low graphics settings' config. Characters are stickmen ONLY: thick uniform rounded stroke (about 5 px at 1080p), small solid filled round head (diameter about 18% of the total height), no face, no hands or feet details, no texture, no outline glow. A stickman is about 1/8 of the screen height. Backgrounds are a dark tinted gray with a subtle low-contrast pattern. Solid ground, walls and platforms are flat off-white (#F2F2F2). STRICT COLOR RULE: red-orange (#FF5A1F) is used ONLY for deadly hazards, and a hazard warning zone is drawn as a full-strength red-orange outline with a 30% red-orange fill inside; yellow (#FFD23F) is used ONLY for objectives and targets. Player colors: P1 cyan #22D3EE, P2 blue #3B82F6, P3 violet #8B5CF6, P4 magenta #EC4899, P5 green #22C55E, P6 teal #0EA5A4, P7 pink #F98BC2, P8 lavender #C4B5FD. Decor and UI NEVER use red, orange, amber or yellow hues. Scenery uses low-saturation tints of the background hue, clearly separated by value (a few steps lighter or darker than the background) with clean flat shapes, so the theme reads well while always staying quieter than the off-white platforms, the players, hazards and objectives. UI is white and grays. No particles, no blur, no bloom, no camera shake, no gradients on characters.

Three-frame sequence from left to right, separated by thin gray vertical lines, dark tinted gray background (#1E2230). Frame 1: a magenta stickman frozen at the instant of being hit, a short white impact line. Frame 2: the stickman breaking apart into its own separate straight line segments (limbs, torso, head) flying outward in different directions with slight rotation. Frame 3: the same segments scattered and fading to 30% opacity. No blood, and no particles other than the body's own segments. Labels below the frames: "0 ms", "200 ms", "500 ms".

The attached images are references, in this order:
- Attached image 1: stickman design only: proportions, small round head (about 18% of height), stroke thickness. Ignore its background, labels and layout.
Use each reference ONLY for its stated role; the scene is defined by the text above.

Avoid: 3D render, photorealism, painterly texture, realistic humans, faces on stickmen, blood, gore, lens flare, heavy glow, watermark, signature, any text not explicitly requested (no player name labels), misspelled words.
```

## 06 — flow-en-jeu (variante 1/2)

Images à joindre, dans cet ordre : ta 01 choisie, ta 03 choisie

```
Generate one image, aspect ratio 16:9, landscape.

Minimalist 2D competitive party game, clean flat vector look, crisp edges, high contrast, readable at a glance like a competitive 'low graphics settings' config. Characters are stickmen ONLY: thick uniform rounded stroke (about 5 px at 1080p), small solid filled round head (diameter about 18% of the total height), no face, no hands or feet details, no texture, no outline glow. A stickman is about 1/8 of the screen height. Backgrounds are a dark tinted gray with a subtle low-contrast pattern. Solid ground, walls and platforms are flat off-white (#F2F2F2). STRICT COLOR RULE: red-orange (#FF5A1F) is used ONLY for deadly hazards, and a hazard warning zone is drawn as a full-strength red-orange outline with a 30% red-orange fill inside; yellow (#FFD23F) is used ONLY for objectives and targets. Player colors: P1 cyan #22D3EE, P2 blue #3B82F6, P3 violet #8B5CF6, P4 magenta #EC4899, P5 green #22C55E, P6 teal #0EA5A4, P7 pink #F98BC2, P8 lavender #C4B5FD. Decor and UI NEVER use red, orange, amber or yellow hues. Scenery uses low-saturation tints of the background hue, clearly separated by value (a few steps lighter or darker than the background) with clean flat shapes, so the theme reads well while always staying quieter than the off-white platforms, the players, hazards and objectives. UI is white and grays. No particles, no blur, no bloom, no camera shake, no gradients on characters.

SCALE IS CRITICAL: characters are SMALL. Each stickman (head to feet) is only about one tenth of the screen height, around 100 px in a 1080 px frame: tiny compared with the arena, much smaller than you would usually draw a main character. Leave large empty spaces around and above them. In-game screenshot of a speedrun parkour game, side view. A cyan player stickman in mid dash-jump, with a thin white dash-cooldown bar under its feet, half full. Three semi-transparent ghost stickmen (blue, violet, green at 35% opacity, no names) slightly ahead and behind. The level shows two clearly readable routes: a safe lower route with simple off-white platforms, and a faster upper route with a pair of close walls for wall-jumping and a ceiling section to run under. A few red-orange spike strips on the lower route. A yellow finish flag at the far right. HUD: top center a large timer "00:23.481" and just under it a small split "-0.32" in white; top right four small medal times "BRONZE 0:40", "ARGENT 0:33", "OR 0:27", "??? " (the creator time stays hidden until gold). Nothing else on the play area.

Theme: an abstract training facility, dark teal tinted background (#1C2A2A) with a faint grid pattern and a few subtle light-gray chevron decals on walls.

TEXT RULES: render ONLY the texts written between double quotes, exactly as written, with French accents (é, è, ê, à, ô) preserved and no extra words. Use one clean bold sans-serif font. Any other text area (names, numbers not specified) must be short and plausible, never gibberish.

The attached images are references, in this order:
- Attached image 1: stickman design only: proportions, small round head (about 18% of height), stroke thickness. Ignore its background, labels and layout.
- Attached image 2: color code only: platform white, hazard red-orange, warning zone, yellow objective, the 8 player colors. Do NOT reuse its scenery (cranes, metal trusses, scaffolding), its layout or its legend.
Use each reference ONLY for its stated role; the scene is defined by the text above.

Avoid: 3D render, photorealism, painterly texture, realistic humans, faces on stickmen, blood, gore, lens flare, heavy glow, watermark, signature, any text not explicitly requested (no player name labels), misspelled words.
```

## 06 — flow-en-jeu (variante 2/2)

Images à joindre, dans cet ordre : ta 01 choisie, ta 03 choisie

```
Generate one image, aspect ratio 16:9, landscape.

Minimalist 2D competitive party game, clean flat vector look, crisp edges, high contrast, readable at a glance like a competitive 'low graphics settings' config. Characters are stickmen ONLY: thick uniform rounded stroke (about 5 px at 1080p), small solid filled round head (diameter about 18% of the total height), no face, no hands or feet details, no texture, no outline glow. A stickman is about 1/8 of the screen height. Backgrounds are a dark tinted gray with a subtle low-contrast pattern. Solid ground, walls and platforms are flat off-white (#F2F2F2). STRICT COLOR RULE: red-orange (#FF5A1F) is used ONLY for deadly hazards, and a hazard warning zone is drawn as a full-strength red-orange outline with a 30% red-orange fill inside; yellow (#FFD23F) is used ONLY for objectives and targets. Player colors: P1 cyan #22D3EE, P2 blue #3B82F6, P3 violet #8B5CF6, P4 magenta #EC4899, P5 green #22C55E, P6 teal #0EA5A4, P7 pink #F98BC2, P8 lavender #C4B5FD. Decor and UI NEVER use red, orange, amber or yellow hues. Scenery uses low-saturation tints of the background hue, clearly separated by value (a few steps lighter or darker than the background) with clean flat shapes, so the theme reads well while always staying quieter than the off-white platforms, the players, hazards and objectives. UI is white and grays. No particles, no blur, no bloom, no camera shake, no gradients on characters.

SCALE IS CRITICAL: characters are SMALL. Each stickman (head to feet) is only about one tenth of the screen height, around 100 px in a 1080 px frame: tiny compared with the arena, much smaller than you would usually draw a main character. Leave large empty spaces around and above them. In-game screenshot of a speedrun parkour game, side view. A cyan player stickman in mid dash-jump, with a thin white dash-cooldown bar under its feet, half full. Three semi-transparent ghost stickmen (blue, violet, green at 35% opacity, no names) slightly ahead and behind. The level shows two clearly readable routes: a safe lower route with simple off-white platforms, and a faster upper route with a pair of close walls for wall-jumping and a ceiling section to run under. A few red-orange spike strips on the lower route. A yellow finish flag at the far right. HUD: top center a large timer "00:23.481" and just under it a small split "-0.32" in white; top right four small medal times "BRONZE 0:40", "ARGENT 0:33", "OR 0:27", "??? " (the creator time stays hidden until gold). Nothing else on the play area.

Theme: city rooftops at dusk. The background rooftops, water towers and antennas are FAR away: small, flat, darker silhouettes clearly behind the play area, so nobody mistakes them for platforms. Playable surfaces are thin off-white ledges, beams and roof edges with empty space under them; no large white masses and no thick white ground filling the bottom of the screen. Dusk is suggested by a deep blue to violet sky (#1B2233 at the top, slightly lighter and more violet near the horizon) and a pale moon, without any orange or yellow. Faint grid pattern on the sky.

TEXT RULES: render ONLY the texts written between double quotes, exactly as written, with French accents (é, è, ê, à, ô) preserved and no extra words. Use one clean bold sans-serif font. Any other text area (names, numbers not specified) must be short and plausible, never gibberish.

The attached images are references, in this order:
- Attached image 1: stickman design only: proportions, small round head (about 18% of height), stroke thickness. Ignore its background, labels and layout.
- Attached image 2: color code only: platform white, hazard red-orange, warning zone, yellow objective, the 8 player colors. Do NOT reuse its scenery (cranes, metal trusses, scaffolding), its layout or its legend.
Use each reference ONLY for its stated role; the scene is defined by the text above.

Avoid: 3D render, photorealism, painterly texture, realistic humans, faces on stickmen, blood, gore, lens flare, heavy glow, watermark, signature, any text not explicitly requested (no player name labels), misspelled words.
```

## 08 — last-stand-en-jeu

Images à joindre, dans cet ordre : ta 01 choisie, ta 03 choisie

```
Generate one image, aspect ratio 16:9, landscape.

Minimalist 2D competitive party game, clean flat vector look, crisp edges, high contrast, readable at a glance like a competitive 'low graphics settings' config. Characters are stickmen ONLY: thick uniform rounded stroke (about 5 px at 1080p), small solid filled round head (diameter about 18% of the total height), no face, no hands or feet details, no texture, no outline glow. A stickman is about 1/8 of the screen height. Backgrounds are a dark tinted gray with a subtle low-contrast pattern. Solid ground, walls and platforms are flat off-white (#F2F2F2). STRICT COLOR RULE: red-orange (#FF5A1F) is used ONLY for deadly hazards, and a hazard warning zone is drawn as a full-strength red-orange outline with a 30% red-orange fill inside; yellow (#FFD23F) is used ONLY for objectives and targets. Player colors: P1 cyan #22D3EE, P2 blue #3B82F6, P3 violet #8B5CF6, P4 magenta #EC4899, P5 green #22C55E, P6 teal #0EA5A4, P7 pink #F98BC2, P8 lavender #C4B5FD. Decor and UI NEVER use red, orange, amber or yellow hues. Scenery uses low-saturation tints of the background hue, clearly separated by value (a few steps lighter or darker than the background) with clean flat shapes, so the theme reads well while always staying quieter than the off-white platforms, the players, hazards and objectives. UI is white and grays. No particles, no blur, no bloom, no camera shake, no gradients on characters.

SCALE IS CRITICAL: characters are SMALL. Each stickman (head to feet) is only about one tenth of the screen height, around 100 px in a 1080 px frame: tiny compared with the arena, much smaller than you would usually draw a main character. Leave large empty spaces around and above them. In-game screenshot of an 8-player push battle, side view, 1920x1080 frame, late in the round. A raised flat off-white platform in the center over an empty void, now shrunk to about 760 px wide (it started almost as wide as the screen), styled as a sumo ring: a straw rope border drawn as a flat beige line along the top edge. A red-orange band at 30% opacity covers about 140 px at each end of the platform: those parts will disappear in one second. Eight stickmen in the eight player colors crowd the platform: one is flying off the edge after a push, one hangs from the platform edge by one hand, one is visibly charging a strong push (crouched, arm pulled back). Background: deep plum tinted (#2A1E2C) with a hanging sumo roof (tsuriyane) and four tassels in muted desaturated tones (deep green, slate blue, off-white, charcoal) as flat shapes at the top. HUD top center: "0:41" and "MANCHE 2/3".

TEXT RULES: render ONLY the texts written between double quotes, exactly as written, with French accents (é, è, ê, à, ô) preserved and no extra words. Use one clean bold sans-serif font. Any other text area (names, numbers not specified) must be short and plausible, never gibberish.

The attached images are references, in this order:
- Attached image 1: stickman design only: proportions, small round head (about 18% of height), stroke thickness. Ignore its background, labels and layout.
- Attached image 2: color code only: platform white, hazard red-orange, warning zone, yellow objective, the 8 player colors. Do NOT reuse its scenery (cranes, metal trusses, scaffolding), its layout or its legend.
Use each reference ONLY for its stated role; the scene is defined by the text above.

Avoid: 3D render, photorealism, painterly texture, realistic humans, faces on stickmen, blood, gore, lens flare, heavy glow, watermark, signature, any text not explicitly requested (no player name labels), misspelled words.
```

## 09 — ecran-titre

Images à joindre, dans cet ordre : ta 01 choisie

```
Generate one image, aspect ratio 16:9, landscape.

Minimalist 2D competitive party game, clean flat vector look, crisp edges, high contrast, readable at a glance like a competitive 'low graphics settings' config. Characters are stickmen ONLY: thick uniform rounded stroke (about 5 px at 1080p), small solid filled round head (diameter about 18% of the total height), no face, no hands or feet details, no texture, no outline glow. A stickman is about 1/8 of the screen height. Backgrounds are a dark tinted gray with a subtle low-contrast pattern. Solid ground, walls and platforms are flat off-white (#F2F2F2). STRICT COLOR RULE: red-orange (#FF5A1F) is used ONLY for deadly hazards, and a hazard warning zone is drawn as a full-strength red-orange outline with a 30% red-orange fill inside; yellow (#FFD23F) is used ONLY for objectives and targets. Player colors: P1 cyan #22D3EE, P2 blue #3B82F6, P3 violet #8B5CF6, P4 magenta #EC4899, P5 green #22C55E, P6 teal #0EA5A4, P7 pink #F98BC2, P8 lavender #C4B5FD. Decor and UI NEVER use red, orange, amber or yellow hues. Scenery uses low-saturation tints of the background hue, clearly separated by value (a few steps lighter or darker than the background) with clean flat shapes, so the theme reads well while always staying quieter than the off-white platforms, the players, hazards and objectives. UI is white and grays. No particles, no blur, no bloom, no camera shake, no gradients on characters.

Game title screen. Center: the logo "SKILLSTICK" in bold geometric letters built from thick rounded strokes like stickman limbs, with a white stickman striking a confident pose integrated into the logo. Dark tinted gray background (#1E2230) with a subtle pattern. Bottom center, small white text "APPUIE SUR UNE TOUCHE". Nothing else.

TEXT RULES: render ONLY the texts written between double quotes, exactly as written, with French accents (é, è, ê, à, ô) preserved and no extra words. Use one clean bold sans-serif font. Any other text area (names, numbers not specified) must be short and plausible, never gibberish.

The attached images are references, in this order:
- Attached image 1: stickman design only: proportions, small round head (about 18% of height), stroke thickness. Ignore its background, labels and layout.
Use each reference ONLY for its stated role; the scene is defined by the text above.

Avoid: 3D render, photorealism, painterly texture, realistic humans, faces on stickmen, blood, gore, lens flare, heavy glow, watermark, signature, any text not explicitly requested (no player name labels), misspelled words.
```

## 10 — menu-principal

Images à joindre, dans cet ordre : ta 01 choisie, ta 09 choisie

```
Generate one image, aspect ratio 16:9, landscape.

Minimalist 2D competitive party game, clean flat vector look, crisp edges, high contrast, readable at a glance like a competitive 'low graphics settings' config. Characters are stickmen ONLY: thick uniform rounded stroke (about 5 px at 1080p), small solid filled round head (diameter about 18% of the total height), no face, no hands or feet details, no texture, no outline glow. A stickman is about 1/8 of the screen height. Backgrounds are a dark tinted gray with a subtle low-contrast pattern. Solid ground, walls and platforms are flat off-white (#F2F2F2). STRICT COLOR RULE: red-orange (#FF5A1F) is used ONLY for deadly hazards, and a hazard warning zone is drawn as a full-strength red-orange outline with a 30% red-orange fill inside; yellow (#FFD23F) is used ONLY for objectives and targets. Player colors: P1 cyan #22D3EE, P2 blue #3B82F6, P3 violet #8B5CF6, P4 magenta #EC4899, P5 green #22C55E, P6 teal #0EA5A4, P7 pink #F98BC2, P8 lavender #C4B5FD. Decor and UI NEVER use red, orange, amber or yellow hues. Scenery uses low-saturation tints of the background hue, clearly separated by value (a few steps lighter or darker than the background) with clean flat shapes, so the theme reads well while always staying quieter than the off-white platforms, the players, hazards and objectives. UI is white and grays. No particles, no blur, no bloom, no camera shake, no gradients on characters.

Main menu screen, gamepad and mouse friendly. Left side: a vertical list of large white menu items "JOUER EN LIGNE", "SOLO", "PROFIL", "PASS", "OPTIONS"; the first one is focused with a thick white bar on its left and a slight offset. Top right corner: a small French flag icon. Right side: a big cyan stickman idling, wearing a small headband. Bottom right: a compact profile card "TOM" with "NIVEAU 12" under it. Small logo "SKILLSTICK" top left. Dark tinted gray background (#1E2230).

TEXT RULES: render ONLY the texts written between double quotes, exactly as written, with French accents (é, è, ê, à, ô) preserved and no extra words. Use one clean bold sans-serif font. Any other text area (names, numbers not specified) must be short and plausible, never gibberish.

The attached images are references, in this order:
- Attached image 1: stickman design only: proportions, small round head (about 18% of height), stroke thickness. Ignore its background, labels and layout.
- Attached image 2: logo and typography only.
Use each reference ONLY for its stated role; the scene is defined by the text above.

Avoid: 3D render, photorealism, painterly texture, realistic humans, faces on stickmen, blood, gore, lens flare, heavy glow, watermark, signature, any text not explicitly requested (no player name labels), misspelled words.
```

## 11 — lobby

Images à joindre, dans cet ordre : ta 01 choisie, ta 10 choisie

```
Generate one image, aspect ratio 16:9, landscape.

Minimalist 2D competitive party game, clean flat vector look, crisp edges, high contrast, readable at a glance like a competitive 'low graphics settings' config. Characters are stickmen ONLY: thick uniform rounded stroke (about 5 px at 1080p), small solid filled round head (diameter about 18% of the total height), no face, no hands or feet details, no texture, no outline glow. A stickman is about 1/8 of the screen height. Backgrounds are a dark tinted gray with a subtle low-contrast pattern. Solid ground, walls and platforms are flat off-white (#F2F2F2). STRICT COLOR RULE: red-orange (#FF5A1F) is used ONLY for deadly hazards, and a hazard warning zone is drawn as a full-strength red-orange outline with a 30% red-orange fill inside; yellow (#FFD23F) is used ONLY for objectives and targets. Player colors: P1 cyan #22D3EE, P2 blue #3B82F6, P3 violet #8B5CF6, P4 magenta #EC4899, P5 green #22C55E, P6 teal #0EA5A4, P7 pink #F98BC2, P8 lavender #C4B5FD. Decor and UI NEVER use red, orange, amber or yellow hues. Scenery uses low-saturation tints of the background hue, clearly separated by value (a few steps lighter or darker than the background) with clean flat shapes, so the theme reads well while always staying quieter than the off-white platforms, the players, hazards and objectives. UI is white and grays. No particles, no blur, no bloom, no camera shake, no gradients on characters.

Private party lobby screen, no gameplay area. Top left: title "PARTY PRIVÉE". Top right: a box "CODE K7QXPM" and a button "INVITER". Center: a list of 8 player rows; each row has a round dot in its player color, a short gamer tag, a ping number and a small badge "PRÊT"; one row shows a ping of 162 with a small light-gray warning triangle. Right panel titled "RÉGLAGES" with three lines "10 JEUX", "VOTE", "CLASSÉ". Bottom left: a small chat box with three lines "gg", "on lance ?", "go". Bottom right: a big button "LANCER". Dark tinted gray background (#1E2230).

TEXT RULES: render ONLY the texts written between double quotes, exactly as written, with French accents (é, è, ê, à, ô) preserved and no extra words. Use one clean bold sans-serif font. Any other text area (names, numbers not specified) must be short and plausible, never gibberish.

The attached images are references, in this order:
- Attached image 1: stickman design only: proportions, small round head (about 18% of height), stroke thickness. Ignore its background, labels and layout.
- Attached image 2: UI style only: fonts, button and panel style, spacing. Do not copy its layout.
Use each reference ONLY for its stated role; the scene is defined by the text above.

Avoid: 3D render, photorealism, painterly texture, realistic humans, faces on stickmen, blood, gore, lens flare, heavy glow, watermark, signature, any text not explicitly requested (no player name labels), misspelled words.
```

## 12 — ecran-regles

Images à joindre, dans cet ordre : ta 01 choisie, ta 04 choisie

```
Generate one image, aspect ratio 16:9, landscape.

Minimalist 2D competitive party game, clean flat vector look, crisp edges, high contrast, readable at a glance like a competitive 'low graphics settings' config. Characters are stickmen ONLY: thick uniform rounded stroke (about 5 px at 1080p), small solid filled round head (diameter about 18% of the total height), no face, no hands or feet details, no texture, no outline glow. A stickman is about 1/8 of the screen height. Backgrounds are a dark tinted gray with a subtle low-contrast pattern. Solid ground, walls and platforms are flat off-white (#F2F2F2). STRICT COLOR RULE: red-orange (#FF5A1F) is used ONLY for deadly hazards, and a hazard warning zone is drawn as a full-strength red-orange outline with a 30% red-orange fill inside; yellow (#FFD23F) is used ONLY for objectives and targets. Player colors: P1 cyan #22D3EE, P2 blue #3B82F6, P3 violet #8B5CF6, P4 magenta #EC4899, P5 green #22C55E, P6 teal #0EA5A4, P7 pink #F98BC2, P8 lavender #C4B5FD. Decor and UI NEVER use red, orange, amber or yellow hues. Scenery uses low-saturation tints of the background hue, clearly separated by value (a few steps lighter or darker than the background) with clean flat shapes, so the theme reads well while always staying quieter than the off-white platforms, the players, hazards and objectives. UI is white and grays. No particles, no blur, no bloom, no camera shake, no gradients on characters.

Pre-game rules screen shown for 10 seconds. Top: game name "SWORD ART" in large letters, and a small round countdown "10" in the top right corner. Center left: a framed preview of two stickmen (cyan and magenta) mid-duel. Center right: two short rule lines "3 TOUCHES POUR GAGNER" and "PARE AU BON MOMENT". Below: five key icons with one-word labels "BOUGER", "SAUTER", "FRAPPER", "PARER", "DASH". Bottom: 8 small player color dots, 6 of them with a check mark. Dark tinted gray background (#1E2230).

TEXT RULES: render ONLY the texts written between double quotes, exactly as written, with French accents (é, è, ê, à, ô) preserved and no extra words. Use one clean bold sans-serif font. Any other text area (names, numbers not specified) must be short and plausible, never gibberish.

The attached images are references, in this order:
- Attached image 1: stickman design only: proportions, small round head (about 18% of height), stroke thickness. Ignore its background, labels and layout.
- Attached image 2: sword duel poses and sword drawing only. Ignore labels and layout.
Use each reference ONLY for its stated role; the scene is defined by the text above.

Avoid: 3D render, photorealism, painterly texture, realistic humans, faces on stickmen, blood, gore, lens flare, heavy glow, watermark, signature, any text not explicitly requested (no player name labels), misspelled words.
```

## 13 — classement-provisoire

Images à joindre, dans cet ordre : ta 01 choisie, ta 10 choisie

```
Generate one image, aspect ratio 16:9, landscape.

Minimalist 2D competitive party game, clean flat vector look, crisp edges, high contrast, readable at a glance like a competitive 'low graphics settings' config. Characters are stickmen ONLY: thick uniform rounded stroke (about 5 px at 1080p), small solid filled round head (diameter about 18% of the total height), no face, no hands or feet details, no texture, no outline glow. A stickman is about 1/8 of the screen height. Backgrounds are a dark tinted gray with a subtle low-contrast pattern. Solid ground, walls and platforms are flat off-white (#F2F2F2). STRICT COLOR RULE: red-orange (#FF5A1F) is used ONLY for deadly hazards, and a hazard warning zone is drawn as a full-strength red-orange outline with a 30% red-orange fill inside; yellow (#FFD23F) is used ONLY for objectives and targets. Player colors: P1 cyan #22D3EE, P2 blue #3B82F6, P3 violet #8B5CF6, P4 magenta #EC4899, P5 green #22C55E, P6 teal #0EA5A4, P7 pink #F98BC2, P8 lavender #C4B5FD. Decor and UI NEVER use red, orange, amber or yellow hues. Scenery uses low-saturation tints of the background hue, clearly separated by value (a few steps lighter or darker than the background) with clean flat shapes, so the theme reads well while always staying quieter than the off-white platforms, the players, hazards and objectives. UI is white and grays. No particles, no blur, no bloom, no camera shake, no gradients on characters.

Between-games standings screen with a polished design. Top: "APRÈS 4 JEUX SUR 10". A ranked list of 8 rows, each with a rank number, a player color dot, a short gamer tag, the points just won ("+10", "+7", "+5", "+4", "+3", "+2", "+1", "+0"), a small up or down arrow for the rank change, and the total on the right. The first row is highlighted with its player color. Clean typographic hierarchy, generous spacing. Dark tinted gray background (#1E2230).

TEXT RULES: render ONLY the texts written between double quotes, exactly as written, with French accents (é, è, ê, à, ô) preserved and no extra words. Use one clean bold sans-serif font. Any other text area (names, numbers not specified) must be short and plausible, never gibberish.

The attached images are references, in this order:
- Attached image 1: stickman design only: proportions, small round head (about 18% of height), stroke thickness. Ignore its background, labels and layout.
- Attached image 2: UI style only: fonts, button and panel style, spacing. Do not copy its layout.
Use each reference ONLY for its stated role; the scene is defined by the text above.

Avoid: 3D render, photorealism, painterly texture, realistic humans, faces on stickmen, blood, gore, lens flare, heavy glow, watermark, signature, any text not explicitly requested (no player name labels), misspelled words.
```

## 14 — podium

Images à joindre, dans cet ordre : ta 01 choisie

```
Generate one image, aspect ratio 16:9, landscape.

Minimalist 2D competitive party game, clean flat vector look, crisp edges, high contrast, readable at a glance like a competitive 'low graphics settings' config. Characters are stickmen ONLY: thick uniform rounded stroke (about 5 px at 1080p), small solid filled round head (diameter about 18% of the total height), no face, no hands or feet details, no texture, no outline glow. A stickman is about 1/8 of the screen height. Backgrounds are a dark tinted gray with a subtle low-contrast pattern. Solid ground, walls and platforms are flat off-white (#F2F2F2). STRICT COLOR RULE: red-orange (#FF5A1F) is used ONLY for deadly hazards, and a hazard warning zone is drawn as a full-strength red-orange outline with a 30% red-orange fill inside; yellow (#FFD23F) is used ONLY for objectives and targets. Player colors: P1 cyan #22D3EE, P2 blue #3B82F6, P3 violet #8B5CF6, P4 magenta #EC4899, P5 green #22C55E, P6 teal #0EA5A4, P7 pink #F98BC2, P8 lavender #C4B5FD. Decor and UI NEVER use red, orange, amber or yellow hues. Scenery uses low-saturation tints of the background hue, clearly separated by value (a few steps lighter or darker than the background) with clean flat shapes, so the theme reads well while always staying quieter than the off-white platforms, the players, hazards and objectives. UI is white and grays. No particles, no blur, no bloom, no camera shake, no gradients on characters.

End of party podium screen. Center: three off-white podium blocks labeled "1", "2", "3" (1 in the middle, tallest). A magenta stickman on 1 in a victory dance pose, a cyan stickman on 2 with arms raised, a green stickman on 3 doing a bow. Under the podium, three small award cards: "ROI DU SABRE", "ESQUIVEUR", "PREMIER MORT", each with a player color dot. Bottom: two buttons "REVANCHE" (highlighted with a white outline) and "LOBBY". No confetti, no particles. Dark tinted gray background (#1E2230) with a subtle spotlight shape.

TEXT RULES: render ONLY the texts written between double quotes, exactly as written, with French accents (é, è, ê, à, ô) preserved and no extra words. Use one clean bold sans-serif font. Any other text area (names, numbers not specified) must be short and plausible, never gibberish.

The attached images are references, in this order:
- Attached image 1: stickman design only: proportions, small round head (about 18% of height), stroke thickness. Ignore its background, labels and layout.
Use each reference ONLY for its stated role; the scene is defined by the text above.

Avoid: 3D render, photorealism, painterly texture, realistic humans, faces on stickmen, blood, gore, lens flare, heavy glow, watermark, signature, any text not explicitly requested (no player name labels), misspelled words.
```

## 15 — bang-bang-en-jeu

Images à joindre, dans cet ordre : ta 01 choisie

```
Generate one image, aspect ratio 16:9, landscape.

Minimalist 2D competitive party game, clean flat vector look, crisp edges, high contrast, readable at a glance like a competitive 'low graphics settings' config. Characters are stickmen ONLY: thick uniform rounded stroke (about 5 px at 1080p), small solid filled round head (diameter about 18% of the total height), no face, no hands or feet details, no texture, no outline glow. A stickman is about 1/8 of the screen height. Backgrounds are a dark tinted gray with a subtle low-contrast pattern. Solid ground, walls and platforms are flat off-white (#F2F2F2). STRICT COLOR RULE: red-orange (#FF5A1F) is used ONLY for deadly hazards, and a hazard warning zone is drawn as a full-strength red-orange outline with a 30% red-orange fill inside; yellow (#FFD23F) is used ONLY for objectives and targets. Player colors: P1 cyan #22D3EE, P2 blue #3B82F6, P3 violet #8B5CF6, P4 magenta #EC4899, P5 green #22C55E, P6 teal #0EA5A4, P7 pink #F98BC2, P8 lavender #C4B5FD. Decor and UI NEVER use red, orange, amber or yellow hues. Scenery uses low-saturation tints of the background hue, clearly separated by value (a few steps lighter or darker than the background) with clean flat shapes, so the theme reads well while always staying quieter than the off-white platforms, the players, hazards and objectives. UI is white and grays. No particles, no blur, no bloom, no camera shake, no gradients on characters.

SCALE IS CRITICAL: characters are SMALL. Each stickman (head to feet) is only about one tenth of the screen height, around 100 px in a 1080 px frame: tiny compared with the arena, much smaller than you would usually draw a main character. Leave large empty spaces around and above them. In-game screenshot of a western quick-draw duel, side view. Two stickmen facing each other at both ends of a dusty main street, hands near holstered revolvers, tense stillness: cyan on the left, magenta on the right. Western theme with small playful references: saloon facade and water tower as flat silhouettes, a cactus, a tumbleweed rolling in the middle (a fake signal), a hanging sign. Background tinted with a muted desaturated sunset mauve and dusty brown (no red, orange or yellow anywhere in the scenery: those hues are reserved for hazards and objectives). Ground is flat off-white. HUD top center only: "cyan 2 - 1 magenta". Very clean and readable despite the theme.

TEXT RULES: render ONLY the texts written between double quotes, exactly as written, with French accents (é, è, ê, à, ô) preserved and no extra words. Use one clean bold sans-serif font. Any other text area (names, numbers not specified) must be short and plausible, never gibberish.

The attached images are references, in this order:
- Attached image 1: stickman design only: proportions, small round head (about 18% of height), stroke thickness. Ignore its background, labels and layout.
Use each reference ONLY for its stated role; the scene is defined by the text above.

Avoid: 3D render, photorealism, painterly texture, realistic humans, faces on stickmen, blood, gore, lens flare, heavy glow, watermark, signature, any text not explicitly requested (no player name labels), misspelled words.
```

## 16 — trails-en-jeu

Images à joindre, dans cet ordre : ta 03 choisie

```
Generate one image, aspect ratio 16:9, landscape.

Minimalist 2D competitive party game, clean flat vector look, crisp edges, high contrast, readable at a glance like a competitive 'low graphics settings' config. Characters are stickmen ONLY: thick uniform rounded stroke (about 5 px at 1080p), small solid filled round head (diameter about 18% of the total height), no face, no hands or feet details, no texture, no outline glow. A stickman is about 1/8 of the screen height. Backgrounds are a dark tinted gray with a subtle low-contrast pattern. Solid ground, walls and platforms are flat off-white (#F2F2F2). STRICT COLOR RULE: red-orange (#FF5A1F) is used ONLY for deadly hazards, and a hazard warning zone is drawn as a full-strength red-orange outline with a 30% red-orange fill inside; yellow (#FFD23F) is used ONLY for objectives and targets. Player colors: P1 cyan #22D3EE, P2 blue #3B82F6, P3 violet #8B5CF6, P4 magenta #EC4899, P5 green #22C55E, P6 teal #0EA5A4, P7 pink #F98BC2, P8 lavender #C4B5FD. Decor and UI NEVER use red, orange, amber or yellow hues. Scenery uses low-saturation tints of the background hue, clearly separated by value (a few steps lighter or darker than the background) with clean flat shapes, so the theme reads well while always staying quieter than the off-white platforms, the players, hazards and objectives. UI is white and grays. No particles, no blur, no bloom, no camera shake, no gradients on characters.

In-game screenshot, TOP-DOWN view, of a snake-like trails game. The arena is a dark asphalt parking lot (#22252B) seen from above, with faded painted parking lines in light gray, bordered by off-white walls. Six small players seen from above as solid round heads in player colors (cyan, blue, violet, magenta, green, teal), each leaving a continuous chalk-textured line of its color behind it, curving like snakes. A few small gaps break some lines. One player's head is just touching another player's line (about to be eliminated). HUD top center: "manche 1/3" and "0:12". Same flat clean style as a side-view stickman game.

TEXT RULES: render ONLY the texts written between double quotes, exactly as written, with French accents (é, è, ê, à, ô) preserved and no extra words. Use one clean bold sans-serif font. Any other text area (names, numbers not specified) must be short and plausible, never gibberish.

The attached images are references, in this order:
- Attached image 1: color code only: platform white, hazard red-orange, warning zone, yellow objective, the 8 player colors. Do NOT reuse its scenery (cranes, metal trusses, scaffolding), its layout or its legend.
Use each reference ONLY for its stated role; the scene is defined by the text above.

Avoid: 3D render, photorealism, painterly texture, realistic humans, faces on stickmen, blood, gore, lens flare, heavy glow, watermark, signature, any text not explicitly requested (no player name labels), misspelled words.
```

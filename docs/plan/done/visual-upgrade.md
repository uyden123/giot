# Visual upgrade plan

Status: done, shipped in 0.4.0 (2026-12-18) · baseline 0.3.3 (`1ff49d0`) · written 2026-12-17

The contracts this plan produced live in `docs/arch/architecture.md` § Art kit, light and grade, § Garden: size, species and play, and § Panel. This file keeps the plan, what shipped, what did not and why, and the measured cost.

## Goal

Make everything Giọt puts on the desktop read as one lit, grounded illustration instead of a set of separately styled vector stickers, while keeping idle cost at ~0% and showing cost inside a measured budget.

Goal chain: richer frames → the reminder is something people enjoy seeing, so they keep Giọt running and answer it → they drink water (the product's purpose) → coworkers see it and install it (the LAN features assume office spread), and the README screenshots carry the download.

## Baseline at 0.3.3

Read from the code and from the full review-sheet set rendered at 0.3.3 (`cargo test --lib -- --ignored sheet`, `screen_review`, `--test render_sheet`; 320 PNGs).

| Surface | Then | Gap |
|---|---|---|
| Giọt body | one radial gradient, gloss arcs, a uniform 3.4 px navy rim (`character/giot.rs` `Scene::body`) | reads as blue plastic, not water: no depth, no inner light, no rim light |
| Giọt limbs | flat strokes in one tone plus a highlight dot (`Scene::arms`, `Scene::feet`) | tube arms, feet without volume |
| Grounding | the pot and the house sit on a flat gray ellipse; Giọt, the cast and the visitor have no shadow at all | actors float over the desktop |
| Light | `LIGHT` (upper left) exists only in `render/garden.rs` | characters, cast, house, props and cards each pick their own light |
| Color | at least 330 literal `rgba(..)` calls in 18 files (`render/props.rs` alone 219) plus per-module consts; role tokens exist only in `panel/theme.rs` | no shared palette for world art, so surfaces drift apart |
| Outline | each module picks its own weight and color | Giọt heavy navy, plants thin, house none |
| Giant plants | the fruit stage uses the 0.3.0 leaf art (folded, lit leaves), but giant stages 1 to 6 still draw bright round leaf clusters with spiky rims | the same tree changes style as it grows; stage 6 reads as clutter |
| Bubbles | flat fill, colored stroke, a hard shadow offset by 2.5 px (`bubble.rs`) | no softness, no entrance |
| Text | fontdue grayscale coverage blended linearly, glyphs snapped to whole px (`render/text.rs` `blit`) | thin, pale ink in bubbles, cards and the panel |
| Panel items | cells draw a generic stamp `Icon` (`Pot`, `Packet`, `Flask`, `Bow`…): the 30 pots share one icon, a pirate hat is a bow, skins are tinted drop stamps without their pattern, locked items are a padlock | the bag, wardrobe and shop never show the item itself |
| Panel empty states | "Hàng xóm" without LAN is two paragraphs and a button on a blank page | no illustration where the page has the most room |
| Particles | small flat shapes with a thin stroke (`render/particles.rs`) | hearts, sparkles and coins do not glow or pop |
| Cast | Trà Sữa, Cục Đá, Mây Mẹ (0.1.0) are simpler than Mèo Mướp, Ông Mặt Trời, Bình Giữ Nhiệt, Bé Hạt Mưa (0.2.0) | uneven fidelity inside one scene |
| Cost | showing: 2.3% avg, 4.5% peak of 12 threads; idle 0% (README § Hiệu năng, measured on 0.2.0); every visible layer is redrawn each frame and an unchanged frame skips only the present | no per-piece draw cost is known |

## Constraints

Held in every phase:

- Idle stays ~0% CPU and < 15 MB working set; everything is released when hidden (`docs/arch/architecture.md` § Layer lifecycle).
- Art stays code-drawn in one exe; the PNG skin path is untouched.
- Rendering stays pure and deterministic: dt-based, no clock reads in draw code, the same look at 30, 60 and 100 fps.
- Geometry contracts do not move: `Character::anchors` and `hit_regions` keep their values, so the 40 accessories, held props, bubbles and hit tests keep working; garden art keeps `bounds_giant` and its hit tests.
- Panel theme bans (architecture § Panel): no glassmorphism, no purple or blue gradients, no emoji icons, no generic flat cards, no default system widgets.
- Layered windows blend over whatever is behind them and cannot sample it: no blur-behind, no refraction of the real desktop.
- tiny-skia has no blur filter, so soft shapes come from gradient falloff or stacked solid shapes, never from a per-frame convolution.

## Art direction

Evolve, do not replace. Giọt's silhouette, face, proportions and colors stay recognizable (the README, 21 skins and 40 accessories are built on them). What changes is material, light and grounding: one light from the upper left for every surface, colored shadows (cool blue-violet, never gray or black), an outline tinted from the body color, and water that looks like water (a lighter core, a deeper belly, a slow caustic, a rim lit on one side).

## Phases as planned

All phases shipped together in one release (owner decision 2026-12-17). Each phase closed with before/after review sheets and a cost check.

- **0 Baseline and budget.** Before sheets from tag `0.3.3`; a cost harness; budget: showing CPU at most 1.5× today, per-piece draw cost at most 1.5× its 0.3.3 figure, idle unchanged.
- **1 Art kit.** `render/kit.rs` with the one light, a role palette, an outline weight scale and helpers for shaded cylinders and spheres, contact shadows, rim light and glow.
- **2 Giọt hero pass.** Water material, shaded limbs, contact shadow that fades with height, a glass cup with a meniscus following the slosh, deeper eyes. Every skin, the visitor tint, the golden day, `Withered`, `dissolve`, the split egg and pet mode must still hold.
- **3 Bubbles and text.** Firmer glyph coverage; a soft bubble shadow, paper grain, a pop-in with overshoot, a tail that bends toward the speaker, a pressed state on buttons; paper cards take the same shadow.
- **4 Grounding and time of day.** Contact shadows for the cast and props; a time-of-day grade; light seasonal accents.
- **5 Parity.** Giant plants redrawn as a few large lit leaf masses with fruit and flowers on them; Trà Sữa, Cục Đá and Mây Mẹ brought up to the newest cast.
- **6 Notebook panel.** Live thumbnails, item silhouettes when locked, try before buying, empty-state drawings, motion (hover lift, stamp on press, tab slide, dew count-up).
- **7 Effects and particles.** Glow behind sparkles, stars, hearts and coins, a halo when elated, water effects, particles popping on spawn.

## Outcome (0.4.0)

| Phase | Shipped | Not done, and why |
|---|---|---|
| 0 | `tests/draw_cost.rs`: Giọt waving, three stage-6 giants and a bubble with buttons at scale 1 and 2, the same file run against a `0.3.3` worktree | the cast, the house and the panel tabs are not in the harness: they are drawn only in their own scenes or while the notebook is open, and the four pieces measured are the ones on screen with every reminder |
| 1 | `render/kit.rs`: `LIGHT`, `SHADOW_TINT`, `CONTACT_ALPHA`; colors `rgb`, `fade`, `mix`, `shade`, `lift`; soft shapes `contact_shadow`, `glow`, `soft_spot`, `paper_shadow`; shading `sphere_shader`, `shaded_stroke`, `fill_with`, `depth_fill`, `inner_glow`, `lit_outline`; `Grade` | the role palette and the outline weight scale: no art needed a role the kit's light, shadow tint and paper shadow do not already name (YAGNI). The garden's remaining literal colors stay where they are |
| 2 | water body, caustic and sheen, solid rim with a lit arc, shaded arms and legs, sphere hands and feet, glass cup with refraction and a meniscus that tilts with the slosh, graded iris and two catchlights for every character, contact shadow fading with lift | a ground line passed from the show (see Known limits) |
| 3 | `text::firm_up`; `kit::paper_shadow` under bubbles and paper cards; pop-in from the tail tip (`BUBBLE_POP_MS` 220); hovered buttons lift | paper grain: a gradient paper cost 1.5× per bubble and a cheap spot read as a smudge at 100%. Bent tail: the tail already aims at the speaker. Pressed state: neither the bubble nor the panel has a mouse-down state, and adding one changes the input contract for a 100 ms effect. Sub-pixel glyph x: not attempted |
| 4 | contact shadows under Giọt, the visitor, the five standing cast members, the pot, the house and the props that rest on the ground; the grade on every world layer with seasonal accents; the house's night dim reduced to a dusk tint so the two do not stack | |
| 5 | giant crowns for the 14 tree-like kinds, each its own silhouette, varied per seed (`render/garden/crown.rs`); Trà Sữa's glossy cup and lit pearls; Cục Đá as ice; Mây Mẹ's puffs shaded with a cool underside, the face puff in front | Cục Đá still uses three gradient passes; it is drawn only in its own scenes |
| 6 | thumbnails for skins, accessories, pots, seeds and the plant album, fertilizer jars and decorations; gray silhouettes when locked; the hovered tile's Giọt waves; the Hàng xóm drawing (LAN off and nobody found); tab slide, dew count-up | try-on on the desktop Giọt: the tile already shows her wearing the item. Stamp on press: no mouse-down state (as in Phase 3) |
| 7 | glow behind hearts, sparkles, stars and coins; halo behind star eyes and the golden day; landing ripple with a crown of drops; droplets stretched along their velocity; a burst on each drink; spawn pop and eased fade | |

## Cost

`cargo test --release --test draw_cost -- --ignored --nocapture`, the same machine, the same run, ms per draw (measured 2026-12-18):

| Draw | 0.3.3 | 0.4.0 | Ratio |
|---|---|---|---|
| Giọt waving, scale 1 | 2.06 | 3.45 | 1.67× |
| Giọt waving, scale 2 | 5.09 | 8.34 | 1.64× |
| Bubble with buttons, scale 1 | 0.73 | 1.20 | 1.64× |
| Bubble with buttons, scale 2 | 2.04 | 3.09 | 1.51× |
| Giant Apple stage 6, scale 1 | 81.88 | 73.72 | 0.90× |
| Giant Apple stage 6, scale 2 | 142.47 | 82.04 | 0.58× |
| Giant GrapeVine stage 6, scale 1 | 73.36 | 51.12 | 0.70× |
| Giant GrapeVine stage 6, scale 2 | 130.16 | 59.53 | 0.46× |
| Giant Rose stage 6, scale 1 | 67.30 | 77.42 | 1.15× |
| Giant Rose stage 6, scale 2 | 120.09 | 78.19 | 0.65× |

Budget verdict: the giants are inside it. Giọt and the bubble are over the per-piece 1.5×, by 0.17× and 0.14× at most. What already came off: Giọt went from 3.1× to 1.67× by replacing two extra gradient passes with `soft_spot` and the gradient outline with solid strokes; the bubble dropped its gradient paper and one shadow ring. In absolute terms Giọt adds about 1.4 ms per frame at scale 1, about 8% of one thread at 60 fps, about 0.7% of a 12-thread machine (estimated from the table, not measured in a session). The showing-CPU budget (README method) was not re-measured for 0.4.0; README § Hiệu năng still cites 0.2.0 and says so. The grade's per-frame pass is not in the harness.

Next levers if the overage matters: sphere hands and feet as solid discs (four small radial gradients), the contact shadow as a `soft_spot`, a lower `[behavior] fps` default.

## Known limits

- Where the ground is comes from the pose (`character::ground_contact`), not from the stage: during a show's hop overlay the feet move up and the shadow goes with them. The fix is a ground-line hint passed from the show through a new `DrawParams` field.
- The grade touches every pixel of each world layer every frame.

## Open decisions

| # | Decision | Outcome |
|---|---|---|
| 1 | Art direction | evolve the current look |
| 2 | Showing-CPU budget | at most 1.5× per piece; Giọt and the bubble ship at 1.5 to 1.67× (§ Cost) |
| 3 | Static-part caching if the budget is missed | not needed: the giants, the heaviest layer, got cheaper |
| 4 | Release shape | every phase in one release (owner, 2026-12-17) |
| 5 | What the time-of-day grade covers | every world layer, characters included (owner, with the order to do every phase) |

## Out of scope

- Tray icon: the pixel glass reads well at 16 to 32 px.
- GPU rendering (Direct2D, D3D): CPU raster at these layer sizes fits; a GPU path adds driver risk to a small tray app.
- Hand-painted PNG art: the identity is code-drawn and PNG skins already exist for users who want their own.

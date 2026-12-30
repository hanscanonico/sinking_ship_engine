# 0369 — What the film shows and no match holds is told in its reel

Status: accepted (2026-12-23); revised by 0420, 0439, 0449, 0473, 0479, 0480, 0526, 0550, 0551, 0558; extended by 0611

Summary: intro film's extras (people of 1912, faces, moves, walks, breath), greatcoat and lifebelt shaded per pixel (`coat.wgsl`), sheer brows, props, sheds, told floods with dams, bursts and falls, gushes, boils, plunges, sparks, rockets, wake and bow wave, as data in assets/film/intro.json drawn with the match's own drawing

Changes: extends 0344, extends 0159 (a head of water held in her decks)

## Context

Eight brawlers on their marks (ADR 0344) are not a crew: no lookout, no officer, no band, nobody
in a boat. Nor does a sinking paced for a match give a film its water: the sea takes minutes to
climb a staircase that a shot has five seconds for.

## Decision

1. **Extras** (`intro/cast.rs`, `client/extras.rs`): people no seat stands behind, drawn by the
   match's crowd path. The reel's `people` are looks over a figure (age, coat, hat, lifebelt);
   the shot gives each a mark, walks, clips, a face by the second and whom to regard. Their
   clothes and moves are made in `tools/figures/film*.py`, over parts of MakeHuman (CC0; how they
   hold a close lens: ADR 0400).
2. **Told water** (`intro/flood.rs`): inside a box, her level by the second, in place of the
   sim's; a *dam* (a head of water that may come on as a wave, `flood_field::Head`), a *burst*
   (her plates split and pour) and a *landing*. The rest is the deck's own solver: what it does
   round stairs, people and boilers is not told. It never wets what stands out of the head. Water
   that curls over or is flung up is simulated ahead instead (ADR 0398).
3. **Effects cued by the second**: gushes, boils (the sea closing over her), plunges (what falls
   into it), sparks at a tear, powder and chips off a line (`shears`), rockets that light all
   under them, props that fall, slide, float astern or hang on one of her pieces once she has
   parted (`piece`; how she parts: ADR 0399). A `boat` is a space of its own that rocks, is
   lowered or pulls away, and people, props, lamps and the eye may ride it. What people hold
   hangs from their hands, and a hand may be pinned to a rope, a wheel or a rail.
4. **Way through the sea without moving her**: she lies still in the world and `steams` slides the
   sea, her wake, her bow wave and whatever floats past her.
5. **What a face close to the lens asks for.** A heavy coat's folds, seams and nap and a lifebelt's
   quilting are worked out per pixel in metres of their maps (`coat.wgsl`, `Pattern::Tailored` and
   `Quilted`): a cloth simulation snagged on what it hung over. Brows and lashes are let through by
   their alpha (`Hair::sheer`), not cut out of it, in a match too. A mouth's lining is drawn in till
   no eye from the side sees it (`film_faces.py`). The film's breath is its own (`intro/breath.rs`),
   by the shot's clock and in the wind of her way: the match's is stepped, and hangs over a face.
6. **What the brawl adds to 1912 is left out of every shot** (`sinking::LeftOut`): her bonuses, the
   match's own berg (the film has one cut for its lens), the puffs of her machinery's vents.
7. All of it is a pure function of the shot's seconds, as the match is of its tick: a shot can be
   opened anywhere, and filmed twice gives the same film.

## Consequences

- None of it is in the sim, a replay or a digest.
- Her two pieces keep her own coordinates each: a point at the break names its `piece`.
- `the_films_sinking_is_told` prints when she floods, breaks and drops her funnels, for a reel
  that must fall on it.
- What the film puts on the GPU for itself (props, bow wave, its people's faces and dyes) goes as
  it ends, for which a skinned mesh can now be removed (`Renderer::remove_skinned_mesh`). Its models
  and its people's clothes are read and kept with the rest of the game's.
- A lifebelt weighted as the cloth nearest it was dragged out over the shoulders by every arm let
  down. The trunk alone bears it, and each strap goes as one tape.

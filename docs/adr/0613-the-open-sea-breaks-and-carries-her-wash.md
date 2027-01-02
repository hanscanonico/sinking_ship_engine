# 0613 — The open sea breaks, and carries her wash

Status: accepted (2026-12-31); extended by 0614 (the glitter is sparks), 0615 (seen from in it); revised by 0616 (its foam near the eye), 0617 (her wash ends in tongues), 0618 (its foam heaped and white), 0619 (where its water is full of air), 0632 (what throws a mirrored hull near the eye), 0633 (nothing throws it); revised by 0657 (the gusts, what breaks and what it leaves)

Summary: the open sea of a match looks alive: a ship under way has a wash along her sides that closes in her wake (`way_wash` in `ocean.wgsl`) and a bow wave as large as her speed makes it (`her_waves`), in place of patches of foam laid in rows; its foam is a picture of bubbles gathered by water that wells and turns (`tools/make_sea_lace.py`, `sea_foam::lace`), drawn out along her; the wind is 7.5 m/s and a crest breaks where it folds now and leaves lace where it has been (`whitecaps`); gusts and slicks run over it, light comes through the chop's thin tops and not the swell's back, a mirrored hull is thrown by the ripples too fine to draw, and foam at night is lit by her glow

Changes: revises 0033 (the wind, what foams), 0042 (her glow on the sea's body and foam), 0048 (the foam round her waterline is torn both ways), 0167 (the sea's foam picture, what is mirrored), 0611 (item 5: her wake)

## Context

A hundred rounds had gone into her water inside; the open sea had not been looked at closely since
ADR 0167. Filmed at 1920x1080 from the places a player sees it from, it had plain faults:

- Her foam stood out from her side as a comb of white teeth: how far it reached was a noise of the
  length along her alone. It was cut off square at 10 m (`SKIRT_MOST`), where it may reach 14.5, so a
  ruled line parted bright teal from dark blue beside her.
- Astern, three rows of oblongs (ADR 0369's patches).
- Thin foam was a net of threads: its picture is the walls between Voronoi cells.
- A mirrored hull broke into thin squiggles, each facet with a hard rim.
- From above, the swell's crests were teal rays running to the horizon.
- Nowhere did a wave break, and one tone lay over it all.

## Decision

- **Her wash is one function of the place**, the same near the eye and far: a band 1.5 m wide at a liner's stem
  that opens by 3 cm a metre, thickest against her, closing astern into the race of her screws and
  a line of foam along each rim. Its noise goes by with the water and is drawn out along her. The white lasts 9 s
  astern, the air under it 16 s, the smoothed water 45 s, so a slow ship's wake is short.
  `OceanSettings::wash` (her share of her full way) turns it on; the film leaves it at 0 and lays its own.
- **Her bow wave** is the film's (`bow_wave`), its lengths by the wave her speed makes (84.7 m at
  11.5 m/s) and its height by the speed's head, its white broader for its size on a small ship. Near the eye the
  stirred window heaps up her bow's own, as before, and the drawn one gives way to it: with the window's
  switched off, small ships' bows had a thin rim, and lost every blind pair. Its foam is torn by a noise of
  the place, not of the length along her, so it has no teeth.
- **The foam's picture** is made, not written down as a formula: 6 million bubbles adrift on cells of four sizes. They
  leave where water wells up and gather where it sinks, which is how foam gets its holes and threads.
  A texel is its rank, so a threshold covers what it says, as before. Her water inside keeps its own.
- **7.5 m/s of wind** (Beaufort 4), 1.1 m of significant height for 0.9. The film's shots tell their own wind.
- **A crest breaks where it is folding now.** The foam the simulation keeps stays on the water while the
  crest runs on, so white drawn from it lay beside the wave like a stamp. The white is the fold of this
  moment (`CAP_FOLDS`), and what is kept is only the lace behind it (`CAP_LEAVES`). The chop's own folds
  foam no longer: they were crumbs and rows of dashes.
- **The ripples are two sheets turned from each other**: one repeated every 5 m, like cloth.
- **Foam lights as a thick bed** (`FOAM_WRAP`, `FOAM_HEAPS`): shaded across its heaps, its lee never blue.
- **Beaten water hides what is under it**, and clear water veils sooner (`SEA_VEIL` 0.30 for 0.16): her side
  stood through it as a dark wedge.
- **AIRED** is the hue of water full of air: white light through a metre of sea, less green than the
  scatter colour that stood for it.

## Consequences

- The sea's pass takes 2.23 ms for 2.02 (medians over three views at 1920x1080, RTX 5070 laptop, alone).
- 0.7 MB of picture is in the program (`src/pictures/sea_lace.png`, in LFS: a clone without it
  builds, and stops at the first renderer).
- The swell a swimmer rides is higher by a fifth. The match's own water is not touched.
- The film's sea takes the new foam picture and lighting; eight of its shots laid beside main's look the same.
- Judged blind, new beside main, two reviewers a round who each saw the pairs the other way up: 23 of 32, then
  22 of 34, 23 of 32 and 24 of 32, each round after a mending of what the last had named. The last two rounds
  were of views (seeds, cameras, light) nothing had been tuned on; in the last, realism was 5.8 of 10 for 4.6, and
  each pair main won was by a mark or less.
- Left, and named by both reviewers in both builds: the sun's glitter near the eye is a crumpled foil. Whitecaps
  are few and lie flat, and no spray flies at her bow.

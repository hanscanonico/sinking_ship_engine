# 0666 — The chop goes down to half a metre

Status: accepted (2027-01-02)

Summary: the open sea's raised waves go on from 2.5 m down to half a metre, nearly as strong, and stop above the ripples (`CHOP_REACH`, flat-topped on the short side); between the steep chop and the fine grain nothing stood, and the sea was draped cloth; carried down to the ripples as well, it shredded near faces and lamplight

Changes: revises 0664 (how far down the raise goes)

## Context

0664 raised the wind sea's energy round 2.5 m by a bell an octave wide each way, so at 1.25 m it was 4.6 times the wind's, at
60 cm 1.7 and at 40 cm 1.2. Reviewers named what was missing: "smooth swells carry fine scratch detail and little between, so
the water looks like draped cloth".

## Decision

1. **On its short side the raise falls by the fourth power**, `exp(-½ (octaves / 2.1)⁴)`, for the square an octave wide:
   6.5 times the wind's at a metre, 3.8 at half a metre, 1.3 at a quarter, none at 10 cm. Its long side is as it was.
2. **Nothing else moves**: the folds at which a crest breaks, the waves the processor shares and the mirror are 0664's and
   0665's. The film has no chop, and the raise multiplies its sea by exactly one.

## Consequences

- **Blind reviews** of two reviewers each, 16 pairs from a seed nothing was tuned on, the bar 24 of 32 set beforehand:
  - 119, a bell 2.5 octaves wide, down to the ripples: **23 of 32, short of it**, realism 5.50 for 5.17; 14 of 14 from above
    and 9 of 18 low over the water, whose faces it "shredded into equal pale flecks".
  - 120, the same with water near the eye mirroring the horizon less: **8 of 32**, 5.11 for 5.42. By day dark faces against
    pale backs are what gives the swell a body, and beside the Titanic's lamps the finer waves lost six of six.
  - 121, what is merged: **32 of 32**, 5.50 for 4.98. One of its reviewers says the same look comes back from pair to
    pair, so these are not 32 separate votes.
- The variance of its slopes goes from 0.088 to 0.109, three times the wind's; its significant height stays at 1.28 m.
- As little of it is white: 0.19 to 1.42% in both, from 45 m up, at six moments of three seas.
- What floats lies 5.7 cm rms off the drawn sea, for 5.3.
- From frame to frame, over 28 clips of seven ships, it changes 9% more with 5% more contrast: 0.263 of it for 0.254.
- It costs 0.04 to 0.07 ms in the sea's own pass and 0.07 to 0.11 ms of the whole frame, by the tug at 1920x1080.
- Beside the Titanic the spray's limit, full before, drops a little more: 61 and 64% of the drops asked for on two seeds, for
  57 and 62%. Still left for a round on how the water meets her.
- Seven looks change, all with open sea in them, and in nothing but the sea.
- **Lost besides, in the same round**: whitecaps that break by the chop (8, 20 and 12 of 32), calmer ripples (0 of 32), light
  through thin crests (16, then 0 of 32: it read as lamps under the water).
- **What both of 121 still name**, worst first: the sky's reflection in flat patches of one tone with hard edges; ripples
  combed into long parallel fibres; water against the hull a smooth collar; lone whitecaps with no breaking front; glitter
  of chips all of one size, and by night a solid beige carpet.

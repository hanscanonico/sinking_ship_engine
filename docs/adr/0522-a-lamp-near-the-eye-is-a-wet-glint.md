# 0522 — A lamp near the eye is a wet glint

Status: accepted (2026-12-25); extended by 0529 (broken smaller)

Summary: Within 1.6 m of the eye a lamp on rushing water is a tight shine (`NEAR_SHEEN` 0.2 in `clear.wgsl`), blending by 4 m into ADR 0435's wide sheen: close by, a ripple is many pixels, and the spread lamp lay on dark water as matt tan patches, like smoke or silt under it; 31 of 32 blind

Changes: extends 0435 (its sheen is for ripples seen from afar) and 0506 (its tighter one in shoals)

## Context

Once the lamps' light lay in no combs (ADR 0520), both reviewers put first that it was soft, as if out of focus, beside
crisp foam. In one film the frame's mirror, the lamps' shine and their sheen were each switched off for a quarter of
a second in turn. Without the mirror nothing changed; without the shine the patches went; with the water's own
roughness for a sheen they were wet glints.

ADR 0435 had spread the lamps on purpose: down a corridor each ripple threw a hard white fleck, "confetti". There a
ripple is a pixel or two. By the hands it is dozens.

## Decision

- How rough rushing water is to a lamp goes by how far it is from the eye: 0.2 up to 1.6 m, and from 4 m as it was.

## Consequences

- 31 of 32 blind (16 and 15), 18 of 18 in four views it was not tuned on; realism 6.0 of 10 to main's 4.9. The one lost
  was called a coin toss by both.
- The freighter's hold and the tug's calm water look as they did.
- The water's pass took 5.8 ms on the GPU, for 6.0 and 6.9 of the two builds before it: no cost to be seen.
- Named in the new water alone: the glints curl in small worms and closed loops, in patches with unlit water between,
  and beside a sleeve in one view they are a little like confetti again.

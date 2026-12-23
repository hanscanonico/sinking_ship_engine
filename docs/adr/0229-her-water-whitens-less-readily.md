# 0229 — Her water whitens less readily

Status: accepted (2026-12-18); revised by 0383

Summary: Her water whitens less readily: the field's own foam (`Pool::froth`) laid a carpet over all the water a swimmer or a surge had set moving, found by drawing each source alone in half a frame; it now runs white from 1.6 m/s, breaks at 0.28 m a metre, piles from 1.0 a second, shows 0.6 of what breaks (`WHITE_SHARE`) and lasts 2 s; falls, pours and mouths whiten it as before

Changes: revises 0159 item 3 (how readily the field foams) and 0197 item 3 (`BREAKS_AT`)

## Context

The fault reviewers named in every round was foam "a flat carpet": a corridor a swimmer had
just crossed, seen from 35 cm over the water, white from wall to wall with dark holes in it.
Capping the amount in the shader had changed nothing (the lace is a carpet well under its
cap), and it was taken for the lace packing at a grazing angle.

It is the field's own foam (`Pool::froth`). Drawn apart in halves of one frame: a body's churn
alone (the shader's) whitens nothing there; the field's foam alone lays the whole carpet. Split
again across the corridor, its steep faces alone and its fast and piling water alone each leave
flecks on clear water. It is their sum, each a little, over all the water a swimmer or a surge
has set moving, that passes the amount at which lace closes up.

## Decision

Water has to break harder to whiten, whitens less, and its foam goes sooner:

- it runs white from 1.6 m/s (`WHITENS`, was 1.1), stands steep enough to break at 0.28 m a
  metre (`BREAKS_AT`, was 0.18), and piles white from 1.0 a second of squeeze (was 0.6);
- of what breaks, 0.6 shows white (`WHITE_SHARE`), under the same cap (`WHITE_MOST`);
- foam lasts 2 s (`FOAM_LASTS`, was 3.5).

Where falls land, where water pours in and where it leaves by an opening, the field is whitened
as before: those are told to it, not found by `froth`.

## Consequences

- The corridor still shows clear water with flecks and patches of foam where it showed a
  carpet; a surge's foam is a patch at its front, and gone 2 s on.
- Seen in 2 stills of 25 (the carpet, a wader's patch); the rest differ only by their moment.
  Not held to a blind review: the halves of one frame above are the evidence.
- A front that comes on gently has still less of a crest than it had.

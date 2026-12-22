# 0275 — A railing's corner is round; her free end and a stair's side hold by less at first

Status: accepted (2026-12-20)

Summary: A railing's corner is round, her free end and a stair's side hold by less at first (`end_bevel`, 0.4 m; 0 in the reference's rules): where two railings' ends meet a body is held a radius off their corner; a body that comes in by a railing's free end is held by its radius times its distance from the end over the bevel, one walked into her from her side whole as before; a stair's side holds by less for the bevel from where it tops a step. The probe's thrown walks fall from 1,637 to 134, buzzes from 121 to 70; 1,920 matches of bots judge it even

## Context

The probe of her contacts (ADR 0264) counts a walk as `thrown` when a tick moves the body
20 cm in her plane by no speed of its own (ADR 0271). After the round foot, 1,637 of some
197,000 walks still were, at three kinds of place:

- **A corner of two railings**, a stairwell's. Each holds a body within its own span and
  ends on nothing, so the quarter past both ends is open down to the corner itself. A body
  walked into the corner comes out of it inside both spans, on the wrong side of both, and
  is put back a radius out of each at once, 0.55 m, then walks in again.
- **A railing's free end.** Past it a body walks with half of itself through her line; turned
  into her span it is met up to a radius deep and put out in the tick. ADR 0264 tried a post
  there and dropped it: it shut ways her layouts count on.
- **A stair's side.** It is a wall only from where the stair tops a step over the floor
  beside it; a body walking along its low end, half over the stair, is put a radius out the
  tick it reaches that.

## Decision

One rule, `end_bevel` (0.4 m; 0 in `reference_rules()`), three shapes:

- **A corner of two railings is round.** Where an end of one comes to an end of another
  (within 5 cm, their decks within 0.5 m), a body past both ends is held a radius off the
  corner. It fills only the quarter the two spans leave open, so it narrows no way between
  them; an end that comes to another railing's run, or to nothing, gets none.
- **A free end lets in a body that comes in by it.** A body that stood past her end a tick
  ago, or stands nearer her line than she lets a body walk, is held by its radius times its
  distance from the end over `end_bevel`: by nothing at the end, whole 0.4 m in. A body
  walked into her from her own side is held whole to her very end, as before: the gap
  between two railings is no wider than it was, and a bot's lapse beside one walks it off
  no sooner. An end joined to a railing since broken counts as free.
- **A stair's side holds by less at first**: by a body's radius times its distance along
  the stair from where it tops a step, over `end_bevel`.

The bots' graph and their reckoning meet the same shapes (`way_through`, `bot_reckoning`). A
prop, a body off its feet and what the bots ask of a floor (`any_rail`) meet the
reference's.

## Consequences

Walks with a finding, of some 197,000 (the probe, `cargo run --release -p bots --example
contacts`):

| | thrown | sunk_in | snag | buzz |
|---|---:|---:|---:|---:|
| before | 1,637 | 447 | 4 | 121 |
| her corners round | 849 | | | |
| and her stairs' sides | 649 | | | |
| and her free ends | 134 | 406 | 11 | 70 |

- The buzzes that went were bodies walked into a corner of two railings, thrown out and
  walking in again. Seven of the snags are new and one place, the Titanic's B deck aft: a
  gap of 0.36 m between a stairwell's corner and a wall's end, which a body used to pass by
  the open corner and now stops at.

- Where a railing's free end or a stair's side stands beside a wall nearer than a body is
  wide, a body is let in as far as it has room, up to `end_bevel`, and stops there as
  between two walls (`body_give`); the reference stopped it at the mouth. The two squeeze
  tests hold both: square at 0, that far in at ours.
- The bots, over 1,920 matches (barque, ferry, steamer, trawler and tug, seeds 1 to 384)
  against the same build with the rule at 0: 149 distinct bots stuck for 145 (60 and 89 by
  halves for 87 and 58: the halves swing more than the rule moves them), an eye in her
  solids 153 times for 160, seats out the same, shoves landed 2.5% fewer and bonuses taken
  1.7% fewer, each ship's share of them swinging 10% either way between runs.
- The Titanic's walk graph gains one edge; the other ships' are the same. The bots' own
  goldens, the soak's digests, the data's numbers and the two hashes are retaken; one test
  (`seen_once`) plays eight seats for seven, its match having stopped turning her under one.
- Tried and not taken: holding a body by less under a bottom its head comes up to (a deck's
  edge over a stair). Thrown fell by 38 more, snags rose from 11 to 42: a body wedges under
  the edge.
- Left thrown: a body climbing a stair beside a wall comes up under the deck above where
  its edge stands out from the wall below (her entrances); a body dropped among her cargo.

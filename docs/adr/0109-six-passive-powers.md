# 0109 — Six passive powers: Sprint, Slide tackle, Brace kick, Undertow, Heavy hands, Finder

Status: accepted (2026-12-12); revised by 0112, 0142, 0641

Summary: Six passive powers: Sprint (every self-made speed and its acceleration times its pace, the vault threshold raised with it), Slide tackle (a body meeting another at 6 m/s or more knocks it over and on), Brace kick (a shove with Brace held, from a scramble, or on a deck past grip, lands ×1.8), Undertow (a swimmer shoves, 1.5 m higher, and pulls a seat in), Heavy hands (×1.25, longer stagger, one more knocked loose), Finder (a count the bots read); every copy adds the whole; events 49–51

## Context

The owner asked for more kinds of bonus (spec "more items", Q6, Q11, Q12, Q14, Q16): powers that
work by themselves, with no button to use them; every copy held adding the whole of what one
gives, uncapped (as ADR 0104 has it for the first five); Sprint making walking and swimming faster
with the same turning, and adding to slide tackles.

## Decision

Six kinds join `data/rules/bonuses.json` (eleven, every one as likely). Every number is a field
of the kind's file; the old five carry the new fields at their neutral values. A seat's
`SeatRules` adds each copy's share: `pace += pace_mult - 1`, `kick += kick_mult - 1`,
`shove_mult += shove_mult - 1`, and the rest summed outright.

1. **Sprint** (`pace_mult` 1.35). Every speed a seat makes itself — walk, wade, crawl, air
   steering, swim, a slide's grip — and its ground acceleration are multiplied by its pace, so it
   reaches its faster top speed in the same time and turns the same: "the same turning". A
   charge's walk is not, nor a scramble or a hang (ADR 0106): climbs on hands, not walks. The vault threshold rises by `walk_speed × (pace − 1)`, so a sprinter
   running into a railing is held by it as a walker is, never tipped over it.
2. **Slide tackle** (`tackle_share` 0.75, `tackle_from` 6 m/s). Two bodies meeting
   (`Movement::part`): the faster one's own speed along the contact, if at least `tackle_from`,
   knocks the other over (a shove's stagger) and sends it on at `tackle_share` of that speed,
   credited to the tackler (`Tackled`, 49). 6 m/s is past a walk (5), so it comes from sliding
   down a deck past its grip or from running with Sprint (two Sprints: 8.5 m/s). A front brace
   holds; a staggered or swimming tackler tackles nobody. Copies add their shares; the lowest
   speed of any copy counts.
3. **Brace kick** (`kick_mult` 1.8). A shove thrown from a braced stance lands as a kick, its
   knockback times the seat's kick (`Kicked`, 50). The trigger, from what the sim knows on the
   shover's tick: Brace held as the shove lands, a scramble (ADR 0106: on hands and feet), or her
   deck sloped past the seat's grip angle (it kicks off the slope), on its feet. A seat hanging
   by a hold throws no shove (ADR 0106), so it kicks nobody. Back to a wall was weighed and left:
   the sim has no cheap question for it.
4. **Undertow** (`undertow_reach` 1.5 m). A swimmer holding it may shove (not climbing), and its
   shove reaches `undertow_reach` higher over its feet per copy (`Attempt::reaching_up`). A seat
   out of the water it lands on is pulled toward the swimmer, off her edge (`PulledIn`, 51); a
   swimmer it lands on is shoved as ever.
5. **Heavy hands** (`shove_mult` 1.25, `shove_stagger` 0.25 s, `knocks_loose` 1). A shove's
   knockback times its shove multiple, its stagger longer, and one more bonus knocked loose per
   copy. Strong arms stays climb reach and ladder speed: the two never overlap. Crates take the
   same multiple and kick.
6. **Finder** (`finds` 1). A count only in the sim: bots read it (ADR 0111); what a player is
   shown of it is slice B2's.

## Consequences

- Three events (49–51), said in the transcript. The snapshot does not change (no new state;
  `SNAPSHOT_VERSION` stays 13); the data hash changes with the new kinds and fields, so replays
  from before are refused.
- Multiplying by 1.0 and adding 0 are exact, so a seat with none of them plays bit for bit as
  before: every Unity golden passes unchanged. Our own goldens, the soak's digests, the data
  hash pins and the changed files' `data_numbers` lines moved with the shipped bonus rules.
- The client shows each in a colour of its own with a reused icon (foot, anchor, arm or
  jump); the feed names them in English, French and Spanish.
- Tested in `game/sim/tests/powers.rs`.
- Soak: see ADR 0110's, run on the powers with the fine steps amended (no hard finding).

## Confirmed

Confirmed by the owner, 2026-12-12: Heavy hands' longer stagger and one more bonus knocked
loose per copy, and Brace kick from a scramble or a slope past the grip angle as well as Brace.

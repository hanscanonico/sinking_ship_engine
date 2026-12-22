# 0176 — Her rooms answer, and sound comes by her doors

Status: accepted (2026-12-17)

Summary: Her rooms answer, and sound comes by her doors: a reverb in the mixer set by each room's size, lining and water (`drawing::room_sound`), sounds placed at the doorway they come by or dulled through her plating, two ears, ducking, a limiter that looks ahead, the sea and wind kept out by the metres to the open air; `--example listen` writes a match to a WAV

Changes: revises 0008 (how a cue and the beds reach the ears)

## Context

Every sound reached the ears dry and straight: a shove in a tiled galley, a hold and on the open
deck were one sound, a fight two decks under was as clear as one beside you, and the sea was as
loud deep inside her as at the rail. The light has known her rooms and openings since ADR 0045.

## Decision

1. **The mixer holds a room** (`shoal_audio::Space`, `reverb.rs`): early reflections, then two
   feedback tanks of eight lines, a closet's and a hall's, shared by the room's size. Each voice
   says how much it `send`s. A room's answer falls off as the root of the distance, so far off is
   mostly room. The decay asked for is the decay heard, within 15 % (tested).
2. **Each room's answer comes from her data** (`drawing::room_sound`): its volume, what its lining
   swallows, what stands in it and its openings give its decay by Eyring's formula. Water over its
   floor takes its volume, so a room closes in as it floods.
3. **A sound takes the way open to it**, over `RoomDaylight`'s openings, its doors shut and its
   plates failed as the pose has them: it is placed at the doorway it comes in by, as far off as
   the way is long, duller by each turn. With no way open, or too long a one, it comes through her
   plating, low and quiet. Her own frames (creaks, groans, the strike) are carried by her steel.
4. **The outside is kept out by the metres to the open air**, not by a yes or no, and the sea with
   the wind; both are dull under water.
5. **Two ears**: the far one hears up to 0.66 ms late and dulled by the head, what is behind is a
   little duller, and the air takes the highs from what is far.
6. **Her great moments make room for themselves**: a cue's `duck` holds the music and the beds down
   while it is loud.
7. **The limiter looks 1.5 ms ahead**, so a peak is met by a gain already down, not bent.
8. **`--example listen`** writes a match of bots to a WAV as one seat hears it, with no window and
   no sound card, and prints its levels and rooms: what a change to the sound is judged by.

## Consequences

- Sound lags by 1.5 ms more. 64 voices take 2.8 % of the audio thread's time (277 µs in 10 ms).
- The finder's ping is left straight: it points at the bonus, not at the door to it.
- Between pieces of her once she has parted, sounds come straight.
- The ways are found again each frame: 23 µs on the Titanic. Her rooms' sound is made on a thread
  (70 ms); until then everything comes straight.
- Nothing the match plays changes.

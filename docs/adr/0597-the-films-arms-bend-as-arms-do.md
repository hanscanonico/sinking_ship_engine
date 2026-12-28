# 0597 — The film's arms bend as arms do

Status: accepted (2026-12-28)

Summary: intro film's hands: every arm of its people, whether it holds a thing or plays its clip, is bent within what a wrist, a forearm and an elbow can do (`wrists.rs`): wrist limits, the elbow swung to where they are easier, one hold blended into the next by the joints and not by the shortest turn in the room; holds no arm could make are told anew in the reel or given an `elbow`, and the studio's log names a palm `astray`; matches keep the straight bend (`grasp::bend`)

Changes: revises 0431 (how a hand is brought to what it holds) and 0556 (an elbow told where it shows)

## Context

The owner saw hands moved oddly in some shots. Nothing held a wrist to anything: neither the clips nor the
holds laid over them. Of 113,358 arms, one for each frame of the film and each arm in it, 55,143 were bent past
what a wrist does, some by 160 degrees, and an upper arm was rolled up to 170 degrees off its elbow's hinge.
From one hold to the next a hand went by the shortest turn in the room, which may lie through a broken wrist.

## Decision

- **An arm is told by its joints**: the forearm's roll (82 degrees either way), the wrist's fold (72 to the
  palm, 62 to the back) and its lean (20 to the thumb, 34 to the little finger), and the way its elbow is out.
  Each gives less and less over the last three tenths of its range, so nothing stops dead.
- **The palm stays where it is told; the elbow gives first.** It is swung up to 70 degrees to where the wrist
  is easier: at little cost for a hand that holds, at more for a free one, and hardly at all where it is told.
  Only then does the palm turn from how it was told.
- **Between two holds the joints are blended**, and the hand swings round its shoulder: two sound arms have a
  sound one between them.
- **A hold no arm can make is told anew in the reel**, not forced. Many needed only their `elbow` told: in an arm
  nearly straight the clip's elbow is out by a hair, now up and now down, and a hand that goes by it turns over
  within a frame.
- **Matches are left alone.** `grasp::bring` bends as it did; only `extras.rs` hands it `wrists::ease`.

## Consequences

- No arm of the film is past those limits in any frame.
- The studio's log says `astray` of a palm over 15 degrees or 3 cm from where its hold is told. A test cannot: it
  has her level, and at the stern, where she stands on end, holds that were sound in it were 107 degrees off.
- The people of `gone` have holds turned right over still: they are far off, and their hands too small to be made out.
- An elbow is no longer where a clip has it to the centimetre: where it passes over a rail or another's arm,
  tell it by `elbow`, on a hold or on the letting go after it.

# 0187 — Sound captions: what sounded, and from which side

Status: accepted (2026-12-18)

Summary: Sound captions: with the setting on, each positional cue that reaches the ears is a line of words low on the right (`sound::captions`), its chevron pointing at the sound as the view turns; what the eyes tell is told only from out of sight

## Context

Much of what a match tells comes by ear alone: steps closing from behind, a shove swung out of
view, her hull holed two decks down, her horn a second before a lurch. A player who cannot
hear, or plays with the sound off, had none of it.

## Decision

1. **Settings → Sound → Sound captions**, off unless asked for (`soundCaptions`).
2. **The captions are made where the sounds are** (`sound::captions`, fed by the client's cue
   loop): each positional cue that reaches the ears becomes a line of words with its place.
   The listener's own sounds are never told.
3. **Twenty kinds are told**, by what a player must know: steps, a shove swung, a fall, a
   splash, a swimmer, her groans, floods and pours, her horn, a deck collapsing, her cracking
   and holing, wreckage, glass, her lights failing and returning, a furnace drowned, a second
   life spent, the finder. Grunts, landings, creaks, hums, impacts and the stings say nothing
   a line would add.
4. **A sound is told from as far as it matters**: steps from 4 m, a shove from 6 m, a splash
   from 25 m, her own great sounds from anywhere. Through her walls it carries less far, by
   what `acoustics::arrive` left of it.
5. **What the eyes tell is told only from out of sight**: steps, a shove, a fall, a swimmer
   within about 57° of straight ahead make no line. Turning toward the steps clears the line.
6. **One line a kind**, on the nearest of it; at most four, the stalest giving way; a line
   stays 2.5 s after its sound was last heard.
7. **Each line has a chevron pointing at the sound** as the listener faces now (up ahead, down
   behind), so it turns with the view. A sound over or under the listener says so in words.
   They are drawn low on the right, clear of the Finder's marks.

## Consequences

- Measured on bots' matches (`--example listen` now tallies them): on the Titanic and the
  steamer a seat in the brawl has two lines up about half the time (steps and a shove, both
  out of sight), four under 6 % of it. Before the out-of-sight rule and the short reaches it
  had four lines 63 % of the time.
- Judged by measurement and by looking at the frames, not by a player who needs them: the
  reaches and the kinds told are a first setting.
- Not captioned: the score, the ambience, the engine and the alarm, which are kept sounds, not
  cues.

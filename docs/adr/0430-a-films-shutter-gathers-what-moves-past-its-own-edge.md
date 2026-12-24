# 0430 — A film's shutter gathers what moves past its own edge

Status: accepted (2026-12-24)

Summary: intro film's motion blur in four passes after TAA (`shutter.wgsl`, McGuire's tiles and Guertin's weights): each pixel's streak, the fastest in a tile, the fastest whose streak reaches a tile, then 18 taps half along that and half along the pixel's own way, weighed by which lies in front; open 1/96 s, no streak past a twelfth of the picture; a splash's drops drawn as long as it is open, broken small and over its mist; off in a match

Changes: revises 0037 (motion blur out of the finishing pass), revises 0368 (a shutter open 1/48 s), revises 0401 (water smeared by other water only), extends 0398 (how a sea's spray is drawn)

## Context

The finishing pass smeared each pixel along its own motion alone. What moved was therefore cut
sharp against what stood still behind it, its middle a blur inside a hard outline: a swung arm read
as a warped arm, and reviewers wrote of ghosts and of plastic. Water was kept from smearing her
hull by smearing it out of itself only, so a crest had a razor's edge. At 1/48 s, as a film
camera's, a face was wiped out by an ordinary turn of the head.

A great splash was drawn as bright needles: each drop a streak as long as a thirtieth of a second
of its way, thick and nearly white, over a mist too thin to be seen.

## Decision

1. **What moves spills over what it crosses.** `shutter.wgsl` reads the frame after TAA: `moved`
   writes each pixel's streak in pixels and its distance; `fastest` keeps the longest streak of each
   tile; `reaching` gives a tile the longest of those about it that is long enough to come to it;
   `smeared` gathers 18 taps, every other one along that streak and the rest along the pixel's own.
   A tap counts for what lies before the pixel and streaks over it, for what the pixel uncovers
   behind itself, and twice for what is level with it and goes the same way.
2. **It is open for 1/96 s**, and for no more than the motion of the last frames can vouch for. No
   streak is longer than a twelfth of the picture's height: a whip of the eye stays readable.
3. **Simulated water has its own way and its own depth in it**, so its edge is smeared as any other
   is, and her hull behind it is not dragged along.
4. **A sea's spray is drops and mist, by the same clock.** Its drops are as long as their way in
   1/96 s, half as thick as they were and cooler than what lights them; its clots and its puffs are
   the thicker for it. Seen from two hundred metres a splash is a body of white that thins out.
5. **A match has none of it.** The finishing pass is AMD's sharpening alone; the shutter's targets are
   made when a film first asks (`PostFx::motion_blur`).

## Consequences

- Four passes more in the film: their time is measured with the shots' (`docs/tools/film.md`).
- A tile is a quarter of the longest streak and two pixels over, so half a streak never reaches past
  the two tiles beside its own: a unit test holds the shader's count to it.

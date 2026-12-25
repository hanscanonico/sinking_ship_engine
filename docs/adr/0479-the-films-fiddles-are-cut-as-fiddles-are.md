# 0479 — The film's fiddles are cut as fiddles are, and a bow lies on its strings

Status: accepted (2026-12-24)

Summary: the band's violins and cello made again (`tools/models/fiddle.py` their lines, `film_fiddle.py` their build, `tools/varnish_violin.py` their one picture): arched plates with an edge over the ribs, f-holes, bridge, strings, pegbox and scroll; a finish `Varnish` that is that picture; a bow `held` `to` the `bridge` lies on the strings of the fiddle at the same man's chin; a hand may be turned where its clip has it (`grasps` with `ways` and no `on`)

Changes: revises 0369 (the band's instruments), extends 0431 (hands), extends 0439 (what is held)

## Context

The band is the shot of the film people know, and its violins were a flat outline with a box behind it, their bows
crossing the air in front of them. A close look at a violin is a look at its arching: the light runs over the belly
and stops in the channel at its edge.

## Decision

- **One set of lines.** `fiddle.py` is plain Python: three bouts to a side, the holes, where bridge, tailpiece and nut
  stand, how high the arch is, and where each part lies on the picture. Blender builds by it and the varnish is
  painted by it, so grain, purfling and holes fall where the wood does.
- **Holes are painted**, black with a lit rim: cut through a plate 3 mm thick they are not told apart from that at
  any distance the film looks from.
- **`Varnish` is a finish with a picture of its own**, as a saloon's carpet is, smooth, so that lamps run on it.
- **The bow is told by the fiddle, not by the man.** `Held::place` finds what the same person holds at the chin, takes
  the strings' place in its space, and lays the bow across it from the hand. A bow told by the man's own chest
  missed the strings by a hand's breadth on each of the three figures.
- **`ways` without `on`** turns a hand and leaves it where its clip has it: a bow arm moves by its clip, and only its
  wrist was wrong.

## Consequences

- A violin is 11,300 triangles and a cello 10,900; the film alone has them (kit `film`).
- `python tools/varnish_violin.py` paints the picture again in 18 seconds.

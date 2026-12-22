# 0170 — Bodies throw water, and spray takes her rooms' light

Status: accepted (2026-12-17); revised by 0171, 0179, 0247

Summary: Bodies throw water, and spray takes her rooms' light: sprites inside lit by `room_lit`, a baked sheet of water that tears for strides, falls and strokes, edges torn along the floor, a flooded room among the looks

Changes: revises 0160 (splashes), 0159 (the water's edge, the wet map's reading) and 0169 (a fall's foot)

## Context

Wading left a good wake (ADR 0159) but threw nothing one could see. Drops were soft round dots,
a stride's strength was scaled to a dry sprint no one reaches in water, and a swimmer threw
none. Worse, spray inside her was lit by lamps at half strength and a trace of sky, never by its
room: it hung nearly black in a bright corridor. The edge of water on a floor showed the 25 cm
columns it is worked out on.

## Decision

1. **Sprites inside her take their room's light** (`room_lit`), worked out once a sprite, in the
   vertex stage.
2. **Thrown water is a baked sheet that tears** (`splash_picture`): whole, then holes, strands and
   drops over its life, drawn out along its flight (unstretched, pieces met in round knots). Strides throw it as hard as wading allows, a fall throws a ring of it and
   a jet 0.2 s later, a swimmer throws some at each stroke.
3. **Edges are torn along the floor**, not by depth alone, and the wet map is read a little aside,
   so neither shows its columns. A fall goes to spray on whatever stands across it, not on level
   floors alone.
4. **Her water is less green** (`Water::MURKY`): it lit pale rails like neon.
5. **The looks gain a flooded room** (`freighter-flooding`): none showed water inside her.

## Consequences

- All spray inside her changes brightness with this, pours' as well.
- In your own eyes a stride's splash is mostly under the view; it is seen on others.

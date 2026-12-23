# 0065 — Each ship's own looks in a data file

Status: accepted (2026-12-09), revised by 0123 (`room_dressing`), 0385 (the fields of her outside)

Summary: Each ship's own looks in a data file (`game/drawing/data/ships.json`), every ship of `data/ships` with an entry

Changes: revises 0038 (its schemes read from the file, not matched by name in code) and 0043 (BENCHED, the file's `benches`)

## Context

ADR 0038 gave each ship type her own livery, and wrote it as code: `livery::scheme` matched her
data's name for her paints, lines, age, name and port, and fell through to a plain scheme of
age 0.8 for any other name, so a ship added to `data/ships` came out nameless and nothing
said so. Two more of her looks were her name in code: `house_dressing::BENCHED` listed the
ships whose houses have benches, and `hold_dressing` took any name holding "titanic" for a
liner whose crew keep no sea chests. Adding or restyling a ship meant editing three files of
Rust and finding the third.

## Decision

1. **One file of every ship's own looks**, `game/drawing/data/ships.json`: `paints` (named
   sRGB colours), `ships` (an entry per ship of `data/ships`: `age`; the tints `hull`,
   `bottom`, `house`, `funnel`, `funnel_top` by paint name; `sheer_line` {paint, wide,
   under}, `boot_top` {paint, up}, `upper` {paint, over}; `bow`, `stern`, `port_of`;
   `lettering`, `letter_white` when left out; `benches`; `liner`), and `unlisted`, the looks
   of a layout the file does not list (a hand-made test layout, an unnamed one).
2. **Where it lives**: beside the drawing, not under `data/`. `data/` is the Unity port's
   `Data/` and is held to it (`game/sim/tests/data_numbers.rs` hashes every number of every
   file there against the C# table); the ship layouts are held to the port's goldens and
   take no new fields. The drawing has no path to a data folder (it is handed layouts), so
   the file is built in with `include_str!` and read once (`ship_looks::all`) by the sim's
   own JSON reader: no new dependency, no file to ship, no path to plumb through the client.
   Changing it means building again, as a shader does.
3. **Read strictly**: a field the reader does not know, a paint the file does not name, or a
   value of the wrong kind is refused, saying where (`ship_looks::read`); `age` is required.
4. **A ship it does not list**: a test-only variant (`titanic_britannic`, a fixture's) wears
   the looks of the ship her name starts with and `_`, as `Fleet` gives her that ship's
   scenario; any other name the `unlisted` entry. Tests (`tests/ship_looks.rs`) hold that every
   ship of `data/ships` has an entry and every entry is a ship there, so a new ship without
   one fails CI rather than going nameless.
5. `livery::scheme(name)`, `house_dressing`'s benches (ADR 0043's BENCHED) and
   `hold_dressing`'s liner read `ship_looks::of(name)`. The palette constants that only the
   schemes used (`GOLD`, `WHITE`, `BLACK`, `FUNNEL_*`, `COPPER`, `NAVY`, `LETTER_WHITE`) are
   the file's paints now; `DRAFT_WHITE`, every ship's, stays in `livery.rs`.

## Consequences

- What is drawn for every ship of the fleet is unchanged: `tests/drawn.rs`'s snapshot (her
  livery written out, every family of her fittings digested) was taken before the move and
  holds after it, and the schemes read from the file were compared bit for bit with the old
  `scheme` for every ship before it went.
- A fixture's variant of a ship now wears her ship's name, paints and benches (before: none);
  she was a liner below before and still is. No shot of the looks' baseline shows one.
- 0038's table of schemes is the file's now; its strengths named in code (NAME_*, PORT_*,
  SCUPPER_*, DRAFT_*) stay in `livery.rs`, being the same for every ship.

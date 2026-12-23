# 0149 — Her doors hung and her cabins berthed

Status: accepted (2026-12-14); extended by 0412 (a curtain where no leaf has a wall)

Summary: Her doors hung and her cabins berthed: a leaf with no wall beside to fold back on opens square against a wall meeting its jamb (wood only) or as a pair sharing the doorway, laid only once every folded-back leaf has its wall, into the room before its passage, clear of windows; a berth cut short to fit (down to 1.5 m, 0.5 m before it) where no whole one does, else slung over heads in the cabin, from its corners in small quarters, lower under a low deckhead (not under 1.75 m); the Titanic refurnished; `no_door` 491 → 161, rooms with no berth 126 → 26

Changes: revises 0134 (a berth cut short, 0.5 m clear before it)

## Context

The room checker (ADR 0148) found 491 cabins, bathrooms, lavatories and dormitories on the
Titanic with a framed doorway and no leaf in it, and 126 sleeping rooms with no berth.

- **Doors.** A leaf was hung only folded back flat (176°) on the wall beside its jamb, which
  needs the leaf's width and 8 cm of wall. Her cabin doorways are 1.1 m wide and mostly sit at
  a room's corner, or between two stretches of wall under a metre long.
- **Berths.** Her third-class rooms are small (some 1.6 × 1.2 m), too small for a 1.9 m berth
  with a body's lane before it. A berth on the floor there would also leave no room to stand or
  cover the room's spawn. Her crew quarters' slung berths (LinerBerths) kept 0.75 m clear of
  every corner, more than a small room has. A berth slung at 2 m needs 2.5 m under the
  deckhead, and G deck has 2.34 m.

## Decision

1. **A leaf stands open one of three ways** (`door_fittings::Open`), tried in this order:
   - `Back`, as before;
   - `Square`: a wooden leaf opened 90° against a wall that meets its jamb, whose face is at
     most 0.3 m back from the jamb (`SIDE_GAP`, the leaves' `SWING_OFF`). The leaf swings off
     that wall no further than keeps it within `SWING_OFF` of it. A steel leaf's pin stands
     aside in its frame, where that wall would be, so a steel leaf never opens square.
   - `Pair`: two leaves share the doorway, each folded back from its own jamb. They split it
     in half where both walls allow, or unequally where one wall is shorter, neither leaf
     under 0.4 m.
2. **Every `Back` leaf is laid first**, over the whole ship, exactly as before. Square and paired
   leaves go only in the doorways still without one. A square or paired leaf therefore never
   puts a folded-back leaf off its wall. It opens into the room before its passage. It stays
   clear of windows by the reach at which `port_fittings` treats a window as behind a leaf
   (`WINDOW_WIDE`).
3. **A berth is cut short to fit**, in 5 cm steps down to 1.5 m (`room_furniture::SHORT_BERTH`),
   where no whole one fits:
   - the furnisher stands one on the floor with 0.5 m clear before it (room to stand at it,
     the checker's front) instead of a body's lane. The doorways, leaves, spawns and ways stay
     clear as before.
   - Where none fits on the floor, `cabin_fittings` slings berths in the cabin, drawn only
     (`sling_where_none`), as many as its name says.
   - LinerBerths' spots fall back to berths from a room's corners (`snug_spots`), none
     crossing another, none over a leaf.
4. **A berth is slung lower under a low deckhead**: at 2 m, or 0.5 m under the deckhead where
   that is lower, never under 1.75 m (`LOWEST_SLUNG`, over a body's 1.7 m).
5. **Her data is refurnished** (`examples/furnish.rs`): the furniture now keeps clear of the new
   leaves, and the berths cut short are added.

## Consequences

- The fleet's findings: 1,000 → 564.
  - `no_door`: 491 → 161 (the ferry's one stays).
  - Sleeping rooms with no berth: 126 → 26.
  - Furnished pieces: 500 → 512, including 19 more berths. Some pieces gave way to a leaf:
    3 WCs, 1 bath, 4 basins and 6 desks. One more bathroom has no bath (92 → 93); 6 fewer
    desks are flagged for having no chair.
- Steamer: leaves in doorways that had none; 4 of her cabin fittings give way to them.
- Titanic: 2,286 → 3,444 leaf pieces.
  - Some fittings gave way to new leaves: corridor fittings 6,499 → 6,230, public fittings
    −10, room dressing −16, service fittings −12.
  - One interior window face is hidden behind an open door.
- Her doors come in more sizes, so the client shares more meshes among them: the Titanic's leaf
  meshes go from 32 to 98, still about 35 leaves to a mesh. The client's cap
  (`her_leaves_come_back_hinged_and_share_their_meshes`) goes from 48 to 112.
- The steamer's gathered counts are moved, and the drawn snapshots rewritten.
- Left for later: 161 rooms whose doorways have no wall for a leaf to rest on, and 26 with no
  wall long enough even for a short berth, or no deckhead high enough to sling one.

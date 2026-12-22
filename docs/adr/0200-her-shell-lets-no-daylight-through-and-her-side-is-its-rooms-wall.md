# 0200 — Her shell lets no daylight through, and her side is its room's wall

Status: accepted (2026-12-18)

Summary: Her shell lets no daylight through, and her side is its room's wall: every strip of her shell stands every point its station's line holds (`hull_drawing::Seams`), so no corner lies along a neighbour's plate edge and no pixel of the open air shows through from inside; a room's light box ending within 1.5 m of her shell is taken out to it, so her side is lit as its room and its panes are that room's

## Context

The Titanic's swimming bath, shot along its length by day, showed its side wall blue and dotted
with white points like a night sky, in a room otherwise lit orange by its lamps. Two faults made
it, and both reach every room that has her shell for a wall.

**The points.** Each was one pixel at the frame's white, on the wall's own face (its normal and
depth those of the wall round it), at the same place at dusk as in the afternoon, and in rows up
the wall a station apart. Her shell is lofted strip by strip between stations (ADR 0041), and
each strip samples its two station lines at the girth shares of both (`rings`). So the strip
aft of a station and the strip fore of it stand different points on that station's line: each
has corners along the other's plate edges. The edges are the same line, but a rasteriser fills
neither exactly, and here and there a pixel between them shows what is behind: from inside her
by day, the open air, eight stops over the room. A count of corners lying along another plate's
edge on a station found 302,500 on the Titanic and 12,000 to 54,000 on each other ship.

**The blue.** A face inside her takes its ambient light from its room's box (ADR 0045) and next
to none from the sky (`inside_sky`, 0.0003). A room's box was its rectangle in her data, and her
rooms' rectangles end where her data's straight wall would be: the bath's at 13.1 m from her
middle line, with her shell 13.5 to 14 m out. Her side there was in no room's box, so it had no
room light at all, and what lit it was the screen's bounce off its own portholes, which is the
sky's colour. The portholes themselves were looked up 0.4 m inside their glass, also outside the
box, so the bath got no daylight through them.

## Decision

1. **A station's line holds one set of points, and every strip on it stands all of them**
   (`hull_drawing::Seams`). Before lofting, every point any strip stands on each station's line
   is gathered per side, points within a micrometre taken as one. A strip's ring is read back
   from that set, so a shared corner is the same number in both strips, and each edge of a ring
   takes in every point of the set that lies along it (within half a millimetre of its line: a
   ring may round a corner of the line by a hair). A plate with corners along its edges is drawn
   as fans: from its aft low corner over its fore edge, from its fore high corner over its aft
   edge. A corner taken in is shaded as the plate was there, its normal and paint place read
   along the edge, so nothing on her shell moves or changes shade. A sheer's strip that ends
   halfway to the next station keeps its free edge.
2. **A room's box is taken out to her shell where it ends just short of it**
   (`room_daylight::out_to_her_shell`): where the box's side is within 1.5 m inside her shell's
   widest over the box, and no other room on that deck lies between. Her side is then lit as the
   room is, and a pane in it is found to be that room's.

## Consequences

- No corner of any ship's shell lies along another plate's edge on a station
  (`no_corner_of_her_shell_stands_along_another_plates_edge`, the fleet). Her transom's plates
  still meet her strips' corners along their edges; no room looks at it.
- More triangles in her hull's mesh, an edge gaining the corners its neighbour strip had and it
  lacked: the Titanic's 190,308 become 251,780, the other ships' 7,300 to 31,900 become 9,900 to
  42,800 (a quarter to a third more).
- The swimming bath is lit by its portholes by day and its side wall is the colour of the room.
  Of eleven rooms shot both ways from one build, the bath changed all over, her third-class open
  space, second-class dining saloon and firemen's quarters in part (their sides now lit as the
  room), and seven not at all.
- Still dark and blue: a room's far end past her lamps' reach (ADR 0152's 40 m by the way), seen
  across her second-class dining saloon's 27 m.

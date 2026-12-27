# 0189 — Her mirrors show the room, and a named cabin is lined

Status: accepted (2026-12-18); revised by 0192, 0564

Summary: Her mirrors show the room, and a named cabin is lined: a flat mirror's picture is the scene drawn again from the eye's image behind its glass (`shoal_render::mirror`, `Renderer::set_mirrors`, up to four planes of the eye's room), cropped to the glass, ended past its room and drawn one a frame; the seat looked out of is drawn in mirrors alone; a room named a stateroom or a third-class room, its door and its passage are a cabin's whatever compartment her data has them in

## Context

Her 1,183 mirrors (washstands, the restaurant's and the saloons' wall glass) were a polished grey:
the screen's reflections (ADR 0029) hold only what the frame already shows, and a mirror shows what
stands behind the eye, so its glass fell back to the room's flat light. It was the plainest surface
in her best rooms. Eleven of her third-class rooms, aft on E deck, were rusted plate behind steel
doors: her data has their compartment as stores, and a room took its lining from its compartment.

## Decision

1. **A flat mirror's picture is the scene drawn again** from the eye's image behind its plane
   (`shoal_render::mirror`). The image is a proper camera, so faces keep their winding and the
   picture is the mirror's, left for right; a fragment of the glass reads it at its own place under
   the eye that drew it. The near plane is the glass itself (an oblique plane in reverse-Z), so
   nothing behind the wall is drawn.
2. **The game says which glass** (`Renderer::set_mirrors`, at most `MIRRORS` = 4 planes): the
   client gathers every flat piece of the mirror finish as it dresses her (`kit::Piece::flat_glass`),
   joins those on one wall of one room into one plane, and gives the planes of the eye's room that
   fill most of its sight (`client::mirrors`). Glass in another room, behind the eye or a speck in
   the distance keeps the flat light.
3. **A picture costs what it shows, so it is cut to that.** It is cropped to the glass's box on the
   screen and drawn at the screen's own grain, never finer; it ends past its room (the room's far
   side the way the glass faces, and 10 m more for its doors); its levels of detail are chosen as
   for a picture half the size; its sun shadows are one map over what it shows. One picture is drawn
   a frame: the first plane's, and every fourth frame the longest kept of the others; with no
   picture over 4 % of the frame, one every other frame. A still draws them all.
4. **A kept picture reaches past the sight's edge** (6 % for the first, 25 % for the rest), so an eye
   turning sees glass it had not yet drawn.
5. **The eye sees itself.** The seat looked out of is posed and drawn in mirrors alone
   (`LAYER_MIRRORED_ONLY`); its first-person arms are drawn in the frame alone
   (`LAYER_NOT_MIRRORED`). Its reflection stands as its body does, not as the arms are held.
6. **Mirrors follow the reflections' setting**: a preset without them draws none.
7. **A room named for who sleeps in it is lined as a cabin**, whatever compartment her data has it
   in, its door a cabin's door, and a passage onto such rooms is lined with them
   (`room_lining`, `door_fittings`).

## Consequences

- Measured on the à la carte restaurant, her heaviest room (1.7 million triangles in the glass):
  facing a mirror wall 2 m off, 75 frames a second where 112 were drawn without; looking down the
  room, 56 where 65 were. A washstand's glass is a few thousand pixels of a small room.
- A mirror in a mirror shows the other's last picture, one bounce deep.
- Light clusters lie over the image eye's whole sight and a cropped picture reads them from its
  origin (`LightGrid.origin`); lamps keep the shadow maps the frame gave them.
- The rooms' check counts three findings fewer (410); `hud_shots` now draws the online screen and
  the room's, host and guest, and the room's roster has a rule and marks the player's own row.

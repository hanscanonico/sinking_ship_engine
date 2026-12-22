# 0186 — A photo mode under the pause

Status: accepted (2026-12-18)

Summary: A photo mode under the pause: where the pause holds the match, the eye flies free with the HUD off (`State::Photo`, `client::photo`), the wheel zooms the lens, and Space saves the frame with nothing over it to `photos/` beside the settings

## Context

She is worth looking at as she goes down, and the only way to keep a picture of it was the
system's own screen grab, HUD and all, from wherever the seat happened to stand. The free eye
existed (Tab), but only for a seat already out: a dry seat left alone would stand still and
drown. Scripts could put the eye anywhere and save a frame; a player could not.

## Decision

1. **Pause → Photo mode**, offered where the pause holds the match (played or watched here, not
   online, where nothing stands still). It is a state of the flow (`State::Photo`): the match
   stays held as the pause held it, the pointer is the look's again.
2. **The eye flies free** while it frames (`client::photo::Photo`), by the free eye's own keys
   and the pad's sticks and triggers, kept out of the open sea as the free eye is (ADR 0100).
   Leaving gives the eye back as it was: in the seat's head, or free if it was free before.
   The seat played is drawn, as it is for any free eye. Tab does nothing while framing.
3. **The wheel zooms the lens**, from 8° to 100° top to bottom, starting from the lens in use.
4. **Nothing is drawn over the scene but one line** saying the keys, low on the frame; the HUD,
   the feed, the marks and the frame rate are off.
5. **Space, Enter, a click or the pad's south button saves the next frame** as a PNG with
   nothing over it, not even that line, at the window's size. It goes to `photos/` beside the
   settings, named by the moment to the millisecond so pictures sort as taken. The line says
   where it went for four seconds. Esc, the pause's key, the pad's east or start go back to
   the pause.
6. **A replay's plate has a Photo button** that saves the next frame the same way, the plate
   not in it, and says where it went on its hints' line. A replay has its own pause, paces
   and free eye already, so it needs no mode.

## Consequences

- The frame saved is read back from the GPU and written on the window's thread, as a
  playtest's `shot` is: a short hitch at the shutter, in a match that stands still.
- A playtest keeps its pictures in its own settings folder, never the player's.
- Not offered online, where nothing stands still. It could take it later: the eye and the
  shutter do not depend on the pause.
- No depth of field, roll, filters or time of day yet.

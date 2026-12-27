# 0575 — A frame of the window is steps, and one picture

Status: accepted (2026-12-27)

Summary: The window's file is a folder (`play/`: `frame`, `eye`, `asked`): a frame is its steps by name, its picture is taken in one place whether it is shown, shot, photographed, reported or recorded, and `Play::ask_flow` is how the flow is asked and obeyed; a refactor of it is held to a recorded match and to shots of the film, frame by frame

## Context

`Play::frame` was 297 lines. Four arms took the picture, each with its own copy of who gets the
pixels, and seven instants were carried through it for the `PROFILE=1` line. `Play::perform` was
110 lines, whole settings and connections inside its arms. "Ask the flow, then do what it asks"
was written out in ten places.

## Decision

- **`frame`**: `show_frame` reads what came, places the eye (`place_eye`), what floats
  (`float`), the scene (`scene`: her, her sound, her sinking, the people), then `picture`.
- **`picture`** renders to the window unless something is to be kept of the frame; then it is
  captured once and given to all who asked.
- **`Laps`** times the parts, each lap its own length.
- **`eye`** is where the window sees from and the water over it; **`asked`** what the flow asks.
- **`Play::ask_flow`** is the one way to ask the flow something that may ask back.
- A change here that means to draw the same is held to a recorded run (`--record`), whose frames
  repeat to the byte, and to a few of the film's shots (`--studio`), which repeat but for a rare
  hair: compare two runs of the old build with each other before blaming the new.

## Consequences

- The same frames: a match's 137 files, sound included, to the byte; seven shots of the film within
  what two runs of one build differ by.
- A shot taken while recording logs its frame, as any other does.

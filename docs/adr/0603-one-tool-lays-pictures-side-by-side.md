# 0603 — One tool lays pictures side by side

Status: accepted (2026-12-29)

Summary: `python tools/sheet.py PICTURE...` lays shots and frames of films on one named sheet to look at, whole or a part enlarged (`@left,top,right,bottom`), frames picked by number (`DIR#39,41,60-90/10`), as large as Claude sees one picture whole; in place of the Pillow script each session wrote anew

## Context

A look back over the sessions of 2026-12-15 to 2026-12-29 found about 2,200 commands pasting
pictures together with Pillow code written on the spot: shots before and after, a film's frames in
a strip, a part cropped and enlarged. Most long sessions wrote a `sheet.py`, `strip.py` or `crop.py`
of their own, and did so again in the next worktree. 143 times a picture was opened that was not
there.

## Decision

- **One tool, `tools/sheet.py`**, for what those scripts did: files, globs and folders of frames,
  parts cut in pixels or in shares, names, columns. A difference stays with `looks.py`, a blink with
  `flicker.py`, a model's parts with `model_sheet.py`.
- **No size is asked for.** It takes the columns that show the pictures largest within 1960 x 1470,
  3,710 of the 4,784 patches past which a picture is shrunk before Claude sees it. A small part is
  enlarged 4 times at most: past that it is blur.
- **Films of as many frames stay in step**, one's under the other's, as most sheets compare two
  builds at the same instants.
- **A name is what differs in the paths** (`old 39`, `new 39`); `--bare` leaves it off for a blind
  review.
- **All or nothing.** A picture missing, half written or cropped outside its edges ends it with
  exit 2, saying which and what frames there are; a sheet with a hole would be judged as whole.

## Consequences

- CLAUDE.md's line on playtests names it; its use is in `docs/tools/playtest.md`.
- Pillow is asked for from 10.1, the first whose own font takes a size.
- A sheet that needs more (arrows, a blind draw of left and right) is still a script; if one keeps
  coming back, it goes in here.

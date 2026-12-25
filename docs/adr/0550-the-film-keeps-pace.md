# 0550 — The film keeps pace: what it draws goes by how large it is seen

Status: accepted (2026-12-25)

Summary: no shot of the intro film takes over 33 ms a frame at its worst twentieth on an RTX 5070 Laptop at 1920x1080 (the crash took 103): its people have two lighter figures each (`farther.rs`), one of them for a whole shot by the nearest they are seen in it (`Acted::nearest`), and are drawn by the passes that see them alone (`SkinBatch::is_seen`, in a match too); drops of a simulated sea too fine to be seen one by one are packed as fewer, larger ones (`thinned` in `pack.py`); sprites are made, joined, sorted and written for the GPU on every core; what is see-through is not drawn under a film's bars (`Renderer::barred`); a far lock is drawn whole (`LOCK_CORE`) and hair's edges and torrents take two taps of a lamp's shadow; three flooded shots are drawn live at 0.75 to 0.8 of the settings' render scale (`Looks::scale`); `PROFILE=1` tells each shot's frame times

Changes: revises 0369 (one figure at every distance), 0398 (what is packed of a sea), 0447 and 0548 (what hair's edges cost), extends 0063 (who asks for a render scale), 0499 (which shadows a person is drawn into)

## Context

The film is played by the game itself, not from a video, and it had only ever been judged from recordings, where a frame
takes as long as it likes. Timed live, seven shots of forty went over 33 ms and the crash stood at 59:

| Shot | median, 95th of 100 before (ms) | after |
| --- | --- | --- |
| `crashes`, her back broken and the sea thrown up | 58.7, 103 | 23.6, 28.2 |
| `climbs`, out of the flood by the hand | 42.7, 52.4 | 25.6, 31.5 |
| `gone`, her stern going under | 34.0, 35.8 | 11.6, 13.1 |
| `staircase` | 33.6, 50.2 | 24.5, 32.0 |
| `held` | 32.7, 35.7 | 25.0, 27.0 |
| `salon` | 31.8, 34.3 | 30.1, 32.7 |
| `corridor` | 26.8, 42.0 | 21.0, 29.9 |

A person of the film is some 230,000 faces, and twenty of them on a deck were drawn whole into every cascade and
every lamp's shadow, seen there or not. The crash threw 2.7 million drops, most of them a tenth of a pixel. A head of
hair is thousands of blended ribbons, each lit by every lamp. Water before the lens is lit as dearly as a wall and drawn
over one.

## Decision

- **A person is drawn for how large they are seen.** Past 0.95 m of half the picture's height one ribbon of hair in
  three is left, 1.7 times as wide, and cloth and skin stray up to a millimetre; past 5 m one in ten, 7 mm, and the face
  does not move. A brow's and a moustache's hairs do not overlie, so those left take the whole width of those gone.
- **Nobody changes in the middle of a shot.** Which figure one has is settled as the shot opens, by the nearest they come
  to the lens in all of it.
- **People are left out of a pass that does not see them**, as things have long been.
- **A drop thinner than some share of a pixel is not drawn; its water is in the drops that are**, which grow for it
  (`STANDS`, 0.7: at 1 a cloud is grainy). Each sea is told by its own shot's lens.
- **The bars are not drawn under**, but for a twentieth of the height that a lens's blur reaches. What is solid there
  still is: water mirrors it.
- **Where the lens stands in water the picture is smaller**, and is brought up as a low setting's is. It is told by the
  shot, changes at a cut and nowhere else, and a recorded film or a studio's still is whole.

## Consequences

- Judge the film's pace by `--alone` with `PROFILE=1` before it is recorded, by whole medians: `SHOAL_PROFILE=gpu` samples
  a frame in sixty, another in each run.
- What was tried and gave nothing: half the taps for every lamp (1 ms in one room).
- In a match the people drawn into fewer passes and the sprites' upload are the gain; its figures and water are as they were.

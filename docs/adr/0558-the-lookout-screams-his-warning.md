# 0558 — The lookout screams his warning

Status: accepted (2026-12-25)

Summary: intro film's "Iceberg! Right ahead!" is screamed in fright, by a voice designed from words (Qwen3-TTS VoiceDesign, `voice/iceberg.wav`), its take chosen by what a listening model hears in it (a frightened yell, not a robot's voice); his face, breath, hands and body are laid to that take's seconds (`hails` in `film_acts.py`): a gasp, then all of him thrown out between the mast and the nest's rim at each cry; `Screams` is a face of its own (`film_faces.py`), its jaw let down past what a word takes, and nothing of a mouth's lining shows through a cheek any more

Changes: revises 0344 (the shout's voice), 0369 (a face's ways), 0370 (which model made the voice), 0431 (how he hails)

## Context

The owner on the film: the man who yells should "yell actually and sound worried. Currently the actor play is awful".
Every review until then had been of pictures. Heard by CLAP, which scores a sound against words, the line was 0.96 "a
robot voice" and 0.04 "a frightened man yelling a warning at the top of his lungs", spoken at 237 Hz: a man reading. In
the picture he stood straight, frowned as in anger, held two hands beside his cheeks and opened a small round mouth.

## Decision

- **A yell is yelled, not a spoken line made loud.** Exaggerating a reading voice, lowering it and driving it had given
  a hoarse reading. A model told what the man feels gives a voice at its limit, near 420 Hz and rising on "ahead".
- **No real person's voice is copied**: the voice is made from a description, and its model may be used and passed on
  (Apache-2.0).
- **The take is chosen by what is heard in it.** Of 78, those heard as a yell and a man's were ranked by fear against
  anger. The one chosen has 0.99 as a yell, and with the gasp of another take before it 0.77 fear to 0.20 anger.
- **He is acted to the sound, not the sound laid over him.** The mouth opens on the vowels and shuts for the b; brows are
  raised and drawn together, as fear has them, never lowered; the breath comes in before each cry and shakes after them.
- **All of him shouts.** The nest is open toward the mast: one hand on its rim and one on the mast, he throws himself out
  through the gap toward the bridge; at the second cry an arm is flung back at the ice.
- **A scream is no wider word.** A Blender shape key stops at a weight of 1 unless told of more, so a share past it had
  done nothing: `Screams` asks for 1.25 of the jaw and has it. Whatever of a mouth's lining shows its back to an eye at
  the side is out through the cheek, and is drawn in by up to 4 mm, no more, or it covers the lower teeth.

## Consequences

- The other two spoken lines, "Hard a-starboard!" and "Open the gate! Help us!", are still the first model's, and are
  heard as read without feeling (0.97 and 0.84). They want the same.
- `Screams` was made for a man: on the woman and the slender one a sliver of lining still shows at a cheek. Look close
  before one of them screams.
- CLAP tells a take from a take, alone. Under the film's wind and music it heard the old line as a yell too.

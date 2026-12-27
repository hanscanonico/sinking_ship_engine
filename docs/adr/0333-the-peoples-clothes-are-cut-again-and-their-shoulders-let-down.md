# 0333 — The people's clothes are cut again, and their shoulders let down

Status: accepted (2026-12-22); revised by 0421, 0480, 0565

Summary: The people's clothes are cut again, and their shoulders let down: `tools/figures/rework.py` reads the port's `.blend` and writes `art/figures/NAME/NAME.blend`: hats fitted to the skull, one-piece ties, whole shirts and waistcoats, an inside wherever a back is seen; a figure is bound in the stance its clothes were fitted in (`figure_bind`), its collarbones let down 15°; a pattern turns with a whole piece of cloth

## Context

The seven people are the Unity port's: MakeHuman's bodies and clothes, put together by its
`tools/figures/`, exported from its `.blend` files. Seen close in this game they had faults that no
light or shader could mend:

- Everyone stood shrugged, with square shoulders and a crease from neck to arm. MakeHuman fits its
  clothes to a body with its arms half down; the file rests with them straight out, its collarbones
  raised by 15°, and is bound there. Every move then turned the arms down from that shrug.
- The flat cap and the bowler sat on top of the head, wider than it. A lady's brim hid her eyes.
- A tie was a blade and a loose block over it, a gap between. A starched front ended in a straight
  edge below its collar, with bare neck above. A working shirt's front was a bib with a ragged foot,
  plain where the shirt was striped. A waistcoat was two bibs that met nowhere over the shoulder.
- Collars, coats, cuffs and hems had no inside, and the game does not draw a face's back: the ground
  showed through a woman's collar. Boots came through the trousers' shins.

## Decision

- **The figures' files are ours**, as her models are (ADR 0328). `tools/figures/rework.py` reads the
  port's `.blend`, which is never written, makes the parts below again and writes
  `art/figures/NAME/NAME.blend`; `tools/export_assets.py` takes that over the port's. The bodies,
  faces, hair, rig, takes and textures are still the port's, and nothing is generated.
- **What is worn is fitted by measuring.** The hats stand on a band run round the skull, 2 cm lower
  than they did, and a man's hair is cut and pressed in under it. A tie is one piece. A working
  shirt has a neckband, a yoke and one buttoned front down into its trousers, laid at the shirt's
  own scale so its stripe runs on. A waistcoat goes over the shoulders, and what it hides is cut
  away. A starched front goes up behind its collar.
- **An inside is made where one is seen.** For each face the script asks whether anything outside the
  whole outfit can see its back; those are lined with the same cloth, 1.6 mm within. The faces are
  triangles first: a bent quad and its twin fold along different diagonals and pass through one
  another.
- **A figure is bound as its clothes were fitted** (`figure_bind.rs`), after everything that is laid
  on it with its arms out: its corners are put where MakeHuman's stance has them, so at the file's
  rest nothing moves, and in every move the collarbones are let down by the 15° the rest held them
  up, the arms keeping their turn in the world.
- **A pattern turns with a whole piece of cloth** (`figure_shading::grain`). Each face used to choose
  alone whether it hung as a sleeve or a body, and stripes broke up at the shoulder; now an island
  mostly out along an arm is a sleeve, and a stray face takes its neighbours' piece.
- What the game mended at load for want of a better file is gone: the shirt carried up under its
  front, and the ribbon's normals.

## Consequences

- The parts' names, slots and far parts are as they were, so `figure_look` dresses the same seats.
  Shoulders, and with them hands, are 2 to 6 cm lower in every move; nothing in the sim reads them.
- What a seat wears near is 60,000 triangles for a man in a waistcoat (45,000 before), 50,000 in a
  suit (42,000) and 34,000 for a woman (30,000); a few metres off, 21,000, 19,000 and 12,000.
- On a striped shirt the pattern still breaks behind the shoulder, where the picture's layout turns
  under it. The cure is a layout of its own for the pattern, cut as a tailor would.
- To change a hat or a shirt, change `rework.py` and run it on the port's file, then
  `python tools/export_assets.py figures`.

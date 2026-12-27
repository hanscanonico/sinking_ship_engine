# 0565 — What is worn over another garment is borne by it, and a woman's hands hang outside her skirt

Status: accepted (2026-12-27)

Summary: as a figure is made ready, a skirt's top, belt and blouse take one ring of bones at the waist (`worn_over::waist`), what a coat hides of a shirt's front, collar and tie bears the coat's bones, lies under it or is cut away (`worn_over::starch`), and a working man's waistcoat and yoke are laid on his shirt, its straps made to lie over his shoulders (`waistcoat`); a woman's arms are let out from the shoulder till her hands are outside her skirt as it hangs (`skirt_cloth::hands_out`)

Changes: revises 0163 (a belt's lean and bones), 0333 (a waistcoat's place), 0480 (fronts and collars under a coat)

## Context

A look at every person close up found four faults, all in a match's people, some only as they bend:

- a woman's belt and skirt top stood off her waist by up to 4.2 cm as she walked, leant or was struck, with a dark hollow
  between: the skirt was borne by the pelvis and thighs, the blouse at the same height by the back;
- a man in a suit thrown back showed white patches of shirt by his collar and shoulder. The collar's foot is
  spread wide under the coat and turns with the neck; the coat goes with the collarbones;
- a waistcoat's fronts were cut to stand 3 to 5 cm off the chest, and its straps kept that height over the shoulder, as
  stiff flaps;
- idle, a woman's arms hang as a man's do, and her fingers were within her skirt.

## Decision

- **Mended at load, not in Blender.** `people::dress_figure` fits the garments first (`worn_over::fit`), before anything
  is laid on them. The files stay as they are, and the film's people, made ready the same way, gain by it too.
- **One ring at the waist.** At each height from 0.87 to 1.0 m, skirt and blouse go over to the blouse's mean bones at that
  height, a thigh's share given to the pelvis. The skirt's top is drawn in to 2 mm off the blouse, whose tail is 5 mm
  within. The belt lies 3.5 mm off both, its buckle leant with it, each corner borne by the cloth beneath it.
- **What a coat hides goes with the coat**: over the first 18 mm under its edge a front goes over to the coat's bones, at
  least 5 mm within it, and what is over 35 mm in is cut. Of a collar or tie, faces wholly under the coat are cut.
- **A waistcoat lies on its shirt**, 4.5 mm off it, by its bones. Each strap is laid again from above between the tops of
  front and back, at 0.82 of its width, its ends borne by what they are sewn to. The shirt has holes where it was
  thought hidden: over one, a strap lies by the shirt on both sides of it.
- **Hands outside the skirt.** The posed cloth is known by 16 columns of 9 points. Each arm of a woman on her feet is moved
  by two bones till wrist and finger joints are clear of it, less and less within 5 cm of her belt or past 14 cm deep. A
  wall stops it as it stops any limb. Not afloat, climbing, or with both hands on a ring.

`portraits` now takes any clip at any second (`clips=Stagger@0.3 thrown=10,25 turns=0.4,2.8 body=1.25,0.4`).

## Consequences

- In 64 poses of each figure (every move, and thrown back), a skirt's top is at most 5.5 mm off the blouse (42 before), a
  waistcoat at most 28 mm off its shirt (59), and a coat's shoulders are crossed by shirt on at most 2 faces (11).
  Tests hold these.
- Bending back hard, a waistcoat's front still lifts about a centimetre at its top edge: it is one stiff sheet there.
- The film's women do not have their hands let out: their arms are posed by hand.

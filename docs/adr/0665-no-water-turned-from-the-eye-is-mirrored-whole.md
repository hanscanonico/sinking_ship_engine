# 0665 — No water turned from the eye is mirrored whole

Status: accepted (2027-01-02)

Summary: in a match a facet of the open sea turned from the eye, which water facing it would hide, soon looks as if it faced it, and none is seen wholly edge on (`TURNED`, `FACES_LEAST` in `ocean.wgsl`), so the sky lies on the waves in lit brows that fade and no longer in flat grey plates; the film keeps its mirror

Changes: revises 0021 (how the sea's Fresnel takes a facet edge on or turned away), 0660 (the same, for the night sky given back)

## Context

Both reviewers of 0664 named one fault first: the sky's reflection lay "in flat, one-tone grey plates with hard, torn edges,
like paint or wet plastic". So had those of the rounds before it.

Painted, the plates were the facets within 6° of edge on to the eye and those turned from it. The ripples are leaned in the
shader and not raised in the mesh, so nothing hides a facet that leans away. Its cosine was held at zero, where a mirror is
whole, and all of them were given the same sky.

## Decision

1. **A facet turned from the eye is bent back to face it**, three times as far as it was turned and to a cosine of 0.22 at
   most. That one normal gives both how strongly the sky is mirrored and which part of it.
2. **Nothing is seen wholly edge on**: 0.02 is added to the square of the cosine, so a facet mirrors at most about half.
3. **At night** the share of the sky given back takes the bend without the least of item 2: with it, the crests lost the
   sheen that shows the waves' shape.

## Consequences

- **Blind review 111**: two reviewers, 16 new pairs of seven ships against 0664, six at dusk, six by day and four by night, a
  seed nothing was tuned on, the bar of 24 of 32 set beforehand: **32 of 32**, realism 5.61 for 4.62.
- Both also named rows of dark dots along the bright bands, which are facets just turned from the eye. **Blind review 112**
  set a bend of at most 0.10, with hardly a dot, against this one on eight of those scenes; it was to be merged with 10 of 16
  or more. It had **0 of 16**, 5.09 for 5.69: the plates came back. The dots stay.
- It costs nothing that could be measured at the tug's bow: 6.52 and 6.54 ms of the GPU for 6.50 and 6.55 by day, 6.37 and
  6.37 for 6.35 and 6.39 by night.
- From frame to frame the sea changes 8% less, and less in each of 28 clips.
- The film is the same, in `looms` and `parting`, to within 4 levels of 255.
- Nine looks change, each by little and only on the sea.
- **What both of 111 still name**: the sky's sheen in long combed streaks; the dots; whitecaps as lone white patches with no
  lip or trail; an even band of foam where the water meets her, and spray like a feathered fan; a flat, matte sea at night.

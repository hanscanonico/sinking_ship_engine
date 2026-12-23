# 0025 — Her lines hang, and are drawn no thinner than a pixel

Status: accepted (2026-12-06); revised by 0141, 0385 (the Titanic's)

Summary: Her lines hang, and are drawn no thinner than a pixel

## Context

Her rigging (RigFittings, SailRig) is drawn as parts of rigging.py's model — a rope (a laid
rope, 888 triangles) and a wire (an eight-sided tube, 32) a metre long along +X, 2.5 cm thick —
stretched from one end of a line to the other. Two things read wrong in the shots:

- Every line was a dead-straight rod, even the Titanic's wireless aerial, four wires over 183 m
  between her mastheads, and her signal halyards, which hang slack.
- Thin lines far off are thinner than a pixel. Rasterised, such a line covers a pixel centre
  only here and there: the aerial and the stays broke into dashes or vanished. FXAA (ADR 0022)
  smooths edges it is given; it cannot bring back pixels never drawn.

The look is held to a pixel-exact baseline and Crowd mode's p99 stands at the frame budget, so
whatever does this must be deterministic and nearly free.

## Decision

- **A line hangs** (`rig_fittings::Line::sag`, `at`, `hang`, `slack`): as a parabola under
  the straight run between its ends (a catenary this shallow is one), `sag` under it at its
  middle, a share of how far apart its ends are across her plan (so a line straight up and down
  hangs straight). By kind: the aerial's wires 2.5 % (the Titanic's 183 m hang 4.6 m), a signal
  halyard 6 %, stays and a derrick's topping lift taut at 0.5 % (a 30 m stay 15 cm); the barque's
  (`sail_rig::slack`) stays, backstays and bobstay 0.5 %, a yard's lift 1.2 %, its shrouds,
  ratlines (seized on the shrouds), futtocks and chain plates straight; a runner plumb under its
  hook, spars never bent.
- **Drawn in straight pieces** (`rig_fittings::places`, `pieces`): as many as keep each within
  `SAG_KEPT` (2 cm) of the curve (a chord of n stands sag/n² off it), at most 12; a line hanging
  less than that is one piece, as before.
- **Hanging clear of a body** (`clears`, `settled`): a line is held clear of a body along the
  curve it hangs in; where its sag would bring it into a body's way it hangs half as low, three
  times, then straight, and is dropped only where it was before. The tops under a line are found
  once for all the sags tried.
- **Wires in the renderer** (`DrawItem::wire`, pbr.wgsl's `wire_widened`): an item whose mesh is
  modelled along +X, each corner's y and z its offset from that axis. Its instance carries the
  flag in the normal matrix's spare corner (w of column 3, 1 for a wire); the lit vertex stage
  (the depth prepass and the lit pass share it) places the axis point and the offset, and pushes
  the offset out to `WIRE_LEAST_PX` (0.6) of a pixel at the axis's distance where it is shorter —
  the pixel's size from view_proj's second row (the focal length times a unit row of the view)
  and the frame's height. Over half a pixel, an eight-sided wire's narrowest silhouette still
  covers a pixel centre in every column or row it crosses, so its run never breaks. Near, it is
  drawn as modelled. Its paint (u along X, v round it) is scaled by its transform's own axes, so
  it stays laid on in metres however far a piece is stretched.
- **Opaque, not faded.** A wire thinner than a pixel would be drawn as a fraction of the
  background's colour; without blending the next best is a full pixel of its own, which FXAA
  then smooths. The widening is held to that pixel, no more.
- **Shadows at the true thickness**: the shadow passes keep their own vertex stage, which never
  widens (and the rigging casts none: no rigging part is in `fittings::CASTING`).
- **Drawn as instances** (`fittings::WIRES`, `Placement::wire`, the client's `Form::Wire`):
  every placement of the rope and the wire part, uncut and unfitted, is an instance of the
  part's own mesh at its stretched place, flagged a wire — not baked into her stretches as
  before. All her ropes are one draw, all her wires another.

## Consequences

- Her aerial, stays and halyards read as lines at any distance and hang; the looks change where
  rigging shows (titanic-menu, titanic-outside-sinking, and wherever a two-masted steamer's
  aerial is seen): accept the baseline again.
- Cost: a branch on a per-instance flag in the lit vertex stage (taken only by wires: two
  matrix-vector products and a length); a few more instances (the Titanic's aerial is 48 pieces);
  two draw calls for all her rigging, against a share of her baked stretches before.
- A rope's laid strands far off are pushed out to the same reach: it reads as a smooth line of
  its colour, which at that size it is.
- Not done: lines do not sway. Each piece is a static instance with no idea where along its line
  it lies, so a sway would need per-instance span data (where along the line each end lies, the
  line's span) and the match clock in the vertex stage; left for when a line's sway is worth it.
  The davits' falls are part of the davit's model (boat_davit's `fall`), short and taut under
  their boat, and are neither hung nor drawn as wires.

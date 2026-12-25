# 0391 — A blow bends no back further than one goes

Status: accepted (2026-12-23); revised by 0535 (the lean counts, the head too)

Summary: What throws a figure's back behind it (its clip and a blow's recoil) is eased from 14 degrees and stops short of 28 (`figure_sway::bends_back`, `people::hold_back`); each was tuned alone and nothing held their sum, so a seat shoved hard folded flat at the waist over legs that stood; bends forward are as they were; drawn only

Changes: none

## Context

Filmed on the steamer's deck, a seat shoved hard lay back at the waist, her back level and her
feet planted, for some ten frames. The Stagger clip throws the back 37 degrees by itself, the
recoil adds 18 at a plain shove and more at a harder one, and the lean tips the whole body up to
14 more the same way.

## Decision

- **After the clip and the bend, the back's throw behind it is measured, hips to neck in its
  model's space, and eased**: as thrown up to 14 degrees, less and less past it, never 28.
- **The turn back is shared down the spine and asked again until the neck is there**: shared so,
  a turn moves the neck by less than itself.
- The whole body's lean stays on top. In the film a back is at worst 39 degrees off upright.

## Consequences

- A harder blow is told by how long and how far its body goes, less by how far it bends.
- Bent forward (running, landing, crawling) or to its side a back is as its clip has it.
- The sim, digests, goldens and replays are unchanged.

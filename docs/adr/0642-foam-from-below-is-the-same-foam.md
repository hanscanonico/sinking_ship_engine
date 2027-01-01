# 0642 — Foam from below is the same foam

Status: accepted (2027-01-01); revised by 0644 (how the foam from below is lit); revised by 0645 (by what the foam from below is torn)

Summary: with the eye in the open sea its foam over it is drawn from the pictures the foam from above is (`foam_under` in `under_sea.wgsl`: the lace's rafts, the froth's bubbles and finer ones within a hand), by the shape of a pixel that lies long, bright where it is thin and dark where it is thick, in the water's hue; three noises stood there, a smooth grey sheet; where the foam lies is one function for both sides (`foam_rides` in `sea_wash.wgsl`), and the waves from below are read where their water rests, as from above

Changes: revises 0616 (its foam from below); revises 0615 (where the waves from below are read)

## Context

- **A grey slab.** Where the sea cuts across the view, the face from below was a smooth grey sheet, and blind reviewers
  named it: wet plastic, a hard-edged slab. ADR 0623 had left it so. It was three value noises, of which a near eye saw
  one soft blob.
- **The foam lay in two places.** From above it drifts down the wind, bends, and is read where the water rests before its
  orbit. From below it was read at the place itself, with none of that, so a raft cut by the eye's line did not meet
  itself. The waves' slopes had the same fault.

## Decision

1. **From below the foam is the sea's own pictures**, weighed as `foam_height` weighs them, with the same rafts open.
2. **By the shape of the pixel on the face.** From an eye in the water the face lies nearly along the look, and a pixel is
   up to seventeen times as long as it is wide. Taken for a square as long, all but the rafts was blurred away: that was
   the first try, and it was smoother than the noise.
3. **Finer bubbles within a hand of the eye**, where a texel of the picture is wider than a bubble.
4. **It lets the day through by how thick it is**, and sends down some of the light the water sends up. Water takes its red.
5. **`foam_rides` tells where the foam's picture is read, for both sides.** It asks the wind, which the sea's shared
   numbers now hold (`SeaContact.wind`). The film asks the same function and is as it was.

## Consequences

- Blind, two reviewers against the last build merged, 16 unseen pairs each time, the bar of 24 of 32 set beforehand:
  - 29 of 32, realism 5.00 for 3.42, with the pictures read at the place itself;
  - 30 of 32, realism 5.23 for 3.36, on other footage, with the foam where it lies from above. That is what is merged.
- Lost with both the second time: the freighter at dusk, with hardly any foam over the eye.
- Most of those pairs are from an eye put at the waterline, as few moments of a match filmed before had the sea across it.
- It costs 0.27 ms of the GPU with the eye under the sea: the pass takes 6.03 ms for 5.74, and 6.03 for 5.76 in the other
  order, alone at 1920x1080. With the eye over the water none was found.
- The 25 looks and the film are the same.
- Named by both reviewers now, and not mended here: the sky seen from in the water is stepped in flat bands with a
  contour each; foam from below is as white over its thick parts as over its thin; the water between it is bare.

# 0537 — Churned water dims the light on its way down too

Status: accepted (2026-12-25)

Summary: What lies under churned water is darkened by the air in it on the light's way down as well as on the look's way up (`AIR_DOWN` in `clear.wgsl`: twice the depth, as light scattered from all sides goes): the brass sill of every door, and a hall's whole pale floor, had shown through a raging flood as flat patches with torn edges; 31 of 32 blind

Changes: extends 0378 (what its air hides) and 0394 (how much)

## Context

Reviewers had named an orange strip at a doorway in review after review: her brass sill. ADR 0530 found that it is
seen through the water, and left it.

The water hid a floor along the look alone. The light's way down was counted for the water's own colour
(`WATER_DOWN`), but not for the air beaten into it, which does nearly all the hiding, so the floor lay in full
lamplight under it. Dark planks do not tell, brass and pale stone do.

## Decision

- The air dims the light over twice the depth, the mean way of light that comes from all sides. With the 0.7 the
  water's own colour is given, the strip was half as strong and still read as a sticker.
- Nothing is made of sills, and clear water shows her floor as it did.
- Whoever is in the water is spared it, as they are the rest of its air (`AIR_SPARES`).

## Consequences

- 31 of 32 blind (16 and 15), 10 of 10 in the views not opened while it was made; realism 5.9 of 10 to main's 5.0.
  Pairs were cut where the two differ most in colour. In a third of them little differs.
- The pale floor by the stairs, a yellow patch under a torrent that nobody had named, is hidden too: 7 of 10 from one.
- The swimmer is seen as well as before, by my eye; one reviewer had that pair for main, as a coin toss. The tug is unchanged.
- In shallow clear water behind a front the sill still shows, as it should.
- Not timed: another run held the GPU both times. It is one product and one sum a pixel more.

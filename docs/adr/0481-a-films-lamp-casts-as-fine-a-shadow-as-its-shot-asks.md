# 0481 — A film's lamp casts as fine a shadow as its shot asks

Status: accepted (2026-12-24); revised by 0502

Summary: a look's `shadows` says how many texels a side of a lamp's shadow face has (256 where untold and in every match, 512 or 1024; `Renderer::set_light_shadow_size`, `lights.rs`'s `Tiles`), its edge then as soft as the lamp's `globe` is wide; a contact shadow falls on cloth and hair only as far as they face their lamp (`CONTACT_FACES`), a painted fold leans less in a grazing light (`shade_folds`), soaked hair glints by the strand (`HAIR_WET_GLINTS`), and a card of smoke, mist or dust thins before what stands behind it (`thinned` in `sprites.wgsl`); a film's spray, steam and smoke shine of no day but the share its shot tells (`day`, none where untold), and no model is loaded with a tangent of no length (`tangent_along`)

Changes: extends 0037 (a lamp's shadow filter), revises 0448 (contact shadows on cloth), revises 0473 (folds in a low light), revises 0011 (sprites cut by what they meet)

## Context

One lantern in a boat lights the film's last people from half a metre. Its shadow map, 256 texels a face, drew a
finger's shadow as a stair, with an edge as hard as the lantern is soft; and what a match lights from over its
people's heads came here from the side, along the cloth: the folds of a sleeve, painted on a smooth arm, turned half
their pixels away from the light and read as blots, and the contact shadow of the arm's own far side fell on them.

## Decision

- **The atlas is shared out by the shot.** It stays 4096 texels a side: 42 lamps at 256, 10 at 512, 2 at 1024. A shot
  that asks for finer faces has few lamps. A match asks for none, and its picture is the one it had.
- **Over 256 a lamp's edge is blurred by its globe**, up to 7 texels: the filter's disc is laid on the plane of the face
  it lights and kept inside its tile, with twice the taps.
- **A contact shadow fades in with how far the cloth faces its lamp** (0 to 0.2 of the cosine): cloth and hair are lit
  past their edge, and a ray marched from there into the arm itself always meets it.
- **A fold's lean is lessened where the light grazes the cloth under it**, by how steeply it falls: a painted fold has no
  height to be lit by, and at that angle a real one is mostly lit crest.
- **A skirt takes none of the painted folds.** Its pleats are modelled; on a pleat's wall the folds' map, rolled round
  the body, is crushed to a line, and they stood there as rows of hooks from waist to hem.
- **Wet hair**: a strand glints or it does not (tones 0.45 to 0.95), and the white highlight's light is twice a dry
  one's, not three times. All of them glinting at once turned red hair grey under a rocket.
- **A coat's weave is felt where its map is drawn out.** That map is rolled round the body like a barrel: over the
  shoulder a metre of it lies over three of cloth, and twill stood there in ropes, in patches with straight edges. Past
  a quarter more than its own size the weave thins to none (`MAP_DRAWN`), as pilot cloth has none to see.
- **A card is flat and smoke is deep**: within 0.22 of its width, 0.7 m at the most, of the prepass's surface behind it,
  a facing card thins to nothing. Powder from the ice was cut in straight lines along her plates.
- **By night nothing shines of the day.** Every drop, mist and steam of a match adds a fixed white over its light, for
  the day behind it, and adds it after the exposure (`SpriteLook::glow`, 0.55 of white on a drop). In the film it was
  the one grey light on everything thrown: spray stood pink against the northern lights, and rain off a wave was grass.
  A shot tells the share it has of it, `day`; only the first funnel's splash has some. A match keeps all of it.
- **No tangent is nought.** A face too thin to have one is exported with a tangent of no length; its pixel is lit to no
  number, and the bounced light spread that over a hand's breadth of what stood by: a white smudge on a boat's side from
  one corner of a sleeve. The loader gives such a corner any tangent that lies along it, and the models are baked anew.
  A door's curtain, a stowed boat and the torn hull had such corners too, so matches are the better for it.

## Consequences

- In a match, smoke, steam and dust no longer end in a line where they meet a wall, one depth lookup a pixel of theirs.
- Cloth and hair under a match's lamps are drawn a little differently where they turn from the light.

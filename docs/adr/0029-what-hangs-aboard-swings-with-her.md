# 0029 — What hangs aboard swings with her

Status: accepted (2026-12-06)

## Context

She heaves, lists, trims and lurches as she sinks, a piece at a time once she breaks, and what
hangs aboard her showed none of it: her doors' leaves were baked or instanced at one place for
good, the lamp swing (`lamp_swing`, Unity's `LampSwing`) stepped by whatever was left of a frame
and was not hung in the client, and the hung boats' swing (`hung_boats::swing_step`, Unity's
`BoatSwing`) had no client at all. All of it is presentation: the sim must not change, and the
Crowd frame has no time to spare.

## Decision

1. **Her motion as felt aboard** (`drawing::her_motion`): each piece's turn and origin in the
   world at the last three ticks give how fast she turns, how fast that changes and how fast
   her origin speeds up; what a thing at a point of her feels is the world's gravity less her
   acceleration there (α × r and ω × (ω × r) included), in her ship space. A jump (seek, a piece
   breaking away, ticks over 0.5 s apart) is clamped (3 m/s², 0.8 rad/s²) or starts it again.
2. **One hinge, one pendulum** (`drawing::hinge_swing`): a thing turning about an axis fixed in
   her ship space, its weight's lever over its inertia, viscous damping, Coulomb friction on its
   pins (so a slight list leaves a leaf where it is), stops with a bounce. Stepped in fixed
   steps of 1/120 s of the match's clock (`Clock`): a 1/30 s frame swings it exactly as four of
   1/120 s. A clock gone back, or on by more than 60 steps, hangs it still where its pull brings
   it (`Hinge::hangs`).
3. **A placement can carry its hinge** (`Placement::hinge`, `Fittings::add_hinged`). The client
   gathers it as an instance of a shared mesh — never baked; its piece's mesh at its full place
   where it is not a shape shared anyway — and hands it back apart (`Fitted::hinged`). The
   Titanic's 2306 leaf items share 38 meshes (12 of them the leaves' own pieces); no door has a
   draw of its own.
4. **Doors.** A non-watertight leaf lying open against its wall (`door_fittings::hinge`) swings
   from against the wall (where it was set down) off it till its far edge stands `SWING_OFF`
   (0.3 m) off the wall: short of where a body's centre comes (the rules' 0.4 m body radius).
   Watertight leaves, which the sim shuts and which hold bodies back, slide as the pose says and
   are not hinged.
5. **The client** (`game/client/src/swinging.rs`): swings what stands within `NEAR` (25 m) of the
   eye in her ship space, on the piece it stands on; hangs 48 of the rest a frame still again
   where their pull brings them; draws what stands in her rooms no further than
   `far_cull::METRES`, as her other fittings there.
6. **Hung boats.** `hung_boats::dress` sets her runs of boats down among her fittings (the
   client's `gather_ship`, after her families: Unity hung them apart under her node), the boat,
   its cover, blocks and falls on its hinge (`hung_boats::hinge`: a pendulum about the line
   through its davits' heads, in no further than her boats' list limit, out as far as 60°), the
   davits' bars standing. What swings in the open air is swung within `NEAR_OPEN` (80 m).
7. **Lamps.** `LampSwing` keeps Unity's model (carried with her, pulled back toward plumb) but
   steps in fixed 1/120 s steps with the rest carried over, and can be pulled by what is felt
   (`step_felt`) rather than the world's down alone. Her lamps are not hung in the client yet
   (`ShipLamps::new(.., false)`): it waits for their fittings to be drawn.

## Not done, and why

- **Furniture.** Her rooms' furniture and her decks' benches are her layout's blockers: the
  match walks bodies round them where they stand. Sliding them would draw them where the match
  does not have them. Loose gear sliding is `deck_debris`'.
- **Her rigging's slack.** Her lines are baked into her stretches' meshes with their sag laid
  in; swinging them means a mesh rewritten every frame (ADR 0016) for little.
- **Signs, curtains.** Nothing of hers hangs so yet.

# 0322 — A burst is seen, felt and heard by how near it is

Status: accepted (2026-12-22); extends 0311; extended by 0544 (its faces wound one way)

Summary: A burst is seen, felt and heard by how near it is: her own wall copied, bowed and torn (`burst_skin`), its water one thick body that runs out of the hole (`pour_body`), needles through its seams, planks that land; falls drawn after all water (`Flow::over`), which had painted them out; shake, pad and lens by distance (`Felt`), lamps that falter, seams that hiss, ears dulled close by

Changes: extends 0311

## Context

Her rooms strain and burst (ADR 0311), but the wall that gave way stood unmoved till a picture of
torn plate lay over it, lit blue. The sea came through it as white beads and a flat sheet. The
view and the pad shook the same for a seat beside it and one at her other end, and nothing went on
sounding between two groans.

## Decision

**One look, by the match's time alone.** `burst_look::BurstLook` holds a burst's place, its head
and its two times. All that is seen and felt of it is worked out from the second asked for, so a
replay sought to any moment shows it as it was. `SinkingPlan` carries them.

**Her own wall gives way.** `burst_skin` copies the wall about each place that may burst, in 5 cm
patches of her own paint, as she is dressed. The copy bows out at each groan, then stands torn
round a ragged hole. The plate behind it is thrown wide (`What::Rent { blown }`), its hole black
water, not a gash's glow. Split planks and rivets fly, and come to rest on a floor: off a roof, on
the next deck of hers under them, or in the sea.

**Its water is one thick body, not a sheet.** `pour_body` throws a tongue of it, lumps riding
down it at its own speed, its first water leaving the hole as the wall goes. The seams spurt as
needles of the same body. `PourSpray` sheds drops along it and throws a blast of them as it
bursts. A side's old spray, jet and spurt cues are gone, as are the unlit splinters indoors.

**Falls are drawn after all water, froth after them** (`Flow::over`). All the falls of a piece are
one mesh and its flood another, ordered by the middles of their spheres: a flood drawn second
painted out the jet before it, leaving the part over dry floor as a cut card.

**Felt by how near it is.** `Felt` (a tremble, a blow and its way, a drenching) goes to the view
kick, the pad and the lens each frame. A burst shakes 2° beside it, a tenth of that at her other
end. It follows the view kick's setting, so off is still. `RoomBurst` no longer shakes everyone.

**Lamps about it** falter as it strains, go out as it bursts and come back in 2.4 s.

**Heard between the groans.** A loop of its own (`ship/seams`) hisses at the wall, louder and
higher as it nears its end. Ears close by are dulled for 2.6 s, from 0.22 s after, so the blast
itself is heard whole. `listen` takes `at=X,Y,Z` to stand the ears beside one.

## Consequences

- The sim is untouched: what bursts, when, and who it throws are as in 0311.
- Heard beside the freighter's hold wall (seed 1): over 4 kHz the seams rise 9 dB as it strains;
  the blast is some 8 dB over the mix before it.
- Any fall over a flood may look different, not a burst's alone: it is no longer painted out.
- Bots do not flee a straining room yet, nor does the jet push who stands in it.

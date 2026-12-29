# 0598 — A bot held where it goes tries something else

Status: accepted (2026-12-28); revised by 0600 (a lean that gets a bot nowhere), 0601 (pacing is no headway)

Summary: A bot walking nowhere tries what a player would, one thing after another (`BotUnstick`): shoves the crate, takes another door or stair, leaps out of a slot, backs out of the corner; what holds a nudge (off an edge, off the others, off a shove's line) for a second is stood at; a swim, a bonus, a ledge or a seat got nowhere with is let be; its feet are rounded as the sim's are, so on a wet roof it knows they are wet and climbs on hands and feet; a stair whose foot is awash is open from the stair as from the deck, and a deck awash is as deep as it is, not as it reads from a tread below it; called back up by the water twice in ten seconds, it stays up for eight; a body stopped by a deck's edge the tick it falls onto a stair lands on the stair, not under it; a match resumed from a snapshot recalls which crates rested; the soak counts `treads` and `bobs`

Changes: extends 0301 (one try of several), extends 0113 (what is given up: doors, swims, ledges, seats; two in turn), extends 0504 (the shallows, from a stair), extends 0255 (naps, in a match resumed), extends 0289 (a fall onto a stair that rose before it, stopped that tick)

## Context

The owner asked for no bots stuck, and better ones, hard above all. With the tempers in (ADR 0596)
22 of 480 hard matches had a stuck bot, and main before them 4 of 209. Hard sticks where normal
does not: it thinks every other tick, so whatever turns it back turns it back at once, for good.

Traced one by one, they were of five sorts:

- held by a loose crate, a body or a corner on the way to a door or stair;
- two rules in turn: a route out of a door and an edge's push back in, a jump's two ways;
- a nudge with no end: off an edge, off the others, off a seat's line, into a rail that holds it;
- shoving a seat pinned to a wall, which no shove moves;
- in the water, which `stuck` does not count: pressing at her side, or at a ledge it cannot climb.

A bot in a pinch had two answers: a wriggle, and since ADR 0301 a jump at a thing low enough to
land on.

## Decision

1. **A ladder** (`BotUnstick`). Walked on for 2 s within 1.75 body's radii of one place, on its
   feet and with nothing else holding it, a bot tries in turn: a shove at the prop in its way, at 2
   and 3.2 s; another door or stair, at 4 s; a leap, where no step of a body's radius leaves it
   standing, at 5 s; the way back over floor a whole body stands on, at 6.5 s; and again. With
   anybody within 1.3 m it neither shoves at a prop nor leaps. Between these it wriggles, to either
   side and back, and now its own way again: wedged beside a stair, that was the way out, and it was
   never once tried.
2. **What it cannot get to is let be** (`BotChase`, as a bonus is by ADR 0113): twice as long each
   time. A door or stair let be is not shut: it counts 60 m longer (`WalkSearch::dear`), so it is
   still taken where there is no other. A seat four shoves have not moved is let be too. Turning to
   another and back within 4 s goes on with the count: between two bonuses behind one railing it
   began anew at each turn, and neither was ever given up.
3. **A nudge held for a second is over** (`GivesWay`). Whatever sends a bot a little way off
   something, her low side, the others on its perch, an edge, a seat's line, ends where a wall or a
   rail holds it: it stands there and faces them. One that comes and goes within 4 s, a seat swinging
   past, is one nudge. Pulled inboard off one side and, within a stride, off the other, it is between
   the two and stands. On a deck that slides it the push goes on, for
   there the push is what holds it.
4. **A goal too narrow for its margin is stood on.** Pushed off an edge, and led back there by its
   own route within a second, it stands where the push began.
5. **In the water.** Pressing 1 s and no body's radius on, it lets the ledge or the bonus be for 8 s
   and looks for another. It swims for no bonus behind a wall. Off a stair with both ends under it
   goes up, and out of the water it goes on to where it is less deep, whatever the edges say.
6. **The shallows are the same from everywhere** (`WalkGraph::SHALLOW`, ADR 0504). Water up to 0.3 m
   closes no way, but two places asked otherwise. A search begun on a stair took any water at its foot
   for a shut way: a bot went down, found it shut, went up, found it open, for good. And from the last
   treads under a deck awash, the depth was read from the feet on the tread, so 0.22 m on the deck
   read 0.33 and the way out was a danger; it is read from the floor stepped up on.
7. **Called back up twice in 10 s, it stays up for 8** (`BotRefuge::calls_up`). The rule that sends
   a bot down for a bonus or a seat and the one that calls it out of rising water read the water by
   different places, so at a stair's head it turned about each half second. Staying up, it takes,
   fights and roams on its own deck.
8. **It warms up before a swim.** Dry, with water too deep to walk within 2.4 m of its way, it waits
   till its cold is 95% whole. Then it goes, and does not climb back out at the same place.
9. **Its feet are rounded as the sim's are** (`BotFooting::feet_on`). The sim holds single
   precision: a body on a roof at 2.4 m stands at 2.4000000954, and a bot reckoned its own at 2.4,
   in the room under the roof, which was dry. It never knew its feet were wet there, so it never
   went on hands and feet (ADR 0106) and slid into the sea it had climbed out of.

**A fall onto a stair is caught, stopped or not** (`Movement::ground`). ADR 0289 lands a falling body
on a stair that rose before it, and read where the body came from off its speed; stopped that very
tick by the deck at the stair's head it had none, so it fell through the steps and was shut in
under them, a bot or a player. `move_` now hands on where each body stood, not its height alone.
Siblings looked at: a deck is level, so its height is the same from both ends of a tick; on its
feet a body is put a step up; a crate falls by code of its own that reads as if it had the same hole (not tried), and is left.

**A match resumed recalls what rested** (`Hazards::recall`). A crate pinned on a slope is looked at each
8th tick (ADR 0255), and what naps is not in a snapshot, so a resumed match woke it and moved it up
to a tenth of a millimetre: 25 of 40 matches of main's own bots did not go on as they had, and only
the one seed the test plays did. A crate still where her slope at the last tick outdoes its grip was
pinned, so that is recalled when a match is made from a snapshot. Packed against others one may
still lie one rounding of single precision off (7 of 40), which the test now allows, for a crate
alone: the rest would need a field more in every snapshot.

The soak has two soft findings more, for `stuck` counts only bots on their feet: `treads`, 4 s of
strokes that get nowhere, and `bobs`, into the water four times in 20 s with nobody shoving, off a
deck a body can stand on.

## Consequences

Bots stuck, on seeds nothing was mended on:

| | main (with the tempers) | now |
|---|---|---|
| hard, five ships | 11 in 300 matches | 0 in 1,000 |
| normal, five ships | 4 in 960 | 0 in 960 |
| easy, five ships | not counted | 0 in 300 |
| hard, freighter and Titanic, 8 and 16 seats | not counted | 0 in 24 |

None in 2,284 matches is not never: two batches before the last had one each in about 1,000, a sway
since mended and a seat fighting in a corner with five others at it, which the count cannot tell from
stuck. Hard bots that tread fell from 4.0 to 0.9%, and that bob from 2.6 to 2.1%.

Hard over the same 200 matches (`tempers`): it falls in of itself 0.67 times a match (0.81 before),
sends others in 1.50 times (1.34), and 12% of its knockouts are its own doing (15%). Matches are as
long. Against normal it wins 77% ±4 (80% before: no change that can be told). Contacts: 363 findings,
main's own.

Left: a bot on a ledge of a ship on her side, and one in a cabin heeled 21° and wet, which nothing it
presses would get out.

## What was tried and lost

Judged by `rivals`, 240 matches of hard against hard with one thing changed (50% is no better, ±3 to
4%):

- hard's own knobs, nine of them, each way: a plateau. `bonus_weight` 1.8 won 59% on the seeds it
  was picked on and 49% on others: confirm a knob on seeds it was not tuned on;
- going for a seat seen swimming, 46.7%, and warming up before a fight, 47.5%;
- more appetite for bonuses in the four tempers that win least: it only moved the wins about, and
  bunched them again (the fullest place 54 to 57% of the seats);
- a floor route that goes round deep water (`BotFloorWay` with the pose): falls of its own into the
  sea 10.5 and 10.9% of knockouts by the cold, without and with it, over 300 matches each.

What did make hard stronger is ADR 0596: hard with no temper wins 41% against hard with them.

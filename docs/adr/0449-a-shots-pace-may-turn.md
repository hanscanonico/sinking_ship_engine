# 0449 — A shot's pace may turn, and the sea throws up what she still held

Status: accepted (2026-12-24)

Summary: a shot's `pace` may be told by its second (`intro::pace`), so her stern hangs, gathers way and is gone with three seconds left for her last air to burst up after her; a shot at a great pace has nothing loose in her, or its match cannot keep up; her wounds breathe soot, steam and dust (`billows`); a simulated water has its `clouds`, and froth far off is lit as one; what a hand lets go of falls (`drops`); how late it is stands in the picture's corner (`hour`)

Changes: extends 0344 (the reel), extends 0369 (what is torn off along a line), extends 0398 (its waters), extends 0422 (its sky and its berg), extends 0431 (hands that hold)

## Context

The fourth round of reviewers said she went down "at constant speed like a lift into a mirror": a
shot ran the match at one pace, her stern falls through the sea at one speed there, and the shot
ended half a second after the sea closed over her, before any of what was simulated for that. They
also saw a break without dust or steam, floors through a flood that should hide them, foil for
froth, a shovel that vanished from a hand, and a dinner cut straight to life-jackets.

Played in real time for the first time since the reel grew, the film stood still for five seconds
where her stern rears up, and went at 17 frames a second as the ice ground along her.

## Decision

1. **`pace` is a number, or `[[second, pace], …]`** gone between evenly. The match thread is asked
   for the pace it will have two frames on, and the shot's own second is worked back from the match's
   ticks, so people, sounds and lamps keep the shot's time whatever the match's is. Her last plunge
   goes from 0.6 m/s to 8 in five seconds, and `film_reel.SHUTS` is when the sea shuts.
2. **A shot at over three times the match's pace has nothing loose in her** (`Staged::bare`): what
   tumbled about inside as she stood up took 8 ms a tick, twice the time there was. With nobody
   aboard and nothing loose a tick is her sinking's clock alone, 0.1 ms. A shot that is up longer
   than its seconds says so in the log, and `the_films_matches_are_timed` tells what each asks.
3. **What she held comes up in bursts.** `wells` in `waters.py` have a `hard`ness: a boil heaves, a
   burst is shot up. Their tops are `plunges`, for a simulation this coarse has no spray that high.
4. **`billows`** roll out of a wound of hers: soot from a fallen funnel's stump, steam where the
   boilers are opened, dust off her decks as she parts. Each is `lit` for its first second by what
   burns in there; after it by the night, so it goes from gold to grey as it drifts off.
5. **`clouds` (0 to 1) of a torrent** is the air and silt in it: at 0.5 a tiled floor under 40 cm is
   lost. Froth whose lumps are as small as a pixel shines dully, and from 60 to 190 m its lumps are
   lit as one: each lit by itself, they are foil. In a room a drop is drawn a third as long as at sea
   and the mist about it is thinner: a wave down a corridor was fog, and a stokehold's was straw.
6. **A flood takes every way it has**: the corridor's simulation holds the passage across it, or the
   wave ended there in a cut edge in mid-air.
7. **`drops` on what a hand holds** is the floor it falls to when `during` ends: it goes from where it
   was last held, never flung up, and comes to lie flat.
8. **`how: hour`** is a small line in the lower corner: 1:30 am where the life-jackets are first
   seen, 2:20 am as she goes.
9. **A greatcoat is a bridge coat** (`film_wear.py`): lapels folded back off a tie, or off a jersey
   under a muffler, two rows of buttons, three rings on a cuff. Its breast is weighted by the mean
   about each place: under it a jacket's own lapels go each its own way, and its cloth rippled. A
   blouse is lined under the arms, for the game draws no back of a face, and cloth folded over
   itself there was a black tear.

The rest of the round: the northern lights hang in folded curtains; the sea's mirror near the eye is
as thick as the water there; a petal lets the lantern through; her foremost ports glow in the bow
wave; lifebelts are blocks of cork in canvas of four tints; the title stands in the sky; a chip of
ice asks once how broad she is where it broke off, not every frame.

## Consequences

- A shot whose pace turns keeps its film seconds and changes where she is: her path (`paths.py`) and
  its simulated water are made again.
- A shot at a great pace may not look into her: her furniture is not there.

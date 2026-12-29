# The intro film

The game opens on it (ADR 0344): shots of one sinking of the Titanic, staged live. What a shot holds
is told in `assets/film/intro.json`, the reel, read at each start: change it and film again, no
build. `Shot` in `game/client/src/intro/reel.rs` lists what may stand in one, and a field it does not
know leaves the game without its film (`WARN no intro: …`), so run
`cargo test --profile play -p last_one_dry --lib -- intro::` after a change.

## Filming it

- **Whole**: `last_one_dry --unseen --intro --drive "rec intro; wait 190; quit" --record DIR --draft
  --size 1280x720`; the wait is longer than the film. At 1920x1080 it takes some 10 minutes. Without `--record`, `--intro` opens a playtest on it; any key
  leaves it (`key space`). To join its frames to its mix (`listen -- OUT.wav film`, `sound.md`), lay both from the
  first shot: the card is its own seconds long in the mix (4.2) and a few frames longer in the recording.
- **A shot at a time**: `--unseen --intro --studio FILE --record DIR` keeps one game open and films
  each line written to FILE, `SHOT FOLDER [S | S..S]...`, to `DIR/FOLDER`, the reel read anew: a
  still in a few seconds, a shot whole when no second is named. `quit` closes it, and so do 150 s
  with nothing asked (so write `quit` last: read with the others, it goes before them). Filmed taller than wide, a shot
  has no bars (`--size 1080x1920`). End it before a build or `cargo test -p last_one_dry`: it holds the exe.
  With `--view grid`, or one buffer's name, it films what the shot is drawn from (`playtest.md`): a
  black patch is found there to be shut in, or only turned from every light.
- **How soon it begins** (ADR 0607): `PROFILE=1 last_one_dry --intro --alone --drive "until NORTH 900; wait 14; quit"`. The log
  tells what the card waits for (`intro: waits for …`), when it is let go (`its card up`), and each long frame's cause. Measure it
  twice, with no build on: another session's halves the pace. To see it on a weak processor, run it `--unseen` with
  `ProcessorAffinity` 15 (four threads).
- At which second she floods, breaks and drops her funnels: `cargo test --profile play -p
  last_one_dry -- the_films_sinking_is_told --nocapture`. A shot named `after` one of those keeps
  its time when she sinks otherwise (ADR 0399). A told flood may not cross her breaking.

## What to know of a shot

- Points on `sea` are metres over its face; `on: her`, metres of her own space. `faces` 0 looks to
  her bow, 90 to starboard. Seat 100 + n is the shot's nth extra.
- `looks` is how it is lit, exposed, graded and focused (ADR 0368): `ev` lower is brighter; a
  `key` 60 to 80° off the lens gives a face its form, one beside it flattens it; spray wants its
  light from the side or behind. Judge a light by its frames in a row. A lamp that does not
  `casts` shines through all in its way, a head of hair onto its forehead too.
- People are drawn into the shadows of the film's own lamps (ADR 0499), so those shape a face: one 50 to
  70° off the lens and over the eyes, a weaker one of another colour behind it for an edge. `shadows` 1024 for a
  close-up. A room of white boards glows in every lamp: there make each a spot (`toward`, `spread`) on whom it is for.
- They are lit by a `soft` too, a wide screen's light by the lens that falls on bodies alone (ADR 0448): its lux a
  share of 2.5·2^ev, 0.05 to 0.25; over that a face goes flat. `seen` is that screen's own cd/m² in the wet of an
  eye, 25 times 2.5·2^ev for white: with none their eyes are dead. Its `from` goes to the side the face looks to, or
  the glint is not on the iris.
- By night ice is the palest thing there is: a wide cold key on the face it turns to the lens and a low blue fill, then
  a rim. Ice that falls by her own lamps is stone until a lamp of 10000 K stands behind it. She herself, her lamps out, is
  lit from astern and a little to the lens's side by a key 80 `wide`: a narrow one draws her every frame as a rib. `mist`
  over 0.1 beside a dark hull is puffs hung on it (ADR 0523).
- `mains` under 0.4 is her emergency light, and turns her lamps' glass and glow red: keep over it, and scale the shot's own
  lamps and its `ev` together for a darker room. `fires` may pass 1, and dims or raises what burns: her fires, candles and
  the silk lampshades of `covers_four`.
- A grand room is made by lamps that stand in the picture, a pool of light under each, and people at every table: lit from
  its ceiling alone it is an empty hall.
- Stars behind a face out of focus are snow: `stars` near 0 there.
- A room is lit by what is in it alone, but for its water. `failing` puts out her lamps along a stretch of her, each by
  its own seconds, over what `mains` leaves them all (ADR 0508), and her panes, ports and deck lamps there too once
  under half (ADR 0524).
- Water indoors wants light of its own from before it as it comes, 4700 to 5200 K and lit only while it passes, and
  every lamp behind it out: her lamps make foam mud, one shining through a wave makes it bottle glass. Few `clouds`
  (0.1 to 0.22), and a grade that lifts neither blue nor red over green, or foam is milk or lilac (ADR 0525).
- `bounce` in a look is the share of each lamp's light that comes back from all about it (ADR 0502).
- `pace` is how many times the match's own the shot goes at, or that by its second, `[[0, 1.5], [6, 20]]`
  (ADR 0449): her extras, sounds and lamps go by the shot's seconds all the same. Over three times the
  match's nothing loose is in her, so such a shot may not look inside.
- Play it through in real time after a change, before recording it (`--alone`, `PROFILE=1`): the log says which shot was
  up longer than its seconds, and of each its median frame, its worst twentieth and the ten parts of it one after another.
  Keep that twentieth under 33 ms at 1920x1080 on the owner's laptop (ADR 0550). An extra is drawn all through a shot as
  finely as the nearest they come to its lens asks: twenty by the lens are twenty whole figures. Where water fills the
  lens, `scale` in its look (0.75) draws the shot smaller while it plays live; a recorded film and a still are whole. And `cargo test --profile play -p last_one_dry --lib -- --ignored --nocapture
  the_films_matches_are_timed` how much of the time there is each shot's match takes.
- `says` is `speech`, `title`, or `hour` for how late it is: a word there wants its line in `data/locale`.
- A look straight down a deck, or along one stood on end, reads as a floor: keep the sea or the
  horizon in it. What is under a metre from the lens is blurred till it is half seen through.
- `extras`, `props`, `boats`, `floods`, `gushes`, `boils`, `blazes`, `billows`, `sparks`, `shears`,
  `plunges`, `rockets` and `sheds` go by the shot's own seconds (ADR 0369), `gape` too (ADR 0399).
- Only the lamp strongest at the eye darkens what its light grazes, over 25 cm and hard-edged: a soft
  lamp by the lens that is the strongest there, and `casts` on the others, keep it off a face.
- Judge an edge on a still of the film's own size, enlarged by whole numbers: a small one hides steps and dots. The lens
  works on each frame before they are averaged, and nothing is sharpened (ADR 0536). Teeth along a key's shadow want it
  `wide`; dots along a seam of hers are a lit room behind it: put it out by `failing`.
- `steams` (m/s) sends the sea, her smoke and her flags by her, who stays where she is (ADR 0420).
  `cleared` strikes what is drawn of her with its middle in a box (ADR 0422): the way to have an
  armchair of hers out of a picture. What is struck is a whole item: a laid table goes piece by piece of its finishes,
  each with its middle at the table's. The shot's own `piece` says which half `on: her` is once she parts.
- An extra's hand holds by `grasps` (ADR 0431): `on` a point, `{"extra": n, "hand": "left", "off": [thumb,
  fingers, palm]}`, `{"extra": n, "breast": [left, up, ahead]}`, its own `{"breast": …}` or `{"mouth": …}`,
  or another's, `{"extra": n, "mouth": …}` (ADR 0501), who then comes before it in the list; `ways` are the
  way its fingers go and its palm looks, told as `on` is (for a point in the shot's own axes, whichever way
  that one faces), `shape` a clip whose fingers it has. A palm comes no further than 62 cm from its
  shoulder. A pointing arm is foreshortened to nothing toward what stands behind it: put what it points at
  to a side of the head, and swing the arm across the picture to end on it. His other hand comes in to something near
  him, or two arms out are a scarecrow, and his body turns with his head, or it snaps round alone. `ways` with no `on` turns a hand
  where its clip has it, told in its own breast's space, and with neither it lets go (ADR 0479). A clip of
  `film_acts.py` is played `once`; `shivers` is 0 to 1; `holds` hands a thing over by `during`, and with
  `drops`, the floor's height, lets it fall there when that ends; with `over` it glides in so many seconds from the hand
  that held it till that very moment. A bow held `to` the `bridge` lies on the
  strings of the fiddle that extra has at the `chin`.
- A grasp may also hold an arm, `on: {"extra": n, "arm": "left", "along": 0.7, "off": [left, up, ahead]}`: 1 is its
  elbow, 2 its wrist. `elbow: [left, up, ahead]` is the way the holder's own is out; an arm raised past 50 degrees lifts
  its shoulder by itself.
- Every arm of the film is kept to what a wrist and an elbow can do (`wrists.rs`, ADR 0597): a hold no arm can make
  comes out with its palm turned from how it was told, and the studio's log says `astray` of it, by how much and when.
  Try its `elbow` before its `ways`: an arm nearly straight with none told turns its hand over in a frame. Give all
  the holds of one hand the same or nearly, and the grasp that lets go too; told inward, across the breast, it tears
  the sleeve at the armpit.
- The studio's log prints every head and hand of a frame: a hand that is not where it was told is out of reach. A lifebelt
  stands 0.29 m before a man's breast (0.31 a stout one's), 0.25 before a woman's, a bare coat 0.22: told nearer, a hand
  is sunk in it, and a pointing or pleading one is a stump.
- A stick lies aslant in a hand, 22 degrees nearer the wrist by the little finger, its middle 0.085 m from the wrist.
  `cargo run -p drawing --example after_rail` prints where her rail at the stern goes, for the hands on it.
- A hand laid on a cheek is `HandWraps`, its point 5 cm out from the skin: flat, it is a claw or goes into the face.
- A prop is `worked` by `[[second, [x, y, z]], …]`, the degrees it has then been turned about its own axes, and a hand
  takes hold `on: {"prop": n, "at": [x, y, z]}`, a point of that prop's own space, and goes with it (ADR 0526).
- What is spread into a shot by `**` takes the place of the lists told before it: a shot with boats hands its own `props`
  and `lamps` on to them. Hers at the break were lost so for ten rounds, and she broke in the dark.
- `gape` bends her at a `hinge`: `by` is `[second, stern's degrees fallen, bow's degrees down]`, and `swings`
  `[second, degrees]` her stern gone round about the upright there (ADR 0524). The water about her is simulated again
  after a change of it, on a new `paths.json`.
- `deadwood` shuts her middle screw's aperture in a shot of her stern from far: the sky through it is a white patch.
- `lies: [from, over]` has an extra that falls on her deck go over from the world's upright to hers.
- `regards` is told by when it begins and `over` how long: a head goes by the angle it has to turn, its eyes first, so two
  that hear one thing are told apart by a third of a second or they turn as one.
- Gaits have paces of their own, m/s: Walk and Formal 0.8, Wade 0.6, Flee 0.9, Run 2.3, Sprint 3.0. Told to go faster than
  one and a half times that, legs are a film run fast; `cargo test -p last_one_dry --lib -- --ignored too_fast` lists who
  goes faster, and whose head or hand jumps: a still hides both.
- A gait lies over the clips an extra `plays` and goes over 0.35 s to what lies beneath as it ends: an act after a run
  begins, with no `over`, a third of a second before the run does end, or they stand up straight between (ADR 0512).
- An extra's walk that begins as its last one ends goes on from it without a stop; up a stair give it
  a `rate`, for a gait goes by the ground it covers. `soaked` is for a `person` with slicked hair and a
  `slender` woman's pompadour only: another keeps their dry hair (ADR 0421).
- `billows` are `soot`, `steam` or `dust` out of a wound (ADR 0449): dark ones are seen only before a light or
  the sky, so give those off in the night a `lit`, times their colour as they leave what burns in there.
- `aurora` is `[light, bearing]`; let the `key` come from there, with a `tint` (ADR 0422).
- A boat with `afloat` (metres across it) lies on every wave the sea is drawn with and leans as that does
  (ADR 0437), and keeps to the sea's own space in a shot told `on: her` (ADR 0513): for a small thing give it `rocks: [0, degrees]` too, or it heaves as a lifeboat does. What an
  oar is held `to` is `{"hung": [x, y, z]}`, a point of the boat it rides.
- `shutter` in a look is how short a frame is, in parts of a second: 96 unless told; 250 to 300 where drops are flung
  across the lens, or they are drawn out to fur; about 50 where a body of white water comes at it, whose foam is a
  mottled wall at 250 and streaks along its way at 50.
- `shadows` in a look is how many texels a side a lamp's shadow face has: 256 unless told, 512 for at most ten lamps
  that cast, 1024 for two. Over 256 the shadow's edge is as soft as the lamp's `globe` is wide (ADR 0481).
- `rings` are what something small makes on the sea where it touches it: `{"from", "at": [x, z], "high"}`, metres; under
  2 mm they are lost in its own ripples. Of a `plunges`, `mist` is the share of its cloud and `grains` the size of what it
  throws: 0.1 and 0.5 for one body, or it goes in like a shell.
- `silt` 0 to 1 in a look: flakes, and a glow about the lamp, for an eye in her water (ADR 0439).
- A part, hat or head of hair for the film alone goes in `figure_look::filmed_only`, or every match loads it;
  one of those worn in a match comes out of it (ADR 0438). A new act is named in `tools/export_gltf.py` too.
- `fill {lux, kelvin, tint}` lifts a night's shadows; 0.01 to 0.02 lux, or black goes grey (ADR 0433).
- `day` 0 to 1 in a look: the share of a match's day-white its spray, steam and smoke shine of. None where untold:
  give a far splash some if it is lost in the dark (ADR 0481).
- Keep who looks at what on one side: from port her bow is to the left of the picture, from
  starboard to the right, and a cut that crosses over turns her round.

## Its water

Water that curls over or is flung up is simulated ahead (ADR 0398), told in
`tools/film_water/waters.py`, on an NVIDIA GPU that nothing else is using:

```sh
python tools/film_water/paths.py LOG after,fore SHOT...                                        # her own path, from a studio's log
uv run --python 3.12 --with warp-lang --with numpy tools/film_water/flip.py NAME OUT [CELL]     # simulate: 1 to 10 minutes
uv run --python 3.12 --with numpy --with scipy --with fast-simplification tools/film_water/pack.py NAME OUT
```

Pack again when a shot's eye or its `fov` moves, for drops too fine for that lens are packed as fewer, larger ones (ADR
0550); simulate again when its walls, people or hull do. A larger CELL
gives a rough one in seconds. A sea seen from far wants its foam torn finer than its cells: `frays`
(ADR 0407). One water serves several shots by `then` (they go on with it) and `also` (they see it
from its start); `streams` has it go by, `warms` runs it before its first frame, `calms` brings it
level with the game's sea at the box's edge (ADR 0420). In the reel a torrent's `clouds`, 0 to 1, is the
air and silt in it, so a floor is not seen through a flood; `mist` is the share left of its finest spray
(a far splash is steam at 1, water at 0.5) and `stirs` the slope of the ripples where it lies calm (0.25 in
a hall still filling). White that reads as cotton far off is its froth and clots, not its mist: finer
`froths_wide`, no `clots`, more `sprays` (ADR 0505). `spits` keeps a burst's first jets drops, `laced` gives all
of a flood foam from a second on (ADR 0512). `parts` in the reel, 0 to 1, has that foam gather and part, and a water
whose extras are `waded` breaks white on them (ADR 0525). A sea seen from far has `froths_least`, metres, for how small
its thrown lumps may be (ADR 0523); a lump is drawn up to 2.7 times its size, so near a lens `froths_wide` 0.034 is
popcorn and 0.02 spray. A `wells`' burst is a smooth dome unless `ragged` (its share that holds still between
its jets, how close those are, what they throw aside), and `sheds` can wait for its `since`. What a hull throws up as it slams down is `slams` (near
which heights, from which of her speeds, how many `times` hers it is thrown), and `airs` has what flies over a height be drops
and no skin, or a splash is driftwood; low bursts want it from the water's own face up, or a grey cone stands in each. Her path is told in the shot's own seconds: for a water that begins before its
shot, film the shot with that much more before it, `after` and all, and record that. Keep the lens low over a simulated
sea, and 30 m or more off a large one, whose foam is speckled nearer: from above its foam is
crumpled paper; and indoors at the water's own height, so that the room is seen against the wave. A game that is filming takes a packed water up as soon as
it is written: do not pack while it does.

## Its people, things and sound

- Figures: `tools/figures/film.py` (clothes, `film_hair.py`, `film_faces.py`, `film_moves.py` for what
  loops, `film_acts.py` for what is done once) run in Blender on a figure's file, then `python
  tools/export_assets.py` (ADR 0400, 0431), then `python tools/figures/film_teeth.py TEETH.png TONGUE.png`,
  MakeHuman's own two pictures, for the dark of their mouths.
  An `aim` is told in the room's axes: a collarbone gives 42 degrees on its chest at the most, whatever it is told.
- Whoever's hair is grown again has the ways of the face laid again after it (`film_faces.move_faces`), or their brows
  stay behind their brow. A lead's own face is `film_faces.SCULPTS`, of MakeHuman's modelling targets, worn by
  `sculpted`: the seven bases are strangers' faces, and no mix of `features` makes a leading man of one.
- The folds of their clothes are one picture, draped by `tools/figures/film_folds.py`, a piece at a time
  (two minutes each, its docstring says how; ADR 0473); collars, shirt fronts, ties and waistcoats are laid on each man by `film_wear.py`
  (`starched`, `armpits`), which leave alone what they have done: to lay it otherwise, begin from the `.blend` before.
- Props, its iceberg and her torn ends: `blender -b --factory-startup -P tools/models/film.py`, then
  `python tools/export_assets.py film`. The iceberg's shape is `film_berg.py`'s `HORNS` and `SEED`;
  its broken ice is a picture, `tools/break_ice.py` (90 s; given a path, it draws the ice lit there
  too; ADR 0407).
- The band's fiddles are built by `film_fiddle.py` on the lines in `fiddle.py`, and `tools/varnish_violin.py` paints
  their picture by the same (18 s; ADR 0479).
- What shines in a shot is laid with `glare` (`glare.rs`), never a bright drop: that has an edge.
- A track a shot and the music's four acts are laid to the reel (ADR 0370): `docs/tools/sound.md`.
  A shot made longer, or something in it moved, needs its track and its act made again. A new shot needs its track in
  `make_film_sound.py` (`TRACKS`, `LOUD`) and two entries in `assets/audio/soundkit.json`: without them it is silent.

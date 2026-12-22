# Sound sources

Every file under `assets/audio/` but those of `tools/make_sounds.py` and `voice/` (last rows) is the Unity port's (`hanscanonico/sinking_ship_unity`,
`Assets/Audio`), copied byte for byte on 2026-12-05 without its `.meta` files; the Unity repo
had copied them as they were from the Godot game (`hanscanonico/sinking_ship`, `assets/audio`)
on 2026-11-29. Both repos' registers were read for this file: the Unity repo's
`Assets/Art/SOURCES.md` (section *Sounds*) and the Godot repo's `assets/LICENSES.md` (section
*Audio*); they agree file for file.

**Every sound but the last two rows' is CC0 1.0** (public-domain dedication), or the project's own
work dedicated CC0: redistribution in this MIT repo is allowed and no attribution is required. It is given
anyway. Nothing here was left out for its licence.

What was done to them before (in the Godot repo): one-shots were cut, faded, mixed down to mono
44.1 kHz 16-bit WAV and peak-normalised to −1 dBFS; the three beds were cut to a seamless loop
(the last 3 s crossfaded into the first), levelled to −20 dB RMS and encoded as Ogg Vorbis; the
two tunes are their authors' files unmodified. Freesound serves originals only to signed-in
users, so its sounds were taken from each page's high-quality Ogg preview — the same recording
under the same licence, which each page states as "Creative Commons 0". Nothing was changed
here: `shoal_audio` decodes them at load and resamples to the device's rate.

`soundkit.json` is this repo's: the Unity game's `Assets/Audio/SoundKit.asset` (the list of
sound names) merged with the levels, distances, pitches and file lists of its
`Assets/Game/SoundBank.cs`, `MusicPlayer.cs`, `UiSounds.cs` and `MatchAudio.cs`.

| Files | Source (author, title, page; original file names) | Licence |
| --- | --- | --- |
| `steps/wood_0`–`4.wav` (footstep_wood_000–004), `brawl/impact_0`–`4.wav` (impactPunch_heavy_000–004), `brawl/vault_0`–`2.wav` (impactMetal_light_000–002), `brawl/land_wood_0`–`2.wav` (impactWood_heavy_000–002), `brawl/land_metal_0`–`2.wav` (impactPlate_heavy_000–002), `ship/bell.wav` (impactBell_heavy_000) | Kenney, [Impact Sounds](https://kenney.nl/assets/impact-sounds) 1.0 | CC0 1.0 (the pack's `License.txt`) |
| `brawl/fall_0`–`2.wav` (cloth1–3), `ship/creak_0`–`2.wav` (creak1–3) | Kenney, [RPG Audio](https://kenney.nl/assets/rpg-audio) | CC0 1.0 (the pack's `License.txt`) |
| `ui/select.wav` (rollover2), `ui/click.wav` (click1) | Kenney, [UI Audio](https://kenney.nl/assets/ui-audio) | CC0 1.0 (the pack's `License.txt`) |
| `steps/metal_0`–`4.wav` (metal_steps_01–05) | thimras, [Metal footsteps on concrete](https://opengameart.org/content/metal-footsteps-on-concrete) | CC0 1.0 |
| `brawl/whoosh_0`–`3.wav` (swish-3, 7, 8, 9) | artisticdude, [Swishes Sound Pack](https://opengameart.org/content/swishes-sound-pack) | CC0 1.0 |
| `brawl/splash_2.wav` (splash_01), `brawl/land_wet_0`–`1.wav` (splash_02, 03) | rubberduck, [40 CC0 water / splash / slime SFX](https://opengameart.org/content/40-cc0-water-splash-slime-sfx) | CC0 1.0 |
| `brawl/splash_0.wav` (cannon_miss) | thimras, [Ocean splash](https://opengameart.org/content/ocean-splash) | CC0 1.0 |
| `brawl/splash_1.wav` (0–2.6 s) | Fission9, [Rock Splash](https://freesound.org/people/Fission9/sounds/583348/) | CC0 1.0 |
| `steps/wet_0`–`3.wav` (four steps from 1.6–5.4 s) | conleec, [FOLEY_Footsteps_Wet_Gravel_001](https://freesound.org/people/conleec/sounds/149245/) | CC0 1.0 |
| `brawl/grunt_0`–`3.wav` (four grunts from 0.5–11.9 s) | ale-batec, [Male Fight Grunts](https://freesound.org/people/ale-batec/sounds/511023/) | CC0 1.0 |
| `ship/creak_3`–`5.wav` (125.5 s, 116.5 s, 41 s), `ship/collapse_0.wav` (72.5 s) | Walter_Odington, [ship_creak](https://freesound.org/people/Walter_Odington/sounds/31574/) | CC0 1.0 |
| `ship/groan_0.wav` | hinchinbrook, [Metallic Groan](https://freesound.org/people/hinchinbrook/sounds/496836/) | CC0 1.0 |
| `ship/groan_1.wav` | NachtmahrTV, [Bending Metal](https://freesound.org/people/NachtmahrTV/sounds/556714/) | CC0 1.0 |
| `ship/groan_2.wav` | kyles, [metal crank groan](https://freesound.org/people/kyles/sounds/453333/) | CC0 1.0 |
| `ship/flood_0`–`1.wav` (0 s and 12 s, 4.5 s each) | KevinT1001, [Water_Flood_enhanced](https://freesound.org/people/KevinT1001/sounds/379906/) | CC0 1.0 |
| `ship/horn.wav` (10.8–16.2 s) | monotraum, [ship horn](https://freesound.org/people/monotraum/sounds/208714/) | CC0 1.0 |
| `beds/sea.ogg` (20–63 s) | Ali_6868, [Waves Crashing Against Wall/Break Water 2](https://freesound.org/people/Ali_6868/sounds/384360/) | CC0 1.0 |
| `beds/wind.ogg` (0–41 s) | dhallcomposer, [Looping Gentle Wind Ambience on an Open Desert Plain](https://freesound.org/people/dhallcomposer/sounds/697217/) | CC0 1.0 |
| `beds/rush.ogg` (60–103 s) | AugustSandberg, [Sailboat Sailing Interior 2](https://freesound.org/people/AugustSandberg/sounds/252670/) | CC0 1.0 |
| `music/sailors_chant.ogg` (oga_jam_menu_music_loopable.ogg) — the menu | thimras, [A sailor's chant](https://opengameart.org/content/a-sailors-chant) | CC0 1.0 |
| `music/iridescent_deep.ogg` (Iridescent Deep - Loop.ogg) — the match | Tsorthan Grove, [Iridescent Deep](https://opengameart.org/content/iridescent-deep) | CC0 1.0 |
| `bonus/hum.wav`, `bonus/double_life.wav`, `bonus/seek.wav` | The Godot game's own, synthesised by its `tools/bonus_sounds.py` (2026-10-25, 2026-11-08) | CC0 1.0 (the project's own, dedicated) |
| `ship/engine.wav`, `ship/pour_loop.wav`, `ship/glass_0`–`2.wav`, `ship/power_down.wav`, `ship/power_up.wav`, `ship/furnace.wav`, `ship/quench.wav`, `ship/steam.wav`, `ship/strain_0`–`2.wav`, `ship/seams.wav`, `ship/burst_0`–`1.wav`, `brawl/thump.wav`, `body/*.wav`, `music/dread.wav`, `music/pulse.wav`, `music/drive.wav` | This repo's own, made by `tools/make_sounds.py` (2026-12-17, ADR 0178, 0180, 0182, 0311, 0322): synthesised, but for `pour_loop`, laid from grains of `ship/flood_0`–`1.wav` above | the repo's (MIT) |
| `voice/iceberg.wav` | Made for this repo on 2026-12-22 (ADR 0344): the words "Iceberg!! Right ahead!!" said by [Chatterbox](https://huggingface.co/ResembleAI/chatterbox) (Resemble AI, MIT) in its built-in voice (seed 104, exaggeration 1.3, CFG 0.3, temperature 0.9), then lowered by a tenth, driven and given a faint echo with numpy. It carries the model's inaudible Perth watermark, which marks speech as generated | the repo's (MIT) |

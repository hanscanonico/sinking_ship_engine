//! Script commands (`;` or a line apart, `#` comments), on the match's clock, else the wall's:
//!
//! | command | does |
//! |---|---|
//! | `wait S` | the commands after it run S seconds of match later |
//! | `at S` | the commands after it run at S seconds of match |
//! | `move X Y` | the stick, screen-wise: x right, y down (`move 0 -1` walks ahead) |
//! | `stop` | the stick let go |
//! | `look YAW [PITCH]` | the look, degrees, from the way the seat faced as the match began |
//! | `turn DEG` | the look turned so many degrees (right positive) |
//! | `spin DEG_PER_S` | the look kept turning (0 stops it) |
//! | `pitch DEG` | the look's tilt above the horizon |
//! | `hold NAME…` / `release NAME…` | buttons held: shove, brace, jump, grab |
//! | `tap NAME [S]` | a button held so long (a tenth of a second unless said) |
//! | `shot PATH` | the frame saved as a picture |
//! | `log` / `every S` | the state written to the log now / every S seconds (0 stops) |
//! | `free` / `follow` | the eye flies free / goes back behind the seat's eyes |
//! | `next` / `previous` | once out, the eyes of the next / previous dry seat (Q / E) |
//! | `key NAME` | a key tapped for a frame (`enter`, `escape`, `space`, `tab`, `up`, `a`, `f1`…) |
//! | `type WORDS` | WORDS typed in one frame, as a text field hears them (a bug report's, F8) |
//! | `hold_key NAME` / `release_key NAME` | a key held down / let go; from the first held, the keys drive the seat through the player's bindings (and `move`, `hold` no longer do) |
//! | `pad NAME` / `hold_pad NAME` / `release_pad NAME` | a pad's button tapped for a frame / held / let go: a, b, x, y, lb, rb, lt, rt, back, start, l3, r3, up, down, left, right; as `hold_key`, the last two leave the seat to the keys and the pad |
//! | `unplug` | the pad in hand pulled out: the match pauses and says so (ADR 0212) |
//! | `stick left\|right X Y` | a pad's stick held there, x right, y down (`stick left 0 0` lets go) |
//! | `click X Y` / `point X Y` | the pointer put at X, Y (fractions of the window) and clicked / not |
//! | `press WORDS` | the button, tab or key the UI last drew WORDS on clicked (any case; a button's whole words first, then any holding them); logged when none is. A plate or the results hear no press for 0.7 s of wall as they come up (`PRESS_GUARD`): at `--speed N`, wait 0.7 × N s of match first |
//! | `labels` | every word on screen logged, with where it would be pressed |
//! | `outside` | the free eye off her quarter, all of her in view (as `--outside`) |
//! | `camera X Y Z TX TY TZ` | the free eye at X Y Z looking at TX TY TZ, metres from where she floats now (her heading and heel not followed) |
//! | `near SEAT [M]` | the free eye M metres (2 unless said) before a seat's chest, looking at it |
//! | `face [SEAT]` | the local seat's look turned to a seat, or the way most others near stand |
//! | `until WORDS [S]` | the script held until WORDS are on screen (at most S seconds, 600 if not given); what follows is put back by as long as they came late |
//! | `fight` / `fight off` | the nearest dry seat on the same piece of her chased, faced and shoved when near |
//! | `monkey [SEED]` / `monkey off` | random presses of what the UI shows (never Quit, nor the window's mode) and random keys, every 0.3 to 1 s, from a seed: the screens' flow shaken for crashes and dead ends |
//! | `chaos [SEED]` / `chaos off` | random hands: the stick, the look and the buttons changed every half second to two, from a seed |
//! | `put SEAT X Y Z` | a seat dropped at X Y Z of her data (y over the main deck), before she breaks; the match goes unrecorded |
//! | `give KIND [N] [SEAT]` | N bonuses of a kind (its title, `finder`, `heavy_hands`…, or its number) put in a seat's hands, the local seat's unless said; the replay does not hold them |
//! | `online quick\|create\|join CODE` | straight onto the server (`--server`, else the release's): a quick game, a room made, or a room joined, under `--name` or the name kept; `--autopilot` plays the seat |
//! | `quit` | the game ends |
//! | `rec [NAME]` / `rec off` | with `--record DIR`, each frame saved into DIR (DIR/NAME) from now / no longer |
//! | `glide S X Y Z TX TY TZ` | the free eye eased over S seconds to X Y Z, looking at TX TY TZ (as `camera` places them) |
//! | `track SEAT [BACK] [UP]` / `track off` | the free eye kept behind and above a seat (4, 2 m); a BACK below 0 is before it, looking back at it |
//! | `pace X` | the match at X times the pace it was started at |
//! | `hud off` / `hud on` | the HUD, the feed and the menus not drawn / drawn again (while off, a replay hears no Space nor Esc: `key space` first) |
//! | `fov DEG` | the eye's field of view, top to bottom |
//! | `view NAME` | a buffer the frame is drawn from shown in its place (`depth`, `normals`, `grid`…; `off` the frame), as F3 cycles them (ADR 0136) |
//!
//! A key, a click and a shot each end their frame's commands: the rest run on the next.

mod device;
mod hands;
mod labels;
mod places;
mod run;
mod script;
#[cfg(test)]
mod tests;
mod told;

pub use places::Place;
pub use run::{Asked, FrameNote, Playtest};

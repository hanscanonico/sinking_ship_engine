//! Last One Dry: the game, drawn by Shoal. The flags are `args.rs`'s (`--help`); `PROFILE=1`
//! logs the frame's parts once a second. A build without `dev` (the one shipped, ADR 0058) has
//! no console, no playtests, no shots and no sun keys.

#![cfg_attr(not(feature = "dev"), windows_subsystem = "windows")]

mod afloat;
mod applied;
mod args;
mod arms;
mod audio;
mod bindings;
mod body;
mod crash;
mod daylight;
mod deck_lamps;
mod dry;
mod far;
mod figure_shading;
mod fitted;
mod flow;
mod hud;
mod kit;
mod lamps;
mod lit_panes;
#[cfg(test)]
mod lod_counts;
mod logs;
mod match_loop;
mod menu_view;
mod menus;
mod night;
mod overlay;
mod paints;
mod people;
#[cfg(feature = "dev")]
mod playtest;
mod prop_models;
mod railings;
mod results;
mod sinking;
mod spray;
mod straps;
mod swinging;
mod ui_look;
mod veil;
mod view;

use bindings::{KeyBindings, KeyInput};
use glam::{Mat4, Vec3};
use match_loop::{MatchLoop, Shown, Ticking};
use shoal_app::{AppConfig, Ctx, Game, Input, KeyCode};
use shoal_jobs::{JobPool, Priority, Task};
use shoal_render::{Camera, DrawItem, Lighting, OceanSettings, Renderer};
use sim::match_config::MatchConfig;
use sim::ship_layout::ShipLayout;
use std::sync::Arc;

/// When the process started (`main`'s first line): the cold load is timed from it.
static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// The eye fill's light's id: apart from her lamps' (`2 * lamp`), her deck lamps' (from
/// `1 << 36`) and a pocket's (`1 << 42`).
const EYE_FILL_LIGHT_ID: u64 = 1 << 44;

/// `assets/<rel>`: beside a shipped game's executable, else this checkout's (`shoal_paths`).
pub fn asset_path(rel: &str) -> std::path::PathBuf {
    shoal_paths::find(
        std::path::Path::new("assets").join(rel),
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets")
            .join(rel),
    )
}

/// A ship's drawing as `Play::dress` builds it, put aside while another is dressed (the
/// menu's ships picked back and forth): her name, and what `Play` holds of her.
#[derive(Default)]
struct Dressing {
    ship: String,
    body: Vec<DrawItem>,
    fittings: Option<far::FarFittings>,
    railings: Option<railings::Railings>,
    swinging: Option<swinging::Swinging>,
    lamps: Option<lamps::Lamps>,
    daylight: Option<daylight::Daylight>,
    lit_panes: Option<lit_panes::LitPanesView>,
    deck_lamps: Option<deck_lamps::DeckLamps>,
    glow_line: Option<night::GlowLine>,
    paints: Option<Vec<shoal_render::MaterialHandle>>,
    ports_lit: f32,
    lit_with_her_ports: Vec<(shoal_render::MaterialHandle, Vec3)>,
    ship_added: Option<shoal_render::Added>,
    dry: dry::DryHull,
    afloat: afloat::HullPlan,
}

impl Dressing {
    /// What she holds on the GPU given back.
    fn free(self, r: &mut Renderer) {
        if let Some(added) = &self.ship_added {
            r.free_added(added);
        }
        if let Some(railings) = self.railings {
            railings.free(r);
        }
    }
}

struct Play {
    config: Arc<MatchConfig>,
    pool: Arc<JobPool>,
    camera: Camera,
    light: Lighting,
    body: Vec<DrawItem>,
    /// Last frame's items, cleared: kept for their memory, so a frame's list of some 40,000
    /// items is not allocated afresh (ADR 0040).
    drawn: Vec<DrawItem>,
    /// Her fittings from the model kit, each in her own space at its place.
    /// Her fittings, what stands in her rooms left undrawn far from the eye.
    fittings: Option<far::FarFittings>,
    /// Her railings, as the match has broken them and her sinking failed them.
    railings: Option<railings::Railings>,
    /// Her fittings that swing on hinges as she moves: her doors' leaves.
    swinging: Option<swinging::Swinging>,
    figures: Option<view::Figures>,
    lamps: Option<lamps::Lamps>,
    daylight: Option<daylight::Daylight>,
    /// Her panes glowing as her rooms behind them are lit, and the lights on her open decks.
    lit_panes: Option<lit_panes::LitPanesView>,
    deck_lamps: Option<deck_lamps::DeckLamps>,
    /// Her glow's line at night (ADR 0042), in her ship space.
    glow_line: Option<night::GlowLine>,
    /// Whether her lit panes, her deck lights and the night's glow and exposure are shown: every
    /// frame of the window; a shot's only with `--time` argued, so the looks' others stand.
    lit_shown: bool,
    /// The share of their light her mains give this frame (`drawing::dusk::mains`).
    mains: f32,
    /// The time of day argued (`--time=`), over the settings'.
    time_argued: Option<drawing::dusk::TimeOfDay>,
    overlay: Option<overlay::Overlay>,
    /// The match heard: its cues, the sea, the wind, its tune (window thread's half).
    audio: Option<audio::MatchAudio>,
    people: Option<people::People>,
    making: Option<Task<MatchLoop>>,
    /// Where the match being made is recorded to, handed to it once made.
    recording: Option<Box<match_loop::Recording>>,
    /// The match on its own thread (ADR 0007), once made.
    ticking: Option<Ticking>,
    /// What this frame draws of it.
    game: Option<Shown>,
    /// The tick her lamps were last lit for.
    lit: i32,
    /// How long each of the match's ticks took to step, in milliseconds.
    steps: Arc<std::sync::Mutex<Vec<f32>>>,
    /// Flying a free camera rather than looking from the seat's eyes.
    free: bool,
    /// Where last frame was seen from: whether a match was shown, and whose eyes (none flying
    /// free). A change is a cut, which starts the renderer's history afresh (ADR 0037).
    seen_from: Option<(bool, Option<usize>)>,
    alpha: f64,
    /// The sun's height this frame, degrees.
    sun: f32,
    /// The sun of the settings' time of day (or `--sun`), nudged with `[` and `]`.
    sky: applied::Sun,
    hud_timer: f64,
    frames: u32,
    /// The game's flow: menu, match, pause, results (`flow.rs`).
    flow: Option<flow::Flow>,
    /// Frames shown in the last second.
    fps: f32,
    /// Straight into a match of the config given, past the menu (`--play`).
    play_now: bool,
    /// Straight into a replay, past the menu: the file's bytes (`--replay FILE`).
    replay_file: Option<Vec<u8>>,
    /// The replay stepped at once to this tick, in this seat's eyes (`--at MM:SS[.s]`,
    /// `--seat N`), and whether it stands still there (paused where `--at` is given).
    replay_at: Option<(i32, i32, bool)>,
    /// A run timed or grabbed (`--frames`, `--grab`): kept in a window, its frames neither
    /// waiting on the screen nor capped, whatever the settings say.
    scripted: bool,
    /// Her sinking drawn: her pieces, wrecks, debris, rents, fires, iceberg, spray.
    sinking: Option<sinking::SinkingView>,
    /// The spray's pictures, and its cards each frame.
    spray: Option<spray::Spray>,
    /// The ship and seats her drawing was made for.
    dressed: Option<(String, i32)>,
    /// Her paints' textures on the GPU (`paints::upload`), uploaded once.
    uploaded: Option<paints::Uploaded>,
    /// Her paints' materials, the ship dressed's own: her livery over them
    /// (`paints::ship_materials`, ADR 0038), freed with her.
    paints: Option<Vec<shoal_render::MaterialHandle>>,
    /// How much a lit room's light shows through her shell's ports as last written
    /// (`paints::ports_lit`); below zero before any.
    ports_lit: f32,
    /// Her houses' panes, blinds and deck lamps' materials, with their glow lit
    /// (`KitGpu::lit_with_her_ports`, ADR 0043): written as her ports are.
    lit_with_her_ports: Vec<(shoal_render::MaterialHandle, Vec3)>,
    /// What the GPU was given for the ship dressed (her body and fittings), freed with her.
    ship_added: Option<shoal_render::Added>,
    /// The ship dressed before her, put aside on the GPU while the menu shows another: picked
    /// back, she is a swap rather than a build. Freed once a match is made.
    spare: Option<Dressing>,
    /// Her hull as the boxes the sea is held off in.
    dry: dry::DryHull,
    /// The faint light the eye lends a room whose lamps have failed.
    eye_fill: drawing::eye_fill::EyeFill,
    /// Her hull's plan at the waterline, as the sea meets it (ADR 0048).
    afloat: afloat::HullPlan,
    /// Frames shown since the start.
    shown: u64,
    /// The frame the first match was made on, for the frame times at exit (0: none yet).
    made_on: Arc<std::sync::atomic::AtomicU64>,
    /// Save the frame of this number to this file (`--grab N path`).
    grab: Option<(u64, String)>,
    /// The match played by a script or a bot in the seat (`--drive`, `--autopilot`).
    #[cfg(feature = "dev")]
    playtest: Option<playtest::Playtest>,
    /// The pointer was last asked to be taken: lost without being asked, the window lost it.
    grab_asked: bool,
    /// Times the sim's own pace the match is stepped at (`--speed`).
    speed: f64,
    /// Where the settings and the key bindings are kept: the player's own folder, but
    /// `--settings DIR`, and a playtest's own (`playtest-out/settings`) so a script never
    /// changes the player's.
    settings_folder: std::path::PathBuf,
}

impl Play {
    /// Her body's matrix this frame: as her pose lies between ticks, or her waterline on the
    /// sea's face before her match is made.
    fn ship_matrix(&self) -> Mat4 {
        match &self.game {
            Some(game) => {
                let (at, turn) = view::place(&game.then, &game.now, 0, self.alpha);
                view::matrix(at, turn)
            }
            None => Mat4::from_translation(Vec3::new(0.0, -waterline(&self.config.ship), 0.0)),
        }
    }

    /// The settings' look (the mouse's turn, invert-Y).
    fn look(&self) -> applied::Look {
        self.flow
            .as_ref()
            .map_or_else(applied::Look::default, |f| applied::Look::of(f.settings()))
    }

    /// The local seat's wish from the keys as bound and the mouse (LocalInputSource): read
    /// every frame, taken by the seat's source at the next tick.
    fn wish(&mut self, input: &Input) {
        let look = self.look();
        let Some(game) = &self.game else { return };
        let mut wish = game.wish();
        if input.grabbed && !self.free {
            (wish.yaw, wish.pitch) = look.turned(wish.yaw, wish.pitch, input.mouse_delta);
        }
        let games = KeyBindings::new();
        let keys = self.flow.as_ref().map_or(&games, |f| f.bindings());
        let asked = if self.free {
            bindings::Asked::default()
        } else {
            keys.wish(&|k| match k {
                KeyInput::Key(code) => input.key(code),
                KeyInput::Mouse(button) => input.grabbed && input.mouse(button),
            })
        };
        wish.stick = sim::Vec2::new(asked.stick.0, asked.stick.1);
        wish.buttons = asked.buttons;
    }

    fn fly(&mut self, input: &Input, dt: f64) {
        if input.grabbed {
            (self.camera.yaw, self.camera.pitch) =
                self.look()
                    .flown(self.camera.yaw, self.camera.pitch, input.mouse_delta);
        }
        let speed = if input.key(KeyCode::ShiftLeft) {
            40.0
        } else {
            8.0
        } * dt as f32;
        let f = self.camera.forward();
        let right = f.cross(Vec3::Y).normalize();
        let mut mv = Vec3::ZERO;
        for (key, way) in [
            (KeyCode::KeyW, f),
            (KeyCode::KeyS, -f),
            (KeyCode::KeyD, right),
            (KeyCode::KeyA, -right),
            (KeyCode::KeyE, Vec3::Y),
            (KeyCode::KeyQ, -Vec3::Y),
        ] {
            if input.key(key) {
                mv += way;
            }
        }
        self.camera.position += mv * speed;
    }

    /// The seat whose eyes the view is in this frame: the local seat's while it is dry, then
    /// the one the match's `SpectateOrder` picked; none while the eye flies free.
    fn eyes(&self) -> Option<usize> {
        let game = self.game.as_ref()?;
        let seat = usize::try_from(game.now.eyes).ok()?;
        (!self.free && seat < game.now.seats.len()).then_some(seat)
    }

    /// Whether Tab may free the eye (or bring it back) this frame (`view::may_fly_free`).
    fn may_fly_free(&self) -> bool {
        let Some(game) = &self.game else { return true };
        let local = usize::try_from(game.local_seat)
            .ok()
            .and_then(|seat| game.now.seats.get(seat))
            .map(|me| me.body);
        view::may_fly_free(self.free, local)
    }

    /// The eye, behind the eyes of the seat looked through unless it flies free: the local
    /// seat's look as the mouse has it, another seat's the way it faces.
    fn follow(&mut self) {
        let Some(seat) = self.eyes() else { return };
        let Some(game) = &self.game else { return };
        let (yaw, pitch) = if seat as i32 == game.local_seat {
            let wish = *game.wish();
            (wish.yaw, wish.pitch)
        } else {
            let (from, to) = (game.then.seats[seat].facing, game.now.seats[seat].facing);
            let turn = (to - from + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
                - std::f64::consts::PI;
            (from + turn * self.alpha, -0.1)
        };
        self.camera = view::eye(&game.then, &game.now, seat, yaw, pitch, self.alpha);
    }

    /// Once the local seat is out (or for a watcher): Q / E step through the dry seats' eyes,
    /// C lets the eye fly free or brings it back (MatchView's spectating keys).
    fn spectate(&mut self, input: &Input) {
        let Some(game) = &self.game else { return };
        let me = usize::try_from(game.local_seat)
            .ok()
            .and_then(|seat| game.now.seats.get(seat));
        if me.is_some_and(|me| me.body != sim::player_state::PlayerBody::Out) {
            return;
        }
        let games = KeyBindings::new();
        let keys = self.flow.as_ref().map_or(&games, |f| f.bindings());
        let pressed = |action: &str| {
            keys.keys_of(action).into_iter().any(|k| match k {
                KeyInput::Key(code) => input.pressed(code),
                KeyInput::Mouse(_) => false,
            })
        };
        let step = i32::from(pressed("spectate_next")) - i32::from(pressed("spectate_previous"));
        let free = pressed("spectate_free");
        if step != 0 {
            game.wish().cycle += step;
            self.free = false;
        }
        if free {
            self.free = !self.free;
        }
    }

    /// What is drawn this frame, from the camera as it stands; her fittings placed on `pool`'s
    /// threads (the renderer's, idle while the frame is made: ADR 0044).
    fn scene(&mut self, pool: Option<&JobPool>) -> Vec<DrawItem> {
        let ship = self.ship_matrix();
        let whole = !self.sinking.as_ref().is_some_and(|s| s.draws_body());
        let mut items = std::mem::take(&mut self.drawn);
        items.clear();
        if whole {
            items.extend(self.body.iter().map(|item| DrawItem {
                transform: ship,
                wet: sinking::water::sea_wet(item.layers),
                ..*item
            }));
        }
        if let Some(fittings) = &mut self.fittings {
            match (&self.sinking, &self.game) {
                (Some(view), Some(game)) => {
                    let alpha = self.alpha;
                    let piece = |x| view.matrix_along(&game.then, &game.now, alpha, x);
                    fittings.drawn(ship, piece, self.camera.position, &mut items, pool);
                }
                _ => fittings.drawn(ship, |_| ship, self.camera.position, &mut items, pool),
            }
        }
        if let Some(railings) = &self.railings {
            match (&self.sinking, &self.game) {
                (Some(view), Some(game)) => {
                    let alpha = self.alpha;
                    railings.drawn(
                        |x| view.matrix_along(&game.then, &game.now, alpha, x),
                        &mut items,
                    );
                }
                _ => railings.drawn(|_| ship, &mut items),
            }
        }
        if self.lit_shown {
            self.lit_and_lamps(ship, &mut items);
        }
        self.swing(ship, &mut items);
        if let (Some(game), Some(figures)) = (&self.game, &self.figures) {
            let hidden = self.eyes();
            if self.people.is_none() {
                items.extend(figures.items(&game.then, &game.now, self.alpha, hidden));
            }
        }
        items
    }

    /// Her lit panes and her deck lights drawn, each on the piece of her it stands on; under
    /// her pose, or before a match her resting on her waterline.
    fn lit_and_lamps(&self, ship: Mat4, items: &mut Vec<DrawItem>) {
        let alpha = self.alpha;
        let piece = |x: f32| match (&self.sinking, &self.game) {
            (Some(view), Some(game)) => view.matrix_along(&game.then, &game.now, alpha, x),
            _ => ship,
        };
        if let Some(lamps) = &self.deck_lamps {
            lamps.drawn(piece, self.mains, items);
        }
        if let Some(panes) = &self.lit_panes {
            match &self.game {
                Some(game) => panes.drawn(&game.now.pose, piece, items),
                None => panes.drawn(&resting(&self.config.ship), piece, items),
            }
        }
    }

    /// Her fittings that swing on hinges, swung on to the time drawn and drawn, each on the
    /// piece of her it stands on.
    fn swing(&mut self, ship: Mat4, items: &mut Vec<DrawItem>) {
        let Some(swinging) = &mut self.swinging else {
            return;
        };
        let eye = self.camera.position;
        let lamps = &self.lamps;
        let glow = |lamp: usize| lamps.as_ref().map_or(0, |lamps| lamps.glow(lamp));
        match (&self.sinking, &self.game) {
            (Some(view), Some(game)) => {
                let (then, now) = (&game.then, &game.now);
                let count = view.piece_count();
                let at_tick: Vec<Mat4> = (0..count as i32)
                    .map(|piece| sinking::scene::piece_matrix(now, now, piece, 1.0))
                    .collect();
                let seconds = |tick: f64| tick * sim::ticks::Ticks::SECONDS_PER_TICK;
                swinging.tick(now.tick, seconds(now.tick as f64), &at_tick);
                let pieces: Vec<Mat4> = (0..count as i32)
                    .map(|piece| sinking::scene::piece_matrix(then, now, piece, self.alpha))
                    .collect();
                let tick = then.tick as f64 + self.alpha * (now.tick - then.tick) as f64;
                swinging.drawn(
                    &swinging::Her {
                        seconds: Some(seconds(tick)),
                        ship,
                        pieces: &pieces,
                        piece_of: &|x| view.piece_along(now, x).max(0) as usize,
                        eye,
                        glow: &glow,
                    },
                    items,
                );
            }
            _ => swinging.drawn(
                &swinging::Her {
                    seconds: None,
                    ship,
                    pieces: &[ship],
                    piece_of: &|_| 0,
                    eye,
                    glow: &glow,
                },
                items,
            ),
        }
    }

    /// Her lamps as lights this frame, from where the camera now is.
    fn lights(&mut self) -> Vec<shoal_render::LocalLight> {
        let ship = self.ship_matrix();
        let alpha = self.alpha;
        // Each light on the piece of her it hangs in, once she parts.
        let piece = |x: f32| match (&self.sinking, &self.game) {
            (Some(view), Some(game)) => view.matrix_along(&game.then, &game.now, alpha, x),
            _ => ship,
        };
        // A hanging lamp's light where it swings.
        let swinging = &self.swinging;
        let hung = |lamp: usize| swinging.as_ref().and_then(|s| s.lamp(lamp));
        let mut lights = match &mut self.lamps {
            Some(lamps) => lamps.lights(ship, piece, &self.camera, hung),
            None => Vec::new(),
        };
        if let (Some(deck), true) = (&self.deck_lamps, self.lit_shown) {
            lights.extend(deck.lights(piece, &self.camera, self.mains));
        }
        lights
    }

    /// The faint light the eye lends a room whose lamps have failed (`drawing::eye_fill`, the
    /// Godot game's EyeFill), stepped `seconds` toward what the power of the eye's cell asks: a
    /// point at the eye lighting her inside, no shadow; none with no match shown or while out.
    /// Without it a room under her waterline goes black once her generator drowns.
    fn eye_fill(&mut self, seconds: f32) -> Option<shoal_render::LocalLight> {
        use sim::sinking::ship_power::Power;
        let Some(game) = &self.game else {
            self.eye_fill = drawing::eye_fill::EyeFill::default();
            return None;
        };
        let ship = self.ship_matrix();
        let eye = self.camera.position;
        let along = ship.inverse().transform_point3(eye).x;
        let piece = match &self.sinking {
            Some(view) => view.matrix_along(&game.then, &game.now, self.alpha, along),
            None => ship,
        };
        let local = piece.inverse().transform_point3(eye);
        let at = sim::Vec3::new(local.x as f64, local.y as f64, local.z as f64);
        let pose = &game.now.pose;
        let lit = Power::from_i32(pose.lit_at(at)).unwrap_or(Power::Main);
        let under = pose.water_height(at) > at.y;
        self.eye_fill.show(lit, seconds, under);
        self.eye_fill.on().then(|| shoal_render::LocalLight {
            id: EYE_FILL_LIGHT_ID,
            kind: shoal_render::LightKind::Point,
            position: eye,
            direction: Vec3::NEG_Y,
            color: drawing::eye_fill::COLOUR,
            intensity: shoal_render::lumens_to_candela(self.eye_fill.lumens()),
            range: drawing::eye_fill::RANGE,
            radius: 0.5,
            shadow: None,
            layers: shoal_render::LAYER_INSIDE,
        })
    }

    /// Her rooms lit through their openings this frame (ADR 0045), each on the piece of her it
    /// is in; none with no match shown.
    fn light_rooms(&self, r: &mut Renderer) {
        let (Some(daylight), Some(game)) = (&self.daylight, &self.game) else {
            daylight::none(r);
            return;
        };
        let ship = self.ship_matrix();
        let alpha = self.alpha;
        let piece = |x: f32| match &self.sinking {
            Some(view) => view.matrix_along(&game.then, &game.now, alpha, x),
            None => ship,
        };
        let (rooms, apertures) = daylight.lights(&game.now.pose, ship, piece, &self.camera);
        r.set_rooms(&rooms, &apertures);
    }

    /// Her hull's boxes the sea is held off in this frame, each on the piece of her it is in.
    fn dry_holds(&self) -> Vec<shoal_render::DryHold> {
        let ship = self.ship_matrix();
        let alpha = self.alpha;
        self.dry.holds(|x| match (&self.sinking, &self.game) {
            (Some(view), Some(game)) => view.matrix_along(&game.then, &game.now, alpha, x),
            _ => ship,
        })
    }

    /// Her hull afloat this frame (ADR 0048): where she is drawn, and, in a match, how she moves
    /// through the sea and where it has stood on her, off her track at the tick drawn. None
    /// once she has parted (her pieces move apart; the sea's foam round her is her whole hull's).
    fn hull_afloat(&self) -> Option<shoal_render::HullAfloat> {
        let ship = self.ship_matrix();
        match (&self.sinking, &self.game) {
            (Some(view), Some(game)) => {
                if !drawing::wetness::whole(&game.now.pose) {
                    return None;
                }
                let tick =
                    game.then.tick as f64 + (game.now.tick - game.then.tick) as f64 * self.alpha;
                self.afloat
                    .afloat(ship, view.track().map(|track| (track, tick)))
            }
            _ => self.afloat.afloat(ship, None),
        }
    }

    /// The people this frame, posed into the renderer's skinned items.
    fn pose_people(&mut self, r: &mut Renderer, seconds: f32) {
        let hidden = self.eyes();
        if let (Some(game), Some(people)) = (&self.game, &mut self.people) {
            people.draw_seen(
                r,
                &game.then,
                &game.now,
                self.alpha,
                hidden,
                seconds,
                Some(&self.camera),
            );
        }
    }

    /// The sun of the time of day at the tick shown (nudged so many degrees): the light, and
    /// the sun's height her panes are lit by.
    fn light_sky(&mut self, nudge: f32) {
        let (tick, end) = self
            .game
            .as_ref()
            .map_or((0, -1), |g| (g.now.tick, g.now.end_tick));
        let length = drawing::dusk::length_of(&self.config.ship);
        if nudge != 0.0 {
            self.sky.nudge_by(nudge, tick, end, length);
        }
        (self.light, self.sun) = self.sky.lighting(tick, end, length);
        self.mains = drawing::dusk::mains(self.sky.time, tick, end);
        if let Some(lamps) = &mut self.lamps {
            lamps.set_mains(self.mains);
        }
    }

    /// Her shell's ports lit as her lamps are and the day has gone: her shell's two materials
    /// written again only when it has changed by more than `paints::PORTS_SETTLED`; her houses'
    /// panes, blinds and deck lamps with them (ADR 0043).
    fn light_ports(&mut self, r: &mut Renderer) {
        let Some(paints) = &self.paints else {
            return;
        };
        self.lit_shown = true;
        if let Some(panes) = &mut self.lit_panes {
            panes.light(r, self.sun, self.mains);
        }
        let lit = paints::ports_lit(
            self.sun,
            self.game
                .as_ref()
                .map_or(&[][..], |game| &game.now.pose.lit[..]),
        ) * self.mains;
        if (lit - self.ports_lit).abs() < paints::PORTS_SETTLED {
            return;
        }
        self.ports_lit = lit;
        for paint in [drawing::ShipPaint::Hull, drawing::ShipPaint::HullBottom] {
            let material = paints[paint.index()];
            let mut desc = r.material_desc(material).clone();
            if let Some(livery) = desc.livery.as_mut() {
                livery.lit = lit;
                r.update_material(material, &desc);
            }
        }
        for &(material, glow) in &self.lit_with_her_ports {
            let mut desc = r.material_desc(material).clone();
            desc.emissive = glow * lit;
            r.update_material(material, &desc);
        }
    }

    /// Her lamps on a tick of her match.
    fn light_lamps(&mut self) {
        if let Some(game) = &self.game {
            let seconds = game.now.tick as f64 * sim::ticks::Ticks::SECONDS_PER_TICK;
            if let Some(lamps) = &mut self.lamps {
                lamps.tick(&game.now.pose, seconds);
            }
            if let Some(deck) = &mut self.deck_lamps {
                deck.tick(&game.now.pose, seconds);
            }
        }
    }

    /// The night's exposure and her glow over the sea (ADR 0042): the time of day's exposure
    /// range, and at night her glow's line lit by the share of her rooms her lamps light and
    /// her mains; none by day.
    fn light_night(&mut self, r: &mut Renderer) {
        r.exposure = applied::exposure(self.sky.time);
        if self.sky.time != drawing::dusk::TimeOfDay::Night {
            return;
        }
        let ship = self.ship_matrix();
        let alpha = self.alpha;
        let piece = |x: f32| match (&self.sinking, &self.game) {
            (Some(view), Some(game)) => view.matrix_along(&game.then, &game.now, alpha, x),
            _ => ship,
        };
        let line = self.glow_line.and_then(|line| line.placed(piece));
        let lit = paints::ports_lit(
            self.sun,
            self.game
                .as_ref()
                .map_or(&[][..], |game| &game.now.pose.lit[..]),
        ) * self.mains;
        night::glow(&mut self.light, line, lit);
    }
}

/// Her lamps, planned from her layout.
fn plan_lamps(layout: &Arc<ShipLayout>) -> lamps::Lamps {
    let t = std::time::Instant::now();
    let lamps = lamps::Lamps::new(layout);
    log::info!("{} lamps planned in {:?}", lamps.count(), t.elapsed());
    lamps
}

/// What a playtest asks of a frame: the shots to take, the input it plays with, and whether
/// it placed the eye.
#[derive(Default)]
struct Driven {
    shots: Vec<String>,
    injected: Option<Input>,
    placed: bool,
}

#[cfg(feature = "dev")]
impl Play {
    /// The playtest's part of a frame, if one drives the run.
    fn drive(&mut self, ctx: &mut Ctx, dt: f64) -> Driven {
        let Some(playtest) = &mut self.playtest else {
            return Driven::default();
        };
        let note = playtest::FrameNote {
            fps: self.fps,
            frame_ms: dt * 1e3,
            labels: self
                .overlay
                .as_ref()
                .map_or_else(Vec::new, overlay::Overlay::labels),
        };
        let asked = playtest.frame(self.game.as_ref(), dt, note);
        if let Some(free) = asked.free {
            self.free = free || self.game.is_none();
        }
        match asked.place {
            Some(playtest::Place::Outside) => {
                self.camera = Camera {
                    fov_y: self.camera.fov_y,
                    ..outside_camera(&self.config.ship)
                };
            }
            Some(playtest::Place::At(at, to)) => {
                self.camera = Camera {
                    fov_y: self.camera.fov_y,
                    ..Camera::look_at(Vec3::from(at), Vec3::from(to))
                };
            }
            None => {}
        }
        if asked.quit {
            ctx.exit();
        }
        Driven {
            shots: asked.shots,
            injected: playtest.input(ctx.input, ctx.renderer.size()),
            placed: asked.place.is_some(),
        }
    }

    /// A playtest drives the run.
    fn driven(&self) -> bool {
        self.playtest.is_some()
    }

    /// The keys drive the local seat: no playtest, or one that holds a key (then the keys
    /// drive it through the bindings, as a player's).
    fn keys_drive(&self) -> bool {
        self.playtest.as_ref().is_none_or(playtest::Playtest::keyed)
    }

    /// The local seat is a bot's (a playtest's `--autopilot`).
    fn autopilot(&self) -> bool {
        self.playtest.as_ref().is_some_and(|p| p.autopilot)
    }

    /// The developer's keys: F12 quits; `]` and `[` move the sun up and down (the way it moves,
    /// -1 to 1), unless the player bound them to an action.
    fn dev_keys(&self, ctx: &mut Ctx, input: &Input) -> f32 {
        if input.pressed(KeyCode::F12) {
            ctx.exit();
        }
        let games = KeyBindings::new();
        let keys = self.flow.as_ref().map_or(&games, |f| f.bindings());
        let bound = |code: KeyCode| {
            shell::keys::ACTIONS
                .iter()
                .any(|action| keys.keys_of(action).contains(&KeyInput::Key(code)))
        };
        let held = |code: KeyCode| input.key(code) && !bound(code);
        f32::from(u8::from(held(KeyCode::BracketRight)))
            - f32::from(u8::from(held(KeyCode::BracketLeft)))
    }

    /// The window's title, once a second: the tick, the frame rate and the frame's counts.
    fn title(&self, ctx: &mut Ctx, stats: Option<shoal_render::FrameStats>) {
        let tick = self.game.as_ref().map_or(-1, |g| g.now.tick);
        ctx.window.set_title(&format!(
            "Last One Dry — tick {tick} — {} fps — {:?}",
            self.frames,
            stats.unwrap_or_default()
        ));
    }
}

#[cfg(not(feature = "dev"))]
impl Play {
    fn drive(&mut self, _ctx: &mut Ctx, _dt: f64) -> Driven {
        Driven::default()
    }

    fn driven(&self) -> bool {
        false
    }

    fn keys_drive(&self) -> bool {
        true
    }

    fn autopilot(&self) -> bool {
        false
    }

    fn dev_keys(&self, _ctx: &mut Ctx, _input: &Input) -> f32 {
        0.0
    }

    fn title(&self, _ctx: &mut Ctx, _stats: Option<shoal_render::FrameStats>) {}
}

impl Game for Play {
    fn init(&mut self, ctx: &mut Ctx) {
        ctx.renderer.ocean = Some(OceanSettings::default());
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        let mut flow = flow::Flow::new(flow::Setup {
            data_root: bots::data_root().into(),
            settings_folder: self.settings_folder.clone(),
            credits: flow::credits_register(),
            seed,
            system_language: flow::system_language(),
        })
        .unwrap_or_else(|why| crash::fatal(&format!("the game's data: {why}")));
        // Straight into a replay or the match, or the menu over the ship it offers.
        let start = if let Some(bytes) = self.replay_file.take() {
            flow.watch_file(&bytes, self.replay_at.is_some_and(|(_, _, paused)| paused))
                .unwrap_or_else(|why| crash::fatal(&format!("--replay: {why}")))
        } else if self.play_now {
            flow.play_config(Arc::clone(&self.config))
        } else {
            flow.menu_ship()
        };
        self.flow = Some(flow);
        // The settings first: her panes are lit for the time of day's sun as she is dressed.
        // The window as the settings have it (borderless full screen unless told), but a scripted
        // run's.
        let window = !self.scripted;
        self.perform(ctx, vec![flow::Effect::ApplySettings { window }]);
        self.perform(ctx, start);
        self.dress(ctx.renderer);
    }

    /// The match steps on its own thread (ADR 0007): nothing to do at the window's ticks.
    fn tick(&mut self, _ctx: &mut Ctx, _dt: f64) {}

    fn frame(&mut self, ctx: &mut Ctx, dt: f64, _alpha: f64) {
        if let Some(made) = self.making.as_ref().and_then(|task| task.take()) {
            self.making = None;
            let result = made.map(|mut game| {
                if let Some(sinking) = &self.sinking {
                    game.sinking = Some(sinking.ticker());
                }
                // `--replay --at`: stepped there before it is heard, so no sound is owed.
                if let Some((tick, seat, _)) = self.replay_at.take() {
                    let skipping = std::time::Instant::now();
                    game.skip_to(tick, seat);
                    log::info!(
                        "replay: at tick {} in seat {seat}'s eyes, stepped in {:.1} s",
                        game.now.tick,
                        skipping.elapsed().as_secs_f64()
                    );
                }
                if let Some(audio) = &self.audio {
                    game.hearing = Some(audio.hearing());
                }
                // The HUD and the feed in the menu's language, with the player's keys.
                if let Some(flow) = &self.flow {
                    game.speak(flow.lang().clone(), flow.keys().clone());
                }
                game.recording = self.recording.take().map(|r| *r);
                log::info!(
                    "{} made: {} seats, you at seat {}, {:.2} s since start",
                    if game.is_replay() { "replay" } else { "match" },
                    game.now.seats.len(),
                    game.local_seat,
                    STARTED.get().map_or(0.0, |t| t.elapsed().as_secs_f64())
                );
                // A watcher's eye flies free; a replay's is in a seat's eyes.
                self.free = game.local_seat < 0 && !game.is_replay();
                let _ = self.made_on.compare_exchange(
                    0,
                    self.shown.max(1),
                    std::sync::atomic::Ordering::Relaxed,
                    std::sync::atomic::Ordering::Relaxed,
                );
                self.ticking = Some(Ticking::start_at(game, Arc::clone(&self.steps), self.speed));
                self.lit = -1;
            });
            let effects = self.flow.as_mut().map_or(Vec::new(), |f| f.made(result));
            self.perform(ctx, effects);
        }
        if let Some(failed) = self.ticking.as_ref().and_then(Ticking::failed) {
            // The match thread died: back to the menu, which says so (the report is written).
            self.ticking = None;
            let effects = self.flow.as_mut().map_or(Vec::new(), |f| f.failed(&failed));
            self.perform(ctx, effects);
        }
        if let Some(ticking) = &self.ticking {
            let shown = ticking.shown();
            self.alpha = shown.alpha;
            let tick = shown.now.tick;
            self.game = Some(shown);
            if tick != self.lit {
                self.lit = tick;
                self.light_lamps();
            }
        }
        let ending = self.game.as_ref().map(|g| g.now.ending.clone());
        let effects = self
            .flow
            .as_mut()
            .map_or(Vec::new(), |f| f.update(ctx.time, ending.as_ref()));
        self.perform(ctx, effects);
        self.notice_focus_lost(ctx);
        let was_free = self.free;
        let Driven {
            mut shots,
            injected,
            placed,
        } = self.drive(ctx, dt);
        let input = injected.as_ref().unwrap_or(ctx.input);
        let nudge = self.dev_keys(ctx, input);
        if (input.pressed(KeyCode::Tab) && self.may_fly_free()) || self.game.is_none() {
            self.free = !self.free || self.game.is_none();
        }
        if self.keys_drive() {
            self.wish(input);
        }
        self.spectate(input);
        if let Some(game) = &self.game {
            game.wish().free = self.free;
        }
        if self.free && !was_free && self.game.is_some() && !placed {
            // Out of a seat's eyes: stepped back from its head, now drawn, over its shoulder.
            let back = self.camera.forward() * 2.5 - Vec3::Y * 0.3;
            self.camera.position -= back;
        }
        if self.free {
            self.fly(input, dt);
        }
        self.light_sky(nudge * 10.0 * dt as f32);

        let clock = std::time::Instant::now();
        self.follow();
        if self.game.is_none() {
            // No match shown: the menu's camera drifting about the ship it offers.
            let (w, h) = ctx.renderer.size();
            self.camera = menu_view::camera(
                &self.config.ship,
                self.ship_matrix(),
                ctx.time as f32,
                self.camera.fov_y,
                w as f32 / h.max(1) as f32,
            );
        }
        if let (Some(railings), Some(paints)) = (&mut self.railings, &self.paints) {
            // Her spans as the tick shown has them: those the match has broken by its hits,
            // those her sinking has failed, those on decks collapsed.
            let seen = self.game.as_ref().map(|game| {
                let hp = match game.now.snapshot.get("railing_hp") {
                    Some(sim::snapshot_field::SnapValue::Amounts(hp)) => hp.as_slice(),
                    _ => &[],
                };
                (&*game.now.pose, hp)
            });
            railings.show(ctx.renderer, seen, paints);
        }
        let pool = Arc::clone(ctx.renderer.job_pool());
        let mut items = self.scene(Some(&pool));
        let drawn_at = clock.elapsed();
        let eyes = self.eyes();
        if let (Some(audio), Some(game)) = (&mut self.audio, &self.game) {
            audio.set_listener_seat(eyes);
            let alpha = self.alpha;
            audio.on_frame(
                dt as f32,
                self.camera.position,
                self.camera.forward(),
                &|piece| {
                    let (at, turn) = view::place(&game.then, &game.now, piece, alpha);
                    view::matrix(at, turn)
                },
            );
        }
        let heard_at = clock.elapsed();
        let mut lights = self.lights();
        lights.extend(self.eye_fill(dt as f32));
        let lit_at = clock.elapsed();
        let r = &mut *ctx.renderer;
        // A cut (into or out of a match, to another seat's eyes, into or out of the free eye, or
        // a playtest's placing): TAA's history and the motion start afresh rather than smear.
        let from = (self.game.is_some(), eyes);
        if placed || self.seen_from != Some(from) {
            r.reset_history();
        }
        self.seen_from = Some(from);
        self.light_ports(r);
        self.light_night(r);
        // The sea's time set before her sinking is shown: the wreckage afloat rides it.
        r.time = ctx.time as f32;
        let mut grains = Vec::new();
        if let (Some(view), Some(game)) = (&mut self.sinking, &self.game) {
            let eye = sinking::eye(self.camera.position, self.camera.forward(), eyes);
            view.frame(
                r,
                &game.then,
                &game.now,
                self.alpha,
                eye,
                &mut items,
                &mut lights,
                &mut grains,
            );
            let foam: Vec<_> = view.foam().iter().map(spray::foam).collect();
            r.set_foam_patches(&foam);
        }
        let sunk_at = clock.elapsed();
        r.set_dry_holds(&self.dry_holds());
        r.set_hull_afloat(self.hull_afloat());
        let scened = clock.elapsed();
        r.set_lights(&lights);
        self.light_rooms(r);
        self.pose_people(r, ctx.time as f32);
        // The people's spray and breath drawn with her grains; their wakes lie from the next frame.
        if let Some(people) = &self.people {
            people.grains(&mut grains);
            if let Some(view) = &mut self.sinking {
                view.lay_wakes(people.wakes());
            }
        }
        if let Some(spray) = &mut self.spray {
            spray.show(r, &grains);
        }
        let posed = clock.elapsed();
        let overlay = self.overlay.get_or_insert_with(overlay::Overlay::new);
        let heard = overlay::Heard::of(input);
        let view = overlay::View {
            flow: self.flow.as_ref(),
            shown: self.game.as_ref(),
            heard: &heard,
            fps: Some(self.fps),
        };
        let mut presses = Vec::new();
        self.shown += 1;
        if let Some((at, path)) = &self.grab {
            if *at == self.shown {
                shots.push(path.clone());
            }
        }
        let stats = match shots.split_first() {
            Some((path, more)) => {
                let (w, h, px, stats) =
                    r.capture_with(&items, &self.camera, &self.light, |target| {
                        presses = overlay.screens(target, &view)
                    });
                for path in std::iter::once(path).chain(more) {
                    if let Some(dir) = std::path::Path::new(path).parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    match image::save_buffer(path, &px, w, h, image::ExtendedColorType::Rgba8) {
                        Ok(()) => log::info!("{path}: frame {}, {stats:?}", self.shown),
                        Err(e) => log::error!("{path}: {e}"),
                    }
                }
                Some(stats)
            }
            _ => r.render_with(&items, &self.camera, &self.light, |target| {
                presses = overlay.screens(target, &view)
            }),
        };
        if std::env::var_os("PROFILE").is_some()
            && (self.frames.is_multiple_of(60) || clock.elapsed().as_secs_f64() > 0.04)
        {
            let ms = |d: std::time::Duration| d.as_secs_f64() * 1e3;
            let t = r.timings();
            // The render split (ADR 0050): waiting for the window's target is the GPU (or the
            // swap chain) behind; recording and submitting are the CPU's.
            let render = clock.elapsed() - posed;
            let rest = render.saturating_sub(t.acquired_in + t.encoded_in + t.submitted_in);
            let gpu = r.gpu_summary().map_or(String::new(), |g| {
                format!(
                    "; gpu busy {:.2} ms, frame to frame {:.2} ms",
                    g.busy_ms, g.period_ms
                )
            });
            log::info!(
                "scene {:.2} ms (items {:.2}, audio {:.2}, lights {:.2}, sinking {:.2}, rest {:.2}), people {:.2} ms, render {:.2} ms (target {:.2} ms, recording {:.2} ms, its batching {:.2} ms, submitted {:.2} ms: submit {:.2}, present {:.2}; overlay and rest {:.2} ms){gpu}",
                ms(scened),
                ms(drawn_at),
                ms(heard_at - drawn_at),
                ms(lit_at - heard_at),
                ms(sunk_at - lit_at),
                ms(scened - sunk_at),
                ms(posed - scened),
                ms(render),
                ms(t.acquired_in),
                ms(t.encoded_in),
                ms(t.prepared_in),
                ms(t.submitted_in),
                ms(t.queued_in),
                ms(t.presented_in),
                ms(rest),
            );
        }
        self.frames += 1;
        self.hud_timer += dt;
        if self.hud_timer >= 1.0 {
            self.title(ctx, stats);
            self.hud_timer = 0.0;
            self.fps = self.frames as f32;
            self.frames = 0;
        }
        items.clear();
        self.drawn = items;
        for press in presses {
            let effects = self.flow.as_mut().map_or(Vec::new(), |f| f.press(press));
            self.perform(ctx, effects);
        }
    }
}

impl Play {
    /// The window let the pointer go unasked (its focus lost: Alt-Tab, a click elsewhere): a
    /// match played is paused, so no bot shoves a seat nobody holds. Not a replay, nor a
    /// playtest's run.
    fn notice_focus_lost(&mut self, ctx: &mut Ctx) {
        if !self.grab_asked || ctx.input.grabbed {
            return;
        }
        self.grab_asked = false;
        let playing = self
            .flow
            .as_ref()
            .is_some_and(|f| f.state() == flow::State::Playing && !f.results_screen().out_up());
        if playing && !self.driven() {
            log::info!("the window lost its focus: the match paused");
            let effects = self
                .flow
                .as_mut()
                .map_or(Vec::new(), |f| f.press(flow::Press::PauseKey));
            self.perform(ctx, effects);
        }
    }

    /// Her sinking drawn anew, as before any match: her sinking is the match's (its seats'
    /// too: who stands on which piece), and once her pieces are up it draws her body in the
    /// whole one's place, so a match's end leaves none of it behind the menu or for the next.
    fn fresh_sinking(&mut self, r: &mut Renderer) {
        let Some(paints) = self.paints.clone() else {
            return;
        };
        if let Some(last) = self.sinking.take() {
            last.free(r);
        }
        self.sinking = Some(sinking::SinkingView::new(r, &self.config, paints));
    }

    /// Her drawing for the config, made anew only for another ship or another number of
    /// seats. The ship dressed before is put aside (`Play::spare`), and taken back rather than
    /// built again when she is wanted next; the one aside before her is freed.
    fn dress(&mut self, r: &mut Renderer) {
        let wanted = (self.config.ship.resource_name.clone(), self.config.seats);
        let was = self.dressed.replace(wanted.clone());
        let ship_too = was.as_ref().is_none_or(|was| was.0 != wanted.0);
        let seats_too = was.as_ref().is_none_or(|was| was.1 != wanted.1);
        if !ship_too && !seats_too {
            // Her drawing kept, but never her sinking's: it is planned from this config's
            // own seed and schedule (the match's, which the match has built once already),
            // not from the last config's — another seed's sinking, its schedule built again
            // on the match's first tick.
            self.fresh_sinking(r);
            return;
        }
        let made = std::time::Instant::now();
        if self.uploaded.is_none() {
            let textures = paints::PaintTextures::load()
                .unwrap_or_else(|e| crash::fatal(&format!("her paints' textures: {e}")));
            self.uploaded = Some(paints::upload(r, &textures));
        }
        if self.spray.is_none() {
            let spray = spray::Spray::new(r)
                .unwrap_or_else(|why| crash::fatal(&format!("the spray's pictures: {why}")));
            self.spray = Some(spray);
        }
        let mut taken_back = false;
        if ship_too {
            // The last ship's drawing put aside, and the one aside before it freed unless she
            // is the ship wanted: then hers is taken back as it was, nothing built.
            let mut aside = Dressing {
                ship: was.map(|was| was.0).unwrap_or_default(),
                ..Dressing::default()
            };
            self.swap_dressing(&mut aside);
            let kept = aside.ship_added.is_some().then_some(aside);
            match std::mem::replace(&mut self.spare, kept) {
                Some(mut back) if back.ship == wanted.0 => {
                    self.swap_dressing(&mut back);
                    taken_back = true;
                }
                spare => {
                    if let Some(spare) = spare {
                        spare.free(r);
                    }
                    self.dress_anew(r);
                }
            }
        }
        self.fresh_sinking(r);
        if seats_too {
            let seats = self.config.seats as usize;
            self.figures = Some(view::Figures::new(r, seats));
            self.people = Some(people::People::new(r, seats, (*self.config.rules).clone()));
        }
        log::info!(
            "dressed {} for {} seats (her {}, the seats {}) in {:?}",
            wanted.0,
            wanted.1,
            match (ship_too, taken_back) {
                (false, _) => "kept",
                (true, true) => "taken back",
                (true, false) => "anew",
            },
            if seats_too { "anew" } else { "kept" },
            made.elapsed()
        );
        self.camera = outside_camera(&self.config.ship);
    }

    /// Swaps the ship dressed's drawing with one put aside (`Dressing`): all of it but her
    /// name, which the caller keeps.
    fn swap_dressing(&mut self, d: &mut Dressing) {
        use std::mem::swap;
        swap(&mut self.body, &mut d.body);
        swap(&mut self.fittings, &mut d.fittings);
        swap(&mut self.railings, &mut d.railings);
        swap(&mut self.swinging, &mut d.swinging);
        swap(&mut self.lamps, &mut d.lamps);
        swap(&mut self.daylight, &mut d.daylight);
        swap(&mut self.lit_panes, &mut d.lit_panes);
        swap(&mut self.deck_lamps, &mut d.deck_lamps);
        swap(&mut self.glow_line, &mut d.glow_line);
        swap(&mut self.paints, &mut d.paints);
        swap(&mut self.ports_lit, &mut d.ports_lit);
        swap(&mut self.lit_with_her_ports, &mut d.lit_with_her_ports);
        swap(&mut self.ship_added, &mut d.ship_added);
        swap(&mut self.dry, &mut d.dry);
        swap(&mut self.afloat, &mut d.afloat);
    }

    /// The ship put aside freed (when a match is made: only the menu goes back and forth).
    fn free_spare(&mut self, r: &mut Renderer) {
        if let Some(spare) = self.spare.take() {
            spare.free(r);
        }
    }

    /// Her drawing built for the config's ship, over none (`dress`).
    fn dress_anew(&mut self, r: &mut Renderer) {
        let Some(uploaded) = &self.uploaded else {
            return;
        };
        {
            // What is added from here is hers, freed with her (`Dressing::free`): her body,
            // fittings and their materials and textures, her paints' materials with them (their
            // textures were uploaded before, and are kept).
            r.record_added();
            let livery = drawing::livery::ShipLivery::of(&self.config.ship);
            let paints = paints::ship_materials(r, uploaded, Some(&livery));
            self.paints = Some(paints.clone());
            self.ports_lit = -1.0;
            self.body = ship_items(r, &self.config.ship, &paints);
            let lamps = plan_lamps(&self.config.ship);
            let (fittings, hinged, (pendants, hung), daylight, lit_with_her_ports, panes) =
                fittings(r, &self.config, &self.pool, &lamps);
            self.lit_with_her_ports = lit_with_her_ports;
            self.fittings = Some(far::FarFittings::of(r, fittings));
            log::info!("{} cells' panes glow as they are lit", panes.count());
            self.lit_panes = Some(panes);
            let mut deck =
                deck_lamps::DeckLamps::new(r, &self.config.ship, self.config.rules.railing_height);
            // Lit as she rests, before any match.
            deck.tick(&resting(&self.config.ship), 0.0);
            log::info!("{} lights on her open decks", deck.count());
            self.deck_lamps = Some(deck);
            self.glow_line = night::GlowLine::of(&self.config.ship);
            self.swinging = Some(swinging::Swinging::new(hinged).with_lamps(pendants, hung));
            self.daylight = Some(daylight);
            self.lamps = Some(lamps);
            self.dry = dry::DryHull::of(&self.config.ship);
            log::info!("her hull held dry in {} boxes", self.dry.count());
            self.afloat = afloat::HullPlan::of(&self.config.ship);
            self.ship_added = Some(r.take_added());
            // Built after what is freed with her (`ship_added`): their bins are built again
            // as spans break, and freed by `Railings::free`.
            let railings = railings::Railings::new(
                r,
                &self.config.ship,
                self.config.rules.railing_height,
                &paints,
            );
            log::info!("{} railing spans", railings.count());
            self.railings = Some(railings);
        }
    }

    /// Does what the flow asks of the window.
    fn perform(&mut self, ctx: &mut Ctx, effects: Vec<flow::Effect>) {
        use flow::Effect;
        for effect in effects {
            match effect {
                Effect::StartMatch {
                    config,
                    local_seat,
                    session,
                    recording,
                } => {
                    self.config = Arc::clone(&config);
                    self.dress(ctx.renderer);
                    self.free_spare(ctx.renderer);
                    let mut audio = audio::MatchAudio::new(&config, local_seat.max(0));
                    if let Some(flow) = &self.flow {
                        audio.set_volumes(flow.settings());
                    }
                    self.audio = Some(audio);
                    self.recording = recording;
                    self.making = Some(MatchLoop::begin_played(
                        config,
                        Arc::clone(&self.pool),
                        local_seat,
                        session,
                        self.autopilot(),
                    ));
                }
                Effect::WatchReplay { config, replay } => {
                    self.config = Arc::clone(&config);
                    self.dress(ctx.renderer);
                    self.free_spare(ctx.renderer);
                    let mut audio = audio::MatchAudio::new(&config, 0);
                    if let Some(flow) = &self.flow {
                        audio.set_volumes(flow.settings());
                    }
                    self.audio = Some(audio);
                    self.recording = None;
                    self.making = Some(MatchLoop::begin_replay(config, replay));
                }
                Effect::StopMatch => {
                    self.making = None;
                    self.recording = None;
                    self.ticking = None;
                    self.game = None;
                    self.audio = None;
                    self.lit = -1;
                    self.fresh_sinking(ctx.renderer);
                }
                Effect::PauseMatch(paused) => {
                    if let Some(ticking) = &self.ticking {
                        ticking.pause(paused);
                    }
                }
                Effect::HoldInput(held) => {
                    if let Some(ticking) = &self.ticking {
                        ticking.hold(held);
                    }
                }
                Effect::GrabCursor(grab) => {
                    self.grab_asked = grab;
                    ctx.grab_cursor(grab);
                }
                Effect::ApplySettings { window } => {
                    let Some(settings) = self.flow.as_ref().map(|f| f.settings().clone()) else {
                        continue;
                    };
                    self.camera.fov_y = settings.fov_deg.to_radians();
                    self.sky.time = self.time_argued.unwrap_or(settings.time_of_day());
                    self.light_sky(0.0);
                    if let Some(audio) = &mut self.audio {
                        audio.set_volumes(&settings);
                    }
                    let (vsync, max_fps) = applied::pacing(&settings);
                    ctx.set_vsync(vsync && !self.scripted);
                    ctx.set_max_fps(max_fps.filter(|_| !self.scripted));
                    ctx.renderer.antialias = applied::antialias(&settings);
                    ctx.renderer.indirect = applied::indirect(&settings);
                    if window {
                        ctx.window.set_fullscreen(match settings.window {
                            shell::game_settings::Window::Windowed => None,
                            _ => Some(shoal_app::Fullscreen::Borderless(None)),
                        });
                    }
                }
                Effect::ShowShip(config) => {
                    // Behind the menu only: a match made or being made keeps its own.
                    if self.game.is_none() && self.making.is_none() {
                        self.config = config;
                        self.dress(ctx.renderer);
                    }
                }
                Effect::Quit => ctx.exit(),
            }
        }
    }
}

/// How high her waterline stands in her own space.
fn waterline(layout: &ShipLayout) -> f32 {
    layout
        .structure
        .as_ref()
        .map_or(layout.freeboard, |s| s.waterline_y) as f32
}

/// Her body's draw items, in her own space: the frame places them.
fn ship_items(
    r: &mut Renderer,
    layout: &Arc<ShipLayout>,
    paints: &[shoal_render::MaterialHandle],
) -> Vec<DrawItem> {
    let t = std::time::Instant::now();
    let built = body::build(layout);
    let items = body::upload_painted(r, &built, Mat4::IDENTITY, paints);
    let (corners, triangles) = built.counts();
    let (inner_corners, inner_triangles) = built.indoor.as_ref().map_or((0, 0), |b| b.counts());
    log::info!(
        "{}: {corners} + {inner_corners} indoor corners, {triangles} + {inner_triangles} indoor triangles, {} draw items in {:?}",
        layout.resource_name,
        items.len(),
        t.elapsed()
    );
    items
}

/// Her fittings dressed from the model kit (baked into the asset cache the first time): those
/// drawn still, and those that swing on hinges (`fitted::Fitted::hinged`).
/// Her panes show the day as the frame's light has it (ADR 0034), and light her rooms by it.
/// Her lamps that hang from her deckheads, and their items, to swing (`Lamps::hanging`).
/// The materials that glow as her ports are lit (`KitGpu::lit_with_her_ports`).
#[allow(clippy::type_complexity)]
fn fittings(
    r: &mut Renderer,
    config: &MatchConfig,
    pool: &JobPool,
    lamps: &lamps::Lamps,
) -> (
    Vec<DrawItem>,
    Vec<(drawing::hinge_swing::Hinge, DrawItem)>,
    (
        Vec<drawing::lamp_hang::Pendant>,
        Vec<(usize, swinging::LampItem)>,
    ),
    daylight::Daylight,
    Vec<(shoal_render::MaterialHandle, Vec3)>,
    lit_panes::LitPanesView,
) {
    let t = std::time::Instant::now();
    let kit = kit::ModelKit::load(&kit::models_dir())
        .unwrap_or_else(|e| crash::fatal(&format!("her fittings' models: {e:?}")));
    let read = t.elapsed();
    let gathered = fitted::gather_ship(
        &config.ship,
        &kit,
        Some(&config.rules),
        fitted::spread_on(pool),
    );
    let gathered_in = t.elapsed();
    let mut gpu = kit::KitGpu::new(r, &kit);
    let fitted = fitted::upload(r, &mut gpu, &kit, &gathered);
    let hanging = lamps.hanging(r, &mut gpu, &kit, &gathered.chandeliers);
    log::info!(
        "fittings: {:?}, {} meshes, {} sets apart, {} items swinging, {} lamps hanging; kit read in {read:?}, gathered by {gathered_in:?}, all in {:?}",
        gathered.counts(&kit),
        gpu.meshes(),
        fitted.aparts.len(),
        fitted.hinged.len(),
        hanging.0.len(),
        t.elapsed()
    );
    let daylight = daylight::Daylight::new(&config.ship, gathered.panes.clone());
    let (rooms, openings) = daylight.count();
    log::info!("{rooms} rooms let the day in by {openings} openings");
    let lamplit = gpu.material(drawing::paint::Finish::Lamplit, false);
    let panes = lit_panes::LitPanesView::new(r, &fitted.aparts, &gathered, lamplit);
    (
        fitted.items,
        fitted.hinged,
        hanging,
        daylight,
        gpu.lit_with_her_ports(),
        panes,
    )
}

/// Her pose resting on her waterline, before any match: lit throughout, dry.
fn resting(layout: &ShipLayout) -> sim::ship_pose::ShipPose {
    sim::ship_pose::ShipPose::new(
        0.0,
        0.0,
        0.0,
        sim::transform3d::Transform3D::new(
            sim::basis::Basis::IDENTITY,
            sim::Vec3::new(0.0, -waterline(layout) as f64, 0.0),
        ),
    )
}

/// Standing in the middle of the first room whose name holds `named`, at eye height, looking
/// to her bow: a shot of her insides.
#[cfg(any(test, feature = "dev"))]
fn room_camera(layout: &ShipLayout, named: &str, ship: Mat4) -> Camera {
    let room = layout
        .rooms
        .iter()
        .find(|room| room.name.contains(named))
        .unwrap_or_else(|| crash::fatal(&format!("--room: no room named like {named}")));
    let middle = room.area.get_center();
    let floor = room.floor_height as f32;
    let eye = Vec3::new(middle.x as f32, floor + 1.6, middle.y as f32);
    let ahead = eye + Vec3::new(4.0, -0.3, 0.0);
    log::info!("in {}: {:?}", room.name, eye);
    let mut camera = Camera::look_at(ship.transform_point3(eye), ship.transform_point3(ahead));
    camera.near = 0.05;
    camera
}

/// Off her starboard quarter, her whole length in view.
fn outside_camera(layout: &ShipLayout) -> Camera {
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for p in &layout.platforms {
        lo = lo.min(p.area.position.x as f32);
        hi = hi.max(p.area.end().x as f32);
    }
    let length = (hi - lo).max(10.0);
    let mid = (lo + hi) * 0.5;
    Camera::look_at(
        Vec3::new(mid - length * 0.55, length * 0.18, length * 0.75),
        Vec3::new(mid, 2.0, 0.0),
    )
}

/// Everything the game reads from the asset cache, baked first where it is missing or stale
/// (`--bake`): no window, no GPU. A release is packed with its cache made this way.
fn bake() {
    let t = std::time::Instant::now();
    kit::ModelKit::load(&kit::models_dir())
        .unwrap_or_else(|e| crash::fatal(&format!("her fittings' models: {e:?}")));
    paints::PaintTextures::load()
        .unwrap_or_else(|e| crash::fatal(&format!("her paints' textures: {e}")));
    shoal_asset::bake::load_or_bake_figures(
        &people::figure_paths(),
        &shoal_asset::bake::default_cache_dir(),
        shoal_asset::bake::BakeOptions::default(),
    )
    .unwrap_or_else(|e| crash::fatal(&format!("the people's figures: {e:?}")));
    println!(
        "asset cache {} ready in {:.2} s",
        shoal_asset::bake::default_cache_dir().display(),
        t.elapsed().as_secs_f64()
    );
}

/// The match the command line asks for (`--ship`, `--seed`, `--seats`) under the data's match
/// rules, as the menu makes one; eight seats unless told, or as many as a smaller ship takes.
fn config_argued(args: &args::Args) -> Arc<MatchConfig> {
    let data_root = bots::data_root();
    let rules =
        sim::match_rules::MatchRules::load(&data_root, sim::match_rules::MatchRules::DEFAULT_PATH)
            .map(Arc::new)
            .unwrap_or_else(|why| crash::fatal(&format!("the match data in {data_root}: {why}")));
    let ship = args.ship.as_deref().unwrap_or("titanic");
    let seed = args.seed.unwrap_or(1701);
    let config_of = |seats: usize| {
        let mut choices = sim::match_choices::MatchChoices::new();
        choices.ship = ship.to_string();
        choices.seed_text = seed.to_string();
        choices.seats = i32::try_from(seats).unwrap_or(i32::MAX);
        flow::config_of(&rules, &choices).unwrap_or_else(|why| {
            crash::fatal(&format!("no match of the ship {ship}, seed {seed}: {why}"))
        })
    };
    let seats = args
        .seats
        .unwrap_or_else(|| 8.min(config_of(0).ship.max_seats.max(1) as usize));
    config_of(seats)
}

/// The command line read, or the run ended with what is wrong and the usage.
fn args_read() -> args::Args {
    let given: Vec<String> = std::env::args().skip(1).collect();
    log::info!("arguments: {given:?}");
    let args = args::Args::parse(&given).unwrap_or_else(|why| {
        log::error!("{why}");
        eprintln!("\n{}", args::usage());
        crash::tell(&format!("{why}\n\n{}", args::usage()), true);
        std::process::exit(2)
    });
    if args.help {
        print!("{}", args::usage());
        crash::tell(&args::usage(), false);
        std::process::exit(0)
    }
    args
}

/// The match played by a script or a bot in the seat, if the command line asks for one.
#[cfg(feature = "dev")]
fn playtest_argued(args: &args::Args) -> Option<playtest::Playtest> {
    args.playtest().then(|| {
        playtest::Playtest::new(
            args.drive.as_deref(),
            args.autopilot,
            args.menu,
            args.log.as_deref().unwrap_or("playtest-out/log.jsonl"),
            args.quit_after,
        )
        .map(|p| match args.replay {
            Some(_) => p.timed_from_match_shown(),
            None => p,
        })
        .unwrap_or_else(|why| crash::fatal(&format!("the playtest's script: {why}")))
    })
}

fn main() {
    STARTED.get_or_init(std::time::Instant::now);
    let player_folder = flow::settings_folder();
    let log_file = logs::start(&player_folder, cfg!(feature = "dev"));
    crash::install(player_folder);
    log::info!(
        "Last One Dry {} on {} {}; log {}",
        crash::build(),
        std::env::consts::OS,
        std::env::consts::ARCH,
        log_file.map_or_else(|| "on stderr only".into(), |p| p.display().to_string())
    );
    let args = args_read();
    if args.bake {
        return bake();
    }
    // The window's sun is the settings' time of day unless argued; a shot's 20° unless argued.
    let sun = args.sun.unwrap_or(20.0);
    let made = std::time::Instant::now();
    let config = config_argued(&args);
    log::info!("config in {:?}", made.elapsed());
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    // The bots think on half the threads, at the frame's own priority: on all but two, a
    // tick landing mid-frame held the frame's jobs back (the crowd's frame p99 23.4 ms against
    // 21.8 on half); below its priority, their ticks' p99 went from 13 to 32 ms (ADR 0044,
    // amended).
    let pool = Arc::new(JobPool::with_priority(
        (threads / 2).max(1),
        Priority::Normal,
    ));
    #[cfg(feature = "dev")]
    let playtest = playtest_argued(&args);
    let driven = args.playtest();
    #[cfg_attr(not(feature = "dev"), allow(unused_mut))]
    let mut play = Play {
        camera: outside_camera(&config.ship),
        config,
        pool,
        light: Lighting::from_sun_elevation(sun, 200.0),
        body: Vec::new(),
        drawn: Vec::new(),
        fittings: None,
        railings: None,
        swinging: None,
        figures: None,
        lamps: None,
        daylight: None,
        lit_panes: None,
        deck_lamps: None,
        glow_line: None,
        lit_shown: false,
        mains: 1.0,
        time_argued: args.time,
        overlay: None,
        audio: None,
        people: None,
        making: None,
        recording: None,
        ticking: None,
        game: None,
        lit: -1,
        steps: Arc::default(),
        free: true,
        seen_from: None,
        alpha: 0.0,
        sun,
        sky: applied::Sun::new(
            args.time.unwrap_or(drawing::dusk::TimeOfDay::Afternoon),
            args.sun,
        ),
        hud_timer: 0.0,
        frames: 0,
        flow: None,
        fps: 0.0,
        play_now: args.play || (driven && !args.menu),
        replay_file: args.replay.as_ref().map(|path| {
            std::fs::read(path)
                .unwrap_or_else(|why| crash::fatal(&format!("--replay {}: {why}", path.display())))
        }),
        replay_at: args.replay.as_ref().map(|_| {
            let seconds = args.at.unwrap_or(0.0);
            let tick = (seconds * sim::ticks::Ticks::RATE as f64).round() as i32;
            let seat = i32::try_from(args.seat.unwrap_or(0)).unwrap_or(i32::MAX);
            (tick, seat, args.at.is_some())
        }),
        scripted: args.frames.is_some() || args.grab.is_some() || driven,
        dressed: None,
        uploaded: None,
        paints: None,
        ports_lit: -1.0,
        lit_with_her_ports: Vec::new(),
        ship_added: None,
        spare: None,
        dry: dry::DryHull::default(),
        eye_fill: drawing::eye_fill::EyeFill::default(),
        afloat: afloat::HullPlan::default(),
        sinking: None,
        spray: None,
        shown: 0,
        made_on: Arc::default(),
        grab: args.grab.clone(),
        settings_folder: args.settings.clone().unwrap_or_else(|| {
            if driven {
                // Fresh at each playtest: one script's settings never carry to the next.
                let folder = std::path::PathBuf::from("playtest-out/settings");
                let _ = std::fs::remove_dir_all(&folder);
                folder
            } else {
                flow::settings_folder()
            }
        }),
        #[cfg(feature = "dev")]
        playtest,
        grab_asked: false,
        speed: args.speed.unwrap_or(1.0),
    };
    #[cfg(feature = "dev")]
    if let Some(path) = &args.shot {
        let ctx = shoal_render::GpuContext::new(None)
            .unwrap_or_else(|e| crash::fatal(&format!("--shot: {e}")));
        let mut r = Renderer::new(ctx, 1600, 900);
        r.ocean = Some(OceanSettings::default());
        play.dress(&mut r);
        if let Some(ticks) = args.ticks {
            let seat = i32::try_from(args.seat.unwrap_or(0)).unwrap_or(i32::MAX);
            let mut game = MatchLoop::begin(Arc::clone(&play.config), Arc::clone(&play.pool), seat)
                .wait()
                .unwrap_or_else(|why| crash::fatal(&format!("the match: {why}")));
            if let Some(sinking) = &play.sinking {
                game.sinking = Some(sinking.ticker());
            }
            while game.now.tick < ticks && !game.runner.is_over() {
                game.step();
            }
            log::info!(
                "tick {}: pose origin {:?}",
                game.now.tick,
                game.now.pose.transform.origin
            );
            // A camera not at the seat's eyes draws the seat whole, not its arms.
            play.free = args.outside || args.room.is_some() || args.near.is_some();
            play.game = Some(Shown::of(&game));
            play.light_lamps();
        }
        if play.time_argued.is_some() {
            // The time of day's sky, her lit panes, her deck lights, her ports, and at night
            // her glow and the night's exposure (the shots without `--time` keep their 20°).
            play.light_sky(0.0);
            play.light_ports(&mut r);
            play.light_night(&mut r);
        }
        play.follow();
        if let (Some(seat), Some(game)) = (args.near, &play.game) {
            let shown = game
                .now
                .seats
                .get(seat)
                .unwrap_or_else(|| crash::fatal(&format!("--near: no seat {seat}")));
            let (at, turn) = view::place(&game.now, &game.now, shown.piece, 0.0);
            let feet =
                (at + turn * glam::DVec3::new(shown.feet.x, shown.feet.y, shown.feet.z)).as_vec3();
            let ahead = Vec3::new(shown.facing.cos() as f32, 0.0, shown.facing.sin() as f32);
            let eye = feet + ahead * 2.2 + Vec3::new(0.3, 1.9, 0.0);
            play.camera = Camera::look_at(eye, feet + Vec3::Y * 1.0);
            play.camera.near = 0.05;
            log::info!("near seat {seat}: {:?}, {:?}", feet, shown.body);
        }
        if let Some(named) = &args.room {
            play.camera = room_camera(&play.config.ship, named, play.ship_matrix());
        }
        let (mut drawn, mut lit) = (Vec::new(), Vec::new());
        if let (Some(view), Some(game)) = (&mut play.sinking, &play.game) {
            // Her pieces' bodies are built beside the shot: wait for them (half a minute at most).
            let eye = sinking::eye(play.camera.position, play.camera.forward(), None);
            let waited = std::time::Instant::now();
            let mut grains = Vec::new();
            loop {
                drawn.clear();
                lit.clear();
                grains.clear();
                view.frame(
                    &mut r,
                    &game.now,
                    &game.now,
                    0.0,
                    eye,
                    &mut drawn,
                    &mut lit,
                    &mut grains,
                );
                if !view.settling() || waited.elapsed().as_secs() > 30 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let foam: Vec<_> = view.foam().iter().map(spray::foam).collect();
            r.set_foam_patches(&foam);
            if let Some(spray) = &mut play.spray {
                spray.show(&mut r, &grains);
            }
            if std::env::var_os("SPRAY_DEBUG").is_some() {
                let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
                let mut looks = std::collections::BTreeMap::new();
                for g in &grains {
                    lo = lo.min(g.at);
                    hi = hi.max(g.at);
                    let e = looks
                        .entry(format!("{:?}", g.look))
                        .or_insert((0, 0.0f32, 0.0f32));
                    e.0 += 1;
                    e.1 += g.size;
                    e.2 += g.colour.w * g.fade;
                }
                log::info!("grains in {lo:?}..{hi:?}");
                for (look, (n, size, a)) in looks {
                    log::info!(
                        "  {look}: {n}, size {:.2}, alpha {:.3}",
                        size / n as f32,
                        a / n as f32
                    );
                }
            }
            log::info!(
                "her sinking: {} sprites, body by pieces {}",
                grains.len(),
                view.draws_body()
            );
        }
        let mut items = play.scene(None);
        items.extend(drawn);
        let mut lights = play.lights();
        lights.extend(lit);
        // A still's eye fill as it stands, faded in whole.
        lights.extend(play.eye_fill(drawing::eye_fill::FADE));
        if let Some(fittings) = &play.fittings {
            let (cells, off) = fittings.counts();
            log::info!("fittings: {off} of {cells} cells of her rooms undrawn, far off");
        }
        if let Some(swinging) = &play.swinging {
            let (hung, near) = swinging.counts();
            log::info!("swinging: {hung} things on hinges, {near} of them near enough to swing");
            let (hung, near) = swinging.lamp_counts();
            log::info!("swinging: {hung} lamps hanging, {near} of them near enough to swing");
        }
        r.set_lights(&lights);
        play.light_rooms(&mut r);
        r.set_dry_holds(&play.dry_holds());
        r.set_hull_afloat(play.hull_afloat());
        let seconds = play.game.as_ref().map_or(0.0, |g| g.now.tick as f32 / 30.0);
        play.pose_people(&mut r, seconds);
        if args.spray {
            let spray = play.spray.as_mut().expect("the spray");
            spray.show(&mut r, &spray::sampler(&play.camera));
            r.set_foam_patches(&[spray::foam_sampler(&play.camera)]);
        }
        let mut overlay = overlay::Overlay::new();
        let shown = play.game.as_ref();
        let (w, h, px, stats) = r.capture_with(&items, &play.camera, &play.light, |target| {
            overlay.draw(target, shown)
        });
        image::save_buffer(path, &px, w, h, image::ExtendedColorType::Rgba8)
            .unwrap_or_else(|why| crash::fatal(&format!("--shot {path}: {why}")));
        println!("{path}: {stats:?}");
        return;
    }
    let steps = Some(Arc::clone(&play.steps));
    let made_on = Arc::clone(&play.made_on);
    let times = shoal_app::run(
        AppConfig {
            title: "Last One Dry".into(),
            max_frames: args.frames,
            ..Default::default()
        },
        play,
    )
    .unwrap_or_else(|e| crash::fatal(&e.to_string()));
    let (med, p99, max) = times.summary();
    println!("frames: median {med:.2} ms, p99 {p99:.2} ms, max {max:.2} ms");
    // The match's frames alone: from a second after it was made, its load and first frames
    // (her pieces' bodies uploaded, the shadows' first fill) left out.
    let made = made_on.load(std::sync::atomic::Ordering::Relaxed) as usize;
    if made > 0 {
        let playing = times.since(made + 60);
        let (med, p99, max) = playing.summary();
        println!(
            "frames playing: {} from frame {}, median {med:.2} ms, p99 {p99:.2} ms, max {max:.2} ms",
            playing.frames.len(),
            made + 60
        );
        if std::env::var_os("SHOAL_PROFILE")
            .is_some_and(|v| v.to_string_lossy().split(',').any(|w| w.trim() == "passes"))
        {
            // One frame in 60 is recorded a pass at a time, on one thread: more than one in a
            // hundred frames is slow by that alone (ADR 0044).
            println!(
                "  (SHOAL_PROFILE=passes records every 60th frame's passes one by one: the p99 is \
                 theirs; time the frames without it)"
            );
        }
    }
    if let Some(steps) = steps {
        let mut steps = steps.lock().unwrap().clone();
        steps.sort_by(f32::total_cmp);
        if !steps.is_empty() {
            let at = |q: f64| steps[((steps.len() - 1) as f64 * q) as usize];
            println!(
                "ticks: {} stepped, median {:.2} ms, p99 {:.2} ms, max {:.2} ms",
                steps.len(),
                at(0.5),
                at(0.99),
                at(1.0)
            );
        }
    }
    // A match left as the window closed is recorded on its own thread: waited for.
    match_loop::finish_leaving();
}

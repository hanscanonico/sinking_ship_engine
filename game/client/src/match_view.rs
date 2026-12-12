//! The match as the window sees it: the match being made and the one ticking on its own thread
//! (ADR 0007), the two ticks a frame draws between, whose eyes it is seen through or whether
//! the eye flies free, and the local seat's wish written from the keys and the mouse.

use crate::applied;
use crate::bindings::{self, KeyBindings, KeyInput};
use crate::dressing::{waterline, Placed};
use crate::match_loop::{self, MatchLoop, Shown, Ticking};
use crate::{sinking, view};
use drawing::ghost_walk::GhostWalk;
use drawing::view_cameras::ViewCameras;
use drawing::view_kick::ViewKick;
use glam::{Mat4, Vec3};
use shoal_app::{Input, KeyCode};
use shoal_jobs::Task;
use shoal_render::{Camera, DryBox};
use sim::input_frame::InputFrame;
use sim::match_config::MatchConfig;
use sim::ship_layout::ShipLayout;
use std::sync::Arc;

/// The ghost (`GhostWalk`): her decks walked by a seat out, a watcher or a replay's viewer, by
/// the keys that walk a seat, with a look of its own. Made at a match's first B and kept, for
/// the copy of her it walks on.
pub struct Ghost {
    pub walk: GhostWalk,
    /// Its look, as a seat's wish has it: yaw round her up in the frame it stands in, pitch
    /// above the horizon.
    pub yaw: f64,
    pub pitch: f64,
    /// The match's config it was made for.
    config: Arc<MatchConfig>,
}

pub struct MatchView {
    pub making: Option<Task<MatchLoop>>,
    /// Where the match being made is recorded to, handed to it once made.
    pub recording: Option<Box<match_loop::Recording>>,
    /// The match on its own thread (ADR 0007), once made.
    pub ticking: Option<Ticking>,
    /// What this frame draws of it.
    pub game: Option<Shown>,
    /// The tick her lamps were last lit for.
    pub lit: i32,
    /// How long each of the match's ticks took to step, in milliseconds.
    pub steps: Arc<std::sync::Mutex<Vec<f32>>>,
    /// Flying a free camera rather than looking from the seat's eyes.
    pub free: bool,
    /// The free camera is where the keys last flew it, not where a script put it: flown, it
    /// is kept out of the open sea (ADR 0100).
    pub flown: bool,
    /// The ghost, once B has first been pressed in this match; walking while it is active.
    pub ghost: Option<Ghost>,
    /// Where last frame was seen from: whether a match was shown, whose eyes (none flying free
    /// or as the ghost) and whether the ghost's. A change is a cut, which starts the renderer's
    /// history afresh (ADR 0037).
    pub seen_from: Option<(bool, Option<usize>, bool)>,
    pub alpha: f64,
    /// The frame the first match was made on, for the frame times at exit (0: none yet).
    pub made_on: Arc<std::sync::atomic::AtomicU64>,
    /// The replay stepped at once to this tick, in this seat's eyes (`--at MM:SS[.s]`,
    /// `--seat N`), and whether it stands still there (paused where `--at` is given).
    pub replay_at: Option<(i32, i32, bool)>,
    /// Times the sim's own pace the match is stepped at (`--speed`).
    pub speed: f64,
    /// The eyes' share of a hit or of her sinking, and the tick it last followed.
    kick: ViewKick,
    kicked: i32,
    /// How high over its feet the eye looked through is drawn, eased (ADR 0079).
    duck: view::EyeDuck,
}

impl MatchView {
    pub fn new(replay_at: Option<(i32, i32, bool)>, speed: f64) -> Self {
        MatchView {
            making: None,
            recording: None,
            ticking: None,
            game: None,
            lit: -1,
            steps: Arc::default(),
            free: true,
            flown: false,
            ghost: None,
            seen_from: None,
            alpha: 0.0,
            made_on: Arc::default(),
            replay_at,
            speed,
            kick: ViewKick::default(),
            kicked: -1,
            duck: view::EyeDuck::default(),
        }
    }

    /// Her body's matrix this frame: as her pose lies between ticks, or her waterline on the
    /// sea's face before her match is made.
    pub fn ship_matrix(&self, layout: &ShipLayout) -> Mat4 {
        match &self.game {
            Some(game) => {
                let (at, turn) = view::place(&game.then, &game.now, 0, self.alpha);
                view::matrix(at, turn)
            }
            None => Mat4::from_translation(Vec3::new(0.0, -waterline(layout), 0.0)),
        }
    }

    /// Where her drawing stands this frame, her sinking as `sinking` draws it.
    pub fn placed<'a>(
        &'a self,
        layout: &ShipLayout,
        sinking: Option<&'a sinking::SinkingView>,
    ) -> Placed<'a> {
        Placed {
            ship: self.ship_matrix(layout),
            sinking,
            game: self.game.as_ref(),
            alpha: self.alpha,
        }
    }

    /// The local seat's wish from the keys as bound and the mouse (LocalInputSource): read
    /// every frame, taken by the seat's source at the next tick.
    pub fn wish(&self, input: &Input, look: applied::Look, keys: &KeyBindings) {
        let detached = self.free || self.ghost_walks();
        let Some(game) = &self.game else { return };
        let mut wish = game.wish();
        if input.grabbed && !detached {
            (wish.yaw, wish.pitch) = look.turned(wish.yaw, wish.pitch, input.mouse_delta);
        }
        let asked = if detached {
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

    /// The seat whose eyes the view is in this frame: the local seat's while it is dry, then
    /// the one the match's `SpectateOrder` picked; none while the eye flies free or the ghost
    /// walks (every seat is drawn then).
    pub fn eyes(&self) -> Option<usize> {
        let game = self.game.as_ref()?;
        let seat = usize::try_from(game.now.eyes).ok()?;
        (!self.free && !self.ghost_walks() && seat < game.now.seats.len()).then_some(seat)
    }

    /// Whether the view is the ghost's this frame.
    pub fn ghost_walks(&self) -> bool {
        self.ghost.as_ref().is_some_and(|ghost| ghost.walk.active)
    }

    /// Back from the ghost, to a seat's eyes or on to another view.
    fn leave_ghost(&mut self) {
        if let Some(ghost) = &mut self.ghost {
            ghost.walk.keep(false);
        }
    }

    /// Into the ghost (ViewCameras.ToggleGhost), stood where the local seat went out if still on
    /// her, else at the seat watched, looking along the eye's `forward`; or back to the eyes.
    /// With nowhere of her to stand it on, the eye flies free.
    fn toggle_ghost(&mut self, forward: Vec3) {
        if self.ghost_walks() {
            self.leave_ghost();
            return;
        }
        let Some(game) = &self.game else { return };
        let Some(config) = game.now.config.as_ref() else {
            return;
        };
        if !self
            .ghost
            .as_ref()
            .is_some_and(|ghost| Arc::ptr_eq(&ghost.config, config))
        {
            self.ghost = Some(Ghost {
                walk: GhostWalk::new(Arc::clone(config), config.schedule()),
                yaw: 0.0,
                pitch: 0.0,
                config: Arc::clone(config),
            });
        }
        let Some(ghost) = &mut self.ghost else { return };
        let now = &game.now;
        let tried = [game.local_seat, now.eyes];
        let ahead = sim::Vec3::new(forward.x as f64, forward.y as f64, forward.z as f64);
        for seat in tried
            .into_iter()
            .filter_map(|seat| usize::try_from(seat).ok())
        {
            let Some(stood) = now.seats.get(seat) else {
                continue;
            };
            let to_piece = now.pose.of_piece(stood.piece).transform.basis.transposed();
            if ghost
                .walk
                .start(&now.snapshot, stood.feet, stood.piece, to_piece * ahead)
            {
                ghost.yaw = ghost.walk.start_yaw;
                ghost.pitch = ahead
                    .y
                    .clamp(-1.0, 1.0)
                    .asin()
                    .clamp(-match_loop::PITCH_LIMIT, match_loop::PITCH_LIMIT);
                self.free = false;
                return;
            }
        }
        self.free = true;
    }

    /// The ghost walked `dt` seconds on by the keys that walk a seat (a replay's too, which
    /// holds its seats' keys), its look turned by the mouse as the local seat's is. Walked off
    /// her, the eye flies free from where it was.
    pub fn walk_ghost(&mut self, input: &Input, look: applied::Look, keys: &KeyBindings, dt: f64) {
        let Some(game) = &self.game else { return };
        let Some(ghost) = self.ghost.as_mut().filter(|ghost| ghost.walk.active) else {
            return;
        };
        if input.grabbed {
            (ghost.yaw, ghost.pitch) = look.turned(ghost.yaw, ghost.pitch, input.mouse_delta);
        }
        let asked = keys.wish(&|k| match k {
            KeyInput::Key(code) => input.key(code),
            KeyInput::Mouse(button) => input.grabbed && input.mouse(button),
        });
        let yaw = InputFrame::quantize_yaw(ghost.yaw);
        let stick = sim::Vec2::new(asked.stick.0, asked.stick.1).limit_length(1.0);
        let on = ghost.walk.advance(&game.now.snapshot, dt, |tick| {
            InputFrame::new(
                0,
                tick,
                InputFrame::from_screen(stick, yaw),
                asked.buttons,
                yaw,
            )
        });
        if let Some((from, to)) = ghost.walk.turned {
            // Onto another frame of her faces: the look turned with it (LocalInputSource.TurnFace).
            let ahead = sim::Faces::to_frame(to) * match_loop::ahead(from, ghost.yaw);
            ghost.yaw = ahead.z.atan2(ahead.x);
        }
        if !on {
            self.free = true;
        }
    }

    /// Whether Tab may free the eye (or bring it back) this frame (`view::may_fly_free`).
    pub fn may_fly_free(&self) -> bool {
        let Some(game) = &self.game else { return true };
        let local = usize::try_from(game.local_seat)
            .ok()
            .and_then(|seat| game.now.seats.get(seat))
            .map(|me| me.body);
        view::may_fly_free(self.free, local)
    }

    /// The eye, behind the eyes of the seat looked through unless it flies free: the local
    /// seat's look as the mouse has it, another seat's the way it faces. `dt` seconds after
    /// the last frame, for its height's ease (`view::EyeDuck`).
    pub fn follow(&mut self, dt: f64) -> Option<Camera> {
        if let (Some(game), Some(ghost)) = (&self.game, &mut self.ghost) {
            if ghost.walk.active {
                self.duck = view::EyeDuck::default();
                let (yaw, pitch) = (ghost.yaw, ghost.pitch);
                return Some(view::ghost_eye(
                    &game.then,
                    &game.now,
                    &mut ghost.walk,
                    (yaw, pitch),
                    self.alpha,
                ));
            }
        }
        let Some(seat) = self.eyes() else {
            self.duck = view::EyeDuck::default();
            return None;
        };
        let game = self.game.as_ref()?;
        let (yaw, pitch) = self.look_of(game, seat);
        let (room, wanted) = view::eye_heights(&game.then, &game.now, seat);
        let height = self.duck.step(seat, room, wanted, dt);
        Some(view::eye(
            &game.then, &game.now, seat, yaw, pitch, height, self.alpha,
        ))
    }

    /// The yaw and pitch a seat's eyes look along this frame: the local seat's as wished, any
    /// other's its facing.
    fn look_of(&self, game: &Shown, seat: usize) -> (f64, f64) {
        if seat as i32 == game.local_seat {
            let wish = *game.wish();
            (wish.yaw, wish.pitch)
        } else {
            let (from, to) = (game.then.seats[seat].facing, game.now.seats[seat].facing);
            let turn = (to - from + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
                - std::f64::consts::PI;
            (from + turn * self.alpha, -0.1)
        }
    }

    /// The view kick this frame, `dt` seconds after the last, at `strength` (the settings'
    /// view kick): the ticks come since followed for the seat looked through, a tick the
    /// window skipped too. Pitch, yaw and roll in radians; none for the free eye.
    pub fn kick(&mut self, strength: f32, dt: f32) -> Vec3 {
        self.kick.set_strength(strength);
        let seat = self.eyes();
        if let Some(game) = &self.game {
            if game.now.tick != self.kicked {
                let yaw = seat.map_or(0.0, |seat| self.look_of(game, seat).0);
                let seat = seat.map_or(-1, |seat| seat as i32);
                let skipped = game.then.tick != self.kicked && game.then.tick != game.now.tick;
                if skipped {
                    let then = &game.then;
                    self.kick.follow(&then.snapshot, &then.events, seat, yaw);
                }
                self.kick
                    .follow(&game.now.snapshot, &game.now.events, seat, yaw);
                self.kicked = game.now.tick;
            }
        }
        self.kick.advance(dt);
        if seat.is_some() {
            self.kick.offset()
        } else {
            Vec3::ZERO
        }
    }

    /// Once the local seat is out (or for a watcher): Q / E step through the dry seats' eyes,
    /// C lets the eye fly free or brings it back, B walks the ghost or brings the eyes back
    /// (MatchView's spectating keys). `forward` is where the eye looks now, in the world.
    pub fn spectate(&mut self, input: &Input, keys: &KeyBindings, forward: Vec3) {
        let Some(game) = &self.game else { return };
        let me = usize::try_from(game.local_seat)
            .ok()
            .and_then(|seat| game.now.seats.get(seat));
        let out = !me.is_some_and(|me| me.body != sim::player_state::PlayerBody::Out);
        // The match over, or the seat back in it: no ghost (`GhostWalk::keep`).
        let may_walk = out && ViewCameras::may_fly(&game.now.snapshot, game.local_seat, false);
        if !may_walk {
            self.leave_ghost();
        }
        if !out {
            return;
        }
        let pressed = |action: &str| {
            keys.keys_of(action).into_iter().any(|k| match k {
                KeyInput::Key(code) => input.pressed(code),
                KeyInput::Mouse(_) => false,
            })
        };
        let step = i32::from(pressed("spectate_next")) - i32::from(pressed("spectate_previous"));
        let free = pressed("spectate_free");
        let ghost = pressed("spectate_ghost");
        if step != 0 {
            if let Some(game) = &self.game {
                game.wish().cycle += step;
            }
            self.free = false;
            self.leave_ghost();
        }
        if free {
            self.free = !self.free;
            self.leave_ghost();
        } else if ghost && may_walk {
            self.toggle_ghost(forward);
        }
    }

    /// The match dropped: the one being made, and the one ticking.
    pub fn stop(&mut self) {
        self.making = None;
        self.recording = None;
        self.ticking = None;
        self.game = None;
        self.ghost = None;
        self.lit = -1;
        self.kick = ViewKick::default();
        self.kicked = -1;
    }
}

/// How far over the sea the free eye is kept where her hull does not hold the sea off, and
/// how fast it is lifted back there, metres and metres a second (ADR 0100).
pub const OVER_SEA: f32 = 0.4;
pub const LIFT: f32 = 30.0;

/// Where the free eye at `eye` stands after `dt` seconds, kept out of the open sea: within
/// one of her `dry` boxes it is left alone; elsewhere, under `OVER_SEA` over the sea's height
/// there (`sea`), it is lifted toward it.
pub fn over_sea(eye: Vec3, sea: f32, dry: &[DryBox], dt: f32) -> Vec3 {
    let least = sea + OVER_SEA;
    let held = |b: &DryBox| b.to_local.transform_point3(eye).abs().cmple(b.half).all();
    if eye.y >= least || dry.iter().any(held) {
        return eye;
    }
    eye.with_y((eye.y + LIFT * dt.max(0.0)).min(least))
}

/// The free eye flown by the mouse and the keys (WASD, E up, Q down, Shift faster); whether
/// the keys moved it.
pub fn fly(camera: &mut Camera, look: applied::Look, input: &Input, dt: f64) -> bool {
    if input.grabbed {
        (camera.yaw, camera.pitch) = look.flown(camera.yaw, camera.pitch, input.mouse_delta);
    }
    let speed = if input.key(KeyCode::ShiftLeft) {
        40.0
    } else {
        8.0
    } * dt as f32;
    let f = camera.forward();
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
    camera.position += mv * speed;
    mv != Vec3::ZERO
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flown_eye_is_lifted_out_of_the_open_sea_but_not_out_of_her_hull() {
        // Her hull: a box 40 m long, 10 wide, from 4 m under the sea to 2 over, moved 100 m off.
        let hull = DryBox {
            to_local: Mat4::from_translation(-Vec3::new(100.0, -1.0, 0.0)),
            half: Vec3::new(20.0, 3.0, 5.0),
        };
        let sea = 0.3;
        let least = sea + OVER_SEA;

        let over = Vec3::new(0.0, 5.0, 0.0);
        assert_eq!(over_sea(over, sea, &[hull], 0.016), over, "over the sea");
        let within = Vec3::new(95.0, -3.0, 2.0);
        assert_eq!(over_sea(within, sea, &[hull], 0.016), within, "in her hull");

        // Under the open sea: lifted at LIFT, and no higher than OVER_SEA over it.
        let under = Vec3::new(0.0, -6.0, 0.0);
        let lifted = over_sea(under, sea, &[hull], 0.1);
        assert_eq!(lifted, Vec3::new(0.0, -6.0 + LIFT * 0.1, 0.0));
        assert_eq!(over_sea(under, sea, &[hull], 1.0).y, least);
        assert_eq!(over_sea(under, sea, &[], 1.0).y, least, "no hull at all");
        // Beside her hull, as deep as her keel: the sea is not held off there.
        let beside = Vec3::new(95.0, -3.0, 5.5);
        assert_eq!(over_sea(beside, sea, &[hull], 1.0).y, least);
    }
}

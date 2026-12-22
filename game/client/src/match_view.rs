//! The match as the window sees it, ticking on its own thread (ADR 0007).

use crate::applied;
use crate::bindings::{self, KeyBindings, KeyInput};
use crate::dressing::waterline;
use crate::her_frame::Placed;
use crate::match_loop::{self, Between, Shown, Ticking};
use crate::match_start::MatchStart;
use crate::{sinking, view};
use drawing::burst_look;
use drawing::ghost_walk::GhostWalk;
use drawing::head_motion::{Felt, Head, HeadMotion};
use drawing::rumble::Rumble;
use drawing::view_kick::ViewKick;
use glam::{Mat4, Vec3};
use shoal_app::{Input, KeyCode, PadButton};
use shoal_render::{Camera, DryBox};
use sim::brawl_rules::BrawlRules;
use sim::input_frame::InputFrame;
use sim::match_config::MatchConfig;
use sim::ship_layout::ShipLayout;
use sim::snapshot_field::field;
use std::sync::Arc;

/// `GhostWalk`: made at a match's first B and kept, for the copy of her it walks on.
pub struct Ghost {
    pub walk: GhostWalk,
    /// Round her up in the frame it stands in.
    pub yaw: f64,
    pub pitch: f64,
    config: Arc<MatchConfig>,
}

/// The most of its height an eye comes down by its body's motion.
const MOST_LOWERED: f64 = 0.15;

/// `seat` between two ticks, its look at `yaw` in its frame.
fn felt(game: &Shown, seat: usize, yaw: f64, alpha: f64) -> Felt {
    let moving = |seen: &match_loop::Seen| {
        field(&seen.snapshot, "seats")
            .as_records()
            .get(seat)
            .map_or(sim::Vec3::ZERO, |entry| field(entry, "vel").as_vec3())
    };
    let velocity = moving(&game.then).lerp(moving(&game.now), alpha);
    let right = sim::Vec3::new(-yaw.sin(), 0.0, yaw.cos());
    Felt {
        body: game.now.seats[seat].body,
        speed: velocity.x.hypot(velocity.z) as f32,
        aside: velocity.dot(right) as f32,
        falling: -velocity.y as f32,
    }
}

pub struct MatchView {
    pub starting: Option<MatchStart>,
    pub ticking: Option<Ticking>,
    pub game: Option<Shown>,
    /// The tick her lamps were last lit for.
    pub lit: i32,
    /// Milliseconds.
    pub steps: Arc<std::sync::Mutex<Vec<f32>>>,
    pub free: bool,
    /// Flown by the keys, not put by a script: kept out of the open sea (ADR 0100).
    pub flown: bool,
    pub ghost: Option<Ghost>,
    /// Shown, whose eyes, ghost: a change is a cut, starting the renderer's history (ADR 0037).
    pub seen_from: Option<(bool, Option<usize>, bool)>,
    pub alpha: f64,
    /// For the frame times at exit; 0 none yet.
    pub made_on: Arc<std::sync::atomic::AtomicU64>,
    pub latch: bindings::Latch,
    kick: ViewKick,
    rumble: Rumble,
    /// The tick `kick` last followed.
    kicked: i32,
    /// ADR 0079.
    duck: view::EyeDuck,
    /// ADR 0269.
    step: view::StepEase,
    throw: view::ThrowEase,
    head: HeadMotion,
    /// This frame's, as `follow` moved it.
    carried: Head,
}

impl MatchView {
    pub fn new() -> Self {
        MatchView {
            starting: None,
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
            latch: bindings::Latch::default(),
            kick: ViewKick::default(),
            rumble: Rumble::default(),
            kicked: -1,
            duck: view::EyeDuck::default(),
            step: view::StepEase::default(),
            throw: view::ThrowEase::default(),
            head: HeadMotion::default(),
            carried: Head::default(),
        }
    }

    /// Before her match is made, her waterline on the sea's face.
    pub fn ship_matrix(&self, layout: &ShipLayout) -> Mat4 {
        match &self.game {
            Some(game) => {
                let (at, turn) = view::place(&game.then, &game.now, 0, self.alpha);
                view::matrix(at, turn)
            }
            None => Mat4::from_translation(Vec3::new(0.0, -waterline(layout), 0.0)),
        }
    }

    pub fn placed<'a>(
        &'a self,
        layout: &ShipLayout,
        sinking: Option<&'a sinking::SinkingView>,
    ) -> Placed<'a> {
        Placed {
            ship: self.ship_matrix(layout),
            sinking: sinking.map(|view| &view.show),
            game: self.game.as_ref().map(|game| Between {
                then: &game.then,
                now: &game.now,
                alpha: self.alpha,
            }),
            whole: !sinking.is_some_and(|view| view.draws_body()),
        }
    }

    /// LocalInputSource: written every frame, taken by the seat's source at the next tick.
    pub fn wish(
        &mut self,
        input: &Input,
        look: applied::Look,
        (keys, press_to_hold): (&KeyBindings, bool),
        dt: f64,
    ) {
        let detached = self.free || self.ghost_walks();
        if detached || !press_to_hold {
            self.latch = bindings::Latch::default();
        }
        let Some(game) = &self.game else { return };
        let mut wish = game.wish();
        if !detached {
            (wish.yaw, wish.pitch) = look.turned(wish.yaw, wish.pitch, look.counts(input, dt));
        }
        let asked = if detached {
            bindings::Asked::default()
        } else {
            hands(input, keys, look.sticks)
        };
        wish.stick = sim::Vec2::new(asked.stick.0, asked.stick.1);
        wish.buttons = if press_to_hold {
            self.latch.through(asked.buttons)
        } else {
            asked.buttons
        };
    }

    /// None while the eye flies free or the ghost walks: every seat is drawn then.
    pub fn eyes(&self) -> Option<usize> {
        let game = self.game.as_ref()?;
        let seat = usize::try_from(game.now.eyes).ok()?;
        (!self.free && !self.ghost_walks() && seat < game.now.seats.len()).then_some(seat)
    }

    pub fn ghost_walks(&self) -> bool {
        self.ghost.as_ref().is_some_and(|ghost| ghost.walk.active)
    }

    fn leave_ghost(&mut self) {
        if let Some(ghost) = &mut self.ghost {
            ghost.walk.keep(false);
        }
    }

    /// ViewCameras.ToggleGhost: where the local seat went out, else the seat watched.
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

    /// Walked off her, the eye flies free from where it was.
    pub fn walk_ghost(&mut self, input: &Input, look: applied::Look, keys: &KeyBindings, dt: f64) {
        let Some(game) = &self.game else { return };
        let Some(ghost) = self.ghost.as_mut().filter(|ghost| ghost.walk.active) else {
            return;
        };
        (ghost.yaw, ghost.pitch) = look.turned(ghost.yaw, ghost.pitch, look.counts(input, dt));
        let asked = hands(input, keys, look.sticks);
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

    pub fn may_fly_free(&self) -> bool {
        let Some(game) = &self.game else { return true };
        let local = usize::try_from(game.local_seat)
            .ok()
            .and_then(|seat| game.now.seats.get(seat))
            .map(|me| me.body);
        view::may_fly_free(self.free, local)
    }

    /// None while it flies free; `strength` the view kick's setting, over the head's motion.
    pub fn follow(&mut self, dt: f64, strength: f32) -> Option<Camera> {
        self.carried = Head::default();
        if let (Some(game), Some(ghost)) = (&self.game, &mut self.ghost) {
            if ghost.walk.active {
                self.duck = view::EyeDuck::default();
                self.step = view::StepEase::default();
                self.throw = view::ThrowEase::default();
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
            self.step = view::StepEase::default();
            self.throw = view::ThrowEase::default();
            return None;
        };
        let game = self.game.as_ref()?;
        let (yaw, pitch) = self.look_of(game, seat);
        let (room, wanted) = view::eye_heights(&game.then, &game.now, seat);
        let height = self.duck.step(seat, room, wanted, dt);
        let rise = view::step_rise(&game.then, &game.now, seat);
        let at = (seat, game.now.tick);
        // Over it only where nothing is low over the eye; under it down to a step over its feet.
        let over = if room < view::EYE_HEIGHT {
            room - height
        } else {
            f64::INFINITY
        };
        let free = (over, height - game.now.rules.step_height);
        let stepping = self.step.step(at, rise, self.alpha, dt, free);
        let throw = view::throw(&game.then, &game.now, seat);
        let thrown = self.throw.step(at, throw, self.alpha, dt);
        let felt = felt(game, seat, yaw, self.alpha);
        let head = self.head.step(seat, &felt, strength, dt as f32);
        // A crawler's eye is near its floor: lowered by no more than a share of its height.
        let lower = f64::from(head.lower).min(MOST_LOWERED * height);
        let camera = view::eye(
            &game.then,
            &game.now,
            seat,
            yaw,
            pitch,
            height - lower,
            self.alpha,
        );
        let camera = view::raised(camera, &game.then, &game.now, seat, (stepping, self.alpha));
        let camera = view::shifted(camera, &game.then, &game.now, seat, (thrown, self.alpha));
        self.carried = head;
        Some(camera)
    }

    /// Degrees across the lens is wider than the setting's this frame.
    pub fn widened(&self) -> f32 {
        self.carried.widen
    }

    /// The local seat's as wished, any other's its facing.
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

    /// Her rooms' pressure as the eyes feel it; `sent` radians from the look toward starboard.
    pub fn press(&mut self, felt: &burst_look::Felt, sent: f64) {
        self.kick.press(felt, sent);
        self.rumble.press(felt);
    }

    /// Pitch, yaw, roll in radians; follows a tick the window skipped too.
    pub fn kick(&mut self, strength: f32, dt: f32, rules: &BrawlRules) -> Vec3 {
        self.kick.set_strength(strength);
        let seat = self.eyes();
        if let Some(game) = &self.game {
            if game.now.tick != self.kicked {
                let yaw = seat.map_or(0.0, |seat| self.look_of(game, seat).0);
                let own = usize::try_from(game.local_seat)
                    .ok()
                    .filter(|own| seat == Some(*own));
                let seat = seat.map_or(-1, |seat| seat as i32);
                let skipped = game.then.tick != self.kicked && game.then.tick != game.now.tick;
                if skipped {
                    let then = &game.then;
                    self.kick
                        .follow(&then.snapshot, &then.events, seat, yaw, rules);
                    if let Some(own) = own {
                        self.rumble.follow(&then.snapshot, &then.events, own, rules);
                    }
                }
                let now = &game.now;
                self.kick
                    .follow(&now.snapshot, &now.events, seat, yaw, rules);
                match own {
                    Some(own) => self.rumble.follow(&now.snapshot, &now.events, own, rules),
                    None => self.rumble = Rumble::default(),
                }
                self.kicked = game.now.tick;
            }
        }
        self.kick.advance(dt);
        self.rumble.advance(dt);
        if seat.is_some() {
            self.kick.offset() + self.carried.turn
        } else {
            Vec3::ZERO
        }
    }

    /// The played seat's, for a pad's strong motor and its weak one.
    pub fn rumble(&self) -> (f32, f32) {
        self.rumble.motors()
    }

    /// MatchView's spectating keys, once the local seat is out; `forward` in the world.
    pub fn spectate(&mut self, input: &Input, keys: &KeyBindings, forward: Vec3) {
        let Some(game) = &self.game else { return };
        let me = usize::try_from(game.local_seat)
            .ok()
            .and_then(|seat| game.now.seats.get(seat));
        let out = !me.is_some_and(|me| me.body != sim::player_state::PlayerBody::Out);
        // The match over, or the seat back in it: no ghost (`GhostWalk::keep`).
        let may_walk = out && drawing::ghost_walk::may_walk(&game.now.snapshot, game.local_seat);
        if !may_walk {
            self.leave_ghost();
        }
        if !out {
            return;
        }
        let pressed = |action: &str| {
            let key = keys.keys_of(action).into_iter().any(|k| match k {
                KeyInput::Key(code) => input.pressed(code),
                KeyInput::Mouse(_) => false,
            });
            key || (input.grabbed && keys.pad.pressed(&input.pad, action))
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

    pub fn stop(&mut self) {
        self.starting = None;
        self.ticking = None;
        self.game = None;
        self.ghost = None;
        self.lit = -1;
        self.latch = bindings::Latch::default();
        self.kick = ViewKick::default();
        self.rumble = Rumble::default();
        self.kicked = -1;
    }
}

/// Metres, and metres a second lifted back, where her hull does not hold the sea off (ADR 0100).
pub const OVER_SEA: f32 = 0.4;
pub const LIFT: f32 = 30.0;

/// Within one of her `dry` boxes the eye is left alone.
pub fn over_sea(eye: Vec3, sea: f32, dry: &[DryBox], dt: f32) -> Vec3 {
    let least = sea + OVER_SEA;
    let held = |b: &DryBox| b.to_local.transform_point3(eye).abs().cmple(b.half).all();
    if eye.y >= least || dry.iter().any(held) {
        return eye;
    }
    eye.with_y((eye.y + LIFT * dt.max(0.0)).min(least))
}

/// The mouse's buttons and the pad are the menus' while the pointer is free.
fn hands(input: &Input, keys: &KeyBindings, sticks: applied::Sticks) -> bindings::Asked {
    let asked = keys.wish(&|k| match k {
        KeyInput::Key(code) => input.key(code),
        KeyInput::Mouse(button) => input.grabbed && input.mouse(button),
    });
    if input.grabbed {
        keys.pad.join(asked, &input.pad, sticks.walk(&input.pad))
    } else {
        asked
    }
}

/// WASD, E up, Q down, Shift faster; a pad's left stick, RT up, LT down, LB faster.
pub fn fly(camera: &mut Camera, look: applied::Look, input: &Input, dt: f64) -> bool {
    (camera.yaw, camera.pitch) = look.flown(camera.yaw, camera.pitch, look.counts(input, dt));
    let held = |b| input.grabbed && input.pad.held(b);
    let speed = if input.key(KeyCode::ShiftLeft) || held(PadButton::LeftShoulder) {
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
    if input.grabbed {
        let (x, y) = look.sticks.walk(&input.pad);
        mv += right * x as f32 - f * y as f32;
    }
    if held(PadButton::RightTrigger) {
        mv += Vec3::Y;
    }
    if held(PadButton::LeftTrigger) {
        mv -= Vec3::Y;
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

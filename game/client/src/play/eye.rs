//! The eye of the window: a seat's, the opening's, flown free, and the water over it.

use super::Play;
use crate::bindings::KeyBindings;
use crate::dressing::outside_camera;
use crate::hears::{self, Hears};
use crate::seen::Seen;
use crate::{applied, match_view, menu_view, opening, sinking, wet_eye};
use glam::{Mat4, Vec3};
use shell::GameSettings;
use shoal_app::{Ctx, Input, KeyCode, PadButton};
use shoal_render::{Camera, Renderer};
use sim::ticks::Ticks;

/// Metres either side of the eye its water's lean is taken over.
const LEANS_OVER: f32 = 0.1;
/// Metres its faces there may differ: more is the flooded deck's over the room, not a slope.
const SAME_WATER: f32 = 0.3;

/// Lines of a wheel a second, a pad's button held.
const PAD_ZOOM: f32 = 12.0;

impl Play {
    /// A seat's, a film's or flown, its lens and what kicks it; the menu's with no match shown.
    pub(super) fn place_eye(&mut self, ctx: &mut Ctx, input: &Input, dt: f64) {
        let (w, h) = ctx.renderer.size();
        let aspect = w as f32 / h.max(1) as f32;
        self.follow(dt);
        self.fit_lens(aspect);
        self.kick(dt as f32);
        // Felt only with the pad in hand and the match under it, not a menu.
        if input.on_pad && input.grabbed {
            let share = self.flow.as_ref().map_or(1.0, |f| f.settings().vibration);
            let (strong, weak) = self.view.rumble();
            ctx.rumble(strong * share, weak * share);
        }
        if self.view.game.is_none() {
            // Drifting about the ship it offers.
            self.camera = menu_view::camera(
                &self.config.ship,
                self.ship_matrix(),
                ctx.time as f32,
                self.camera.fov_y,
                aspect,
            );
        }
    }

    pub fn view_kick(&self) -> f32 {
        self.flow.as_ref().map_or(1.0, |f| f.settings().view_kick)
    }

    pub fn follow(&mut self, dt: f64) {
        let Some(camera) = self.view.follow(dt, self.view_kick()) else {
            self.opening = None;
            return;
        };
        let Some(share) = self.opening_share() else {
            self.opening = None;
            self.camera = camera;
            return;
        };
        let back = self.opening_back(&camera);
        let (from, _) = *self
            .opening
            .get_or_insert_with(|| (opening::start(&camera, back), 0.0));
        self.camera = opening::between(&from, &camera, share);
        let apart = self.camera.position.distance(camera.position);
        self.opening = Some((from, apart));
    }

    /// How far in the opening's eye is (ADR 0194): a played seat's own eyes, the view kick not off.
    fn opening_share(&self) -> Option<f32> {
        let game = self.view.game.as_ref()?;
        let own = game.local_seat >= 0 && game.now.eyes == game.local_seat;
        if !own || self.view.ghost_walks() || self.view_kick() <= 0.0 {
            return None;
        }
        let ticks =
            f64::from(game.then.tick) + self.view.alpha * f64::from(game.now.tick - game.then.tick);
        opening::share(
            ticks * Ticks::SECONDS_PER_TICK,
            f64::from(self.config.countdown_ticks) * Ticks::SECONDS_PER_TICK,
        )
    }

    /// Metres back the opening starts: a share of how far off her whole length is seen from.
    fn opening_back(&self, seat: &Camera) -> f32 {
        let whole = outside_camera(&self.config.ship).position;
        (whole.distance(seat.position) * 0.3).clamp(10.0, 40.0)
    }

    /// The lens the settings ask, unless a script put another on; `aspect` the window's.
    pub fn fit_lens(&mut self, aspect: f32) {
        let across = self
            .flow
            .as_ref()
            .map_or_else(|| GameSettings::default().fov_deg, |f| f.settings().fov_deg);
        self.camera.fov_y = self
            .dev
            .lens
            .or(self.photo.lens())
            .unwrap_or_else(|| applied::fov_y(across + self.view.widened(), aspect));
    }

    /// Her rooms' pressure in the eyes' own bones and on their lens (ADR 0322).
    fn press(&mut self) {
        let at = self
            .view
            .placed(&self.config.ship, self.her.sinking.as_ref());
        let felt = self.feeling.felt(&at, self.camera.position);
        if self.view.eyes().is_none() {
            return;
        }
        let forward = self.camera.forward();
        let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
        let sent = felt.way.dot(right).atan2(felt.way.dot(forward));
        self.view.press(&felt, f64::from(sent));
        self.wet_eye.splash(felt.drenched);
    }

    fn kick(&mut self, dt: f32) {
        self.press();
        let strength = self.view_kick();
        let offset = self.view.kick(strength, dt, &self.config.rules);
        self.camera.roll = offset.z;
        if offset == Vec3::ZERO {
            return;
        }
        let forward = self.camera.forward();
        let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
        let eye = drawing::eye::Eye {
            forward,
            up: right.cross(forward),
        };
        (self.camera.yaw, self.camera.pitch) = eye.kicked(offset).yaw_pitch();
    }

    /// The water over the eye, and what it leaves on the lens; `cut` to another eye's view.
    pub(super) fn wet_eye(&mut self, r: &mut Renderer, seconds: f32, cut: bool) {
        let over = self.water_over_eye(r).unwrap_or(wet_eye::Over::None);
        self.wet_eye.step(over.metres(), seconds, cut);
        if let Some(people) = &self.her.people {
            self.wet_eye.splash(people.splashed());
        }
        r.lens_wet = self.wet_eye.lens();
        let foul = self.eye_in_foul().unwrap_or(false);
        let mut water = wet_eye::immersion(over, self.camera.position.y, foul);
        if let Some(water) = &mut water {
            let (murk, silt) = self.film_water();
            water.absorb *= murk;
            water.silt = silt;
        }
        r.set_immersion(water);
    }

    /// The piece of her the eye and the ears are on.
    pub(super) fn eye_piece(&self) -> i32 {
        if self.intro.is_some() {
            self.film_piece()
        } else {
            self.view.piece_under(self.camera.position)
        }
    }

    /// Metres it may go from its seat's head before a wall or a deck of hers, 0.3 kept off it.
    fn room_behind(&self, way: Vec3, most: f32) -> f32 {
        const STEP: f32 = 0.1;
        const OFF: f32 = 0.3;
        let Some(((now, piece, to_ship), people)) = self.eye_aboard().zip(self.her.people.as_ref())
        else {
            return most;
        };
        let held = |at: Vec3| drawing::axes::to_sim(to_ship.transform_point3(at));
        let from = self.camera.position;
        let clear =
            |metres: f32| people.in_the_clear(now, piece, held(from), held(from + way * metres));
        let steps = (most / STEP).round() as i32;
        let gone = (1..=steps)
            .map(|step| step as f32 * STEP)
            .take_while(|metres| clear(metres + OFF));
        gone.last().unwrap_or(0.0)
    }

    /// The piece of her the eye is on, and the world in that piece's space.
    fn eye_aboard(&self) -> Option<(&Seen, i32, Mat4)> {
        let game = self.view.game.as_ref()?;
        let piece = self.eye_piece();
        let (at, turn) = crate::view::place(&game.then, &game.now, piece, self.view.alpha);
        let to_ship = crate::view::matrix(at, turn).inverse();
        Some((&game.now, piece, to_ship))
    }

    fn eye_in_foul(&self) -> Option<bool> {
        let (now, piece, to_ship) = self.eye_aboard()?;
        let held = drawing::axes::to_sim(to_ship.transform_point3(self.camera.position));
        let kind = now.pose.of_piece(piece).kind_at(held)?;
        Some(drawing::inner_water::fouled(kind))
    }

    /// Metres: as drawn on the decks near it, else as the sim holds it, else the sea's.
    fn water_over_eye(&self, r: &Renderer) -> Option<wet_eye::Over> {
        let (now, piece, to_ship) = self.eye_aboard()?;
        let eye = self.camera.position;
        let pose = now.pose.of_piece(piece);
        let held = drawing::axes::to_sim(to_ship.transform_point3(eye));
        let in_room = pose.water_over(held);
        // Her floors as drawn reach past her plating where she narrows: out there is the sea.
        let aboard = in_room.is_some() || self.eye_in_hull();
        let drawn = self.her.sinking.as_ref().filter(|_| aboard);
        let over_at = |aside: Vec3| {
            drawn.and_then(|view| view.water_over(piece, to_ship.transform_point3(eye + aside)))
        };
        if let Some(over) = over_at(Vec3::ZERO) {
            let same = |aside: &f32| (aside - over).abs() < SAME_WATER;
            let beside = |way: Vec3| over_at(way * LEANS_OVER).filter(same);
            let lean = |way: Vec3| match (beside(way), beside(-way)) {
                (Some(ahead), Some(behind)) => {
                    ((ahead - behind) / (2.0 * LEANS_OVER)).clamp(-1.0, 1.0)
                }
                _ => 0.0,
            };
            let lean = glam::Vec2::new(lean(Vec3::X), lean(Vec3::Z));
            return Some(wet_eye::Over::Room(over, lean));
        }
        if let Some(over) = in_room {
            return Some(wet_eye::Over::Room(over as f32, glam::Vec2::ZERO));
        }
        let sea = r.ocean.as_ref()?;
        let face = sinking::swell_of(sea).height(glam::Vec2::new(eye.x, eye.z), r.time);
        Some(wet_eye::Over::Sea(face - eye.y, sea.sea_level))
    }

    /// The bonuses as her sinking drew them (ADR 0112).
    pub fn finder_seen(&self) -> Option<crate::finder::FinderSeen> {
        let game = self.view.game.as_ref()?;
        let drawn = self
            .her
            .sinking
            .as_ref()
            .map_or(&[][..], |view| &view.show.scene.frame.bonuses[..]);
        crate::finder::seen(game, self.view.alpha, self.view.eyes(), drawn, &self.camera)
    }

    pub(super) fn steer(
        &mut self,
        ctx: &mut Ctx,
        input: &Input,
        dt: f64,
        was_free: bool,
        placed: bool,
    ) {
        let nudge = self.dev_keys(ctx, input);
        let game = self.view.game.is_some();
        let hears = Hears::of(self.flow.as_ref());
        let framing = hears == Hears::Photo;
        self.look_round(ctx, input, hears);
        if let Some(free) = self
            .photo
            .turned(framing, self.view.free, self.camera.fov_y)
        {
            self.view.free = free;
        }
        if framing {
            let held = |button| f32::from(u8::from(input.pad.held(button)));
            let closer = held(PadButton::DpadUp) - held(PadButton::DpadDown);
            self.photo
                .zoom(input.scroll + closer * PAD_ZOOM * dt as f32);
        }
        let (flight, input) = (hears.flight(input), &hears.seat(input));
        if (input.pressed(KeyCode::Tab) && self.view.may_fly_free() && !framing) || !game {
            // Out of the ghost too: Tab frees the eye from it (`MatchView::spectate`'s C).
            self.view.free = !self.view.free || !game;
            if let Some(ghost) = &mut self.view.ghost {
                ghost.walk.keep(false);
            }
        }
        let look = self.look();
        let games = KeyBindings::new();
        let keys = self.flow.as_ref().map_or(&games, |f| f.bindings());
        if self.keys_drive() {
            let press_to_hold = self
                .flow
                .as_ref()
                .is_some_and(|f| f.settings().press_to_hold);
            self.view.wish(input, look, (keys, press_to_hold), dt);
        }
        self.view.spectate(input, keys, &self.camera);
        self.view.walk_ghost(input, look, keys, dt);
        if self.view.free && !was_free && game && !placed {
            // Out of a seat's eyes: stepped back from its head, now drawn, over its shoulder.
            let back = Vec3::Y * 0.3 - self.camera.forward() * 2.5;
            let way = back.normalize();
            self.camera.position += way * self.room_behind(way, back.length());
        }
        if placed || !self.view.free {
            self.view.flown = false;
        }
        let mut by_hand = placed;
        if self.view.free {
            let follows = self.view.follows() && !framing;
            let flown = match_view::fly(&mut self.camera, look, &flight, dt, (keys, follows));
            self.view.flown |= flown;
            by_hand |= flown;
        }
        let eye = self.camera.position;
        self.camera.position = self.view.trailed(eye, by_hand, dt as f32);
        if let Some(game) = &self.view.game {
            let mut wish = game.wish();
            wish.free = self.view.free;
            wish.following = self.view.follows();
            wish.ghost = self.view.ghost_walks();
            wish.no_floor = self.view.free && self.view.no_floor;
        }
        if self.view.flown && game {
            self.keep_over_sea(ctx.renderer, self.counted.drawn(ctx.time), dt as f32);
        }
        self.light_sky(nudge * 10.0 * dt as f32);
    }

    /// Over a replay the pointer is its plate's: the mouse turns the look while a button is held.
    fn look_round(&mut self, ctx: &mut Ctx, input: &Input, hears: Hears) {
        let looks = hears == Hears::Replay && self.view.detached() && input.mouse(hears::LOOKS);
        if looks != self.looking {
            self.looking = looks;
            ctx.grab_cursor(self.grabs());
        }
    }

    /// Over the open sea's waves, but free within her hull (ADR 0100).
    fn keep_over_sea(&mut self, r: &Renderer, time: f32, dt: f32) {
        let Some(ocean) = &r.ocean else {
            return;
        };
        let eye = self.camera.position;
        let sea = ocean.height_at(glam::Vec2::new(eye.x, eye.z), time);
        self.camera.position = match_view::over_sea(eye, sea, self.eye_in_hull(), dt);
    }

    fn eye_in_hull(&self) -> bool {
        let at = self
            .view
            .placed(&self.config.ship, self.her.sinking.as_ref());
        self.her.worn.in_hull(&at, self.camera.position)
    }
}

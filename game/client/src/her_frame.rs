//! Her frame as one plain value (ADR 0133): made by `Dressing::frame`, written by `apply`.

use crate::match_loop::Between;
use crate::{her_lights, sinking, swinging};
use drawing::burst_look::Bursting;
use glam::{Mat4, Vec3};
use shoal_jobs::JobPool;
use shoal_render::{Camera, DrawItem, DryBox, HullAfloat, Lighting, LocalLight, Mirror, Renderer};

/// Where she is this frame; before a match, her whole on her waterline.
#[derive(Clone, Copy)]
pub struct Placed<'a> {
    pub ship: Mat4,
    pub sinking: Option<&'a sinking::SinkingShow>,
    pub game: Option<Between<'a>>,
    /// Her body drawn whole: her sinking draws none of its pieces yet.
    pub whole: bool,
}

impl<'a> Placed<'a> {
    /// The piece `x` along her lies on.
    pub fn piece(&self, x: f32) -> Mat4 {
        match (self.sinking, self.game) {
            (Some(show), Some(game)) => show.matrix_along(game.then, game.now, game.alpha, x),
            _ => self.ship,
        }
    }

    /// The piece the eye is on, else nearest: parted, her whole's place is none of theirs.
    pub fn aboard(&self, eye: Vec3) -> Mat4 {
        match (self.sinking, self.game) {
            (Some(show), Some(game)) => show.matrix_about(game.then, game.now, game.alpha, eye),
            _ => self.ship,
        }
    }

    /// Her rooms' bursts, at the time drawn.
    pub fn bursting(&self) -> Bursting<'a> {
        let (Some(show), Some(game)) = (self.sinking, self.game) else {
            return Bursting::default();
        };
        let tick = game.then.tick as f64 + game.alpha * (game.now.tick - game.then.tick) as f64;
        Bursting {
            looks: show.scene.plan().map_or(&[], |plan| &plan.bursts),
            seconds: tick * sim::ticks::Ticks::SECONDS_PER_TICK,
        }
    }

    /// As what swings aboard feels her, her pieces at the time drawn.
    pub fn rolling(&self, eye: Vec3) -> swinging::Rolling<'a> {
        let ship = self.aboard(eye);
        match (self.sinking, self.game) {
            (Some(show), Some(game)) => {
                let (then, now) = (game.then, game.now);
                let count = show.piece_count();
                let at_tick: Vec<Mat4> = (0..count as i32)
                    .map(|piece| sinking::scene::piece_matrix(now, now, piece, 1.0))
                    .collect();
                let seconds = |tick: f64| tick * sim::ticks::Ticks::SECONDS_PER_TICK;
                let pieces: Vec<Mat4> = (0..count as i32)
                    .map(|piece| sinking::scene::piece_matrix(then, now, piece, game.alpha))
                    .collect();
                let tick = then.tick as f64 + game.alpha * (now.tick - then.tick) as f64;
                swinging::Rolling {
                    told: Some((now.tick, seconds(now.tick as f64), at_tick)),
                    seconds: Some(seconds(tick)),
                    ship,
                    pieces,
                    piece_of: Box::new(move |x| show.piece_along(now, x).max(0) as usize),
                    eye,
                }
            }
            _ => swinging::Rolling {
                told: None,
                seconds: None,
                ship,
                pieces: vec![ship],
                piece_of: Box::new(|_| 0),
                eye,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Moment {
    /// The window's, `dt` seconds after its last.
    Window(f32),
    /// A shot's: the eye's fill faded in whole and lit after her sinking's lights (ADR 0126).
    #[cfg_attr(
        not(any(test, feature = "dev")),
        expect(dead_code, reason = "only `--shot` takes a still")
    )]
    Still,
}

impl Moment {
    /// Seconds the eye's fill fades by.
    pub fn fade(self) -> f32 {
        match self {
            Moment::Window(dt) => dt,
            Moment::Still => drawing::eye_fill::FADE,
        }
    }
}

/// What her frame is asked for, besides where she is.
pub struct Asked<'a> {
    pub camera: &'a Camera,
    /// Degrees.
    pub sun: f32,
    /// `drawing::dusk::mains`.
    pub mains: f32,
    pub failing: &'a [her_lights::Failing],
    pub night: bool,
    /// Her panes, ports, deck lights and glow: a shot's only with `--time`, so the looks' stand.
    pub lit: bool,
    pub moment: Moment,
    /// Her fittings placed on its threads (ADR 0044).
    pub pool: Option<&'a JobPool>,
}

/// A frame of her drawing: her items in the order drawn, her lights, the sea held off her.
pub struct HerFrame {
    pub items: Vec<DrawItem>,
    pub lit: her_lights::Lit,
    pub dry: Vec<DryBox>,
    /// ADR 0048.
    pub afloat: Option<HullAfloat>,
    /// The glass the eye stands before (ADR 0189).
    pub mirrors: Vec<Mirror>,
    pub moment: Moment,
}

impl HerFrame {
    /// Hers with `beside` (her sinking's), the eye's fill where her moment lights it.
    pub fn lights(&self, beside: &[LocalLight]) -> Vec<LocalLight> {
        let mut lights = Vec::with_capacity(self.lit.lights.len() + beside.len() + 1);
        lights.extend_from_slice(&self.lit.lights);
        match self.moment {
            Moment::Window(_) => {
                lights.extend(self.lit.eye_fill);
                lights.extend_from_slice(beside);
            }
            Moment::Still => {
                lights.extend_from_slice(beside);
                lights.extend(self.lit.eye_fill);
            }
        }
        lights
    }
}

/// The edge, in one order: her glows and rooms, the sea held off her, every local light.
pub fn apply(r: &mut Renderer, frame: &HerFrame, beside: &[LocalLight], light: &mut Lighting) {
    her_lights::apply(r, &frame.lit, light);
    r.set_dry_boxes(&frame.dry);
    r.set_hull_afloat(frame.afloat.clone());
    r.set_mirrors(&frame.mirrors);
    r.set_lights(&frame.lights(beside));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dressing::Dressing;
    use crate::her_lights::{ids, tests::lights_of};
    use crate::match_loop::Seen;
    use crate::sinking::tests::{config, first_tick, seen};
    use crate::sinking::SinkingShow;
    use shoal_render::{LightKind, MaterialHandle, MeshHandle, LAYER_INSIDE, LAYER_OPEN_AIR};
    use sim::match_config::MatchConfig;
    use sim::sim_event::EventKind;
    use sim::ticks::Ticks;
    use std::sync::Arc;

    fn material(n: u32) -> MaterialHandle {
        MaterialHandle::placeholder(n)
    }

    /// Her body in material 1, a fitting every 5 m along her in 2; her lights `her_lights`' own.
    fn dressed(config: &MatchConfig, lit: bool) -> Dressing {
        let body = [LAYER_OPEN_AIR, LAYER_INSIDE, LAYER_OPEN_AIR]
            .iter()
            .enumerate()
            .map(|(k, &layers)| {
                DrawItem::new(
                    MeshHandle::placeholder(k as u32),
                    material(1),
                    Mat4::IDENTITY,
                )
                .with_layers(layers)
            })
            .collect();
        let fittings = (-20..20)
            .map(|k| {
                let place = Mat4::from_translation(Vec3::new(k as f32 * 5.0, 2.0, 0.0));
                DrawItem::new(MeshHandle::placeholder(10), material(2), place)
                    .with_layers(LAYER_INSIDE)
            })
            .collect();
        let fittings =
            crate::far::FarFittings::new(fittings, |item| (item.transform.w_axis.truncate(), 0.5));
        let lights = lit.then(|| lights_of(config));
        Dressing::unsewn(config, body, fittings, lights)
    }

    fn placed<'a>(
        config: &MatchConfig,
        sinking: Option<&'a SinkingShow>,
        game: Option<Between<'a>>,
        whole: bool,
    ) -> Placed<'a> {
        let ship = match game {
            Some(game) => {
                let (at, turn) = crate::view::place(game.then, game.now, 0, game.alpha);
                crate::view::matrix(at, turn)
            }
            None => Mat4::from_translation(Vec3::Y * -crate::dressing::waterline(&config.ship)),
        };
        Placed {
            ship,
            sinking,
            game,
            whole,
        }
    }

    fn still(seen: &Seen) -> Between<'_> {
        Between {
            then: seen,
            now: seen,
            alpha: 0.0,
        }
    }

    /// In her first room at night, her mains on.
    fn asked<'a>(camera: &'a Camera, moment: Moment, pool: Option<&'a JobPool>) -> Asked<'a> {
        Asked {
            camera,
            sun: -20.0,
            mains: 1.0,
            failing: &[],
            night: true,
            lit: true,
            moment,
            pool,
        }
    }

    fn room_eye(config: &MatchConfig, at: &Placed) -> Camera {
        crate::dressing::room_camera(&config.ship, "", at.ship)
    }

    #[test]
    fn her_body_is_drawn_whole_only_while_her_sinking_draws_none_of_it() {
        let config = bots::config("tug", 1, 4);
        let mut her = dressed(&config, false);
        for whole in [true, false] {
            let at = placed(&config, None, None, whole);
            let camera = room_eye(&config, &at);
            let frame = her.frame(&at, &asked(&camera, Moment::Still, None), Vec::new());
            let body: Vec<&DrawItem> = frame
                .items
                .iter()
                .filter(|i| i.material == material(1))
                .collect();
            assert_eq!(body.len(), if whole { 3 } else { 0 });
            for item in body {
                assert_eq!(item.transform, at.ship);
                assert_eq!(item.wet, crate::sinking::water::sea_wet(item.layers));
            }
            assert!(
                frame.items.iter().any(|i| i.material == material(2)),
                "her fittings"
            );
        }
    }

    #[test]
    fn her_frames_lights_are_those_her_lights_give() {
        let config = config("freighter", 1656700529, true);
        let schedule = config.schedule();
        let mut her = dressed(&config, true);
        let mut alone = lights_of(&config);
        let mut lamps = 0;
        for seen in [None, Some(seen(&schedule, 0))] {
            let game = seen.as_ref().map(still);
            let at = placed(&config, None, game, true);
            let camera = room_eye(&config, &at);
            for _ in 0..4 {
                let frame = her.frame(&at, &asked(&camera, Moment::Window(0.1), None), Vec::new());
                let rolling = at.rolling(camera.position);
                let now = her_lights::Now {
                    mirrored: &[],
                    ship: at.ship,
                    piece: &|x| at.piece(x),
                    rolling: &rolling,
                    pose: game.map(|game| &*game.now.pose),
                    camera: &camera,
                    sun: -20.0,
                    mains: 1.0,
                    failing: &[],
                    night: true,
                    lit: true,
                    fade: 0.1,
                    bursting: at.bursting(),
                };
                let mut items = Vec::new();
                let lit = alone.frame(&now, &mut items);
                assert_eq!(format!("{:?}", frame.lit), format!("{:?}", lit));
                lamps += lit.lights.len();
                let hers = format!("{items:?}");
                let start = 3 + frame
                    .items
                    .iter()
                    .filter(|i| i.material == material(2))
                    .count();
                let drawn = &frame.items[start..start + items.len()];
                assert_eq!(
                    format!("{drawn:?}"),
                    hers,
                    "her lights' items after her fittings"
                );
            }
        }
        assert!(lamps > 0, "her lamps round the eye");
    }

    #[test]
    fn no_hull_afloat_once_she_has_parted() {
        let config = config("freighter", 1656700529, true);
        let schedule = config.schedule();
        let parted = first_tick(&schedule, EventKind::HullParted);
        let apart = (parted..parted + 4 * Ticks::RATE)
            .find(|&tick| !drawing::sinking_fx::whole(&schedule.pose_at(tick)))
            .expect("she parts");
        let show = SinkingShow::new(&config, None);
        let mut her = dressed(&config, false);
        let mut afloat = |seen: Option<&Seen>| {
            let at = placed(&config, Some(&show), seen.map(still), true);
            let camera = Camera::default();
            her.frame(&at, &asked(&camera, Moment::Still, None), Vec::new())
                .afloat
        };
        assert!(afloat(None).is_some(), "on her waterline before a match");
        let whole = seen(&schedule, parted - Ticks::RATE);
        assert!(afloat(Some(&whole)).is_some(), "whole");
        assert!(afloat(Some(&seen(&schedule, apart))).is_none(), "parted");
    }

    /// Her sinking as the window opens it at `tick`: its plan published by that tick, not taken in.
    fn opened_at(config: &Arc<MatchConfig>, tick: i32) -> (SinkingShow, Seen) {
        let schedule = config.schedule();
        let show = SinkingShow::new(config, None);
        let (then, now) = (seen(&schedule, tick - 1), seen(&schedule, tick));
        show.ticker()
            .on_tick(&then, &now, &schedule.events_at(tick));
        (show, now)
    }

    #[test]
    fn her_first_frame_sees_her_sinkings_plan_once_it_is_taken_in() {
        let config = config("freighter", 1656700529, true);
        let schedule = config.schedule();
        let parted = first_tick(&schedule, EventKind::HullParted);
        let apart = (parted..parted + 4 * Ticks::RATE)
            .find(|&tick| !drawing::sinking_fx::whole(&schedule.pose_at(tick)))
            .expect("she parts");
        let mut her = dressed(&config, false);
        let camera = Camera::default();
        let mut frame = |show: &SinkingShow, seen: &Seen| {
            let at = placed(&config, Some(show), Some(still(seen)), true);
            her.frame(&at, &asked(&camera, Moment::Still, None), Vec::new())
        };

        let (mut show, now) = opened_at(&config, apart);
        let whole_ship = frame(&show, &now).dry;
        assert!(show.take_plan().is_some(), "published by her first tick");
        assert!(show.take_plan().is_none(), "taken in once");
        let pieces = frame(&show, &now).dry;
        let cut =
            crate::dry::DryHull::of(&config.ship).holds(|x| show.matrix_along(&now, &now, 0.0, x));
        assert_eq!(pieces, cut, "cut from the pieces she stands in");
        assert_ne!(pieces, whole_ship, "not from her whole ship");

        let (mut show, now) = opened_at(&config, parted - 10 * Ticks::RATE);
        let past = |frame: HerFrame| frame.afloat.expect("whole").past.len();
        assert_eq!(past(frame(&show, &now)), 0, "no track before her plan");
        show.take_plan();
        assert!(past(frame(&show, &now)) > 0, "her track, her first frame");
    }

    #[test]
    fn an_eye_on_a_piece_of_her_is_aboard_that_piece() {
        let config = config("freighter", 1656700529, true);
        let schedule = config.schedule();
        let parted = first_tick(&schedule, EventKind::HullParted);
        let (mut show, now) = opened_at(&config, parted + 60 * Ticks::RATE);
        show.take_plan();
        let at = placed(&config, Some(&show), Some(still(&now)), false);
        let standing = crate::sinking::scene::standing(&now);
        assert!(standing.len() > 1, "she has parted");
        let mut left = 0;
        for piece in standing {
            let span = schedule.span_of(piece);
            let on = crate::sinking::scene::piece_matrix(&now, &now, piece, 0.0);
            left += usize::from(on != at.ship);
            let eye = on.transform_point3(Vec3::new(((span.x + span.y) * 0.5) as f32, 2.0, 1.0));
            assert_eq!(at.aboard(eye), on, "an eye on piece {piece}");
        }
        assert!(left > 0, "a piece has left her whole's place");
        let whole = placed(&config, None, None, true);
        assert_eq!(whole.aboard(Vec3::new(500.0, 0.0, 0.0)), whole.ship);
    }

    #[test]
    fn the_window_and_a_still_make_the_same_frame_of_her() {
        let config = config("freighter", 1656700529, true);
        let schedule = config.schedule();
        let seen = seen(&schedule, 0);
        let show = SinkingShow::new(&config, None);
        let at = placed(&config, Some(&show), Some(still(&seen)), true);
        let camera = room_eye(&config, &at);
        let pool = JobPool::new(2);
        let mut window = dressed(&config, true);
        let mut shot = dressed(&config, true);
        let fade = drawing::eye_fill::FADE;
        let a = window.frame(
            &at,
            &asked(&camera, Moment::Window(fade), Some(&pool)),
            Vec::new(),
        );
        let b = shot.frame(&at, &asked(&camera, Moment::Still, None), Vec::new());
        assert_eq!(format!("{:?}", a.items), format!("{:?}", b.items));
        assert_eq!(format!("{:?}", a.lit), format!("{:?}", b.lit));
        assert_eq!(a.dry, b.dry);
        assert!(!a.dry.is_empty(), "her hull held dry");
        assert_eq!(a.afloat, b.afloat);
    }

    #[test]
    fn the_window_lights_her_eye_fill_before_her_sinkings_lights_a_still_after() {
        let light = |id: u64| LocalLight {
            id,
            kind: LightKind::Point,
            position: Vec3::ZERO,
            direction: Vec3::NEG_Y,
            color: Vec3::ONE,
            intensity: 1.0,
            range: 1.0,
            radius: 0.1,
            shadow: None,
            layers: LAYER_INSIDE,
            bounces: true,
        };
        let lit = |moment| HerFrame {
            items: Vec::new(),
            lit: her_lights::Lit {
                lights: vec![light(ids::LAMPS.start)],
                eye_fill: Some(light(ids::eye_fill())),
                ..her_lights::Lit::default()
            },
            dry: Vec::new(),
            afloat: None,
            mirrors: Vec::new(),
            moment,
        };
        let beside = [light(ids::FIRES.start)];
        let order =
            |frame: HerFrame| -> Vec<u64> { frame.lights(&beside).iter().map(|l| l.id).collect() };
        let (lamp, fill, fire) = (ids::LAMPS.start, ids::eye_fill(), ids::FIRES.start);
        assert_eq!(order(lit(Moment::Window(0.1))), [lamp, fill, fire]);
        assert_eq!(order(lit(Moment::Still)), [lamp, fire, fill]);
    }
}

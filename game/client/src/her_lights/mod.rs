//! Her lights as one (ADR 0126): her frame's lights, glass and glows as plain values.

mod daylight;
mod deck;
mod glow;
mod hanging;
pub mod ids;
mod lamps;
mod panes;
mod ports;
mod stirred;

use crate::seen::Between;
pub use deck::{DeckLamps, DeckLooks};
pub use glow::Glow;
pub use hanging::Hanging;
pub use panes::Panes;
pub use ports::Ports;

use crate::kit::{KitGpu, ModelKit};
use crate::swinging::Rolling;
use daylight::Daylight;
use drawing::burst_look::Bursting;
use drawing::deck_light_places::{self, Light};
use drawing::eye_fill::EyeFill;
use drawing::fittings::Pane;
use drawing::grand_stair::Flame;
use drawing::hall_suites::HallLamp;
use glam::{Mat4, Vec3};
use glow::GlowLine;
use lamps::Lamps;
use shoal_render::{
    lumens_to_candela, Aperture, Camera, DrawItem, LightKind, Lighting, LocalLight, MaterialHandle,
    Renderer, RoomLight, LAYER_INSIDE,
};
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sinking::ship_power::Power;
use std::sync::Arc;

/// Made off the window: her lamps planned, the day let into her rooms, her glow's line.
pub struct Planned {
    lamps: Lamps,
    daylight: Daylight,
    glow: Option<GlowLine>,
    on_deck: Vec<Light>,
}

impl Planned {
    pub fn of(layout: &Arc<ShipLayout>, railing_height: f64, panes: Vec<Pane>) -> Planned {
        let t = shoal_os::time::Instant::now();
        let lamps = Lamps::new(layout);
        log::info!("{} lamps planned in {:?}", lamps.count(), t.elapsed());
        let daylight = Daylight::new(layout, panes);
        let (rooms, openings) = daylight.count();
        log::info!("{rooms} rooms let the day in by {openings} openings");
        Planned {
            lamps,
            daylight,
            glow: GlowLine::of(layout),
            on_deck: deck_light_places::all(layout, railing_height),
        }
    }

    #[cfg(test)]
    pub fn lamp_count(&self) -> usize {
        self.lamps.count()
    }

    /// Her lamps' fittings, on the render thread.
    pub fn hanging(
        &self,
        r: &mut Renderer,
        gpu: &mut KitGpu,
        kit: &ModelKit,
        halls: &[(&'static HallLamp, Mat4)],
        flames: &[Flame],
    ) -> Hanging {
        Hanging::sew(r, gpu, kit, &self.lamps, halls, flames)
    }
}

/// A material's glow written again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Emission {
    /// Its emissive, linear RGB nits.
    Glow(MaterialHandle, Vec3),
    /// Her livery's ports lit this much, but dark between two places along her (`livery::light`).
    Ports(MaterialHandle, f32, [f32; 2]),
}

/// The share of their light left to her lamps from one place along her to another, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Failing {
    pub along: [f32; 2],
    pub share: f32,
}

/// Under this share left a stretch shows no pane or port lit.
const OUT: f32 = 0.5;

/// The share left to what is at `x` along her.
fn left(failing: &[Failing], x: f32) -> f32 {
    let about = failing
        .iter()
        .filter(|one| (one.along[0]..=one.along[1]).contains(&x));
    about.map(|one| one.share).product()
}

/// From the aftmost of the stretches that are out to the foremost; nowhere while all burn.
fn dark(failing: &[Failing]) -> [f32; 2] {
    let out = failing.iter().filter(|one| one.share < OUT);
    out.map(|one| one.along)
        .reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])])
        .unwrap_or_default()
}

/// What a frame of her lights needs.
pub struct Now<'a> {
    /// The piece of her the eye is on (`Placed::aboard`): her whole ship until she parts.
    pub ship: Mat4,
    /// The piece of her `x` along her lies on.
    pub piece: &'a dyn Fn(f32) -> Mat4,
    pub rolling: &'a Rolling<'a>,
    /// The match's shown now; none before one.
    pub pose: Option<&'a ShipPose>,
    pub camera: &'a Camera,
    /// Degrees.
    pub sun: f32,
    /// `drawing::dusk::mains`.
    pub mains: f32,
    /// Over her mains, of some of her lamps alone: a film's.
    pub failing: &'a [Failing],
    pub night: bool,
    /// Her panes, ports, deck lights and glow: a shot's only with `--time`, so the looks' stand.
    pub lit: bool,
    /// Seconds the eye's fill fades by.
    pub fade: f32,
    /// The rooms of the eye's space where a mirror hangs in it: its lamps behind the eye show.
    pub mirrored: &'a [usize],
    /// Her lamps falter by a room under pressure.
    pub bursting: Bursting<'a>,
}

/// A frame of her lights; her lamps' fittings, deck lamps and panes go with her items.
#[derive(Debug, Default)]
pub struct Lit {
    pub lights: Vec<LocalLight>,
    /// Apart: the window lights it before her sinking's lights, a shot after them.
    pub eye_fill: Option<LocalLight>,
    pub emissions: Vec<Emission>,
    /// At night only.
    pub glow: Option<Glow>,
    pub rooms: Vec<RoomLight>,
    pub apertures: Vec<Aperture>,
}

/// Sewn with her fittings, lives as long as her drawing.
pub struct HerLights {
    lamps: Lamps,
    hanging: Hanging,
    deck: DeckLamps,
    panes: Panes,
    ports: Ports,
    daylight: Daylight,
    glow: Option<GlowLine>,
    eye_fill: EyeFill,
    resting: ShipPose,
    stirred: stirred::Stirred,
}

impl HerLights {
    pub fn new(
        planned: Planned,
        hanging: Hanging,
        panes: Panes,
        looks: DeckLooks,
        ports: Ports,
        layout: &ShipLayout,
    ) -> HerLights {
        let resting = crate::waterline::resting(layout);
        let mut deck = DeckLamps::new(planned.on_deck, looks);
        // Lit as she rests, before any match.
        deck.tick(&resting, 0.0);
        HerLights {
            lamps: planned.lamps,
            hanging,
            deck,
            panes,
            ports,
            daylight: planned.daylight,
            glow: planned.glow,
            eye_fill: EyeFill::default(),
            resting,
            stirred: stirred::Stirred::default(),
        }
    }

    /// Lamps, those hanging, deck lights, cells' panes.
    pub fn counts(&self) -> (usize, usize, usize, usize) {
        let (lamps, deck) = (self.lamps.count(), self.deck.count());
        (lamps, self.hanging.len(), deck, self.panes.count())
    }

    /// Hanging lamps, and those swung now.
    #[cfg(feature = "dev")]
    pub fn swung(&self) -> (usize, usize) {
        self.hanging.counts()
    }

    /// As before any match.
    #[cfg(feature = "dev")]
    pub fn forget(&mut self) {
        self.lamps.forget();
        self.hanging.forget();
        self.deck.forget();
        self.deck.tick(&self.resting, 0.0);
        self.eye_fill = EyeFill::default();
    }

    /// Which her power lights, at each tick shown.
    pub fn tick(&mut self, pose: &ShipPose, seconds: f64) {
        self.lamps.tick(pose, seconds);
        self.deck.tick(pose, seconds);
    }

    /// Before `frame`: her lamps' shadows drawn again where her loose things move.
    pub fn stirred(&mut self, game: Between) {
        let (then, now) = (&game.then.snapshot, &game.now.snapshot);
        let places = self.stirred.places(then, now, game.alpha);
        self.lamps.stirred(&places);
    }

    /// Her lamps' fittings swung, her deck lamps and panes into `items`.
    pub fn frame(&mut self, now: &Now, items: &mut Vec<DrawItem>) -> Lit {
        let mut lit = Lit::default();
        if now.lit {
            lit.emissions = self.panes.glow(now.sun, now.mains);
            let cells = now.pose.map_or(&[][..], |pose| &pose.lit[..]);
            let ports = ports::ports_lit(now.sun, cells) * now.mains;
            lit.emissions
                .extend(self.ports.lit(ports, dark(now.failing)));
            self.deck
                .drawn(now.piece, |x| now.mains * left(now.failing, x), items);
            let pose = now.pose.unwrap_or(&self.resting);
            let burn = |x| left(now.failing, x) >= OUT;
            self.panes.drawn(pose, now.piece, burn, items);
            if now.night {
                let line = self.glow.and_then(|line| line.placed(now.piece));
                let share = self.glow.map_or(0.0, |line| line.share());
                lit.glow = Some(Glow::of(line, ports * share));
            }
        }
        let mains =
            |at: Vec3| left(now.failing, at.x) * now.mains.clamp(0.0, 1.0) * now.bursting.lamp(at);
        let lamps = &self.lamps;
        let glow = |lamp| lamps.glow(lamp, mains(lamps.place(lamp)));
        self.hanging.drawn(now.rolling, glow, items);
        let hanging = &self.hanging;
        let seen = now
            .pose
            .map(|pose| self.daylight.seen(pose, now.ship, now.camera));
        self.lamps.see(seen.unwrap_or_default(), now.fade);
        self.lamps.mirrored(now.mirrored);
        lit.lights = self
            .lamps
            .lights(now.ship, now.piece, now.camera, mains, |lamp| {
                hanging.lamp(lamp)
            });
        if now.lit {
            let mains = |x| now.mains * left(now.failing, x);
            lit.lights
                .extend(self.deck.lights(now.piece, now.camera, mains));
        }
        lit.eye_fill = self.eye_fill(now);
        if let Some(pose) = now.pose {
            (lit.rooms, lit.apertures) =
                self.daylight.lights(pose, now.ship, now.piece, now.camera);
        }
        lit
    }

    /// Without it a room under her waterline goes black once her generator drowns.
    fn eye_fill(&mut self, now: &Now) -> Option<LocalLight> {
        let Some(pose) = now.pose else {
            self.eye_fill = EyeFill::default();
            return None;
        };
        let eye = now.camera.position;
        let along = now.ship.inverse().transform_point3(eye).x;
        let local = (now.piece)(along).inverse().transform_point3(eye);
        let at = drawing::axes::to_sim(local);
        let lit = Power::from_i32(pose.lit_at(at)).unwrap_or(Power::Main);
        let over = pose.water_over(at);
        let under = over.unwrap_or_else(|| -pose.world_height(at)) > 0.0;
        self.eye_fill.show(lit, now.fade, under);
        self.eye_fill.on().then(|| LocalLight {
            id: ids::eye_fill(),
            kind: LightKind::Point,
            position: eye,
            direction: Vec3::NEG_Y,
            color: drawing::eye_fill::COLOUR,
            intensity: lumens_to_candela(self.eye_fill.lumens() * now.bursting.lamp(local)),
            range: drawing::eye_fill::RANGE,
            radius: drawing::eye_fill::RADIUS,
            shadow: None,
            layers: LAYER_INSIDE,
            // Lent to the box the eye stands in, it jumped to the next as the eye crossed.
            bounces: false,
        })
    }
}

/// The edge: what the renderer keeps of a frame of her lights, but her local lights.
pub fn apply(r: &mut Renderer, lit: &Lit, light: &mut Lighting) {
    for &emission in &lit.emissions {
        match emission {
            Emission::Glow(material, glow) => {
                let mut desc = r.material_desc(material).clone();
                desc.emissive = glow;
                r.update_material(material, &desc);
            }
            Emission::Ports(material, ports, dark) => {
                let mut desc = r.material_desc(material).clone();
                if let Some(block) = desc.extension.as_mut() {
                    crate::livery::light(block, ports, dark);
                    r.update_material(material, &desc);
                }
            }
        }
    }
    if let Some(glow) = &lit.glow {
        glow.lights(light);
    }
    r.set_rooms(&lit.rooms, &lit.apertures);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use drawing::lamp_hang;
    use hanging::LampItem;
    use shoal_render::MeshHandle;
    use std::collections::{BTreeMap, HashSet};
    use std::sync::Mutex;

    pub const FLEET: [&str; 7] = [
        "barque",
        "ferry",
        "freighter",
        "steamer",
        "titanic",
        "trawler",
        "tug",
    ];

    fn at(n: u32) -> MaterialHandle {
        MaterialHandle::placeholder(n)
    }

    struct Her {
        layout: Arc<ShipLayout>,
        lights: HerLights,
        /// Beside the deck light nearest her middle, in her ship space.
        on_deck: Vec3,
        deck: Vec<drawing::deck_light_places::Light>,
        failing: Vec<Failing>,
    }

    fn her(name: &str) -> Her {
        let config = bots::config(name, 1, 4);
        let deck = drawing::deck_light_places::all(&config.ship, config.rules.railing_height);
        let on_deck = drawing::axes::point(deck[deck.len() / 2].glass) + Vec3::new(0.5, 0.0, 0.5);
        let layout = Arc::clone(&config.ship);
        Her {
            lights: lights_of(&config),
            layout,
            on_deck,
            deck,
            failing: Vec::new(),
        }
    }

    /// Gathered once a ship: the Titanic's whole gather, some 700 MB, is let go for its panes.
    fn panes_of(layout: &Arc<ShipLayout>) -> Vec<Pane> {
        static PANES: Mutex<BTreeMap<String, Vec<Pane>>> = Mutex::new(BTreeMap::new());
        let mut panes = PANES.lock().unwrap_or_else(|e| e.into_inner());
        let hers = panes.entry(layout.resource_name.clone());
        let gather = || {
            let kit = crate::kit::tests::kit();
            crate::fitted::gather_ship(layout, kit, None, drawing::ship_fittings::in_turn).panes
        };
        hers.or_insert_with(gather).clone()
    }

    /// Her lamps' globes 10, 11, 12 by power, other parts 9; her shell 30, 31.
    pub(crate) fn lights_of(config: &sim::match_config::MatchConfig) -> HerLights {
        let layout = &config.ship;
        let planned = Planned::of(layout, config.rules.railing_height, panes_of(layout));
        let pendants = lamp_hang::pendants(planned.lamps.planned(), &[]);
        let items = (0..pendants.len())
            .map(|index| {
                let item = DrawItem::new(MeshHandle::placeholder(0), at(9), Mat4::IDENTITY);
                let glows = Some([at(10), at(11), at(12)]);
                (index, LampItem { item, glows })
            })
            .collect();
        let hanging = Hanging::new(pendants, items);
        let looks = DeckLooks::placeholder();
        let ports = Ports::new([at(30), at(31)], vec![(at(32), Vec3::ONE)]);
        HerLights::new(planned, hanging, Panes::placeholder(), looks, ports, layout)
    }

    fn resting_ship(layout: &ShipLayout) -> Mat4 {
        Mat4::from_translation(Vec3::Y * -crate::waterline::waterline(layout))
    }

    /// At rest at night, the eye at `eye` in her ship space; what all its frames wrote.
    fn frame(
        her: &mut Her,
        eye: Vec3,
        mains: f32,
        lit: bool,
        pose: Option<&ShipPose>,
    ) -> (Lit, Vec<DrawItem>) {
        let ship = resting_ship(&her.layout);
        let camera = Camera {
            position: ship.transform_point3(eye),
            ..Camera::default()
        };
        let piece = move |_: f32| ship;
        let rolling = Rolling {
            told: None,
            seconds: None,
            ship,
            pieces: vec![ship],
            piece_of: Box::new(|_| 0),
            eye: camera.position,
        };
        let now = Now {
            mirrored: &[],
            ship,
            piece: &piece,
            rolling: &rolling,
            pose,
            camera: &camera,
            sun: -20.0,
            mains,
            failing: &her.failing,
            night: true,
            lit,
            fade: drawing::eye_fill::FADE,
            bursting: Bursting::default(),
        };
        let mut items = Vec::new();
        let mut out = Lit::default();
        let mut emissions = Vec::new();
        // Her lamps nearest the eye turn on a few a frame.
        for _ in 0..16 {
            items.clear();
            out = her.lights.frame(&now, &mut items);
            emissions.append(&mut out.emissions);
        }
        out.emissions = emissions;
        (out, items)
    }

    fn ids_of(lit: &Lit) -> Vec<u64> {
        lit.lights
            .iter()
            .chain(&lit.eye_fill)
            .map(|l| l.id)
            .collect()
    }

    #[test]
    fn no_two_of_her_lights_share_an_id_and_each_is_in_its_range() {
        for name in ["titanic", "tug"] {
            let mut her = her(name);
            her.lights
                .tick(&crate::waterline::resting(&her.layout), 0.0);
            let eye = her.on_deck;
            let (lit, _) = frame(&mut her, eye, 1.0, true, None);
            let ids = ids_of(&lit);
            let unique: HashSet<u64> = ids.iter().copied().collect();
            assert_eq!(unique.len(), ids.len(), "{name}: {ids:?}");
            let lamps = ids.iter().filter(|id| ids::LAMPS.contains(id)).count();
            let deck = ids.iter().filter(|id| ids::DECK.contains(id)).count();
            assert!(
                lamps > 0 && deck > 0,
                "{name}: {lamps} lamps, {deck} deck lights"
            );
            assert_eq!(lamps + deck, ids.len(), "{name}: no other");
        }
    }

    fn count(items: &[DrawItem], n: u32) -> usize {
        items.iter().filter(|i| i.material == at(n)).count()
    }

    fn deck_glass_lit(items: &[DrawItem]) -> usize {
        let lit = (100..112).filter(|n| (n - 100) % 3 != 0);
        lit.map(|n| count(items, n)).sum()
    }

    #[test]
    fn her_mains_out_leave_her_lamps_glass_panes_and_ports_dark() {
        let mut her = her("titanic");
        her.lights
            .tick(&crate::waterline::resting(&her.layout), 0.0);
        let eye = her.on_deck;
        let (on, items) = frame(&mut her, eye, 1.0, true, None);
        assert!(count(&items, 12) > 0, "her globes lit on her generator");
        assert!(deck_glass_lit(&items) > 0, "her deck lamps' glass lit");
        let ports = |lit| Emission::Ports(at(30), lit, [0.0; 2]);
        assert!(on.emissions.contains(&ports(1.0)));
        assert!(on.glow.and_then(|glow| glow.line).is_some(), "her glow");

        let (out, items) = frame(&mut her, eye, 0.0, true, None);
        assert!(out.lights.is_empty(), "no lamp, no deck light");
        assert_eq!(count(&items, 11) + count(&items, 12), 0);
        assert!(count(&items, 10) > 0, "her globes dark");
        assert_eq!(deck_glass_lit(&items), 0, "her deck lamps' glass dark");
        assert!(out.emissions.contains(&ports(0.0)));
        assert!(out.emissions.contains(&Emission::Glow(at(32), Vec3::ZERO)));
        for emission in &out.emissions[..2] {
            assert!(matches!(emission, Emission::Glow(_, glow) if glow.max_element() < 1e-3));
        }
        assert_eq!(out.glow.map(|glow| glow.line), Some(None), "no glow");
    }

    #[test]
    fn some_of_her_lamps_fail_and_the_rest_burn_on() {
        let mut her = her("titanic");
        her.lights
            .tick(&crate::waterline::resting(&her.layout), 0.0);
        let eye = her.on_deck;
        let (whole, items) = frame(&mut her, eye, 1.0, true, None);
        let (burn, dark) = (count(&items, 12), count(&items, 10));
        let lamps = |lit: &Lit, forward: bool| -> f32 {
            let hers = lit.lights.iter().filter(|l| ids::LAMPS.contains(&l.id));
            let there = hers.filter(|l| (l.position.x > eye.x) == forward);
            there.map(|l| l.intensity).sum()
        };
        assert!(lamps(&whole, true) > 0.0 && lamps(&whole, false) > 0.0);
        let along = [eye.x, f32::INFINITY];
        her.failing = vec![Failing { along, share: 0.5 }];
        let (half, _) = frame(&mut her, eye, 1.0, true, None);
        assert!((lamps(&half, true) / lamps(&whole, true) - 0.5).abs() < 1e-3);
        assert_eq!(lamps(&half, false), lamps(&whole, false));
        her.failing = vec![Failing { along, share: 0.0 }];
        let (out, items) = frame(&mut her, eye, 1.0, true, None);
        assert_eq!(lamps(&out, true), 0.0);
        let left = count(&items, 12);
        assert!(0 < left && left < burn, "{left} of {burn} globes burn");
        assert_eq!(count(&items, 10), dark + burn - left);
        let failed = |e: &Emission| matches!(e, Emission::Ports(_, _, dark) if *dark == along);
        assert!(
            out.emissions.iter().any(failed),
            "her ports with her globes"
        );
    }

    #[test]
    fn her_shell_is_dark_from_the_aftmost_stretch_that_is_out_to_the_foremost() {
        let stretch = |aft, fore, share| Failing {
            along: [aft, fore],
            share,
        };
        let mut failing = vec![stretch(-7.5, 24.0, 1.0), stretch(-19.0, -7.6, 0.8)];
        assert_eq!(dark(&failing), [0.0, 0.0], "all burn");
        failing[0].share = 0.0;
        assert_eq!(dark(&failing), [-7.5, 24.0]);
        failing[1].share = 0.2;
        assert_eq!(dark(&failing), [-19.0, 24.0], "it guttered too");
        assert_eq!([left(&failing, 0.0), left(&failing, -40.0)], [0.0, 1.0]);
    }

    #[test]
    fn her_deck_lamps_light_what_is_near_on_the_piece_they_stand_on_while_lit() {
        let mut her = her("titanic");
        let eye = her.on_deck;
        let (full, items) = frame(&mut her, eye, 1.0, true, None);
        let deck: Vec<LocalLight> = full
            .lights
            .iter()
            .filter(|l| ids::DECK.contains(&l.id))
            .copied()
            .collect();
        assert!(!deck.is_empty());
        let ship = resting_ship(&her.layout);
        for light in &deck {
            let placed = &her.deck[(light.id - ids::DECK.start) as usize];
            let glass = ship.transform_point3(drawing::axes::point(placed.glass));
            assert!((light.position - glass).length() < 1e-4);
            let off = light.position.distance(ship.transform_point3(eye));
            assert!(off <= drawing::deck_lights::REACH);
        }
        assert!(count(&items, 200) > 0, "her lanterns' iron");
        let (half, _) = frame(&mut her, eye, 0.5, true, None);
        for light in half.lights.iter().filter(|l| ids::DECK.contains(&l.id)) {
            let was = deck.iter().find(|l| l.id == light.id).expect("lit at full");
            assert!((light.intensity - was.intensity * 0.5).abs() < 1e-3);
        }
        let (shot, items) = frame(&mut her, eye, 1.0, false, None);
        assert!(
            shot.lights.iter().all(|l| ids::LAMPS.contains(&l.id)),
            "a shot's without --time: none on deck"
        );
        assert!(shot.emissions.is_empty() && shot.glow.is_none());
        let lamps = [9, 10, 11, 12].map(at);
        assert!(
            items.iter().all(|i| lamps.contains(&i.material)),
            "her lamps' alone"
        );
    }

    #[test]
    fn the_day_comes_into_the_rooms_round_the_eye_only_in_a_match() {
        let mut her = her("titanic");
        let lamp = her.lights.lamps.planned()[her.lights.lamps.count() / 2].place;
        let eye = Vec3::new(lamp.x as f32, lamp.y as f32 - 1.0, lamp.z as f32);
        let (before, _) = frame(&mut her, eye, 1.0, true, None);
        assert!(before.rooms.is_empty() && before.eye_fill.is_none());
        let resting = crate::waterline::resting(&her.layout);
        let (shown, _) = frame(&mut her, eye, 1.0, true, Some(&resting));
        assert!(!shown.rooms.is_empty(), "the rooms round the eye");
        assert!(shown.apertures.iter().all(|a| a.room < shown.rooms.len()));
        let seen = resting_ship(&her.layout).transform_point3(eye);
        let eye_room = shown.rooms.iter().any(|room| {
            let middle = room.place.w_axis.truncate();
            let off = (seen - middle).abs();
            off.cmple(room.half + Vec3::splat(0.1)).all()
        });
        assert!(eye_room, "the eye's own room among them");
    }

    #[test]
    fn the_eyes_fill_lights_round_the_eye_and_no_room_besides() {
        let mut her = her("titanic");
        let lamp = her.lights.lamps.planned()[her.lights.lamps.count() / 2].place;
        let eye = Vec3::new(lamp.x as f32, lamp.y as f32 - 1.0, lamp.z as f32);
        let mut dark = crate::waterline::resting(&her.layout);
        let structure = Arc::clone(her.layout.structure.as_ref().expect("her structure"));
        let cells = structure.cells.len();
        dark.levels = vec![-100.0; cells];
        dark.lit = vec![Power::Dark as u8; cells];
        dark.cells = Some(Arc::new(sim::sinking::cell_map::CellMap::new(structure)));
        let (lit, _) = frame(&mut her, eye, 0.0, true, Some(&dark));
        let fill = lit.eye_fill.expect("her power gone, the eye's fill");
        assert!(fill.intensity > 0.0 && !fill.bounces);
    }
}

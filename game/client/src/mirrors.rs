//! The glass the eye stands before, for the renderer's mirrors (ADR 0189).

use crate::kit::Glass;
use drawing::room_kind::RoomKind;
use glam::{Mat4, Vec3};
use shoal_render::{Camera, Mirror, MIRRORS};
use sim::room_index::RoomIndex;
use sim::ship_layout::ShipLayout;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Metres: no glass further off is drawn, however large.
const REACH: f32 = 25.0;
/// The least of the eye's sight a plane's glass fills to be drawn: area over distance squared.
const LEAST: f32 = 0.002;
/// How much more of the eye's sight another plane must fill to be the one drawn every frame.
const TAKES: f32 = 1.5;
/// As `eye_fill`: how far under a room's floor a point may stand and be in it.
const STEP: f64 = 0.3;
/// Metres before the glass its room is looked up at.
const BEFORE: f32 = 0.3;
/// The picture's width over its height the eye's sight is taken as wide as, at most.
const WIDEST: f32 = 2.4;
/// Metres past its room a mirror's picture reaches: through its doors, not across her.
const BEYOND: f32 = 10.0;
/// Metres between the places a room's far side is looked for at.
const ACROSS_STEP: f32 = 0.5;
/// Metres and a cosine: glass this near one plane and turned as it hangs on one wall.
const ONE_PLANE: (f32, f32) = (0.02, 0.999);

#[derive(Clone, Copy, Debug)]
struct Hung {
    glass: Glass,
    /// Its room's space (`spaces`).
    space: usize,
    /// The first glass of its space on its plane: their picture is one.
    plane: usize,
    /// Metres from it to its room's far side, the way it faces.
    across: f32,
}

pub struct Mirrors {
    /// In her ship space.
    hung: Vec<Hung>,
    rooms: RoomIndex,
    spaces: Vec<usize>,
    /// The rooms of each space a mirror hangs in.
    mirrored: BTreeMap<usize, Vec<usize>>,
    /// The plane drawn every frame.
    first: Option<usize>,
}

fn sim_point(p: Vec3) -> sim::Vec3 {
    sim::Vec3::new(p.x as f64, p.y as f64, p.z as f64)
}

/// Metres between two rooms' areas, or their floors, that are still one hall's.
const JOINED: f64 = 0.05;

/// Each room's space: a hall her data has as several rooms of one name is one, by its first.
fn spaces(layout: &ShipLayout) -> Vec<usize> {
    let kinds = drawing::room_kinds::of(layout, None);
    let hall = |room: usize| {
        use RoomKind::{Dining, Public, Saloon, Staircase};
        matches!(kinds[room], Dining | Public | Saloon | Staircase)
    };
    let mut named: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (index, room) in layout
        .rooms
        .iter()
        .enumerate()
        .filter(|(index, _)| hall(*index))
    {
        named.entry(room.name.as_str()).or_default().push(index);
    }
    let mut space: Vec<usize> = (0..layout.rooms.len()).collect();
    for rooms in named.values() {
        // Few rooms share a name: each pass carries the least index one room further.
        for _ in 0..rooms.len() {
            for (&a, &b) in rooms.iter().flat_map(|a| rooms.iter().map(move |b| (a, b))) {
                let (one, other) = (&layout.rooms[a], &layout.rooms[b]);
                if (one.floor_height - other.floor_height).abs() <= JOINED
                    && one.area.grow(JOINED).intersects(other.area, true)
                {
                    space[a] = space[a].min(space[b]);
                }
            }
        }
    }
    space
}

fn one_plane(a: &Glass, b: &Glass) -> bool {
    a.facing.dot(b.facing) >= ONE_PLANE.1
        && (b.middle - a.middle).dot(a.facing).abs() <= ONE_PLANE.0
}

/// How much of the eye's sight it fills; 0 behind it, out of reach or out of the picture.
fn fills(glass: &Glass, eye: Vec3, forward: Vec3, fov_y: f32) -> f32 {
    let to = glass.middle - eye;
    let far = to.length();
    let off = -to.dot(glass.facing);
    if off <= 0.1 || far > REACH {
        return 0.0;
    }
    let wide = ((fov_y * 0.5).tan() * WIDEST).atan() + (glass.radius / far).atan();
    if forward.dot(to / far) < wide.min(std::f32::consts::FRAC_PI_2).cos() {
        return 0.0;
    }
    glass.radius * glass.radius * (off / far) / (far * far)
}

impl Mirrors {
    pub fn new(layout: &Arc<ShipLayout>, glass: &[Glass]) -> Mirrors {
        let rooms = RoomIndex::new(Arc::clone(layout));
        let spaces = spaces(layout);
        let mut hung: Vec<Hung> = Vec::with_capacity(glass.len());
        for g in glass {
            let room = rooms.room_around(sim_point(g.middle + g.facing * BEFORE), STEP);
            if room < 0 {
                continue;
            }
            let space = spaces[room as usize];
            let same = |h: &Hung| h.space == space && one_plane(&h.glass, g);
            let plane = hung.iter().position(same).unwrap_or(hung.len());
            // A hall is several rooms of one name: the way the glass faces, as far as the name goes.
            let name = &layout.rooms[room as usize].name;
            let named = |far: f32| {
                let at = rooms.room_around(sim_point(g.middle + g.facing * far), STEP);
                at >= 0 && layout.rooms[at as usize].name == *name
            };
            let steps = (1..=(REACH / ACROSS_STEP) as usize).map(|k| k as f32 * ACROSS_STEP);
            let across = steps.take_while(|&far| named(far)).last().unwrap_or(0.0) + ACROSS_STEP;
            hung.push(Hung {
                glass: *g,
                space,
                plane,
                across,
            });
        }
        let mut mirrored: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for h in &hung {
            mirrored.entry(h.space).or_default();
        }
        for (room, space) in spaces.iter().enumerate() {
            if let Some(rooms) = mirrored.get_mut(space) {
                rooms.push(room);
            }
        }
        Mirrors {
            hung,
            rooms,
            spaces,
            mirrored,
            first: None,
        }
    }

    pub fn count(&self) -> usize {
        self.hung.len()
    }

    /// The piece of her the eye is on, the eye in its space, and the space it stands in.
    fn stood(
        &self,
        ship: Mat4,
        piece: impl Fn(f32) -> Mat4,
        camera: &Camera,
    ) -> (Mat4, Vec3, usize) {
        let along = ship.inverse().transform_point3(camera.position).x;
        let on = piece(along);
        let eye = on.inverse().transform_point3(camera.position);
        let room = self.rooms.room_around(sim_point(eye), STEP);
        let space = usize::try_from(room).map_or(usize::MAX, |room| self.spaces[room]);
        (on, eye, space)
    }

    /// The rooms of the eye's space if a mirror hangs in it: what is behind the eye shows there.
    pub fn hang_about(&self, ship: Mat4, piece: impl Fn(f32) -> Mat4, camera: &Camera) -> &[usize] {
        let (_, _, space) = self.stood(ship, piece, camera);
        self.mirrored.get(&space).map_or(&[], |rooms| rooms)
    }

    #[cfg(feature = "dev")]
    pub fn forget(&mut self) {
        self.first = None;
    }

    /// The planes of the eye's space whose glass fills most of its sight, the most first.
    pub fn shown(
        &mut self,
        ship: Mat4,
        piece: impl Fn(f32) -> Mat4,
        camera: &Camera,
    ) -> Vec<Mirror> {
        let (on, eye, space) = self.stood(ship, piece, camera);
        let back = on.inverse();
        let forward = back.transform_vector3(camera.forward()).normalize_or_zero();
        let mut planes: BTreeMap<usize, (f32, Vec<(Vec3, f32)>)> = BTreeMap::new();
        for h in self.hung.iter().filter(|h| h.space == space) {
            let fills = fills(&h.glass, eye, forward, camera.fov_y);
            if fills > 0.0 {
                let plane = planes.entry(h.plane).or_default();
                plane.0 += fills;
                let middle = on.transform_point3(h.glass.middle);
                plane.1.push((middle, h.glass.radius));
            }
        }
        let mut order: Vec<(usize, f32)> = (planes.iter())
            .map(|(&plane, (fills, _))| (plane, *fills))
            .filter(|(_, fills)| *fills >= LEAST)
            .collect();
        order.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        // The one drawn every frame stays so until another fills far more.
        let kept = self
            .first
            .and_then(|first| order.iter().position(|o| o.0 == first));
        if let Some(k) = kept.filter(|&k| k > 0 && order[0].1 < order[k].1 * TAKES) {
            let first = order.remove(k);
            order.insert(0, first);
        }
        self.first = order.first().map(|o| o.0);
        (order.iter().take(MIRRORS))
            .map(|&(plane, _)| {
                let glass = self.hung[plane].glass;
                Mirror {
                    id: plane as u64,
                    point: on.transform_point3(glass.middle),
                    normal: on.transform_vector3(glass.facing).normalize_or_zero(),
                    glass: planes.remove(&plane).map(|p| p.1).unwrap_or_default(),
                    reach: self.hung[plane].across + BEYOND,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glass(x: f32, z: f32, facing: Vec3) -> Glass {
        Glass {
            middle: Vec3::new(x, 1.5, z),
            facing,
            radius: 0.75,
        }
    }

    #[test]
    fn a_glass_fills_the_eyes_sight_only_before_it_near_and_looked_at() {
        let wall = glass(0.0, -3.0, Vec3::Z);
        let eye = Vec3::new(0.0, 1.6, 0.0);
        let fov = 1.0;
        let at = fills(&wall, eye, Vec3::NEG_Z, fov);
        assert!(at >= LEAST, "{at}");
        assert_eq!(fills(&wall, eye, Vec3::Z, fov), 0.0, "behind the eye");
        let behind = Vec3::new(0.0, 1.6, -4.0);
        assert_eq!(fills(&wall, behind, Vec3::Z, fov), 0.0, "its back");
        let far = Vec3::new(0.0, 1.6, 23.0);
        assert_eq!(fills(&wall, far, Vec3::NEG_Z, fov), 0.0, "too far");
        let nearer = fills(&wall, Vec3::new(0.0, 1.6, -1.5), Vec3::NEG_Z, fov);
        assert!(nearer > at);
        let aslant = fills(&wall, Vec3::new(2.9, 1.6, -2.5), Vec3::NEG_X, fov);
        assert!(aslant < at * 0.5, "seen edge on: {aslant}");
    }

    #[test]
    fn glass_on_one_wall_is_one_plane() {
        let a = glass(0.0, -3.0, Vec3::Z);
        assert!(one_plane(&a, &glass(4.0, -3.0, Vec3::Z)));
        assert!(!one_plane(&a, &glass(4.0, -3.5, Vec3::Z)), "a wall further");
        assert!(!one_plane(&a, &glass(0.0, -3.0, Vec3::X)), "turned");
    }

    #[test]
    fn her_mirrors_are_found_in_their_rooms_and_shown_to_an_eye_before_them() {
        let config = bots::config("titanic", 1, 4);
        let kit = crate::kit::ModelKit::read(&crate::kit::models_dir()).expect("the models");
        let pool = shoal_jobs::JobPool::new(2);
        let gathered = crate::fitted::gather_ship(
            &config.ship,
            &kit,
            Some(&config.rules),
            crate::fitted::spread_on(&pool),
        );
        assert!(gathered.glass.len() > 20, "{}", gathered.glass.len());
        let mut mirrors = Mirrors::new(&config.ship, &gathered.glass);
        assert!(mirrors.count() * 10 >= gathered.glass.len() * 9, "in rooms");
        let glass = mirrors.hung[0].glass;
        let eye = glass.middle + glass.facing * 1.5;
        let camera = Camera::look_at(eye, glass.middle);
        let shown = mirrors.shown(Mat4::IDENTITY, |_| Mat4::IDENTITY, &camera);
        let first = shown.first().expect("the glass before the eye");
        assert!(first.normal.dot(glass.facing) > 0.99);
        assert!((first.point - glass.middle).dot(glass.facing).abs() < 1e-3);
        assert!(first
            .glass
            .iter()
            .any(|g| g.0.distance(glass.middle) < 1e-3));
        assert!(shown.len() <= MIRRORS);
        let ids: std::collections::BTreeSet<u64> = shown.iter().map(|m| m.id).collect();
        assert_eq!(ids.len(), shown.len(), "each plane once");
        let away = Camera::look_at(eye, eye + glass.facing);
        let turned = mirrors.shown(Mat4::IDENTITY, |_| Mat4::IDENTITY, &away);
        assert!(
            turned.iter().all(|m| m.id != first.id),
            "not behind the eye"
        );
        // Her restaurant is three rooms of one name, 22 m from a side wall to the other.
        let restaurant = |h: &&Hung| {
            let room = &config.ship.rooms[h.space];
            room.name.contains("restaurant") && h.glass.facing.z > 0.9
        };
        let side = mirrors.hung.iter().find(restaurant).expect("a side wall's");
        assert!((21.0..24.0).contains(&side.across), "{}", side.across);
        // From the hall's middle part, another of her data's rooms, its side wall's glass shows.
        let (wall, plane) = (side.glass, side.plane);
        let eye = wall.middle + wall.facing * 12.0;
        let camera = Camera::look_at(eye, wall.middle);
        let shown = mirrors.shown(Mat4::IDENTITY, |_| Mat4::IDENTITY, &camera);
        assert!(
            shown.iter().any(|m| m.id == plane as u64),
            "across the hall"
        );
        // Its lamps behind that eye show in the glass: all three of the hall's rooms are told.
        let about = mirrors.hang_about(Mat4::IDENTITY, |_| Mat4::IDENTITY, &camera);
        let named = |room: &usize| config.ship.rooms[*room].name.contains("restaurant");
        assert!(about.len() >= 3 && about.iter().all(named), "{about:?}");
        let outside = Camera::look_at(Vec3::new(0.0, 5.0, 300.0), Vec3::ZERO);
        let none = mirrors.hang_about(Mat4::IDENTITY, |_| Mat4::IDENTITY, &outside);
        assert!(none.is_empty(), "no room, no mirror");
        let mut all: Vec<f32> = mirrors.hung.iter().map(|h| h.across).collect();
        all.sort_by(f32::total_cmp);
        assert!(all[all.len() / 2] < 8.0, "most hang in small rooms");
    }
}

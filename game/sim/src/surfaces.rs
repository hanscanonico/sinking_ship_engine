use crate::brawl_rules::BrawlRules;
use crate::door_leaves::DoorLeaves;
use crate::fallen_funnels::FallenFunnels;
use crate::floor_clearances::FloorClearances;
use crate::geometry2d::Geometry2D;
use crate::her_side::HerSide;
use crate::index_rules::IndexRules;
use crate::level_columns::{Column, Level, LevelColumns, Sloped};
use crate::lift_cars::LiftCars;
use crate::obstacle_contacts::ObstacleContacts;
use crate::plane_shapes::PlaneShapes;
use crate::prop_stands::PropStands;
use crate::prop_state::PropState;
use crate::rail_contacts::RailContacts;
use crate::rect2::Rect2;
use crate::shared::Shared;
use crate::ship_blocker::{BlockerShape, ShipBlocker};
use crate::ship_ladder::ShipLadder;
use crate::ship_layout::ShipLayout;
use crate::ship_platform::ShipPlatform;
use crate::ship_pose::ShipPose;
use crate::ship_railing::ShipRailing;
use crate::ship_ramp::{RampAxis, ShipRamp};
use crate::sim_math::SimMath;
use crate::spatial_index::SpatialIndex;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct Contact {
    /// Unit vector in the ship plane (x, z), from what was touched toward the body.
    pub normal: Vec2,
    pub depth: f64,
    /// -1 for anything but a railing.
    pub railing: i32,
    /// A crate moves when met hard (Hazards); -1 for none.
    pub prop: i32,
}

impl Contact {
    /// A body or a crate held out of what it touches; the m/s into it that it took.
    pub fn hold(&self, pos: &mut Vec3, vel: &mut Vec3) -> f64 {
        // Held as Godot's Vector3: the last digit says which deck is under it, which wall is met next.
        *pos = (*pos + (Vec3::new(self.normal.x, 0.0, self.normal.y) * self.depth)).held();
        let mut planar = Vec2::new(vel.x, vel.z);
        let into = -planar.dot(self.normal);
        if into > 0.0 {
            planar = planar + (self.normal * into);
            *vel = Vec3::new(planar.x, vel.y, planar.y);
        }

        into
    }

    pub fn new(outward: Vec2, overlap: f64, span: i32) -> Self {
        Contact {
            normal: outward,
            depth: overlap,
            railing: span,
            prop: -1,
        }
    }
}

/// `crawl_reach` -1: its radius; `there`: already there, so a slab under it is no edge.
#[derive(Clone, Copy, Debug)]
pub struct ObstacleBody {
    pub ship_point: Vec3,
    pub radius: f64,
    pub body_height: f64,
    pub step: f64,
    pub except_prop: i32,
    pub crawl_height: f64,
    pub crawl_reach: f64,
    pub there: bool,
}

impl ObstacleBody {
    /// One that would walk there, crawling where it must.
    pub fn on_foot(ship_point: Vec3, radius: f64, rules: &BrawlRules) -> ObstacleBody {
        ObstacleBody {
            ship_point,
            radius,
            body_height: rules.body_height,
            step: rules.step_height,
            except_prop: Surfaces::NONE,
            crawl_height: rules.crawl_height,
            crawl_reach: -1.0,
            there: false,
        }
    }
}

/// What is ours of how a body meets a top; `FLAT` the reference's.
#[derive(Clone, Copy, Debug)]
pub struct Foot {
    /// Metres: off its feet, a top's edge its feet drop past holds it by a ball's reach (ADR 0271).
    pub round: f64,
    /// Metres along a stair's side, from where it tops a step, over which it holds less (ADR 0275).
    pub bevel: f64,
    /// Metres: off its feet, in a floor under this from its top none of it holds it: it steps up.
    pub up: f64,
    /// Metres over what it swims over across which a top comes to hold a swimmer whole (ADR 0314).
    pub awash: f64,
    /// Metres over its feet from which a wall it is wholly in under holds it no more (ADR 0414).
    pub low: f64,
}

impl Foot {
    pub const FLAT: Foot = Foot {
        round: 0.0,
        bevel: 0.0,
        up: 0.0,
        awash: 0.0,
        low: f64::INFINITY,
    };
}

#[derive(Clone, Copy, Debug)]
pub struct RailBody {
    pub ship_point: Vec3,
    pub radius: f64,
    pub surface: i32,
    pub step: f64,
    pub railing_height: f64,
    /// Walking, it meets every railing at its height, whichever platform's (BrawlRules.rail_near).
    pub near: bool,
    /// Metres from a railing's free end over which it lets in a body come by it (ADR 0275). 0: square.
    pub bevel: f64,
}

/// How a body reaches a railing: by `radius`; what is ours by `bevel` and where it `came` from.
#[derive(Clone, Copy, Debug)]
pub struct RailReach {
    pub radius: f64,
    /// Metres from a free end over which a body that came in by it is held by less (ADR 0275).
    pub bevel: f64,
    /// Where it stood a tick ago; `Vec2::INF` unknown.
    pub came: Vec2,
}

impl RailReach {
    /// The reference's: her railings' ends square, their corners open.
    pub fn square(radius: f64) -> RailReach {
        RailReach {
            radius,
            bevel: 0.0,
            came: Vec2::INF,
        }
    }
}

/// Metres short of its radius a body a railing holds may read off her line.
const RAIL_HELD: f64 = 0.02;
/// Metres between a railing's end and another railing under which they meet.
const RAILS_MEET: f64 = 0.05;
/// Metres between two decks under which their railings are of one level.
const RAILS_LEVEL: f64 = 0.5;

/// What a railing's end comes to: nothing, another railing's end, or another's run.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum RailEnd {
    Free,
    Joined(i32),
    Met,
}

fn rail_ends(railings: &[ShipRailing], platforms: &[ShipPlatform]) -> Vec<[RailEnd; 2]> {
    let deck = |railing: &ShipRailing| platforms[railing.platform as usize].height;
    let comes_to = |index: usize, end: Vec2| {
        let mut found = RailEnd::Free;
        for (other, met) in railings.iter().enumerate() {
            if other == index
                || SimMath::abs(deck(met) - deck(&railings[index])) >= RAILS_LEVEL
                || end.x <= SimMath::min(met.from.x, met.to.x) - RAILS_MEET
                || end.x >= SimMath::max(met.from.x, met.to.x) + RAILS_MEET
            {
                continue;
            }

            if (met.from - end).length() < RAILS_MEET || (met.to - end).length() < RAILS_MEET {
                return RailEnd::Joined(other as i32);
            }

            let closest = Geometry2D::get_closest_point_to_segment(end, met.from, met.to);
            if (closest - end).length() < RAILS_MEET {
                found = RailEnd::Met;
            }
        }

        found
    };
    railings
        .iter()
        .enumerate()
        .map(|(index, railing)| [comes_to(index, railing.from), comes_to(index, railing.to)])
        .collect()
}

/// `aim`: where to swim for it; past a ladder's hold under a deck flaring over it, else `stand`.
#[derive(Clone, Debug)]
pub struct Climb {
    pub stand: Vec3,
    pub surface: i32,
    pub aim: Vec3,
}

/// `tried`: a distance already searched in vain from there; `but`: climbs' aims to pass over.
pub struct ClimbAsked<'a> {
    pub within: f64,
    pub climb_reach: f64,
    pub tried: f64,
    pub but: &'a [Vec3],
    /// And the surface to pass over, or NONE.
    pub but_on: i32,
}

impl ClimbAsked<'_> {
    /// Metres round one passed over that count as it: the edge beside it is another.
    pub const BY_IT: f64 = 1.0;
}

impl Climb {
    pub fn new(feet: Vec3, onto: i32) -> Self {
        Climb {
            stand: feet,
            surface: onto,
            aim: feet,
        }
    }
}

/// The only door to spatial questions about her; only Honour() changes it, as the pose says.
pub struct Surfaces {
    pub(crate) platforms: Arc<Vec<ShipPlatform>>,
    pub(crate) ramps: Arc<Vec<ShipRamp>>,
    pub(crate) blockers: Arc<Vec<ShipBlocker>>,
    pub(crate) railings: Arc<Vec<ShipRailing>>,
    /// Unit normals pointing onto the platform.
    pub(crate) rail_normals: Arc<Vec<Vec2>>,
    /// Each railing's ends, `from` then `to`, among the railings of its level.
    pub(crate) rail_ends: Arc<Vec<[RailEnd; 2]>>,
    /// A body on a deck meets no other deck's railings.
    pub(crate) platform_rails: Arc<Vec<Vec<i32>>>,
    pub(crate) layout: Arc<ShipLayout>,
    /// What a frame built from it is built on too (Faces).
    pub(crate) rules: Arc<IndexRules>,
    /// As Honour() was last told; Hazards tells it of each crate as it moves.
    pub stands: PropStands,
    /// Bumped as a pose changes what stands on her: a crate at rest stays so only while it holds.
    pub shapes: i32,
    pub doors: Shared<DoorLeaves>,
    /// Surfaces are platforms, then ramps, then blocker tops, then crates' lids, in layout order.
    pub(crate) first_ramp: i32,
    pub(crate) first_top: i32,
    pub(crate) first_lid: i32,
    pub(crate) ladder_normals: Arc<Vec<Vec2>>,
    pub(crate) bounds: Rect2,
    pub(crate) grid: SpatialIndex,
    pub(crate) rail_grid: SpatialIndex,
    /// A collapsed platform takes the blocker tops flush under it: the roof's edge goes with it.
    pub(crate) gone: Vec<u8>,
    pub(crate) rail_gone: Vec<u8>,
    /// So an unchanged pose costs nothing.
    honoured_collapsed: Vec<String>,
    honoured_broken: Vec<i32>,
    honoured_pose: Option<Arc<ShipPose>>,
    honoured_by_match: Vec<i32>,
    /// A deck over a lower one is a slab; over none, the hull's top, solid all the way down.
    pub(crate) areas: Arc<Vec<Rect2>>,
    pub(crate) bottoms: Arc<Vec<f64>>,
    pub(crate) tops: Vec<f64>,
    /// A level rectangle, whose area and top are all there is to standing on it.
    pub(crate) level_rects: Arc<Vec<u8>>,
    /// A body with a step short of its clearance stands on that floor and nothing else there.
    pub(crate) floors: Arc<Vec<Vec<i32>>>,
    pub(crate) floor_clearances: Arc<Vec<Vec<f64>>>,
    pub(crate) fallen: FallenFunnels,
    lifts: LiftCars,
    /// Read off the layout per column on first ask, shared with every copy.
    levels: Arc<LevelColumns>,
}

impl Surfaces {
    pub const NONE: i32 = -1;

    /// A ramp's height between its ends may round past them.
    pub const CLEARANCE_SLACK: f64 = 0.000001;

    /// ObstacleContacts' stair under the feet before it has been looked for.
    pub const UNASKED: i32 = -2;

    /// `like`: shares the built shape of another Surfaces over that layout (ShapeStock).
    pub fn new(
        layout: Arc<ShipLayout>,
        grid: Option<Arc<IndexRules>>,
        like: Option<&Surfaces>,
    ) -> Self {
        if let Some(like) = like {
            return Self::shared_like(like, layout);
        }

        let grid = grid.expect("a Surfaces is built on a grid's rules, or shares another's shape");
        let platforms = layout.platforms.clone();
        let ramps = layout.ramps.clone();
        let blockers: Vec<ShipBlocker> = layout.standing().cloned().collect();
        let railings = layout.railings.clone();
        let mut platform_rails = vec![Vec::new(); platforms.len()];
        let mut rail_normals = Vec::with_capacity(railings.len());
        for (index, railing) in railings.iter().enumerate() {
            rail_normals.push(onto(&platforms, railing.platform, railing.from, railing.to));
            platform_rails[railing.platform as usize].push(index as i32);
        }

        let rail_ends = rail_ends(&railings, &platforms);
        let mut ladder_normals = Vec::with_capacity(layout.ladders.len());
        for ladder in &layout.ladders {
            ladder_normals.push(onto(&platforms, ladder.platform, ladder.from, ladder.to));
        }

        let first_ramp = platforms.len() as i32;
        let first_top = first_ramp + ramps.len() as i32;
        let first_lid = first_top + blockers.len() as i32;
        let count = first_lid as usize;
        let mut areas = Vec::with_capacity(count);
        let mut bottoms = Vec::with_capacity(count);
        let mut tops = Vec::with_capacity(count);
        let mut level_rects = Vec::with_capacity(count);
        for surface in 0..first_lid {
            areas.push(area_of(
                &platforms, &ramps, &blockers, first_ramp, first_top, surface,
            ));
            let round_top = if surface >= first_ramp && surface < first_top {
                let ramp = &ramps[(surface - first_ramp) as usize];
                bottoms.push(ramp.base());
                tops.push(SimMath::max(ramp.start_height, ramp.end_height));
                false
            } else if surface >= first_top {
                let blocker = &blockers[(surface - first_top) as usize];
                bottoms.push(blocker.bottom);
                tops.push(blocker.top);
                blocker.shape != BlockerShape::Box
            } else {
                bottoms.push(platform_bottom(&platforms, surface));
                tops.push(platforms[surface as usize].height);
                false
            };

            let ramp = surface >= first_ramp && surface < first_top;
            level_rects.push(u8::from(!(ramp || round_top)));
        }

        // A fallen funnel's top comes down to its foot, never under its bottom: its bands hold it.
        let bounds = SpatialIndex::bounds_of(&layout);
        let heights = SpatialIndex::heights_of(&layout);
        let cell = grid.surface_cell;
        let mut surface_grid =
            SpatialIndex::new(bounds, cell, heights, grid.surface_band, grid.scan_over);
        let mut rail_grid =
            SpatialIndex::new(bounds, cell, heights, grid.surface_band, grid.scan_over);
        for surface in 0..first_lid {
            let index = surface as usize;
            // A loose box a prop stands for keeps its number and is never found.
            if surface >= first_top && !blockers[(surface - first_top) as usize].is_solid() {
                continue;
            }

            surface_grid.insert(surface, areas[index], bottoms[index], tops[index]);
        }

        for (index, span) in railings.iter().enumerate() {
            let deck = platforms[span.platform as usize].height;
            rail_grid.insert(
                index as i32,
                Rect2::new(span.from, Vec2::ZERO).expand(span.to),
                deck,
                deck,
            );
        }

        let lifts = LiftCars::new(&layout);
        let floors = FloorClearances::new(
            &surface_grid,
            &tops,
            &bottoms,
            // A lift's car may stand at any height of its shaft, as a stair's step.
            |surface| match surface >= first_top {
                true => lifts.lift_of(surface - first_top).is_some(),
                false => surface >= first_ramp,
            },
            first_ramp,
            Self::CLEARANCE_SLACK,
        );
        let stands = PropStands::new(&layout, bounds);
        let doors = DoorLeaves::new(&layout);
        let fallen = FallenFunnels::new(Arc::clone(&layout));
        let levels = Arc::new(LevelColumns::new(surface_grid.cell_count()));
        Surfaces {
            levels,
            rail_gone: vec![0; railings.len()],
            platforms: Arc::new(platforms),
            ramps: Arc::new(ramps),
            blockers: Arc::new(blockers),
            railings: Arc::new(railings),
            rail_normals: Arc::new(rail_normals),
            rail_ends: Arc::new(rail_ends),
            platform_rails: Arc::new(platform_rails),
            layout,
            rules: grid,
            stands,
            shapes: 0,
            doors: Shared::new(doors),
            first_ramp,
            first_top,
            first_lid,
            ladder_normals: Arc::new(ladder_normals),
            bounds,
            grid: surface_grid,
            rail_grid,
            gone: vec![0; count],
            honoured_collapsed: Vec::new(),
            honoured_broken: Vec::new(),
            honoured_pose: None,
            honoured_by_match: Vec::new(),
            areas: Arc::new(areas),
            bottoms: Arc::new(bottoms),
            tops,
            level_rects: Arc::new(level_rects),
            floors: Arc::new(floors.floors),
            floor_clearances: Arc::new(floors.clearances),
            fallen,
            lifts,
        }
    }

    /// ShapeStock.Share: `like` must be unhonoured; shares what no pose or crate changes.
    pub(crate) fn shared_like(like: &Surfaces, layout: Arc<ShipLayout>) -> Surfaces {
        let bounds = like.bounds;
        Surfaces {
            platforms: Arc::clone(&like.platforms),
            ramps: Arc::clone(&like.ramps),
            blockers: Arc::clone(&like.blockers),
            railings: Arc::clone(&like.railings),
            rail_normals: Arc::clone(&like.rail_normals),
            rail_ends: Arc::clone(&like.rail_ends),
            platform_rails: Arc::clone(&like.platform_rails),
            rules: Arc::clone(&like.rules),
            stands: PropStands::new(&layout, bounds),
            shapes: 0,
            doors: Shared::new(DoorLeaves::new(&layout)),
            first_ramp: like.first_ramp,
            first_top: like.first_top,
            first_lid: like.first_lid,
            ladder_normals: Arc::clone(&like.ladder_normals),
            bounds,
            grid: like.grid.sharing(),
            rail_grid: like.rail_grid.sharing(),
            gone: like.gone.clone(),
            rail_gone: like.rail_gone.clone(),
            honoured_collapsed: Vec::new(),
            honoured_broken: Vec::new(),
            honoured_pose: None,
            honoured_by_match: Vec::new(),
            areas: Arc::clone(&like.areas),
            bottoms: Arc::clone(&like.bottoms),
            tops: like.tops.clone(),
            level_rects: Arc::clone(&like.level_rects),
            floors: Arc::clone(&like.floors),
            floor_clearances: Arc::clone(&like.floor_clearances),
            fallen: FallenFunnels::new(Arc::clone(&layout)),
            lifts: LiftCars::new(&layout),
            levels: Arc::clone(&like.levels),
            layout,
        }
    }

    /// Holds nothing else, so a resumed match stands on the same ship; `stood`: only changed crates.
    pub fn honour(
        &mut self,
        pose: &Arc<ShipPose>,
        broken: Option<&[i32]>,
        props: Option<&[PropState]>,
        stood: bool,
    ) {
        let broken = broken.unwrap_or(&[]);
        let props = props.unwrap_or(&[]);

        // A pose never changes once handed in, and the cargo honours many times a tick.
        let same_pose = self
            .honoured_pose
            .as_ref()
            .is_some_and(|honoured| Arc::ptr_eq(honoured, pose));
        if !same_pose || broken != self.honoured_by_match.as_slice() {
            self.honoured_pose = Some(Arc::clone(pose));
            self.doors.borrow_mut().honour(pose);
            let fell = self.fallen.honour(pose);
            if fell {
                self.shapes += 1;
                for surface in self.first_top..self.first_lid {
                    let top = self.blocker_ref(surface).top;
                    self.tops[surface as usize] = self.fallen.top_of(surface - self.first_top, top);
                }
            }

            // `shapes` keeps still: only what stands on a car rides it, and that never rests.
            if self.lifts.honour(pose) || fell {
                for (car, floor) in self.lifts.floors() {
                    self.tops[(self.first_top + car) as usize] = floor;
                }
            }

            self.honoured_by_match = broken.to_vec();
            let mut failed = pose.broken_railings.clone();
            failed.extend_from_slice(broken);
            if self.mask(&pose.collapsed, failed) {
                self.shapes += 1;
            }
        }

        if !stood {
            self.stands.stand_all(props);
            return;
        }

        for crate_ in props {
            self.stands.stand(crate_);
        }
    }

    /// Whether anything changed.
    fn mask(&mut self, collapsed: &[String], failed: Vec<i32>) -> bool {
        if collapsed == self.honoured_collapsed.as_slice() && failed == self.honoured_broken {
            return false;
        }

        self.honoured_collapsed = collapsed.to_vec();
        self.honoured_broken = failed;
        self.gone.fill(0);
        self.rail_gone.fill(0);
        let first_top = self.first_top;
        for platform in 0..self.platforms.len() {
            if !collapsed.contains(&self.platforms[platform].name) {
                continue;
            }

            self.gone[platform] = 1;
            let under_it = self.platforms[platform].area.grow(ShipPlatform::EDGE);
            for surface in first_top..self.count() {
                if SimMath::is_equal_approx(
                    self.blocker_ref(surface).top,
                    self.platforms[platform].height,
                ) && under_it.encloses(self.area(surface))
                {
                    self.gone[surface as usize] = 1;
                }
            }
        }

        for index in 0..self.railings.len() {
            let platform = self.railings[index].platform as usize;
            if self.honoured_broken.contains(&(index as i32)) || self.gone[platform] == 1 {
                self.rail_gone[index] = 1;
            }
        }

        true
    }

    /// The crates' lids are numbered after these.
    pub fn count(&self) -> i32 {
        (self.platforms.len() + self.ramps.len() + self.blockers.len()) as i32
    }

    pub fn platform_count(&self) -> i32 {
        self.platforms.len() as i32
    }

    pub fn is_ramp(&self, surface: i32) -> bool {
        surface >= self.first_ramp && surface < self.first_top
    }

    pub fn ramp(&self, surface: i32) -> Option<&ShipRamp> {
        self.is_ramp(surface)
            .then(|| &self.ramps[(surface - self.first_ramp) as usize])
    }

    fn is_blocker_top(&self, surface: i32) -> bool {
        surface >= self.first_top && surface < self.first_lid
    }

    pub fn ramp_surface(&self, ramp: i32) -> i32 {
        self.platforms.len() as i32 + ramp
    }

    pub fn height_at(&self, surface: i32, ship_point: Vec3) -> f64 {
        if surface >= self.first_lid {
            return self.stands.top(surface - self.first_lid);
        }

        if surface >= self.first_top {
            return self.tops[surface as usize];
        }

        if surface >= self.first_ramp {
            return self.ramps[(surface - self.first_ramp) as usize]
                .height_at(ship_point.x, ship_point.z);
        }

        // None (-1) reads from the end, her last platform, as Godot does (WetMatchGoldenTests).
        let index = if surface < 0 {
            self.platforms.len() as i32 + surface
        } else {
            surface
        };
        self.platforms[index as usize].height
    }

    /// The highest within a step up or down; None when it falls.
    pub fn under(&self, ship_point: Vec3, step: f64, except_prop: i32) -> i32 {
        let mut best = Self::NONE;
        let mut best_height = f64::NEG_INFINITY;
        let x = ship_point.x;
        let z = ship_point.z;

        // Written out for level rectangles: the bots ask this at every step they probe.
        let cell = self.grid.cell_at(Vec2::new(x, z)) as usize;
        let floors = &self.floors[cell];
        for (index, &floor_surface) in floors.iter().enumerate() {
            if self.tops[floor_surface as usize] == ship_point.y
                && step < self.floor_clearances[cell][index]
                && self.gone[floor_surface as usize] == 0
                && self.areas[floor_surface as usize].covers(x, z)
            {
                best = floor_surface;
                best_height = ship_point.y;
                break;
            }
        }

        if best == Self::NONE {
            let near = self.grid.near_shared(
                Rect2::from_xywh(x, z, 0.0, 0.0),
                ship_point.y - step,
                ship_point.y + step,
            );
            for &surface in near.iter() {
                let index = surface as usize;
                if self.gone[index] == 1 {
                    continue;
                }

                let height = if self.level_rects[index] == 1 {
                    if !self.areas[index].covers(x, z) {
                        continue;
                    }

                    self.tops[index]
                } else if self.contains(surface, ship_point) {
                    self.height_at(surface, ship_point)
                } else {
                    continue;
                };

                if SimMath::abs(height - ship_point.y) <= step && height > best_height {
                    best = surface;
                    best_height = height;
                }
            }
        }

        self.or_lid(ship_point, step, except_prop, best, best_height)
    }

    /// Under()'s last word: a crate's lid higher within a step beats her own surface.
    pub(crate) fn or_lid(
        &self,
        ship_point: Vec3,
        step: f64,
        except_prop: i32,
        mut best: i32,
        mut best_height: f64,
    ) -> i32 {
        let x = ship_point.x;
        let z = ship_point.z;
        let mut under_props = Vec::new();
        self.stands
            .near_into(&mut under_props, x, z, 0.0, except_prop);
        for &prop in &under_props {
            if self.stands.lids[prop as usize] == 0 || !self.stands.covers(prop, x, z) {
                continue;
            }

            let height = self.stands.top(prop);
            if SimMath::abs(height - ship_point.y) <= step && height > best_height {
                best = self.first_lid + prop;
                best_height = height;
            }
        }

        best
    }

    /// None: the sea.
    pub fn landing(&self, ship_point: Vec3, except_prop: i32) -> i32 {
        self.highest_at_or_below(
            ship_point,
            self.first_lid + self.stands.count(),
            except_prop,
        )
    }

    /// Lowest underside more than `clearance` over the feet; anything nearer is underfoot.
    pub fn ceiling(&self, ship_point: Vec3, clearance: f64) -> f64 {
        self.lowest_over(ship_point, clearance, 0.0)
    }

    /// Ours: as `ceiling`, a deck's planks and beams under it as deep as they are drawn (ADR 0495).
    pub fn planked_ceiling(&self, ship_point: Vec3, clearance: f64) -> f64 {
        self.lowest_over(ship_point, clearance, self.layout.deck_thickness)
    }

    fn lowest_over(&self, ship_point: Vec3, clearance: f64, planks: f64) -> f64 {
        let mut lowest = self.lifts.roof_over(ship_point);
        let near = self.at(ship_point, ship_point.y + clearance, f64::INFINITY);
        for &surface in near.iter() {
            if self.gone[surface as usize] == 1 || !self.contains(surface, ship_point) {
                continue;
            }

            let mut underside = self.underside(surface, ship_point, 0.0);
            if surface < self.first_ramp {
                underside -= planks;
            }
            if underside > ship_point.y + clearance {
                lowest = SimMath::min(lowest, underside);
            }
        }

        lowest
    }

    /// Ours: as `ceiling`, a fallen funnel's underside too.
    pub fn ceiling_or_funnel(&self, ship_point: Vec3, clearance: f64) -> f64 {
        let ceiling = self.ceiling(ship_point, clearance);
        SimMath::min(ceiling, self.fallen.over(ship_point, clearance))
    }

    /// As `ceiling`, of every underside within `reach` of the point: a body's, not its middle's.
    pub fn ceiling_by(&self, ship_point: Vec3, clearance: f64, reach: f64) -> f64 {
        let around = Rect2::from_xywh(ship_point.x, ship_point.z, 0.0, 0.0).grow(reach);
        let floor = ship_point.y + clearance;
        let near = self.grid.near_shared(around, floor, f64::INFINITY);
        let mut lowest = self.lifts.roof_over(ship_point);
        for &surface in near.iter() {
            let underside = self.underside(surface, ship_point, reach);
            let there =
                self.gone[surface as usize] != 1 && self.reaches(surface, ship_point, reach);
            if there && underside > floor {
                lowest = SimMath::min(lowest, underside);
            }
        }

        lowest
    }

    /// Within `reach` of where a stair open beneath comes down too low for a body on its feet.
    pub fn by_stairs_foot(&self, feet: Vec3, reach: f64, rules: &BrawlRules) -> bool {
        let point = Vec2::new(feet.x, feet.z);
        let around = Rect2::new(point, Vec2::ZERO).grow(reach);
        let (step, head) = (feet.y + rules.step_height, feet.y + rules.body_height);
        let near = self.grid.near_shared(around, step, head);
        near.iter().any(|&surface| {
            let Some(ramp) = self.ramp(surface).filter(|ramp| ramp.open) else {
                return false;
            };
            let low = ramp.too_low_for(head);
            let closest = point.clamp(low.position, low.end());
            point.distance_to(closest) < reach
                && ramp.height_at(closest.x, closest.y) > step
                && ramp.base() < head
        })
    }

    fn reaches(&self, surface: i32, ship_point: Vec3, reach: f64) -> bool {
        let point = Vec2::new(ship_point.x, ship_point.z);
        if surface >= self.first_top && self.blocker_ref(surface).shape == BlockerShape::Cylinder {
            let blocker = self.blocker_ref(surface);
            return point.distance_to(blocker.centre) <= blocker.radius + reach;
        }

        let area = self.areas[surface as usize];
        let end = area.end();
        let closest = Vec2::new(
            SimMath::clamp(point.x, area.position.x, end.x),
            SimMath::clamp(point.y, area.position.y, end.y),
        );
        point.distance_to(closest) <= reach
    }

    /// A blocker top's: the highest deck under it (None: the sea); a lift's car's, its landing.
    pub fn footing(&self, surface: i32) -> i32 {
        if surface >= self.first_lid {
            let prop = surface - self.first_lid;
            if self.stands.gone[prop as usize] == 1 {
                return Self::NONE;
            }

            return self.highest_at_or_below(
                self.stands.feet[prop as usize],
                self.first_top,
                Self::NONE,
            );
        }

        if !self.is_blocker_top(surface) {
            return surface;
        }

        if let Some(before) = self.before_lift(surface) {
            return self.platform_at(Vec2::new(before.x, before.z), before.y);
        }

        let area = self.area(surface);
        let middle = area.get_center();
        let at = Vec3::new(middle.x, 0.0, middle.y);
        let half = SimMath::min(area.size.x, area.size.y) * 0.5;
        let across = Vec3::new(half, 0.0, half);
        let top = self.blocker_ref(surface).top;
        let mut best = Self::NONE;
        let mut best_height = f64::NEG_INFINITY;
        let near = self
            .grid
            .near_shared(Rect2::new(middle, Vec2::ZERO), f64::NEG_INFINITY, top);
        for &below in near.iter() {
            if below >= self.first_top {
                break;
            }

            if self.gone[below as usize] == 1 || !self.contains(below, at) {
                continue;
            }

            let height = self.height_at(below, at);
            if height > top || height <= best_height {
                continue;
            }

            if height == top
                && !(self.contains(below, (at - across).held())
                    && self.contains(below, (at + across).held()))
            {
                continue;
            }

            best = below;
            best_height = height;
        }

        best
    }

    /// Start end, then end end; None where either corner of the edge is over no platform.
    pub fn joins(&self, ramp_surface_id: i32) -> Vec<i32> {
        let ramp = &self.ramps[(ramp_surface_id - self.platforms.len() as i32) as usize];
        let mut joined = vec![0; 2];
        for end in 0..2 {
            let edge = ramp.end_edge(end);
            let height = if end == 0 {
                ramp.start_height
            } else {
                ramp.end_height
            };
            let mut found = self.platform_at(edge[0].lerp(edge[1], 0.5), height);
            if self.platform_at(edge[0], height) == Self::NONE
                || self.platform_at(edge[1], height) == Self::NONE
            {
                found = Self::NONE;
            }

            joined[end as usize] = found;
        }

        joined
    }

    /// Seams between flat pieces hold nothing; one contact per direction, the deepest.
    pub fn obstacle_contacts(&self, body: &ObstacleBody, into: Option<&[Contact]>) -> Vec<Contact> {
        ObstacleContacts::contacts(self, body, into)
    }

    /// As `obstacle_contacts`, of a body whose foot is not the reference's (ADR 0271, 0275).
    pub fn footed_contacts(&self, body: &ObstacleBody, foot: Foot) -> Vec<Contact> {
        ObstacleContacts::contacts_footed(self, body, foot)
    }

    /// As `obstacle_contacts`, of a box prop: its inner half `half`, the body's radius its corners'.
    pub fn box_contacts(&self, body: &ObstacleBody, half: Vec2) -> Vec<Contact> {
        ObstacleContacts::contacts_wide(self, body, half)
    }

    /// Nothing made: what a bot probing the floor asks.
    pub fn any_obstacle(&self, body: &ObstacleBody) -> bool {
        ObstacleContacts::any(self, body)
    }

    /// Crates, door leaves, fallen funnels: all that is left once decks hold nothing (FloorPlan).
    pub(crate) fn any_moved_obstacle(&self, body: &ObstacleBody) -> bool {
        ObstacleContacts::any_moved(self, body)
    }

    /// RailContacts with no `came_from`, nothing made.
    pub fn any_rail(
        &self,
        ship_point: Vec3,
        radius: f64,
        surface: i32,
        step: f64,
        railing_height: f64,
    ) -> bool {
        RailContacts::any_standing(self, surface, ship_point, radius, step, railing_height)
    }

    /// On a stair, the rails of decks it could step onto; plus any crossed from `came_from`.
    pub fn rail_contacts(
        &self,
        body: &RailBody,
        came_from: Option<Vec2>,
        into: Option<&[Contact]>,
    ) -> Vec<Contact> {
        if let Some(came_from) = came_from {
            if came_from != Vec2::INF {
                return RailContacts::walked(self, body, came_from, into);
            }
        }

        let mut contacts = Vec::new();
        RailContacts::standing(self, body, body.surface, Vec2::INF, &mut contacts);
        PlaneShapes::deepest_per_direction(contacts)
    }

    /// The rails holding a box prop where it stands: each met by the box's reach square to it.
    pub fn box_rail_contacts(&self, body: &RailBody, half: Vec2) -> Vec<Contact> {
        let mut contacts = Vec::new();
        RailContacts::standing_wide(self, body, half, &mut contacts);
        PlaneShapes::deepest_per_direction(contacts)
    }

    /// Only rails met from the side it came from; one per direction.
    pub fn airborne_rail_contacts(
        &self,
        ship_point: Vec3,
        came_from: Vec2,
        radius: f64,
        body_height: f64,
        railing_height: f64,
        _into: Option<&[Contact]>,
    ) -> Vec<Contact> {
        let high = (body_height, railing_height);
        self.airborne_box_rail_contacts(ship_point, came_from, radius, Vec2::ZERO, high)
    }

    /// As `airborne_rail_contacts`, of a box of inner half `half`; `high`: its and a railing's.
    pub fn airborne_box_rail_contacts(
        &self,
        ship_point: Vec3,
        came_from: Vec2,
        radius: f64,
        half: Vec2,
        (body_height, railing_height): (f64, f64),
    ) -> Vec<Contact> {
        let mut contacts = Vec::new();
        let point = Vec2::new(ship_point.x, ship_point.z);
        let out = Vec2::new(radius, radius) + half;
        let box_ = Rect2::new(point - out, out * 2.0);
        let low = ship_point.y - railing_height;
        let near = self
            .rail_grid
            .near_shared(box_, low, ship_point.y + body_height);
        for &index in near.iter() {
            if self.rail_gone[index as usize] == 1 {
                continue;
            }

            let railing = &self.railings[index as usize];
            let deck = self.platforms[railing.platform as usize].height;
            if ship_point.y >= deck + railing_height || ship_point.y + body_height <= deck {
                continue;
            }

            if (came_from - railing.from).dot(self.rail_normals[index as usize]) < 0.0 {
                continue;
            }

            let radius = radius + Self::reach_across(half, self.rail_normals[index as usize]);
            if let Some(contact) = self.rail_contact(index, point, RailReach::square(radius), false)
            {
                contacts.push(contact);
            }
        }

        PlaneShapes::deepest_per_direction(contacts)
    }

    /// How far a box of inner half `half` reaches along `normal` from its middle.
    pub(crate) fn reach_across(half: Vec2, normal: Vec2) -> f64 {
        (SimMath::abs(normal.x) * half.x) + (SimMath::abs(normal.y) * half.y)
    }

    /// Its own spans, a stair's side rails crossed going away, a floor's edge rail going off it.
    pub fn railed(
        &self,
        from_point: Vec3,
        to_point: Vec3,
        surface: i32,
        rules: &BrawlRules,
    ) -> bool {
        let start = Vec2::new(from_point.x, from_point.z);
        let end = Vec2::new(to_point.x, to_point.z);
        if surface >= 0 && surface < self.platform_count() {
            for &index in &self.platform_rails[surface as usize] {
                let railing = &self.railings[index as usize];
                if self.rail_gone[index as usize] == 1 {
                    continue;
                }

                if Geometry2D::segment_intersects_segment(start, end, railing.from, railing.to) {
                    return true;
                }
            }
        }

        let way = end - start;
        let low = SimMath::min(from_point.y, to_point.y);
        let high = SimMath::max(from_point.y, to_point.y) + rules.step_height;
        let stair = self.is_ramp(surface);
        let middle = if stair {
            self.areas[surface as usize].get_center()
        } else {
            Vec2::ZERO
        };
        let bottom = low
            - if stair {
                rules.railing_height
            } else {
                rules.step_height
            };
        let along = self.rail_grid.along_shared(start, end, bottom, high);
        for &index in along.iter() {
            let railing = &self.railings[index as usize];
            if self.rail_gone[index as usize] == 1 || railing.platform == surface {
                continue;
            }

            let deck = self.platforms[railing.platform as usize].height;
            if deck < bottom || deck > high {
                continue;
            }

            if !Geometry2D::segment_intersects_segment(start, end, railing.from, railing.to) {
                continue;
            }

            let normal = self.rail_normals[index as usize];
            let across = way.dot(normal);
            if across < 0.0 && deck >= low - rules.step_height {
                return true;
            }

            if stair && across * (middle - railing.from).dot(normal) < 0.0 {
                return true;
            }
        }

        false
    }

    /// What a shove cannot pass: a blocker counts only if it rises into both bodies.
    pub fn blocked(&self, from_point: Vec3, to_point: Vec3, body_height: f64, step: f64) -> bool {
        let mut hint = Self::NONE;
        self.blocked_hinted(from_point, to_point, body_height, step, &mut hint)
    }

    /// Tries the last blocker found first: the same answer, sooner; the one found is the next hint.
    fn blocked_hinted(
        &self,
        from_point: Vec3,
        to_point: Vec3,
        body_height: f64,
        step: f64,
        hint: &mut i32,
    ) -> bool {
        let start = Vec2::new(from_point.x, from_point.z);
        let end = Vec2::new(to_point.x, to_point.z);
        if *hint != Self::NONE && self.across(*hint, from_point, to_point, body_height, step) {
            return true;
        }

        let feet = SimMath::min(from_point.y, to_point.y) + step;
        let head = SimMath::max(from_point.y, to_point.y) + body_height;
        if self.doors.borrow().crossed(start, end, feet, head)
            || self.fallen.crossed(start, end, feet, head)
        {
            return true;
        }

        let along = self.grid.along_shared(start, end, feet, head);
        for &surface in along.iter() {
            if self.across(surface, from_point, to_point, body_height, step) {
                *hint = surface;
                return true;
            }
        }

        false
    }

    fn across(
        &self,
        surface: i32,
        from_point: Vec3,
        to_point: Vec3,
        body_height: f64,
        step: f64,
    ) -> bool {
        if !self.is_blocker_top(surface) {
            return false;
        }

        let blocker = self.blocker_ref(surface);
        let top = self.rises_to(surface);
        if !PlaneShapes::overlaps(from_point.y, body_height, step, blocker.bottom, top) {
            return false;
        }

        if !PlaneShapes::overlaps(to_point.y, body_height, step, blocker.bottom, top) {
            return false;
        }

        let start = Vec2::new(from_point.x, from_point.z);
        let end = Vec2::new(to_point.x, to_point.z);
        if blocker.shape == BlockerShape::Cylinder {
            let nearest = Geometry2D::get_closest_point_to_segment(blocker.centre, start, end);
            return nearest.distance_to(blocker.centre) < blocker.radius;
        }

        PlaneShapes::segment_meets_rect(start, end, blocker.area)
    }

    /// The gaps between walls, as (start, end) metres from the first point, in order.
    pub fn clear_stretches(
        &self,
        from_point: Vec3,
        to_point: Vec3,
        body_height: f64,
        step: f64,
    ) -> Vec<Vec2> {
        let start = Vec2::new(from_point.x, from_point.z);
        let end = Vec2::new(to_point.x, to_point.z);

        // Godot's 32-bit vectors: walls that meet leave no gap only as those round (Vec2.Held).
        let length = SimMath::round_to_single(start.distance_to(end));
        let mut covered = Vec::new();

        // A blocker the line meets twice covers the same stretch twice: no gap more or less.
        let along = self
            .grid
            .along_shared(start, end, f64::NEG_INFINITY, f64::INFINITY);
        for &surface in along.iter() {
            if !self.is_blocker_top(surface) {
                continue;
            }

            let blocker = self.blocker_ref(surface);
            let top = self.rises_to(surface);
            if !PlaneShapes::overlaps(from_point.y, body_height, step, blocker.bottom, top) {
                continue;
            }

            let span = if blocker.shape == BlockerShape::Cylinder {
                PlaneShapes::segment_in_circle(start, end, blocker.centre, blocker.radius)
            } else {
                PlaneShapes::segment_in_rect(start, end, blocker.area)
            };
            if span.x <= span.y {
                covered.push((span * length).held());
            }
        }

        covered.sort_by(|a, b| Vec2::compare(*a, *b));
        let mut clear = Vec::new();
        let mut reached = 0.0;
        for span in &covered {
            if span.x > reached {
                clear.push(Vec2::new(reached, span.x));
            }

            reached = SimMath::max(reached, span.y);
        }

        if reached < length {
            clear.push(Vec2::new(reached, length));
        }

        clear
    }

    /// Who sees whom: doorways, crates, railings and the bars of a lift's gate are seen through.
    pub fn sees(&self, from_point: Vec3, to_point: Vec3, pose: &ShipPose) -> bool {
        self.in_sight(from_point, to_point, pose, DoorLeaves::hides)
    }

    /// `sees`, but for a lift's gate: nothing passes through its bars.
    pub fn line_of_sight(&self, from_point: Vec3, to_point: Vec3, pose: &ShipPose) -> bool {
        self.in_sight(from_point, to_point, pose, DoorLeaves::crossed)
    }

    fn in_sight(
        &self,
        from_point: Vec3,
        to_point: Vec3,
        pose: &ShipPose,
        shut: impl FnOnce(&DoorLeaves, Vec2, Vec2, f64, f64) -> bool,
    ) -> bool {
        let start = Vec2::new(from_point.x, from_point.z);
        let end = Vec2::new(to_point.x, to_point.z);
        let low = SimMath::min(from_point.y, to_point.y);
        let high = SimMath::max(from_point.y, to_point.y);
        if shut(&self.doors.borrow(), start, end, low, high)
            || self.fallen.crossed(start, end, low, high)
        {
            return false;
        }

        // One hider is enough, in any order: no list gathered (ADR 0015).
        let reach = Rect2::new(start, Vec2::ZERO).expand(end);
        let hidden = self.grid.any_along(start, end, low, high, |surface| {
            self.hides(surface, from_point, to_point, reach, pose)
        });
        !hidden
    }

    fn hides(
        &self,
        surface: i32,
        from_point: Vec3,
        to_point: Vec3,
        reach: Rect2,
        pose: &ShipPose,
    ) -> bool {
        let start = Vec2::new(from_point.x, from_point.z);
        let end = Vec2::new(to_point.x, to_point.z);
        let low = SimMath::min(from_point.y, to_point.y);
        let high = SimMath::max(from_point.y, to_point.y);
        let index = surface as usize;
        if self.tops[index] <= low || self.bottoms[index] >= high {
            return false;
        }

        let area = self.areas[index];
        if !area.intersects(reach, true) {
            return false;
        }

        if surface < self.platform_count() {
            if pose.collapsed.contains(&self.platforms[index].name) {
                return false;
            }

            if self.bottoms[index] == self.tops[index] {
                // A deck over another is a slab: the line is hidden where it crosses it.
                let share = (self.tops[index] - from_point.y) / (to_point.y - from_point.y);
                return area.has_point(start.lerp(end, share));
            }
        }

        let span = if self.is_round_top(surface) {
            let blocker = self.blocker_ref(surface);
            PlaneShapes::segment_in_circle(start, end, blocker.centre, blocker.radius)
        } else {
            PlaneShapes::segment_in_rect(start, end, area)
        };
        if span.x > span.y {
            return false;
        }

        let first = from_point.lerp(to_point, span.x);
        let last = from_point.lerp(to_point, span.y);
        if let Some(ramp) = self.ramp(surface) {
            let below = |at: Vec3| {
                at.y < self.height_at(surface, at) && at.y > ramp.underside(at.x, at.z, 0.0)
            };
            if below(first) || below(last) {
                return true;
            }

            // Open beneath, its treads are crossed from over them to under them.
            let over = |at: Vec3| at.y >= self.height_at(surface, at);
            return ramp.open && over(first) != over(last);
        }

        SimMath::min(first.y, last.y) < self.tops[index]
            && SimMath::max(first.y, last.y) > self.bottoms[index]
    }

    /// Whether walking straight toward `to_point`, a step at a time, walks off an edge.
    pub fn drops(&self, from_point: Vec3, to_point: Vec3, step: f64) -> bool {
        let start = Vec2::new(from_point.x, from_point.z);
        let end = Vec2::new(to_point.x, to_point.z);
        let samples = SimMath::max_i32(1, SimMath::ceil_to_int(start.distance_to(end) / step));
        let mut feet = from_point.y;
        for index in 1..=samples {
            let at = start.lerp(end, index as f64 / samples as f64);
            let point = Vec3::new(at.x, feet, at.y);
            let surface = self.under(point, step, Self::NONE);
            if surface == Self::NONE {
                let highest = self.landing(Vec3::new(at.x, f64::INFINITY, at.y), Self::NONE);
                return highest == Self::NONE || self.height_at(highest, point) < feet;
            }

            feet = self.height_at(surface, point);
        }

        false
    }

    /// A cell holding no more than CellMap.Dry is dry: its floor is not wet by a last bit.
    pub fn wet(&self, ship_point: Vec3, pose: &ShipPose) -> bool {
        let height = pose.world_height(ship_point);

        // Over every water there is, no cell to look for (ShipPose.WetAt).
        if height >= pose.highest_water() {
            return false;
        }

        pose.wet_at(ship_point, height, pose.cell_at(ship_point))
    }

    /// At its middle.
    pub fn flooded(&self, surface: i32, pose: &ShipPose) -> bool {
        self.wet(self.centre(surface), pose)
    }

    /// Lowest corner, read in the middle's cell (a room's area reaches its walls' middles).
    pub fn floor_wet(&self, area: Rect2, height: f64, pose: &ShipPose) -> bool {
        let end = area.end();
        let mut lowest = Vec3::new(area.position.x, height, area.position.y);
        let mut lowest_world = pose.world_height(lowest);
        let corners = [
            Vec2::new(end.x, area.position.y),
            end,
            Vec2::new(area.position.x, end.y),
        ];
        for corner in corners {
            let at = Vec3::new(corner.x, height, corner.y);
            let world = pose.world_height(at);
            if world < lowest_world {
                lowest = at;
                lowest_world = world;
            }
        }

        let middle = area.get_center();

        // Held as Godot's Vector3: a floor at its cell's own floor lies in it, not the one under.
        pose.wet_at(
            lowest,
            lowest_world,
            pose.cell_at(Vec3::new(middle.x, height, middle.y).held()),
        )
    }

    /// At its middle.
    pub fn world_height(&self, surface: i32, pose: &ShipPose) -> f64 {
        pose.world_height(self.centre(surface))
    }

    /// Still standing, by its middle; ties to the lower number.
    pub fn highest_platform(&self, pose: &ShipPose) -> i32 {
        let mut best = Self::NONE;
        let mut best_height = f64::NEG_INFINITY;
        for platform in 0..self.platform_count() {
            if pose
                .collapsed
                .contains(&self.platforms[platform as usize].name)
            {
                continue;
            }

            let height = self.world_height(platform, pose);
            if height > best_height {
                best = platform;
                best_height = height;
            }
        }

        best
    }

    /// Every surface still standing more than `depth` under the sea, all over: she is gone.
    pub fn sunk(&self, pose: &ShipPose, depth: f64) -> bool {
        for surface in 0..self.count() {
            if self.gone[surface as usize] == 1 {
                continue;
            }

            let area = self.area(surface);
            for corner in area.corners() {
                let mut at = Vec3::new(corner.x, 0.0, corner.y);
                at = at.with_y(self.height_at(surface, at));
                if pose.world_height(at) > -depth {
                    return false;
                }
            }
        }

        true
    }

    /// Up a ladder in reach, else over an edge within `climb_reach`; never through a ceiling.
    pub fn climb_out(
        &self,
        feet: Vec3,
        toward: Vec2,
        pose: &ShipPose,
        rules: &BrawlRules,
        climb_reach: f64,
    ) -> Option<Climb> {
        let radius = rules.body_radius;
        let step = rules.step_height;
        let point = Vec2::new(feet.x, feet.z);
        for (index, ladder) in self.layout.ladders.iter().enumerate() {
            let normal = self.ladder_normals[index];
            if self.gone[ladder.platform as usize] == 1 || toward.dot(normal) <= 0.0 {
                continue;
            }

            let at = self
                .layout
                .ladder_hold(ladder, point, pose.water_height(feet) + climb_reach);
            if (at - point).dot(normal) <= 0.0 || point.distance_to(at) > radius * 2.0 {
                continue;
            }

            let ladder_top = self.platforms[ladder.platform as usize].height;
            if ladder_top <= feet.y + step {
                continue;
            }

            let edge = Geometry2D::get_closest_point_to_segment(point, ladder.from, ladder.to);
            let up = |edge: Vec2| {
                let stand = edge + (normal * radius * 2.0);
                self.standing(feet, stand, ladder_top, pose, rules)
            };
            // Ours: on the ladder, not off its end by as far as it is reached from.
            let on = (rules.foot_round > 0.0).then(|| {
                let inset = (ladder.to - ladder.from).limit_length(radius);
                let (from, to) = (ladder.from + inset, ladder.to - inset);
                Geometry2D::get_closest_point_to_segment(point, from, to)
            });
            if let Some(mut climb) = on.and_then(up).or_else(|| up(edge)) {
                climb.aim = self
                    .layout
                    .ladder_aim(ladder, at, climb.stand, radius * 2.0);
                return Some(climb);
            }
        }

        let limit = pose.water_height(feet) + climb_reach;
        let ledge_by = |over: f64| {
            let probe = point + (toward * ((radius * 2.0) + over));
            let ledge = self.landing(Vec3::new(probe.x, limit, probe.y), Self::NONE);
            (probe, ledge)
        };
        // None, or a floor of hers under it: no ledge to climb onto yet.
        let short = |(probe, ledge): (Vec2, i32)| {
            ledge == Self::NONE
                || self.height_at(ledge, Vec3::new(probe.x, 0.0, probe.y)) <= feet.y + step
        };
        let mut over = 0.0;
        let (mut probe, mut ledge) = ledge_by(over);
        // Ours: her side stands out past her deck's edge, and it is her side a swimmer is held at.
        let beside = || self.her_side(feet, radius + Self::BESIDE, step, rules.body_height);
        if short((probe, ledge)) && rules.foot_round > 0.0 && beside().is_some() {
            while short((probe, ledge)) && over < Self::FLARE {
                over += radius * 0.5;
                (probe, ledge) = ledge_by(over);
            }
        }
        if ledge == Self::NONE || self.contains(ledge, feet) {
            return None;
        }

        let top = self.height_at(ledge, Vec3::new(probe.x, 0.0, probe.y));
        if top <= feet.y + step || top + rules.body_height > self.ceiling(feet, step) {
            return None;
        }

        let stand = point + (toward * ((radius * 3.0) + over));
        self.standing(feet, stand, top, pose, rules)
    }

    /// Metres the railing or the bulwark on the way to a climb's end stands over its floor.
    pub fn stands_over(&self, from: Vec3, to: Vec3, rules: &BrawlRules) -> f64 {
        let (start, end) = (Vec2::new(from.x, from.z), Vec2::new(to.x, to.z));
        let railed = self.railings.iter().enumerate().any(|(index, railing)| {
            self.rail_gone[index] == 0
                && SimMath::abs(self.platforms[railing.platform as usize].height - to.y)
                    < rules.step_height
                && Geometry2D::segment_intersects_segment(start, end, railing.from, railing.to)
        });
        let rail = if railed { rules.railing_height } else { 0.0 };
        let bulwark = HerSide::top(&self.layout, from)
            .map(|top| top - to.y)
            .filter(|over| {
                (0.0..=Self::FLARE).contains(over) && !HerSide::holds(&self.layout, from)
            });
        SimMath::max(rail, bulwark.unwrap_or(0.0))
    }

    /// The ladder a climb that ends there goes up by.
    pub fn ladder_to(&self, to: Vec3, rules: &BrawlRules) -> Option<&ShipLadder> {
        let stand = Vec2::new(to.x, to.z);
        self.layout.ladders.iter().find(|ladder| {
            let foot = Geometry2D::get_closest_point_to_segment(stand, ladder.from, ladder.to);
            let deck = self.platforms[ladder.platform as usize].height;
            foot.distance_to(stand) <= rules.body_radius * 2.25
                && SimMath::abs(deck - to.y) < rules.step_height
        })
    }

    /// Metres off her side a swimmer still climbs from, and the most it stands past a deck's edge.
    const BESIDE: f64 = 0.15;
    const FLARE: f64 = 1.2;

    /// Her side off a body in the water that no floor of hers is under: over one, it is in her.
    pub fn her_side(&self, feet: Vec3, radius: f64, step: f64, height: f64) -> Option<Contact> {
        let low = feet.y + step;
        let held = HerSide::contact(&self.layout, feet, radius, [low, feet.y + height])?;
        let aboard = self.landing(feet.with_y(low), Self::NONE) != Self::NONE;
        (!aboard && !self.awash_past(feet, held.normal, radius, low)).then_some(held)
    }

    /// An open deck just past her side that a swimmer comes in over: her bulwark holds none off it.
    fn awash_past(&self, feet: Vec3, off: Vec2, radius: f64, low: f64) -> bool {
        let step = low - feet.y;
        let mut inboard = radius;
        while inboard <= radius + Self::FLARE {
            let over = Vec3::new(feet.x - (off.x * inboard), low, feet.z - (off.y * inboard));
            let deck = self.landing(over, Self::NONE);
            if deck != Self::NONE && self.height_at(deck, over) >= feet.y {
                let on = over.with_y(self.height_at(deck, over));
                let open = self.ceiling(on, 0.0) > HerSide::sheer(&self.layout, feet.x);
                return open && !self.blocked(feet, on, step, step);
            }

            inboard += radius * 0.5;
        }

        false
    }

    /// `tried`: a distance already searched in vain from these feet, so nothing nearer is redone.
    pub fn nearest_climb(
        &self,
        feet: Vec3,
        pose: &ShipPose,
        rules: &BrawlRules,
        within: f64,
        climb_reach: f64,
        tried: f64,
    ) -> Option<Climb> {
        let asked = ClimbAsked {
            within,
            climb_reach,
            tried,
            but: &[],
            but_on: Self::NONE,
        };
        self.nearest_climb_but(feet, pose, rules, &asked)
    }

    pub fn nearest_climb_but(
        &self,
        feet: Vec3,
        pose: &ShipPose,
        rules: &BrawlRules,
        asked: &ClimbAsked,
    ) -> Option<Climb> {
        let &ClimbAsked {
            within,
            climb_reach,
            tried,
            but,
            but_on,
        } = asked;
        if tried >= within {
            return None;
        }

        let point = Vec2::new(feet.x, feet.z);
        let mut edges = Vec::new();
        let mut towards = Vec::new();
        let water = pose.water_height(feet);
        for (index, ladder) in self.layout.ladders.iter().enumerate() {
            if self.gone[ladder.platform as usize] == 1 {
                continue;
            }

            let at = self.layout.ladder_hold(ladder, point, water + climb_reach);
            if (at - point).dot(self.ladder_normals[index]) > 0.0 {
                edges.push(at);
                towards.push(self.ladder_normals[index]);
            }
        }

        let box_ = Rect2::new(
            point - Vec2::new(within, within),
            Vec2::new(within, within) * 2.0,
        );
        let near = self
            .grid
            .near_shared(box_, f64::NEG_INFINITY, f64::INFINITY);
        for &surface in near.iter() {
            // A level rectangle out of reach is passed over before its nearest point is sought.
            let index = surface as usize;
            let top = self.tops[index] - water;
            if self.gone[index] == 1
                || (self.level_rects[index] == 1 && (top < -rules.stand_depth || top > climb_reach))
                || self.is_round_top(surface)
            {
                continue;
            }

            let at = self.waterline_point(surface, point, water);
            let above = self.height_at(surface, Vec3::new(at.x, 0.0, at.y)) - water;
            if above < -rules.stand_depth || above > climb_reach || at.is_equal_approx(point) {
                continue;
            }

            edges.push(at);
            towards.push((at - point).normalized());
        }

        // Nearest first, ties to the first found: in a ship awash most of her decks are edges.
        let mut order = Vec::new();
        for (index, edge) in edges.iter().enumerate() {
            let distance = point.distance_to(*edge);
            if distance < within && (distance >= tried || tried.is_nan()) {
                order.push(Vec2::new(distance, index as f64));
            }
        }

        order.sort_by(|a, b| Vec2::compare(*a, *b));

        // Most of the ways out of a swimmer in her flooded rooms lie behind the same wall.
        let mut across = Self::NONE;
        let from = |index: usize| {
            let touching = edges[index] - (towards[index] * rules.body_radius);
            Vec3::new(touching.x, feet.y, touching.y)
        };
        Self::first_way_out(
            order.iter().map(|nearest| nearest.y as usize),
            |index| {
                self.climb_out(from(index), towards[index], pose, rules, climb_reach)
                    .filter(|climb| {
                        climb.surface != but_on
                            && !but
                                .iter()
                                .any(|at| climb.aim.distance_to(*at) < ClimbAsked::BY_IT)
                    })
            },
            |index| {
                let (height, step) = (rules.body_height, rules.step_height);
                self.blocked_hinted(feet, from(index), height, step, &mut across)
            },
        )
    }

    /// Way out asked before the dearer wall: over sunken decks hundreds of edges are none.
    fn first_way_out<W>(
        edges: impl IntoIterator<Item = usize>,
        mut way_out: impl FnMut(usize) -> Option<W>,
        mut walled: impl FnMut(usize) -> bool,
    ) -> Option<W> {
        edges
            .into_iter()
            .find_map(|edge| way_out(edge).filter(|_| !walled(edge)))
    }

    /// Ties to the lower number; lids are numbered last, so `surfaces` short of them skips them.
    pub fn highest_at_or_below(&self, ship_point: Vec3, surfaces: i32, except_prop: i32) -> i32 {
        let over = Vec2::new(ship_point.x, ship_point.z);
        let Some((cell, last)) = self.grid.column_up_to(over, ship_point.y) else {
            return self.highest_scanned(ship_point, surfaces, except_prop);
        };

        // Level ones come highest first: the first that holds the point is the highest.
        let column = self.level_column(cell);
        let mut best = Self::NONE;
        let mut best_height = f64::NEG_INFINITY;
        let holds = |surface: i32, band: i32| {
            surface < surfaces
                && band <= last
                && self.gone[surface as usize] == 0
                && self.contains(surface, ship_point)
        };
        for level in column.at_or_below(ship_point.y) {
            if !holds(level.surface, level.band) {
                continue;
            }

            if level.top <= ship_point.y && level.top > best_height {
                best = level.surface;
                best_height = level.top;
            }

            break;
        }

        // Stairs and funnel-borne blockers; a shared height goes to the lower number, as a scan.
        for other in column.others.iter() {
            if !holds(other.surface, other.band) {
                continue;
            }

            let height = self.height_at(other.surface, ship_point);
            let lower = height == best_height && best != Self::NONE && other.surface < best;
            if height <= ship_point.y && (height > best_height || lower) {
                best = other.surface;
                best_height = height;
            }
        }

        if surfaces <= self.first_lid {
            return best;
        }

        for prop in self
            .stands
            .near(ship_point.x, ship_point.z, 0.0, except_prop)
        {
            let lid = self.first_lid + prop;
            if self.stands.lids[prop as usize] == 0 || !self.contains(lid, ship_point) {
                continue;
            }

            if lid >= surfaces {
                break;
            }

            let height = self.height_at(lid, ship_point);
            if height <= ship_point.y && height > best_height {
                best = lid;
                best_height = height;
            }
        }

        best
    }

    /// What the column search is held to, and the answer where the grid hands all (`scan_over`).
    pub fn highest_scanned(&self, ship_point: Vec3, surfaces: i32, except_prop: i32) -> i32 {
        let mut best = Self::NONE;
        let mut best_height = f64::NEG_INFINITY;
        let mut near = self.at(ship_point, f64::NEG_INFINITY, ship_point.y);
        if surfaces > self.first_lid {
            near = self.with_lids(near, ship_point, except_prop);
        }

        for &surface in near.iter() {
            if surface >= surfaces {
                break;
            }

            if (surface < self.first_lid && self.gone[surface as usize] == 1)
                || !self.contains(surface, ship_point)
            {
                continue;
            }

            let height = self.height_at(surface, ship_point);
            if height <= ship_point.y && height > best_height {
                best = surface;
                best_height = height;
            }
        }

        best
    }

    /// Read off her layout the first time it is asked, by the tops surfaces were built to.
    fn level_column(&self, cell: i32) -> &Column {
        self.levels.column(cell, || {
            let mut levels = Vec::new();
            let mut others = Vec::new();
            for &surface in self.grid.in_cell_list(cell) {
                let top = self.built_top(surface);
                let band = self.grid.first_band(self.bottoms[surface as usize], top);
                let bears =
                    surface >= self.first_top && self.fallen.bears(surface - self.first_top);
                if bears || self.is_car(surface) || self.is_ramp(surface) {
                    others.push(Sloped { surface, band });
                } else {
                    levels.push(Level { top, surface, band });
                }
            }

            Column::new(levels, others)
        })
    }

    /// A blocker's own, whatever funnel has come down on it since.
    fn built_top(&self, surface: i32) -> f64 {
        if surface >= self.first_top {
            return self.blocker_ref(surface).top;
        }

        if surface >= self.first_ramp {
            let ramp = &self.ramps[(surface - self.first_ramp) as usize];
            return SimMath::max(ramp.start_height, ramp.end_height);
        }

        self.platforms[surface as usize].height
    }

    /// What a test counts.
    #[doc(hidden)]
    pub fn level_columns_read(&self) -> usize {
        self.levels.read()
    }

    /// Pushes onto its platform's side (off it when `off`); None when clear of its span.
    pub fn rail_contact(
        &self,
        index: i32,
        point: Vec2,
        reach: RailReach,
        off: bool,
    ) -> Option<Contact> {
        let radius = reach.radius;
        let railing = &self.railings[index as usize];
        let offset = point - railing.from;
        let normal = if off {
            -self.rail_normals[index as usize]
        } else {
            self.rail_normals[index as usize]
        };

        // Clear of its line first: most railings a body is asked about are.
        let inside = offset.dot(normal);
        if SimMath::abs(inside) >= radius {
            return None;
        }

        let span = railing.to - railing.from;
        let along = offset.dot(span) / span.length_squared();
        if along < 0.0 || along > 1.0 {
            let end = usize::from(along > 1.0);
            return (reach.bevel > 0.0)
                .then(|| self.rail_corner(index, end, point, radius))
                .flatten();
        }

        let held = self.rail_reach(index, point, reach);
        if held < radius {
            return (inside < held).then(|| Contact::new(normal, held - inside, index));
        }

        Some(Contact::new(normal, radius - inside, index))
    }

    /// Past an end joined to another railing's, past that one's too: their corner is round (ADR 0275).
    fn rail_corner(&self, index: i32, end: usize, point: Vec2, radius: f64) -> Option<Contact> {
        let RailEnd::Joined(other) = self.rail_ends[index as usize][end] else {
            return None;
        };

        let railing = &self.railings[index as usize];
        let corner = if end == 0 { railing.from } else { railing.to };
        let joined = &self.railings[other as usize];
        let span = joined.to - joined.from;
        let along = (point - joined.from).dot(span) / span.length_squared();
        if (0.0..=1.0).contains(&along) || self.rail_gone[other as usize] == 1 {
            return None;
        }

        let offset = point - corner;
        let distance = offset.length();
        (distance > 0.0 && distance < radius)
            .then(|| Contact::new(offset / distance, radius - distance, index))
    }

    /// How far it holds a body there: its radius; one that came in by a free end, less (ADR 0275).
    pub(crate) fn rail_reach(&self, index: i32, point: Vec2, reach: RailReach) -> f64 {
        let RailReach {
            radius,
            bevel,
            came,
        } = reach;
        // An end joined to a railing since broken is free.
        let [from, to] = self.rail_ends[index as usize].map(|end| match end {
            RailEnd::Free => true,
            RailEnd::Joined(other) => self.rail_gone[other as usize] == 1,
            RailEnd::Met => false,
        });
        if bevel <= 0.0 || came == Vec2::INF || !(from || to) {
            return radius;
        }

        let railing = &self.railings[index as usize];
        let span = railing.to - railing.from;
        let length = span.length();
        let along = (point - railing.from).dot(span) / length;
        let came_along = (came - railing.from).dot(span) / length;
        let mut from_end = f64::INFINITY;
        let mut came_from_end = f64::INFINITY;
        if from {
            from_end = along;
            came_from_end = came_along;
        }

        if to && length - along < from_end {
            from_end = length - along;
            came_from_end = length - came_along;
        }

        if from_end >= bevel {
            return radius;
        }

        // Past the end a tick ago, or already nearer her line than a body walked into her gets.
        let across = SimMath::abs((came - railing.from).dot(self.rail_normals[index as usize]));
        let by_the_end = came_from_end < 0.0 || across < radius - RAIL_HELD;
        if !by_the_end {
            return radius;
        }

        radius * SimMath::max(from_end, 0.0) / bevel
    }

    /// A funnel or a mast: nothing a swimmer climbs onto.
    fn is_round_top(&self, surface: i32) -> bool {
        self.is_blocker_top(surface) && self.blocker_ref(surface).shape != BlockerShape::Box
    }

    /// A fallen funnel's where it broke off (`FallenFunnels::top_of`); a lift's car's, its floor.
    fn blocker_top(&self, blocker: usize) -> f64 {
        self.tops[self.first_top as usize + blocker]
    }

    /// `blocker_top` for the blockers of `layout`: their data's own where these surfaces are another's.
    pub fn tops_of(&self, layout: &Arc<ShipLayout>) -> impl Fn(usize, f64) -> f64 + '_ {
        let same = Arc::ptr_eq(&self.layout, layout);
        move |blocker, top| match same {
            true => self.blocker_top(blocker),
            false => top,
        }
    }

    /// Whose car's floor it is, numbered in ShipLayout.lifts.
    pub fn lift_of(&self, surface: i32) -> Option<usize> {
        self.is_blocker_top(surface)
            .then(|| self.lifts.lift_of(surface - self.first_top))
            .flatten()
    }

    /// Whether it is the floor of a lift's car: it may move at any tick.
    pub fn is_car(&self, surface: i32) -> bool {
        self.lift_of(surface).is_some()
    }

    /// Where the way out of a lift leads: before its gate, at the landing its car is nearest.
    pub fn before_lift(&self, surface: i32) -> Option<Vec3> {
        self.is_blocker_top(surface)
            .then(|| self.lifts.landing_of(surface - self.first_top))
            .flatten()
    }

    /// A blocker as built, but for a lift's car.
    fn rises_to(&self, surface: i32) -> f64 {
        if self.is_car(surface) {
            self.tops[surface as usize]
        } else {
            self.blocker_ref(surface).top
        }
    }

    pub fn layout(&self) -> &Arc<ShipLayout> {
        &self.layout
    }

    pub(crate) fn blocker_ref(&self, surface: i32) -> &ShipBlocker {
        &self.blockers[(surface - self.first_top) as usize]
    }

    /// Shallower than stand_depth, nothing holding it back, never wedged by a railing.
    pub(crate) fn standing(
        &self,
        feet: Vec3,
        stand: Vec2,
        top: f64,
        pose: &ShipPose,
        rules: &BrawlRules,
    ) -> Option<Climb> {
        let step = rules.step_height;
        let mut at = self.off_railings(Vec3::new(stand.x, top, stand.y), rules);
        let surface = if at == Vec3::INF {
            Self::NONE
        } else {
            self.under(at, step, Self::NONE)
        };
        if surface == Self::NONE || self.is_round_top(surface) {
            return None;
        }

        at = at.with_y(self.height_at(surface, at));
        if pose.water_height(at) - at.y >= rules.stand_depth {
            return None;
        }

        if self.any_obstacle(&ObstacleBody {
            ship_point: at,
            radius: rules.body_radius,
            body_height: rules.body_height,
            step,
            except_prop: Self::NONE,
            crawl_height: f64::INFINITY,
            crawl_reach: -1.0,
            there: false,
        }) {
            return None;
        }

        if self.blocked(Vec3::new(feet.x, at.y, feet.z), at, rules.body_height, step) {
            return None;
        }

        Some(Climb::new(at, surface))
    }

    /// As railings would move it the tick it stands; Vec3::INF if one still holds past body_give.
    fn off_railings(&self, mut at: Vec3, rules: &BrawlRules) -> Vec3 {
        let step = rules.step_height;
        for moved in 0..2 {
            let surface = self.under(at, step, Self::NONE);
            let feet = Vec3::new(
                at.x,
                if surface == Self::NONE {
                    at.y
                } else {
                    self.height_at(surface, at)
                },
                at.z,
            );
            let contacts = self.rail_contacts(
                &RailBody {
                    ship_point: feet,
                    radius: rules.body_radius,
                    surface,
                    step,
                    railing_height: rules.railing_height,
                    near: false,
                    bevel: 0.0,
                },
                None,
                None,
            );
            for contact in &contacts {
                if moved == 1 && contact.depth > rules.body_give {
                    return Vec3::INF;
                }

                // Held as Godot's Vector3: clear of the railing, not a last digit in.
                at = Vec3::new(
                    at.x + (contact.normal.x * contact.depth),
                    at.y,
                    at.z + (contact.normal.y * contact.depth),
                )
                .held();
            }
        }

        at
    }

    /// On a ramp, moved along it to where it meets the water when it can.
    fn waterline_point(&self, surface: i32, point: Vec2, water: f64) -> Vec2 {
        let area = self.area(surface);
        let at = point.clamp(area.position, area.end());
        if !self.is_ramp(surface) {
            return at;
        }

        let ramp = &self.ramps[(surface - self.platform_count()) as usize];
        let axis = if ramp.axis == RampAxis::X { 0 } else { 1 };
        let share = (water - ramp.start_height) / (ramp.end_height - ramp.start_height);
        at.with(
            axis,
            area.position[axis] + (area.size[axis] * SimMath::clamp(share, 0.0, 1.0)),
        )
    }

    fn platform_at(&self, point: Vec2, height: f64) -> i32 {
        for (index, platform) in self.platforms.iter().enumerate() {
            if SimMath::is_equal_approx(platform.height, height)
                && platform.contains(point.x, point.y)
            {
                return index as i32;
            }
        }

        Self::NONE
    }

    fn at(&self, ship_point: Vec3, bottom: f64, top: f64) -> Arc<Vec<i32>> {
        self.grid.near_shared(
            Rect2::from_xywh(ship_point.x, ship_point.z, 0.0, 0.0),
            bottom,
            top,
        )
    }

    /// The list itself when no lid is over the point, as mostly none is.
    fn with_lids(&self, near: Arc<Vec<i32>>, ship_point: Vec3, except_prop: i32) -> Arc<Vec<i32>> {
        let mut found: Option<Vec<i32>> = None;
        for prop in self
            .stands
            .near(ship_point.x, ship_point.z, 0.0, except_prop)
        {
            if self.stands.lids[prop as usize] == 0
                || !self.stands.covers(prop, ship_point.x, ship_point.z)
            {
                continue;
            }

            // near may be a cell of the index itself: never add to it.
            found
                .get_or_insert_with(|| near.to_vec())
                .push(self.first_lid + prop);
        }

        match found {
            Some(found) => Arc::new(found),
            None => near,
        }
    }

    fn area(&self, surface: i32) -> Rect2 {
        area_of(
            &self.platforms,
            &self.ramps,
            &self.blockers,
            self.first_ramp,
            self.first_top,
            surface,
        )
    }

    fn contains(&self, surface: i32, ship_point: Vec3) -> bool {
        if surface >= self.first_lid {
            return self
                .stands
                .covers(surface - self.first_lid, ship_point.x, ship_point.z);
        }

        if surface >= self.first_top && self.blocker_ref(surface).shape == BlockerShape::Cylinder {
            let blocker = self.blocker_ref(surface);
            return Vec2::new(ship_point.x, ship_point.z).distance_to(blocker.centre)
                <= blocker.radius;
        }

        self.areas[surface as usize].covers(ship_point.x, ship_point.z)
    }

    /// A deck is a slab at its height, a ramp a solid wedge down to its base or open beneath.
    fn underside(&self, surface: i32, at: Vec3, reach: f64) -> f64 {
        if let Some(ramp) = self.ramp(surface) {
            return ramp.underside(at.x, at.z, reach);
        }

        if surface >= self.first_ramp {
            return self.bottoms[surface as usize];
        }

        self.platforms[surface as usize].height
    }

    fn centre(&self, surface: i32) -> Vec3 {
        let middle = self.area(surface).get_center();
        let point = Vec3::new(middle.x, 0.0, middle.y);

        // Rounded to f32 as Godot holds it: that decides the cell of a middle on a cell's floor.
        point.with_y(self.height_at(surface, point)).held()
    }
}

/// The edge's unit normal pointing onto the platform.
fn onto(platforms: &[ShipPlatform], platform: i32, from: Vec2, to: Vec2) -> Vec2 {
    let mut normal = (to - from).normalized().orthogonal();
    if (platforms[platform as usize].area.get_center() - from).dot(normal) < 0.0 {
        normal = -normal;
    }

    normal
}

/// A round blocker's is its square.
fn area_of(
    platforms: &[ShipPlatform],
    ramps: &[ShipRamp],
    blockers: &[ShipBlocker],
    first_ramp: i32,
    first_top: i32,
    surface: i32,
) -> Rect2 {
    if surface >= first_ramp && surface < first_top {
        return ramps[(surface - first_ramp) as usize].area;
    }

    if surface >= first_top {
        let blocker = &blockers[(surface - first_top) as usize];
        if blocker.shape == BlockerShape::Box {
            return blocker.area;
        }

        let corner = blocker.centre - Vec2::new(blocker.radius, blocker.radius);
        return Rect2::new(corner, Vec2::new(blocker.radius, blocker.radius) * 2.0);
    }

    platforms[surface as usize].area
}

/// A deck over a lower one is a slab; over none, the hull's top, solid all the way down.
fn platform_bottom(platforms: &[ShipPlatform], platform: i32) -> f64 {
    let deck = &platforms[platform as usize];
    if deck.slab {
        return deck.height;
    }

    for other in platforms {
        if other.height < deck.height && other.area.intersects(deck.area, false) {
            return deck.height;
        }
    }

    f64::NEG_INFINITY
}

#[cfg(test)]
mod tests {
    use super::Surfaces;

    #[test]
    fn a_wall_is_looked_for_only_before_a_way_out() {
        let ways = [None, None, Some("walled"), None, Some("open"), Some("past")];
        let mut asked = Vec::new();
        let mut looked = Vec::new();
        let found = Surfaces::first_way_out(
            0..ways.len(),
            |edge| {
                asked.push(edge);
                ways[edge]
            },
            |edge| {
                looked.push(edge);
                ways[edge] == Some("walled")
            },
        );
        assert_eq!(found, Some("open"));
        assert_eq!(
            asked,
            [0, 1, 2, 3, 4],
            "each edge in order, none past the answer"
        );
        assert_eq!(
            looked,
            [2, 4],
            "no wall looked for before an edge that is no way out"
        );
    }

    #[test]
    fn no_wall_is_looked_for_where_nothing_is_a_way_out() {
        let mut looked = 0;
        let found = Surfaces::first_way_out(
            0..300,
            |_| None::<()>,
            |_| {
                looked += 1;
                false
            },
        );
        assert_eq!(found, None);
        assert_eq!(looked, 0);
    }
}

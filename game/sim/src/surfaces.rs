//! The only door to spatial questions about the ship: standing, landing, holding back, lines of
//! sight, drops, water. Surfaces are numbered platforms, then ramps, then blocker tops, in
//! layout order. What still stands is the pose's to say: only Honour() changes a Surfaces.

use crate::brawl_rules::BrawlRules;
use crate::door_leaves::DoorLeaves;
use crate::fallen_funnels::FallenFunnels;
use crate::floor_clearances::FloorClearances;
use crate::geometry2d::Geometry2D;
use crate::index_rules::IndexRules;
use crate::level_columns::{Column, Level, LevelColumns, Sloped};
use crate::obstacle_contacts::ObstacleContacts;
use crate::plane_shapes::PlaneShapes;
use crate::prop_stands::PropStands;
use crate::prop_state::PropState;
use crate::rail_contacts::RailContacts;
use crate::rect2::Rect2;
use crate::shared::Shared;
use crate::ship_blocker::{BlockerShape, ShipBlocker};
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

/// A body's circle overlapping something that holds it back.
#[derive(Clone, Debug)]
pub struct Contact {
    /// Unit vector in the ship plane (x, z), from what was touched toward the body.
    pub normal: Vec2,
    /// How far the circle reaches into it.
    pub depth: f64,
    /// The layout's railing it is, by index, or -1 for anything else.
    pub railing: i32,
    /// The layout's crate it is, by index — one moves when met hard (Hazards) — or -1.
    pub prop: i32,
}

impl Contact {
    /// C# defaults: span = -1.
    pub fn new(outward: Vec2, overlap: f64, span: i32) -> Self {
        Contact {
            normal: outward,
            depth: overlap,
            railing: span,
            prop: -1,
        }
    }
}

/// A body asked what holds it back (ObstacleContacts): a circle with its feet at a point, so
/// tall, stepping so high, met by no crate `except_prop`; it ducks under `crawl_height` a
/// `crawl_reach` in (-1: its radius), and is `there` already (a slab under it is no edge).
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

/// A body asked which railings hold it back (RailContacts): a circle of a radius with its feet
/// at a point on a surface, stepping so high, the railings so high.
#[derive(Clone, Copy, Debug)]
pub struct RailBody {
    pub ship_point: Vec3,
    pub radius: f64,
    pub surface: i32,
    pub step: f64,
    pub railing_height: f64,
}

/// A way out of the sea: where the climb puts a swimmer's feet, standing, on which surface, and where a swimmer swims for to take it — past its hold on a ladder in under a deck that flares out over it, else where it stands (ClimbOut()).
#[derive(Clone, Debug)]
pub struct Climb {
    pub stand: Vec3,
    pub surface: i32,
    pub aim: Vec3,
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

/// The only door to spatial questions about the ship; see the module.
pub struct Surfaces {
    pub(crate) platforms: Arc<Vec<ShipPlatform>>,
    pub(crate) ramps: Arc<Vec<ShipRamp>>,
    pub(crate) blockers: Arc<Vec<ShipBlocker>>,
    pub(crate) railings: Arc<Vec<ShipRailing>>,
    /// Per railing, the unit normal pointing onto its platform.
    pub(crate) rail_normals: Arc<Vec<Vec2>>,
    /// Per platform, its railings in layout order: a body on a deck meets no other.
    pub(crate) platform_rails: Arc<Vec<Vec<i32>>>,
    /// The layout: her ladders, and where they hang (ShipLayout.LadderAt).
    pub(crate) layout: Arc<ShipLayout>,
    /// The grid's cells this was built on: what a frame built from it is built on too (Faces).
    pub(crate) rules: Arc<IndexRules>,
    /// Where her solid props stand as Honour() was last told (PropKind), on their own grid: Hazards tells it of each crate as it moves.
    pub stands: PropStands,
    /// How many times a pose honoured has changed her for what stands on her: a funnel come down, a deck or a railing gone. A crate at rest is still at rest only while this does not change (Hazards) — and while no door's leaf has slid by it (Doors).
    pub shapes: i32,
    /// The watertight doors, as far shut as the last pose honoured has them.
    pub doors: Shared<DoorLeaves>,
    /// The numbers of the first ramp, the first blocker top and the first crate's lid: every surface before the lids is the ship's own.
    pub(crate) first_ramp: i32,
    pub(crate) first_top: i32,
    pub(crate) first_lid: i32,
    /// Per ladder, the unit normal pointing onto its platform.
    pub(crate) ladder_normals: Arc<Vec<Vec2>>,
    /// The rectangle everything of the layout stands in (SpatialIndex.BoundsOf), found once.
    pub(crate) bounds: Rect2,
    /// The grid of the surfaces, by number, over the layout's bounds; and of the rails, by index.
    pub(crate) grid: SpatialIndex,
    pub(crate) rail_grid: SpatialIndex,
    /// Per surface, 1 while it is gone: a collapsed platform, and the tops of the blockers standing flush under it — the roof's edge goes with the roof. A crate's lid is gone while its stand is (PropStands.Gone).
    pub(crate) gone: Vec<u8>,
    /// Per railing, 1 while it has failed, or its platform is gone.
    pub(crate) rail_gone: Vec<u8>,
    /// What the last pose honoured said, so an unchanged one costs nothing.
    honoured_collapsed: Vec<String>,
    honoured_broken: Vec<i32>,
    /// The last pose Honour() was handed, and the railings the match had broken with it.
    honoured_pose: Option<Arc<ShipPose>>,
    honoured_by_match: Vec<i32>,
    /// Per surface, its area, how low its sides reach and how high it stands: a deck over a lower
    /// one is a slab, a deck over none the top of the hull, solid all the way down.
    pub(crate) areas: Arc<Vec<Rect2>>,
    pub(crate) bottoms: Arc<Vec<f64>>,
    pub(crate) tops: Vec<f64>,
    /// 1 for a level rectangle — a platform, a box's top — whose area and top are all there is to standing on it.
    pub(crate) level_rects: Arc<Vec<u8>>,
    /// Per cell of the index: its platforms, and for each the nearest the height of any other surface of the cell comes to it — a body on it with a step short of that stands on it and nothing else there, but for a crate.
    pub(crate) floors: Arc<Vec<Vec<i32>>>,
    pub(crate) floor_clearances: Arc<Vec<Vec<f64>>>,
    /// Her funnels, lying where the last pose honoured has them fallen.
    pub(crate) fallen: FallenFunnels,
    /// Per column of the grid, its level surfaces highest first (LevelColumns), each column read off the layout the first time a landing is asked over it: this Surfaces' and every copy's.
    levels: Arc<LevelColumns>,
}

impl Surfaces {
    pub const NONE: i32 = -1;

    /// How much of a floor's clearance Under() leaves unused: a ramp's height between its ends may round past them.
    pub const CLEARANCE_SLACK: f64 = 0.000001;

    /// ObstacleContacts' stair under the feet before it has been looked for.
    pub const UNASKED: i32 = -2;

    /// A layout's surfaces, on a grid of the rules' cells, or sharing the built shape of another
    /// Surfaces over that layout (ShapeStock).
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
        let blockers = layout.blockers.clone();
        let railings = layout.railings.clone();
        let mut platform_rails = vec![Vec::new(); platforms.len()];
        let mut rail_normals = Vec::with_capacity(railings.len());
        for (index, railing) in railings.iter().enumerate() {
            rail_normals.push(onto(&platforms, railing.platform, railing.from, railing.to));
            platform_rails[railing.platform as usize].push(index as i32);
        }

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

        // A fallen funnel's top comes down to its foot, never under the blocker's bottom: its
        // bands from the bottom to the top it stands to here hold it.
        let bounds = SpatialIndex::bounds_of(&layout);
        let heights = SpatialIndex::heights_of(&layout);
        let cell = grid.surface_cell;
        let mut surface_grid =
            SpatialIndex::new(bounds, cell, heights, grid.surface_band, grid.scan_over);
        let mut rail_grid =
            SpatialIndex::new(bounds, cell, heights, grid.surface_band, grid.scan_over);
        for surface in 0..first_lid {
            let index = surface as usize;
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

        // Each cell's platforms and their clearances: the distance from a platform's height to
        // the heights every other surface of the cell stands at, less ClearanceSlack.
        let floors = FloorClearances::new(
            &surface_grid,
            &tops,
            &bottoms,
            first_ramp,
            first_top,
            Self::CLEARANCE_SLACK,
        );
        let stands = PropStands::new(&layout, bounds);
        let doors = DoorLeaves::new(layout.structure.clone());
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
        }
    }

    /// A Surfaces built as another, built over a layout and never honoured since, builds itself (ShapeStock.Share): sharing what nothing changes once it is built, with its own of what a pose or a crate does.
    pub(crate) fn shared_like(like: &Surfaces, layout: Arc<ShipLayout>) -> Surfaces {
        let bounds = like.bounds;
        Surfaces {
            platforms: Arc::clone(&like.platforms),
            ramps: Arc::clone(&like.ramps),
            blockers: Arc::clone(&like.blockers),
            railings: Arc::clone(&like.railings),
            rail_normals: Arc::clone(&like.rail_normals),
            platform_rails: Arc::clone(&like.platform_rails),
            rules: Arc::clone(&like.rules),
            stands: PropStands::new(&layout, bounds),
            shapes: 0,
            doors: Shared::new(DoorLeaves::new(layout.structure.clone())),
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
            levels: Arc::clone(&like.levels),
            layout,
        }
    }

    /// Takes a pose's collapsed platforms, failed railings and shut doors, the match's broken
    /// railings and its crates as the ship's until the next pose; holds nothing else, so a resumed
    /// match stands on the same ship. `stood`: `props` holds only crates changed since the last.
    pub fn honour(
        &mut self,
        pose: &Arc<ShipPose>,
        broken: Option<&[i32]>,
        props: Option<&[PropState]>,
        stood: bool,
    ) {
        let broken = broken.unwrap_or(&[]);
        let props = props.unwrap_or(&[]);

        // A pose is a value, never changed once handed in: the same one with the same broken
        // spans masks what it last masked. The cargo honours many times a tick. A copy, so a
        // caller's list edited in place is not the one compared.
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

    /// Takes the platforms collapsed and the railings failed as gone, and the railings of a platform gone with it; whether they differ from those it had.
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

    /// How many surfaces there are, platforms, ramps and blocker tops together; the crates' lids are numbered after them.
    pub fn count(&self) -> i32 {
        (self.platforms.len() + self.ramps.len() + self.blockers.len()) as i32
    }

    pub fn platform_count(&self) -> i32 {
        self.platforms.len() as i32
    }

    pub fn is_ramp(&self, surface: i32) -> bool {
        surface >= self.first_ramp && surface < self.first_top
    }

    pub fn is_blocker_top(&self, surface: i32) -> bool {
        surface >= self.first_top && surface < self.first_lid
    }

    /// The surface number of the layout's ramp at an index.
    pub fn ramp_surface(&self, ramp: i32) -> i32 {
        self.platforms.len() as i32 + ramp
    }

    /// How high a surface stands under a point's x/z.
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

        // Asked of no surface (None, -1) — a body stood by hand over nothing and still called
        // grounded, in water — the Godot game reads its array from the end, her last platform:
        // so does this, where a List would throw (WetMatchGoldenTests).
        let index = if surface < 0 {
            self.platforms.len() as i32 + surface
        } else {
            surface
        };
        self.platforms[index as usize].height
    }

    /// The surface a body with its feet at a point stands on: the highest within a step of them,
    /// up or down, never the excepted crate's lid. None when it falls or there is none.
    pub fn under(&self, ship_point: Vec3, step: f64, except_prop: i32) -> i32 {
        let mut best = Self::NONE;
        let mut best_height = f64::NEG_INFINITY;
        let x = ship_point.x;
        let z = ship_point.z;

        // Contains and HeightAt written out for a level rectangle, and the crates' lids after
        // the cell's surfaces as WithLids has them: the bots ask this at every step they probe.
        // Feet level with a floor clear of the rest of its cell stand on it.
        let cell = self.grid.cell_at(Vec2::new(x, z)) as usize;
        let floors = &self.floors[cell];
        for (index, &floor_surface) in floors.iter().enumerate() {
            let area = self.areas[floor_surface as usize];
            let end = area.end();
            if self.tops[floor_surface as usize] == ship_point.y
                && step < self.floor_clearances[cell][index]
                && self.gone[floor_surface as usize] == 0
                && x >= area.position.x
                && x <= end.x
                && z >= area.position.y
                && z <= end.y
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
                    let area = self.areas[index];
                    let end = area.end();
                    if !(x >= area.position.x && x <= end.x && z >= area.position.y && z <= end.y) {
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

    /// Under()'s last word: the surface of her own found under a point (None, at minus infinity,
    /// when none), or the lid of a crate over the point that stands higher within a step of its
    /// feet — the highest, never the excepted crate's.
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

    /// Where a body falling straight down from a point lands: the highest surface under it at or below its height — never the lid of the crate excepted — or None when nothing is: the sea.
    /// C# defaults: exceptProp = None.
    pub fn landing(&self, ship_point: Vec3, except_prop: i32) -> i32 {
        self.highest_at_or_below(
            ship_point,
            self.first_lid + self.stands.count(),
            except_prop,
        )
    }

    /// How high a head rising from a point may go: the lowest underside over it — a deck's, a ramp's, a blocker's, one still standing — more than a clearance above the feet, or infinity when nothing is. Anything nearer the feet than that is underfoot.
    pub fn ceiling(&self, ship_point: Vec3, clearance: f64) -> f64 {
        let mut lowest = f64::INFINITY;
        let near = self.at(ship_point, ship_point.y + clearance, f64::INFINITY);
        for &surface in near.iter() {
            if self.gone[surface as usize] == 1 || !self.contains(surface, ship_point) {
                continue;
            }

            let underside = self.underside(surface);
            if underside > ship_point.y + clearance {
                lowest = SimMath::min(lowest, underside);
            }
        }

        lowest
    }

    /// The platform or ramp a body on a surface walks on: a blocker top's is the highest deck
    /// under its middle at or below that top, else where it would come down (None: the sea); any
    /// other surface is its own. Tops are read from the layout, never as a point's f32.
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

    /// The platforms a ramp joins, at its start end then its end end: the one at that end's height
    /// under its edge's middle, or None when either corner of the edge is over no platform there.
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

    /// What holds back a circle with its feet at a point: blockers and crates its height overlaps,
    /// and edges too high to step onto but not clear overhead; a crawler ducks under high enough
    /// ones. Seams between flat pieces hold nothing. One contact per direction, the deepest.
    pub fn obstacle_contacts(&self, body: &ObstacleBody, into: Option<&[Contact]>) -> Vec<Contact> {
        ObstacleContacts::contacts(self, body, into)
    }

    /// Whether anything holds that body back at all, with nothing made: what a bot probing the
    /// floor asks.
    pub fn any_obstacle(&self, body: &ObstacleBody) -> bool {
        ObstacleContacts::any(self, body)
    }

    /// Whether anything of hers that moves holds that body back — a crate, a door's leaf, a
    /// funnel lying down: all AnyObstacle asks once her decks and blockers hold nothing (FloorPlan).
    pub(crate) fn any_moved_obstacle(&self, body: &ObstacleBody) -> bool {
        ObstacleContacts::any_moved(self, body)
    }

    /// Whether any railing holds back a circle of a radius standing on a surface at a point: RailContacts(...).Count != 0 with no cameFrom, asked with nothing made.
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

    /// Every railing holding back a circle on its feet on a surface, one per direction: on a
    /// platform its own; on a stair those whose deck it could step onto; plus any it crossed from
    /// `came_from` (RailContacts.Walked). A rail holds only along its span. Made in `into` if any.
    pub fn rail_contacts(
        &self,
        body: &RailBody,
        came_from: Option<Vec2>,
        into: Option<&[Contact]>,
    ) -> Vec<Contact> {
        let RailBody {
            ship_point,
            radius,
            surface,
            step,
            railing_height,
        } = *body;
        if let Some(came_from) = came_from {
            if came_from != Vec2::INF {
                return RailContacts::walked(self, body, came_from, into);
            }
        }

        let mut contacts = Vec::new();
        RailContacts::standing(
            self,
            surface,
            ship_point,
            radius,
            step,
            railing_height,
            &mut contacts,
        );
        PlaneShapes::deepest_per_direction(contacts)
    }

    /// Every railing that holds back an airborne body (circle at a point, from cameFrom): one
    /// whose height it overlaps and whose span its circle meets, met from the side it came
    /// from; one per direction. Made in `into` when given, as ObstacleContacts is.
    pub fn airborne_rail_contacts(
        &self,
        ship_point: Vec3,
        came_from: Vec2,
        radius: f64,
        body_height: f64,
        railing_height: f64,
        _into: Option<&[Contact]>,
    ) -> Vec<Contact> {
        let mut contacts = Vec::new();
        let point = Vec2::new(ship_point.x, ship_point.z);
        let box_ = Rect2::new(
            point - Vec2::new(radius, radius),
            Vec2::new(radius, radius) * 2.0,
        );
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

            if let Some(contact) = self.rail_contact(index, point, radius, false) {
                contacts.push(contact);
            }
        }

        PlaneShapes::deepest_per_direction(contacts)
    }

    /// Whether a railing holds back a body walking straight from a point on a surface to another
    /// (x/z): the surface's own spans, a stair's side rails crossed going away from it, and a
    /// floor's edge rail crossed going off that floor.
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

    /// Whether a blocker stands across the straight line from a point to another (x/z) at the height of bodies so tall with their feet at either end — what a shove cannot pass through. A blocker stands between them only where it rises into both, so one a body stands on top of never shields it.
    pub fn blocked(&self, from_point: Vec3, to_point: Vec3, body_height: f64, step: f64) -> bool {
        let mut hint = Self::NONE;
        self.blocked_hinted(from_point, to_point, body_height, step, &mut hint)
    }

    /// Blocked, trying first a blocker that stood across another line asked of (hint): one that stands across this one is among those it would find along it, and it answers the same, no sooner. The blocker it finds across the line, if any, is the next hint.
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

    /// Whether a surface is a blocker standing across a line (Blocked) at a body's height from both its ends.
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
        if !PlaneShapes::overlaps(from_point.y, body_height, step, blocker.bottom, blocker.top) {
            return false;
        }

        if !PlaneShapes::overlaps(to_point.y, body_height, step, blocker.bottom, blocker.top) {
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

    /// The stretches of the straight line from a point to another (x/z) that no blocker stands across at the height of a body so tall with its feet at the first's height — the gaps between walls: each a (start, end) in metres from the first point, in order.
    pub fn clear_stretches(
        &self,
        from_point: Vec3,
        to_point: Vec3,
        body_height: f64,
        step: f64,
    ) -> Vec<Vec2> {
        let start = Vec2::new(from_point.x, from_point.z);
        let end = Vec2::new(to_point.x, to_point.z);

        // The stretches are Godot's 32-bit vectors: two walls that meet leave no gap between
        // them only as those round (Vec2.Held).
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
            if !PlaneShapes::overlaps(from_point.y, body_height, step, blocker.bottom, blocker.top)
            {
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

    /// Whether nothing (a blocker, a standing deck or stair, the hull) hides two points from each
    /// other under a pose: doorways and companionways are seen through, as are crates and
    /// railings. The one answer to who sees whom, for the bots and the HUD alike.
    pub fn line_of_sight(&self, from_point: Vec3, to_point: Vec3, pose: &ShipPose) -> bool {
        let start = Vec2::new(from_point.x, from_point.z);
        let end = Vec2::new(to_point.x, to_point.z);
        let low = SimMath::min(from_point.y, to_point.y);
        let high = SimMath::max(from_point.y, to_point.y);
        if self.doors.borrow().crossed(start, end, low, high)
            || self.fallen.crossed(start, end, low, high)
        {
            return false;
        }

        // Hidden if any surface along the line hides it: one is enough, met in any order, so
        // the grid's cells are asked straight, with no list gathered (ADR 0015).
        let reach = Rect2::new(start, Vec2::ZERO).expand(end);
        let hidden = self.grid.any_along(start, end, low, high, |surface| {
            self.hides(surface, from_point, to_point, reach, pose)
        });
        !hidden
    }

    /// Whether a surface, met along the line between two eyes (LineOfSight) whose box (x/z) is
    /// reach, hides one from the other under a pose.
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
        if self.is_ramp(surface) {
            // A stair is a solid wedge: hidden where the line runs under its slope — at the
            // first point, then the last.
            return [first, last]
                .into_iter()
                .any(|at| at.y < self.height_at(surface, at) && at.y > self.bottoms[index]);
        }

        SimMath::min(first.y, last.y) < self.tops[index]
            && SimMath::max(first.y, last.y) > self.bottoms[index]
    }

    /// Whether walking straight from a point (the feet) toward another's x/z, stepping up or down at most a step at a time, walks off an edge before a wall stops it.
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

    /// Below the water a point is in under the pose: its cell's, or the sea's outside her. A cell
    /// holding no more than CellMap.Dry is dry, so a point on its floor is not wet by a last bit.
    pub fn wet(&self, ship_point: Vec3, pose: &ShipPose) -> bool {
        let height = pose.world_height(ship_point);

        // Over every water there is, no cell to look for (ShipPose.WetAt).
        if height >= pose.highest_water() {
            return false;
        }

        pose.wet_at(ship_point, height, pose.cell_at(ship_point))
    }

    /// Whether a surface is under the water at its middle.
    pub fn flooded(&self, surface: i32, pose: &ShipPose) -> bool {
        self.wet(self.centre(surface), pose)
    }

    /// Whether water stands anywhere on the floor over an area (x/z) under a pose: at its lowest
    /// corner, read in the cell its middle lies in (a room's area reaches its walls' middles).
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

        // Held as Godot's Vector3 holds it: a floor at its cell's own floor lies in that cell, not the one under it.
        pose.wet_at(
            lowest,
            lowest_world,
            pose.cell_at(Vec3::new(middle.x, height, middle.y).held()),
        )
    }

    /// How high the middle of a surface stands in the world under a pose.
    pub fn world_height(&self, surface: i32, pose: &ShipPose) -> f64 {
        pose.world_height(self.centre(surface))
    }

    /// The platform still standing whose middle stands highest in the world under a pose; ties go to the lower number.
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

    /// Whether every surface still standing is more than a depth under the sea under a pose, all over: the ship is gone.
    pub fn sunk(&self, pose: &ShipPose, depth: f64) -> bool {
        for surface in 0..self.count() {
            if self.gone[surface as usize] == 1 {
                continue;
            }

            let area = self.area(surface);
            let end = area.end();
            let corners = [
                area.position,
                Vec2::new(end.x, area.position.y),
                end,
                Vec2::new(area.position.x, end.y),
            ];
            for corner in corners {
                let mut at = Vec3::new(corner.x, 0.0, corner.y);
                at = at.with_y(self.height_at(surface, at));
                if pose.world_height(at) > -depth {
                    return false;
                }
            }
        }

        true
    }

    /// Where a swimmer at a point, pressing toward a unit vector (x/z), gets out of the sea: up a
    /// ladder in reach, else over an edge within climbReach of the water onto a surface it can
    /// stand clear on, under stand_depth of the sea. Never up through a ceiling; null when none.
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
            if let Some(mut climb) = self.standing(
                feet,
                edge + (normal * radius * 2.0),
                ladder_top,
                pose,
                rules,
            ) {
                climb.aim = self
                    .layout
                    .ladder_aim(ladder, at, climb.stand, radius * 2.0);
                return Some(climb);
            }
        }

        let probe = point + (toward * radius * 2.0);
        let limit = pose.water_height(feet) + climb_reach;
        let ledge = self.landing(Vec3::new(probe.x, limit, probe.y), Self::NONE);
        if ledge == Self::NONE || self.contains(ledge, feet) {
            return None;
        }

        let top = self.height_at(ledge, Vec3::new(probe.x, 0.0, probe.y));
        if top <= feet.y + step || top + rules.body_height > self.ceiling(feet, step) {
            return None;
        }

        self.standing(feet, point + (toward * radius * 3.0), top, pose, rules)
    }

    /// The nearest way out of the sea for a swimmer, within a distance and with no wall across the
    /// swim, that ClimbOut can take; null when none. `tried`: a distance already searched from
    /// these feet under this pose and failed, so nothing nearer is looked at again.
    pub fn nearest_climb(
        &self,
        feet: Vec3,
        pose: &ShipPose,
        rules: &BrawlRules,
        within: f64,
        climb_reach: f64,
        tried: f64,
    ) -> Option<Climb> {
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
            // A level rectangle stands at its top wherever its nearest point lies: out of reach,
            // it is passed over before that point is looked for — most of hers are.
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

        // Nearest first, ties to the first found, so the first a climb takes is the one: in a
        // ship awash, most of her decks are edges.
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
            |index| self.climb_out(from(index), towards[index], pose, rules, climb_reach),
            |index| {
                let (height, step) = (rules.body_height, rules.step_height);
                self.blocked_hinted(feet, from(index), height, step, &mut across)
            },
        )
    }

    /// The first of some edges, in order, that is a way out with no wall before it. The way out
    /// is asked first: over her sunken decks hundreds of edges are none, and the wall across the
    /// swim to each is the dearer to look for. An edge needs both, so either order finds the same.
    fn first_way_out<W>(
        edges: impl IntoIterator<Item = usize>,
        mut way_out: impl FnMut(usize) -> Option<W>,
        mut walled: impl FnMut(usize) -> bool,
    ) -> Option<W> {
        edges
            .into_iter()
            .find_map(|edge| way_out(edge).filter(|_| !walled(edge)))
    }

    /// The highest of the first `surfaces` surfaces under a point at or below its height, ties to
    /// the lower number. Crates' lids are numbered last, so stopping short of them skips them all.
    /// Found down the point's column from its height (LevelColumns), as a scan of it finds it.
    pub fn highest_at_or_below(&self, ship_point: Vec3, surfaces: i32, except_prop: i32) -> i32 {
        let over = Vec2::new(ship_point.x, ship_point.z);
        let Some((cell, last)) = self.grid.column_up_to(over, ship_point.y) else {
            return self.highest_scanned(ship_point, surfaces, except_prop);
        };

        // What the grid would hand of the column is each surface in a band up to `last`: of
        // the level ones, highest first, the first that holds the point is the highest.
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

        // A stair, or a blocker a funnel stands on: as high as it is here, a height shared
        // going to the lower number as a scan in number order leaves it.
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

        // The crates' lids, numbered after her own surfaces (WithLids).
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

    /// HighestAtOrBelow by a scan of what the grid hands for the point, every surface of it
    /// asked: the answer the search down a column is held to, and its own where the grid
    /// hands every surface of hers (`scan_over`).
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

    /// A column of the grid as a landing reads it (LevelColumns), read off her layout the
    /// first time it is asked: every surface over the cell, by the top it was built to.
    fn level_column(&self, cell: i32) -> &Column {
        self.levels.column(cell, || {
            let mut levels = Vec::new();
            let mut others = Vec::new();
            for &surface in self.grid.in_cell_list(cell) {
                let top = self.built_top(surface);
                let band = self.grid.first_band(self.bottoms[surface as usize], top);
                let bears =
                    surface >= self.first_top && self.fallen.bears(surface - self.first_top);
                if bears || self.is_ramp(surface) {
                    others.push(Sloped { surface, band });
                } else {
                    levels.push(Level { top, surface, band });
                }
            }

            Column::new(levels, others)
        })
    }

    /// The top a surface was built to and put in the grid by: a stair's higher end, a
    /// blocker's own whatever funnel has come down on it since.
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

    /// How many columns of the grid a landing has read (LevelColumns): what a test counts.
    #[doc(hidden)]
    pub fn level_columns_read(&self) -> usize {
        self.levels.read()
    }

    /// The railing at an index holding a circle at a point back onto its platform's side (or off
    /// it, when `off`); None when the circle is clear of its span.
    pub fn rail_contact(&self, index: i32, point: Vec2, radius: f64, off: bool) -> Option<Contact> {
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
            return None;
        }

        Some(Contact::new(normal, radius - inside, index))
    }

    /// Whether a surface is the top of a round blocker — a funnel, a mast: nothing a swimmer climbs onto.
    pub fn is_round_top(&self, surface: i32) -> bool {
        self.is_blocker_top(surface) && self.blocker_ref(surface).shape != BlockerShape::Box
    }

    /// The top a blocker of her layout (by its index among the blockers) stands to as the last
    /// pose honoured has it: a fallen funnel's where it broke off (`FallenFunnels::top_of`),
    /// any other's its own.
    pub fn blocker_top(&self, blocker: usize) -> f64 {
        self.tops[self.first_top as usize + blocker]
    }

    /// The layout it was made of.
    pub fn layout(&self) -> &Arc<ShipLayout> {
        &self.layout
    }

    pub fn blocker_of(&self, surface: i32) -> ShipBlocker {
        self.blocker_ref(surface).clone()
    }

    /// BlockerOf, the layout's own.
    pub(crate) fn blocker_ref(&self, surface: i32) -> &ShipBlocker {
        &self.blockers[(surface - self.first_top) as usize]
    }

    /// A swimmer at a point climbing onto a top to stand at a place (x/z): within a step, shallower
    /// than stand_depth, nothing holding it back, never wedged by a railing; null when it cannot.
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

    /// A point (x/z, at a climb's top) moved off the railings holding a body that stands there (RailContacts), as they would the tick it stands; Vec3.Inf where one still holds it there by more than body_give.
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
                },
                None,
                None,
            );
            for contact in &contacts {
                if moved == 1 && contact.depth > rules.body_give {
                    return Vec3::INF;
                }

                // Held as Godot's Vector3 holds it: moved off a railing, it stands clear of it, not a last digit in.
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

    /// The point of a surface nearest a point (x/z) — on a ramp, moved along it to where it meets the water, when it can.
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

    /// The first platform at a height whose area holds a point (x/z), or None.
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

    /// The surfaces whose areas reach the cell under a point's x/z, in the bands from a bottom up to a top.
    fn at(&self, ship_point: Vec3, bottom: f64, top: f64) -> Arc<Vec<i32>> {
        self.grid.near_shared(
            Rect2::from_xywh(ship_point.x, ship_point.z, 0.0, 0.0),
            bottom,
            top,
        )
    }

    /// The surfaces given and after them, in number order, the lid of every crate standing over a point's x/z but the one excepted; the list itself when there is none, as there mostly is not.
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

        let area = self.areas[surface as usize];
        let end = area.end();
        ship_point.x >= area.position.x
            && ship_point.x <= end.x
            && ship_point.z >= area.position.y
            && ship_point.z <= end.y
    }

    /// How low a surface reaches: a deck is a slab at its height, a ramp a solid wedge down to its base, a blocker stands on its bottom.
    fn underside(&self, surface: i32) -> f64 {
        if surface >= self.first_ramp {
            return self.bottoms[surface as usize];
        }

        self.platforms[surface as usize].height
    }

    /// The middle of a surface, at its height there.
    fn centre(&self, surface: i32) -> Vec3 {
        let middle = self.area(surface).get_center();
        let point = Vec3::new(middle.x, 0.0, middle.y);

        // As Godot's Vector3 holds it: a top's height rounds to the 32-bit float nearest it,
        // which decides the cell a middle lying on a cell's floor is in (Vec3.Held).
        point.with_y(self.height_at(surface, point)).held()
    }
}

/// The unit normal of the segment from a point to another along a platform's edge that points onto the platform.
fn onto(platforms: &[ShipPlatform], platform: i32, from: Vec2, to: Vec2) -> Vec2 {
    let mut normal = (to - from).normalized().orthogonal();
    if (platforms[platform as usize].area.get_center() - from).dot(normal) < 0.0 {
        normal = -normal;
    }

    normal
}

/// A surface's area: a platform's, a ramp's, a box blocker's, a round one's square.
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

/// How low a platform's sides reach: a deck over a lower one is a slab at its height, and a deck over none is the top of the hull, solid all the way down.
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

    /// A swimmer over her sunken decks asks hundreds of edges that are no way out: a wall is
    /// looked for only before one that is, and the first with none before it is the answer.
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

    /// With no way out at any edge, no wall is looked for at all.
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

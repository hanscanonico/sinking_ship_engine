//! Zones (rooms, then open decks) joined by portals (doorways, ramps): walls crossed only so.

use crate::ai::open_set::OpenSet;
use crate::ai::walk_door_leaves::WalkDoorLeaves;
use crate::ai::walk_doors::WalkDoors;
use crate::ai::walk_pieces::WalkPieces;
use crate::ai::walk_search::{WalkSearch, WalkWays};
use crate::ai::way_through::WayThrough;
use crate::brawl_rules::BrawlRules;
use crate::funnel_fall::FunnelFall;
use crate::rect2::Rect2;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::ship_platform::ShipPlatform;
use crate::ship_pose::ShipPose;
use crate::ship_ramp::{RampAxis, ShipRamp};
use crate::sim_math::SimMath;
use crate::sinking::cell_map::CellMap;
use crate::still_points::{Chain, StillPoints};
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec2i::Vec2i;
use crate::vec3::Vec3;
use indexmap::IndexMap;
use std::cmp::Ordering;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct Portal {
    pub from_zone: i32,
    pub to_zone: i32,
    /// A doorway's middle twice, a ramp's two end points.
    pub entry: Vec3,
    pub exit: Vec3,
    /// Unit, in the ship plane.
    pub along: Vec2,
    pub half_width: f64,
    /// None for a doorway.
    pub ramp: i32,
}

impl Portal {
    pub fn new(
        zones: Vec2i,
        entered_at: Vec3,
        left_at: Vec3,
        way: Vec2,
        width: f64,
        ramp_index: i32,
    ) -> Self {
        Portal {
            from_zone: zones.x,
            to_zone: zones.y,
            entry: entered_at,
            exit: left_at,
            along: way,
            half_width: width * 0.5,
            ramp: ramp_index,
        }
    }
}

/// What LowestAboveWater reads of a pose, and no more.
pub struct LowestSeen {
    pose: Arc<ShipPose>,
    chain: Option<Chain>,
}

pub struct WalkGraph {
    surfaces: Shared<Surfaces>,
    layout: Arc<ShipLayout>,
    /// Shared with every copy (`built_like`): a liner's frame has platforms by the ten thousand.
    ramps: Arc<Vec<ShipRamp>>,
    decks: Arc<Vec<i32>>,
    zone_count: i32,
    portals: Arc<Vec<Portal>>,
    /// A metre's cost per zone: walk over crawl speed in a crawl space, else 1.
    ways: Arc<WalkWays>,
    /// Per ramp, start end then end end; None where it joins nothing.
    ramp_zones: Arc<Vec<Vec<i32>>>,
    ramp_portals: Arc<Vec<Vec<i32>>>,
    /// A body's width: how far before a portal a bot lines up, and past it aims.
    lead: f64,
    body_radius: f64,
    step: f64,
    /// Empty for a room.
    zone_platforms: Arc<Vec<Vec<i32>>>,
    /// In layout order: the only rooms a body on the platform can be in.
    platform_rooms: Arc<Vec<Vec<i32>>>,
    /// With the halves of doors' depths held as rooms' (ZoneOn).
    doors: WalkDoors,
    /// Rooms' floors in pieces for a body; the open decks are numbered after them.
    pieces: Shared<WalkPieces>,
    room_zones: i32,
    /// Answers (0 not yet, 1 no, 2 yes) paid once a tick by all bots; a pose is never changed.
    pose_known: Option<Arc<ShipPose>>,
    flooded: Vec<u8>,
    doomed: Vec<u8>,
    portal_wet: Vec<u8>,
    /// 1 where water stands over its middle (Surfaces.Flooded): all read at first ask.
    platform_flooded: Vec<u8>,
    /// Good for every pose with the same doors shut, openings failed and funnels felled.
    portal_shut: Vec<u8>,
    /// By swim * 2 + wade, per portal: 1 where that search may not go through it (ClosedWays).
    portals_closed: [Option<Arc<Vec<u8>>>; 4],
    shut_doors: IndexMap<String, f64>,
    shut_opened: IndexMap<String, i32>,
    shut_felled: Vec<FunnelFall>,
    /// So a door sliding forgets only the portals its leaf may stand across.
    door_leaves: WalkDoorLeaves,
    /// NaN until asked.
    heights: Vec<f64>,
    lowest: Vec<f64>,
    /// NaN until asked.
    flooded_share: f64,
    /// Portals' ends, rooms' and platforms' middles, zones' corners (from zone_corners[zone]).
    ends: StillPoints,
    middles: StillPoints,
    centres: StillPoints,
    corners: StillPoints,
    zone_corners: Arc<Vec<i32>>,
    /// Per platform, then their sum in layout order: read off the layout once, never per pose.
    deck_areas: Arc<Vec<f64>>,
    deck_area: f64,
    lowest_known: bool,
    /// Reused by Route, WadeOut, WayAshore and HighestReachable; none keeps it past its answer.
    own_search: WalkSearch,
}

impl WalkGraph {
    pub const NONE: i32 = -1;

    /// Water no deeper, in metres, closes no way and is no danger: a bot wades it as a player does.
    pub const SHALLOW: f64 = 0.3;

    /// How far apart edges may be and still meet: the data's rectangles are single precision.
    pub const EDGE: f64 = 0.001;

    /// Past what rounding Edge plus an edge can lose: LinkDecks looks this much further along x.
    pub const SWEEP_SLACK: f64 = 0.000001;

    pub fn new(
        layout: Arc<ShipLayout>,
        surfaces: Shared<Surfaces>,
        rules: Arc<BrawlRules>,
    ) -> Self {
        let step = rules.step_height;
        let platform_rooms = Arc::new(Self::platform_rooms(&layout, step));
        let pieces = Shared::new(WalkPieces::new(
            Arc::clone(&layout),
            surfaces.clone(),
            Arc::clone(&rules),
        ));
        let room_zones = layout.rooms.len() as i32 + pieces.borrow().extra();
        let leaves = surfaces.borrow().doors.clone();
        let door_leaves = WalkDoorLeaves::new(leaves, &[], rules.body_radius, step);
        let doors = WalkDoors::new(Arc::clone(&layout), surfaces.clone(), Arc::clone(&rules));
        let mut graph = WalkGraph {
            ramps: Arc::new(layout.ramps.clone()),
            decks: Arc::default(),
            zone_count: 0,
            portals: Arc::default(),
            ways: Arc::new(WalkWays::default()),
            ramp_zones: Arc::default(),
            ramp_portals: Arc::default(),
            lead: rules.body_radius * 2.0,
            body_radius: rules.body_radius,
            step,
            zone_platforms: Arc::default(),
            platform_rooms,
            doors,
            pieces,
            room_zones,
            pose_known: None,
            flooded: Vec::new(),
            doomed: Vec::new(),
            portal_wet: Vec::new(),
            platform_flooded: Vec::new(),
            portal_shut: Vec::new(),
            portals_closed: [None, None, None, None],
            shut_doors: IndexMap::new(),
            shut_opened: IndexMap::new(),
            shut_felled: Vec::new(),
            door_leaves,
            heights: Vec::new(),
            lowest: Vec::new(),
            flooded_share: f64::NAN,
            ends: StillPoints::new(&[]),
            middles: StillPoints::new(&[]),
            centres: StillPoints::new(&[]),
            corners: StillPoints::new(&[]),
            zone_corners: Arc::default(),
            deck_areas: Arc::default(),
            deck_area: 0.0,
            lowest_known: false,
            own_search: WalkSearch::new(0),
            surfaces,
            layout,
        };
        graph.link_decks();
        graph.find_zones(&rules);
        graph.find_portals(&rules);
        graph.keep_portals();
        graph.keep_still_points();
        let leaves = graph.surfaces.borrow().doors.clone();
        graph.door_leaves = WalkDoorLeaves::new(leaves, &graph.portals, graph.body_radius, step);
        graph
    }

    /// Rooms whose floor is within a step of the platform's height.
    fn platform_rooms(layout: &ShipLayout, step: f64) -> Vec<Vec<i32>> {
        let mut platform_rooms = Vec::with_capacity(layout.platforms.len());
        for platform in &layout.platforms {
            let mut rooms = Vec::new();
            for (room, data) in layout.rooms.iter().enumerate() {
                if SimMath::abs(data.floor_height - platform.height) <= step
                    && data.area.intersects(platform.area, true)
                {
                    rooms.push(room as i32);
                }
            }

            platform_rooms.push(rooms);
        }

        platform_rooms
    }

    fn find_zones(&mut self, rules: &BrawlRules) {
        let zones = self.zone_count as usize;
        let mut zone_platforms: Vec<Vec<i32>> = vec![Vec::new(); zones];
        for (platform, &deck) in self.decks.iter().enumerate() {
            zone_platforms[deck as usize].push(platform as i32);
        }

        self.zone_platforms = Arc::new(zone_platforms);
        {
            let ways = Arc::make_mut(&mut self.ways);
            ways.out = vec![Vec::new(); zones];
            ways.pace = vec![1.0; zones];
            for zone in 0..self.room_zones {
                let room = self.pieces.borrow().room_of(zone);
                if self.layout.rooms[room as usize].crawl_space {
                    ways.pace[zone as usize] = rules.walk_speed / rules.crawl_speed;
                }
            }
        }
    }

    /// Her stairs, then her doorways, the pieces glued to her main deck.
    fn find_portals(&mut self, rules: &Arc<BrawlRules>) {
        let zones = self.zone_count as usize;
        self.doors.pieces = Some(self.pieces.clone());
        WalkDoors::find_depths(self);
        self.add_ramps(rules);
        for portal in self.doors.portals(self, rules) {
            self.add(portal);
        }

        let main_deck = self.main_deck();
        let glued = self.pieces.borrow_mut().glue(
            Arc::make_mut(&mut self.portals).as_mut_slice(),
            Arc::make_mut(&mut self.ramp_zones).as_mut_slice(),
            main_deck,
            self.zone_count,
        );
        if glued {
            let ways = Arc::make_mut(&mut self.ways);
            ways.out = vec![Vec::new(); zones];
            for (index, portal) in self.portals.iter().enumerate() {
                ways.out[portal.from_zone as usize].push(index as i32);
            }
        }
    }

    fn keep_portals(&mut self) {
        let zones = self.zone_count as usize;
        let count = self.portals.len();
        self.flooded = vec![0; zones];
        self.doomed = vec![0; zones];
        self.heights = vec![0.0; zones];
        self.lowest = vec![0.0; zones];
        self.portal_wet = vec![0; count];
        self.portal_shut = vec![0; count];
        let mut ends = Vec::with_capacity(count * 2);
        {
            let ways = Arc::make_mut(&mut self.ways);
            ways.portal_to = Vec::with_capacity(count);
            ways.portal_entry = Vec::with_capacity(count);
            ways.portal_exit = Vec::with_capacity(count);
            ways.portal_length = Vec::with_capacity(count);
            for portal in self.portals.iter() {
                ways.portal_to.push(portal.to_zone);
                ways.portal_entry.push(portal.entry.held());
                ways.portal_exit.push(portal.exit.held());
                ways.portal_length
                    .push(WalkSearch::apart(portal.entry, portal.exit));
                ends.push(portal.entry + (Vec3::UP * Self::SHALLOW));
                ends.push(portal.exit + (Vec3::UP * Self::SHALLOW));
            }
        }

        self.ends = StillPoints::new(&ends);
    }

    fn keep_still_points(&mut self) {
        let zones = self.zone_count as usize;
        let middles: Vec<Vec3> = (0..self.room_zones)
            .map(|zone| self.room_middle(self.room_of(zone)))
            .collect();
        self.middles = StillPoints::new(&middles);

        // Each platform's middle at its height, where Surfaces.Flooded reads its water.
        let centres: Vec<Vec3> = self
            .layout
            .platforms
            .iter()
            .map(|deck| {
                let middle = deck.area.get_center();
                Vec3::new(middle.x, deck.height, middle.y)
            })
            .collect();
        self.centres = StillPoints::new(&centres);
        let mut corners = Vec::new();
        let mut zone_corners = vec![0i32; zones + 1];
        for zone in 0..self.zone_count {
            zone_corners[zone as usize] = corners.len() as i32;
            if zone < self.room_zones {
                let room = &self.layout.rooms[self.room_of(zone) as usize];
                Self::add_corners(&mut corners, room.area, room.floor_height);
            } else {
                for &platform in &self.zone_platforms[zone as usize] {
                    let deck = &self.layout.platforms[platform as usize];
                    Self::add_corners(&mut corners, deck.area, deck.height);
                }
            }
        }

        zone_corners[zones] = corners.len() as i32;
        self.zone_corners = Arc::new(zone_corners);
        self.corners = StillPoints::new(&corners);

        // Summed platform by platform in layout order, as FloodedShare summed it at each pose.
        let platforms = self.layout.platforms.len() as i32;
        let areas: Vec<f64> = (0..platforms)
            .map(|deck| self.platform_area(deck))
            .collect();
        let mut whole = 0.0;
        for area in &areas {
            whole += area;
        }

        self.deck_areas = Arc::new(areas);
        self.deck_area = whole;
    }

    /// Building reads only what a Surfaces is built with, so a copy is the same graph (ADR 0010).
    pub fn built_like(like: &WalkGraph, surfaces: Shared<Surfaces>) -> Self {
        let pieces = Shared::new(like.pieces.borrow().over(surfaces.clone()));
        let mut doors = like.doors.over(surfaces.clone());
        doors.pieces = Some(pieces.clone());
        let leaves = surfaces.borrow().doors.clone();
        let zones = like.zone_count as usize;
        let count = like.portals.len();
        WalkGraph {
            layout: Arc::clone(&like.layout),
            ramps: Arc::clone(&like.ramps),
            decks: Arc::clone(&like.decks),
            zone_count: like.zone_count,
            portals: Arc::clone(&like.portals),
            ways: Arc::clone(&like.ways),
            ramp_zones: Arc::clone(&like.ramp_zones),
            ramp_portals: Arc::clone(&like.ramp_portals),
            lead: like.lead,
            body_radius: like.body_radius,
            step: like.step,
            zone_platforms: Arc::clone(&like.zone_platforms),
            platform_rooms: Arc::clone(&like.platform_rooms),
            doors,
            pieces,
            room_zones: like.room_zones,
            pose_known: None,
            flooded: vec![0; zones],
            doomed: vec![0; zones],
            portal_wet: vec![0; count],
            platform_flooded: Vec::new(),
            portal_shut: vec![0; count],
            portals_closed: [None, None, None, None],
            shut_doors: IndexMap::new(),
            shut_opened: IndexMap::new(),
            shut_felled: Vec::new(),
            door_leaves: like.door_leaves.over(leaves),
            heights: vec![0.0; zones],
            lowest: vec![0.0; zones],
            flooded_share: f64::NAN,
            ends: like.ends.unread(),
            middles: like.middles.unread(),
            centres: like.centres.unread(),
            corners: like.corners.unread(),
            zone_corners: Arc::clone(&like.zone_corners),
            deck_areas: Arc::clone(&like.deck_areas),
            deck_area: like.deck_area,
            lowest_known: false,
            own_search: WalkSearch::new(0),
            surfaces,
        }
    }

    /// A ShapeWarmer's: else the first bot to read a frame finds them on its tick (ADR 0084).
    pub fn read_ahead(&self, map: &Arc<CellMap>) {
        self.ends.locate_ahead(map);
        self.middles.locate_ahead(map);
        self.centres.locate_ahead(map);
        self.corners.chain_ahead(map);
    }

    pub fn read_in(&self, map: &Arc<CellMap>) -> bool {
        self.corners.chained_in(map)
    }

    /// WalkDoors.FindDepths adds to them as it reads them.
    pub(crate) fn doors(&self) -> &WalkDoors {
        &self.doors
    }

    pub(crate) fn doors_mut(&mut self) -> &mut WalkDoors {
        &mut self.doors
    }

    /// The first platform at her datum; with none, the first open deck.
    fn main_deck(&self) -> i32 {
        for (index, platform) in self.layout.platforms.iter().enumerate() {
            if SimMath::is_zero_approx(platform.height) {
                return self.decks[index];
            }
        }

        self.room_zones
    }

    pub fn surfaces(&self) -> Shared<Surfaces> {
        self.surfaces.clone()
    }

    pub fn zone_count(&self) -> i32 {
        self.zone_count
    }

    /// A room or a piece of one (WalkPieces): walled, so it floods from its lowest corner up.
    fn is_room(&self, zone: i32) -> bool {
        zone >= 0 && zone < self.room_zones
    }

    /// None for an open deck.
    pub fn room_of(&self, zone: i32) -> i32 {
        if self.is_room(zone) {
            self.pieces.borrow().room_of(zone)
        } else {
            Self::NONE
        }
    }

    pub fn deck_of(&self, platform: i32) -> i32 {
        self.decks[platform as usize]
    }

    /// In m²; none for a floor fitted inside her lines (#148), so her share under reads as before.
    pub fn platform_area(&self, platform: i32) -> f64 {
        let deck = &self.layout.platforms[platform as usize];
        if deck.fitted {
            0.0
        } else {
            deck.area.get_area()
        }
    }

    /// A zone's floor in m².
    pub fn zone_area(&self, zone: i32) -> f64 {
        if self.is_room(zone) {
            return self.layout.rooms[self.room_of(zone) as usize]
                .area
                .get_area();
        }

        self.zone_platforms[zone as usize]
            .iter()
            .map(|&platform| self.layout.platforms[platform as usize].area.get_area())
            .sum()
    }

    /// Each platform by its area, under once water stands over its middle; once per pose.
    pub fn flooded_share(&mut self, pose: &Arc<ShipPose>) -> f64 {
        self.know(pose);
        if self.flooded_share.is_nan() {
            self.platforms_wet(pose);
            let mut flooded = 0.0;
            for (&area, &wet) in self.deck_areas.iter().zip(&self.platform_flooded) {
                flooded += if wet == 1 { area } else { 0.0 };
            }

            let whole = self.deck_area;
            self.flooded_share = if whole > 0.0 { flooded / whole } else { 0.0 };
        }

        self.flooded_share
    }

    pub fn portals(&self) -> &[Portal] {
        &self.portals
    }

    /// On a ramp, its end nearer in height (None till FindDepths); in a lift, what its gate is on.
    pub fn zone_at(&self, ship_point: Vec3, surface: i32) -> i32 {
        if surface == Surfaces::NONE {
            return Self::NONE;
        }

        let (footing, ramp, platforms, at) = {
            let deck = self.surfaces.borrow();
            let footing = deck.footing(surface);
            if footing == Surfaces::NONE {
                return Self::NONE;
            }

            let at = deck.before_lift(surface).unwrap_or(ship_point);
            (footing, deck.is_ramp(footing), deck.platform_count(), at)
        };

        if ramp {
            let index = (footing - platforms) as usize;
            if index >= self.ramp_zones.len() {
                return Self::NONE;
            }

            let ramp = &self.ramps[index];
            let to_start = SimMath::abs(ship_point.y - ramp.start_height);
            let nearer = if to_start <= SimMath::abs(ship_point.y - ramp.end_height) {
                0
            } else {
                1
            };
            return self.ramp_zones[index][nearer];
        }

        self.zone_on(footing, Vec2::new(at.x, at.z))
    }

    /// A room by its floor's middle, an open deck by every platform's middle.
    pub fn flooded(&mut self, zone: i32, pose: &Arc<ShipPose>) -> bool {
        self.know(pose);
        if self.flooded[zone as usize] == 0 {
            self.flooded[zone as usize] = if self.is_flooded(zone, pose) { 2 } else { 1 };
        }

        self.flooded[zone as usize] == 2
    }

    /// Every platform collapsing or gone; never a room: its floor stays when the deck over it goes.
    pub fn doomed(&mut self, zone: i32, pose: &Arc<ShipPose>) -> bool {
        if zone < self.room_zones || (pose.collapsing.is_empty() && pose.collapsed.is_empty()) {
            return false;
        }

        self.know(pose);
        let at = zone as usize;
        if self.doomed[at] == 0 {
            self.doomed[at] = 2;
            for &platform in &self.zone_platforms[at] {
                let deck_name = &self.layout.platforms[platform as usize].name;
                if !(pose.collapsing.contains(deck_name) || pose.collapsed.contains(deck_name)) {
                    self.doomed[at] = 1;
                    break;
                }
            }
        }

        self.doomed[at] == 2
    }

    /// Not empty, no portal wet or into a zone flooded or giving way.
    pub fn open(&mut self, legs: &[Portal], pose: &Arc<ShipPose>) -> bool {
        if legs.is_empty() {
            return false;
        }

        for leg in legs {
            let wet = {
                let deck = self.surfaces.borrow();
                let over_shallows = Vec3::UP * Self::SHALLOW;
                deck.wet(leg.entry + over_shallows, pose)
                    || deck.wet(leg.exit + over_shallows, pose)
            };
            if wet || self.flooded(leg.to_zone, pose) || self.doomed(leg.to_zone, pose) {
                return false;
            }
        }

        true
    }

    /// A room by its floor's middle, an open deck by its platforms' highest middle.
    pub fn world_height(&mut self, zone: i32, pose: &Arc<ShipPose>) -> f64 {
        self.know(pose);
        let at = zone as usize;
        if self.heights[at].is_nan() {
            if zone < self.room_zones {
                self.heights[at] = self.middles.world_height(zone);
            } else {
                let mut height = f64::NEG_INFINITY;
                for &platform in &self.zone_platforms[at] {
                    height = SimMath::max(height, self.centres.world_height(platform));
                }

                self.heights[at] = height;
            }
        }

        self.heights[at]
    }

    /// Over its cell's water, not the sea's: a room behind a shut door stays dry as the sea rises.
    pub fn lowest_above_water(&mut self, zone: i32, pose: &Arc<ShipPose>) -> f64 {
        self.know(pose);
        let at = zone as usize;
        if self.lowest[at].is_nan() {
            self.lowest[at] = self.floor_lowest(zone);
        }

        self.lowest[at]
    }

    /// A room floods from its lowest corner up, an open deck where the body stands.
    pub fn floor_height(&mut self, zone: i32, at: Vec3, pose: &Arc<ShipPose>) -> f64 {
        if self.is_room(zone) {
            return self.lowest_above_water(zone, pose);
        }

        pose.above_water(at)
    }

    pub fn lowest_seen(&self, pose: &Arc<ShipPose>) -> LowestSeen {
        LowestSeen {
            pose: Arc::clone(pose),
            chain: self.corners.chain_under(pose),
        }
    }

    /// LowestAboveWater to the bit, the pose known left be: every zone's was most of a think.
    pub fn lowest_under(&self, zone: i32, seen: &LowestSeen) -> f64 {
        let mut lowest = f64::INFINITY;
        let from = self.zone_corners[zone as usize];
        let to = self.zone_corners[(zone + 1) as usize];
        for corner in from..to {
            let above = self
                .corners
                .above_water_under(corner, &seen.pose, seen.chain.as_ref());
            lowest = SimMath::min(lowest, above);
        }

        lowest
    }

    fn floor_lowest(&mut self, zone: i32) -> f64 {
        let mut lowest = f64::INFINITY;
        let from = self.zone_corners[zone as usize];
        let to = self.zone_corners[(zone + 1) as usize];
        for corner in from..to {
            lowest = SimMath::min(lowest, self.corners.above_water(corner));
        }

        lowest
    }

    fn add_corners(corners: &mut Vec<Vec3>, area: Rect2, height: f64) {
        for corner in area.corners() {
            corners.push(Vec3::new(corner.x, height, corner.y));
        }
    }

    /// Shortest walked; empty when there, nowhere, or every way flooded or wet unless it wades.
    pub fn route(
        &mut self,
        from_pos: Vec3,
        from_surface: i32,
        goal: i32,
        pose: &Arc<ShipPose>,
        wade: bool,
    ) -> Vec<Portal> {
        self.route_round(from_pos, from_surface, goal, pose, wade, &[])
    }

    /// As `route`, a detour's length more by each of `dear` (WalkSearch.dear).
    pub fn route_round(
        &mut self,
        from_pos: Vec3,
        from_surface: i32,
        goal: i32,
        pose: &Arc<ShipPose>,
        wade: bool,
        dear: &[i32],
    ) -> Vec<Portal> {
        let mut again = std::mem::take(&mut self.own_search);
        again.dear = dear.to_vec();
        let mut found = self.search(from_pos, from_surface, pose, false, wade, Some(again));
        let legs = self.route_in(&mut found, goal);
        found.dear.clear();
        self.own_search = found;
        legs
    }

    /// Through wet portals to the nearest dry zone clear_by out: when every dry way leads under.
    pub fn wade_out(
        &mut self,
        from_pos: Vec3,
        from_surface: i32,
        pose: &Arc<ShipPose>,
        clear_by: f64,
    ) -> Vec<Portal> {
        let again = std::mem::take(&mut self.own_search);
        let mut found = self.search(from_pos, from_surface, pose, false, true, Some(again));
        let nearest = self.nearest_dry(&mut found, pose, |graph, zone| {
            graph.lowest_above_water(zone, pose) >= clear_by
        });

        let legs = self.route_in(&mut found, nearest);
        self.own_search = found;
        legs
    }

    /// Through wet portals to the highest zone, however low: off a stair with both ends under.
    pub fn wade_up(
        &mut self,
        from_pos: Vec3,
        from_surface: i32,
        pose: &Arc<ShipPose>,
    ) -> Vec<Portal> {
        let again = std::mem::take(&mut self.own_search);
        let mut found = self.search(from_pos, from_surface, pose, false, true, Some(again));
        let highest = self.highest_in(&mut found, pose);
        let legs = self.route_in(&mut found, highest);
        self.own_search = found;
        legs
    }

    /// The zone least far found that is neither flooded nor giving way, and that `suits`.
    fn nearest_dry(
        &mut self,
        found: &mut WalkSearch,
        pose: &Arc<ShipPose>,
        suits: impl Fn(&mut Self, i32) -> bool,
    ) -> i32 {
        let cost = found.costs();
        let mut nearest = Self::NONE;
        for zone in 0..cost.len() as i32 {
            if cost[zone as usize] == f64::INFINITY
                || self.flooded(zone, pose)
                || self.doomed(zone, pose)
                || !suits(self, zone)
            {
                continue;
            }

            if nearest == Self::NONE || cost[zone as usize] < cost[nearest as usize] {
                nearest = zone;
            }
        }

        nearest
    }

    pub fn route_in(&self, found: &mut WalkSearch, goal: i32) -> Vec<Portal> {
        if goal == Self::NONE {
            return Vec::new();
        }

        let way = found.way_to(goal);
        way.iter()
            .map(|&index| self.portals[index as usize].clone())
            .collect()
    }

    /// Through the rooms beside its deck and out by another doorway: round a wall or stair.
    pub fn detour(
        &mut self,
        from_pos: Vec3,
        from_surface: i32,
        to_point: Vec3,
        pose: &Arc<ShipPose>,
    ) -> Vec<Portal> {
        let mut legs = Vec::new();
        let start = self.zone_at(from_pos, from_surface);
        if start == Self::NONE || start < self.room_zones {
            return legs;
        }

        self.know(pose);
        let zones = self.zone_count as usize;
        let mut cost = vec![f64::INFINITY; zones];
        let mut came_by = vec![Self::NONE; zones];
        let mut arrived = vec![Vec3::ZERO; zones];

        // Per room, the doorway the way to it left the deck by: it never comes back by it.
        let mut left_by = vec![Vec3::ZERO; zones];
        let mut done = vec![0u8; zones];
        let mut open = OpenSet::default();
        cost[start as usize] = 0.0;
        arrived[start as usize] = from_pos;
        open.push(0.0, start);
        let mut best = f64::INFINITY;
        let mut best_portal = Self::NONE;
        let ways = Arc::clone(&self.ways);
        while !open.is_empty() {
            let zone = open.pop();
            let at = zone as usize;
            if done[at] == 1 {
                continue;
            }

            done[at] = 1;
            for &index in &ways.out[at] {
                let portal = index as usize;
                let other = ways.portal_to[portal];
                if self.portals[portal].ramp != Self::NONE || self.wet(index, pose) {
                    continue;
                }

                let through = cost[at]
                    + (arrived[at].distance_to(ways.portal_entry[portal]) * ways.pace[at])
                    + ways.portal_length[portal];
                if other == start {
                    let total = through + ways.portal_exit[portal].distance_to(to_point);
                    if zone != start
                        && total < best
                        && ways.portal_exit[portal].distance_to(left_by[at]) > self.lead
                    {
                        best = total;
                        best_portal = index;
                    }

                    continue;
                }

                if other >= self.room_zones || done[other as usize] == 1 || self.closed(other, pose)
                {
                    continue;
                }

                if through < cost[other as usize] {
                    cost[other as usize] = through;
                    came_by[other as usize] = index;
                    arrived[other as usize] = ways.portal_exit[portal];
                    left_by[other as usize] = if zone == start {
                        ways.portal_entry[portal]
                    } else {
                        left_by[at]
                    };
                    open.push(through, other);
                }
            }
        }

        if best_portal == Self::NONE {
            return legs;
        }

        legs.push(self.portals[best_portal as usize].clone());
        let mut back = self.portals[best_portal as usize].from_zone;
        while back != start {
            let by = &self.portals[came_by[back as usize] as usize];
            legs.insert(0, by.clone());
            back = by.from_zone;
        }

        legs
    }

    /// By WorldHeight, crossing no flooded zone; its own counts unless it is giving way.
    pub fn highest_reachable(
        &mut self,
        from_pos: Vec3,
        from_surface: i32,
        pose: &Arc<ShipPose>,
    ) -> i32 {
        let again = std::mem::take(&mut self.own_search);
        let mut found = self.search(from_pos, from_surface, pose, false, false, Some(again));
        let highest = self.highest_in(&mut found, pose);
        self.own_search = found;
        highest
    }

    pub fn highest_in(&mut self, found: &mut WalkSearch, pose: &Arc<ShipPose>) -> i32 {
        self.highest_but(found, pose, &[])
    }

    pub fn highest_but(
        &mut self,
        found: &mut WalkSearch,
        pose: &Arc<ShipPose>,
        but: &[i32],
    ) -> i32 {
        let mut best = Self::NONE;
        let mut best_height = f64::NEG_INFINITY;
        let reached = found.reached();
        let falling = !(pose.collapsing.is_empty() && pose.collapsed.is_empty());
        self.know(pose);
        for (zone, &reach) in reached.iter().enumerate() {
            let zone = zone as i32;
            if reach == 0 || but.contains(&zone) || (falling && self.doomed(zone, pose)) {
                continue;
            }

            let mut height = self.heights[zone as usize];
            if height.is_nan() {
                height = self.world_height(zone, pose);
            }

            if height > best_height {
                best = zone;
                best_height = height;
            }
        }

        best
    }

    /// Metres higher another perch must stand for a bot to leave the one it has.
    const PERCH_KEEP: f64 = 1.0;

    /// By WorldHeight less what `taken` puts on a zone, `clear` over the water; `top` when none is.
    pub fn highest_apart(
        &mut self,
        found: &mut WalkSearch,
        pose: &Arc<ShipPose>,
        taken: &IndexMap<i32, f64>,
        (kept, top): (i32, i32),
        clear: f64,
    ) -> i32 {
        let mut best = top;
        let mut best_height = f64::NEG_INFINITY;
        for (zone, &reach) in found.reached().iter().enumerate() {
            let zone = zone as i32;
            if reach == 0 {
                continue;
            }

            let less = taken.get(&zone).copied().unwrap_or(0.0);
            let keep = if zone == kept { Self::PERCH_KEEP } else { 0.0 };
            let height = self.world_height(zone, pose) - less + keep;
            if height > best_height
                && !self.doomed(zone, pose)
                && self.lowest_above_water(zone, pose) >= clear
            {
                best = zone;
                best_height = height;
            }
        }

        best
    }

    /// The open deck nearest the water that stands `clear` over it; `top` when none does.
    pub fn waterside(
        &mut self,
        found: &mut WalkSearch,
        pose: &Arc<ShipPose>,
        (kept, top): (i32, i32),
        clear: f64,
    ) -> i32 {
        let mut best = top;
        let mut best_height = f64::INFINITY;
        for (zone, &reach) in found.reached().iter().enumerate() {
            let zone = zone as i32;
            if reach == 0 || self.is_room(zone) || self.doomed(zone, pose) {
                continue;
            }

            let height = self.lowest_above_water(zone, pose);
            let keep = if zone == kept { Self::PERCH_KEEP } else { 0.0 };
            if height >= clear && height - keep < best_height {
                best = zone;
                best_height = height - keep;
            }
        }

        best
    }

    /// A zone's places to walk to: a room's middle, or each of a deck's platforms'.
    pub fn stops(&self, zone: i32) -> Vec<Vec3> {
        if self.is_room(zone) {
            return vec![self.room_middle(self.room_of(zone))];
        }

        self.zone_platforms[zone as usize]
            .iter()
            .map(|&platform| {
                let deck = &self.layout.platforms[platform as usize];
                let middle = deck.area.get_center();
                Vec3::new(middle.x, deck.height, middle.y)
            })
            .collect()
    }

    /// Out by the stair's end in the zone; None when neither end is.
    pub fn way_off(&self, ramp_surface: i32, zone: i32) -> Option<Portal> {
        let ramp = (ramp_surface - self.surfaces.borrow().platform_count()) as usize;
        for end in 0..2 {
            if self.ramp_zones[ramp][end] == zone && self.ramp_portals[ramp][end] != Self::NONE {
                return Some(self.portals[self.ramp_portals[ramp][end] as usize].clone());
            }
        }

        None
    }

    /// Through flooded zones, never one giving way, to the nearest dry zone.
    pub fn way_ashore(&mut self, from_pos: Vec3, bottom: i32, pose: &Arc<ShipPose>) -> Vec<Portal> {
        let again = std::mem::take(&mut self.own_search);
        let mut found = self.search(from_pos, bottom, pose, true, false, Some(again));
        let nearest = self.nearest_dry(&mut found, pose, |_, _| true);

        let legs = self.route_in(&mut found, nearest);
        self.own_search = found;
        legs
    }

    pub fn steer(
        &mut self,
        from_pos: Vec3,
        from_surface: i32,
        goal: i32,
        pose: &Arc<ShipPose>,
    ) -> Vec<Vec3> {
        let legs = self.route(from_pos, from_surface, goal, pose, false);
        if legs.is_empty() {
            return Vec::new();
        }

        vec![self.toward(&legs[0], from_pos, from_surface)]
    }

    /// A body's width on along its axis, closing rather than circling; wide portals by Line.
    pub fn toward(&self, leg: &Portal, from_pos: Vec3, from_surface: i32) -> Vec3 {
        let along = Vec3::new(leg.along.x, 0.0, leg.along.y);
        let offset = Vec2::new(from_pos.x - leg.entry.x, from_pos.z - leg.entry.z);
        let ahead = offset.dot(leg.along);
        let aside = offset.cross(leg.along);
        let line = self.line(leg, aside);
        let past = leg.exit + (along * self.lead) + line;
        if leg.ramp != Self::NONE && from_surface == self.surfaces.borrow().ramp_surface(leg.ramp) {
            return past;
        }

        let lined_up = SimMath::abs(aside) <= SimMath::max(leg.half_width - self.body_radius, 0.0);
        let through = ahead > 0.0 && SimMath::abs(aside) < leg.half_width;
        if (lined_up || through) && SimMath::abs(ahead) <= self.lead {
            return past;
        }

        if ahead < 0.0 {
            let mut onto = ahead + self.lead;
            if !self.lines_up_at_head(leg, ahead, aside, line) {
                onto = SimMath::min(onto, 0.0);
            }

            return leg.entry + (along * onto) + line;
        }

        if leg.ramp != Self::NONE && ahead > self.lead && SimMath::abs(aside) < leg.half_width {
            let side = leg.along.orthogonal() * (if aside >= 0.0 { 1.0 } else { -1.0 });
            let out_to = leg.entry + (along * ahead);
            return out_to + (Vec3::new(side.x, 0.0, side.y) * (leg.half_width + self.lead));
        }

        leg.entry
    }

    /// A body's width inside the stair's sides by its head, so no shoulder clips them (#543).
    fn lines_up_at_head(&self, leg: &Portal, ahead: f64, aside: f64, line: Vec3) -> bool {
        if leg.ramp == Self::NONE || SimMath::abs(aside) >= leg.half_width {
            return false;
        }

        let line_aside = Vec2::new(line.x, line.z).cross(leg.along);
        let at_head = SimMath::lerp(aside, line_aside, -ahead / self.lead);
        SimMath::abs(at_head) <= SimMath::max(leg.half_width - self.body_radius, 0.0)
    }

    /// Its own line, a body's width inside either side: a deck's middle holds her gear.
    fn line(&self, leg: &Portal, aside: f64) -> Vec3 {
        let room = SimMath::max(leg.half_width - self.lead, 0.0);
        let side = leg.along.orthogonal() * SimMath::clamp(aside, -room, room);
        Vec3::new(side.x, 0.0, side.y)
    }

    /// Platforms of one height meeting along an edge share a zone, numbered after the rooms.
    fn link_decks(&mut self) {
        let platforms: &[ShipPlatform] = &self.layout.platforms;
        let count = platforms.len();
        let mut parent: Vec<i32> = (0..count as i32).collect();
        let mut heights = vec![0.0; count];
        let mut ends = vec![0.0; count];
        let mut near = vec![0.0; count];
        let mut far = vec![0.0; count];

        // Never all against all; a deck's root is the lower of two, so its first platform.
        let mut starts: Vec<Vec2> = Vec::with_capacity(count);
        for (index, platform) in platforms.iter().enumerate() {
            let area = platform.area;
            heights[index] = platform.height;
            ends[index] = area.end().x;
            near[index] = area.position.y;
            far[index] = area.end().y;
            starts.push(Vec2::new(area.position.x, index as f64));
        }

        starts.sort_by(|a, b| Vec2::compare(*a, *b));
        let platform_at: Vec<usize> = starts.iter().map(|start| start.y as usize).collect();
        let start_at: Vec<f64> = starts.iter().map(|start| start.x).collect();

        // A run per height, which IsEqualApprox's tolerance about one height spans whole.
        let mut by_height: Vec<usize> = (0..count).collect();
        by_height.sort_by(|&one, &other| {
            SimMath::compare(heights[platform_at[one]], heights[platform_at[other]])
                .then(one.cmp(&other))
        });
        let mut run_starts: Vec<usize> = Vec::new();
        let mut run_of = vec![0usize; count];
        for sorted in 0..count {
            if sorted == 0
                || SimMath::compare(
                    heights[platform_at[by_height[sorted]]],
                    heights[platform_at[by_height[sorted - 1]]],
                ) != Ordering::Equal
            {
                run_starts.push(sorted);
            }

            run_of[by_height[sorted]] = run_starts.len() - 1;
        }

        let runs = run_starts.len();
        run_starts.push(count);
        let height_of_run = |run: usize| heights[platform_at[by_height[run_starts[run]]]];
        for at in 0..count {
            let first = platform_at[at];
            let height = heights[first];
            if !SimMath::is_equal_approx(height, height) {
                // Not a number: equal to no height, its own neither.
                continue;
            }

            // The heights equal to its own lie together about it: the runs down and up.
            let mut lowest = run_of[at];
            let mut highest = lowest;
            while lowest > 0 && SimMath::is_equal_approx(height, height_of_run(lowest - 1)) {
                lowest -= 1;
            }

            while highest < runs - 1 && SimMath::is_equal_approx(height, height_of_run(highest + 1))
            {
                highest += 1;
            }

            let reach = ends[first] + Self::EDGE + Self::SWEEP_SLACK;
            for run in lowest..=highest {
                // The run's first place after this one's, then on while they start within reach.
                let mut low = run_starts[run];
                let mut high = run_starts[run + 1];
                let end = high;
                while low < high {
                    let middle = low + ((high - low) / 2);
                    if by_height[middle] <= at {
                        low = middle + 1;
                    } else {
                        high = middle;
                    }
                }

                for &next in &by_height[low..end] {
                    if start_at[next] > reach {
                        break;
                    }

                    let second = platform_at[next];

                    // Touch's own first two tests, asked of the numbers in hand first.
                    if !SimMath::is_equal_approx(heights[first], heights[second])
                        || SimMath::min(far[first], far[second])
                            - SimMath::max(near[first], near[second])
                            < -Self::EDGE
                        || !Self::touch(&platforms[first], &platforms[second])
                    {
                        continue;
                    }

                    let a = Self::root(&parent, first as i32);
                    let b = Self::root(&parent, second as i32);
                    parent[SimMath::max_i32(a, b) as usize] = SimMath::min_i32(a, b);
                }
            }
        }

        self.zone_count = self.room_zones;
        let mut zone_of_root = vec![Self::NONE; count];
        let mut decks = Vec::with_capacity(count);
        for index in 0..count {
            let root = Self::root(&parent, index as i32) as usize;
            if zone_of_root[root] == Self::NONE {
                zone_of_root[root] = self.zone_count;
                self.zone_count += 1;
            }

            decks.push(zone_of_root[root]);
        }

        self.decks = Arc::new(decks);
    }

    /// Each way along every walkable ramp joining platforms at both ends (WayThrough.Flight).
    fn add_ramps(&mut self, rules: &Arc<BrawlRules>) {
        for ramp in 0..self.ramps.len() {
            let walked =
                WayThrough::flight(&self.surfaces.borrow(), rules, &self.layout, ramp as i32);
            let joined = {
                let deck = self.surfaces.borrow();
                deck.joins(deck.ramp_surface(ramp as i32))
            };
            let ends = [self.ramps[ramp].end_point(0), self.ramps[ramp].end_point(1)];
            let mut zones = vec![0i32; 2];
            for end in 0..2 {
                if joined[end] == Surfaces::NONE {
                    zones[end] = Self::NONE;
                    continue;
                }

                let other = ends[1 - end];
                let outward = Vec2::new(ends[end].x - other.x, ends[end].z - other.z).normalized();
                zones[end] =
                    self.end_zone(joined[end], Vec2::new(ends[end].x, ends[end].z), outward);
            }

            Arc::make_mut(&mut self.ramp_zones).push(zones.clone());
            let mut toward = vec![Self::NONE, Self::NONE];
            if zones[0] != Self::NONE && zones[1] != Self::NONE && walked {
                let area = self.ramps[ramp].area;
                let width = if self.ramps[ramp].axis == RampAxis::X {
                    area.size.y
                } else {
                    area.size.x
                };
                for end in 0..2 {
                    let from = ends[1 - end];
                    let way = Vec2::new(ends[end].x - from.x, ends[end].z - from.z).normalized();
                    toward[end] = self.add(Portal::new(
                        Vec2i::new(zones[1 - end], zones[end]),
                        from,
                        ends[end],
                        way,
                        width,
                        ramp as i32,
                    ));
                }
            }

            Arc::make_mut(&mut self.ramp_portals).push(toward);
        }
    }

    /// A body's width on, but a foot laid just short of its room's edge is still in that room.
    fn end_zone(&self, platform: i32, end: Vec2, outward: Vec2) -> i32 {
        let zone = self.zone_on(platform, end + (outward * self.lead));
        if self.is_room(zone) {
            return zone;
        }

        let at = self.zone_on(platform, end + (outward * Self::EDGE));
        if self.is_room(at) {
            at
        } else {
            zone
        }
    }

    fn add(&mut self, portal: Portal) -> i32 {
        let from = portal.from_zone as usize;
        Arc::make_mut(&mut self.portals).push(portal);
        let index = self.portals.len() as i32 - 1;
        Arc::make_mut(&mut self.ways).out[from].push(index);
        index
    }

    /// The room holding it, or whose half of a door's depth does (DepthRoom), else the open deck.
    fn zone_on(&self, platform: i32, point: Vec2) -> i32 {
        let height = self.layout.platforms[platform as usize].height;
        let feet = Vec3::new(point.x, height, point.y);
        for &room in &self.platform_rooms[platform as usize] {
            if self.layout.rooms[room as usize].holds(feet, self.step) {
                return self.pieces.borrow().zone(room, point);
            }
        }

        let held = self.doors.depth_room(point, height);
        if held != Self::NONE {
            held
        } else {
            self.decks[platform as usize]
        }
    }

    fn room_middle(&self, room: i32) -> Vec3 {
        let data = &self.layout.rooms[room as usize];
        let middle = data.area.get_center();
        Vec3::new(middle.x, data.floor_height, middle.y)
    }

    /// The leg's own portal and the one back through it.
    pub fn both_ways(&self, leg: &Portal) -> Vec<i32> {
        let same = |portal: &Portal| {
            portal.ramp == leg.ramp
                && (leg.ramp != Self::NONE
                    || (portal.entry == leg.entry
                        && [portal.from_zone, portal.to_zone].contains(&leg.from_zone)
                        && [portal.from_zone, portal.to_zone].contains(&leg.to_zone)))
        };
        (0..)
            .zip(self.portals.iter())
            .filter(|(_, portal)| same(portal))
            .map(|(index, _)| index)
            .collect()
    }

    /// Lazy Dijkstra in metres walked; `again`, a search nobody reads, is reused and handed back.
    pub fn search(
        &mut self,
        from_pos: Vec3,
        from_surface: i32,
        pose: &Arc<ShipPose>,
        swim: bool,
        wade: bool,
        again: Option<WalkSearch>,
    ) -> WalkSearch {
        let (footing, ramp_footing, platforms) = {
            let deck = self.surfaces.borrow();
            let footing = if from_surface != Surfaces::NONE {
                deck.footing(from_surface)
            } else {
                Self::NONE
            };
            if footing == Surfaces::NONE {
                return WalkSearch::new(0);
            }

            (footing, deck.is_ramp(footing), deck.platform_count())
        };

        self.know(pose);
        let mut found = match again {
            None => WalkSearch::new(self.zone_count),
            Some(mut again) => {
                again.reset(self.zone_count);
                again
            }
        };
        if ramp_footing {
            let ramp = (footing - platforms) as usize;
            let foot = if self.ramps[ramp].start_height < self.ramps[ramp].end_height {
                0
            } else {
                1
            };
            for end in 0..2 {
                let zone = self.ramp_zones[ramp][end];
                let portal = self.ramp_portals[ramp][end];
                let exit = self.ramps[ramp].end_point(end as i32);
                if end == foot
                    && zone != Self::NONE
                    && SimMath::abs(from_pos.y - exit.y) <= self.step
                {
                    found.reach(zone, 0.0, from_pos, WalkSearch::NONE);
                    continue;
                }

                if portal == Self::NONE || self.doomed(zone, pose) {
                    continue;
                }

                // As from the deck (`ends`): else it starts down it and turns back up, for good.
                let over_shallows = exit + (Vec3::UP * Self::SHALLOW);
                if !swim
                    && (self.flooded(zone, pose)
                        || (!wade && self.surfaces.borrow().wet(over_shallows, pose)))
                {
                    continue;
                }

                let cost = WalkSearch::apart(from_pos, exit) + found.more_by(portal);
                found.reach(zone, cost, exit, portal);
            }
        } else {
            let zone = self.zone_at(from_pos, from_surface);
            found.reach(zone, 0.0, from_pos, WalkSearch::NONE);
        }

        let closed = self.closed_ways(pose, swim, wade);
        found.walk(&self.ways, &closed);
        found
    }

    /// For every portal at once, once a pose.
    fn closed_ways(&mut self, pose: &Arc<ShipPose>, swim: bool, wade: bool) -> Arc<Vec<u8>> {
        self.know(pose);
        let way = (if swim { 2 } else { 0 }) + (if wade { 1 } else { 0 });
        if let Some(known) = &self.portals_closed[way] {
            return Arc::clone(known);
        }

        let falling = !(pose.collapsing.is_empty() && pose.collapsed.is_empty());
        if !swim {
            self.flood_every_zone(pose);
            if !wade {
                self.wet_every_portal(pose);
            }
        }

        let ways = Arc::clone(&self.ways);
        let mut closed = vec![0u8; ways.portal_to.len()];
        for (index, close) in closed.iter_mut().enumerate() {
            let other = ways.portal_to[index];
            if (falling && self.doomed(other, pose))
                || (!swim && (self.flooded[other as usize] == 2 || self.shut(index as i32, pose)))
                || (!swim && !wade && self.portal_wet[index] == 2)
            {
                *close = 1;
            }
        }

        let closed = Arc::new(closed);
        self.portals_closed[way] = Some(Arc::clone(&closed));
        closed
    }

    /// The rooms' middles read together.
    fn flood_every_zone(&mut self, pose: &Arc<ShipPose>) {
        let rooms = self.room_zones;
        let middles = self.middles.wet_all();
        for zone in 0..self.zone_count {
            if self.flooded[zone as usize] != 0 {
                continue;
            }

            let under = if zone < rooms {
                middles[zone as usize] == 1
            } else {
                self.is_flooded(zone, pose)
            };
            self.flooded[zone as usize] = if under { 2 } else { 1 };
        }
    }

    /// Their ends read together.
    fn wet_every_portal(&mut self, pose: &Arc<ShipPose>) {
        let ends = self.ends.wet_all();
        for index in 0..self.portal_wet.len() {
            if self.portal_wet[index] != 0 {
                continue;
            }

            let wet = ends[index * 2] == 1 || ends[(index * 2) + 1] == 1;
            self.portal_wet[index] = if wet || self.shut(index as i32, pose) {
                2
            } else {
                1
            };
        }
    }

    /// Flooded or giving way: never entered.
    fn closed(&mut self, zone: i32, pose: &Arc<ShipPose>) -> bool {
        self.flooded(zone, pose) || self.doomed(zone, pose)
    }

    /// Either end under water, or shut (Shut).
    fn wet(&mut self, index: i32, pose: &Arc<ShipPose>) -> bool {
        self.know(pose);
        let at = index as usize;
        if self.portal_wet[at] == 0 {
            let wet = self.ends.wet(index * 2) || self.ends.wet((index * 2) + 1);
            self.portal_wet[at] = if wet || self.shut(index, pose) { 2 } else { 1 };
        }

        self.portal_wet[at] == 2
    }

    /// For the test against Surfaces.Blocked (C#'s reflection on `Shut` and `_doorLeaves`).
    #[doc(hidden)]
    pub fn shut_kept(&mut self, index: i32, pose: &Arc<ShipPose>) -> bool {
        self.shut(index, pose)
    }

    /// Two a portal (WalkDoorLeaves.Lines): see `shut_kept`.
    #[doc(hidden)]
    pub fn door_lines(&self) -> &[Vec3] {
        &self.door_leaves.lines
    }

    /// A watertight door shut across it (Surfaces.Blocked, §5b.2): not even waded through.
    fn shut(&mut self, index: i32, pose: &Arc<ShipPose>) -> bool {
        self.know(pose);
        let at = index as usize;
        if self.portal_shut[at] == 0 {
            let mut shut = false;
            if self.portals[at].ramp == Self::NONE {
                let line = &self.door_leaves.lines;
                shut = self.surfaces.borrow().blocked(
                    line[at * 2],
                    line[(at * 2) + 1],
                    self.step * 2.0,
                    self.step,
                );
            }

            self.portal_shut[at] = if shut { 2 } else { 1 };
        }

        self.portal_shut[at] == 2
    }

    fn know(&mut self, pose: &Arc<ShipPose>) {
        if let Some(known) = &self.pose_known {
            if Arc::ptr_eq(known, pose) {
                return;
            }
        }

        self.pose_known = Some(Arc::clone(pose));
        self.flooded.fill(0);
        self.doomed.fill(0);
        self.portal_wet.fill(0);
        self.platform_flooded = Vec::new();
        self.heights.fill(f64::NAN);
        self.lowest.fill(f64::NAN);
        self.flooded_share = f64::NAN;
        self.lowest_known = false;
        self.portals_closed = [None, None, None, None];
        self.ends.read(pose);
        self.middles.read(pose);
        self.centres.read(pose);
        self.corners.read(pose);

        // A leaf forgets only the portals it may stand across, a funnel coming down every one.
        let felled = !Self::same_falls(&pose.felled, &self.shut_felled);
        if pose.doors_shut != self.shut_doors || pose.opened != self.shut_opened || felled {
            let every = felled;
            self.shut_doors = pose.doors_shut.clone();
            self.shut_opened = pose.opened.clone();
            self.shut_felled = pose.felled.clone();
            self.door_leaves.forget(pose, &mut self.portal_shut, every);
        }
    }

    /// Godot's == of two arrays: funnel, way down and ticks, all the answers kept depend on.
    fn same_falls(a: &[FunnelFall], b: &[FunnelFall]) -> bool {
        if a.len() != b.len() {
            return false;
        }

        a.iter().zip(b).all(|(one, other)| {
            one.fitting.name == other.fitting.name
                && one.fitting.base == other.fitting.base
                && one.fitting.height == other.fitting.height
                && one.fitting.radius == other.fitting.radius
                && one.along == other.along
                && one.warned_at == other.warned_at
                && one.falls_at == other.falls_at
                && one.lands_at == other.lands_at
        })
    }

    fn platforms_wet(&mut self, pose: &Arc<ShipPose>) -> &[u8] {
        self.know(pose);
        if self.platform_flooded.is_empty() {
            self.platform_flooded = self.centres.wet_all();
        }

        &self.platform_flooded
    }

    /// LowestAboveWater, every zone's at once.
    pub fn lowest_all(&mut self, pose: &Arc<ShipPose>) -> &[f64] {
        self.know(pose);
        if !self.lowest_known {
            for zone in 0..self.zone_count {
                self.lowest_above_water(zone, pose);
            }

            self.lowest_known = true;
        }

        &self.lowest
    }

    fn is_flooded(&mut self, zone: i32, pose: &Arc<ShipPose>) -> bool {
        if zone < self.room_zones {
            return self.middles.wet(zone);
        }

        self.platforms_wet(pose);
        self.zone_platforms[zone as usize]
            .iter()
            .all(|&platform| self.platform_flooded[platform as usize] == 1)
    }

    fn touch(a: &ShipPlatform, b: &ShipPlatform) -> bool {
        if !SimMath::is_equal_approx(a.height, b.height) {
            return false;
        }

        let overlap_x = SimMath::min(a.area.end().x, b.area.end().x)
            - SimMath::max(a.area.position.x, b.area.position.x);
        let overlap_z = SimMath::min(a.area.end().y, b.area.end().y)
            - SimMath::max(a.area.position.y, b.area.position.y);
        overlap_x >= -Self::EDGE
            && overlap_z >= -Self::EDGE
            && SimMath::max(overlap_x, overlap_z) > Self::EDGE
    }

    fn root(parent: &[i32], index: i32) -> i32 {
        let mut index = index;
        while parent[index as usize] != index {
            index = parent[index as usize];
        }

        index
    }
}

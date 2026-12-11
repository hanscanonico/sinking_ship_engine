//! The ship as a bot finds its way round it: zones (rooms, then open decks) joined by portals
//! (doorways and ramps), so a path crosses a wall only through a doorway. A bot routes to a zone,
//! then steers locally, never into a flooded zone or one giving way unless it swims or wades out.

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

/// One way from a zone into the next: through a doorway, or along a ramp.
#[derive(Clone, Debug)]
pub struct Portal {
    pub from_zone: i32,
    pub to_zone: i32,
    /// Where it is entered and where it is left: a doorway's middle twice, a ramp's two end points.
    pub entry: Vec3,
    pub exit: Vec3,
    /// Unit vector in the ship plane, the way through.
    pub along: Vec2,
    pub half_width: f64,
    /// The layout's ramp it runs along, or None for a doorway.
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

/// The zones a search has still to settle, cheapest first, ties to the lower zone: a binary heap of (cost, zone).
#[derive(Clone, Debug, Default)]
pub struct OpenSet {
    pub costs: Vec<f64>,
    pub zones: Vec<i32>,
}

impl OpenSet {
    pub fn is_empty(&self) -> bool {
        self.zones.is_empty()
    }

    /// Empties it, for a search to begin again with what room it had.
    pub fn clear(&mut self) {
        self.costs.clear();
        self.zones.clear();
    }

    pub fn push(&mut self, cost: f64, zone: i32) {
        let mut at = self.zones.len();
        self.costs.push(cost);
        self.zones.push(zone);
        while at > 0 {
            let parent = (at - 1) >> 1;
            let above = self.costs[parent];
            if above < cost || (above == cost && self.zones[parent] < zone) {
                break;
            }

            self.costs[at] = above;
            self.zones[at] = self.zones[parent];
            at = parent;
        }

        self.costs[at] = cost;
        self.zones[at] = zone;
    }

    pub fn pop(&mut self) -> i32 {
        let top = self.zones[0];
        let last = self.zones.len() - 1;
        let cost = self.costs[last];
        let zone = self.zones[last];
        self.costs.truncate(last);
        self.zones.truncate(last);
        if last == 0 {
            return top;
        }

        let costs = &mut self.costs;
        let zones = &mut self.zones;
        let mut at = 0;
        loop {
            let mut child = (at * 2) + 1;
            if child >= last {
                break;
            }

            let right = child + 1;
            if right < last
                && (costs[right] < costs[child]
                    || (costs[right] == costs[child] && zones[right] < zones[child]))
            {
                child = right;
            }

            if cost < costs[child] || (cost == costs[child] && zone < zones[child]) {
                break;
            }

            costs[at] = costs[child];
            zones[at] = zones[child];
            at = child;
        }

        costs[at] = cost;
        zones[at] = zone;
        top
    }
}

/// A pose kept to be asked of later (`WalkGraph::lowest_seen`): the pose, and the cells under
/// her zones' corners in its map. What LowestAboveWater reads of a pose, and no more.
pub struct LowestSeen {
    pose: Arc<ShipPose>,
    chain: Option<Chain>,
}

/// The zones and portals a bot routes over, and what it knows of the pose it last read.
pub struct WalkGraph {
    surfaces: Shared<Surfaces>,
    layout: Arc<ShipLayout>,
    /// What building it finds and nothing changes after, each list one for the graph and every
    /// copy of it (`built_like`): a liner's frame has its platforms by the ten thousand.
    ramps: Arc<Vec<ShipRamp>>,
    /// Per platform, the zone of the open deck it belongs to.
    decks: Arc<Vec<i32>>,
    zone_count: i32,
    portals: Arc<Vec<Portal>>,
    /// What a search reads: per zone the portals out of it in found order and the cost of a metre
    /// walked in it (walk over crawl speed in a crawl space, else 1: costs are metres walked); per
    /// portal where it leads, its entry and exit, and its length.
    ways: Arc<WalkWays>,
    /// Per ramp, the zones at its start and end ends, None where it joins nothing.
    ramp_zones: Arc<Vec<Vec<i32>>>,
    /// Per ramp, its portals toward its start end and toward its end end, or None.
    ramp_portals: Arc<Vec<Vec<i32>>>,
    /// A body's width: how far before a portal a bot lines up, and past it it aims.
    lead: f64,
    body_radius: f64,
    step: f64,
    /// Per open deck, its platforms; empty for a room.
    zone_platforms: Arc<Vec<Vec<i32>>>,
    /// Per platform, the rooms standing on it, in layout order: the only ones a body on it can be in.
    platform_rooms: Arc<Vec<Vec<i32>>>,
    /// Its doorways, and the halves of doors' depths held as rooms' (ZoneOn).
    doors: WalkDoors,
    /// The pieces its rooms' floors fall into for a body, and how many zones the rooms and their pieces take, the open decks numbered after them.
    pieces: Shared<WalkPieces>,
    room_zones: i32,
    /// What the last pose asked about says of each zone and portal, worked out the first time it is asked — 0 not yet, 1 no, 2 yes — so a tick pays for each answer once, however many bots share the graph. A pose is a value: one handed in is never changed afterwards.
    pose_known: Option<Arc<ShipPose>>,
    flooded: Vec<u8>,
    doomed: Vec<u8>,
    portal_wet: Vec<u8>,
    /// Per platform under that pose, 1 where the water stands over its middle (Surfaces.Flooded): every platform's read at once, the first time one is asked; empty until then.
    platform_flooded: Vec<u8>,
    /// Per portal, whether a watertight door is shut across it (Shut): good for every pose with the
    /// same doors shut, openings failed and funnels felled as the one it was worked out under.
    portal_shut: Vec<u8>,
    /// Per way a search may go — by swim * 2 + wade — and per portal, 1 where it may not go through it under the pose known: its far zone doomed, flooded, or the portal shut or wet, as the search's flags say. None until a search of that way asks, once a pose.
    portals_closed: [Option<Arc<Vec<u8>>>; 4],
    shut_doors: IndexMap<String, f64>,
    shut_opened: IndexMap<String, i32>,
    shut_felled: Vec<FunnelFall>,
    /// Which portals each door's leaf may stand across, so a door sliding forgets only theirs.
    door_leaves: WalkDoorLeaves,
    /// Per zone under that pose: how high it stands, and its floor's lowest corner; NaN until asked.
    heights: Vec<f64>,
    lowest: Vec<f64>,
    /// The share of her deck area under water under that pose (FloodedShare); NaN until asked.
    flooded_share: f64,
    /// The still points the water answers read against each pose: per portal its entry then exit;
    /// per room its floor's middle; per platform its middle; per zone its floor's corners, from
    /// zone_corners[zone] to zone_corners[zone + 1].
    ends: StillPoints,
    middles: StillPoints,
    centres: StillPoints,
    corners: StillPoints,
    zone_corners: Arc<Vec<i32>>,
    /// Per platform its deck area (PlatformArea), and their sum in layout order: what FloodedShare weighs, read off the layout once and never per pose.
    deck_areas: Arc<Vec<f64>>,
    deck_area: f64,
    /// Whether every zone's _heights and _lowest are known under the pose known.
    heights_known: bool,
    lowest_known: bool,
    /// The search its own ways search with (Route, WadeOut, WayAshore, HighestReachable), started again for each: none of them hands it out or keeps it past its answer.
    own_search: WalkSearch,
}

/// C#'s `double.CompareTo`: NaN before every number and equal to itself, -0 equal to 0.
fn compare_doubles(a: f64, b: f64) -> Ordering {
    if a < b {
        Ordering::Less
    } else if a > b {
        Ordering::Greater
    } else if a == b {
        Ordering::Equal
    } else if a.is_nan() {
        if b.is_nan() {
            Ordering::Equal
        } else {
            Ordering::Less
        }
    } else {
        Ordering::Greater
    }
}

impl WalkGraph {
    pub const NONE: i32 = -1;

    /// How far apart two platforms' edges may be and still meet: the data's rectangles are single precision.
    pub const EDGE: f64 = 0.001;

    /// Past what rounding a sum of Edge and an edge can lose: how much further along x a platform's neighbours are looked for (LinkDecks).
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
            heights_known: false,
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

    /// Per platform, the rooms whose floor stands on it, within a step of its height.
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

    /// Each zone's platforms, once the decks are linked, and its pace: a crawl space's slower.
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

    /// The portals between zones: her stairs, then her doorways, the pieces glued to her main deck.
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

    /// What is kept per zone and per portal for the answers on the water, and each portal's ends and length.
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
                ends.push(portal.entry);
                ends.push(portal.exit);
            }
        }

        self.ends = StillPoints::new(&ends);
    }

    /// The points of her the answers on the water read (StillPoints): the rooms' middles, the platforms' centres and the zones' corners.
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

    /// The graph `new` would build over a Surfaces, copied from one built over another of the same
    /// shape, never honoured: building reads only what a Surfaces is built with, so they are the
    /// same graph (ADR 0010), whatever `like` has been asked since.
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
            heights_known: false,
            lowest_known: false,
            own_search: WalkSearch::new(0),
            surfaces,
        }
    }

    /// Finds what its still points read of a cell map (their cells, the cells under its zones'
    /// corners) before any pose with it is read, for this graph and every copy (`built_like`):
    /// the first bot to read a frame would find them on its tick (ADR 0084). A ShapeWarmer's.
    pub fn read_ahead(&self, map: &Arc<CellMap>) {
        self.ends.locate_ahead(map);
        self.middles.locate_ahead(map);
        self.centres.locate_ahead(map);
        self.corners.chain_ahead(map);
    }

    /// Whether the cells under its zones' corners are found for a cell map (`read_ahead`, or
    /// a copy's first reading under it): what a test asks.
    pub fn read_in(&self, map: &Arc<CellMap>) -> bool {
        self.corners.chained_in(map)
    }

    /// The doors it reads as it puts a point in a zone (WalkDoors.FindDepths adds to them as it reads it).
    pub(crate) fn doors(&self) -> &WalkDoors {
        &self.doors
    }

    pub(crate) fn doors_mut(&mut self) -> &mut WalkDoors {
        &mut self.doors
    }

    /// The zone of her main deck, the first platform at her datum; the first open deck's on a ship with none.
    fn main_deck(&self) -> i32 {
        for (index, platform) in self.layout.platforms.iter().enumerate() {
            if SimMath::is_zero_approx(platform.height) {
                return self.decks[index];
            }
        }

        self.room_zones
    }

    /// The Surfaces it asks.
    pub fn surfaces(&self) -> Shared<Surfaces> {
        self.surfaces.clone()
    }

    pub fn zone_count(&self) -> i32 {
        self.zone_count
    }

    /// Whether a zone is a room, or a piece of one (WalkPieces) — walled, so it floods from its lowest corner up — rather than an open deck.
    fn is_room(&self, zone: i32) -> bool {
        zone >= 0 && zone < self.room_zones
    }

    /// The layout's room a zone is, or is a piece of; None for an open deck.
    pub fn room_of(&self, zone: i32) -> i32 {
        if self.is_room(zone) {
            self.pieces.borrow().room_of(zone)
        } else {
            Self::NONE
        }
    }

    /// The zone of the open deck a platform belongs to.
    pub fn deck_of(&self, platform: i32) -> i32 {
        self.decks[platform as usize]
    }

    /// The deck area of a platform, in m²: none for a floor fitted inside her lines (#148) — her deck area is her decks', so how much of her is under reads as it did before her old voids were places.
    pub fn platform_area(&self, platform: i32) -> f64 {
        let deck = &self.layout.platforms[platform as usize];
        if deck.fitted {
            0.0
        } else {
            deck.area.get_area()
        }
    }

    /// The share of her deck area under water under a pose: each platform by its area, under once the water stands over its middle — a small platform going under floods little of her. Worked out once per pose, however many bots ask.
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

    /// Every portal, in the order they were found.
    pub fn portals(&self) -> &[Portal] {
        &self.portals
    }

    /// The zone a body with its feet at a point on a surface is in: the room holding it, else the
    /// open deck under it; on a ramp, the zone of the end its feet are nearer in height. None on
    /// nothing, and on a ramp whose ends' zones are not yet found (WalkDoors.FindDepths).
    pub fn zone_at(&self, ship_point: Vec3, surface: i32) -> i32 {
        if surface == Surfaces::NONE {
            return Self::NONE;
        }

        let (footing, ramp, platforms) = {
            let deck = self.surfaces.borrow();
            let footing = deck.footing(surface);
            if footing == Surfaces::NONE {
                return Self::NONE;
            }

            (footing, deck.is_ramp(footing), deck.platform_count())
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

        self.zone_on(footing, Vec2::new(ship_point.x, ship_point.z))
    }

    /// Whether a zone is under the water: a room when the middle of its floor is, an open deck when the middle of every platform of it is.
    pub fn flooded(&mut self, zone: i32, pose: &Arc<ShipPose>) -> bool {
        self.know(pose);
        if self.flooded[zone as usize] == 0 {
            self.flooded[zone as usize] = if self.is_flooded(zone, pose) { 2 } else { 1 };
        }

        self.flooded[zone as usize] == 2
    }

    /// Whether a zone is giving way or gone under a pose: an open deck every platform of which the pose has collapsing or collapsed. A room never is — its floor stays when the deck over it goes.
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

    /// Whether legs is a way still to take under a pose: not empty, and no portal on it with an end under water or into a zone flooded or giving way.
    pub fn open(&mut self, legs: &[Portal], pose: &Arc<ShipPose>) -> bool {
        if legs.is_empty() {
            return false;
        }

        for leg in legs {
            let wet = {
                let deck = self.surfaces.borrow();
                deck.wet(leg.entry, pose) || deck.wet(leg.exit, pose)
            };
            if wet || self.flooded(leg.to_zone, pose) || self.doomed(leg.to_zone, pose) {
                return false;
            }
        }

        true
    }

    /// How high a zone stands in the world under a pose: a room by the middle of its floor, an open deck by the highest middle of its platforms.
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

    /// How high the lowest corner of a zone's floor stands above the water it is in under a pose — its cell's, or the sea's — of a room's area, or of every platform of an open deck: a room behind a shut door stays dry as the sea outside rises past its floor, and is seen to flood as its own water rises.
    pub fn lowest_above_water(&mut self, zone: i32, pose: &Arc<ShipPose>) -> f64 {
        self.know(pose);
        let at = zone as usize;
        if self.lowest[at].is_nan() {
            self.lowest[at] = self.floor_lowest(zone);
        }

        self.lowest[at]
    }

    /// How high above its water the floor under a body at a point in a zone stands under a pose, as the water comes for it: a room floods from its lowest corner up, an open deck where the body stands.
    pub fn floor_height(&mut self, zone: i32, at: Vec3, pose: &Arc<ShipPose>) -> f64 {
        if self.is_room(zone) {
            return self.lowest_above_water(zone, pose);
        }

        pose.above_water(at)
    }

    /// A pose kept for `lowest_under`, whatever pose the graph is asked of after it.
    pub fn lowest_seen(&self, pose: &Arc<ShipPose>) -> LowestSeen {
        LowestSeen {
            pose: Arc::clone(pose),
            chain: self.corners.chain_under(pose),
        }
    }

    /// LowestAboveWater of a zone under a pose kept (`lowest_seen`), to the bit, the pose the
    /// graph knows left as it is: a bot asks it of the few zones it weighs, under the pose
    /// of an earlier look too, where every zone's under every pose it saw was most of a think.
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

    /// Adds the four corners of an area, a height up, to corners.
    fn add_corners(corners: &mut Vec<Vec3>, area: Rect2, height: f64) {
        let end = area.end();
        let flat = [
            area.position,
            Vec2::new(end.x, area.position.y),
            end,
            Vec2::new(area.position.x, end.y),
        ];
        for corner in flat {
            corners.push(Vec3::new(corner.x, height, corner.y));
        }
    }

    /// The portals from a body on a surface at a point to the zone goal, shortest by distance
    /// walked. Empty when already there, when either end is nowhere, or when every way is flooded
    /// or wet, unless it may wade (Search).
    pub fn route(
        &mut self,
        from_pos: Vec3,
        from_surface: i32,
        goal: i32,
        pose: &Arc<ShipPose>,
        wade: bool,
    ) -> Vec<Portal> {
        let again = std::mem::take(&mut self.own_search);
        let mut found = self.search(from_pos, from_surface, pose, false, wade, Some(again));
        let legs = self.route_in(&mut found, goal);
        self.own_search = found;
        legs
    }

    /// The shortest wade from a body on a surface at a point, through portals with an end under
    /// water, to the nearest zone not flooded whose floor's lowest corner stands clear_by out of
    /// it: the way out of rooms whose every dry way leads under. Empty when it reaches none.
    pub fn wade_out(
        &mut self,
        from_pos: Vec3,
        from_surface: i32,
        pose: &Arc<ShipPose>,
        clear_by: f64,
    ) -> Vec<Portal> {
        let again = std::mem::take(&mut self.own_search);
        let mut found = self.search(from_pos, from_surface, pose, false, true, Some(again));
        let mut nearest = Self::NONE;
        {
            let cost = found.costs();
            for zone in 0..cost.len() as i32 {
                if cost[zone as usize] == f64::INFINITY
                    || self.flooded(zone, pose)
                    || self.doomed(zone, pose)
                    || self.lowest_above_water(zone, pose) < clear_by
                {
                    continue;
                }

                if nearest == Self::NONE || cost[zone as usize] < cost[nearest as usize] {
                    nearest = zone;
                }
            }
        }

        let legs = self.route_in(&mut found, nearest);
        self.own_search = found;
        legs
    }

    /// The portals to a goal in what a search found, in order: as Route().
    pub fn route_in(&self, found: &mut WalkSearch, goal: i32) -> Vec<Portal> {
        if goal == Self::NONE {
            return Vec::new();
        }

        let way = found.way_to(goal);
        way.iter()
            .map(|&index| self.portals[index as usize].clone())
            .collect()
    }

    /// The shortest way from a body on an open deck into the rooms beside it and back out onto
    /// that deck by another doorway, scored to a point on it: round a wall or stair between them.
    /// Empty when the body is in a room or on nothing, or no room joins its deck twice.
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

    /// The zone standing highest in the world (WorldHeight) of those a body on a surface at a point can reach without crossing a flooded one — its own included, unless it is giving way; None when it stands on nothing.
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

    /// The highest zone of those a search reaches, as HighestReachable().
    pub fn highest_in(&mut self, found: &mut WalkSearch, pose: &Arc<ShipPose>) -> i32 {
        let mut best = Self::NONE;
        let mut best_height = f64::NEG_INFINITY;
        let reached = found.reached();
        let falling = !(pose.collapsing.is_empty() && pose.collapsed.is_empty());
        self.know(pose);
        for (zone, &reach) in reached.iter().enumerate() {
            let zone = zone as i32;
            if reach == 0 || (falling && self.doomed(zone, pose)) {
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

    /// The portal along the stair of a surface out by its end in a zone, or null when neither of its ends is in that zone: the way off it there.
    pub fn way_off(&self, ramp_surface: i32, zone: i32) -> Option<Portal> {
        let ramp = (ramp_surface - self.surfaces.borrow().platform_count()) as usize;
        for end in 0..2 {
            if self.ramp_zones[ramp][end] == zone && self.ramp_portals[ramp][end] != Self::NONE {
                return Some(self.portals[self.ramp_portals[ramp][end] as usize].clone());
            }
        }

        None
    }

    /// The shortest swim from a swimmer at a point over a bottom, through flooded zones and portals
    /// under water, never a zone giving way, to the nearest zone not flooded. Empty when it swims
    /// over nothing or over a zone not flooded, or reaches none.
    pub fn way_ashore(&mut self, from_pos: Vec3, bottom: i32, pose: &Arc<ShipPose>) -> Vec<Portal> {
        let again = std::mem::take(&mut self.own_search);
        let mut found = self.search(from_pos, bottom, pose, true, false, Some(again));
        let mut nearest = Self::NONE;
        {
            let cost = found.costs();
            for zone in 0..cost.len() as i32 {
                if cost[zone as usize] == f64::INFINITY
                    || self.flooded(zone, pose)
                    || self.doomed(zone, pose)
                {
                    continue;
                }

                if nearest == Self::NONE || cost[zone as usize] < cost[nearest as usize] {
                    nearest = zone;
                }
            }
        }

        let legs = self.route_in(&mut found, nearest);
        self.own_search = found;
        legs
    }

    /// Where a body on a surface at a point walks next toward the zone goal: one point, or none when there is no portal to go through.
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

    /// Where a body on a surface walks next to go through a leg: just past it when lined up, else a
    /// body's width further along its axis, so it closes on the axis rather than circling; along
    /// its own line on a portal much wider than a body (Line): a deck's middle holds her gear.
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

    /// Whether a body ahead of a leg's stair head and aside of its axis, within the stair's width, walking on toward a line a body's width further along, is lined up by the time it reaches the head: a body's width inside the stair's sides, so its shoulder never clips their ends (#543).
    fn lines_up_at_head(&self, leg: &Portal, ahead: f64, aside: f64, line: Vec3) -> bool {
        if leg.ramp == Self::NONE || SimMath::abs(aside) >= leg.half_width {
            return false;
        }

        let line_aside = Vec2::new(line.x, line.z).cross(leg.along);
        let at_head = SimMath::lerp(aside, line_aside, -ahead / self.lead);
        SimMath::abs(at_head) <= SimMath::max(leg.half_width - self.body_radius, 0.0)
    }

    /// How far off a leg's axis, across it, a body aside of it walks through it: its own line, kept a body's width inside either side — on the axis through a portal two bodies wide or narrower.
    fn line(&self, leg: &Portal, aside: f64) -> Vec3 {
        let room = SimMath::max(leg.half_width - self.lead, 0.0);
        let side = leg.along.orthogonal() * SimMath::clamp(aside, -room, room);
        Vec3::new(side.x, 0.0, side.y)
    }

    /// The open decks: platforms of one height whose areas meet along an edge share one zone, numbered after the rooms in the order of their first platform.
    fn link_decks(&mut self) {
        let platforms: &[ShipPlatform] = &self.layout.platforms;
        let count = platforms.len();
        let mut parent: Vec<i32> = (0..count as i32).collect();
        let mut heights = vec![0.0; count];
        let mut ends = vec![0.0; count];
        let mut near = vec![0.0; count];
        let mut far = vec![0.0; count];

        // Platforms touch only within Edge along x and at one height: each is tried against those
        // starting no further than its end, never all against all. A deck's root is the lower of
        // two joined roots, so its first platform, whatever order its pairs are found in.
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

        // The places in that order by height, lowest first, each height's in that order: a
        // run per height, which IsEqualApprox's tolerance about one height spans whole.
        let mut by_height: Vec<usize> = (0..count).collect();
        by_height.sort_by(|&one, &other| {
            compare_doubles(heights[platform_at[one]], heights[platform_at[other]])
                .then(one.cmp(&other))
        });
        let mut run_starts: Vec<usize> = Vec::new();
        let mut run_of = vec![0usize; count];
        for sorted in 0..count {
            if sorted == 0
                || compare_doubles(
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

            // The runs of the heights equal to its own: its own, and the next ones down and up
            // while they are — the heights it is equal to lie together about its own.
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

    /// A portal each way along every ramp whose two ends join platforms and that a body could walk (WayThrough.Flight).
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

    /// The zone a body stepping off a flight's end the way outward stands in: the one a body's
    /// width on, unless that is in no room while the end is in one (a foot laid just short of its
    /// room's edge is still in that room, not on an open deck no doorway joins).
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

    /// The zone at a point (x/z) on a platform: the room holding it there, or the one whose half of a door's depth holds it (WalkDoors.DepthRoom), else the platform's open deck.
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

    /// Lazy Dijkstra (WalkSearch) over zones in metres walked from where a body stands, ties to the
    /// lower zone, never into a doomed zone; a swim may go flooded and wet, a wade through wet
    /// portals only. `again`, a search nobody reads, is reused and handed back. Empty on nothing.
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

                if !swim
                    && (self.flooded(zone, pose)
                        || (!wade && self.surfaces.borrow().wet(exit, pose)))
                {
                    continue;
                }

                found.reach(zone, WalkSearch::apart(from_pos, exit), exit, portal);
            }
        } else {
            let zone = self.zone_at(from_pos, footing);
            found.reach(zone, 0.0, from_pos, WalkSearch::NONE);
        }

        let closed = self.closed_ways(pose, swim, wade);
        found.walk(&self.ways, &closed);
        found
    }

    /// Per portal, 1 where a search with swim and wade may not go through it under a pose (Search): worked out for every portal at once, once a pose.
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

    /// Works out flooded for every zone under the pose known at once (_flooded): the rooms' middles read together.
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

    /// Works out Wet for every portal under the pose known at once: their ends read together.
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

    /// Whether a zone is flooded or giving way under a pose: never entered.
    fn closed(&mut self, zone: i32, pose: &Arc<ShipPose>) -> bool {
        self.flooded(zone, pose) || self.doomed(zone, pose)
    }

    /// Whether the portal at an index is closed: either end under water, or a doorway a watertight door is shut across (Shut).
    fn wet(&mut self, index: i32, pose: &Arc<ShipPose>) -> bool {
        self.know(pose);
        let at = index as usize;
        if self.portal_wet[at] == 0 {
            let wet = self.ends.wet(index * 2) || self.ends.wet((index * 2) + 1);
            self.portal_wet[at] = if wet || self.shut(index, pose) { 2 } else { 1 };
        }

        self.portal_wet[at] == 2
    }

    /// What `shut` keeps for a portal at a pose, and the lines across the portals it reads them on (`door_lines`): for the test holding them to Surfaces.Blocked asked afresh (C#'s reflection on `Shut` and `_doorLeaves`).
    #[doc(hidden)]
    pub fn shut_kept(&mut self, index: i32, pose: &Arc<ShipPose>) -> bool {
        self.shut(index, pose)
    }

    /// The door leaves' lines, two a portal (WalkDoorLeaves.Lines): see `shut_kept`.
    #[doc(hidden)]
    pub fn door_lines(&self) -> &[Vec3] {
        &self.door_leaves.lines
    }

    /// Whether the portal at an index is a doorway a watertight door is shut across (Surfaces.Blocked) — the routes a shut door changes (§5b.2): not even waded through.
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

    /// Forgets what an earlier pose said, when a pose is another.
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
        self.heights_known = false;
        self.lowest_known = false;
        self.portals_closed = [None, None, None, None];
        self.ends.read(pose);
        self.middles.read(pose);
        self.centres.read(pose);
        self.corners.read(pose);

        // What stands across a doorway moves only with a door's leaf or a funnel coming down:
        // a leaf forgets only the portals it may stand across, a funnel every one.
        let felled = !Self::same_falls(&pose.felled, &self.shut_felled);
        if !Self::same_shares(&pose.doors_shut, &self.shut_doors)
            || !Self::same_states(&pose.opened, &self.shut_opened)
            || felled
        {
            let every = felled;
            self.shut_doors = pose.doors_shut.clone();
            self.shut_opened = pose.opened.clone();
            self.shut_felled = pose.felled.clone();
            self.door_leaves.forget(pose, &mut self.portal_shut, every);
        }
    }

    /// Whether two poses' doors stand as far shut, name for name: Godot's == of two dictionaries.
    fn same_shares(a: &IndexMap<String, f64>, b: &IndexMap<String, f64>) -> bool {
        if a.len() != b.len() {
            return false;
        }

        a.iter()
            .all(|(key, value)| b.get(key).is_some_and(|other| other == value))
    }

    fn same_states(a: &IndexMap<String, i32>, b: &IndexMap<String, i32>) -> bool {
        if a.len() != b.len() {
            return false;
        }

        a.iter()
            .all(|(key, value)| b.get(key).is_some_and(|other| other == value))
    }

    /// Whether two poses have the same funnels down, in order (Godot's == of two arrays): alike in
    /// funnel, way down and ticks, which is all the answers kept depend on.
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

    /// Per platform, 1 where the water stands over its middle under a pose.
    fn platforms_wet(&mut self, pose: &Arc<ShipPose>) -> &[u8] {
        self.know(pose);
        if self.platform_flooded.is_empty() {
            self.platform_flooded = self.centres.wet_all();
        }

        &self.platform_flooded
    }

    /// Per zone, WorldHeight under a pose: every zone's at once.
    pub fn heights_all(&mut self, pose: &Arc<ShipPose>) -> &[f64] {
        self.know(pose);
        if !self.heights_known {
            for zone in 0..self.zone_count {
                self.world_height(zone, pose);
            }

            self.heights_known = true;
        }

        &self.heights
    }

    /// Per zone, LowestAboveWater under a pose: every zone's at once.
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

    /// Whether two platforms stand at one height and their areas meet along an edge.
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

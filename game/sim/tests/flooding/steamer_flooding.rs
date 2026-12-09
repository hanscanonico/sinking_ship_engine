//! SteamerFloodingTests (from the Godot tests/unit/core/test_steamer_flooding.gd), §5b.4 layer
//! 3, the steamer: pinned seeds' match hits — bow_down_slow, stern_down, heavy_list,
//! two_compartments_and_open_ports, fwd_pocket, door_gives_way, funnel_on_the_bridge, on her
//! coast on_her_side — and explicit hits, each baked alone and with its holes' area × 0.9 and
//! × 1.1 to the same outcome (R21). Outcomes are labels and bands, never exact times.

use std::f64::consts::PI;
use std::sync::{Arc, OnceLock};

use crate::common::flooding::{self, MARGINS};
use crate::common::sinking::{explicit_hit, match_hit, pinned_seed};
use indexmap::IndexSet;
use sim::sinking::must_sink::MustSink;
use sim::sinking::outcome_classifier::Outcome;
use sim::sinking::ship_fitting::{FittingKind, ShipFitting};
use sim::sinking::ship_opening::ShipOpening;
use sim::sinking::ship_power::Power;
use sim::sinking::ship_wall::WallAxis;
use sim::sinking::sink_timeline::{Event, EventKind, TimelineEnd};
use sim::sinking::{HitDamage, HitMapper, IcebergHit, OutcomeClassifier, SeaPhysics};
use sim::sinking::{ShipStructure, SinkBake, SinkTimeline};
use sim::{ExactMath, FunnelFall, SeedStreams, SimMath, SinkScenario, Vec3};

/// Water this far over a floor, in metres, is water.
const WET: f64 = 0.01;

/// on_her_side: at rest, part of her stands at least this far over the sea, in metres.
const DRY_FOOTING: f64 = 1.0;

/// fwd_pocket: her last minute, in seconds before she is gone, when what holds the pocket may
/// give way.
const LAST_MINUTE: f64 = 60.0;

struct Steamer {
    structure: Arc<ShipStructure>,
    sea: Arc<SeaPhysics>,
    scenario: SinkScenario,
}

fn steamer() -> &'static Steamer {
    static STEAMER: OnceLock<Steamer> = OnceLock::new();
    STEAMER.get_or_init(|| Steamer {
        structure: Arc::new(flooding::structure("steamer")),
        sea: Arc::new(flooding::sea()),
        scenario: crate::common::sinking::scenario("steamer_open_sea"),
    })
}

#[test]
fn two_compartments_and_open_ports_ends_gone() {
    let choice = match_hit(pinned_seed("two_compartments_and_open_ports"));
    let damage = choice.damage.as_ref().expect("its damage");
    let walls: Vec<f64> = steamer()
        .structure
        .walls
        .iter()
        .filter(|wall| wall.axis == WallAxis::Across)
        .map(|wall| wall.at)
        .collect();
    let mut compartments = IndexSet::new();
    for opening in &damage.openings {
        let x = opening.centre.x;
        compartments.insert(walls.iter().filter(|&&at| x > at).count());
    }

    assert!(
        compartments.len() >= 2,
        "the hit opens two compartments or more"
    );
    assert!(!damage.left_open.is_empty(), "with portholes left open");
    for scale in MARGINS {
        let timeline = bake(damage, scale);
        assert_eq!(
            timeline.end,
            TimelineEnd::Gone,
            "gone, {}",
            flooding::times(scale)
        );
    }
}

#[test]
fn bow_down_slow_trims_her_by_the_head_before_the_end() {
    // A long gash forward: the bow settles and the water spills aft over the low walls, a long
    // middle, then a fast end — by the head, over 10° before she goes, never listing 7°.
    for scale in MARGINS {
        let what = flooding::times(scale);
        let timeline = pinned("bow_down_slow", scale);
        assert_eq!(timeline.end, TimelineEnd::Gone, "{what}: gone");
        assert!(timeline.gone_at > 600.0, "{what}: slowly, over 10 min");
        let leans = leans(&timeline);
        assert!(leans.x > 10.0, "{what}: over 10° by the head");
        assert!(leans.x > -leans.y, "{what}: by the head, not the stern");
        assert!(leans.z < 7.0, "{what}: listing under 7°");
    }
}

#[test]
fn stern_down_trims_her_by_the_stern_before_the_end() {
    // Holed aft: her after compartments fill and she goes down by the stern, over 10° before
    // she goes.
    for scale in MARGINS {
        let what = flooding::times(scale);
        let timeline = pinned("stern_down", scale);
        assert_eq!(timeline.end, TimelineEnd::Gone, "{what}: gone");
        let leans = leans(&timeline);
        assert!(leans.y < -10.0, "{what}: over 10° by the stern");
        assert!(-leans.y > leans.x, "{what}: by the stern, not the head");
    }
}

#[test]
fn heavy_list_holds_15_degrees_for_5_minutes_afloat() {
    // A gash along her side: her water all on one side, she lies over 15° or more for 5 minutes
    // and longer while afloat — about 8½ minutes, measured — the boats on her high side useless
    // and those on her low side not, until she goes 30–34 min on.
    for scale in MARGINS {
        let what = flooding::times(scale);
        let timeline = pinned("heavy_list", scale);
        let end = if timeline.gone_at >= 0.0 {
            timeline.gone_at
        } else {
            timeline.length()
        };
        let mut longest = 0.0;
        let mut since = -1.0;
        let mut side = 0.0;
        for frame in 0..timeline.frame_at(end) + 1 {
            let heel = heel(&timeline, frame);
            if heel.abs() >= 15.0 && (since < 0.0 || sign(heel) == side) {
                if since < 0.0 {
                    since = timeline.times[frame as usize];
                    side = sign(heel);
                }

                longest = SimMath::max(longest, timeline.times[frame as usize] - since);
            } else {
                since = -1.0;
            }
        }

        assert!(longest >= 300.0, "{what}: 15° or more for 5 min");
        let high = if side > 0.0 { "port" } else { "starboard" };
        let low = if side > 0.0 { "starboard" } else { "port" };
        let useless = flooding::first(&timeline, EventKind::BoatsUseless, high);
        assert!(
            (0.0..=end).contains(&useless),
            "{what}: her {high} boats useless"
        );
        let lowered = flooding::first(&timeline, EventKind::BoatsUseless, low);
        assert!(
            lowered < 0.0 || lowered > useless + 300.0,
            "{what}: her {low} boats not, while she lies over"
        );
    }
}

#[test]
fn light_hit_ends_afloat() {
    // Validation only: no match draws it (the must-sink rule throws it out).
    let damage = damage(crate::common::sinking::hit("light"));
    for scale in MARGINS {
        let what = flooding::times(scale);
        let timeline = bake(&damage, scale);
        assert_eq!(timeline.end, TimelineEnd::Afloat, "afloat, {what}");
        let last = (timeline.count() - 1) as usize;
        assert!(
            flooding::last_heel(&timeline).abs() < 7.0,
            "listing under 7°, {what}"
        );
        assert!(
            timeline.seas[last] < SinkTimeline::MAIN_DECK,
            "her deck clear, {what}"
        );
    }
}

#[test]
fn stokehold_holed_floods_the_engine_room_first_from_its_floor_up() {
    // Holed along her middle, 1 m under her waterline, into the stokehold (#74): of the cells
    // people walk in, the engine room's floods first, its water standing on the stokehold's
    // floor while its galleries, at the lower deck's height, are still dry.
    let structure = &steamer().structure;
    let damage = damage(crate::common::sinking::hit("stokehold"));
    assert_eq!(damage.openings.len(), 1, "the one gash, into the stokehold");
    assert_eq!(damage.openings[0].joins[0], "engine_room");
    let rooms: Vec<&str> = structure
        .cells
        .iter()
        .filter(|cell| !cell.rooms.is_empty() && !cell.name.starts_with("engine_bilge"))
        .map(|cell| cell.name.as_str())
        .collect();
    let engine = &structure.cells[structure.cell_named("engine_room") as usize];
    let mut galleries = f64::INFINITY;
    for room in &crate::common::sinking::layout("steamer").rooms {
        if room.name == "engine room" {
            galleries = SimMath::min(galleries, room.floor_height);
        }
    }

    let gallery = Vec3::new((engine.low.x + engine.high.x) * 0.5, galleries, 0.0);
    for scale in MARGINS {
        let what = flooding::times(scale);
        let timeline = bake(&damage, scale);
        let mut first = "";
        let mut first_at = f64::INFINITY;
        for &cell in &rooms {
            let at = flooding::first(&timeline, EventKind::Flooding, cell);
            if at >= 0.0 && at < first_at {
                first = cell;
                first_at = at;
            }
        }

        assert_eq!(first, "engine_room", "{what}: the engine room floods first");
        let standing = (0..timeline.count()).any(|frame| {
            let on_floor = depth(&timeline, frame, "engine_room") > WET;
            let under = head(&timeline, frame, "engine_room")
                < flooding::up_height(&timeline, frame, gallery);
            on_floor && under
        });
        assert!(
            standing,
            "{what}: water on the stokehold's floor, its galleries dry"
        );
    }
}

#[test]
fn open_porthole_floods_its_cabin_once_under() {
    // The forward compartments holed and the door aft of the engine room jammed open: the
    // after cabins take water through the door. With a cabin's porthole left open too, nothing
    // changes until the sea reaches the porthole; from then the cabin floods through it too.
    let port = opening("port_aft_cabins_s3");
    for scale in MARGINS {
        let what = flooding::times(scale);
        let closed = bake(
            &damage(explicit(1, -2.0, 19.0, &["wtd_engine"], &[])),
            scale,
        );
        let open = bake(
            &damage(explicit(
                1,
                -2.0,
                19.0,
                &["wtd_engine"],
                &["port_aft_cabins_s3"],
            )),
            scale,
        );
        let mut under = -1;
        let mut poured = -1;
        for frame in 0..closed.count().min(open.count()) {
            let before = head(&closed, frame, "aft_cabins");
            let after = head(&open, frame, "aft_cabins");
            if under == -1 && open.seas[frame as usize] > flooding::bottom(&open, frame, port) {
                under = frame;
            }

            if under == -1 {
                assert_eq!(
                    after, before,
                    "{what}: alike while the porthole is dry, s {frame}"
                );
            } else if poured == -1 && after > before + WET {
                poured = frame;
            }
        }

        assert!(under > 0, "{what}: the sea reaches the porthole");
        assert!(
            poured > under - 1,
            "{what}: and the cabin floods through it once it is under"
        );
    }
}

#[test]
fn shut_watertight_door_holds() {
    // The hold and the forepeak holed: she settles by the head until the engine room's floor
    // is under the sea. Behind its shut door it takes no water until the hold's water tops the
    // low wall between them; the door jammed open, it floods long before.
    let structure = &steamer().structure;
    let engine = &structure.cells[structure.cell_named("engine_room") as usize];
    let floor_middle = Vec3::new((engine.low.x + engine.high.x) * 0.5, engine.low.y, 0.0);
    for scale in MARGINS {
        let what = flooding::times(scale);
        let held = bake(&damage(explicit(1, 6.0, 19.0, &[], &[])), scale);
        let plunge = held.frame_at(flooding::first(&held, EventKind::Plunging, ""));
        assert!(
            held.seas[plunge as usize] > flooding::up_height(&held, plunge, floor_middle),
            "{what}: its floor under the sea"
        );
        let over = over_the_wall(&held);
        let wet = flooding::first(&held, EventKind::Flooding, "engine_room");
        assert!(
            wet < 0.0 || wet >= over,
            "{what}: dry until water tops the wall"
        );
        let through = bake(&damage(explicit(1, 6.0, 19.0, &["wtd_hold"], &[])), scale);
        let flooded = flooding::first(&through, EventKind::Flooding, "engine_room");
        let spilled = over_the_wall(&through);
        assert!(flooded > 0.0, "{what}: jammed open, the engine room floods");
        assert!(
            spilled < 0.0 || flooded < spilled,
            "{what}: through the door"
        );
    }
}

#[test]
fn water_spills_over_the_low_hold_wall() {
    let mut top = 0.0;
    for wall in &steamer().structure.walls {
        if wall.name == "bulkhead_hold" {
            top = wall.top;
        }
    }

    assert!(top < 0.0, "the hold's after wall stops short of the deck");
    let gap = opening("over_bulkhead_hold_to_hold");
    for scale in MARGINS {
        let what = flooding::times(scale);
        let timeline = bake(&damage(crate::common::sinking::hit("fast")), scale);
        let spilled = flooding::first(&timeline, EventKind::Spilling, "over_bulkhead_hold_to_hold");
        assert!(spilled > 0.0, "{what}: water passes over it");

        // The step lands where one side's water reaches the top (SinkBake), higher than the
        // other's: a weir, not a doorway.
        let frame = timeline.frame_at(spilled);
        let hold = head(&timeline, frame, "hold");
        let engine = head(&timeline, frame, "engine_room");
        assert!(
            SimMath::max(hold, engine)
                > flooding::bottom(&timeline, frame, gap) - SinkBake::REACHED,
            "{what}: water at its top as it spills"
        );
        assert_ne!(hold, engine, "{what}: higher on one side");
    }
}

#[test]
fn water_runs_down_a_stairwell() {
    for scale in MARGINS {
        let what = flooding::times(scale);
        let timeline = bake(&damage(crate::common::sinking::hit("fast")), scale);
        let ran = flooding::first(
            &timeline,
            EventKind::Spilling,
            "stair_engine_room_deckhouse_hall",
        );
        let down = flooding::first(&timeline, EventKind::Spilling, "stair_aft_cabins_sky");
        assert!(
            down > 0.0,
            "{what}: the sea runs down the after companionway"
        );
        let frame = timeline.frame_at(down);
        let stair = opening("stair_aft_cabins_sky");
        assert!(
            timeline.seas[frame as usize] > flooding::bottom(&timeline, frame, stair),
            "{what}: once the sea is over the deck"
        );
        assert!(
            head(&timeline, frame - 1, "aft_cabins")
                < flooding::bottom(&timeline, frame - 1, stair),
            "{what}: into the cabins under it"
        );
        assert!(ran > 0.0, "{what}: and through the inner stair");
    }
}

#[test]
fn fwd_pocket_traps_the_air_under_the_forecastle_till_her_last_minute() {
    // Down by the head, her hold full to its top: the air under the forecastle is trapped
    // (SH29) long before she goes and holds — losing only what its seams leak — until her last
    // minute, when its doors and the collision bulkhead give way under the plunge (SH31).
    let top = steamer().structure.cell_named("hold_fwd_top");
    for scale in MARGINS {
        let timeline = pinned("fwd_pocket", scale);
        let what = flooding::times(scale);
        assert_eq!(timeline.end, TimelineEnd::Gone, "{what}: gone");
        assert!(OutcomeClassifier::labels(&timeline).contains(&Outcome::ByTheHead));
        let trapped = flooding::first(&timeline, EventKind::Trapped, "hold_fwd_top");
        assert!(trapped >= 0.0, "{what}: its air trapped");
        assert!(
            timeline.gone_at - trapped > 600.0,
            "{what}: ten minutes and more before she goes"
        );
        let held = timeline.gone_at - LAST_MINUTE;
        let vented = flooding::first(&timeline, EventKind::Vented, "hold_fwd_top");
        assert!(
            vented < 0.0 || vented >= held,
            "{what}: held till her last minute"
        );
        for frame in timeline.frame_at(trapped)..timeline.frame_at(held) {
            let pocket = timeline.pockets[((frame * timeline.cells) + top) as usize];
            assert!(
                pocket > 0.0,
                "{what}: still a pocket at {} s",
                timeline.times[frame as usize]
            );
        }
    }
}

#[test]
fn door_gives_way_bursts_a_watertight_door_before_she_goes() {
    // The water behind a shut watertight door climbs to its collapse head: it weeps first,
    // then bursts — once — before she is gone (SH31).
    for scale in MARGINS {
        let timeline = pinned("door_gives_way", scale);
        let what = flooding::times(scale);
        let bursts = before_gone(&timeline, EventKind::GaveWay, "wtd_");
        assert_eq!(bursts.len(), 1, "{what}: one watertight door bursts");
        let door = bursts[0];
        let weeps = flooding::first(&timeline, EventKind::Leaking, &door.name);
        assert!(
            (0.0..=door.seconds).contains(&weeps),
            "{what}: weeping first"
        );
        assert!(door.seconds < timeline.gone_at, "{what}: before she goes");
    }
}

#[test]
fn funnel_on_the_bridge_falls_forward_onto_the_wheelhouse_roof() {
    // Down by the head past her funnel's stays' 15° of trim, it falls toward her bow — onto
    // the wheelhouse roof, the bridge, which collapses under it — before she goes.
    let layout = Arc::new(crate::common::deck::layout("steamer"));
    let mut surfaces = crate::common::deck::surfaces(&layout);
    let funnel = fitting(FittingKind::Funnel);
    for scale in MARGINS {
        let timeline = pinned("funnel_on_the_bridge", scale);
        let what = flooding::times(scale);
        let falls = before_gone(&timeline, EventKind::FunnelFalling, "funnel");
        assert_eq!(falls.len(), 1, "{what}: the funnel falls before she goes");
        let falling = falls[0];
        assert!(falling.along.x > 0.9, "{what}: toward her bow");
        let frame = timeline.frame_at(falling.seconds);
        assert!(
            trim(&timeline, frame) >= funnel.trim_limit_deg - 0.1,
            "{what}: past its trim"
        );
        let fall = FunnelFall::new(funnel, falling.along, 0, 0, 1);
        assert_eq!(
            fall.lands_on(&layout, &mut surfaces),
            vec!["bridge".to_string()],
            "{what}: onto the bridge"
        );
    }
}

#[test]
fn lights_out_early_puts_her_dark_and_afloat() {
    // Her generator stops in the first half of her bake and the engine room goes dark at once,
    // the saloon dim on emergency power; it runs again once she is back within its margin, and
    // once the emergency minutes are spent nothing lights her, afloat to the bake's end (SH31).
    let structure = &steamer().structure;
    let engine = structure.cell_named("engine_room");
    let saloon = structure.cell_named("saloon");
    let generator = fitting(FittingKind::Generator);
    let damage = damage(crate::common::sinking::hit("lights_out_early"));
    for scale in MARGINS {
        let timeline = bake(&damage, scale);
        let what = flooding::times(scale);
        let stopped = flooding::first(&timeline, EventKind::PowerLost, &generator.name);
        assert!(timeline.gone_at < 0.0, "{what}: afloat");
        assert!(
            (0.0..=timeline.length() * 0.5).contains(&stopped),
            "{what}: in her first half"
        );
        let frame = timeline.frame_at(stopped);
        assert_eq!(
            timeline.lit(frame, engine),
            Power::Dark as i32,
            "{what}: engine room dark"
        );
        assert_eq!(
            timeline.lit(frame, saloon),
            Power::Emergency as i32,
            "{what}: saloon dim"
        );
        assert_eq!(
            timeline.lit(frame - 1, engine),
            Power::Main as i32,
            "{what}: lit till then"
        );
        let dark = flooding::first(&timeline, EventKind::LightsOut, "");
        let mut off = 0.0;
        let mut since = -1.0;
        let mut backs = 0;
        for happened in &timeline.events {
            if happened.seconds > dark {
                break;
            }

            if happened.kind == EventKind::PowerLost {
                since = happened.seconds;
            } else if happened.kind == EventKind::PowerBack {
                off += happened.seconds - since;
                backs += 1;
            }
        }

        off += dark - since;
        assert!(backs > 0, "{what}: running again within its margin");
        let minutes = generator.emergency_minutes * 60.0;
        assert!(
            (off - minutes).abs() <= 1e-3,
            "{what}: dark once its minutes are spent ({off} s, not {minutes} s)"
        );
        assert!(
            dark < timeline.length() - 600.0,
            "{what}: ten minutes and more before the end"
        );
    }
}

#[test]
fn on_her_side_comes_to_rest_aground_with_part_of_her_dry() {
    // On her coast, 6 m of water under her (SH32): holed in her after peak and her starboard
    // after bilge, she settles by the stern onto the bottom and comes to rest there upright,
    // her highest corner nearly 7 m out of the water — a wreck with dry footing (Q21).
    let her = steamer();
    let coast = Arc::new(crate::common::sinking::scenario("steamer_coast"));
    let stream = SeedStreams::derive(pinned_seed("on_her_side"), "sink");
    let choice = MustSink::choose(&her.structure, &coast, &stream, &her.sea);
    for scale in MARGINS {
        let timeline = bake(choice.damage.as_ref().expect("its damage"), scale);
        let what = flooding::times(scale);
        assert_eq!(
            timeline.end,
            TimelineEnd::Aground,
            "{what}: at rest on the bottom"
        );
        let last = timeline.count() - 1;
        assert!(
            freeboard(&timeline, last) > DRY_FOOTING,
            "{what}: part of her dry"
        );
    }
}

/// A damage baked with every hole of its gash scale times as big, every state the physics
/// stepped through kept: two bakes alike up to a moment keep their steps alike up to it.
fn bake(damage: &HitDamage, scale: f64) -> Arc<SinkTimeline> {
    let her = steamer();
    let mut scaled = flooding::scaled(damage, scale);
    scaled.sea_depth = damage.sea_depth;
    flooding::uncompacted(&her.structure, scaled, &her.sea, her.scenario.bake_cap)
}

/// An explicit hit on the steamer, mapped as a tool's HIT= maps it.
fn damage(hit: IcebergHit) -> HitDamage {
    let her = steamer();
    let bands = her.scenario.hit.as_ref().expect("her bands");
    (*HitMapper::map_explicit(&Arc::new(hit), &her.structure, bands)).clone()
}

/// SimFixtures.explicit_hit 1 m deep, 5 cm wide, biting 1.5 m, with the doors jammed and the
/// openings left open.
fn explicit(side: i32, from: f64, to: f64, jammed: &[&str], left_open: &[&str]) -> IcebergHit {
    let mut hit = explicit_hit(side, from, to, 1.0, 0.05, 1.5);
    hit.jammed = jammed.iter().map(|name| name.to_string()).collect();
    hit.left_open = left_open.iter().map(|name| name.to_string()).collect();
    hit
}

fn head(timeline: &SinkTimeline, frame: i32, cell_name: &str) -> f64 {
    let cell = steamer().structure.cell_named(cell_name);
    timeline.heads[((frame * timeline.cells) + cell) as usize]
}

/// How deep a cell's water stands over its lowest corner at a kept step.
fn depth(timeline: &SinkTimeline, frame: i32, cell_name: &str) -> f64 {
    let structure = &steamer().structure;
    let cell = &structure.cells[structure.cell_named(cell_name) as usize];
    let mut lowest = f64::INFINITY;
    for corner in 0..8 {
        let point = flooding::corner(cell.low, cell.high, corner);
        lowest = SimMath::min(lowest, flooding::up_height(timeline, frame, point));
    }

    head(timeline, frame, cell_name) - lowest
}

fn opening(opening_name: &str) -> &'static ShipOpening {
    flooding::opening(&steamer().structure, opening_name)
        .unwrap_or_else(|| panic!("{opening_name}"))
}

/// Her last fitting of a kind.
fn fitting(kind: FittingKind) -> &'static ShipFitting {
    steamer()
        .structure
        .fittings
        .iter()
        .rev()
        .find(|fitting| fitting.kind == kind)
        .expect("her fitting")
}

/// A pinned seed's match hit — after the must-sink rule — baked with its holes scaled.
fn pinned(seed_name: &str, scale: f64) -> Arc<SinkTimeline> {
    let choice = match_hit(pinned_seed(seed_name));
    bake(choice.damage.as_ref().expect("its damage"), scale)
}

/// C#'s Math.Sign, as a double.
fn sign(value: f64) -> f64 {
    if value > 0.0 {
        1.0
    } else if value < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// A timeline's list at a kept step, in degrees: starboard down, as the HUD reads it.
fn heel(timeline: &SinkTimeline, frame: i32) -> f64 {
    let r = &timeline.rotations;
    let at = frame as usize * 9;
    ExactMath::atan2(r[at + 7], r[at + 8]) * 180.0 / PI
}

/// A timeline's trim at a kept step, in degrees: bow down, as the HUD reads it.
fn trim(timeline: &SinkTimeline, frame: i32) -> f64 {
    let r = &timeline.rotations;
    let at = frame as usize * 9;
    ExactMath::atan2(-r[at + 3], r[at]) * 180.0 / PI
}

/// The most a timeline trims her either way before she is gone — by the head positive (x),
/// by the stern (y) — and the most it lists her before her deck goes under (z).
fn leans(timeline: &SinkTimeline) -> Vec3 {
    let gone = timeline.frame_at(timeline.gone_at);
    let plunge = timeline.frame_at(flooding::first(timeline, EventKind::Plunging, ""));
    let mut head = 0.0;
    let mut stern = 0.0;
    let mut list = 0.0;
    for frame in 0..gone + 1 {
        head = SimMath::max(head, trim(timeline, frame));
        stern = SimMath::min(stern, trim(timeline, frame));
        if frame <= plunge {
            list = SimMath::max(list, heel(timeline, frame).abs());
        }
    }

    Vec3::new(head, stern, list)
}

/// The second water first tops the hold's after wall into the engine room, from the hold or a
/// side void; infinite for never.
fn over_the_wall(timeline: &SinkTimeline) -> f64 {
    let mut first = f64::INFINITY;
    for happened in &timeline.events {
        if happened.kind == EventKind::Spilling && happened.name.starts_with("over_bulkhead_hold") {
            first = SimMath::min(first, happened.seconds);
        }
    }

    first
}

/// Every event of a kind before she is gone, its name's prefix as given.
fn before_gone<'a>(timeline: &'a SinkTimeline, kind: EventKind, prefix: &str) -> Vec<&'a Event> {
    timeline
        .events
        .iter()
        .filter(|happened| {
            happened.seconds <= timeline.gone_at
                && happened.kind == kind
                && happened.name.starts_with(prefix)
        })
        .collect()
}

/// How high her highest cell corner stands over the sea at a kept step, in metres.
fn freeboard(timeline: &SinkTimeline, frame: i32) -> f64 {
    let mut highest = f64::NEG_INFINITY;
    for cell in &steamer().structure.cells {
        for corner in 0..8 {
            let point = flooding::corner(cell.low, cell.high, corner);
            highest = SimMath::max(highest, flooding::up_height(timeline, frame, point));
        }
    }

    highest - timeline.seas[frame as usize]
}

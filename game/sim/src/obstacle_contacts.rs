//! Surfaces' working of what holds a body back in the deck plane; it keeps nothing.

use crate::eye_clearance::STAIR_DEPTH;
use crate::plane_shapes::PlaneShapes;
use crate::rect2::Rect2;
use crate::ship_blocker::BlockerShape;
use crate::ship_ramp::{RampAxis, ShipRamp};
use crate::sim_math::SimMath;
use crate::surfaces;
use crate::surfaces::{Contact, Foot, ObstacleBody, Surfaces};
use crate::vec2::Vec2;
use crate::vec3::Vec3;

pub struct ObstacleContacts;

impl ObstacleContacts {
    /// Always a list of its own; `into` is not written to.
    pub fn contacts(
        surfaces: &Surfaces,
        body: &ObstacleBody,
        _into: Option<&[surfaces::Contact]>,
    ) -> Vec<surfaces::Contact> {
        Self::contacts_wide(surfaces, body, Vec2::ZERO)
    }

    /// Of a box whose inner half is `half`, its corners rounded by the body's radius.
    pub fn contacts_wide(
        surfaces: &Surfaces,
        body: &ObstacleBody,
        half: Vec2,
    ) -> Vec<surfaces::Contact> {
        let mut found = Vec::new();
        gather(surfaces, body, half, Foot::FLAT, Some(&mut found));
        PlaneShapes::deepest_per_direction(found)
    }

    /// Of a body whose foot is `foot`: a top's edge, a stair's side hold it by less.
    pub fn contacts_footed(
        surfaces: &Surfaces,
        body: &ObstacleBody,
        foot: Foot,
    ) -> Vec<surfaces::Contact> {
        let mut found = Vec::new();
        gather(surfaces, body, Vec2::ZERO, foot, Some(&mut found));
        PlaneShapes::deepest_per_direction(found)
    }

    /// `!contacts(..).is_empty()` to the last case, with nothing made.
    pub fn any(surfaces: &Surfaces, body: &ObstacleBody) -> bool {
        gather(surfaces, body, Vec2::ZERO, Foot::FLAT, None)
    }

    /// Of what moves alone: her crates, her doors' leaves and her funnels lying down.
    pub fn any_moved(surfaces: &Surfaces, body: &ObstacleBody) -> bool {
        moved(surfaces, body, Vec2::ZERO, 0.0, None)
    }
}

fn ball_reach(round: f64, radius: f64, drop: f64) -> f64 {
    if drop < round {
        SimMath::min(SimMath::sqrt(drop * (2.0 * round - drop)), radius)
    } else {
        radius
    }
}

/// Without `contacts_found`, true at the first contact no seam can take out (`unseam`).
fn gather(
    s: &Surfaces,
    body: &ObstacleBody,
    half: Vec2,
    Foot {
        round,
        bevel,
        up,
        awash,
        low: crawled,
    }: Foot,
    mut contacts_found: Option<&mut Vec<Contact>>,
) -> bool {
    let ObstacleBody {
        ship_point,
        radius,
        body_height,
        step,
        except_prop: _,
        crawl_height: _,
        crawl_reach,
        there,
    } = *body;
    let any = contacts_found.is_none();
    let tops = &s.tops;
    let bottoms = &s.bottoms;
    let first_top = s.first_top;
    let first_ramp = s.first_ramp;

    // Flat pieces holding the body, and the corner contacts by place, for `unseam`.
    let mut flats: Vec<Rect2> = Vec::new();
    let mut cornered: Vec<usize> = Vec::new();
    let mut cornered_at: Vec<Vec2> = Vec::new();
    let mut cornered_of: Vec<usize> = Vec::new();
    let point = Vec2::new(ship_point.x, ship_point.z);
    let feet = ship_point.y;

    let reach_up = feet + step;
    let head = feet + body_height;
    // A swimmer: a top just over what it swims over holds it by a share, whole `awash` over that.
    let swum = |top: f64| match awash > 0.0 {
        true => SimMath::min((top - reach_up) / awash, 1.0),
        false => 1.0,
    };

    // A round foot dropped `top - feet` under a top's edge reaches it by less (ADR 0271).
    let reach_of = |top: f64| ball_reach(round, radius, top - feet) * swum(top);
    let reach_in = if crawl_reach < 0.0 {
        radius
    } else {
        crawl_reach
    };
    let wide = half != Vec2::ZERO;
    let out = Vec2::new(radius, radius) + half;
    let box_ = Rect2::new(point - out, out * 2.0);
    // A box met as its inner rectangle's middle, by what it meets grown that much.
    let grown = |area: Rect2| match wide {
        true => Rect2::new(area.position - half, area.size + (half * 2.0)),
        false => area,
    };
    // On its feet a body is met by a deck its head has yet to come up to (`head_share`).
    let over = if bevel > 0.0 { HEAD_EASE } else { 0.0 };
    let near = s.grid.near_shared(box_, reach_up, head + over);
    let mut stair = Surfaces::UNASKED;
    for &surface in near.iter() {
        if surface < first_top {
            continue;
        }

        let index = surface as usize;
        if !(reach_up < tops[index] && head > bottoms[index]) {
            continue;
        }

        if stair == Surfaces::UNASKED {
            stair = stair_under(s, point, feet, step);
        }

        if !(bevel > 0.0 && rails(s, surface, stair))
            && crawls_under(s, surface, body, reach_in, stair)
        {
            continue;
        }

        let blocker = s.blocker_ref(surface);
        let contact;
        if blocker.shape == BlockerShape::Box {
            // Off a ledge it crawled along, no floor is under it: what it is in under lets it fall.
            let nearest = point.clamp(blocker.area.position, blocker.area.end());
            if nearest == point && bottoms[index] >= feet + crawled && !rails(s, surface, stair) {
                continue;
            }

            // On a stair a box clears a top by the stair's height at the top, as its middle does.
            let hers = point.clamp(blocker.area.position, blocker.area.end());
            let stepped = along(s, stair, hers, feet) + step;
            if tops[index] <= stepped {
                continue;
            }

            let area = grown(blocker.area);
            let nearest = point.clamp(area.position, area.end());

            let low = low_share(s, body, stair, hers, tops[index], bevel);
            let reach = reach_of(tops[index]) * low;
            contact = PlaneShapes::rect_contact(area, point, reach);
            if contact.is_some() {
                flats.push(area);
                if nearest.x != point.x && nearest.y != point.y {
                    if let Some(found) = contacts_found.as_deref() {
                        cornered.push(found.len());
                    }

                    cornered_at.push(nearest);
                    cornered_of.push(flats.len() - 1);
                } else if any {
                    return true;
                }
            }
        } else {
            contact = match wide {
                true => PlaneShapes::box_off_circle(point, half, radius, blocker),
                false => {
                    let reach = reach_of(tops[index]);
                    PlaneShapes::circle_contact(blocker.centre, blocker.radius, point, reach)
                }
            };
            if contact.is_some() && any {
                return true;
            }
        }

        if let (Some(contact), Some(found)) = (contact, contacts_found.as_deref_mut()) {
            found.push(contact);
        }
    }

    let gone = &s.gone;
    let areas = &s.areas;
    let mut roof: Option<Option<usize>> = None;
    for &surface in near.iter() {
        if surface >= first_top {
            break;
        }

        let index = surface as usize;
        if gone[index] == 1 {
            continue;
        }

        // Of a stair open beneath, what is too low to walk in under.
        let area = match s.ramp(surface) {
            Some(ramp) => ramp.too_low_for(head),
            None => areas[index],
        };
        let closest = point.clamp(area.position, area.end());
        let top = s.height_at(surface, Vec3::new(closest.x, 0.0, closest.y));
        if !(reach_up < top && head + over > bottoms[index]) {
            continue;
        }

        // In the air, in a floor under a step from its top: it steps up onto it (`Movement::ground`).
        if closest == point && top <= feet + up {
            continue;
        }

        let mut eased = 1.0;
        if head <= bottoms[index] {
            if surface >= first_ramp || closest == point {
                continue;
            }

            if stair == Surfaces::UNASKED {
                stair = stair_under(s, point, feet, step);
            }

            eased = head_share(s, stair, bottoms[index] - body_height, feet);
            if eased <= 0.0 {
                continue;
            }
        }

        // A slab is all edge: a body there, wholly in under its area, is at no edge of it.
        let within = match wide {
            true => Rect2::new(area.position + half, area.size - (half * 2.0)),
            false => area,
        };
        if there
            && surface < first_ramp
            && bottoms[index] == top
            && PlaneShapes::inside(within, point, radius)
        {
            continue;
        }

        if stair == Surfaces::UNASKED {
            stair = stair_under(s, point, feet, step);
        }

        // Off a ledge, the deck it is in under and those that carry it on let it fall, as a wall.
        let spare = |index: usize| bottoms[index] >= feet + crawled;
        if surface < first_ramp && stair == Surfaces::NONE && spare(index) {
            let over = *roof.get_or_insert_with(|| {
                let decks = near.iter().map(|&deck| deck as usize);
                let mut decks = decks.take_while(|&deck| deck < first_ramp as usize);
                decks.find(|&deck| {
                    let area = areas[deck];
                    gone[deck] != 1
                        && spare(deck)
                        && point == point.clamp(area.position, area.end())
                        && SimMath::min(area.size.x, area.size.y) >= 2.0 * radius
                })
            });
            let carried =
                |deck: usize| closest == closest.clamp(areas[deck].position, areas[deck].end());
            if over.is_some_and(carried) {
                continue;
            }
        }

        let mut low = 1.0;
        if surface < first_ramp {
            let stepped = along(s, stair, closest, feet) + step;
            if top <= stepped {
                continue;
            }

            low = low_share(s, body, stair, closest, top, bevel);
        }

        // A deck's edge along the stair's side holds from the stair's foot: no floor to duck to there.
        let beside = eased < 1.0
            && match s.ramps[(stair - first_ramp) as usize].axis {
                RampAxis::X => closest.x == point.x,
                RampAxis::Z => closest.y == point.y,
            }
            && !ducks_at(s, surface, body, reach_in, bottoms[index] - body_height);
        if !beside
            && !(bevel > 0.0 && rails(s, surface, stair))
            && crawls_under(s, surface, body, reach_in, stair)
        {
            continue;
        }

        let contact = if surface >= first_ramp && closest == point {
            let ramp = &s.ramps[(surface - first_ramp) as usize];
            let up_it = PlaneShapes::climb_contact(ramp, point, radius, reach_up);
            Some(match out_from_under(ramp, area, point, radius) {
                Some(out) if out.depth < up_it.depth => out,
                _ => up_it,
            })
        } else {
            let mut reach = reach_of(top) * eased * low;
            if let Some(ramp) = s.ramp(surface) {
                if bevel > 0.0 {
                    reach *= side_share(ramp, top - reach_up, bevel);
                }

                if ramp.open {
                    reach -= grazed(ramp, point, head);
                }
            }

            PlaneShapes::rect_contact(grown(area), point, reach)
        };
        if let Some(contact) = contact {
            let place = contacts_found.as_deref().map(Vec::len);
            if let Some(found) = contacts_found.as_deref_mut() {
                found.push(contact);
            }

            let mut seam = false;
            if surface < first_ramp {
                let area = grown(area);
                let closest = point.clamp(area.position, area.end());
                flats.push(area);
                if closest.x != point.x && closest.y != point.y {
                    seam = true;
                    if let Some(place) = place {
                        cornered.push(place);
                    }

                    cornered_at.push(closest);
                    cornered_of.push(flats.len() - 1);
                }
            }

            if any && !seam {
                return true;
            }
        }
    }

    if !cornered_at.is_empty() {
        match contacts_found.as_deref_mut() {
            None => {
                if stays(&flats, &cornered_at, &cornered_of, point) {
                    return true;
                }
            }
            Some(found) => unseam(found, &flats, &cornered, &cornered_at, &cornered_of, point),
        }
    }

    let held = moved(s, body, half, round, contacts_found.as_deref_mut());
    match contacts_found {
        None => held,
        Some(found) => !found.is_empty(),
    }
}

/// Her crates, her doors' leaves and her funnels lying down.
fn moved(
    s: &Surfaces,
    body: &ObstacleBody,
    half: Vec2,
    round: f64,
    mut contacts_found: Option<&mut Vec<Contact>>,
) -> bool {
    let radius = body.radius;
    let point = Vec2::new(body.ship_point.x, body.ship_point.z);
    let reach_up = body.ship_point.y + body.step;
    let head = body.ship_point.y + body.body_height;
    let stands = &s.stands;
    let mut props = Vec::new();
    let reach = radius + SimMath::max(half.x, half.y);
    stands.near_into(&mut props, point.x, point.y, reach, body.except_prop);
    for &prop in &props {
        let under_it = stands.feet[prop as usize];
        if !(reach_up < under_it.y + stands.heights[prop as usize] && head > under_it.y) {
            continue;
        }

        let centre = Vec2::new(under_it.x, under_it.z);
        // Off its feet a prop's top holds it by the ball's reach too, as her tops do (ADR 0271).
        let drop = under_it.y + stands.heights[prop as usize] - body.ship_point.y;
        let reach = ball_reach(round, radius, drop);
        if let Some(mut contact) = stands.contact_of(prop, centre, point, half, reach) {
            let Some(found) = contacts_found.as_deref_mut() else {
                return true;
            };

            contact.prop = prop;
            found.push(contact);
        }
    }

    // A box meets a leaf or a fallen funnel as the circle within its shorter side.
    let radius = radius + SimMath::min(half.x, half.y);
    let doors = s.doors.borrow();
    match contacts_found {
        None => {
            doors.holds(point, reach_up, head, radius)
                || s.fallen.holds(point, reach_up, head, radius)
        }
        Some(found) => {
            doors.add_contacts(point, reach_up, head, radius, found);
            s.fallen.add_contacts(point, reach_up, head, radius, found);
            !found.is_empty()
        }
    }
}

/// Whether `unseam` would leave any of the cornered.
fn stays(flats: &[Rect2], at: &[Vec2], of: &[usize], point: Vec2) -> bool {
    for index in 0..at.len() {
        let mut seam = false;
        for (other, flat) in flats.iter().enumerate() {
            if other != of[index] && PlaneShapes::carries_on(*flat, at[index], point) {
                seam = true;
                break;
            }
        }

        if !seam {
            return true;
        }
    }

    false
}

/// Two abutting pieces' edges are one edge: a corner another flat carries on holds nothing back.
fn unseam(
    found: &mut Vec<Contact>,
    flats: &[Rect2],
    cornered: &[usize],
    at: &[Vec2],
    of: &[usize],
    point: Vec2,
) {
    let mut out = vec![false; found.len()];
    for index in 0..cornered.len() {
        for (other, flat) in flats.iter().enumerate() {
            if other != of[index] && PlaneShapes::carries_on(*flat, at[index], point) {
                out[cornered[index]] = true;
                break;
            }
        }
    }

    let mut place = 0;
    found.retain(|_| {
        let keep = !out[place];
        place += 1;
        keep
    });
}

/// A thin box along the side of the stair a body stands on: its handrail, ducked under by none.
fn rails(s: &Surfaces, surface: i32, stair: i32) -> bool {
    if stair < s.first_ramp || surface < s.first_top {
        return false;
    }

    let ramp = &s.ramps[(stair - s.first_ramp) as usize];
    let (area, flight) = (s.areas[surface as usize], ramp.area);
    let pick = |along: f64, across: f64| match ramp.axis {
        RampAxis::X => (along, across),
        RampAxis::Z => (across, along),
    };
    let (from, low) = pick(area.position.x, area.position.y);
    let (to, high) = pick(area.end().x, area.end().y);
    let (run_from, near) = pick(flight.position.x, flight.position.y);
    let (run_to, far) = pick(flight.end().x, flight.end().y);
    high - low <= RAIL_THICK
        && from >= run_from - RAIL_PAST
        && to <= run_to + RAIL_PAST
        && (SimMath::abs(high - near) <= RAIL_THICK || SimMath::abs(low - far) <= RAIL_THICK)
}

/// Metres: a stair's rail is no thicker, lies no further from its side, and ends within its run.
const RAIL_THICK: f64 = 0.15;
const RAIL_PAST: f64 = 0.05;

/// A floor within a step a reach in from the edge, with `crawl_height` of headroom.
fn crawls_under(s: &Surfaces, surface: i32, body: &ObstacleBody, reach: f64, stair: i32) -> bool {
    let point = Vec2::new(body.ship_point.x, body.ship_point.z);
    let feet = body.ship_point.y;
    let step = body.step;
    let crawl_height = body.crawl_height;
    let underside = s.bottoms[surface as usize];
    if underside < feet + crawl_height && stair == Surfaces::NONE {
        return false;
    }

    let area = s.areas[surface as usize];
    let closest = point.clamp(area.position, area.end());
    let mut under_it = closest;
    if closest != point {
        under_it = under_it + ((closest - point).normalized() * reach);
    }

    let low = SimMath::min(along(s, stair, under_it, feet), feet);
    if underside < low + crawl_height {
        return false;
    }

    let at = Vec3::new(under_it.x, feet + step, under_it.y);
    let ground = s.highest_at_or_below(at, s.first_top, Surfaces::NONE);
    if ground == Surfaces::NONE {
        return false;
    }

    let height = s.height_at(ground, at);
    height >= low - step && underside - height >= crawl_height
}

/// Whether a body come up to `level` has a floor there to duck to under the surface.
fn ducks_at(s: &Surfaces, surface: i32, body: &ObstacleBody, reach: f64, level: f64) -> bool {
    let point = Vec2::new(body.ship_point.x, body.ship_point.z);
    let area = s.areas[surface as usize];
    let closest = point.clamp(area.position, area.end());
    let under_it = closest + ((closest - point).normalized() * reach);
    let at = Vec3::new(under_it.x, level + body.step, under_it.y);
    let ground = s.highest_at_or_below(at, s.first_top, Surfaces::NONE);
    if ground == Surfaces::NONE {
        return false;
    }

    let height = s.height_at(ground, at);
    height >= level - body.step && s.bottoms[surface as usize] - height >= body.crawl_height
}

/// Metres a body on a stair climbs under a deck's edge while that edge takes hold of it, at most.
const HEAD_EASE: f64 = 0.5;

/// The share of its reach a deck's edge holds a body on a stair by: 1 with its feet at `fits`.
fn head_share(s: &Surfaces, stair: i32, fits: f64, feet: f64) -> f64 {
    if stair < s.first_ramp {
        return 0.0;
    }

    let ramp = &s.ramps[(stair - s.first_ramp) as usize];
    let foot = SimMath::min(ramp.start_height, ramp.end_height);
    let head = SimMath::max(ramp.start_height, ramp.end_height);
    let over = SimMath::min(fits - foot, HEAD_EASE);
    if head <= fits || over <= 0.0 {
        return 0.0;
    }

    SimMath::clamp(1.0 - (fits - feet) / over, 0.0, 1.0)
}

/// Out from under an open stair where it is too `low`, toward its head; none where it all is.
fn out_from_under(ramp: &ShipRamp, low: Rect2, point: Vec2, radius: f64) -> Option<Contact> {
    let (before, past) = (
        low.position - ramp.area.position,
        ramp.area.end() - low.end(),
    );
    let (way, depth) = if before.x > 0.0 {
        (Vec2::LEFT, point.x - low.position.x)
    } else if past.x > 0.0 {
        (Vec2::RIGHT, low.end().x - point.x)
    } else if before.y > 0.0 {
        (Vec2::UP, point.y - low.position.y)
    } else if past.y > 0.0 {
        (Vec2::DOWN, low.end().y - point.y)
    } else {
        return None;
    };
    Some(Contact::new(way, depth + radius, -1))
}

/// Metres a body beside an open stair may graze its low part's corner by and still go on past it.
const GRAZE: f64 = 0.05;

/// What it is spared of `GRAZE`: none ahead of the stair, or its head well over a stringer.
fn grazed(ramp: &ShipRamp, point: Vec2, head: f64) -> f64 {
    let (low, high) = (ramp.area.position, ramp.area.end());
    let ahead = match ramp.axis {
        RampAxis::X => point.y >= low.y && point.y <= high.y,
        RampAxis::Z => point.x >= low.x && point.x <= high.x,
    };
    if ahead {
        return 0.0;
    }

    let stringer = ramp.height_at(point.x, point.y) - STAIR_DEPTH;
    GRAZE * (1.0 - SimMath::clamp((head - stringer) / HEAD_EASE, 0.0, 1.0))
}

/// The share of its reach a stair's side holds a body by, `over` above a step (ADR 0275).
fn side_share(ramp: &ShipRamp, over: f64, bevel: f64) -> f64 {
    let length = match ramp.axis {
        RampAxis::X => ramp.area.size.x,
        RampAxis::Z => ramp.area.size.y,
    };
    let rise = SimMath::abs(ramp.end_height - ramp.start_height);
    if rise == 0.0 {
        return 1.0;
    }

    SimMath::min(over * length / (rise * bevel), 1.0)
}

/// The share a top it could stand over holds a body by, along the side of its own stair (ADR 0309).
fn low_share(
    s: &Surfaces,
    body: &ObstacleBody,
    stair: i32,
    hers: Vec2,
    top: f64,
    bevel: f64,
) -> f64 {
    if bevel <= 0.0 || stair < s.first_ramp {
        return 1.0;
    }

    let point = Vec2::new(body.ship_point.x, body.ship_point.z);
    let ramp = &s.ramps[(stair - s.first_ramp) as usize];
    let beside = match ramp.axis {
        RampAxis::X => hers.x == point.x,
        RampAxis::Z => hers.y == point.y,
    };
    let over = top - (ramp.height_at(hers.x, hers.y) + body.step);
    let share = side_share(ramp, over, bevel);
    // Where it is and as far in as the top would let it: over the top's own edge.
    let free = |at: Vec2| stands_over(s, body, at, top);
    match beside && share < 1.0 && free(point) && free(hers) {
        true => share,
        false => 1.0,
    }
}

/// Stood at the top's level at `point`, none of her would hold it: no rail by it, no wall over it.
fn stands_over(s: &Surfaces, body: &ObstacleBody, point: Vec2, top: f64) -> bool {
    let out = Vec2::new(body.radius, body.radius);
    let box_ = Rect2::new(point - out, out * 2.0);
    let near = s
        .rail_grid
        .near_shared(box_, top - body.step, top + body.step);
    let railed = near.iter().any(|&index| {
        let railing = &s.railings[index as usize];
        let deck = s.platforms[railing.platform as usize].height;
        let span = Rect2::new(railing.from, Vec2::ZERO).expand(railing.to);
        s.rail_gone[index as usize] != 1
            && SimMath::abs(deck - top) <= body.step
            && (point.clamp(span.position, span.end()) - point).length() < body.radius
    });
    let stood = ObstacleBody {
        ship_point: Vec3::new(point.x, top, point.y),
        ..*body
    };
    !railed && !gather(s, &stood, Vec2::ZERO, Foot::FLAT, None)
}

/// The highest surface within a step under the feet, if a ramp, else NONE.
fn stair_under(s: &Surfaces, point: Vec2, feet: f64, step: f64) -> i32 {
    let at = Vec3::new(point.x, feet + step, point.y);
    let stand = s.highest_at_or_below(at, s.first_top, Surfaces::NONE);
    if stand < s.first_ramp || s.height_at(stand, at) < feet - step {
        return Surfaces::NONE;
    }

    stand
}

/// Carried on level past the stair's ends; off a stair, the feet's.
fn along(s: &Surfaces, stair: i32, at: Vec2, feet: f64) -> f64 {
    if stair == Surfaces::NONE {
        return feet;
    }

    s.ramps[(stair - s.first_ramp) as usize].height_at(at.x, at.y)
}

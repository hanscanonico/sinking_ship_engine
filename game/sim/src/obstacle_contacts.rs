//! Surfaces' working of what holds a body back in the deck plane. Only Surfaces asks it, and
//! it reads Surfaces' own lists, keeping nothing; a contact is known by its place in the list.

use crate::plane_shapes::PlaneShapes;
use crate::rect2::Rect2;
use crate::ship_blocker::BlockerShape;
use crate::sim_math::SimMath;
use crate::surfaces;
use crate::surfaces::{Contact, ObstacleBody, Surfaces};
use crate::vec2::Vec2;
use crate::vec3::Vec3;

/// Surfaces' working of what holds a body back in the deck plane (Surfaces.ObstacleContacts).
pub struct ObstacleContacts;

impl ObstacleContacts {
    /// Surfaces.ObstacleContacts of a Surfaces, always in a list of its own; `into` is not written to.
    pub fn contacts(
        surfaces: &Surfaces,
        body: &ObstacleBody,
        _into: Option<&[surfaces::Contact]>,
    ) -> Vec<surfaces::Contact> {
        let mut found = Vec::new();
        gather(surfaces, body, Some(&mut found));
        PlaneShapes::deepest_per_direction(found)
    }

    /// Whether anything holds the body back at all: Contacts(...).Count != 0, to the last case, with nothing made and asked no further than the first that must.
    pub fn any(surfaces: &Surfaces, body: &ObstacleBody) -> bool {
        gather(surfaces, body, None)
    }

    /// Any, of what moves alone: her crates, her doors' leaves and her funnels lying down.
    pub fn any_moved(surfaces: &Surfaces, body: &ObstacleBody) -> bool {
        moved(surfaces, body, None)
    }
}

/// What holds the body back, before it is taken one per direction. With none to fill (`any`),
/// whether anything does: true at the first contact no seam can take out (Unseam).
fn gather(
    s: &Surfaces,
    body: &ObstacleBody,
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

    // Every flat piece that holds the body — a box blocker, a deck — and the contacts with
    // their corners, each with its corner and its piece, for Unseam: here, by their places
    // in the contacts found.
    let mut flats: Vec<Rect2> = Vec::new();
    let mut cornered: Vec<usize> = Vec::new();
    let mut cornered_at: Vec<Vec2> = Vec::new();
    let mut cornered_of: Vec<usize> = Vec::new();
    let point = Vec2::new(ship_point.x, ship_point.z);
    let feet = ship_point.y;

    // Overlaps' two heights, once: what the body can step onto stands under the first, and
    // its head is at the second.
    let reach_up = feet + step;
    let head = feet + body_height;
    let reach_in = if crawl_reach < 0.0 {
        radius
    } else {
        crawl_reach
    };
    let box_ = Rect2::new(
        point - Vec2::new(radius, radius),
        Vec2::new(radius, radius) * 2.0,
    );
    let near = s.grid.near_shared(box_, reach_up, head);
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

        if crawls_under(s, surface, body, reach_in, stair) {
            continue;
        }

        let blocker = s.blocker_ref(surface);
        let contact;
        if blocker.shape == BlockerShape::Box {
            let nearest = point.clamp(blocker.area.position, blocker.area.end());
            if tops[index] <= along(s, stair, nearest, feet) + step {
                continue;
            }

            contact = PlaneShapes::rect_contact(blocker.area, point, radius);
            if contact.is_some() {
                flats.push(blocker.area);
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
            contact = PlaneShapes::circle_contact(blocker.centre, blocker.radius, point, radius);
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
    for &surface in near.iter() {
        if surface >= first_top {
            break;
        }

        let index = surface as usize;
        if gone[index] == 1 {
            continue;
        }

        let area = areas[index];
        let closest = point.clamp(area.position, area.end());
        let top = s.height_at(surface, Vec3::new(closest.x, 0.0, closest.y));
        if !(reach_up < top && head > bottoms[index]) {
            continue;
        }

        // A slab is all edge: a body there, wholly in under its area, is at no edge of it.
        if there
            && surface < first_ramp
            && bottoms[index] == top
            && PlaneShapes::inside(area, point, radius)
        {
            continue;
        }

        if stair == Surfaces::UNASKED {
            stair = stair_under(s, point, feet, step);
        }

        if surface < first_ramp && top <= along(s, stair, closest, feet) + step {
            continue;
        }

        if crawls_under(s, surface, body, reach_in, stair) {
            continue;
        }

        let contact = if surface >= first_ramp && closest == point {
            Some(PlaneShapes::climb_contact(
                &s.ramps[(surface - first_ramp) as usize],
                point,
                radius,
                reach_up,
            ))
        } else {
            PlaneShapes::rect_contact(area, point, radius)
        };
        if let Some(contact) = contact {
            let place = contacts_found.as_deref().map(Vec::len);
            if let Some(found) = contacts_found.as_deref_mut() {
                found.push(contact);
            }

            let mut seam = false;
            if surface < first_ramp {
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

    let held = moved(s, body, contacts_found.as_deref_mut());
    match contacts_found {
        None => held,
        Some(found) => !found.is_empty(),
    }
}

/// Gather's last part, what moves: her crates, her doors' leaves and her funnels lying down
/// that hold the body back, added to the contacts; with none to fill, whether any does.
fn moved(s: &Surfaces, body: &ObstacleBody, mut contacts_found: Option<&mut Vec<Contact>>) -> bool {
    let radius = body.radius;
    let point = Vec2::new(body.ship_point.x, body.ship_point.z);
    let reach_up = body.ship_point.y + body.step;
    let head = body.ship_point.y + body.body_height;
    let stands = &s.stands;
    let mut props = Vec::new();
    stands.near_into(&mut props, point.x, point.y, radius, body.except_prop);
    for &prop in &props {
        let under_it = stands.feet[prop as usize];
        if !(reach_up < under_it.y + stands.heights[prop as usize] && head > under_it.y) {
            continue;
        }

        let centre = Vec2::new(under_it.x, under_it.z);
        if let Some(mut contact) =
            PlaneShapes::circle_contact(centre, stands.radii[prop as usize], point, radius)
        {
            let Some(found) = contacts_found.as_deref_mut() else {
                return true;
            };

            contact.prop = prop;
            found.push(contact);
        }
    }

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

/// Whether Unseam would leave any of the cornered: one whose corner no other of the flats carries a face of on toward the body.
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

/// Takes out each contact with a flat's corner where another flat carries that corner's face on
/// toward the body: two abutting pieces' edges are one edge, and the seam holds nothing back.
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

/// Whether a body with its feet at a height ducks under a surface to crawl: a floor within a
/// step of its feet a reach in from the surface's edge, with `crawl_height` of headroom under it.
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

/// The ramp a body with its feet at a height and its middle at a point stands on — the highest surface within a step under them, if a ramp — or None.
fn stair_under(s: &Surfaces, point: Vec2, feet: f64, step: f64) -> i32 {
    let at = Vec3::new(point.x, feet + step, point.y);
    let stand = s.highest_at_or_below(at, s.first_top, Surfaces::NONE);
    if stand < s.first_ramp || s.height_at(stand, at) < feet - step {
        return Surfaces::NONE;
    }

    stand
}

/// The height a stair stands at at a point, carried on level past its ends; off a stair (None), the feet's.
fn along(s: &Surfaces, stair: i32, at: Vec2, feet: f64) -> f64 {
    if stair == Surfaces::NONE {
        return feet;
    }

    s.ramps[(stair - s.first_ramp) as usize].height_at(at.x, at.y)
}

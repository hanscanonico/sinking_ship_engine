//! Surfaces' working of what holds a body back in the deck plane (Surfaces.ObstacleContacts,
//! D6). Surfaces stays the only door: it alone asks this, handing itself in, and this reads
//! Surfaces' own lists as Surfaces keeps them, holding nothing of its own. (In the Godot game
//! it is an object that also keeps the mirror of a Surfaces in the game's extension, made the
//! first time it is asked for and told of every change Surfaces.honour() makes — native() and
//! honoured(); with no extension there is nothing to keep, and its GDScript working is these
//! functions.)
//!
//! Ported from the C# `ObstacleContacts.cs`. C#'s scratch lists on Surfaces (AnyFlats and its
//! kin) are lists of the question's own here, so a question is `&Surfaces`; a contact C#
//! takes out by reference (Unseam) is known by its place in the list.

use crate::plane_shapes::PlaneShapes;
use crate::rect2::Rect2;
use crate::ship_blocker::BlockerShape;
use crate::sim_math::SimMath;
use crate::surfaces;
use crate::surfaces::{Contact, Surfaces};
use crate::vec2::Vec2;
use crate::vec3::Vec3;

/// Surfaces' working of what holds a body back in the deck plane (Surfaces.ObstacleContacts, D6).
pub struct ObstacleContacts;

impl ObstacleContacts {
    /// Surfaces.ObstacleContacts of a Surfaces: made in into when it is given, emptied first, else in a list of its own.
    ///
    /// Here always a list of its own; `into` is not written to.
    pub fn contacts(
        surfaces: &Surfaces,
        ship_point: Vec3,
        radius: f64,
        body_height: f64,
        step: f64,
        except_prop: i32,
        crawl_height: f64,
        crawl_reach: f64,
        there: bool,
        _into: Option<&[surfaces::Contact]>,
    ) -> Vec<surfaces::Contact> {
        let mut found = Vec::new();
        gather(
            surfaces,
            ship_point,
            radius,
            body_height,
            step,
            except_prop,
            crawl_height,
            crawl_reach,
            there,
            Some(&mut found),
        );
        PlaneShapes::deepest_per_direction(found)
    }

    /// Whether anything holds the body back at all: Contacts(...).Count != 0, to the last case, with nothing made and asked no further than the first that must.
    pub fn any(
        surfaces: &Surfaces,
        ship_point: Vec3,
        radius: f64,
        body_height: f64,
        step: f64,
        except_prop: i32,
        crawl_height: f64,
        crawl_reach: f64,
        there: bool,
    ) -> bool {
        gather(
            surfaces,
            ship_point,
            radius,
            body_height,
            step,
            except_prop,
            crawl_height,
            crawl_reach,
            there,
            None,
        )
    }
}

/// Contacts' working: what holds the body back, into contactsFound before it is taken one per direction. With none to fill (Any), whether anything does: true at the first contact no seam can take out — any but one with the corner of a flat piece —, and of those with corners, true once every flat that holds the body is found and one of them is no seam (Unseam takes out only those).
#[allow(clippy::too_many_arguments)]
fn gather(
    s: &Surfaces,
    ship_point: Vec3,
    radius: f64,
    body_height: f64,
    step: f64,
    except_prop: i32,
    crawl_height: f64,
    crawl_reach: f64,
    there: bool,
    mut contacts_found: Option<&mut Vec<Contact>>,
) -> bool {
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

        if crawls_under(s, surface, point, reach_in, feet, step, crawl_height, stair) {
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

        if crawls_under(s, surface, point, reach_in, feet, step, crawl_height, stair) {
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

    let stands = &s.stands;
    let mut props = Vec::new();
    stands.near_into(&mut props, point.x, point.y, radius, except_prop);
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

/// Takes out of those found each of the cornered — a contact with the corner of one of the flats nearest a body's middle at a point — where another of the flats carries one of that corner's faces on toward the body (PlaneShapes.CarriesOn): two abutting pieces' edges are one edge, and a seam in it holds nothing back that the edge does not (#566). What carries the face on holds the body itself, nearer than the corner.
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

/// Whether a body with its feet at a height and its middle at a point ducks under a surface to crawl: under it — a reach in from its edge nearest the body, where its middle would be once its circle is under it — a deck or a stair stands within a step of the feet, or of the stair going on down to there, with crawlHeight or more of headroom up to it, and its underside is crawlHeight or more over the feet, or over that stair there.
#[allow(clippy::too_many_arguments)]
fn crawls_under(
    s: &Surfaces,
    surface: i32,
    point: Vec2,
    reach: f64,
    feet: f64,
    step: f64,
    crawl_height: f64,
    stair: i32,
) -> bool {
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

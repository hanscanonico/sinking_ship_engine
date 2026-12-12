//! The Finder's marks gathered for a frame (ADR 0112): the bonuses where they are drawn, the
//! other seats' heads and what they hold, and the eye, for the overlay to lay on its screen
//! (`drawing::finder_marks`). Only for the seat whose eyes the view is in.

use crate::match_loop::Shown;
use crate::view;
use drawing::finder_marks::{self, Carrier, FinderMarks, Lying};
use glam::{Mat4, Vec2, Vec3};
use shoal_render::Camera;
use sim::bonus_rules::BonusRules;
use sim::snapshot_field::field;
use std::sync::Arc;

/// How high over a seat's feet its head is drawn, as the people have it.
const HEAD: f32 = 1.6;

/// What the Finder of the seat looked through needs this frame, before the screen's size.
pub struct FinderSeen {
    pub camera: Camera,
    pub eyes: i32,
    pub finds: usize,
    pub lying: Vec<Lying>,
    pub carriers: Vec<Carrier>,
    pub bonuses: Arc<BonusRules>,
}

impl FinderSeen {
    /// Its marks on a screen of a size, in the UI's pixels.
    pub fn marks(&self, size: Vec2) -> FinderMarks {
        let camera = drawing::cell_overlay::OverlayCamera {
            view: self.camera.view(),
            projection: self.camera.proj(size.x / size.y.max(1.0)),
            near: self.camera.near,
            size,
        };
        finder_marks::marks(
            &camera,
            self.camera.position,
            self.eyes,
            self.finds,
            &self.lying,
            &self.carriers,
            self.bonuses.finder_seat_range as f32,
        )
    }
}

/// What the Finder shows from `eyes` (none flying free) through a camera, the bonuses as her
/// sinking drew them (`Frame::bonuses`); none without bonuses or for a seat holding no Finder.
pub fn seen(
    shown: &Shown,
    alpha: f64,
    eyes: Option<usize>,
    drawn: &[(Mat4, usize, bool)],
    camera: &Camera,
) -> Option<FinderSeen> {
    let bonuses = shown.now.bonuses.clone()?;
    let eyes = eyes?;
    let entries = field(&shown.now.snapshot, "seats").as_records();
    let held = |entry: &sim::snapshot_field::Snapshot| field(entry, "bonuses").as_ints().to_vec();
    let mine = entries
        .iter()
        .find(|entry| field(entry, "seat").as_i32() == eyes as i32)?;
    let finds = finder_marks::finds(&held(mine), &bonuses.kinds);
    if finds == 0 {
        return None;
    }
    let lying = drawn
        .iter()
        .filter_map(|&(at, kind, _)| {
            let height = bonuses.kinds.get(kind)?.height as f32;
            Some(Lying {
                kind,
                at: at.transform_point3(Vec3::Y * (height * 0.5)),
            })
        })
        .collect();
    let (then, now) = (&shown.then, &shown.now);
    let carriers = entries
        .iter()
        .filter(|entry| !field(entry, "out").as_bool())
        .filter_map(|entry| {
            let seat = usize::try_from(field(entry, "seat").as_i32()).ok()?;
            if seat >= now.seats.len() || seat >= then.seats.len() {
                return None;
            }
            let (at, turn) = view::place(then, now, now.seats[seat].piece, alpha);
            let (feet, _) = view::seat_between(then, now, seat, alpha);
            let world = view::matrix(at, turn).transform_point3(feet.as_vec3());
            let over = finder_marks::head_over(entry, HEAD, now.rules.crawl_height as f32);
            Some(Carrier {
                seat: seat as i32,
                head: world + Vec3::Y * over,
                held: held(entry),
            })
        })
        .collect();
    Some(FinderSeen {
        camera: *camera,
        eyes: eyes as i32,
        finds,
        lying,
        carriers,
        bonuses,
    })
}

//! Her funnels and masts as they are drawn, raked and shaped by her looks (ADR 0385).

use crate::axes;
use crate::mesh_builder::{MeshBuilder, Ring};
use crate::paint::ShipPaint;
use crate::sail_rig;
use crate::ship_looks;
use glam::Vec3 as GVec3;
use sim::fallen_funnels::FallenFunnels;
use sim::ship_blocker::ShipBlocker;
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_fitting::FittingKind;
use sim::vec3::Vec3;

/// Metres, and metres aft for each metre up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FunnelLooks {
    pub rake: f64,
    pub long: f64,
    pub wide: f64,
    /// The share of her height painted black.
    pub black: f64,
}

/// Metres, and metres aft for each metre up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MastLooks {
    pub rake: f64,
    /// Its head's height over her waterline.
    pub truck: f64,
    /// Across at her deck, and at its head.
    pub foot: f64,
    pub head: f64,
    /// Her crow's nest's floor and her masthead light, over her waterline, on the foremast.
    pub nest: f64,
    pub light: f64,
}

/// The line up a spar's middle, straight up to where it leaves her uppermost deck, raked over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axis {
    /// In the sim's space, where the rake begins.
    pub foot: Vec3,
    pub rake: f64,
}

impl Axis {
    pub fn at(&self, y: f64) -> Vec3 {
        let up = (y - self.foot.y).max(0.0);
        Vec3::new(self.foot.x - self.rake * up, y, self.foot.z)
    }

    /// A unit along it, up.
    pub fn up(&self) -> GVec3 {
        axes::point_of(-self.rake, 1.0, 0.0).normalize()
    }

    /// A unit square to it, toward her bow.
    pub fn fore(&self) -> GVec3 {
        axes::point_of(1.0, self.rake, 0.0).normalize()
    }

    /// An oval round it at a height, its halves fore and aft and across, square to it.
    pub fn ring(&self, y: f64, long: f64, wide: f64) -> Ring {
        Ring {
            middle: axes::point(self.at(y)),
            long: self.fore() * long as f32,
            wide: axes::STARBOARD * wide as f32,
        }
    }

    /// The same shape cut level, as by a deck it comes up through.
    pub fn level(&self, y: f64, long: f64, wide: f64) -> Ring {
        Ring {
            middle: axes::point(self.at(y)),
            long: axes::BOW * (long * self.slant()) as f32,
            wide: axes::STARBOARD * wide as f32,
        }
    }

    /// The line alongside it, so far fore of it (square to it) and to her starboard.
    pub fn beside(&self, fore: f64, starboard: f64) -> Axis {
        Axis {
            foot: self.foot + Vec3::new(fore * self.slant(), 0.0, starboard),
            rake: self.rake,
        }
    }

    /// Metres along it for each metre up.
    fn slant(&self) -> f64 {
        (1.0 + self.rake * self.rake).sqrt()
    }
}

/// A funnel as drawn; her looks give none the shape her data does, upright and round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Funnel {
    pub axis: Axis,
    /// Half its breadth fore and aft, and across her.
    pub long: f64,
    pub wide: f64,
    /// Its rim's middle, and where its black begins.
    pub top: f64,
    pub black: f64,
}

pub fn funnel(layout: &ShipLayout, blocker: &ShipBlocker) -> Option<Funnel> {
    let looks = ship_looks::of(&layout.resource_name).funnels?;
    if !sail_rig::is_funnel(layout, blocker) {
        return None;
    }
    let (long, wide) = (looks.long * 0.5, looks.wide * 0.5);
    // Its rim leans with it: her data's top is its fore edge, the higher.
    let top = blocker.top - long * looks.rake;
    Some(Funnel {
        axis: Axis {
            foot: Vec3::new(blocker.centre.x, blocker.bottom, blocker.centre.y),
            rake: looks.rake,
        },
        long,
        wide,
        top,
        black: top - (top - blocker.bottom) * looks.black,
    })
}

/// A funnel that may fall, whatever its shape, and so lets go what is made fast to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Stack {
    /// Its fitting's.
    pub name: String,
    drawn: Funnel,
}

/// Metres off a funnel's side that a line made fast to it may end.
const FAST_TO: f64 = 0.35;

impl Stack {
    /// Whether a line ending there, in the drawing's space, is made fast to it.
    pub fn holds(&self, at: GVec3) -> bool {
        let at = axes::to_sim(at);
        let Funnel {
            axis,
            long,
            wide,
            top,
            ..
        } = self.drawn;
        let off = at - axis.at(at.y);
        let (fore, across) = (off.x / (long + FAST_TO), off.z / (wide + FAST_TO));
        let up = axis.foot.y + FAST_TO..top + long * axis.rake + FAST_TO;
        up.contains(&at.y) && fore * fore + across * across <= 1.0
    }
}

pub fn stacks(layout: &ShipLayout) -> Vec<Stack> {
    let fittings = layout.structure.iter().flat_map(|s| &s.fittings);
    fittings
        .filter(|fitting| fitting.kind == FittingKind::Funnel)
        .filter_map(|fitting| {
            let stands = |blocker: &&ShipBlocker| FallenFunnels::stands_on(fitting, blocker);
            let blocker = layout.blockers.iter().find(stands)?;
            let upright = Funnel {
                axis: Axis {
                    foot: Vec3::new(blocker.centre.x, blocker.bottom, blocker.centre.y),
                    rake: 0.0,
                },
                long: blocker.radius,
                wide: blocker.radius,
                top: blocker.top,
                black: blocker.top,
            };
            Some(Stack {
                name: fitting.name.clone(),
                drawn: funnel(layout, blocker).unwrap_or(upright),
            })
        })
        .collect()
}

/// A mast as drawn, from its step to its truck.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mast {
    pub axis: Axis,
    pub step: f64,
    pub truck: f64,
    looks: MastLooks,
}

impl Mast {
    /// Across at a height, tapering from her deck up.
    pub fn thick(&self, y: f64) -> f64 {
        let up = (y - self.axis.foot.y) / (self.truck - self.axis.foot.y);
        self.looks.foot + (self.looks.head - self.looks.foot) * up.clamp(0.0, 1.0)
    }

    /// Its fore face, in the drawing's space.
    fn fore_face(&self, y: f64) -> GVec3 {
        let at = self.axis.at(y);
        axes::point_of(at.x + self.thick(y) * 0.5, y, at.z)
    }

    /// Her looks measure up a mast from her waterline.
    fn over_water(&self, up: f64) -> f64 {
        self.truck - self.looks.truck + up
    }

    /// Where the lens of her masthead light is held, on her foremast.
    pub fn light(&self) -> GVec3 {
        self.fore_face(self.over_water(self.looks.light))
    }

    /// Where the floor of her crow's nest meets her foremast.
    pub fn nest(&self) -> GVec3 {
        self.over_nest(0.0)
    }

    /// Its fore face so far over that floor.
    pub fn over_nest(&self, up: f64) -> GVec3 {
        self.fore_face(self.over_water(self.looks.nest + up))
    }

    /// Its fore face so far over the deck it stands on.
    pub fn over_deck(&self, up: f64) -> GVec3 {
        self.fore_face(self.axis.foot.y + up)
    }
}

pub fn mast(layout: &ShipLayout, blocker: &ShipBlocker) -> Option<Mast> {
    let looks = ship_looks::of(&layout.resource_name).masts?;
    let structure = layout.structure.as_deref()?;
    if !sail_rig::is_mast(layout, blocker) {
        return None;
    }
    let deck = layout
        .platforms
        .iter()
        .filter(|deck| deck.contains(blocker.centre.x, blocker.centre.y))
        .map(|deck| deck.height)
        .filter(|&height| height < blocker.top)
        .fold(blocker.bottom, f64::max);
    Some(Mast {
        axis: Axis {
            foot: Vec3::new(blocker.centre.x, deck, blocker.centre.y),
            rake: looks.rake,
        },
        step: blocker.bottom,
        truck: structure.waterline_y + looks.truck,
        looks,
    })
}

/// Aft to fore.
pub fn masts(layout: &ShipLayout) -> Vec<Mast> {
    sail_rig::masts(layout)
        .into_iter()
        .filter_map(|blocker| mast(layout, blocker))
        .collect()
}

const MAST_SIDES: usize = 20;
/// Lengths it is drawn in, so its taper is a spar's and not a cone's.
const MAST_LENGTHS: usize = 6;
/// The cap over its head: its radius in the spar's, and its thickness.
const TRUCK: f64 = 1.7;
const TRUCK_THICK: f64 = 0.1;

/// False, drawing nothing, for one drawn as her data has it.
pub fn draw_mast(mesh: &mut MeshBuilder, layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    let Some(mast) = mast(layout, blocker) else {
        return false;
    };
    let deck = mast.axis.foot.y;
    let paint = ShipPaint::Mast.index();
    let ring = |y: f64| {
        let half = mast.thick(y) * 0.5;
        mast.axis.ring(y, half, half)
    };
    if deck > mast.step {
        let low = Ring {
            middle: axes::point_of(mast.axis.foot.x, mast.step, mast.axis.foot.z),
            ..upright(&ring(deck))
        };
        mesh.skin_where_it_stands(paint, low, upright(&ring(deck)), MAST_SIDES);
    }
    let heights: Vec<f64> = (0..=MAST_LENGTHS)
        .map(|at| deck + (mast.truck - deck) * at as f64 / MAST_LENGTHS as f64)
        .collect();
    for pair in heights.windows(2) {
        mesh.skin(paint, ring(pair[0]), ring(pair[1]), MAST_SIDES);
    }
    let half = mast.thick(mast.truck) * 0.5 * TRUCK;
    let (under, over) = (
        mast.axis.ring(mast.truck, half, half),
        mast.axis.ring(mast.truck + TRUCK_THICK, half, half),
    );
    mesh.skin(paint, under, over, MAST_SIDES);
    mesh.disc(paint, over, MAST_SIDES, true);
    mesh.disc(paint, under, MAST_SIDES, false);
    true
}

fn upright(ring: &Ring) -> Ring {
    Ring {
        middle: ring.middle,
        long: axes::BOW * ring.long.length(),
        wide: ring.wide,
    }
}

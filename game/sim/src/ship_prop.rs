//! A prop of hers where the match starts it (a circle or a box); after that it is PropState's.

use crate::prop_kind::PropKind;
use crate::prop_kinds::PropKinds;
use crate::sim_math::SimMath;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct ShipProp {
    /// Given by whoever loads her, read off the Godot game's files; never in her data.
    pub kinds: Option<Arc<PropKinds>>,
    /// The name of its file under data/props/.
    pub kind: String,
    /// Index in ShipLayout.railings it hangs on (a lifebuoy's station), -1 on the deck.
    pub railing: i32,
    /// Its underside at the start, ship-local.
    pub pos: Vec3,
    /// Degrees from her +x toward her +z; it slides, gives way and floats without turning.
    pub facing_deg: f64,
    pub radius: f64,
    /// A box's inner half along her x and z, its corners rounded by `radius`; zero for a circle.
    pub half: Vec2,
    /// Its lid above its underside: a body jumps onto it, as onto a hatch.
    pub height: f64,
    /// In kilograms, weighed against BrawlRules.body_mass.
    pub mass: f64,
    /// The combined deck slope it holds at; past it, the deck pulls it downhill.
    pub grip_angle_deg: f64,
    /// In m/s², while it slides.
    pub friction: f64,
}

impl Default for ShipProp {
    fn default() -> Self {
        ShipProp {
            kinds: Default::default(),
            kind: "cargo".to_string(),
            railing: -1,
            pos: Default::default(),
            facing_deg: 0.0,
            radius: 0.0,
            half: Vec2::ZERO,
            height: 0.0,
            mass: 0.0,
            grip_angle_deg: 0.0,
            friction: 0.0,
        }
    }
}

impl ShipProp {
    pub fn prop_kind(&self) -> Option<Arc<PropKind>> {
        self.kinds.as_ref()?.named(&self.kind)
    }

    /// Half its size along her x and z.
    pub fn span(&self) -> Vec2 {
        self.half + Vec2::new(self.radius, self.radius)
    }

    /// Times its width in height from which a strike sends it over that way (ADR 0302).
    pub const SLENDER: f64 = 1.7;

    /// How high it lies fallen along her x (0) or her z (1); 0 where it is too squat to.
    pub fn lying(&self, axis: usize) -> f64 {
        let span = self.span();
        let across = 2.0 * if axis == 0 { span.x } else { span.y };
        if self.height > across * Self::SLENDER {
            across
        } else {
            0.0
        }
    }

    /// Its inner half and its height once fallen a way of `PropState::fell`; its own upright.
    pub fn laid(&self, fell: i32) -> (Vec2, f64) {
        let long = (self.height * 0.5) - self.radius;
        match fell {
            1 | 2 => (Vec2::new(long, self.half.y), self.lying(0)),
            3 | 4 => (Vec2::new(self.half.x, long), self.lying(1)),
            _ => (self.half, self.height),
        }
    }

    /// How far it reaches from its middle along either axis.
    pub fn reach(&self) -> f64 {
        self.radius + SimMath::max(self.half.x, self.half.y)
    }

    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        match self.prop_kind() {
            None => found.push(format!(
                "ship: a prop's kind {} is not under {}",
                self.kind,
                PropKinds::GODOT_DIRECTORY
            )),
            Some(own) => {
                if own.radius > 0.0
                    && !(SimMath::is_equal_approx(self.radius, own.radius)
                        && SimMath::is_equal_approx(self.height, own.height))
                {
                    found.push(format!(
                        "ship: a {} prop must be its kind's size",
                        self.kind
                    ));
                } else if self.railing != -1 && !own.holdable {
                    found.push("ship: only a prop that can be held hangs on a railing".to_string());
                }
            }
        }

        if self.radius <= 0.0 || self.height <= 0.0 || self.mass <= 0.0 {
            found.push("ship: a prop must have a radius, a height and a mass".to_string());
        }

        if self.half.x < 0.0 || self.half.y < 0.0 {
            found.push("ship: a prop's half must not be negative".to_string());
        }

        if self.grip_angle_deg <= 0.0 || self.grip_angle_deg >= 90.0 {
            found.push("ship: a prop's grip_angle_deg must be within 0…90".to_string());
        }

        if self.friction < 0.0 {
            found.push("ship: a prop's friction must not be negative".to_string());
        }

        found
    }
}

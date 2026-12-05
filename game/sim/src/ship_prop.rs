//! A prop of hers where the match starts it (D6, SH10, #273) — a crate of cargo unless its kind
//! says otherwise: an upright circle in the deck plane, as a body is, with a height, a mass and
//! its own grip on the deck. Where it is after that is the match's state (PropState), never
//! this.
//!
//! Ported from the C# `ShipProp.cs`.

use crate::prop_kind::PropKind;
use crate::prop_kinds::PropKinds;
use crate::sim_math::SimMath;
use crate::vec3::Vec3;
use std::sync::Arc;

/// A prop of hers where the match starts it (D6, SH10, #273) — a crate of cargo unless its kind says otherwise: an upright circle in the deck plane, as a body is, with a height, a mass and its own grip on the deck. Where it is after that is the match's state (PropState), never this.
#[derive(Clone, Debug)]
pub struct ShipProp {
    /// The kinds there are (PropKinds), which whoever loads or makes it gives it: what PropKind.named reads off the Godot game's files. Never in her data.
    pub kinds: Option<Arc<PropKinds>>,
    /// Its kind (PropKind), by the name of its file under data/props/.
    pub kind: String,
    /// The railing span it hangs on at the start, by its index in ShipLayout.railings — a lifebuoy's station; -1 for one that starts on the deck. Hung, its pos is the point of the span it hangs from, at its deck's height.
    pub railing: i32,
    /// Where its underside stands at the start, ship-local.
    pub pos: Vec3,
    /// The way its front faces, in degrees from her +x toward her +z as a body's facing turns: a chair's toward its table. It slides, gives way and floats without turning.
    pub facing_deg: f64,
    pub radius: f64,
    /// How high its lid stands above its underside: a body jumps onto it, as onto a hatch.
    pub height: f64,
    /// In kilograms, weighed against BrawlRules.body_mass: a shove sends it slower than a body, and it shares its speed with a body it runs into by the two masses.
    pub mass: f64,
    /// The combined deck slope it holds at; past it, the deck pulls it downhill.
    pub grip_angle_deg: f64,
    /// How fast the deck slows it while it slides, in m/s².
    pub friction: f64,
}

impl Default for ShipProp {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        ShipProp {
            kinds: Default::default(),
            kind: "cargo".to_string(),
            railing: -1,
            pos: Default::default(),
            facing_deg: 0.0,
            radius: 0.0,
            height: 0.0,
            mass: 0.0,
            grip_angle_deg: 0.0,
            friction: 0.0,
        }
    }
}

impl ShipProp {
    /// Its kind; null when there is no such kind.
    pub fn prop_kind(&self) -> Option<Arc<PropKind>> {
        self.kinds.as_ref()?.named(&self.kind)
    }

    /// Every reason this prop cannot be loaded; empty when it can.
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

        if self.grip_angle_deg <= 0.0 || self.grip_angle_deg >= 90.0 {
            found.push("ship: a prop's grip_angle_deg must be within 0…90".to_string());
        }

        if self.friction < 0.0 {
            found.push("ship: a prop's friction must not be negative".to_string());
        }

        found
    }
}

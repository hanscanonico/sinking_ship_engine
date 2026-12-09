//! How much bending her hull carries along her length: the moment, in N·m, at which a station
//! gives way hogging (middle up, ends down) and sagging (middle down). HullGirder measures her
//! bending against it each step; a weak spot past its share starts a hinge (HullBreak). Est.

use crate::sinking::weak_spot::WeakSpot;
use std::sync::Arc;

/// How much bending her hull carries along her length: the moment, in N·m, at which a station
/// gives way hogging and sagging. Est. for every ship (a 30 m trawler holds about 66 MN·m).
#[derive(Clone, Debug)]
pub struct GirderStrength {
    pub hog: f64,
    pub sag: f64,
    /// Where along her she can break (WeakSpot), aft to fore: none for a hull that cannot.
    pub weak: Vec<WeakSpot>,
}

impl Default for GirderStrength {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        GirderStrength {
            hog: 0.0,
            sag: 0.0,
            weak: Default::default(),
        }
    }
}

impl GirderStrength {
    /// Godot's duplicate(): another GirderStrength of the same numbers, its lists its own.
    pub fn copy(&self) -> Arc<GirderStrength> {
        Arc::new(GirderStrength {
            hog: self.hog,
            sag: self.sag,
            weak: self.weak.clone(),
        })
    }

    /// Every reason this strength cannot be read; empty when it can.
    pub fn problems(&self) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        if self.hog <= 0.0 || self.sag <= 0.0 {
            found.push("structure: her strength must be positive hogging and sagging".to_string());
        }

        let mut aft = f64::NEG_INFINITY;
        for spot in &self.weak {
            // C#'s null spot cannot be here: a loader refuses a null item.
            if spot.name.is_empty() || spot.share <= 0.0 || spot.share > 1.0 {
                found.push(
                    "structure: a weak spot needs a name and a share of her strength within 0…1"
                        .to_string(),
                );
            } else if spot.x <= aft {
                found.push("structure: her weak spots must run aft to fore".to_string());
            } else {
                aft = spot.x;
            }
        }

        found
    }
}

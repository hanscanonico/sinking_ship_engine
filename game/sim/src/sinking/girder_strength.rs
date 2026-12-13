use crate::sinking::weak_spot::WeakSpot;
use std::sync::Arc;

/// Bending moment (N·m) at which she gives way hogging and sagging. Est. (30 m trawler: 66 MN·m).
#[derive(Clone, Debug)]
pub struct GirderStrength {
    pub hog: f64,
    pub sag: f64,
    /// Aft to fore; none for a hull that cannot break.
    pub weak: Vec<WeakSpot>,
}

impl Default for GirderStrength {
    fn default() -> Self {
        GirderStrength {
            hog: 0.0,
            sag: 0.0,
            weak: Default::default(),
        }
    }
}

impl GirderStrength {
    /// Godot's duplicate().
    pub fn copy(&self) -> Arc<GirderStrength> {
        Arc::new(GirderStrength {
            hog: self.hog,
            sag: self.sag,
            weak: self.weak.clone(),
        })
    }

    pub fn problems(&self) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        if self.hog <= 0.0 || self.sag <= 0.0 {
            found.push("structure: her strength must be positive hogging and sagging".to_string());
        }

        let mut aft = f64::NEG_INFINITY;
        for spot in &self.weak {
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

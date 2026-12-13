//! Where her hull can break: her hull parts and her art is cut only there.

#[derive(Clone, Debug)]
pub struct WeakSpot {
    pub name: String,
    pub x: f64,
    /// The share of her strength (GirderStrength) her hull keeps here, 0…1.
    pub share: f64,
    /// ShipWall names wrecked whole when she parts here, and never otherwise (HullBreak).
    pub wrecks: Vec<String>,
}

impl Default for WeakSpot {
    fn default() -> Self {
        WeakSpot {
            name: String::new(),
            x: 0.0,
            share: 1.0,
            wrecks: Default::default(),
        }
    }
}

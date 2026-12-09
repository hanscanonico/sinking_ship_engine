//! A place along her hull where she can break: her hull parts and her art is cut only there.

/// A candidate break station: an expansion joint, a big hatch, the end of a long superstructure.
#[derive(Clone, Debug)]
pub struct WeakSpot {
    pub name: String,
    pub x: f64,
    /// The share of her strength (GirderStrength) her hull keeps here, 0…1.
    pub share: f64,
    /// The watertight walls (ShipWall names) her parting here wrecks: each gives way as she parts here — every panel of it and every opening in it — and never before, nor when she parts anywhere else (HullBreak). Est. for every ship.
    pub wrecks: Vec<String>,
}

impl Default for WeakSpot {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        WeakSpot {
            name: String::new(),
            x: 0.0,
            share: 1.0,
            wrecks: Default::default(),
        }
    }
}

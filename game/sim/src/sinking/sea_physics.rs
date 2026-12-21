use crate::data::data_exception::DataError;
use crate::data::data_files::DataFiles;
use crate::data::sinking_loaders::SinkingLoaders;
use crate::sinking::flood_cell;

/// The physics' constants, the same for every ship.
#[derive(Clone, Debug)]
pub struct SeaPhysics {
    /// In m/s², kg/m³ and Pa.
    pub gravity: f64,
    pub sea_density: f64,
    pub air_density: f64,
    pub air_pressure: f64,
    /// The share of the ideal flow a real opening passes.
    pub discharge: f64,
    /// Share of a full cell's floor kept as surface, so the push of the water behind passes on.
    pub full_surface: f64,
    /// The drag coefficient of her waterplane going down broadside, est.
    pub sink_drag: f64,
    /// Metres under the sea her top is followed after she has gone, past where any of her is seen.
    pub gone_depth: f64,
    /// By FloodCell.CellKind, where the cell states none.
    pub permeability_accommodation: f64,
    pub permeability_machinery: f64,
    pub permeability_cargo: f64,
    pub permeability_stores: f64,
    pub permeability_void: f64,
    pub permeability_bunker: f64,
    pub permeability_open_well: f64,
    /// Weir share over an open well's edge (ShippedWater), est.; wave_reach a share of wave height.
    pub shipping_discharge: f64,
    pub wave_reach: f64,
    /// A first water front's Froude number (WaterFronts), est.: Huppert & Simpson's 1.19.
    pub spread_froude: f64,
    /// In kg/m³.
    pub steel_density: f64,
    /// seabed_sink in metres.
    pub seabed_contacts: i32,
    pub seabed_sink: f64,
    pub seabed_friction: f64,
    /// Seconds; then degrees of list and trim, and metres, a step may turn or sink her.
    pub step_min: f64,
    pub step_max: f64,
    pub step_list_deg: f64,
    pub step_trim_deg: f64,
    pub step_sink: f64,
    /// Degrees a second; the warning in seconds ahead.
    pub lurch_rate_deg: f64,
    pub lurch_warning: f64,
    /// A state is kept where its neighbours read between miss it by more: metres, degrees (est.).
    pub keep_level: f64,
    pub keep_turn_deg: f64,
    /// Metres of sea of a pocket's pressure.
    pub keep_air: f64,
    /// m³ at atmospheric pressure: a pocket under it is gone, its water moving freely (est.).
    pub pocket_least: f64,
    /// Est.: shares of a funnel's limit and her strength, seconds, metres under the ceiling.
    pub creak_share: f64,
    pub fall_warning: f64,
    pub stressed_share: f64,
    pub lamp_drop: f64,
    /// Est.: shortest_piece a share of her length, tear in metres.
    pub hinge_keeps: f64,
    pub hinge_seconds: f64,
    pub most_pieces: i32,
    pub shortest_piece: f64,
    pub tear: f64,
    /// Each stage off until its milestone; bending breaks her only once breaking is on.
    pub flooding: bool,
    pub attitude: bool,
    pub air: bool,
    pub failures: bool,
    pub bending: bool,
    pub capsized_movement: bool,
    pub breaking: bool,
    /// Air presses on what is shut, wet or not, and rooms burst (ADR 0311).
    pub pressure: bool,
    /// Est.: the share of its head at which a room strains; the least warning, in match seconds.
    pub strain_share: f64,
    pub burst_warning: f64,
}

impl Default for SeaPhysics {
    fn default() -> Self {
        SeaPhysics {
            gravity: 0.0,
            sea_density: 0.0,
            air_density: 0.0,
            air_pressure: 0.0,
            discharge: 0.0,
            full_surface: 0.0,
            sink_drag: 0.0,
            gone_depth: 0.0,
            permeability_accommodation: 0.0,
            permeability_machinery: 0.0,
            permeability_cargo: 0.0,
            permeability_stores: 0.0,
            permeability_void: 0.0,
            permeability_bunker: 0.0,
            permeability_open_well: 0.0,
            shipping_discharge: 0.0,
            wave_reach: 0.0,
            spread_froude: 0.0,
            steel_density: 0.0,
            seabed_contacts: 0,
            seabed_sink: 0.0,
            seabed_friction: 0.0,
            step_min: 0.0,
            step_max: 0.0,
            step_list_deg: 0.0,
            step_trim_deg: 0.0,
            step_sink: 0.0,
            lurch_rate_deg: 0.0,
            lurch_warning: 0.0,
            keep_level: 0.0,
            keep_turn_deg: 0.0,
            keep_air: 0.0,
            pocket_least: 0.0,
            creak_share: 0.0,
            fall_warning: 0.0,
            stressed_share: 0.0,
            lamp_drop: 0.0,
            hinge_keeps: 0.0,
            hinge_seconds: 0.0,
            most_pieces: 0,
            shortest_piece: 0.0,
            tear: 0.0,
            flooding: false,
            attitude: false,
            air: false,
            failures: false,
            bending: false,
            capsized_movement: false,
            breaking: false,
            pressure: false,
            strain_share: 0.0,
            burst_warning: 0.0,
        }
    }
}

impl SeaPhysics {
    pub const PATH: &str = "physics/sea.json";

    pub fn load_default(data_root: &str) -> Result<SeaPhysics, DataError> {
        let value = DataFiles::new(data_root).file(Self::PATH)?;
        SinkingLoaders::read_sea_physics(&value, Self::PATH)
    }

    pub fn permeability(&self, kind: flood_cell::CellKind) -> f64 {
        let by_kind = [
            self.permeability_accommodation,
            self.permeability_machinery,
            self.permeability_cargo,
            self.permeability_stores,
            self.permeability_void,
            self.permeability_bunker,
            self.permeability_open_well,
        ];
        by_kind[kind as usize]
    }

    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        if self.gravity <= 0.0
            || self.sea_density <= 0.0
            || self.air_density <= 0.0
            || self.air_pressure <= 0.0
        {
            found.push("sea: gravity, densities and pressure must be positive".to_string());
        }

        if self.spread_froude <= 0.0 {
            found.push("sea: spread_froude must be positive".to_string());
        }

        if self.discharge <= 0.0 || self.discharge > 1.0 {
            found.push("sea: discharge must be within 0…1".to_string());
        }

        if self.shipping_discharge <= 0.0 || self.shipping_discharge > 1.0 || self.wave_reach < 0.0
        {
            found.push(
                "sea: green water needs a discharge within 0…1 and a reach not negative"
                    .to_string(),
            );
        }

        if self.full_surface <= 0.0
            || self.full_surface > 1.0
            || self.sink_drag <= 0.0
            || self.gone_depth <= 0.0
        {
            found.push(
                "sea: a full cell's surface, the drag and the depth gone must be positive"
                    .to_string(),
            );
        }

        for kind in 0..flood_cell::FloodCell::KIND_COUNT {
            let share = self.permeability(flood_cell::CellKind::from_i32(kind).unwrap());
            if share <= 0.0 || share > 1.0 {
                found.push(format!(
                    "sea: permeability {} must be within 0…1",
                    KIND_KEYS[kind as usize]
                ));
            }
        }

        if self.steel_density <= 0.0
            || self.seabed_contacts < 1
            || self.seabed_sink <= 0.0
            || self.seabed_friction < 0.0
        {
            found.push("sea: steel and the seabed need positive numbers".to_string());
        }

        if self.step_min <= 0.0 || self.step_max < self.step_min {
            found.push("sea: the step must run from a positive least to a greatest".to_string());
        }

        if self.step_list_deg <= 0.0 || self.step_trim_deg <= 0.0 || self.step_sink <= 0.0 {
            found.push("sea: a step's limits must be positive".to_string());
        }

        if self.lurch_rate_deg <= 0.0 || self.lurch_warning < 0.0 {
            found.push("sea: a lurch needs a rate and a warning".to_string());
        }

        if self.keep_level < 0.0
            || self.keep_turn_deg < 0.0
            || self.keep_turn_deg >= 90.0
            || self.keep_air < 0.0
        {
            found.push(
                "sea: the timeline's tolerances must not be negative, nor its turn reach 90°"
                    .to_string(),
            );
        }

        if self.pocket_least <= 0.0 {
            found.push("sea: the least air a pocket holds must be positive".to_string());
        }

        if self.creak_share <= 0.0
            || self.creak_share >= 1.0
            || self.stressed_share <= 0.0
            || self.stressed_share >= 1.0
        {
            found.push("sea: a creak comes at a share of a limit within 0…1".to_string());
        }

        if self.pressure
            && (self.strain_share <= 0.0 || self.strain_share >= 1.0 || self.burst_warning < 0.0)
        {
            found.push("sea: a room strains at a share of its head, some time ahead".to_string());
        }

        if self.fall_warning < 0.0 || self.lamp_drop < 0.0 {
            found.push("sea: a fall's warning and a lamp's drop must not be negative".to_string());
        }

        if self.hinge_keeps <= 0.0 || self.hinge_keeps >= 1.0 || self.hinge_seconds <= 0.0 {
            found.push(
                "sea: a hinge keeps a share of its strength within 0…1, over a time".to_string(),
            );
        }

        if self.most_pieces < 1
            || self.shortest_piece <= 0.0
            || self.shortest_piece >= 0.5
            || self.tear < 0.0
        {
            found.push(
                "sea: pieces need a most, a shortest share under half, and a tear".to_string(),
            );
        }

        found
    }
}

const KIND_KEYS: [&str; 7] = [
    "ACCOMMODATION",
    "MACHINERY",
    "CARGO",
    "STORES",
    "VOID",
    "BUNKER",
    "OPEN_WELL",
];

//! ShipCheckTests (from the Godot tests/unit/core/test_ship_check.gd): `make ship-check`'s
//! float check on every ship under data/ships/ with a structure. Intact, she floats level at
//! her stated waterline (§5b.2); she founders on her sure hit within the bake's cap of every
//! scenario of hers (§5b.1), onto the bottom of a coast's (SH32). The tolerances are est.

use std::sync::Arc;

use crate::common::{data_root, sinking};
use sim::shared::Shared;
use sim::sinking::must_sink::MustSink;
use sim::sinking::{HitMapper, Hydrostatics, SinkStepper, SinkTimeline};
use sim::{ExactMath, SimMath, SimText};

/// Displacement against mass, as a share; draught in metres; trim and list in degrees.
const DISPLACEMENT: f64 = 0.01;
const DRAUGHT: f64 = 0.02;
const LEVEL_DEG: f64 = 0.1;

/// The Titanic on the night's condition (SH34): her displacement in kg, ± 2 %; her mean
/// draught, ± 0.15 m; her trim, positive bow down, so 0.2° by the stern, ± 0.3°; her GM,
/// ± 0.15 m.
const NIGHT_DISPLACEMENT: f64 = 49075e3;
const NIGHT_DRAUGHT: f64 = 9.83;
const NIGHT_TRIM_DEG: f64 = -0.2;
const NIGHT_GM: f64 = 0.80;

fn within(actual: f64, expected: f64, by: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= by,
        "{what}: {actual:?}, not {expected:?} within {by:?}"
    );
}

#[test]
fn intact_steamer_floats_level_at_her_waterline() {
    let sea = sinking::sea();
    assert!(sea.problems().is_empty(), "the sea's constants load");
    let mut checked = 0;
    for file in files("ships") {
        let layout = sinking::layout(stem(&file));
        let Some(structure) = layout.structure.as_ref() else {
            continue;
        };

        checked += 1;
        assert_eq!(
            structure.problems(),
            Vec::<String>::new(),
            "{file}: its structure loads"
        );
        let mass = structure.total_mass();
        let centre = structure.mass_centre();
        let stated = Hydrostatics::level(structure.waterline_y);
        let displaced =
            Hydrostatics::cut_hull(&structure.sections, &stated).volume * sea.sea_density;
        let volume = mass / sea.sea_density;
        let rest = Hydrostatics::rest(&structure.sections, volume, &centre);

        // Her draught amidships, under her origin.
        let draught = (rest.height / rest.up_y) - structure.keel_y;
        let trim = SimMath::rad_to_deg(ExactMath::atan(rest.trim()));
        let list = SimMath::rad_to_deg(ExactMath::atan(rest.list()));
        let gm = Hydrostatics::metacentric_height(&structure.sections, volume, &centre, &rest);
        println!(
            "{file}: {:.1} t displaced at her waterline for {:.1} t ({}%); at rest draught {draught:.4} m (stated {:.2}), trim {}°, list {}°, GM {gm:.3} m",
            displaced / 1000.0,
            mass / 1000.0,
            SimText::fixed_signed((displaced - mass) / mass * 100.0, 3, true),
            structure.waterline_y - structure.keel_y,
            SimText::fixed_signed(trim, 5, true),
            SimText::fixed_signed(list, 5, true),
        );
        within(
            displaced / mass,
            1.0,
            DISPLACEMENT,
            &format!("{file}: displaces her mass"),
        );
        within(
            draught,
            structure.waterline_y - structure.keel_y,
            DRAUGHT,
            &format!("{file}: at her draught"),
        );
        within(trim, 0.0, LEVEL_DEG, &format!("{file}: no trim"));
        within(list, 0.0, LEVEL_DEG, &format!("{file}: no list"));
        assert!(gm > 0.0, "{file}: a list rights itself");
    }

    assert!(checked > 0, "a ship to float");
}

#[test]
fn the_titanic_floats_on_the_nights_condition() {
    let sea = sinking::sea();
    let layout = sinking::layout("titanic");
    let structure = layout.structure.as_ref().expect("her structure");
    let mass = structure.total_mass();
    let centre = structure.mass_centre();
    let volume = mass / sea.sea_density;
    let rest = Hydrostatics::rest(&structure.sections, volume, &centre);
    let draught = (rest.height / rest.up_y) - structure.keel_y;
    let trim = SimMath::rad_to_deg(ExactMath::atan(rest.trim()));
    let gm = Hydrostatics::metacentric_height(&structure.sections, volume, &centre, &rest);
    println!(
        "titanic: {:.0} t, draught {draught:.3} m, trim {}°, GM {gm:.3} m",
        mass / 1000.0,
        SimText::fixed_signed(trim, 3, true),
    );
    within(
        mass,
        NIGHT_DISPLACEMENT,
        NIGHT_DISPLACEMENT * 0.02,
        "49 075 t",
    );
    within(draught, NIGHT_DRAUGHT, 0.15, "9.83 m of draught");
    within(trim, NIGHT_TRIM_DEG, 0.3, "0.2° by the stern");
    within(gm, NIGHT_GM, 0.15, "a GM of 0.80 m");
}

/// C#'s Slow category: it bakes the Titanic to her end.
#[test]
fn she_founders_on_her_sure_hit() {
    let sea = Arc::new(sinking::sea());
    let mut checked = 0;
    for file in files("ships") {
        let layout = sinking::layout(stem(&file));
        let Some(structure) = layout.structure.as_ref() else {
            continue;
        };

        for scenario_file in files("sinking") {
            if !scenario_file.starts_with(&format!("{}_", stem(&file))) {
                continue;
            }

            let scenario = sinking::scenario(stem(&scenario_file));
            checked += 1;
            let sure = structure.sure_hit.as_ref().expect("her sure hit");
            let bands = scenario.hit.as_ref().expect("its bands");
            let mut damage = (*HitMapper::map_explicit(sure, structure, bands)).clone();
            damage.sea_depth = scenario.sea_depth;
            let area = damage.area();
            let stepper =
                SinkStepper::new(Arc::clone(structure), Arc::new(damage), Arc::clone(&sea));
            let timeline = SinkTimeline::bake(Shared::new(stepper), &sea, scenario.bake_cap);
            println!(
                "{file} in {scenario_file}: her sure hit opens {area:.3} m², {} at {:.0} s of a {:.0} s cap",
                format!("{:?}", timeline.end).to_uppercase(),
                timeline.length(),
                scenario.bake_cap
            );

            // On a coast she founders onto the bottom: gone, or aground with part of her dry —
            // what a match plays (MustSink.Played, Q21).
            assert!(
                MustSink::played(timeline.end),
                "{file} founders on her sure hit in {scenario_file}"
            );
        }
    }

    assert!(checked > 0, "a ship and a scenario to sink her in");
}

fn stem(file: &str) -> &str {
    file.strip_suffix(".json").unwrap_or(file)
}

/// The data files of a folder under data/, by name, in the order of their names: Godot's
/// DirAccess.get_files_at.
fn files(folder: &str) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(data_root().join(folder))
        .expect(folder)
        .map(|entry| {
            entry
                .expect(folder)
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| name.ends_with(".json"))
        .collect();
    found.sort();
    found
}

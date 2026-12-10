//! Each ship's own looks (`data/ships.json`, ADR 0065): one entry for every ship of her data, and
//! none for a ship there is not.

use crate::common;

use drawing::ship_looks;

/// The names of `data/ships`' files, without `.json`, in order.
fn ships_of_the_data() -> Vec<String> {
    let folder = std::path::Path::new(&common::data_root()).join("ships");
    let mut names: Vec<String> = std::fs::read_dir(&folder)
        .expect("data/ships")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn every_ship_of_the_data_has_her_looks_and_no_other_ship_has() {
    let looks = ship_looks::all();
    let ships = ships_of_the_data();
    assert!(ships.len() >= common::FLEET.len(), "{ships:?}");
    for name in &ships {
        assert!(
            looks.ships.contains_key(name),
            "{name} has no entry in ships.json"
        );
    }
    for name in looks.ships.keys() {
        assert!(
            ships.contains(name),
            "ships.json's {name} is no ship of data/ships"
        );
    }
}

#[test]
fn every_ship_with_a_name_wears_it_in_her_paints() {
    for (name, looks) in &ship_looks::all().ships {
        let scheme = &looks.scheme;
        assert!((0.0..=2.0).contains(&scheme.age), "{name}'s age");
        let named = [scheme.bow, scheme.stern, scheme.port_of];
        let lettered = named.iter().all(|w| {
            w.chars()
                .all(|c| c == ' ' || c.is_ascii_uppercase() || c.is_ascii_digit())
        });
        assert!(
            lettered,
            "{name}: her livery's font has capitals and digits only"
        );
        assert!(
            named.iter().all(|w| w.len() <= 16),
            "{name}: 16 a line at most"
        );
    }
}

#[test]
fn a_variant_wears_her_ships_looks_and_a_stranger_the_unlisted() {
    let looks = ship_looks::all();
    assert_eq!(ship_looks::of("titanic_britannic"), &looks.ships["titanic"]);
    assert_eq!(ship_looks::of("steamer_weak"), &looks.ships["steamer"]);
    assert_eq!(
        ship_looks::of("small_titanic_x"),
        &looks.ships["small_titanic"]
    );
    assert_eq!(ship_looks::of(""), &looks.unlisted);
    assert_eq!(ship_looks::of("titanicx"), &looks.unlisted);
    assert!(looks.unlisted.scheme.bow.is_empty());
}

#[test]
fn a_looks_file_with_a_slip_in_it_is_refused() {
    let file = |ship: &str| {
        format!(
            r#"{{"paints": {{"letter_white": [1, 1, 1]}}, "unlisted": {{"age": 1}},
            "ships": {{"tug": {ship}}}}}"#
        )
    };
    assert!(ship_looks::read(&file(r#"{"age": 1}"#)).is_ok());
    for slip in [
        r#"{"age": 1, "funel": "letter_white"}"#,
        r#"{"age": 1, "funnel": "red"}"#,
        r#"{"bow": "TUG"}"#,
        r#"{"age": 1, "benches": "yes"}"#,
        r#"{"age": 1, "sheer_line": {"paint": "letter_white", "wide": 0.1}}"#,
    ] {
        assert!(ship_looks::read(&file(slip)).is_err(), "{slip}");
    }
}

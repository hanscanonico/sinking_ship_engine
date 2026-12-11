//! The rest of SinkDataTests, beside data_loaders.rs: a resource written as a file of its own
//! ({"external": path}) and the small value classes SnapshotField and BonusState.

use sim::bonus_state::BonusState;
use sim::data::{DataFiles, Json};
use sim::snapshot_field::{Kind, SnapshotField};
use sim::vec3::Vec3;

#[test]
fn an_external_path_is_one_field_naming_a_file() {
    let path = |text: &str| DataFiles::external_path(&Json::parse(text).unwrap()).map(String::from);
    assert_eq!(
        path("{\"external\": \"rules/brawl.json\"}"),
        Some("rules/brawl.json".to_string())
    );
    assert_eq!(path("{\"external\": \"a.json\", \"more\": 1}"), None);
    assert_eq!(path("{\"class\": \"SinkPacing\"}"), None);
    assert_eq!(path("{\"external\": 3}"), None);
}

#[test]
fn snapshot_fields_quantize_and_read_back() {
    assert_eq!(SnapshotField::quanta(Kind::Length, 1.2344), vec![1234]);
    assert!((SnapshotField::from_quanta(Kind::Length, &[1234]) - 1.234).abs() <= 1e-12);
    let vector = SnapshotField::quanta_vec3(Kind::Lengths, Vec3::new(1.0, -2.5, 0.0004));
    assert_eq!(vector, vec![1000, -2500, 0]);
    let back = SnapshotField::vector_from_quanta(Kind::Lengths, &vector);
    for (read, wanted) in [back.x, back.y, back.z].into_iter().zip([1.0, -2.5, 0.0]) {
        assert!((read - wanted).abs() <= 1e-12, "{read} for {wanted}");
    }

    let amounts = SnapshotField::quanta_double(Kind::Amounts, &[0.5, 2.0]);
    assert_eq!(amounts, vec![500, 2000]);
    let read = SnapshotField::amounts_from_quanta(Kind::Amounts, &amounts);
    for (read, wanted) in read.into_iter().zip([0.5, 2.0]) {
        assert!((read - wanted).abs() <= 1e-12, "{read} for {wanted}");
    }

    assert!(SnapshotField::quantized(Kind::Length));
    assert!(!SnapshotField::quantized(Kind::Int));
}

#[test]
fn a_bonus_state_reads_back_from_its_dict() {
    let state = BonusState::new(4, 2, 7);
    let entry = state.to_dict();
    let keys: Vec<String> = entry.keys().cloned().collect();
    let rows: Vec<String> = BonusState::fields()
        .iter()
        .map(|row| row.name.to_string())
        .collect();
    assert_eq!(keys, rows, "a row per key, in its order");
    let back = BonusState::from_dict(&entry);
    assert_eq!([back.planned, back.kind, back.spot], [4, 2, 7]);
    assert_eq!(
        BonusState::new(-1, 0, 0).planned,
        -1,
        "put aboard by hand unless told (C#'s defaults)"
    );
    let loose = BonusState::loose(3, 9, 2, Vec3::new(1.5, -0.25, 4.0), true);
    let back = BonusState::from_dict(&loose.to_dict());
    assert_eq!(
        [back.kind, back.spot, back.id, back.piece],
        [3, -1, 9, 2],
        "loose: at no spot, by its id on its piece (ADR 0105)"
    );
    assert_eq!(back.pos, Vec3::new(1.5, -0.25, 4.0));
    assert!(back.afloat);
}

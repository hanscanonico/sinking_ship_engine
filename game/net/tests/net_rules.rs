//! The net rules (D11) as the data has them, and the match's hash they go into: ours, as the
//! C# holds them only through a whole handshake (HandshakeTests, for the next layer).

use crate::common;
use net::{NetRules, WireCodec};
use sim::snapshot_digest::sha256_hex;
use std::sync::Arc;

#[test]
fn the_datas_net_rules_load_without_problems() {
    for root in [common::data_root(), common::reference_root()] {
        let rules = NetRules::load_default(&root).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(rules.problems(), Vec::<String>::new(), "{root}");
        assert!(rules.input_redundancy > 1);
    }
}

#[test]
fn bad_net_rules_are_told() {
    let mut rules = NetRules::load_default(&common::data_root()).unwrap();
    rules.snapshot_interval = 0;
    rules.lead_slack = -1.0;
    let problems = rules.problems();
    assert!(problems.contains(&"net: snapshot_interval must be at least 1".to_string()));
    assert!(problems.contains(&"net: lead_slack must not be negative".to_string()));
    assert!(problems.contains(&"net: lead_slack must be at least a tick".to_string()));
}

/// The hash is SIM_BUILD, the data hash and each rule — a double by its bits — joined by bars.
#[test]
fn the_match_hash_tells_the_build_the_data_and_the_rules() {
    let root = common::data_root();
    let config = Arc::new(common::config(
        &root,
        2,
        1,
        common::layout(&root, "flat_deck"),
    ));
    let rules = NetRules::load_default(&root).unwrap();
    let described = format!(
        "{}|{}|snapshot_interval={}|interp_delay={:016x}|input_redundancy={}|lead_buffer={:016x}|lead_slack={:016x}|prediction_cap={:016x}|trust_limit={:016x}|correction_time={:016x}",
        WireCodec::SIM_BUILD,
        config.data_hash(),
        rules.snapshot_interval,
        rules.interp_delay.to_bits(),
        rules.input_redundancy,
        rules.lead_buffer.to_bits(),
        rules.lead_slack.to_bits(),
        rules.prediction_cap.to_bits(),
        rules.trust_limit.to_bits(),
        rules.correction_time.to_bits(),
    );
    let hash = WireCodec::match_hash(&config, &rules);
    assert_eq!(hash, sha256_hex(described.as_bytes()));

    let mut changed = rules.copy();
    changed.input_redundancy += 1;
    assert_ne!(
        WireCodec::match_hash(&config, &changed),
        hash,
        "another rule, another match"
    );
    let codec = WireCodec::new(&hash);
    let other = WireCodec::new(&WireCodec::match_hash(&config, &changed));
    let bytes = codec.encode_inputs(&[]);
    assert_eq!(other.kind_of(&bytes), -1, "refused as another match's");
    assert_eq!(other.mismatch_of(&bytes), net::wire_codec::Mismatch::Data);
}

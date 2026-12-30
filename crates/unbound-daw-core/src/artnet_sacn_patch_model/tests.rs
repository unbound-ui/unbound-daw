use std::collections::BTreeMap;

use super::{
    ARTNET_SACN_SCHEMA_VERSION, FixturePatchEntry, LightingPatchError, LightingPatchTable,
    LightingTransportProtocol, MergePolicy, PatchConflict, UniverseRoute,
};

fn sample_route(universe_id: u16, protocol: LightingTransportProtocol, priority: u8) -> UniverseRoute {
    UniverseRoute {
        universe_id,
        protocol,
        net: 0,
        subnet: 0,
        priority,
        merge_policy: MergePolicy::Htp,
        multicast: protocol == LightingTransportProtocol::SacnE131,
        target_label: format!("主舞台-U{universe_id}"),
    }
}

fn sample_fixture(
    fixture_id: u32,
    universe_id: u16,
    start_channel: u16,
    channel_count: u16,
) -> FixturePatchEntry {
    FixturePatchEntry {
        fixture_id,
        name: format!("光束灯-{fixture_id}"),
        model_key: "beam_350_16ch".to_string(),
        universe_id,
        start_channel,
        channel_count,
        invert_pan: false,
        invert_tilt: fixture_id % 2 == 0,
    }
}

fn sample_table() -> LightingPatchTable {
    let mut universes = BTreeMap::new();
    universes.insert(1, sample_route(1, LightingTransportProtocol::ArtNet4, 100));
    universes.insert(2, sample_route(2, LightingTransportProtocol::SacnE131, 150));
    LightingPatchTable {
        schema_version: ARTNET_SACN_SCHEMA_VERSION,
        universes,
        fixtures: vec![
            sample_fixture(10, 1, 1, 16),
            sample_fixture(20, 1, 17, 16),
            sample_fixture(30, 2, 1, 24),
        ],
    }
}

#[test]
fn validate_accepts_valid_table() {
    let table = sample_table();
    assert_eq!(table.validate(), Ok(()));
    assert!(table.detect_conflicts().is_empty());
}

#[test]
fn detect_conflicts_reports_overlapping_ranges() {
    let mut table = sample_table();
    table.fixtures.push(sample_fixture(40, 1, 12, 10));
    let conflicts = table.detect_conflicts();
    assert_eq!(
        conflicts,
        vec![
            PatchConflict {
                universe_id: 1,
                channel_start: 12,
                channel_end: 16,
                fixture_a: 10,
                fixture_b: 40,
            },
            PatchConflict {
                universe_id: 1,
                channel_start: 17,
                channel_end: 21,
                fixture_a: 40,
                fixture_b: 20,
            },
        ]
    );
}

#[test]
fn validate_rejects_channel_range_overflow() {
    let mut table = sample_table();
    table.fixtures.push(sample_fixture(99, 1, 500, 14));
    assert_eq!(
        table.validate(),
        Err(LightingPatchError::ChannelRangeOverflow {
            fixture_id: 99,
            end_channel: 513,
        })
    );
}

#[test]
fn validate_rejects_zero_start_channel_and_zero_count() {
    let mut zero_start = sample_table();
    zero_start.fixtures.push(sample_fixture(51, 1, 0, 8));
    assert_eq!(
        zero_start.validate(),
        Err(LightingPatchError::ChannelRangeOverflow {
            fixture_id: 51,
            end_channel: 0,
        })
    );

    let mut zero_count = sample_table();
    zero_count.fixtures.push(sample_fixture(52, 1, 100, 0));
    assert_eq!(
        zero_count.validate(),
        Err(LightingPatchError::ChannelRangeOverflow {
            fixture_id: 52,
            end_channel: 100,
        })
    );
}

#[test]
fn validate_rejects_invalid_sacn_priority() {
    let mut table = sample_table();
    table
        .universes
        .insert(3, sample_route(3, LightingTransportProtocol::SacnE131, 201));
    assert_eq!(
        table.validate(),
        Err(LightingPatchError::InvalidPriority {
            universe_id: 3,
            priority: 201,
        })
    );
}

#[test]
fn validate_rejects_duplicate_fixture_and_missing_universe() {
    let mut dup = sample_table();
    dup.fixtures.push(sample_fixture(10, 1, 100, 8));
    assert_eq!(dup.validate(), Err(LightingPatchError::DuplicateFixtureId(10)));

    let mut missing = sample_table();
    missing.fixtures.push(sample_fixture(77, 99, 1, 8));
    assert_eq!(missing.validate(), Err(LightingPatchError::UniverseNotFound(99)));
}

#[test]
fn merge_slot_supports_htp_and_ltp() {
    let table = sample_table();
    assert_eq!(table.merge_slot(MergePolicy::Htp, 180, 120), 180);
    assert_eq!(table.merge_slot(MergePolicy::Htp, 90, 240), 240);
    assert_eq!(table.merge_slot(MergePolicy::Ltp, 180, 120), 120);
    assert_eq!(table.merge_slot(MergePolicy::Ltp, 90, 0), 0);
}

#[test]
fn deterministic_json_round_trip_matches_exactly() -> Result<(), LightingPatchError> {
    let table = sample_table();
    let json_a = table.to_deterministic_json();
    let json_b = table.to_deterministic_json();
    assert_eq!(json_a, json_b);

    let decoded = LightingPatchTable::from_deterministic_json(&json_a)?;
    assert_eq!(decoded, table);

    let bad_schema = json_a.replace("\"schema_version\":1", "\"schema_version\":9");
    assert_eq!(
        LightingPatchTable::from_deterministic_json(&bad_schema),
        Err(LightingPatchError::UnsupportedSchemaVersion(9))
    );

    let bad_json = LightingPatchTable::from_deterministic_json("{broken");
    assert!(matches!(bad_json, Err(LightingPatchError::InvalidJson(_))));
    Ok(())
}

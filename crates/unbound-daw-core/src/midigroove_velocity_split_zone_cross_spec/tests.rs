use super::{
    CrossfadeCurve, RoundRobinGroupSpec, RoundRobinMode, VelocitySplitError, VelocitySplitMapSpec,
    VelocityZoneSpec, compute_coverage_gaps, evaluate_velocity_weights, normalize_zone_weights,
    plan_round_robin_sequence, validate_round_robin_sequence, validate_velocity_split_map,
};
use std::collections::BTreeMap;

fn linear_split_map() -> VelocitySplitMapSpec {
    VelocitySplitMapSpec {
        map_id: String::from("piano-linear"),
        zones: vec![
            VelocityZoneSpec {
                zone_id: String::from("soft"),
                min_velocity: 1,
                max_velocity: 60,
                fade_in_low: 0,
                fade_out_high: 20,
                round_robin_group: None,
                round_robin_index: 0,
                gain_linear: 1.0,
                curve: CrossfadeCurve::Linear,
            },
            VelocityZoneSpec {
                zone_id: String::from("hard"),
                min_velocity: 40,
                max_velocity: 127,
                fade_in_low: 20,
                fade_out_high: 0,
                round_robin_group: None,
                round_robin_index: 0,
                gain_linear: 1.0,
                curve: CrossfadeCurve::Linear,
            },
        ],
        round_robin_groups: BTreeMap::new(),
        require_full_coverage: true,
        max_overlap_zones: 2,
        weight_tolerance: 0.001,
    }
}

#[test]
fn valid_linear_crossfade_covers_full_range() {
    let spec = linear_split_map();
    let report = match validate_velocity_split_map(&spec) {
        Ok(val) => val,
        Err(err) => {
            assert!(err.is_empty(), "意外校验失败: {:?}", err);
            return;
        }
    };
    assert_eq!(report.covered_velocities, 127);
    assert!(report.uncovered_velocities.is_empty());
    assert_eq!(report.max_observed_overlap, 2);
    assert!(report.max_weight_deviation <= 0.001);
}

#[test]
fn equal_power_crossfade_maintains_unit_power_sum() {
    let spec = VelocitySplitMapSpec {
        map_id: String::from("strings-eqpow"),
        zones: vec![
            VelocityZoneSpec {
                zone_id: String::from("pp"),
                min_velocity: 1,
                max_velocity: 80,
                fade_in_low: 0,
                fade_out_high: 30,
                round_robin_group: None,
                round_robin_index: 0,
                gain_linear: 1.0,
                curve: CrossfadeCurve::EqualPower,
            },
            VelocityZoneSpec {
                zone_id: String::from("ff"),
                min_velocity: 50,
                max_velocity: 127,
                fade_in_low: 30,
                fade_out_high: 0,
                round_robin_group: None,
                round_robin_index: 0,
                gain_linear: 1.0,
                curve: CrossfadeCurve::EqualPower,
            },
        ],
        round_robin_groups: BTreeMap::new(),
        require_full_coverage: true,
        max_overlap_zones: 2,
        weight_tolerance: 0.001,
    };
    let report = match validate_velocity_split_map(&spec) {
        Ok(val) => val,
        Err(err) => {
            assert!(err.is_empty(), "意外校验失败: {:?}", err);
            return;
        }
    };
    assert_eq!(report.covered_velocities, 127);
    assert!(report.max_weight_deviation < 1e-6);
}

#[test]
fn evaluate_midpoint_returns_balanced_weights() {
    let spec = linear_split_map();
    let samples = match evaluate_velocity_weights(&spec, 50) {
        Ok(val) => val,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外求值失败: {}", err);
            return;
        }
    };
    assert_eq!(samples.len(), 2);
    assert!((samples[0].raw_weight - 0.5).abs() < 1e-6);
    assert!((samples[1].raw_weight - 0.5).abs() < 1e-6);
    assert!((samples[0].normalized_weight - 0.5).abs() < 1e-6);
    assert!((samples[1].normalized_weight - 0.5).abs() < 1e-6);
}

#[test]
fn detects_coverage_gaps_and_missing_range() {
    let mut spec = linear_split_map();
    spec.zones[1].min_velocity = 70;
    let gaps = compute_coverage_gaps(&spec.zones);
    assert_eq!(gaps, vec![(61, 69)]);
    let err = validate_velocity_split_map(&spec);
    assert!(matches!(err, Err(list) if list.iter().any(|e| matches!(
        e,
        VelocitySplitError::UncoveredVelocities { count: 9, first_velocity: 61 }
    ))));
}

#[test]
fn detects_fade_overflow_and_invalid_gain() {
    let mut spec = linear_split_map();
    spec.zones[0].fade_in_low = 45;
    spec.zones[0].gain_linear = 0.0;
    let err = validate_velocity_split_map(&spec);
    assert!(matches!(err, Err(list) if
        list.iter().any(|e| matches!(e, VelocitySplitError::InvalidFadeWidth { .. })) &&
        list.iter().any(|e| matches!(e, VelocitySplitError::InvalidGain { .. }))
    ));
}

#[test]
fn detects_overlap_limit_violation() {
    let mut spec = linear_split_map();
    spec.max_overlap_zones = 1;
    let err = validate_velocity_split_map(&spec);
    assert!(matches!(err, Err(list) if list.iter().any(|e| matches!(
        e,
        VelocitySplitError::OverlapLimitExceeded { limit: 1, .. }
    ))));
}

#[test]
fn validates_round_robin_group_coverage_and_errors() {
    let mut groups = BTreeMap::new();
    groups.insert(
        String::from("snare"),
        RoundRobinGroupSpec {
            group_id: String::from("snare"),
            mode: RoundRobinMode::NoImmediateRepeat,
            cycle_length: 3,
            reset_after_ms: Some(1500),
        },
    );
    let spec = VelocitySplitMapSpec {
        map_id: String::from("kit-snare"),
        zones: vec![
            VelocityZoneSpec {
                zone_id: String::from("s0"),
                min_velocity: 1,
                max_velocity: 127,
                fade_in_low: 0,
                fade_out_high: 0,
                round_robin_group: Some(String::from("snare")),
                round_robin_index: 0,
                gain_linear: 1.0,
                curve: CrossfadeCurve::Linear,
            },
            VelocityZoneSpec {
                zone_id: String::from("s1"),
                min_velocity: 1,
                max_velocity: 127,
                fade_in_low: 0,
                fade_out_high: 0,
                round_robin_group: Some(String::from("snare")),
                round_robin_index: 1,
                gain_linear: 1.0,
                curve: CrossfadeCurve::Linear,
            },
        ],
        round_robin_groups: groups,
        require_full_coverage: true,
        max_overlap_zones: 3,
        weight_tolerance: 0.01,
    };
    let err = validate_velocity_split_map(&spec);
    assert!(matches!(err, Err(list) if list.iter().any(|e| matches!(
        e,
        VelocitySplitError::MissingRoundRobinIndex { index: 2, .. }
    ))));
}

#[test]
fn round_robin_planner_and_validator_enforce_modes() {
    let seq_group = RoundRobinGroupSpec {
        group_id: String::from("hat-seq"),
        mode: RoundRobinMode::Sequential,
        cycle_length: 4,
        reset_after_ms: None,
    };
    let report = match plan_round_robin_sequence(&seq_group, 8, 42) {
        Ok(val) => val,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外规划失败: {}", err);
            return;
        }
    };
    assert_eq!(report.triggered_indices, vec![0, 1, 2, 3, 0, 1, 2, 3]);
    assert_eq!(report.repeat_count, 0);
    assert!(report.unused_indices.is_empty());
    assert!(validate_round_robin_sequence(&seq_group, &report.triggered_indices).is_ok());
    assert!(matches!(
        validate_round_robin_sequence(&seq_group, &[0, 2, 2, 3]),
        Err(VelocitySplitError::SequenceCycleMismatch { .. })
    ));

    let no_rep = RoundRobinGroupSpec {
        group_id: String::from("kick-nr"),
        mode: RoundRobinMode::NoImmediateRepeat,
        cycle_length: 3,
        reset_after_ms: Some(800),
    };
    let nr_report = match plan_round_robin_sequence(&no_rep, 20, 7) {
        Ok(val) => val,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外规划失败: {}", err);
            return;
        }
    };
    assert_eq!(nr_report.repeat_count, 0);
    assert!(validate_round_robin_sequence(&no_rep, &nr_report.triggered_indices).is_ok());
    assert!(matches!(
        validate_round_robin_sequence(&no_rep, &[0, 1, 1, 2]),
        Err(VelocitySplitError::SequenceImmediateRepeat { .. })
    ));
}

#[test]
fn normalize_rejects_zero_total_weight() {
    let err = normalize_zone_weights(&mut []);
    assert!(matches!(err, Err(VelocitySplitError::ZeroTotalWeight)));
    let err_vel = evaluate_velocity_weights(&linear_split_map(), 0);
    assert!(matches!(
        err_vel,
        Err(VelocitySplitError::VelocityOutOfRange(0))
    ));
}

#[test]
fn detects_duplicate_zone_id_and_unknown_group() {
    let mut spec = linear_split_map();
    spec.zones[1].zone_id = String::from("soft");
    spec.zones[0].round_robin_group = Some(String::from("missing"));
    let err = validate_velocity_split_map(&spec);
    assert!(matches!(err, Err(list) if
        list.iter().any(|e| matches!(e, VelocitySplitError::DuplicateZoneId(_))) &&
        list.iter().any(|e| matches!(e, VelocitySplitError::UnknownRoundRobinGroup { .. }))
    ));
}

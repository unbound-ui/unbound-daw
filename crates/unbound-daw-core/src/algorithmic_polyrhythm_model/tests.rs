use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

#[test]
fn euclidean_steps_bounds_rejected() {
    assert!(matches!(
        EuclideanRingSpec::new(0, 0, 0),
        Err(ModelValidationError::InvalidEuclideanSteps { steps: 0, max: 64 })
    ));
    assert!(matches!(
        EuclideanRingSpec::new(65, 4, 0),
        Err(ModelValidationError::InvalidEuclideanSteps { steps: 65, max: 64 })
    ));
    assert!(EuclideanRingSpec::new(1, 0, 0).is_ok());
    assert!(EuclideanRingSpec::new(64, 64, 63).is_ok());
}

#[test]
fn euclidean_pulses_and_rotation_bounds_rejected() {
    assert!(matches!(
        EuclideanRingSpec::new(8, 9, 0),
        Err(ModelValidationError::InvalidEuclideanPulses {
            pulses: 9,
            steps: 8
        })
    ));
    assert!(matches!(
        EuclideanRingSpec::new(8, 3, 8),
        Err(ModelValidationError::InvalidEuclideanRotation {
            rotation: 8,
            steps: 8
        })
    ));
}

#[test]
fn polymeter_ratio_rejects_zero_and_reduces_gcd() {
    assert!(matches!(
        PolymeterRatio::new(4, 0),
        Err(ModelValidationError::InvalidPolymeterRatio {
            numerator: 4,
            denominator: 0
        })
    ));
    assert!(matches!(
        PolymeterRatio::new(0, 4),
        Err(ModelValidationError::InvalidPolymeterRatio {
            numerator: 0,
            denominator: 4
        })
    ));
    assert!(matches!(
        PolymeterRatio::new(33, 4),
        Err(ModelValidationError::InvalidPolymeterRatio {
            numerator: 33,
            denominator: 4
        })
    ));
    let reduced = PolymeterRatio::new(12, 16).unwrap();
    assert_eq!(
        reduced,
        PolymeterRatio {
            numerator: 3,
            denominator: 4
        }
    );
    let reduced_equal = PolymeterRatio::new(8, 8).unwrap();
    assert_eq!(
        reduced_equal,
        PolymeterRatio {
            numerator: 1,
            denominator: 1
        }
    );
}

#[test]
fn euclidean_step_probability_and_ratchet_validation() {
    let mut ring = EuclideanRingSpec::new(8, 3, 0).unwrap();
    ring.step_probabilities.set(2, 0.5).unwrap();
    assert!((ring.step_probabilities.probability_for_step(2, 1.0) - 0.5).abs() < 1e-6);
    assert!((ring.step_probabilities.probability_for_step(3, 0.8) - 0.8).abs() < 1e-6);
    assert!(ring.validate().is_ok());

    ring.step_probabilities.overrides.insert(8, 0.5);
    assert!(matches!(
        ring.validate(),
        Err(ModelValidationError::InvalidStepOverrideIndex { step: 8, steps: 8 })
    ));
    ring.step_probabilities.overrides.remove(&8);

    ring.step_ratchets.insert(
        1,
        RatchetSpec {
            multiplier: 5,
            decay_curve: RatchetDecayCurve::Exponential,
            decay_amount: 0.3,
        },
    );
    assert!(matches!(
        ring.validate(),
        Err(ModelValidationError::InvalidRatchetMultiplier {
            multiplier: 5,
            min: 1,
            max: 4
        })
    ));
}

#[test]
fn markov_normalize_row_sums_to_one() {
    let mut matrix =
        MarkovMatrixSpec::new(MarkovOrder::FirstOrder, MarkovTargetKind::ScaleDegree, 4).unwrap();
    matrix.set_weight(0, 0, 1.0).unwrap();
    matrix.set_weight(0, 1, 2.0).unwrap();
    matrix.set_weight(0, 2, 1.0).unwrap();
    matrix.set_weight(0, 3, 4.0).unwrap();

    let row = matrix.normalize_row(0).unwrap();
    assert_eq!(row.len(), 4);
    let sum: f32 = row.iter().sum();
    assert!((sum - 1.0).abs() <= 1e-6);
    assert!((row[0] - 0.125).abs() <= 1e-6);
    assert!((row[1] - 0.25).abs() <= 1e-6);
    assert!((row[3] - 0.5).abs() <= 1e-6);
}

#[test]
fn markov_empty_and_zero_rows_fallback_to_uniform() {
    let mut matrix =
        MarkovMatrixSpec::new(MarkovOrder::FirstOrder, MarkovTargetKind::Interval, 5).unwrap();
    let empty_row = matrix.normalize_row(2).unwrap();
    assert_eq!(empty_row.len(), 5);
    let empty_sum: f32 = empty_row.iter().sum();
    assert!((empty_sum - 1.0).abs() <= 1e-6);
    for p in &empty_row {
        assert!((*p - 0.2).abs() <= 1e-6);
    }

    matrix.set_weight(1, 0, 0.0).unwrap();
    matrix.set_weight(1, 1, 0.0).unwrap();
    let zero_row = matrix.normalize_row(1).unwrap();
    let zero_sum: f32 = zero_row.iter().sum();
    assert!((zero_sum - 1.0).abs() <= 1e-6);
    assert!((zero_row[1] - 0.2).abs() <= 1e-6);
}

#[test]
fn markov_rejects_negative_nan_inf_and_invalid_temperature() {
    let mut matrix =
        MarkovMatrixSpec::new(MarkovOrder::FirstOrder, MarkovTargetKind::VelocityTier, 4).unwrap();
    assert!(matches!(
        matrix.set_weight(0, 1, -0.1),
        Err(ModelValidationError::InvalidMarkovWeight { row: 0, col: 1, .. })
    ));
    assert!(matches!(
        matrix.set_weight(0, 1, f32::NAN),
        Err(ModelValidationError::InvalidMarkovWeight { row: 0, col: 1, .. })
    ));
    assert!(matches!(
        matrix.set_weight(0, 1, f32::INFINITY),
        Err(ModelValidationError::InvalidMarkovWeight { row: 0, col: 1, .. })
    ));

    matrix.temperature = 0.04;
    assert!(matches!(
        matrix.validate(),
        Err(ModelValidationError::InvalidMarkovTemperature { .. })
    ));
    matrix.temperature = 4.01;
    assert!(matches!(
        matrix.validate(),
        Err(ModelValidationError::InvalidMarkovTemperature { .. })
    ));
    matrix.temperature = 0.05;
    assert!(matrix.validate().is_ok());
    matrix.temperature = 4.0;
    assert!(matrix.validate().is_ok());
}

#[test]
fn markov_second_order_and_state_count_bounds() {
    assert!(matches!(
        MarkovMatrixSpec::new(MarkovOrder::SecondOrder, MarkovTargetKind::GateTier, 0),
        Err(ModelValidationError::InvalidMarkovStateCount { count: 0, max: 16 })
    ));
    assert!(matches!(
        MarkovMatrixSpec::new(MarkovOrder::SecondOrder, MarkovTargetKind::GateTier, 17),
        Err(ModelValidationError::InvalidMarkovStateCount { count: 17, max: 16 })
    ));

    let mut matrix =
        MarkovMatrixSpec::new(MarkovOrder::SecondOrder, MarkovTargetKind::GateTier, 4).unwrap();
    matrix.set_second_order_weight(0, 1, 2, 3.0).unwrap();
    matrix.set_second_order_weight(0, 1, 3, 1.0).unwrap();
    let row = matrix.normalize_second_order_row(0, 1).unwrap();
    assert!((row.iter().sum::<f32>() - 1.0).abs() <= 1e-6);
    assert!((row[2] - 0.75).abs() <= 1e-6);
    assert!((row[3] - 0.25).abs() <= 1e-6);
}

#[test]
fn lsystem_rejects_excess_rules_and_invalid_depth() {
    let mut grammar = LSystemGrammarSpec {
        rules: (0..=MAX_LSYSTEM_RULES)
            .map(|i| LSystemRule::new(char::from(b'A' + (i as u8)), "F+"))
            .collect(),
        ..LSystemGrammarSpec::default()
    };
    assert!(matches!(
        grammar.validate(),
        Err(ModelValidationError::TooManyLSystemRules { count: 17, max: 16 })
    ));

    grammar.rules.truncate(MAX_LSYSTEM_RULES);
    grammar.depth = 0;
    assert!(matches!(
        grammar.validate(),
        Err(ModelValidationError::InvalidLSystemDepth {
            depth: 0,
            min: 1,
            max: 6
        })
    ));
    grammar.depth = 7;
    assert!(matches!(
        grammar.validate(),
        Err(ModelValidationError::InvalidLSystemDepth {
            depth: 7,
            min: 1,
            max: 6
        })
    ));
    assert_eq!(LSystemGrammarSpec::clamped_depth(0), 1);
    assert_eq!(LSystemGrammarSpec::clamped_depth(99), MAX_LSYSTEM_DEPTH);
}

#[test]
fn lsystem_expanded_symbols_hard_cap_enforced() {
    let mut grammar = LSystemGrammarSpec {
        axiom: "FFFF".to_string(),
        rules: vec![LSystemRule::new('F', "FFFF")],
        depth: MAX_LSYSTEM_DEPTH,
        turtle: LSystemTurtleParams {
            max_expanded_symbols: MAX_LSYSTEM_EXPANDED_SYMBOLS,
            ..LSystemTurtleParams::default()
        },
    };
    let expanded = grammar.expand_bounded().unwrap();
    assert_eq!(expanded.chars().count(), MAX_LSYSTEM_EXPANDED_SYMBOLS);

    grammar.turtle.max_expanded_symbols = MAX_LSYSTEM_EXPANDED_SYMBOLS + 1;
    assert!(matches!(
        grammar.validate(),
        Err(ModelValidationError::InvalidLSystemMaxSymbols {
            max_symbols: 2049,
            limit: 2048
        })
    ));
}

#[test]
fn harmony_midi_pitch_range_and_custom_scale_validation() {
    let mut scale = ScaleConstraintSpec {
        min_pitch: 72,
        max_pitch: 60,
        ..ScaleConstraintSpec::default()
    };
    assert!(matches!(
        scale.validate(),
        Err(ModelValidationError::InvalidMidiPitchRange {
            min_pitch: 72,
            max_pitch: 60
        })
    ));

    scale.min_pitch = 0;
    scale.max_pitch = 128;
    assert!(matches!(
        scale.validate(),
        Err(ModelValidationError::InvalidMidiPitchRange {
            min_pitch: 0,
            max_pitch: 128
        })
    ));

    scale.max_pitch = 127;
    scale.mode = ScaleMode::Custom;
    assert!(matches!(
        scale.validate(),
        Err(ModelValidationError::InvalidScaleConstraint { .. })
    ));
    scale.custom_pitch_classes.insert(0);
    scale.custom_pitch_classes.insert(7);
    assert!(scale.validate().is_ok());
}

#[test]
fn chord_progression_and_humanize_evolution_bounds() {
    let bad_chord = ChordProgressionSlot {
        bar_offset: 0,
        duration_bars: 0,
        root_pitch_class: 0,
        chord_intervals: BTreeSet::from([0, 4, 7]),
    };
    assert!(matches!(
        bad_chord.validate(),
        Err(ModelValidationError::InvalidChordSlot { bar_offset: 0, .. })
    ));

    let bad_humanize = HumanizeSpec {
        swing_amount: 0.2,
        micro_timing_ms: 36.0,
        velocity_jitter: 0.1,
    };
    assert!(matches!(
        bad_humanize.validate(),
        Err(ModelValidationError::InvalidHumanizeTiming { .. })
    ));

    let ok_humanize = HumanizeSpec {
        swing_amount: 0.5,
        micro_timing_ms: -35.0,
        velocity_jitter: 0.25,
    };
    assert!(ok_humanize.validate().is_ok());

    let bad_evo = EvolutionSpec {
        mutation_amount: 1.2,
        evolution_cycle_bars: 4,
    };
    assert!(matches!(
        bad_evo.validate(),
        Err(ModelValidationError::InvalidEvolutionMutation { .. })
    ));
}

#[test]
fn seed_freeze_mask_bitflag_roundtrip() {
    for bits in 0u8..16u8 {
        let mask = SeedFreezeMask::from_bits(bits);
        assert_eq!(mask.to_bits(), bits);
    }
    let mask = SeedFreezeMask {
        freeze_rhythm: true,
        freeze_pitch: false,
        freeze_velocity: true,
        freeze_probability: false,
    };
    assert_eq!(
        mask.to_bits(),
        SeedFreezeMask::BIT_RHYTHM | SeedFreezeMask::BIT_VELOCITY
    );
}

#[test]
fn studio_state_enforces_max_eight_lanes_and_unique_ids() {
    let mut state = AlgorithmicPolyrhythmStudioState {
        lanes: (0..9)
            .map(|i| AlgorithmicLaneSpec::new(i, format!("Lane {}", i + 1)))
            .collect(),
        ..AlgorithmicPolyrhythmStudioState::default()
    };
    assert!(matches!(
        state.validate(),
        Err(ModelValidationError::TooManyLanes { count: 9, max: 8 })
    ));

    state.lanes.truncate(MAX_POLYRHYTHM_LANES);
    assert!(state.validate().is_ok());

    state.lanes[7].lane_id = 0;
    assert!(matches!(
        state.validate(),
        Err(ModelValidationError::DuplicateLaneId { lane_id: 0 })
    ));
}

#[test]
fn variation_slots_a_b_c_d_isolation() {
    let mut state = AlgorithmicPolyrhythmStudioState {
        master_seed: 111,
        ..AlgorithmicPolyrhythmStudioState::default()
    };
    state.lanes[0].euclidean.pulses = 3;
    state.capture_variation(VariationSlotId::A).unwrap();

    state.master_seed = 222;
    state.lanes[0].euclidean.pulses = 5;
    state.capture_variation(VariationSlotId::B).unwrap();

    state.master_seed = 333;
    state.lanes[0].euclidean.pulses = 7;
    state.capture_variation(VariationSlotId::C).unwrap();

    state.master_seed = 444;
    state.lanes[0].euclidean.pulses = 9;
    state.capture_variation(VariationSlotId::D).unwrap();

    assert!(state.recall_variation(VariationSlotId::A).unwrap());
    assert_eq!(state.master_seed, 111);
    assert_eq!(state.lanes[0].euclidean.pulses, 3);
    assert_eq!(state.active_slot, VariationSlotId::A);

    assert!(state.recall_variation(VariationSlotId::C).unwrap());
    assert_eq!(state.master_seed, 333);
    assert_eq!(state.lanes[0].euclidean.pulses, 7);
    assert_eq!(state.active_slot, VariationSlotId::C);
}

#[test]
fn extra_field_roundtrip_and_project_storage() {
    let mut state = AlgorithmicPolyrhythmStudioState {
        master_seed: 0xDEAD_BEEF_CAFE_0001,
        ..AlgorithmicPolyrhythmStudioState::default()
    };
    state.lanes[0].euclidean.polymeter = PolymeterRatio {
        numerator: 6,
        denominator: 8,
    };
    state.lanes[0].markov.set_weight(0, 1, 2.5).unwrap();
    state.lanes[0].freeze_mask.freeze_rhythm = true;
    state.capture_variation(VariationSlotId::B).unwrap();

    let value = state.to_extra_field_value().unwrap();
    let decoded = AlgorithmicPolyrhythmStudioState::from_extra_field_value(&value).unwrap();
    assert_eq!(
        decoded.lanes[0].euclidean.polymeter,
        PolymeterRatio {
            numerator: 3,
            denominator: 4
        }
    );
    assert_eq!(decoded, state.normalized().unwrap());

    let mut project = Project::new(
        NonEmptyString::new("Polygen Test").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    state.write_to_project(&mut project).unwrap();
    assert!(project.extra_fields.contains_key(EXTRA_FIELD_KEY));
    let from_proj = AlgorithmicPolyrhythmStudioState::read_from_project(&project).unwrap();
    assert_eq!(from_proj, decoded);
}

#[test]
fn deterministic_btreemap_insertion_order_produces_identical_json_and_fingerprint() {
    let mut state_a = AlgorithmicPolyrhythmStudioState::default();
    let mut state_b = AlgorithmicPolyrhythmStudioState::default();

    for (step, prob) in [(1u8, 0.25f32), (5, 0.75), (9, 0.5), (13, 0.9)] {
        state_a.lanes[0]
            .euclidean
            .step_probabilities
            .set(step, prob)
            .unwrap();
    }
    for (step, prob) in [(13u8, 0.9f32), (9, 0.5), (5, 0.75), (1, 0.25)] {
        state_b.lanes[0]
            .euclidean
            .step_probabilities
            .set(step, prob)
            .unwrap();
    }

    for (from, to, w) in [(0u8, 3u8, 1.5f32), (2, 1, 0.5), (4, 5, 2.0)] {
        state_a.lanes[0].markov.set_weight(from, to, w).unwrap();
    }
    for (from, to, w) in [(4u8, 5u8, 2.0f32), (2, 1, 0.5), (0, 3, 1.5)] {
        state_b.lanes[0].markov.set_weight(from, to, w).unwrap();
    }

    let mut map_a = BTreeMap::new();
    map_a.insert(0u8, RatchetSpec::default());
    map_a.insert(
        4u8,
        RatchetSpec {
            multiplier: 3,
            decay_curve: RatchetDecayCurve::Flat,
            decay_amount: 0.0,
        },
    );
    state_a.lanes[0].euclidean.step_ratchets = map_a;

    let mut map_b = BTreeMap::new();
    map_b.insert(
        4u8,
        RatchetSpec {
            multiplier: 3,
            decay_curve: RatchetDecayCurve::Flat,
            decay_amount: 0.0,
        },
    );
    map_b.insert(0u8, RatchetSpec::default());
    state_b.lanes[0].euclidean.step_ratchets = map_b;

    let bytes_a = state_a.canonical_json_bytes().unwrap();
    let bytes_b = state_b.canonical_json_bytes().unwrap();
    assert_eq!(bytes_a, bytes_b);

    let fp_a = state_a.canonical_state_fingerprint().unwrap();
    let fp_b = state_b.canonical_state_fingerprint().unwrap();
    assert_eq!(fp_a, fp_b);
    assert_ne!(fp_a, 0);
}

#[test]
fn persistence_handles_missing_null_corrupt_and_unknown_version_without_panic() {
    let project = Project::new(
        NonEmptyString::new("Empty").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    let default_loaded = AlgorithmicPolyrhythmStudioState::read_from_project(&project).unwrap();
    assert_eq!(default_loaded, AlgorithmicPolyrhythmStudioState::default());

    let null_loaded =
        AlgorithmicPolyrhythmStudioState::from_extra_field_value(&serde_json::Value::Null).unwrap();
    assert_eq!(null_loaded, AlgorithmicPolyrhythmStudioState::default());

    let partial = serde_json::json!({ "master_seed": 42 });
    let partial_loaded =
        AlgorithmicPolyrhythmStudioState::from_extra_field_value(&partial).unwrap();
    assert_eq!(partial_loaded.schema_version, SCHEMA_VERSION);
    assert_eq!(partial_loaded.master_seed, 42);

    let unknown_ver = serde_json::json!({ "schema_version": 99 });
    assert!(matches!(
        AlgorithmicPolyrhythmStudioState::from_extra_field_value(&unknown_ver),
        Err(ModelValidationError::UnsupportedSchemaVersion {
            found: 99,
            supported: 1
        })
    ));

    let corrupt = serde_json::json!([1, 2, 3]);
    assert!(matches!(
        AlgorithmicPolyrhythmStudioState::from_extra_field_value(&corrupt),
        Err(ModelValidationError::DeserializationError(_))
    ));
}

#[test]
fn validate_studio_state_entry_point_checks_variation_key_mismatch() {
    let mut state = AlgorithmicPolyrhythmStudioState::default();
    let mismatched = VariationSnapshot {
        slot: VariationSlotId::B,
        master_seed: 1,
        lanes: vec![AlgorithmicLaneSpec::new(0, "Lane 1")],
        scale: ScaleConstraintSpec::default(),
        chord_progression: Vec::new(),
    };
    state.variations.insert(VariationSlotId::A, mismatched);
    assert!(matches!(
        validate_studio_state(&state),
        Err(ModelValidationError::VariationSlotMismatch {
            expected: VariationSlotId::A,
            found: VariationSlotId::B
        })
    ));
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("algorithmic_polyrhythm_model");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else { return };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");
    let macro_t = concat!("to", "do!");
    let macro_ui = concat!("unimple", "mented!");

    let mut checked_files = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let is_tests = path.file_name().and_then(|s| s.to_str()) == Some("tests.rs");
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        assert!(!content.contains(slash_slash), "line comment in {:?}", path);
        assert!(!content.contains(slash_star), "block comment in {:?}", path);
        assert!(!content.contains(kw_u), "forbidden kw_u in {:?}", path);
        assert!(!content.contains(kw_e), "forbidden kw_e in {:?}", path);
        assert!(!content.contains(kw_hm), "forbidden kw_hm in {:?}", path);
        assert!(!content.contains(kw_hs), "forbidden kw_hs in {:?}", path);
        if !is_tests {
            assert!(
                !content.contains(call_uw),
                "forbidden call_uw in {:?}",
                path
            );
            assert!(
                !content.contains(call_ex),
                "forbidden call_ex in {:?}",
                path
            );
            assert!(
                !content.contains(macro_p),
                "forbidden macro_p in {:?}",
                path
            );
            assert!(
                !content.contains(macro_t),
                "forbidden macro_t in {:?}",
                path
            );
            assert!(
                !content.contains(macro_ui),
                "forbidden macro_ui in {:?}",
                path
            );
        }
    }
    assert!(checked_files >= 7);
}

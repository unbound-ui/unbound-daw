use super::{
    ChordVoicing, GuitarStringNote, GuitarTuningPreset, StringOrderingRule, StrumDirection,
    StrumSpecError, StrumSpreadConfig, TimingCurveShape, VelocityContour, default_tuning_pitches,
    evaluate_timing_curve, evaluate_velocity_contour, plan_alternate_pattern, plan_strum_spread,
    ppq, resolve_string_order, sample_curve_profile, summarize_plan_zh, validate_config,
    validate_voicing,
};
use std::collections::{BTreeMap, BTreeSet};

fn sample_e_minor_voicing() -> ChordVoicing {
    ChordVoicing {
        name: String::from("Em"),
        tuning: GuitarTuningPreset::StandardSix,
        string_count: 6,
        strings: vec![
            GuitarStringNote {
                string_index: 0,
                midi_note: 40,
                muted: false,
                harmonic: false,
            },
            GuitarStringNote {
                string_index: 1,
                midi_note: 47,
                muted: false,
                harmonic: false,
            },
            GuitarStringNote {
                string_index: 2,
                midi_note: 52,
                muted: false,
                harmonic: false,
            },
            GuitarStringNote {
                string_index: 3,
                midi_note: 55,
                muted: false,
                harmonic: false,
            },
            GuitarStringNote {
                string_index: 4,
                midi_note: 59,
                muted: false,
                harmonic: false,
            },
            GuitarStringNote {
                string_index: 5,
                midi_note: 64,
                muted: false,
                harmonic: false,
            },
        ],
        muted_strings: BTreeSet::new(),
        velocity_bias_by_string: BTreeMap::new(),
    }
}

#[test]
fn ppq_matches_workspace_timebase_constant() {
    assert_eq!(ppq(), 960);
}

#[test]
fn tuning_presets_return_expected_string_counts() {
    assert_eq!(
        default_tuning_pitches(GuitarTuningPreset::StandardSix).len(),
        6
    );
    assert_eq!(default_tuning_pitches(GuitarTuningPreset::DropD).len(), 6);
    assert_eq!(default_tuning_pitches(GuitarTuningPreset::OpenG).len(), 6);
    assert_eq!(default_tuning_pitches(GuitarTuningPreset::Dadgad).len(), 6);
    assert_eq!(
        default_tuning_pitches(GuitarTuningPreset::SevenStringStandard).len(),
        7
    );
}

#[test]
fn timing_curve_endpoints_and_monotonicity() {
    let shapes = [
        TimingCurveShape::Linear,
        TimingCurveShape::Accelerating,
        TimingCurveShape::Decelerating,
        TimingCurveShape::SCurve,
        TimingCurveShape::Exponential,
    ];
    for shape in shapes {
        let start = evaluate_timing_curve(0.0, shape, 1.8);
        let mid = evaluate_timing_curve(0.5, shape, 1.8);
        let end = evaluate_timing_curve(1.0, shape, 1.8);
        assert!(start.abs() < 1e-6);
        assert!((end - 1.0).abs() < 1e-6);
        assert!(mid >= start && mid <= end);
    }
}

#[test]
fn velocity_contour_stays_positive_and_ordered() {
    let c_start = evaluate_velocity_contour(0.0, VelocityContour::Crescendo);
    let c_end = evaluate_velocity_contour(1.0, VelocityContour::Crescendo);
    assert!(c_end > c_start);

    let d_start = evaluate_velocity_contour(0.0, VelocityContour::Decrescendo);
    let d_end = evaluate_velocity_contour(1.0, VelocityContour::Decrescendo);
    assert!(d_start > d_end);

    let p_edge = evaluate_velocity_contour(0.0, VelocityContour::PeakCenter);
    let p_mid = evaluate_velocity_contour(0.5, VelocityContour::PeakCenter);
    assert!(p_mid > p_edge);
}

#[test]
fn downstroke_and_upstroke_reverse_string_order() -> Result<(), StrumSpecError> {
    let voicing = sample_e_minor_voicing();
    let down_cfg = StrumSpreadConfig {
        direction: StrumDirection::Down,
        ordering_rule: StringOrderingRule::LowToHigh,
        ..StrumSpreadConfig::default()
    };
    let up_cfg = StrumSpreadConfig {
        direction: StrumDirection::Up,
        ordering_rule: StringOrderingRule::LowToHigh,
        ..StrumSpreadConfig::default()
    };
    let down_order = resolve_string_order(&voicing, &down_cfg, 0)?;
    let up_order = resolve_string_order(&voicing, &up_cfg, 0)?;
    assert_eq!(down_order, vec![0, 1, 2, 3, 4, 5]);
    assert_eq!(up_order, vec![5, 4, 3, 2, 1, 0]);
    Ok(())
}

#[test]
fn plan_strum_spread_applies_curve_and_crescendo() -> Result<(), StrumSpecError> {
    let voicing = sample_e_minor_voicing();
    let cfg = StrumSpreadConfig {
        direction: StrumDirection::Down,
        spread_ticks: 80,
        timing_curve: TimingCurveShape::Accelerating,
        timing_exponent: 2.0,
        velocity_contour: VelocityContour::Crescendo,
        min_velocity: 40,
        max_velocity: 120,
        base_velocity: 100,
        preserve_chord_end: true,
        ..StrumSpreadConfig::default()
    };
    let plan = plan_strum_spread(&voicing, &cfg, 960, 480, 0)?;
    assert_eq!(plan.events.len(), 6);
    assert_eq!(plan.total_spread_ticks, 80);
    assert_eq!(plan.events[0].start_tick, 960);
    assert_eq!(plan.events[5].start_tick, 1040);
    assert!(plan.events[5].velocity > plan.events[0].velocity);
    assert_eq!(plan.events[0].duration_ticks, 480);
    assert_eq!(plan.events[5].duration_ticks, 400);
    let summary = summarize_plan_zh(&plan);
    assert!(summary.contains("下扫"));
    assert!(summary.contains("960"));
    Ok(())
}

#[test]
fn determinism_with_splitmix64_jitter() -> Result<(), StrumSpecError> {
    let voicing = sample_e_minor_voicing();
    let cfg = StrumSpreadConfig {
        timing_jitter_ticks: 8,
        velocity_jitter: 7,
        seed: 424242,
        ..StrumSpreadConfig::default()
    };
    let first = plan_strum_spread(&voicing, &cfg, 0, 960, 3)?;
    let second = plan_strum_spread(&voicing, &cfg, 0, 960, 3)?;
    assert_eq!(first, second);
    Ok(())
}

#[test]
fn muted_stroke_and_velocity_bias_are_applied() -> Result<(), StrumSpecError> {
    let mut voicing = sample_e_minor_voicing();
    voicing.muted_strings.insert(2);
    voicing.velocity_bias_by_string.insert(0, 12);
    let cfg = StrumSpreadConfig {
        direction: StrumDirection::MutedDown,
        base_velocity: 100,
        min_velocity: 20,
        max_velocity: 120,
        muted_velocity_factor: 0.5,
        velocity_contour: VelocityContour::Flat,
        ..StrumSpreadConfig::default()
    };
    let plan = plan_strum_spread(&voicing, &cfg, 0, 240, 0)?;
    assert!(plan.events.iter().all(|e| e.muted));
    assert!(plan.events[0].velocity > plan.events[2].velocity);
    Ok(())
}

#[test]
fn alternate_pattern_toggles_down_and_up() -> Result<(), StrumSpecError> {
    let voicing = sample_e_minor_voicing();
    let cfg = StrumSpreadConfig {
        direction: StrumDirection::Alternate,
        spread_ticks: 40,
        ..StrumSpreadConfig::default()
    };
    let plans = plan_alternate_pattern(&voicing, &cfg, &[0, 480, 960, 1440], 360)?;
    assert_eq!(plans.len(), 4);
    assert_eq!(plans[0].direction, StrumDirection::Down);
    assert_eq!(plans[1].direction, StrumDirection::Up);
    assert_eq!(plans[2].direction, StrumDirection::Down);
    assert_eq!(plans[3].direction, StrumDirection::Up);
    assert_eq!(plans[0].effective_order, vec![0, 1, 2, 3, 4, 5]);
    assert_eq!(plans[1].effective_order, vec![5, 4, 3, 2, 1, 0]);
    Ok(())
}

#[test]
fn custom_order_validation_and_reversing() -> Result<(), StrumSpecError> {
    let voicing = sample_e_minor_voicing();
    let cfg = StrumSpreadConfig {
        direction: StrumDirection::Down,
        ordering_rule: StringOrderingRule::CustomOrder,
        custom_order: vec![0, 3, 1, 4, 2, 5],
        ..StrumSpreadConfig::default()
    };
    let order = resolve_string_order(&voicing, &cfg, 0)?;
    assert_eq!(order, vec![0, 3, 1, 4, 2, 5]);

    let bad_cfg = StrumSpreadConfig {
        ordering_rule: StringOrderingRule::CustomOrder,
        custom_order: vec![0, 1],
        ..StrumSpreadConfig::default()
    };
    let err = resolve_string_order(&voicing, &bad_cfg, 0);
    assert!(matches!(
        err,
        Err(StrumSpecError::CustomOrderMismatch {
            expected: 6,
            actual: 2
        })
    ));
    Ok(())
}

#[test]
fn curve_profile_sampling_and_error_messages_are_chinese() -> Result<(), StrumSpecError> {
    let cfg = StrumSpreadConfig::default();
    let profile = sample_curve_profile(&cfg, 5)?;
    assert_eq!(profile.len(), 5);
    assert!((profile[0].position_norm - 0.0).abs() < 1e-6);
    assert!((profile[4].position_norm - 1.0).abs() < 1e-6);

    let bad_voicing = ChordVoicing {
        name: String::from("Empty"),
        tuning: GuitarTuningPreset::StandardSix,
        string_count: 6,
        strings: Vec::new(),
        muted_strings: BTreeSet::new(),
        velocity_bias_by_string: BTreeMap::new(),
    };
    let err_msg = match validate_voicing(&bad_voicing) {
        Err(e) => e.to_string(),
        Ok(()) => String::new(),
    };
    assert!(err_msg.contains("和弦声部配置不能为空"));

    let bad_cfg = StrumSpreadConfig {
        spread_ticks: 999,
        ..StrumSpreadConfig::default()
    };
    let cfg_err_msg = match validate_config(&bad_cfg, 6) {
        Err(e) => e.to_string(),
        Ok(()) => String::new(),
    };
    assert!(cfg_err_msg.contains("扫弦总时差"));
    Ok(())
}

use super::{
    CrossfadeCurve, HysteresisMode, NormalizationPolicy, RoutingMode, VelocityLayer,
    VelocitySplitConfig, VelocitySplitError, VelocitySplitRouter,
};

fn build_three_layer_config() -> VelocitySplitConfig {
    let soft = VelocityLayer::new(1, "轻奏层", 1, 56)
        .with_crossfade(0, 16)
        .with_curve(CrossfadeCurve::EqualPower)
        .with_priority(1);
    let mid = VelocityLayer::new(2, "中奏层", 41, 96)
        .with_crossfade(16, 16)
        .with_curve(CrossfadeCurve::EqualPower)
        .with_priority(2);
    let hard = VelocityLayer::new(3, "强奏层", 81, 127)
        .with_crossfade(16, 0)
        .with_curve(CrossfadeCurve::EqualPower)
        .with_priority(3);
    VelocitySplitConfig::new(vec![soft, mid, hard])
        .with_normalization(NormalizationPolicy::EqualPowerRms)
        .with_hysteresis(HysteresisMode::BoundarySticky, 4)
        .with_debounce_confirm_steps(2)
}

#[test]
fn validate_rejects_empty_and_duplicate_and_bad_ranges() {
    let empty = VelocitySplitConfig::new(vec![]);
    assert_eq!(empty.validate(), Err(VelocitySplitError::EmptyLayers));

    let dup = VelocitySplitConfig::new(vec![
        VelocityLayer::new(7, "甲", 1, 64),
        VelocityLayer::new(7, "乙", 65, 127),
    ]);
    assert_eq!(
        dup.validate(),
        Err(VelocitySplitError::DuplicateLayerId { id: 7 })
    );

    let bad_range = VelocitySplitConfig::new(vec![VelocityLayer::new(1, "非法", 80, 40)]);
    assert_eq!(
        bad_range.validate(),
        Err(VelocitySplitError::InvalidVelocityRange {
            id: 1,
            low: 80,
            high: 40,
        })
    );

    let zero_low = VelocitySplitConfig::new(vec![VelocityLayer::new(2, "零下限", 0, 50)]);
    assert_eq!(
        zero_low.validate(),
        Err(VelocitySplitError::InvalidVelocityRange {
            id: 2,
            low: 0,
            high: 50,
        })
    );
}

#[test]
fn validate_rejects_crossfade_hysteresis_debounce_and_depth_limits() {
    let bad_fade = VelocitySplitConfig::new(vec![
        VelocityLayer::new(1, "渐变超宽", 1, 20).with_crossfade(12, 10),
    ]);
    assert_eq!(
        bad_fade.validate(),
        Err(VelocitySplitError::InvalidCrossfadeWidth {
            id: 1,
            low: 1,
            high: 20,
            fade_in: 12,
            fade_out: 10,
        })
    );

    let bad_hyst = VelocitySplitConfig::new(vec![VelocityLayer::new(1, "主层", 1, 127)])
        .with_hysteresis(HysteresisMode::PerLayer, 20);
    assert_eq!(
        bad_hyst.validate(),
        Err(VelocitySplitError::InvalidHysteresis {
            width: 20,
            limit: 16,
        })
    );

    let bad_debounce = VelocitySplitConfig::new(vec![VelocityLayer::new(1, "主层", 1, 127)])
        .with_debounce_confirm_steps(64);
    assert_eq!(
        bad_debounce.validate(),
        Err(VelocitySplitError::InvalidDebounceSteps {
            steps: 64,
            limit: 32,
        })
    );

    let too_deep = VelocitySplitConfig::new(vec![
        VelocityLayer::new(1, "一", 1, 127),
        VelocityLayer::new(2, "二", 1, 127),
        VelocityLayer::new(3, "三", 1, 127),
    ])
    .with_max_overlap_layers(2);
    assert_eq!(
        too_deep.validate(),
        Err(VelocitySplitError::OverlapTooDeep {
            velocity: 1,
            depth: 3,
            limit: 2,
        })
    );
}

#[test]
fn validate_rejects_bad_curve_gain_channel_transpose_and_disabled() {
    let bad_curve =
        VelocitySplitConfig::new(vec![VelocityLayer::new(1, "曲线", 1, 127).with_curve(
            CrossfadeCurve::Exponential {
                exponent_milli: 100,
            },
        )]);
    assert_eq!(
        bad_curve.validate(),
        Err(VelocitySplitError::InvalidCurveExponent {
            id: 1,
            exponent_milli: 100,
        })
    );

    let bad_gain = VelocitySplitConfig::new(vec![
        VelocityLayer::new(1, "增益", 1, 127).with_gain_trim_db_milli(15000),
    ]);
    assert_eq!(
        bad_gain.validate(),
        Err(VelocitySplitError::InvalidGainTrim {
            id: 1,
            gain_trim_db_milli: 15000,
        })
    );

    let bad_channel = VelocitySplitConfig::new(vec![
        VelocityLayer::new(1, "通道", 1, 127).with_channel_offset(16),
    ]);
    assert_eq!(
        bad_channel.validate(),
        Err(VelocitySplitError::InvalidChannelOffset {
            id: 1,
            channel_offset: 16,
        })
    );

    let bad_transpose = VelocitySplitConfig::new(vec![
        VelocityLayer::new(1, "移调", 1, 127).with_transpose_semitones(60),
    ]);
    assert_eq!(
        bad_transpose.validate(),
        Err(VelocitySplitError::InvalidTranspose {
            id: 1,
            transpose_semitones: 60,
        })
    );

    let all_disabled = VelocitySplitConfig::new(vec![
        VelocityLayer::new(1, "禁用", 1, 127).with_enabled(false),
    ]);
    assert_eq!(
        all_disabled.validate(),
        Err(VelocitySplitError::NoEnabledLayers)
    );
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let cases = [
        VelocitySplitError::EmptyLayers,
        VelocitySplitError::TooManyLayers {
            count: 33,
            limit: 32,
        },
        VelocitySplitError::DuplicateLayerId { id: 3 },
        VelocitySplitError::InvalidVelocityValue { velocity: 200 },
        VelocitySplitError::NoEnabledLayers,
    ];
    for err in cases {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|ch| ch > '\u{4e00}'));
    }
}

#[test]
fn crossfade_curves_are_monotonic_and_bounded() {
    let curves = [
        CrossfadeCurve::Linear,
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::SCurve,
        CrossfadeCurve::Exponential {
            exponent_milli: 2000,
        },
    ];
    for curve in curves {
        let mut prev_in = -1.0_f64;
        let mut prev_out = 2.0_f64;
        for step in 0..=10 {
            let t = f64::from(step) / 10.0;
            let v_in = curve.evaluate_in(t);
            let v_out = curve.evaluate_out(t);
            assert!((0.0..=1.0).contains(&v_in));
            assert!((0.0..=1.0).contains(&v_out));
            assert!(v_in + 1e-12 >= prev_in);
            assert!(v_out <= prev_out + 1e-12);
            prev_in = v_in;
            prev_out = v_out;
        }
        assert!(curve.evaluate_in(0.0) <= 1e-12);
        assert!((curve.evaluate_in(1.0) - 1.0).abs() <= 1e-12);
    }
}

#[test]
fn overlap_map_and_coverage_report_expected_ranges() {
    let config = build_three_layer_config();
    assert!(config.uncovered_velocities().is_empty());
    let overlaps = config.overlap_map();
    assert_eq!(overlaps.get(&41), Some(&vec![1, 2]));
    assert_eq!(overlaps.get(&56), Some(&vec![1, 2]));
    assert_eq!(overlaps.get(&81), Some(&vec![2, 3]));
    assert_eq!(overlaps.get(&96), Some(&vec![2, 3]));
    assert_eq!(overlaps.get(&40), None);
    assert_eq!(config.max_observed_overlap(), 2);
}

#[test]
fn stateless_evaluation_normalizes_sum_and_rms_and_note_off() -> Result<(), VelocitySplitError> {
    let rms_router = VelocitySplitRouter::new(build_three_layer_config())?;
    let note_off = rms_router.evaluate_stateless(0)?;
    assert!(note_off.is_note_off);
    assert!(note_off.weights.is_empty());
    assert_eq!(note_off.primary_layer_id, None);

    let overlap_eval = rms_router.evaluate_stateless(48)?;
    assert_eq!(overlap_eval.weights.len(), 2);
    assert!((overlap_eval.rms_energy - 1.0).abs() < 1e-9);

    let sum_config = build_three_layer_config().with_normalization(NormalizationPolicy::SumToOne);
    let sum_router = VelocitySplitRouter::new(sum_config)?;
    let sum_eval = sum_router.evaluate_stateless(48)?;
    assert_eq!(sum_eval.weights.len(), 2);
    assert!((sum_eval.total_normalized_weight - 1.0).abs() < 1e-9);

    let bad = sum_router.evaluate_stateless(128);
    assert_eq!(
        bad,
        Err(VelocitySplitError::InvalidVelocityValue { velocity: 128 })
    );
    Ok(())
}

#[test]
fn routing_mode_exclusive_returns_single_layer() -> Result<(), VelocitySplitError> {
    let config = VelocitySplitConfig::new(vec![
        VelocityLayer::new(10, "低", 1, 80)
            .with_crossfade(0, 20)
            .with_priority(1),
        VelocityLayer::new(20, "高", 61, 127)
            .with_crossfade(20, 0)
            .with_priority(5),
    ])
    .with_routing_mode(RoutingMode::ExclusivePriority)
    .with_hysteresis(HysteresisMode::Disabled, 0)
    .with_debounce_confirm_steps(0);
    let router = VelocitySplitRouter::new(config)?;
    let eval = router.evaluate_stateless(70)?;
    assert_eq!(eval.weights.len(), 1);
    assert_eq!(eval.primary_layer_id, Some(20));
    assert!((eval.weights[0].normalized_weight - 1.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn hysteresis_and_debounce_prevent_boundary_chatter() -> Result<(), VelocitySplitError> {
    let config = VelocitySplitConfig::new(vec![
        VelocityLayer::new(1, "软", 1, 64).with_priority(1),
        VelocityLayer::new(2, "硬", 65, 127).with_priority(2),
    ])
    .with_routing_mode(RoutingMode::ExclusiveHighest)
    .with_hysteresis(HysteresisMode::BoundarySticky, 5)
    .with_debounce_confirm_steps(2);
    let mut router = VelocitySplitRouter::new(config)?;

    let first = router.route_velocity(60)?;
    assert_eq!(first.primary_layer_id, Some(1));
    assert!(first.switched);

    let stuck_1 = router.route_velocity(67)?;
    assert_eq!(stuck_1.primary_layer_id, Some(1));
    assert!(!stuck_1.switched);

    let stuck_2 = router.route_velocity(69)?;
    assert_eq!(stuck_2.primary_layer_id, Some(1));
    assert!(!stuck_2.switched);

    let first_outside = router.route_velocity(70)?;
    assert_eq!(first_outside.primary_layer_id, Some(1));
    assert!(first_outside.debounce_suppressed);
    assert_eq!(router.pending_primary(), Some(2));
    assert_eq!(router.pending_streak(), 1);

    let second_outside = router.route_velocity(72)?;
    assert_eq!(second_outside.primary_layer_id, Some(2));
    assert!(second_outside.switched);
    assert_eq!(router.switch_count(), 2);
    assert_eq!(router.suppressed_count(), 1);
    assert_eq!(router.transition_counts().get(&(1, 2)), Some(&1));

    router.reset_state();
    assert_eq!(router.active_primary(), None);
    assert_eq!(router.switch_count(), 0);
    assert!(router.transition_counts().is_empty());
    Ok(())
}

#[test]
fn route_sequence_and_lookup_table_cover_all_midi_velocities() -> Result<(), VelocitySplitError> {
    let mut router = VelocitySplitRouter::new(build_three_layer_config())?;
    let seq = router.route_sequence(&[0, 20, 48, 70, 90, 120])?;
    assert_eq!(seq.len(), 6);
    assert!(seq[0].is_note_off);
    assert_eq!(seq[1].primary_layer_id, Some(1));
    assert_eq!(seq[5].primary_layer_id, Some(3));

    let table = router.build_lookup_table();
    assert_eq!(table[0], None);
    assert_eq!(table[1], Some(1));
    assert_eq!(table[70], Some(2));
    assert_eq!(table[127], Some(3));
    Ok(())
}

#[test]
fn gain_trim_and_layer_metadata_propagate() -> Result<(), VelocitySplitError> {
    let config = VelocitySplitConfig::new(vec![
        VelocityLayer::new(1, "主奏", 1, 127)
            .with_gain_trim_db_milli(6000)
            .with_channel_offset(3)
            .with_transpose_semitones(-12),
    ])
    .with_normalization(NormalizationPolicy::PeakClamp);
    let router = VelocitySplitRouter::new(config)?;
    let eval = router.evaluate_stateless(100)?;
    assert_eq!(eval.weights.len(), 1);
    let w = &eval.weights[0];
    assert_eq!(w.channel_offset, 3);
    assert_eq!(w.transpose_semitones, -12);
    assert!(w.effective_gain > 1.9 && w.effective_gain < 2.1);
    assert_eq!(w.scaled_velocity, 100);
    Ok(())
}

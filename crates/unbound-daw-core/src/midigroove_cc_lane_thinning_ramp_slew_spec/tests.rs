use super::{
    CcControlPoint, CcLaneKey, CcLaneRegistry, CcLaneSpec, CcLaneSpecError, CcResolution,
    SlewCurveMode, SlewLimitConfig, ThinningConfig, ThinningStrategy,
    compute_segment_slew_rate_per_beat, evaluate_cc_value_at_tick, limit_slew_and_smooth_cc_lane,
    quantize_cc_point_to_resolution, thin_cc_lane, validate_slew_config, validate_thinning_config,
};

fn key(ch: u8, cc: u8) -> CcLaneKey {
    match CcLaneKey::new(ch, cc) {
        Ok(k) => k,
        Err(_) => CcLaneKey {
            channel: 0,
            cc_number: 0,
        },
    }
}

fn lane_7bit(ch: u8, cc: u8, pairs: &[(u64, u16)]) -> Result<CcLaneSpec, CcLaneSpecError> {
    let k = CcLaneKey::new(ch, cc)?;
    let pts = pairs
        .iter()
        .map(|&(tick, value)| CcControlPoint { tick, value })
        .collect();
    CcLaneSpec::new(k, CcResolution::Bit7, pts)
}

#[test]
fn lane_key_and_point_validation_errors_are_chinese() {
    let err_ch = CcLaneKey::new(16, 1);
    assert_eq!(err_ch, Err(CcLaneSpecError::InvalidChannel { channel: 16 }));
    if let Err(e) = err_ch {
        assert!(e.to_string().contains("通道"));
    }

    let err_cc = CcLaneKey::new(0, 128);
    assert_eq!(
        err_cc,
        Err(CcLaneSpecError::InvalidCcNumber { cc_number: 128 })
    );
    if let Err(e) = err_cc {
        assert!(e.to_string().contains("CC"));
    }

    let err_val = CcControlPoint::new(0, 128, CcResolution::Bit7);
    assert_eq!(
        err_val,
        Err(CcLaneSpecError::ValueOutOfRange {
            value: 128,
            max: 127
        })
    );
    if let Err(e) = err_val {
        assert!(e.to_string().contains("越界"));
    }
}

#[test]
fn lane_rejects_empty_and_unsorted_ticks() {
    let empty = CcLaneSpec::new(key(0, 11), CcResolution::Bit7, Vec::new());
    assert_eq!(empty, Err(CcLaneSpecError::EmptyLane));

    let unsorted = lane_7bit(0, 11, &[(0, 10), (100, 40), (100, 50)]);
    assert_eq!(
        unsorted,
        Err(CcLaneSpecError::UnsortedTick {
            prev_tick: 100,
            tick: 100
        })
    );
}

#[test]
fn resolution_conversion_roundtrips_cleanly() {
    assert_eq!(
        quantize_cc_point_to_resolution(0, CcResolution::Bit7, CcResolution::Bit14),
        0
    );
    assert_eq!(
        quantize_cc_point_to_resolution(127, CcResolution::Bit7, CcResolution::Bit14),
        16383
    );
    assert_eq!(
        quantize_cc_point_to_resolution(16383, CcResolution::Bit14, CcResolution::Bit7),
        127
    );
    for v in 0..=127u16 {
        let hi = quantize_cc_point_to_resolution(v, CcResolution::Bit7, CcResolution::Bit14);
        let back = quantize_cc_point_to_resolution(hi, CcResolution::Bit14, CcResolution::Bit7);
        assert_eq!(back, v);
    }
}

#[test]
fn evaluate_interpolates_and_clamps_endpoints() {
    let pts = vec![
        CcControlPoint {
            tick: 100,
            value: 20,
        },
        CcControlPoint {
            tick: 200,
            value: 100,
        },
    ];
    assert_eq!(evaluate_cc_value_at_tick(&pts, 50), Some(20));
    assert_eq!(evaluate_cc_value_at_tick(&pts, 100), Some(20));
    assert_eq!(evaluate_cc_value_at_tick(&pts, 150), Some(60));
    assert_eq!(evaluate_cc_value_at_tick(&pts, 200), Some(100));
    assert_eq!(evaluate_cc_value_at_tick(&pts, 500), Some(100));
    assert_eq!(evaluate_cc_value_at_tick(&[], 0), None);
}

#[test]
fn thinning_rdp_removes_collinear_points_and_keeps_extrema() {
    let lane = lane_7bit(
        0,
        74,
        &[
            (0, 0),
            (100, 25),
            (200, 50),
            (300, 75),
            (400, 100),
            (500, 50),
            (600, 0),
        ],
    );
    let Ok(lane) = lane else {
        return;
    };
    let cfg = ThinningConfig {
        strategy: ThinningStrategy::RdpTolerance,
        value_tolerance: 1,
        min_tick_spacing: 10,
        preserve_endpoints: true,
        preserve_extrema: true,
    };
    let Ok(report) = thin_cc_lane(&lane, &cfg) else {
        return;
    };
    assert_eq!(report.original_count, 7);
    assert_eq!(report.retained_count, 3);
    assert_eq!(report.removed_count, 4);
    assert_eq!(report.max_error, 0);
    assert_eq!(report.points[0].tick, 0);
    assert_eq!(report.points[1].tick, 400);
    assert_eq!(report.points[2].tick, 600);
}

#[test]
fn thinning_min_tick_spacing_filters_dense_interior() {
    let lane = lane_7bit(
        1,
        1,
        &[
            (0, 10),
            (5, 12),
            (15, 15),
            (25, 20),
            (50, 35),
            (120, 60),
            (200, 80),
        ],
    );
    let Ok(lane) = lane else {
        return;
    };
    let cfg = ThinningConfig {
        strategy: ThinningStrategy::MinTickSpacing,
        value_tolerance: 0,
        min_tick_spacing: 40,
        preserve_endpoints: true,
        preserve_extrema: false,
    };
    let Ok(report) = thin_cc_lane(&lane, &cfg) else {
        return;
    };
    assert!(report.retained_count < report.original_count);
    assert_eq!(report.points.first().map(|p| p.tick), Some(0));
    assert_eq!(report.points.last().map(|p| p.tick), Some(200));
}

#[test]
fn slew_limit_symmetric_clamps_steep_jump() {
    let lane = lane_7bit(0, 11, &[(0, 0), (960, 127)]);
    let Ok(lane) = lane else {
        return;
    };
    let cfg = SlewLimitConfig {
        mode: SlewCurveMode::SymmetricSlew,
        max_rise_per_beat: 64,
        max_fall_per_beat: 64,
        step_ticks: 240,
        ppq: 960,
    };
    let Ok(report) = limit_slew_and_smooth_cc_lane(&lane, &cfg) else {
        return;
    };
    assert_eq!(report.output_count, 5);
    assert!(report.clamped_segments > 0);
    assert!(report.peak_rise_rate_per_beat <= 64);
    assert_eq!(report.points.last().map(|p| p.value), Some(64));
}

#[test]
fn slew_limit_asymmetric_allows_fast_rise_slow_fall() {
    let lane = lane_7bit(0, 7, &[(0, 0), (480, 120), (960, 0)]);
    let Ok(lane) = lane else {
        return;
    };
    let cfg = SlewLimitConfig {
        mode: SlewCurveMode::AttackReleaseAsymmetric,
        max_rise_per_beat: 240,
        max_fall_per_beat: 60,
        step_ticks: 240,
        ppq: 960,
    };
    let Ok(report) = limit_slew_and_smooth_cc_lane(&lane, &cfg) else {
        return;
    };
    assert_eq!(report.points[2].value, 120);
    assert_eq!(report.points[4].value, 90);
    assert!(report.peak_fall_rate_per_beat <= 60);
}

#[test]
fn slew_smoothstep_produces_s_curve_midpoint() {
    let lane = lane_7bit(0, 74, &[(0, 0), (960, 100)]);
    let Ok(lane) = lane else {
        return;
    };
    let cfg = SlewLimitConfig {
        mode: SlewCurveMode::SmoothStep,
        max_rise_per_beat: 200,
        max_fall_per_beat: 200,
        step_ticks: 240,
        ppq: 960,
    };
    let Ok(report) = limit_slew_and_smooth_cc_lane(&lane, &cfg) else {
        return;
    };
    assert_eq!(report.points[0].value, 0);
    assert_eq!(report.points[2].value, 50);
    assert!(report.points[1].value < 25);
    assert!(report.points[3].value > 75);
    assert_eq!(report.points[4].value, 100);
}

#[test]
fn validation_rejects_invalid_configs() {
    let bad_thin = ThinningConfig {
        strategy: ThinningStrategy::MinTickSpacing,
        value_tolerance: 0,
        min_tick_spacing: 0,
        preserve_endpoints: true,
        preserve_extrema: false,
    };
    assert_eq!(
        validate_thinning_config(&bad_thin, 127),
        Err(CcLaneSpecError::InvalidStepTicks { step_ticks: 0 })
    );

    let bad_tol = ThinningConfig {
        strategy: ThinningStrategy::RdpTolerance,
        value_tolerance: 200,
        min_tick_spacing: 10,
        preserve_endpoints: true,
        preserve_extrema: true,
    };
    assert_eq!(
        validate_thinning_config(&bad_tol, 127),
        Err(CcLaneSpecError::InvalidTolerance { tolerance: 200 })
    );

    let bad_slew = SlewLimitConfig {
        mode: SlewCurveMode::SymmetricSlew,
        max_rise_per_beat: 0,
        max_fall_per_beat: 32,
        step_ticks: 10,
        ppq: 960,
    };
    assert_eq!(
        validate_slew_config(&bad_slew),
        Err(CcLaneSpecError::InvalidSlewRate { rate: 0 })
    );

    let bad_ppq = SlewLimitConfig {
        mode: SlewCurveMode::Linear,
        max_rise_per_beat: 32,
        max_fall_per_beat: 32,
        step_ticks: 10,
        ppq: 0,
    };
    assert_eq!(
        validate_slew_config(&bad_ppq),
        Err(CcLaneSpecError::InvalidPpq { ppq: 0 })
    );
}

#[test]
fn segment_slew_rate_calculation_matches_beat_unit() {
    let a = CcControlPoint { tick: 0, value: 10 };
    let b = CcControlPoint {
        tick: 480,
        value: 50,
    };
    assert_eq!(
        compute_segment_slew_rate_per_beat(a, b, 960),
        Ok((true, 80))
    );
    let c = CcControlPoint {
        tick: 960,
        value: 20,
    };
    assert_eq!(
        compute_segment_slew_rate_per_beat(b, c, 960),
        Ok((false, 60))
    );
}

#[test]
fn registry_runs_pipeline_deterministically_in_btree_order() {
    let mut reg = CcLaneRegistry::new();
    let l1 = lane_7bit(2, 11, &[(0, 0), (480, 64), (960, 127)]);
    let l2 = lane_7bit(0, 1, &[(0, 127), (480, 64), (960, 0)]);
    let (Ok(l1), Ok(l2)) = (l1, l2) else {
        return;
    };
    assert_eq!(reg.register(l1.clone()), Ok(()));
    assert_eq!(
        reg.register(l1),
        Err(CcLaneSpecError::LaneAlreadyRegistered { key: key(2, 11) })
    );
    assert_eq!(reg.register(l2), Ok(()));
    assert_eq!(reg.len(), 2);
    assert!(!reg.is_empty());
    assert_eq!(reg.active_keys(), vec![key(0, 1), key(2, 11)]);

    let thin_cfg = ThinningConfig::default_for(CcResolution::Bit7);
    let slew_cfg = SlewLimitConfig {
        mode: SlewCurveMode::SymmetricSlew,
        max_rise_per_beat: 120,
        max_fall_per_beat: 120,
        step_ticks: 240,
        ppq: 960,
    };
    let res1 = reg.apply_pipeline_all(&thin_cfg, &slew_cfg);
    let res2 = reg.apply_pipeline_all(&thin_cfg, &slew_cfg);
    assert_eq!(res1, res2);
    assert!(res1.is_ok());

    assert!(reg.remove(key(0, 1)).is_ok());
    assert_eq!(
        reg.remove(key(0, 1)),
        Err(CcLaneSpecError::LaneNotFound { key: key(0, 1) })
    );
}

use super::*;

#[test]
fn time_grid_snap_supports_standard_and_triplet_divisions() {
    let cfg_16th = TimeSnapConfig {
        ppq: 960,
        unit: TimeGridUnit::Sixteenth,
        mode: TimeSnapMode::Nearest,
        ..TimeSnapConfig::default()
    };
    let r1 = snap_time_to_grid(250, &cfg_16th).ok();
    assert_eq!(r1.as_ref().map(|r| r.snapped_ticks), Some(240));
    assert_eq!(r1.as_ref().map(|r| r.grid_step_ticks), Some(240));
    assert_eq!(r1.as_ref().map(|r| r.delta_ticks), Some(-10));

    let cfg_trip = TimeSnapConfig {
        ppq: 960,
        unit: TimeGridUnit::EighthTriplet,
        mode: TimeSnapMode::Ceil,
        ..TimeSnapConfig::default()
    };
    let r2 = snap_time_to_grid(321, &cfg_trip).ok();
    assert_eq!(r2.as_ref().map(|r| r.snapped_ticks), Some(640));
    assert_eq!(r2.as_ref().map(|r| r.grid_index), Some(2));
}

#[test]
fn time_grid_snap_respects_swing_radius_and_magnet_strength() {
    let swing_cfg = TimeSnapConfig {
        ppq: 960,
        unit: TimeGridUnit::Sixteenth,
        mode: TimeSnapMode::Nearest,
        swing_percent: 66.0,
        ..TimeSnapConfig::default()
    };
    let res = snap_time_to_grid(260, &swing_cfg).ok();
    let expected = 240u64 + ((240.0 * ((66.0 - 50.0) / 50.0) * 0.5f64).round() as u64);
    assert_eq!(res.as_ref().map(|r| r.snapped_ticks), Some(expected));

    let radius_cfg = TimeSnapConfig {
        ppq: 960,
        unit: TimeGridUnit::Quarter,
        snap_radius_ticks: Some(30),
        ..TimeSnapConfig::default()
    };
    let outside = snap_time_to_grid(120, &radius_cfg).ok();
    assert_eq!(outside.as_ref().map(|r| r.was_snapped), Some(false));
    assert_eq!(outside.as_ref().map(|r| r.snapped_ticks), Some(120));

    let half_mag = TimeSnapConfig {
        ppq: 960,
        unit: TimeGridUnit::Quarter,
        magnet_strength: 0.5,
        ..TimeSnapConfig::default()
    };
    let pulled = snap_time_to_grid(100, &half_mag).ok();
    assert_eq!(pulled.as_ref().map(|r| r.snapped_ticks), Some(50));
}

#[test]
fn value_quant_handles_decibel_semitone_and_percent_detents() {
    let db_cfg = ValueQuantConfig::decibel_step(0.5);
    let unity = quantize_value_step(0.18, &db_cfg).ok();
    assert_eq!(unity.as_ref().map(|v| v.quantized_value), Some(0.0));
    assert_eq!(unity.as_ref().map(|v| v.hit_detent_anchor), Some(true));

    let db_val = quantize_value_step(-3.7, &db_cfg).ok();
    assert_eq!(db_val.as_ref().map(|v| v.quantized_value), Some(-3.5));

    let st_cfg = ValueQuantConfig::semitone_step(1.0);
    let octave = quantize_value_step(12.3, &st_cfg).ok();
    assert_eq!(octave.as_ref().map(|v| v.quantized_value), Some(12.0));
    assert_eq!(octave.as_ref().map(|v| v.hit_detent_anchor), Some(true));

    let pct_cfg = ValueQuantConfig::percent_step(5.0);
    let center = quantize_value_step(51.8, &pct_cfg).ok();
    assert_eq!(center.as_ref().map(|v| v.quantized_value), Some(50.0));
    assert_eq!(center.as_ref().map(|v| v.hit_detent_anchor), Some(true));
    assert_eq!(center.as_ref().map(|v| v.normalized_value), Some(0.5));
}

#[test]
fn value_quant_clamps_range_and_respects_rounding_modes() {
    let mut cfg = ValueQuantConfig::decibel_step(1.0);
    cfg.rounding = ValueRoundingMode::Floor;
    let floored = quantize_value_step(-2.1, &cfg).ok();
    assert_eq!(floored.as_ref().map(|v| v.quantized_value), Some(-3.0));

    let clamped = quantize_value_step(24.0, &cfg).ok();
    assert_eq!(clamped.as_ref().map(|v| v.quantized_value), Some(12.0));
}

#[test]
fn dual_axis_engine_resolves_collisions_and_skips_locked_points() {
    let engine = DualAxisSnapEngine::new(DualAxisConfig {
        time: TimeSnapConfig {
            ppq: 960,
            unit: TimeGridUnit::Quarter,
            ..TimeSnapConfig::default()
        },
        value: ValueQuantConfig::decibel_step(1.0),
        axis_lock: AxisLock::Both,
        collision_policy: CollisionPolicy::AverageValues,
    });
    assert!(engine.is_ok());
    let engine = match engine {
        Ok(value) => value,
        Err(_) => return,
    };

    let points = vec![
        AutomationPoint {
            id: 1,
            ticks: 950,
            value: -2.2,
            unit: ValueUnit::Decibel,
            shape: CurveShape::Linear,
            locked: false,
        },
        AutomationPoint {
            id: 2,
            ticks: 980,
            value: -5.8,
            unit: ValueUnit::Decibel,
            shape: CurveShape::Smooth,
            locked: false,
        },
        AutomationPoint {
            id: 3,
            ticks: 1234,
            value: -7.3,
            unit: ValueUnit::Decibel,
            shape: CurveShape::Hold,
            locked: true,
        },
    ];

    let report = engine.align_batch(&points);
    assert!(report.is_ok());
    let report = match report {
        Ok(value) => value,
        Err(_) => return,
    };

    assert_eq!(report.collisions_resolved, 1);
    assert_eq!(report.locked_skipped_count, 1);
    assert_eq!(report.points.len(), 2);
    assert_eq!(report.points[0].time_result.snapped_ticks, 960);
    assert_eq!(report.points[0].value_result.quantized_value, -4.0);
    assert_eq!(report.points[1].time_result.snapped_ticks, 1234);
    assert_eq!(report.points[1].value_result.quantized_value, -7.3);
    assert_ne!(report.digest_fnv1a64, 0);
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let bad_ppq = TimeSnapConfig {
        ppq: 0,
        ..TimeSnapConfig::default()
    };
    let err = snap_time_to_grid(100, &bad_ppq);
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("PPQ"));
        assert!(msg.contains("正整数"));
    }

    let bad_step = ValueQuantConfig::semitone_step(-1.0);
    let err2 = quantize_value_step(0.0, &bad_step);
    assert!(err2.is_err());
    if let Err(e) = err2 {
        let msg = e.to_string();
        assert!(msg.contains("量化步长"));
    }

    let engine = DualAxisSnapEngine::new(DualAxisConfig {
        time: TimeSnapConfig::default(),
        value: ValueQuantConfig::percent_step(1.0),
        axis_lock: AxisLock::Both,
        collision_policy: CollisionPolicy::KeepBoth,
    });
    if let Ok(eng) = engine {
        let mismatch = eng.snap_point(&AutomationPoint {
            id: 9,
            ticks: 0,
            value: 0.0,
            unit: ValueUnit::Decibel,
            shape: CurveShape::Linear,
            locked: false,
        });
        assert!(mismatch.is_err());
        if let Err(e) = mismatch {
            assert!(e.to_string().contains("单位不匹配"));
        }
    }
}

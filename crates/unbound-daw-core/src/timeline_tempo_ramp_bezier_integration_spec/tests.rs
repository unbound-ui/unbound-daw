use super::{
    BbtPosition, ContinuityWarningKind, TempoCurveKind, TempoMapConfig, TempoRampError,
    TempoRampMap, TempoSegment, TimeSignatureEvent, evaluate_curve_progress, evaluate_segment_bpm,
    validate_tempo_ramp_report,
};

fn default_ts() -> Vec<TimeSignatureEvent> {
    vec![TimeSignatureEvent {
        event_id: 1,
        start_tick: 0,
        numerator: 4,
        denominator: 4,
    }]
}

fn build_ok(
    config: TempoMapConfig,
    segments: Vec<TempoSegment>,
    ts: Vec<TimeSignatureEvent>,
) -> Result<TempoRampMap, String> {
    TempoRampMap::build(config, segments, ts).map_err(|e| e.message())
}

#[test]
fn step_curve_exact_duration_and_roundtrip() -> Result<(), String> {
    let config = TempoMapConfig::default();
    let segments = vec![TempoSegment {
        segment_id: 1,
        start_tick: 0,
        end_tick: 960 * 4,
        start_bpm: 120.0,
        end_bpm: 120.0,
        curve: TempoCurveKind::Step,
    }];
    let map = build_ok(config, segments, default_ts())?;
    let total = map.total_seconds();
    assert!((total - 2.0).abs() < 1e-12);
    assert_eq!(map.total_samples(), 96_000);

    let inv = map.seconds_to_tick_detailed(1.0).map_err(|e| e.message())?;
    assert!(inv.converged);
    assert_eq!(inv.tick, 960 * 2);
    assert!(inv.residual_secs <= config.time_tolerance_secs);
    Ok(())
}

#[test]
fn linear_ramp_matches_closed_form_log_integral() -> Result<(), String> {
    let config = TempoMapConfig::default();
    let segments = vec![TempoSegment {
        segment_id: 1,
        start_tick: 0,
        end_tick: 960 * 8,
        start_bpm: 60.0,
        end_bpm: 180.0,
        curve: TempoCurveKind::Linear,
    }];
    let map = build_ok(config, segments, default_ts())?;
    let closed_form = 60.0 * 8.0 * (180.0_f64 / 60.0_f64).ln() / 120.0;
    assert!((map.total_seconds() - closed_form).abs() < 1e-12);

    let inv = map
        .seconds_to_tick_detailed(closed_form * 0.5)
        .map_err(|e| e.message())?;
    assert!(inv.converged);
    let back = map.tick_to_seconds(inv.tick).map_err(|e| e.message())?;
    assert!((back - closed_form * 0.5).abs() < 1e-3);
    Ok(())
}

#[test]
fn cubic_bezier_accelerando_and_ritardando_inversion() -> Result<(), String> {
    let config = TempoMapConfig {
        integration_subdivisions: 128,
        ..TempoMapConfig::default()
    };
    let segments = vec![
        TempoSegment {
            segment_id: 1,
            start_tick: 0,
            end_tick: 960 * 4,
            start_bpm: 80.0,
            end_bpm: 160.0,
            curve: TempoCurveKind::CubicBezier {
                p1_x: 0.42,
                p1_y: 0.0,
                p2_x: 0.58,
                p2_y: 1.0,
            },
        },
        TempoSegment {
            segment_id: 2,
            start_tick: 960 * 4,
            end_tick: 960 * 8,
            start_bpm: 160.0,
            end_bpm: 90.0,
            curve: TempoCurveKind::CubicBezier {
                p1_x: 0.25,
                p1_y: 0.1,
                p2_x: 0.75,
                p2_y: 0.9,
            },
        },
    ];
    let map = build_ok(config, segments, default_ts())?;
    for tick in [0_u64, 480, 960, 2400, 3840, 4800, 6240, 7680] {
        let secs = map.tick_to_seconds(tick).map_err(|e| e.message())?;
        let inv = map
            .seconds_to_tick_detailed(secs)
            .map_err(|e| e.message())?;
        assert!(inv.converged);
        assert_eq!(inv.tick, tick);
        assert!(inv.residual_secs <= 1e-8);
    }
    Ok(())
}

#[test]
fn exponential_and_logarithmic_curves_bounded_and_monotonic() -> Result<(), String> {
    let exp_seg = TempoSegment {
        segment_id: 1,
        start_tick: 0,
        end_tick: 960 * 4,
        start_bpm: 100.0,
        end_bpm: 200.0,
        curve: TempoCurveKind::Exponential { shape: 3.0 },
    };
    let log_seg = TempoSegment {
        segment_id: 2,
        start_tick: 960 * 4,
        end_tick: 960 * 8,
        start_bpm: 200.0,
        end_bpm: 100.0,
        curve: TempoCurveKind::Logarithmic { shape: 5.0 },
    };

    let mut prev_exp = 0.0_f64;
    let mut prev_log = 999.0_f64;
    for i in 0..=20 {
        let u = i as f64 / 20.0;
        let b_exp = evaluate_segment_bpm(&exp_seg, u).map_err(|e| e.message())?;
        let b_log = evaluate_segment_bpm(&log_seg, u).map_err(|e| e.message())?;
        assert!(b_exp >= prev_exp);
        assert!(b_log <= prev_log);
        prev_exp = b_exp;
        prev_log = b_log;
    }

    assert!(evaluate_curve_progress(exp_seg.curve, 0.5) < 0.5);
    assert!(evaluate_curve_progress(log_seg.curve, 0.5) > 0.5);

    let map = build_ok(
        TempoMapConfig::default(),
        vec![exp_seg, log_seg],
        default_ts(),
    )?;
    let mid_secs = map.beat_to_seconds(4.0).map_err(|e| e.message())?;
    let mid_tick = map.seconds_to_tick(mid_secs).map_err(|e| e.message())?;
    assert_eq!(mid_tick, 960 * 4);
    Ok(())
}

#[test]
fn continuity_report_detects_bpm_jump_and_slope_discontinuity() -> Result<(), String> {
    let config = TempoMapConfig {
        bpm_jump_warning_threshold: 10.0,
        slope_diff_warning_threshold: 1.0,
        ..TempoMapConfig::default()
    };
    let segments = vec![
        TempoSegment {
            segment_id: 1,
            start_tick: 0,
            end_tick: 960 * 4,
            start_bpm: 120.0,
            end_bpm: 140.0,
            curve: TempoCurveKind::Linear,
        },
        TempoSegment {
            segment_id: 2,
            start_tick: 960 * 4,
            end_tick: 960 * 8,
            start_bpm: 140.0,
            end_bpm: 100.0,
            curve: TempoCurveKind::Linear,
        },
        TempoSegment {
            segment_id: 3,
            start_tick: 960 * 8,
            end_tick: 960 * 12,
            start_bpm: 160.0,
            end_bpm: 160.0,
            curve: TempoCurveKind::Step,
        },
    ];
    let map = build_ok(config, segments, default_ts())?;
    let report = map.validation_report();
    assert!(report.is_valid);
    assert_eq!(report.segment_count, 3);
    assert_eq!(report.bpm_jump_count, 1);
    assert_eq!(report.slope_discontinuity_count, 1);
    assert_eq!(report.warnings.len(), 2);
    assert_eq!(
        report.warnings[0].kind,
        ContinuityWarningKind::SlopeDiscontinuity
    );
    assert_eq!(report.warnings[1].kind, ContinuityWarningKind::BpmJump);
    assert_eq!(report.unique_curve_tags.len(), 2);
    assert_eq!(report.segment_summaries.len(), 3);
    Ok(())
}

#[test]
fn bbt_roundtrip_across_time_signature_changes() -> Result<(), String> {
    let config = TempoMapConfig::default();
    let segments = vec![TempoSegment {
        segment_id: 1,
        start_tick: 0,
        end_tick: 960 * 16,
        start_bpm: 90.0,
        end_bpm: 150.0,
        curve: TempoCurveKind::CubicBezier {
            p1_x: 0.3,
            p1_y: 0.2,
            p2_x: 0.7,
            p2_y: 0.8,
        },
    }];
    let ts = vec![
        TimeSignatureEvent {
            event_id: 1,
            start_tick: 0,
            numerator: 4,
            denominator: 4,
        },
        TimeSignatureEvent {
            event_id: 2,
            start_tick: 960 * 8,
            numerator: 3,
            denominator: 4,
        },
        TimeSignatureEvent {
            event_id: 3,
            start_tick: 960 * 14,
            numerator: 4,
            denominator: 8,
        },
    ];
    let map = build_ok(config, segments, ts)?;
    let bar3 = map.tick_to_bbt(960 * 8).map_err(|e| e.message())?;
    assert_eq!(
        bar3,
        BbtPosition {
            bar: 3,
            beat: 1,
            tick: 0
        }
    );
    let bar5 = map.tick_to_bbt(960 * 14).map_err(|e| e.message())?;
    assert_eq!(
        bar5,
        BbtPosition {
            bar: 5,
            beat: 1,
            tick: 0
        }
    );

    for tick in [0_u64, 1, 959, 960, 4000, 7680, 9000, 13440, 14000, 15359] {
        let bbt = map.tick_to_bbt(tick).map_err(|e| e.message())?;
        let back = map.bbt_to_tick(bbt).map_err(|e| e.message())?;
        assert_eq!(back, tick);
    }

    let secs = map.bbt_to_seconds(bar3).map_err(|e| e.message())?;
    let bbt_from_secs = map.seconds_to_bbt(secs).map_err(|e| e.message())?;
    assert_eq!(bbt_from_secs, bar3);

    let sample = map.bbt_to_sample(bar5).map_err(|e| e.message())?;
    let bbt_from_sample = map.sample_to_bbt(sample).map_err(|e| e.message())?;
    assert_eq!(bbt_from_sample, bar5);
    Ok(())
}

#[test]
fn resample_alignment_and_grid_generation() -> Result<(), String> {
    let config = TempoMapConfig {
        sample_rate: 48_000,
        ..TempoMapConfig::default()
    };
    let segments = vec![TempoSegment {
        segment_id: 1,
        start_tick: 0,
        end_tick: 960 * 4,
        start_bpm: 120.0,
        end_bpm: 180.0,
        curve: TempoCurveKind::Linear,
    }];
    let map = build_ok(config, segments, default_ts())?;
    let align = map
        .align_tick_to_sample_grid(960)
        .map_err(|e| e.message())?;
    assert!(align.error_secs.abs() <= 0.5 / 48_000.0 + 1e-12);

    let grid = map
        .build_resampled_tempo_grid(0, 960 * 2, 12_000)
        .map_err(|e| e.message())?;
    assert!(grid.len() >= 3);
    for w in grid.windows(2) {
        assert!(w[1].sample > w[0].sample);
        assert!(w[1].time_secs >= w[0].time_secs);
        assert!(w[1].tick >= w[0].tick);
        assert!(w[1].bpm >= w[0].bpm);
    }
    Ok(())
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() {
    let config = TempoMapConfig::default();

    let bad_bpm = vec![TempoSegment {
        segment_id: 1,
        start_tick: 0,
        end_tick: 960,
        start_bpm: 19.5,
        end_bpm: 120.0,
        curve: TempoCurveKind::Linear,
    }];
    let r1 = validate_tempo_ramp_report(config, bad_bpm, default_ts());
    assert!(!r1.is_valid);
    assert!(matches!(r1.errors[0], TempoRampError::BpmOutOfRange { .. }));
    assert!(r1.errors[0].message().contains("速度值"));

    let bad_bezier = vec![TempoSegment {
        segment_id: 1,
        start_tick: 0,
        end_tick: 960,
        start_bpm: 100.0,
        end_bpm: 140.0,
        curve: TempoCurveKind::CubicBezier {
            p1_x: 1.2,
            p1_y: 0.5,
            p2_x: 0.5,
            p2_y: 0.5,
        },
    }];
    let r2 = validate_tempo_ramp_report(config, bad_bezier, default_ts());
    assert!(!r2.is_valid);
    assert!(matches!(
        r2.errors[0],
        TempoRampError::InvalidCurveParameter { .. }
    ));
    assert!(r2.errors[0].message().contains("贝塞尔"));

    let gap_segments = vec![
        TempoSegment {
            segment_id: 1,
            start_tick: 0,
            end_tick: 960,
            start_bpm: 120.0,
            end_bpm: 120.0,
            curve: TempoCurveKind::Step,
        },
        TempoSegment {
            segment_id: 2,
            start_tick: 1200,
            end_tick: 1920,
            start_bpm: 120.0,
            end_bpm: 120.0,
            curve: TempoCurveKind::Step,
        },
    ];
    let r3 = validate_tempo_ramp_report(config, gap_segments, default_ts());
    assert!(!r3.is_valid);
    assert!(matches!(
        r3.errors[0],
        TempoRampError::NonContiguousSegments { .. }
    ));
    assert!(r3.errors[0].message().contains("不连续"));

    let bad_ts = vec![TimeSignatureEvent {
        event_id: 1,
        start_tick: 0,
        numerator: 4,
        denominator: 3,
    }];
    let ok_seg = vec![TempoSegment {
        segment_id: 1,
        start_tick: 0,
        end_tick: 960,
        start_bpm: 120.0,
        end_bpm: 120.0,
        curve: TempoCurveKind::Step,
    }];
    let r4 = validate_tempo_ramp_report(config, ok_seg, bad_ts);
    assert!(!r4.is_valid);
    assert!(matches!(
        r4.errors[0],
        TempoRampError::InvalidTimeSignature { .. }
    ));
    assert!(r4.errors[0].message().contains("拍号事件"));
}

#[test]
fn bbt_validation_and_bpm_upper_bound() {
    let config = TempoMapConfig::default();
    let over_bpm = vec![TempoSegment {
        segment_id: 1,
        start_tick: 0,
        end_tick: 960,
        start_bpm: 120.0,
        end_bpm: 999.5,
        curve: TempoCurveKind::Linear,
    }];
    assert!(TempoRampMap::build(config, over_bpm, default_ts()).is_err());

    let ok_seg = vec![TempoSegment {
        segment_id: 1,
        start_tick: 0,
        end_tick: 960 * 4,
        start_bpm: 120.0,
        end_bpm: 120.0,
        curve: TempoCurveKind::Step,
    }];
    if let Ok(map) = TempoRampMap::build(config, ok_seg, default_ts()) {
        let err = map.bbt_to_tick(BbtPosition {
            bar: 1,
            beat: 5,
            tick: 0,
        });
        assert!(matches!(
            err,
            Err(TempoRampError::InvalidBbtPosition { .. })
        ));
        let s_err = map.sample_to_tick(map.total_samples() + 10);
        assert!(matches!(
            s_err,
            Err(TempoRampError::SampleOutOfRange { .. })
        ));
    }
}

use super::*;

#[test]
fn test_constants_and_resolution_scaling() {
    assert_eq!(default_ppq(), 960);
    assert_eq!(max_events_per_lane(), 8_192);
    assert_eq!(baked_lut_points(), 64);
    assert_eq!(CcResolution::Bit7.max_value(), 127);
    assert_eq!(CcResolution::Bit14.max_value(), 16_383);

    assert_eq!(
        CcResolution::Bit7.scale_value_to(0, CcResolution::Bit14),
        Ok(0)
    );
    assert_eq!(
        CcResolution::Bit7.scale_value_to(127, CcResolution::Bit14),
        Ok(16_383)
    );
    assert_eq!(
        CcResolution::Bit14.scale_value_to(16_383, CcResolution::Bit7),
        Ok(127)
    );
    assert_eq!(
        CcResolution::Bit7.validate_value(128),
        Err(CcLaneError::ValueOutOfRange {
            value: 128,
            max: 127
        })
    );
}

#[test]
fn test_curve_shape_evaluation_and_validation() {
    let shapes = [
        CcCurveShape::Linear,
        CcCurveShape::Step,
        CcCurveShape::Exponential { tension_milli: 500 },
        CcCurveShape::Exponential {
            tension_milli: -500,
        },
        CcCurveShape::Logarithmic { tension_milli: 600 },
        CcCurveShape::Logarithmic {
            tension_milli: -600,
        },
        CcCurveShape::SCurve { tension_milli: 400 },
        CcCurveShape::SCurve {
            tension_milli: -400,
        },
        CcCurveShape::Sine,
        CcCurveShape::Cosine,
    ];
    for shape in shapes {
        assert_eq!(evaluate_curve_unit(shape, 0.0), Ok(0.0));
        assert_eq!(evaluate_curve_unit(shape, 1.0), Ok(1.0));
        let mid = evaluate_curve_unit(shape, 0.5);
        assert!(mid.is_ok());
        if let Ok(v) = mid {
            assert!((0.0..=1.0).contains(&v));
        }
    }

    assert_eq!(evaluate_curve_unit(CcCurveShape::Step, 0.9), Ok(0.0));
    assert_eq!(evaluate_curve_unit(CcCurveShape::Linear, 0.5), Ok(0.5));
    assert_eq!(
        evaluate_curve_unit(
            CcCurveShape::Exponential {
                tension_milli: 1200
            },
            0.5
        ),
        Err(CcLaneError::InvalidTension(1200))
    );
    assert_eq!(
        evaluate_curve_unit(CcCurveShape::Linear, f64::NAN),
        Err(CcLaneError::InvalidUnitPosition)
    );
}

#[test]
fn test_draw_ramp_linear_and_dedup() {
    let spec = CcRampSpec {
        start_tick: 0,
        end_tick: 960,
        start_value: 0,
        end_value: 127,
        shape: CcCurveShape::Linear,
        step_ticks: 120,
        resolution: CcResolution::Bit7,
        include_end: true,
        deduplicate_values: true,
    };
    let events = match draw_ramp(&spec) {
        Ok(list) => list,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(!events.is_empty());
    assert_eq!(events[0], CcEvent::new(0, 0));
    assert_eq!(events[events.len() - 1], CcEvent::new(960, 127));
    for pair in events.windows(2) {
        assert!(pair[0].tick < pair[1].tick);
        assert!(pair[0].value <= pair[1].value);
    }
}

#[test]
fn test_draw_ramp_invalid_inputs() {
    let bad_step = CcRampSpec {
        start_tick: 0,
        end_tick: 480,
        start_value: 0,
        end_value: 100,
        shape: CcCurveShape::Linear,
        step_ticks: 0,
        resolution: CcResolution::Bit7,
        include_end: true,
        deduplicate_values: false,
    };
    assert_eq!(draw_ramp(&bad_step), Err(CcLaneError::InvalidStepTicks(0)));

    let bad_range = CcRampSpec {
        start_tick: 960,
        end_tick: 480,
        step_ticks: 60,
        ..bad_step
    };
    assert_eq!(
        draw_ramp(&bad_range),
        Err(CcLaneError::InvalidTickRange {
            start_tick: 960,
            end_tick: 480
        })
    );
}

#[test]
fn test_thin_events_rdp_removes_collinear_points() {
    let mut events = Vec::new();
    for i in 0..=16u64 {
        events.push(CcEvent::new(i * 60, (i * 4) as u16));
    }
    let config = CcThinningConfig {
        mode: ThinningMode::RamerDouglasPeucker,
        value_tolerance: 1,
        min_tick_spacing: 0,
        preserve_endpoints: true,
        preserve_extremes: false,
        preserve_pinned: true,
        max_output_events: None,
    };
    let (kept, stats) = match thin_events(&events, CcResolution::Bit7, &config) {
        Ok(res) => res,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[0], events[0]);
    assert_eq!(kept[1], events[events.len() - 1]);
    assert_eq!(stats.input_count, 17);
    assert_eq!(stats.output_count, 2);
    assert_eq!(stats.removed_count, 15);
    assert_eq!(stats.max_error, 0);
}

#[test]
fn test_thin_events_preserves_pinned_and_extremes() {
    let events = vec![
        CcEvent::new(0, 10),
        CcEvent::new(60, 12),
        CcEvent::pinned(120, 14),
        CcEvent::new(180, 100),
        CcEvent::new(240, 20),
        CcEvent::new(300, 10),
    ];
    let config = CcThinningConfig {
        mode: ThinningMode::Deadband,
        value_tolerance: 20,
        min_tick_spacing: 0,
        preserve_endpoints: true,
        preserve_extremes: true,
        preserve_pinned: true,
        max_output_events: None,
    };
    let (kept, _) = match thin_events(&events, CcResolution::Bit7, &config) {
        Ok(res) => res,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(kept.iter().any(|e| e.tick == 120 && e.pinned));
    assert!(kept.iter().any(|e| e.tick == 180 && e.value == 100));
}

#[test]
fn test_thin_events_hybrid_and_limit() {
    let mut events = Vec::new();
    for i in 0..40u64 {
        let wave = ((i as f64) * 0.4).sin() * 50.0 + 64.0;
        events.push(CcEvent::new(i * 30, wave.round() as u16));
    }
    let config = CcThinningConfig {
        mode: ThinningMode::Hybrid,
        value_tolerance: 2,
        min_tick_spacing: 30,
        preserve_endpoints: true,
        preserve_extremes: true,
        preserve_pinned: true,
        max_output_events: Some(8),
    };
    let (kept, stats) = match thin_events(&events, CcResolution::Bit7, &config) {
        Ok(res) => res,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(kept.len() <= 8);
    assert_eq!(kept[0].tick, 0);
    assert_eq!(kept[kept.len() - 1].tick, 39 * 30);
    assert_eq!(stats.input_count, 40);
    assert_eq!(stats.output_count, kept.len());
}

#[test]
fn test_thin_events_min_tick_spacing() {
    let events = vec![
        CcEvent::new(0, 10),
        CcEvent::new(10, 40),
        CcEvent::new(20, 70),
        CcEvent::new(60, 90),
        CcEvent::new(120, 110),
    ];
    let config = CcThinningConfig {
        mode: ThinningMode::MinTickSpacing,
        value_tolerance: 0,
        min_tick_spacing: 50,
        preserve_endpoints: true,
        preserve_extremes: false,
        preserve_pinned: true,
        max_output_events: None,
    };
    let (kept, _) = match thin_events(&events, CcResolution::Bit7, &config) {
        Ok(res) => res,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(kept.len(), 3);
    assert_eq!(kept[0].tick, 0);
    assert_eq!(kept[1].tick, 60);
    assert_eq!(kept[2].tick, 120);
}

#[test]
fn test_draw_freehand_stroke_collapses_same_tick() {
    let points = vec![
        CcPoint {
            tick: 120,
            value: 40,
        },
        CcPoint { tick: 0, value: 10 },
        CcPoint {
            tick: 120,
            value: 80,
        },
        CcPoint {
            tick: 240,
            value: 100,
        },
    ];
    let config = CcThinningConfig {
        mode: ThinningMode::Deadband,
        value_tolerance: 0,
        ..CcThinningConfig::default()
    };
    let (kept, _) = match draw_freehand_stroke(&points, CcResolution::Bit7, &config) {
        Ok(res) => res,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(kept.len(), 3);
    assert_eq!(kept[1], CcEvent::new(120, 80));
}

#[test]
fn test_smooth_events_and_slew_limit() {
    let events = vec![
        CcEvent::new(0, 0),
        CcEvent::new(120, 120),
        CcEvent::new(240, 0),
        CcEvent::new(360, 120),
        CcEvent::new(480, 0),
    ];
    let config = CcSmoothConfig {
        window_radius: 1,
        passes: 2,
        max_slew_per_step: Some(25),
        preserve_endpoints: true,
    };
    let smoothed = match smooth_events(&events, CcResolution::Bit7, &config) {
        Ok(list) => list,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(smoothed[0].value, 0);
    assert_eq!(smoothed[smoothed.len() - 1].value, 0);
    for pair in smoothed[..smoothed.len() - 1].windows(2) {
        assert!(pair[0].value.abs_diff(pair[1].value) <= 25);
    }

    assert_eq!(
        smooth_events(
            &events,
            CcResolution::Bit7,
            &CcSmoothConfig {
                window_radius: 0,
                ..config
            }
        ),
        Err(CcLaneError::InvalidSmoothWindow(0))
    );
}

#[test]
fn test_interpolate_and_resample_lane_grid() {
    let events = vec![CcEvent::new(0, 0), CcEvent::new(960, 100)];
    assert_eq!(
        interpolate_value_at(&events, 480, CcCurveShape::Linear, CcResolution::Bit7),
        Ok(Some(50))
    );
    assert_eq!(
        interpolate_value_at(&events, 480, CcCurveShape::Step, CcResolution::Bit7),
        Ok(Some(0))
    );

    let grid = match resample_lane_grid(
        &events,
        0,
        960,
        240,
        CcCurveShape::Linear,
        CcResolution::Bit7,
    ) {
        Ok(list) => list,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(grid.len(), 5);
    assert_eq!(grid[0].value, 0);
    assert_eq!(grid[2].value, 50);
    assert_eq!(grid[4].value, 100);
}

#[test]
fn test_lane_lifecycle_lut_and_diff() {
    let mut lane = match CcLane::new(0, 1, CcResolution::Bit7) {
        Ok(l) => l,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let spec = CcRampSpec {
        start_tick: 0,
        end_tick: 960,
        start_value: 0,
        end_value: 127,
        shape: CcCurveShape::Cosine,
        step_ticks: 60,
        resolution: CcResolution::Bit7,
        include_end: true,
        deduplicate_values: false,
    };
    let inserted = lane.apply_ramp(&spec);
    assert!(inserted.is_ok());
    let before = lane.clone();

    let lut = match lane.compile_lut(64, CcCurveShape::Linear) {
        Ok(l) => l,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(lut.active);
    assert_eq!(lut.sample_count(), 64);
    assert!((lut.sample_at_tick(0) - 0.0).abs() < 1e-3);
    assert!((lut.sample_at_tick(960) - 127.0).abs() < 1e-3);

    assert_eq!(lane.insert_or_replace(CcEvent::new(120, 99)), Ok(()));
    let diff = before.diff_against(&lane);
    assert_eq!(diff.modified, 1);
    assert_eq!(diff.first_changed_tick, Some(120));

    assert_eq!(lane.convert_resolution(CcResolution::Bit14), Ok(()));
    assert_eq!(lane.resolution, CcResolution::Bit14);
}

#[test]
fn test_lane_bank_operations_and_chinese_errors() {
    let mut bank = CcLaneBank::new();
    let mut mod_lane = match CcLane::new(0, 1, CcResolution::Bit7) {
        Ok(l) => l,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let mut expr_lane = match CcLane::new(0, 11, CcResolution::Bit7) {
        Ok(l) => l,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(mod_lane.insert_or_replace(CcEvent::new(0, 10)), Ok(()));
    assert_eq!(mod_lane.insert_or_replace(CcEvent::new(120, 12)), Ok(()));
    assert_eq!(mod_lane.insert_or_replace(CcEvent::new(240, 10)), Ok(()));
    assert_eq!(expr_lane.insert_or_replace(CcEvent::new(0, 100)), Ok(()));

    assert_eq!(bank.upsert_lane(mod_lane), Ok(()));
    assert_eq!(bank.upsert_lane(expr_lane), Ok(()));
    assert_eq!(bank.total_event_count(), 4);
    assert_eq!(bank.active_cc_numbers(0), vec![1, 11]);

    assert_eq!(bank.set_channel_muted(0, true), Ok(()));
    assert!(bank.is_channel_muted(0));
    assert!(bank.active_cc_numbers(0).is_empty());

    let thinned = bank.thin_all(&CcThinningConfig {
        mode: ThinningMode::Deadband,
        value_tolerance: 5,
        preserve_extremes: false,
        ..CcThinningConfig::default()
    });
    assert!(thinned.is_ok());

    let err = bank.remove_lane(1, 74);
    assert_eq!(
        err,
        Err(CcLaneError::LaneNotFound {
            channel: 1,
            cc_number: 74
        })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("未找到通道"));
    }
    assert_eq!(
        CcLane::new(16, 1, CcResolution::Bit7),
        Err(CcLaneError::InvalidChannel(16))
    );
}

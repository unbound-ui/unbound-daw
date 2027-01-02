use super::{
    BarBeatTick, FrameRoundingMode, GridDivision, Result, TempoCurveShape, TempoMap,
    TempoMapConfig, TempoMapError, TempoNode, TimeSignature, TimeSignatureMap,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn assert_approx(a: f64, b: f64, tol: f64) {
    assert!(
        approx_eq(a, b, tol),
        "numerical mismatch: left={a}, right={b}, diff={}, tol={tol}",
        (a - b).abs()
    );
}

#[test]
fn test_default_config_and_validation() -> Result<()> {
    let cfg = TempoMapConfig::default();
    cfg.validate()?;
    assert_approx(cfg.sample_rate_hz, 48_000.0, 1.0e-12);
    assert_eq!(cfg.ppq, 960);
    assert_approx(cfg.default_bpm, 120.0, 1.0e-12);

    let mut bad = cfg.clone();
    bad.sample_rate_hz = 0.0;
    assert!(matches!(
        bad.validate(),
        Err(TempoMapError::InvalidSampleRate { .. })
    ));

    let mut bad = cfg.clone();
    bad.sample_rate_hz = f64::NAN;
    assert!(matches!(
        bad.validate(),
        Err(TempoMapError::InvalidSampleRate { .. })
    ));

    let mut bad = cfg.clone();
    bad.ppq = 0;
    assert!(matches!(
        bad.validate(),
        Err(TempoMapError::InvalidPpq { value: 0 })
    ));

    let mut bad = cfg.clone();
    bad.min_bpm = 150.0;
    bad.max_bpm = 100.0;
    assert!(matches!(
        bad.validate(),
        Err(TempoMapError::InvalidBpmBounds { .. })
    ));

    let mut bad = cfg.clone();
    bad.epsilon_seconds = -1.0e-6;
    assert!(matches!(
        bad.validate(),
        Err(TempoMapError::InvalidTolerance { .. })
    ));

    let mut bad = cfg.clone();
    bad.max_newton_iterations = 0;
    assert!(matches!(
        bad.validate(),
        Err(TempoMapError::InvalidIterationLimit { .. })
    ));

    let mut bad = cfg;
    bad.default_bpm = 5000.0;
    assert!(matches!(
        bad.validate(),
        Err(TempoMapError::InvalidBpm { .. })
    ));
    Ok(())
}

#[test]
fn test_error_messages_are_chinese() {
    let err = TempoMapError::InvalidSampleRate { value: -1.0 };
    assert!(err.to_string().contains("采样率无效"));
    let err = TempoMapError::InvalidTimeSignature {
        numerator: 4,
        denominator: 3,
    };
    assert!(err.to_string().contains("拍号无效"));
    let err = TempoMapError::CannotRemoveOriginNode;
    assert!(err.to_string().contains("起始速度节点"));
    let err = TempoMapError::DuplicateNodeTick { tick: 960 };
    assert!(err.to_string().contains("重复插入"));
    let err = TempoMapError::PrecisionAuditFailed {
        max_error: 0.1,
        tolerance: 0.01,
    };
    assert!(err.to_string().contains("精度校验未通过"));
}

#[test]
fn test_constant_step_tempo_conversion() -> Result<()> {
    let map = TempoMap::from_bpm(48_000.0, 960, 120.0)?;
    assert_eq!(map.node_count(), 1);
    assert_eq!(map.segment_count(), 1);
    assert_approx(map.beat_to_seconds(0.0)?, 0.0, 1.0e-12);
    assert_approx(map.beat_to_seconds(2.0)?, 1.0, 1.0e-12);
    assert_approx(map.beat_to_seconds(8.0)?, 4.0, 1.0e-12);
    assert_approx(map.seconds_to_beat(1.0)?, 2.0, 1.0e-12);
    assert_approx(map.seconds_to_beat(4.5)?, 9.0, 1.0e-12);
    assert_eq!(map.beat_to_frame(2.0, FrameRoundingMode::Nearest)?, 48_000);
    assert_eq!(map.tick_to_frame(960, FrameRoundingMode::Nearest)?, 24_000);
    assert_eq!(map.frame_to_tick(24_000.0)?, 960);
    assert_approx(map.frame_to_beat(72_000.0)?, 3.0, 1.0e-12);
    Ok(())
}

#[test]
fn test_multi_step_tempo_changes() -> Result<()> {
    let mut map = TempoMap::from_bpm(44_100.0, 960, 120.0)?;
    map.add_node(960 * 4, 60.0, TempoCurveShape::Step)?;
    map.add_node(960 * 8, 240.0, TempoCurveShape::Step)?;
    assert_eq!(map.segment_count(), 3);
    assert_approx(map.beat_to_seconds(4.0)?, 2.0, 1.0e-12);
    assert_approx(map.beat_to_seconds(8.0)?, 6.0, 1.0e-12);
    assert_approx(map.beat_to_seconds(12.0)?, 7.0, 1.0e-12);
    assert_approx(map.seconds_to_beat(2.0)?, 4.0, 1.0e-12);
    assert_approx(map.seconds_to_beat(4.0)?, 6.0, 1.0e-12);
    assert_approx(map.seconds_to_beat(6.5)?, 10.0, 1.0e-12);
    assert_approx(map.bpm_at_beat(3.99)?, 120.0, 1.0e-12);
    assert_approx(map.bpm_at_beat(4.0)?, 60.0, 1.0e-12);
    assert_approx(map.bpm_at_beat(8.0)?, 240.0, 1.0e-12);
    assert!(map.verify_monotonicity());
    let (cont_ok, gap) = map.verify_continuity();
    assert!(cont_ok);
    assert!(gap <= 1.0e-12);
    Ok(())
}

#[test]
fn test_linear_ramp_analytical_integral_and_inverse() -> Result<()> {
    let mut map = TempoMap::from_bpm(48_000.0, 960, 100.0)?;
    map.update_node_curve(0, TempoCurveShape::Linear)?;
    map.add_node(960 * 4, 200.0, TempoCurveShape::Step)?;
    let expected_total = (60.0 * 4.0 / 100.0) * 2.0_f64.ln();
    assert_approx(map.beat_to_seconds(4.0)?, expected_total, 1.0e-12);
    assert_approx(map.bpm_at_beat(0.0)?, 100.0, 1.0e-12);
    assert_approx(map.bpm_at_beat(2.0)?, 150.0, 1.0e-12);
    assert_approx(map.bpm_at_beat(4.0)?, 200.0, 1.0e-12);
    for i in 0..=40 {
        let beat = (i as f64) * 0.1;
        let sec = map.beat_to_seconds(beat)?;
        let back = map.seconds_to_beat(sec)?;
        assert_approx(back, beat, 1.0e-11);
    }
    Ok(())
}

#[test]
fn test_linear_ramp_near_zero_slope_taylor_stability() -> Result<()> {
    let mut map = TempoMap::from_bpm(48_000.0, 960, 120.0)?;
    map.update_node_curve(0, TempoCurveShape::Linear)?;
    map.add_node(960 * 8, 120.000_01, TempoCurveShape::Step)?;
    let s = map.beat_to_seconds(8.0)?;
    assert_approx(s, 4.0, 1.0e-5);
    let back = map.seconds_to_beat(s)?;
    assert_approx(back, 8.0, 1.0e-10);
    let audit = map.run_full_precision_audit(16)?;
    assert!(audit.passed(1.0e-9, 1.0e-9));
    Ok(())
}

#[test]
fn test_geometric_exponential_ramp_analytical() -> Result<()> {
    let mut map = TempoMap::from_bpm(48_000.0, 960, 60.0)?;
    map.update_node_curve(0, TempoCurveShape::Exponential { curvature: 0.0 })?;
    map.add_node(960 * 4, 240.0, TempoCurveShape::Step)?;
    let r = (240.0_f64 / 60.0_f64).ln();
    let expected = (60.0 * 4.0 / (60.0 * r)) * (1.0 - (-r).exp());
    assert_approx(map.beat_to_seconds(4.0)?, expected, 1.0e-12);
    assert_approx(map.bpm_at_beat(2.0)?, 120.0, 1.0e-11);
    for i in 0..=40 {
        let beat = (i as f64) * 0.1;
        let sec = map.beat_to_seconds(beat)?;
        let back = map.seconds_to_beat(sec)?;
        assert_approx(back, beat, 1.0e-11);
    }
    Ok(())
}

#[test]
fn test_curved_exponential_ramps_positive_and_negative() -> Result<()> {
    let mut map = TempoMap::from_bpm(96_000.0, 960, 80.0)?;
    map.update_node_curve(0, TempoCurveShape::Exponential { curvature: 3.5 })?;
    map.add_node(
        960 * 4,
        180.0,
        TempoCurveShape::Exponential { curvature: -4.2 },
    )?;
    map.add_node(960 * 8, 90.0, TempoCurveShape::Linear)?;
    map.add_node(960 * 12, 132.0, TempoCurveShape::Step)?;
    let audit = map.run_full_precision_audit(24)?;
    assert!(audit.monotonic_ok);
    assert!(audit.continuity_ok);
    assert!(audit.binary_search_ok);
    assert!(audit.beat_seconds_round_trip.max_abs_error < 1.0e-9);
    for seg_rep in &audit.per_segment {
        assert!(seg_rep.binary_search_ok);
        assert!(seg_rep.analytical_vs_quadrature_error < 1.0e-9);
        assert!(seg_rep.max_round_trip_beat_error < 1.0e-9);
    }
    Ok(())
}

#[test]
fn test_invalid_curvature_rejected() -> Result<()> {
    let mut map = TempoMap::from_bpm(48_000.0, 960, 120.0)?;
    let res = map.add_node(
        960,
        140.0,
        TempoCurveShape::Exponential { curvature: 100.0 },
    );
    assert!(matches!(res, Err(TempoMapError::InvalidCurvature { .. })));
    let res = map.add_node(
        960,
        140.0,
        TempoCurveShape::Exponential {
            curvature: f64::NAN,
        },
    );
    assert!(matches!(res, Err(TempoMapError::InvalidCurvature { .. })));
    Ok(())
}

#[test]
fn test_node_crud_and_errors() -> Result<()> {
    let mut map = TempoMap::from_bpm(48_000.0, 960, 120.0)?;
    let node = TempoNode::new(10, 1920, 140.0, TempoCurveShape::Linear).with_label("副歌");
    map.insert_node(node)?;
    assert_eq!(map.node_count(), 2);
    assert!(matches!(
        map.insert_node(TempoNode::new(11, 1920, 150.0, TempoCurveShape::Step)),
        Err(TempoMapError::DuplicateNodeTick { tick: 1920 })
    ));
    assert!(matches!(
        map.insert_node(TempoNode::new(10, 3840, 150.0, TempoCurveShape::Step)),
        Err(TempoMapError::DuplicateNodeId { id: 10 })
    ));
    assert!(matches!(
        map.remove_node(0),
        Err(TempoMapError::CannotRemoveOriginNode)
    ));
    assert!(matches!(
        map.remove_node(9999),
        Err(TempoMapError::NodeNotFound { tick: 9999 })
    ));
    let id = map.upsert_node(1920, 150.0, TempoCurveShape::Step)?;
    assert_eq!(id, 10);
    assert_approx(map.bpm_at_tick(1920)?, 150.0, 1.0e-12);
    map.update_node_bpm(1920, 130.0)?;
    assert_approx(map.bpm_at_tick(1920)?, 130.0, 1.0e-12);
    let removed = map.remove_node(1920)?;
    assert_eq!(removed.id, 10);
    assert_eq!(map.node_count(), 1);
    Ok(())
}

#[test]
fn test_time_signature_map_bbt_round_trip() -> Result<()> {
    let mut ts = TimeSignatureMap::new(960, TimeSignature::new(4, 4)?)?;
    ts.insert(960 * 8, TimeSignature::new(3, 4)?)?;
    ts.insert(960 * 14, TimeSignature::new(6, 8)?)?;
    assert_eq!(ts.len(), 3);

    let bbt1 = ts.tick_to_bbt(0)?;
    assert_eq!((bbt1.bar, bbt1.beat, bbt1.tick), (1, 1, 0));
    let bbt2 = ts.tick_to_bbt(960 * 4)?;
    assert_eq!((bbt2.bar, bbt2.beat, bbt2.tick), (2, 1, 0));
    let bbt3 = ts.tick_to_bbt(960 * 8)?;
    assert_eq!((bbt3.bar, bbt3.beat, bbt3.tick), (3, 1, 0));
    assert_eq!(ts.bbt_to_tick(bbt3)?, 960 * 8);

    let bbt4 = ts.tick_to_bbt(960 * 11)?;
    assert_eq!((bbt4.bar, bbt4.beat, bbt4.tick), (4, 1, 0));
    let bbt5 = ts.tick_to_bbt(960 * 14)?;
    assert_eq!((bbt5.bar, bbt5.beat, bbt5.tick), (5, 1, 0));
    assert_eq!(ts.bar_length_ticks(5)?, 960 * 3);

    let bbt_mid = ts.tick_to_bbt(960 * 14 + 480 * 2 + 120)?;
    assert_eq!((bbt_mid.bar, bbt_mid.beat, bbt_mid.tick), (5, 3, 120));
    assert_eq!(ts.bbt_to_tick(bbt_mid)?, 960 * 14 + 480 * 2 + 120);
    assert_eq!(bbt_mid.format_display(), "5:3:120");

    assert!(matches!(
        ts.remove(0),
        Err(TempoMapError::CannotRemoveOriginTimeSignature)
    ));
    assert!(matches!(
        ts.bar_start_tick(0),
        Err(TempoMapError::InvalidBarIndex { bar: 0 })
    ));
    assert!(matches!(
        ts.bbt_to_tick(BarBeatTick::new(1, 0, 0)),
        Err(TempoMapError::InvalidBarBeatTick { .. })
    ));
    Ok(())
}

#[test]
fn test_time_signature_validation_and_quantize() -> Result<()> {
    assert!(TimeSignature::new(7, 8).is_ok());
    assert!(matches!(
        TimeSignature::new(0, 4),
        Err(TempoMapError::InvalidTimeSignature { .. })
    ));
    assert!(matches!(
        TimeSignature::new(4, 6),
        Err(TempoMapError::InvalidTimeSignature { .. })
    ));

    let ts = TimeSignatureMap::new(960, TimeSignature::new(4, 4)?)?;
    assert_eq!(
        ts.quantize_tick_to_grid(200, GridDivision::SixteenthNote)?,
        240
    );
    assert_eq!(
        ts.quantize_tick_to_grid(100, GridDivision::SixteenthNote)?,
        0
    );
    assert_eq!(ts.snap_tick_to_beat(800)?, 960);
    assert_eq!(ts.snap_tick_to_bar(2000)?, 3840);
    assert_eq!(
        GridDivision::TripletEighth.ticks(960, TimeSignature::default()),
        320
    );
    Ok(())
}

#[test]
fn test_frame_rounding_modes() -> Result<()> {
    assert_eq!(FrameRoundingMode::Nearest.apply(10.6)?, 11);
    assert_eq!(FrameRoundingMode::Floor.apply(10.9)?, 10);
    assert_eq!(FrameRoundingMode::Ceil.apply(10.1)?, 11);
    assert_eq!(FrameRoundingMode::Truncate.apply(-10.9)?, -10);
    assert!(matches!(
        FrameRoundingMode::Nearest.apply(f64::INFINITY),
        Err(TempoMapError::InvalidFramePosition { .. })
    ));
    Ok(())
}

#[test]
fn test_binary_search_alignment_many_nodes() -> Result<()> {
    let mut map = TempoMap::from_bpm(48_000.0, 960, 90.0)?;
    for i in 1..64 {
        let tick = i * 960 * 2;
        let bpm = 90.0 + ((i % 7) as f64) * 15.0;
        let curve = match i % 3 {
            0 => TempoCurveShape::Step,
            1 => TempoCurveShape::Linear,
            _ => TempoCurveShape::Exponential {
                curvature: if i % 2 == 0 { 1.5 } else { -1.5 },
            },
        };
        map.add_node(tick, bpm, curve)?;
    }
    assert_eq!(map.segment_count(), 64);
    assert!(map.verify_binary_search_boundary_alignment());
    assert!(map.verify_monotonicity());
    let (cont_ok, gap) = map.verify_continuity();
    assert!(cont_ok);
    assert!(gap < 1.0e-12);
    Ok(())
}

#[test]
fn test_negative_positions_when_enabled() -> Result<()> {
    let cfg = TempoMapConfig {
        allow_negative_positions: true,
        ..TempoMapConfig::default()
    };
    let map = TempoMap::new(cfg)?;
    assert_approx(map.beat_to_seconds(-2.0)?, -1.0, 1.0e-12);
    assert_approx(map.seconds_to_beat(-1.0)?, -2.0, 1.0e-12);
    assert_eq!(map.format_timecode_hms_ms(-1.25)?, "-00:00:01.250");

    let strict = TempoMap::from_bpm(48_000.0, 960, 120.0)?;
    assert!(matches!(
        strict.beat_to_seconds(-1.0),
        Err(TempoMapError::InvalidBeatPosition { .. })
    ));
    assert!(matches!(
        strict.seconds_to_beat(-1.0),
        Err(TempoMapError::InvalidSecondsPosition { .. })
    ));
    assert!(matches!(
        strict.frame_to_seconds(-10.0),
        Err(TempoMapError::InvalidFramePosition { .. })
    ));
    Ok(())
}

#[test]
fn test_transport_range_and_durations() -> Result<()> {
    let mut map = TempoMap::from_bpm(48_000.0, 960, 120.0)?;
    map.update_node_curve(0, TempoCurveShape::Linear)?;
    map.add_node(960 * 4, 180.0, TempoCurveShape::Step)?;
    let range = map.build_transport_range(0, 960 * 4, FrameRoundingMode::Nearest)?;
    assert_eq!(range.duration_ticks(), 960 * 4);
    assert_approx(range.duration_beats(), 4.0, 1.0e-12);
    assert_approx(
        range.duration_seconds(),
        map.duration_between_ticks_seconds(0, 960 * 4)?,
        1.0e-12,
    );
    assert_eq!(
        range.duration_frames(),
        map.duration_between_ticks_frames(0, 960 * 4, FrameRoundingMode::Nearest)?
    );
    assert!(matches!(
        map.build_transport_range(100, 50, FrameRoundingMode::Nearest),
        Err(TempoMapError::InvalidTickRange { .. })
    ));
    assert!(matches!(
        map.duration_between_beats_seconds(4.0, 2.0),
        Err(TempoMapError::InvalidBeatRange { .. })
    ));
    assert!(matches!(
        map.duration_between_frames_beats(100, 10),
        Err(TempoMapError::InvalidFrameRange { .. })
    ));
    Ok(())
}

#[test]
fn test_batch_conversion_and_grid_sampling() -> Result<()> {
    let map = TempoMap::from_bpm(48_000.0, 960, 120.0)?;
    let beats = [0.0, 1.0, 2.0, 4.0];
    let frames = map.convert_beats_to_frames_batch(&beats, FrameRoundingMode::Nearest)?;
    assert_eq!(frames, vec![0, 24_000, 48_000, 96_000]);
    let back = map.convert_frames_to_beats_batch(&frames)?;
    for (b, r) in beats.iter().zip(back.iter()) {
        assert_approx(*b, *r, 1.0e-12);
    }
    let markers = map.sample_beat_grid_in_frame_range(
        0,
        96_000,
        GridDivision::Beat,
        FrameRoundingMode::Nearest,
    )?;
    assert_eq!(markers.len(), 5);
    assert!(markers[0].is_bar_start);
    assert!(!markers[1].is_bar_start);
    assert!(markers[4].is_bar_start);
    Ok(())
}

#[test]
fn test_scale_shift_resample_and_diff() -> Result<()> {
    let mut base = TempoMap::from_bpm(48_000.0, 960, 100.0)?;
    base.add_node(960 * 4, 120.0, TempoCurveShape::Linear)?;
    let mut edited = base.clone();
    let scaled = edited.scale_tempo_region(0, 960 * 4, 1.5)?;
    assert_eq!(scaled, 2);
    assert_approx(edited.bpm_at_tick(0)?, 150.0, 1.0e-12);
    assert_approx(edited.bpm_at_tick(960 * 4)?, 180.0, 1.0e-12);

    let moved = edited.shift_tempo_nodes_after(0, 960 * 2)?;
    assert_eq!(moved, 1);
    assert!(edited.node_at_tick(960 * 6).is_some());

    let diff = base.diff(&edited);
    assert!(!diff.is_empty());
    assert_eq!(diff.added_node_ticks, vec![960 * 6]);
    assert_eq!(diff.removed_node_ticks, vec![960 * 4]);
    assert_eq!(diff.modified_node_ticks, vec![0]);

    let resampled = base.resample_to_sample_rate(96_000.0)?;
    assert_approx(
        resampled.beat_to_frame_f64(2.0)?,
        base.beat_to_frame_f64(2.0)? * 2.0,
        1.0e-9,
    );
    Ok(())
}

#[test]
fn test_stats_snapshot_and_timecode() -> Result<()> {
    let mut map = TempoMap::from_bpm(48_000.0, 960, 120.0)?;
    map.add_node(960 * 4, 150.0, TempoCurveShape::Linear)?;
    map.add_node(
        960 * 8,
        90.0,
        TempoCurveShape::Exponential { curvature: 2.0 },
    )?;
    let stats = map.stats();
    assert_eq!(stats.node_count, 3);
    assert_eq!(stats.segment_count, 3);
    assert_eq!(stats.step_segment_count, 1);
    assert_eq!(stats.linear_ramp_count, 1);
    assert_eq!(stats.exponential_ramp_count, 1);
    assert_approx(stats.min_bpm, 90.0, 1.0e-12);
    assert_approx(stats.max_bpm, 150.0, 1.0e-12);

    let snap = map.export_canonical_snapshot(FrameRoundingMode::Nearest)?;
    assert_eq!(snap.len(), 3);
    assert_eq!(snap[0].curve, "step");
    assert_eq!(snap[1].curve, "linear");
    assert_eq!(snap[2].curve, "exponential");
    assert_eq!(map.format_timecode_hms_ms(3_661.234)?, "01:01:01.234");
    Ok(())
}

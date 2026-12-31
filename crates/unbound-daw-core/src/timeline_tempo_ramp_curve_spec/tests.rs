use super::*;

fn simpson_integral(seg: &TempoRampSegment, steps: usize) -> Result<f64, TempoRampError> {
    let n = if steps.is_multiple_of(2) {
        steps
    } else {
        steps + 1
    };
    let h = seg.beat_len() / n as f64;
    let mut sum = 0.0;
    for i in 0..=n {
        let beat = seg.start_beat() + h * i as f64;
        let bpm = seg.tempo_at_beat(beat)?;
        let weight = if i == 0 || i == n {
            1.0
        } else if i.is_multiple_of(2) {
            2.0
        } else {
            4.0
        };
        sum += weight * (SECONDS_PER_MINUTE / bpm);
    }
    Ok(sum * h / 3.0)
}

#[test]
fn linear_ramp_accelerando_matches_closed_form_and_simpson() -> Result<(), TempoRampError> {
    let seg = TempoRampSegment::new(0.0, 8.0, 2.0, 60.0, 120.0, TempoRampCurve::Linear)?;
    let expected_dur = 8.0 * 2.0_f64.ln();
    assert!((seg.duration_sec() - expected_dur).abs() < 1e-12);
    assert!((seg.end_time_sec() - (2.0 + expected_dur)).abs() < 1e-12);

    let numerical = simpson_integral(&seg, 2000)?;
    assert!((seg.duration_sec() - numerical).abs() < 1e-10);

    let mid_bpm = seg.tempo_at_beat(4.0)?;
    assert!((mid_bpm - 90.0).abs() < 1e-12);

    for step in 0..=16 {
        let beat = step as f64 * 0.5;
        let sec = seg.beat_to_seconds(beat)?;
        let back = seg.seconds_to_beat(sec)?;
        assert!((back - beat).abs() < 1e-11);
    }
    Ok(())
}

#[test]
fn linear_ramp_ritardando_bidirectional_exactness() -> Result<(), TempoRampError> {
    let seg = TempoRampSegment::new(4.0, 12.0, 1.5, 160.0, 80.0, TempoRampCurve::Linear)?;
    let numerical = simpson_integral(&seg, 2000)?;
    assert!((seg.duration_sec() - numerical).abs() < 1e-10);

    let expected_dur = 8.0 * 2.0_f64.ln() * 60.0 / 80.0;
    assert!((seg.duration_sec() - expected_dur).abs() < 1e-12);

    for step in 0..=32 {
        let beat = 4.0 + step as f64 * 0.25;
        let sec = seg.beat_to_seconds(beat)?;
        let back = seg.seconds_to_beat(sec)?;
        assert!((back - beat).abs() < 1e-11);
        let bpm_by_beat = seg.tempo_at_beat(beat)?;
        let bpm_by_sec = seg.tempo_at_seconds(sec)?;
        assert!((bpm_by_beat - bpm_by_sec).abs() < 1e-10);
    }
    Ok(())
}

#[test]
fn logarithmic_ramp_accelerando_matches_closed_form_and_simpson() -> Result<(), TempoRampError> {
    let seg = TempoRampSegment::new(0.0, 8.0, 0.0, 60.0, 120.0, TempoRampCurve::Logarithmic)?;
    let expected_dur = 4.0 / 2.0_f64.ln();
    assert!((seg.duration_sec() - expected_dur).abs() < 1e-12);

    let numerical = simpson_integral(&seg, 2000)?;
    assert!((seg.duration_sec() - numerical).abs() < 1e-10);

    let mid_bpm = seg.tempo_at_beat(4.0)?;
    assert!((mid_bpm - (60.0_f64 * 120.0).sqrt()).abs() < 1e-11);

    for step in 0..=32 {
        let beat = step as f64 * 0.25;
        let sec = seg.beat_to_seconds(beat)?;
        let back = seg.seconds_to_beat(sec)?;
        assert!((back - beat).abs() < 1e-11);
    }
    Ok(())
}

#[test]
fn logarithmic_ramp_ritardando_bidirectional_exactness() -> Result<(), TempoRampError> {
    let seg = TempoRampSegment::new(16.0, 24.0, 10.0, 180.0, 90.0, TempoRampCurve::Logarithmic)?;
    let numerical = simpson_integral(&seg, 2000)?;
    assert!((seg.duration_sec() - numerical).abs() < 1e-10);

    for step in 0..=32 {
        let beat = 16.0 + step as f64 * 0.25;
        let sec = seg.beat_to_seconds(beat)?;
        let back = seg.seconds_to_beat(sec)?;
        assert!((back - beat).abs() < 1e-11);
    }
    Ok(())
}

#[test]
fn near_constant_and_exact_constant_ramps_are_stable() -> Result<(), TempoRampError> {
    for curve in [TempoRampCurve::Linear, TempoRampCurve::Logarithmic] {
        let exact = TempoRampSegment::new(0.0, 4.0, 0.0, 120.0, 120.0, curve)?;
        assert!((exact.duration_sec() - 2.0).abs() < 1e-12);
        assert!((exact.average_bpm() - 120.0).abs() < 1e-12);

        let tiny = TempoRampSegment::new(0.0, 4.0, 0.0, 120.0, 120.0 + 1e-8, curve)?;
        assert!((tiny.duration_sec() - 2.0).abs() < 1e-7);
        let mid_sec = tiny.beat_to_seconds(2.0)?;
        let back_beat = tiny.seconds_to_beat(mid_sec)?;
        assert!((back_beat - 2.0).abs() < 1e-11);
    }
    Ok(())
}

#[test]
fn split_at_beat_preserves_total_duration_and_continuity() -> Result<(), TempoRampError> {
    for curve in [TempoRampCurve::Linear, TempoRampCurve::Logarithmic] {
        let full = TempoRampSegment::new(0.0, 16.0, 3.0, 75.0, 150.0, curve)?;
        let (left, right) = full.split_at_beat(6.25)?;
        assert!((left.end_beat() - right.start_beat()).abs() < 1e-12);
        assert!((left.end_time_sec() - right.start_time_sec()).abs() < 1e-12);
        assert!((left.duration_sec() + right.duration_sec() - full.duration_sec()).abs() < 1e-11);
        assert!((left.end_bpm() - right.start_bpm()).abs() < 1e-12);
        let full_mid_time = full.beat_to_seconds(6.25)?;
        assert!((left.end_time_sec() - full_mid_time).abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn multi_segment_map_binary_search_and_tail_extrapolation() -> Result<(), TempoRampError> {
    let anchors = [
        TempoRampAnchor::new(0.0, 100.0, TempoRampCurve::Linear)?,
        TempoRampAnchor::new(8.0, 140.0, TempoRampCurve::Logarithmic)?,
        TempoRampAnchor::new(16.0, 90.0, TempoRampCurve::Linear)?,
        TempoRampAnchor::new(24.0, 120.0, TempoRampCurve::Linear)?,
    ];
    let map = TempoRampMap::from_anchors(1.0, &anchors)?;
    assert_eq!(map.segments().len(), 3);
    assert!((map.start_beat() - 0.0).abs() < 1e-12);
    assert!((map.end_beat() - 24.0).abs() < 1e-12);
    assert!((map.tail_bpm() - 120.0).abs() < 1e-12);
    map.validate_continuity()?;

    for step in 0..=120 {
        let beat = step as f64 * 0.25;
        let round_trip_err = map.round_trip_error_sec(beat)?;
        assert!(round_trip_err < 1e-11);
    }

    let end_t = map.end_time_sec();
    let tail_t = map.beat_to_seconds(28.0)?;
    assert!((tail_t - (end_t + 2.0)).abs() < 1e-12);
    let tail_b = map.seconds_to_beat(tail_t)?;
    assert!((tail_b - 28.0).abs() < 1e-11);

    let span = map.integrate_beats_duration(4.0, 20.0)?;
    let direct = map.beat_to_seconds(20.0)? - map.beat_to_seconds(4.0)?;
    assert!((span - direct).abs() < 1e-12);
    Ok(())
}

#[test]
fn sample_conversion_round_trip_at_48khz() -> Result<(), TempoRampError> {
    let anchors = [
        TempoRampAnchor::new(0.0, 80.0, TempoRampCurve::Linear)?,
        TempoRampAnchor::new(12.0, 132.0, TempoRampCurve::Logarithmic)?,
    ];
    let map = TempoRampMap::from_anchors(0.0, &anchors)?;
    let sr = 48_000.0;
    for beat in [0.0, 1.5, 6.0, 11.75, 12.0, 18.25] {
        let sample = map.beat_to_sample(beat, sr)?;
        let back_beat = map.sample_to_beat(sample, sr)?;
        let sec_err = (map.beat_to_seconds(back_beat)? - map.beat_to_seconds(beat)?).abs();
        assert!(sec_err <= 0.5 / sr + 1e-12);
    }
    Ok(())
}

#[test]
fn validation_and_chinese_error_messages() -> Result<(), TempoRampError> {
    let err_range = TempoRampSegment::new(8.0, 8.0, 0.0, 120.0, 120.0, TempoRampCurve::Linear);
    assert!(matches!(
        err_range,
        Err(TempoRampError::InvalidBeatRange { .. })
    ));
    if let Err(err) = err_range {
        assert!(err.to_string().contains("拍号区间无效"));
    }

    let err_tempo = TempoRampSegment::new(0.0, 4.0, 0.0, 0.0, 120.0, TempoRampCurve::Linear);
    assert!(matches!(
        err_tempo,
        Err(TempoRampError::InvalidTempo { .. })
    ));
    if let Err(err) = err_tempo {
        assert!(err.to_string().contains("速度值无效"));
    }

    let err_time = TempoRampSegment::new(0.0, 4.0, -0.1, 120.0, 120.0, TempoRampCurve::Linear);
    assert!(matches!(err_time, Err(TempoRampError::InvalidTime { .. })));
    if let Err(err) = err_time {
        assert!(err.to_string().contains("时间值无效"));
    }

    let err_empty = TempoRampMap::from_anchors(0.0, &[]);
    assert!(matches!(err_empty, Err(TempoRampError::EmptyMap)));
    if let Err(err) = err_empty {
        assert!(err.to_string().contains("不能为空"));
    }

    let seg_a = TempoRampSegment::new(0.0, 4.0, 0.0, 120.0, 120.0, TempoRampCurve::Linear)?;
    let seg_b = TempoRampSegment::new(5.0, 8.0, 2.0, 120.0, 120.0, TempoRampCurve::Linear)?;
    let err_gap = TempoRampMap::from_segments(vec![seg_a, seg_b]);
    assert!(matches!(
        err_gap,
        Err(TempoRampError::NonContiguousSegment { .. })
    ));
    if let Err(err) = err_gap {
        assert!(err.to_string().contains("不连续"));
    }

    let map = TempoRampMap::from_segments(vec![seg_a])?;
    let err_sr = map.beat_to_sample(1.0, 0.0);
    assert!(matches!(
        err_sr,
        Err(TempoRampError::InvalidSampleRate { .. })
    ));
    if let Err(err) = err_sr {
        assert!(err.to_string().contains("采样率无效"));
    }

    let err_oob = seg_a.beat_to_seconds(9.0);
    assert!(matches!(err_oob, Err(TempoRampError::OutOfRange { .. })));
    if let Err(err) = err_oob {
        assert!(err.to_string().contains("超出有效范围"));
    }
    Ok(())
}

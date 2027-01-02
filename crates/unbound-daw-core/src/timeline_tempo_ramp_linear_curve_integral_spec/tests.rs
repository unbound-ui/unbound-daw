use super::{
    FrameRoundingMode, LinearTempoRampSegment, RampCurveKind, TempoRampError, TempoRampMap,
    TempoRampNode, frame_to_seconds, seconds_to_frame,
};

fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "实际值 {actual} 与期望值 {expected} 偏差超出容差 {tolerance}"
    );
}

#[test]
fn constant_tempo_segment_exact_integral() {
    let seg = LinearTempoRampSegment::new(0.0, 4.0, 120.0, 120.0).ok();
    assert!(seg.is_some());
    if let Some(s) = seg {
        assert!(s.is_constant_tempo());
        assert!(!s.is_accelerando());
        assert!(!s.is_ritardando());
        assert_close(s.slope_bpm_per_beat(), 0.0, 1e-12);
        let secs = s.duration_seconds().ok().unwrap_or(-1.0);
        assert_close(secs, 2.0, 1e-12);
        let inv = s.offset_seconds_to_beat(1.25).ok().unwrap_or(-1.0);
        assert_close(inv, 2.5, 1e-12);
        let avg = s.effective_average_bpm().ok().unwrap_or(-1.0);
        assert_close(avg, 120.0, 1e-12);
    }
}

#[test]
fn linear_accelerando_closed_form_and_roundtrip() {
    let seg = LinearTempoRampSegment::new(0.0, 4.0, 60.0, 120.0).ok();
    assert!(seg.is_some());
    if let Some(s) = seg {
        assert!(!s.is_constant_tempo());
        assert!(s.is_accelerando());
        assert!(!s.is_ritardando());
        let expected_secs = 60.0 * (4.0 / 60.0) * 2.0_f64.ln();
        let actual_secs = s.duration_seconds().ok().unwrap_or(-1.0);
        assert_close(actual_secs, expected_secs, 1e-12);
        let avg = s.effective_average_bpm().ok().unwrap_or(-1.0);
        assert_close(avg, 60.0 / 2.0_f64.ln(), 1e-10);
        for i in 0..=16 {
            let db = f64::from(i) * 0.25;
            let t = s.offset_beat_to_seconds(db).ok().unwrap_or(-1.0);
            let back = s.offset_seconds_to_beat(t).ok().unwrap_or(-1.0);
            assert_close(back, db, 1e-11);
        }
    }
}

#[test]
fn linear_ritardando_and_near_constant_stability() {
    let rit = LinearTempoRampSegment::new(2.0, 10.0, 160.0, 80.0).ok();
    assert!(rit.is_some());
    if let Some(s) = rit {
        assert!(s.is_ritardando());
        assert!(!s.is_accelerando());
        let expected = 60.0 * (8.0 / -80.0) * 0.5_f64.ln();
        let actual = s.duration_seconds().ok().unwrap_or(-1.0);
        assert_close(actual, expected, 1e-12);
        let mid_bpm = s.bpm_at_beat(6.0).ok().unwrap_or(-1.0);
        assert_close(mid_bpm, 120.0, 1e-12);
    }
    let tiny = LinearTempoRampSegment::new(0.0, 8.0, 120.0, 120.0005).ok();
    assert!(tiny.is_some());
    if let Some(s) = tiny {
        let secs = s.duration_seconds().ok().unwrap_or(-1.0);
        let back = s.offset_seconds_to_beat(secs).ok().unwrap_or(-1.0);
        assert_close(back, 8.0, 1e-10);
        let approx_constant = 60.0 * 8.0 / 120.00025;
        assert_close(secs, approx_constant, 1e-5);
    }
}

#[test]
fn multi_segment_tempo_ramp_map_roundtrip() {
    let map_res = TempoRampMap::new(960, 100.0);
    assert!(map_res.is_ok());
    if let Ok(mut map) = map_res {
        let n0 = TempoRampNode::new(0, 100.0, RampCurveKind::Linear);
        let n1 = TempoRampNode::new(960 * 4, 150.0, RampCurveKind::Hold);
        let n2 = TempoRampNode::new(960 * 8, 90.0, RampCurveKind::Linear);
        let n3 = TempoRampNode::new(960 * 12, 180.0, RampCurveKind::Hold);
        assert!(n0.is_ok() && n1.is_ok() && n2.is_ok() && n3.is_ok());
        if let (Ok(a), Ok(b), Ok(c), Ok(d)) = (n0, n1, n2, n3) {
            assert!(map.insert_node(a).is_ok());
            assert!(map.insert_node(b).is_ok());
            assert!(map.insert_node(c).is_ok());
            assert!(map.insert_node(d).is_ok());
        }
        assert_eq!(map.node_count(), 4);
        assert_eq!(map.active_ramp_ticks().len(), 2);
        let mut prev_secs = -1.0;
        for step in 0..=40 {
            let beat = f64::from(step) * 0.5;
            let secs = map.beat_to_seconds(beat).ok().unwrap_or(-1.0);
            assert!(secs > prev_secs);
            prev_secs = secs;
            let back = map.seconds_to_beat(secs).ok().unwrap_or(-1.0);
            assert_close(back, beat, 1e-10);
        }
        let summary = map.segment_span_summary(2.0, 10.0, 48_000.0);
        assert!(summary.is_ok());
        if let Ok(s) = summary {
            assert_close(s.end_seconds - s.start_seconds, s.duration_seconds, 1e-12);
            assert_close(s.duration_frames_exact, s.duration_seconds * 48_000.0, 1e-6);
            assert!(s.effective_bpm > 89.0 && s.effective_bpm < 151.0);
        }
    }
}

#[test]
fn tick_and_sample_frame_conversions() {
    let map_res = TempoRampMap::new(480, 120.0);
    assert!(map_res.is_ok());
    if let Ok(mut map) = map_res {
        if let (Ok(a), Ok(b)) = (
            TempoRampNode::new(0, 120.0, RampCurveKind::Linear),
            TempoRampNode::new(480 * 4, 240.0, RampCurveKind::Hold),
        ) {
            assert!(map.insert_node(a).is_ok());
            assert!(map.insert_node(b).is_ok());
        }
        let sr = 48_000.0;
        let frame_tick_4 = map.tick_to_frame(480 * 4, sr, FrameRoundingMode::Nearest);
        assert!(frame_tick_4.is_ok());
        if let Ok(f4) = frame_tick_4 {
            let back_tick = map.frame_to_tick(f4, sr, FrameRoundingMode::Nearest);
            assert_eq!(back_tick, Ok(480 * 4));
            let back_beat = map.frame_to_beat(f4, sr).ok().unwrap_or(-1.0);
            assert_close(back_beat, 4.0, 1e-3);
        }
        let delta = map.sample_frame_delta_between_beats(0.0, 4.0, sr);
        assert!(delta.is_ok());
        let expected_secs = 60.0 * (4.0 / 120.0) * 2.0_f64.ln();
        assert_close(delta.ok().unwrap_or(-1.0), expected_secs * sr, 1e-4);
        assert_eq!(
            seconds_to_frame(1.0 / 48_000.0 * 2.3, sr, FrameRoundingMode::Floor),
            Ok(2)
        );
        assert_eq!(
            seconds_to_frame(1.0 / 48_000.0 * 2.3, sr, FrameRoundingMode::Ceil),
            Ok(3)
        );
        assert_eq!(
            seconds_to_frame(1.0 / 48_000.0 * 2.6, sr, FrameRoundingMode::Nearest),
            Ok(3)
        );
        assert_close(
            frame_to_seconds(48_000, sr).ok().unwrap_or(-1.0),
            1.0,
            1e-12,
        );
    }
}

#[test]
fn remove_node_and_error_guards() {
    assert_eq!(
        TempoRampMap::new(0, 120.0),
        Err(TempoRampError::InvalidPpq { ppq: 0 })
    );
    assert!(matches!(
        TempoRampMap::new(960, 0.0),
        Err(TempoRampError::InvalidBpm { .. })
    ));
    assert!(matches!(
        TempoRampMap::new(960, 1500.0),
        Err(TempoRampError::InvalidBpm { .. })
    ));
    assert!(matches!(
        LinearTempoRampSegment::new(4.0, 2.0, 120.0, 120.0),
        Err(TempoRampError::InvalidBeatRange { .. })
    ));
    assert!(matches!(
        seconds_to_frame(1.0, 0.0, FrameRoundingMode::Floor),
        Err(TempoRampError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        frame_to_seconds(10, -48_000.0),
        Err(TempoRampError::InvalidSampleRate { .. })
    ));
    if let Ok(mut map) = TempoRampMap::new(960, 120.0) {
        assert_eq!(
            map.remove_node(0),
            Err(TempoRampError::CannotRemoveInitialAnchor)
        );
        assert_eq!(
            map.remove_node(1920),
            Err(TempoRampError::NodeNotFound { tick: 1920 })
        );
        if let Ok(node) = TempoRampNode::new(960, 140.0, RampCurveKind::Hold) {
            assert!(map.insert_node(node).is_ok());
            assert_eq!(map.node_at(960), Some(node));
            assert_eq!(map.remove_node(960), Ok(node));
            assert_eq!(map.node_at(960), None);
        }
        let err = map.beat_to_seconds(-1.0);
        assert!(matches!(err, Err(TempoRampError::InvalidBeat { .. })));
        if let Err(e) = err {
            let msg = e.to_string();
            assert!(msg.contains("无效的拍数位置"));
        }
    }
}

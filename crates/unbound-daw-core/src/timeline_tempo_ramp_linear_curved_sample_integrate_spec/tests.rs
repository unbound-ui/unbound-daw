use super::{TempoRampCurve, TempoRampDirection, TempoRampError, TempoRampMap, TempoRampSegment};

fn build_single(curve: TempoRampCurve, start_bpm: f64, end_bpm: f64, beats: f64) -> TempoRampMap {
    let seg = TempoRampSegment {
        segment_id: 1,
        start_beat: 0.0,
        end_beat: beats,
        start_bpm,
        end_bpm,
        curve,
    };
    TempoRampMap::new(48_000.0, 960, 128, vec![seg]).unwrap_or_else(|e| {
        let msg = e.to_string();
        assert!(msg.is_empty(), "{msg}");
        loop {}
    })
}

#[test]
fn linear_accelerando_closed_form_and_roundtrip() {
    let map = build_single(TempoRampCurve::Linear, 60.0, 180.0, 8.0);
    let expected = (60.0 * 8.0 / 120.0) * (180.0_f64 / 60.0).ln();
    assert!((map.total_seconds() - expected).abs() < 1e-10);
    assert_eq!(
        map.segment_bounds(1).map(|b| b.direction),
        Some(TempoRampDirection::Accelerando)
    );
    let err = map.verify_roundtrip_error(64).unwrap_or(1.0);
    assert!(err < 1e-9);
}

#[test]
fn linear_ritardando_closed_form_and_roundtrip() {
    let map = build_single(TempoRampCurve::Linear, 160.0, 80.0, 4.0);
    let expected = (60.0 * 4.0 / -80.0) * (80.0_f64 / 160.0).ln();
    assert!((map.total_seconds() - expected).abs() < 1e-10);
    assert_eq!(
        map.segment_bounds(1).map(|b| b.direction),
        Some(TempoRampDirection::Ritardando)
    );
    let err = map.verify_roundtrip_error(64).unwrap_or(1.0);
    assert!(err < 1e-9);
}

#[test]
fn exponential_curve_integral_and_inverse() {
    let map = build_single(TempoRampCurve::Exponential, 90.0, 180.0, 4.0);
    let k = (180.0_f64 / 90.0).ln();
    let expected = (60.0 * 4.0 / (k * 90.0)) * (1.0 - (-k).exp());
    assert!((map.total_seconds() - expected).abs() < 1e-10);
    let mid_bpm = map.bpm_at_beat(2.0).unwrap_or(0.0);
    assert!((mid_bpm - (90.0_f64 * 180.0).sqrt()).abs() < 1e-9);
    let err = map.verify_roundtrip_error(64).unwrap_or(1.0);
    assert!(err < 1e-9);
}

#[test]
fn scurve_and_power_curve_monotonic_roundtrip() {
    let scurve = build_single(TempoRampCurve::SCurve, 80.0, 160.0, 6.0);
    assert!(scurve.total_seconds() > 0.0);
    let s_err = scurve.verify_roundtrip_error(48).unwrap_or(1.0);
    assert!(s_err < 1e-7);

    let power = build_single(
        TempoRampCurve::Power {
            exponent_milli: 2000,
        },
        140.0,
        70.0,
        5.0,
    );
    let p_err = power.verify_roundtrip_error(48).unwrap_or(1.0);
    assert!(p_err < 1e-7);
}

#[test]
fn stepped_segment_constant_tempo_and_ticks() {
    let map = build_single(TempoRampCurve::Stepped, 120.0, 180.0, 4.0);
    assert!((map.total_seconds() - 2.0).abs() < 1e-12);
    assert_eq!(map.beat_to_sample_rounded(2.0).unwrap_or(-1), 48_000);
    assert_eq!(map.sample_to_tick(48_000.0).unwrap_or(0), 1_920);
    assert!((map.tick_to_sample(1_920).unwrap_or(0.0) - 48_000.0).abs() < 1e-9);
}

#[test]
fn multi_segment_contiguous_map_and_sample_points() {
    let segments = vec![
        TempoRampSegment {
            segment_id: 20,
            start_beat: 4.0,
            end_beat: 8.0,
            start_bpm: 120.0,
            end_bpm: 180.0,
            curve: TempoRampCurve::Linear,
        },
        TempoRampSegment {
            segment_id: 10,
            start_beat: 0.0,
            end_beat: 4.0,
            start_bpm: 120.0,
            end_bpm: 120.0,
            curve: TempoRampCurve::Stepped,
        },
        TempoRampSegment {
            segment_id: 30,
            start_beat: 8.0,
            end_beat: 12.0,
            start_bpm: 180.0,
            end_bpm: 90.0,
            curve: TempoRampCurve::SCurve,
        },
    ];
    let map = TempoRampMap::new(48_000.0, 960, 128, segments).unwrap_or_else(|e| {
        let msg = e.to_string();
        assert!(msg.is_empty(), "{msg}");
        loop {}
    });
    assert_eq!(map.segment_count(), 3);
    assert!((map.total_beats() - 12.0).abs() < 1e-12);
    let err = map.verify_roundtrip_error(96).unwrap_or(1.0);
    assert!(err < 1e-7);

    let pts = map
        .sample_range_points(0, 96_000, 12_000)
        .unwrap_or_default();
    assert_eq!(pts.len(), 9);
    for pair in pts.windows(2) {
        assert!(pair[1].beat >= pair[0].beat);
        assert!(pair[1].seconds > pair[0].seconds);
    }
}

#[test]
fn lookup_table_binary_search_accuracy() {
    let map = build_single(TempoRampCurve::Exponential, 100.0, 200.0, 8.0);
    let lut = map.build_lookup_table(0.0625).unwrap_or_else(|e| {
        let msg = e.to_string();
        assert!(msg.is_empty(), "{msg}");
        loop {}
    });
    assert!(lut.entry_count() >= 129);
    for step in 0..=16 {
        let beat = (step as f64) * 0.5;
        let exact = map.beat_to_sample(beat).unwrap_or(0.0);
        let approx = lut.beat_to_sample(beat).unwrap_or(0.0);
        assert!((approx - exact).abs() < 1e-6);
        let rev = lut.sample_to_beat(approx).unwrap_or(-1.0);
        assert!((rev - beat).abs() < 1e-6);
    }
}

#[test]
fn error_validation_and_chinese_messages() {
    let valid_seg = TempoRampSegment {
        segment_id: 1,
        start_beat: 0.0,
        end_beat: 4.0,
        start_bpm: 120.0,
        end_bpm: 120.0,
        curve: TempoRampCurve::Linear,
    };
    let e_sr = TempoRampMap::new(1_000.0, 960, 64, vec![valid_seg]);
    assert_eq!(e_sr.err(), Some(TempoRampError::InvalidSampleRate));

    let e_ppq = TempoRampMap::new(48_000.0, 0, 64, vec![valid_seg]);
    assert_eq!(e_ppq.err(), Some(TempoRampError::InvalidPpq));

    let e_steps = TempoRampMap::new(48_000.0, 960, 17, vec![valid_seg]);
    assert_eq!(e_steps.err(), Some(TempoRampError::InvalidQuadratureSteps));

    let dup_seg = TempoRampSegment {
        segment_id: 1,
        start_beat: 4.0,
        end_beat: 8.0,
        start_bpm: 120.0,
        end_bpm: 140.0,
        curve: TempoRampCurve::Linear,
    };
    let e_dup = TempoRampMap::new(48_000.0, 960, 64, vec![valid_seg, dup_seg]);
    assert_eq!(e_dup.err(), Some(TempoRampError::DuplicateSegmentId(1)));

    let gap_seg = TempoRampSegment {
        segment_id: 2,
        start_beat: 5.0,
        end_beat: 8.0,
        start_bpm: 120.0,
        end_bpm: 140.0,
        curve: TempoRampCurve::Linear,
    };
    let e_gap = TempoRampMap::new(48_000.0, 960, 64, vec![valid_seg, gap_seg]);
    assert_eq!(e_gap.err(), Some(TempoRampError::NonContiguousSegments));

    let ov_seg = TempoRampSegment {
        segment_id: 2,
        start_beat: 3.0,
        end_beat: 8.0,
        start_bpm: 120.0,
        end_bpm: 140.0,
        curve: TempoRampCurve::Linear,
    };
    let e_ov = TempoRampMap::new(48_000.0, 960, 64, vec![valid_seg, ov_seg]);
    assert_eq!(e_ov.err(), Some(TempoRampError::OverlappingSegments));

    let bad_pow = TempoRampSegment {
        segment_id: 1,
        start_beat: 0.0,
        end_beat: 4.0,
        start_bpm: 120.0,
        end_bpm: 140.0,
        curve: TempoRampCurve::Power {
            exponent_milli: 100,
        },
    };
    let e_pow = TempoRampMap::new(48_000.0, 960, 64, vec![bad_pow]);
    assert_eq!(e_pow.err(), Some(TempoRampError::InvalidCurveExponent));

    assert!(
        TempoRampError::InvalidSampleRate
            .to_string()
            .contains("采样率")
    );
    assert!(
        TempoRampError::InverseConvergenceFailed
            .to_string()
            .contains("逆映射")
    );
}

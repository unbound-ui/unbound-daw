use super::{
    TapeTransportDirection, VarispeedConfig, VarispeedError, VarispeedMode, VarispeedRatio,
    accumulate_tape_duration, build_duration_mapping, cents_to_ratio, map_duration_secs,
    map_frequency_hz, map_sample_position, map_timeline_position, ratio_to_cents,
    ratio_to_semitones, semitones_to_ratio, unmap_duration_secs,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn nominal_ratio_is_identity() {
    let v = VarispeedRatio::nominal();
    assert!(v.is_nominal(1e-12));
    assert!(v.is_linked());
    assert!(approx_eq(v.speed_ratio(), 1.0, 1e-12));
    assert!(approx_eq(v.signed_speed_ratio(), 1.0, 1e-12));
    assert!(approx_eq(v.pitch_ratio(), 1.0, 1e-12));
    assert!(approx_eq(v.time_scale(), 1.0, 1e-12));
    assert!(approx_eq(v.semitone_offset(), 0.0, 1e-12));
    assert!(approx_eq(v.cents_offset(), 0.0, 1e-12));
    assert!(approx_eq(v.percent_offset(), 0.0, 1e-12));
}

#[test]
fn octave_up_and_down_linked_varispeed() {
    let cfg = VarispeedConfig::default();
    let up = VarispeedRatio::from_semitones(
        12.0,
        VarispeedMode::SpeedAndPitch,
        TapeTransportDirection::Forward,
        &cfg,
    );
    assert!(up.is_ok());
    if let Ok(v) = up {
        assert!(approx_eq(v.speed_ratio(), 2.0, 1e-12));
        assert!(approx_eq(v.pitch_ratio(), 2.0, 1e-12));
        assert!(approx_eq(v.time_scale(), 0.5, 1e-12));
        assert!(approx_eq(v.percent_offset(), 100.0, 1e-12));
        assert!(approx_eq(v.cents_offset(), 1200.0, 1e-9));
        let freq = map_frequency_hz(440.0, &v);
        assert!(matches!(freq, Ok(f) if approx_eq(f, 880.0, 1e-9)));
    }

    let down = VarispeedRatio::from_semitones(
        -12.0,
        VarispeedMode::SpeedAndPitch,
        TapeTransportDirection::Forward,
        &cfg,
    );
    assert!(down.is_ok());
    if let Ok(v) = down {
        assert!(approx_eq(v.speed_ratio(), 0.5, 1e-12));
        assert!(approx_eq(v.time_scale(), 2.0, 1e-12));
        assert!(approx_eq(v.percent_offset(), -50.0, 1e-12));
        let freq = map_frequency_hz(440.0, &v);
        assert!(matches!(freq, Ok(f) if approx_eq(f, 220.0, 1e-9)));
    }
}

#[test]
fn speed_only_and_pitch_only_decoupling() {
    let cfg = VarispeedConfig::default();
    let speed_only = VarispeedRatio::from_ratio(
        2.0,
        VarispeedMode::SpeedOnly,
        TapeTransportDirection::Forward,
        &cfg,
    );
    assert!(speed_only.is_ok());
    if let Ok(v) = speed_only {
        assert!(!v.is_linked());
        assert!(approx_eq(v.pitch_ratio(), 1.0, 1e-12));
        assert!(approx_eq(v.semitone_offset(), 0.0, 1e-12));
        assert!(approx_eq(v.time_scale(), 0.5, 1e-12));
    }

    let pitch_only = VarispeedRatio::from_cents(
        700.0,
        VarispeedMode::PitchOnly,
        TapeTransportDirection::Forward,
        &cfg,
    );
    assert!(pitch_only.is_ok());
    if let Ok(v) = pitch_only {
        assert!(!v.is_linked());
        assert!(approx_eq(v.time_scale(), 1.0, 1e-12));
        assert!(approx_eq(v.effective_speed_ratio(), 1.0, 1e-12));
        assert!(approx_eq(v.semitone_offset(), 7.0, 1e-9));
    }
}

#[test]
fn bpm_sample_rate_and_duration_constructors() {
    let cfg = VarispeedConfig::default();
    let from_bpm = VarispeedRatio::from_bpm_change(
        120.0,
        150.0,
        VarispeedMode::SpeedAndPitch,
        TapeTransportDirection::Forward,
        &cfg,
    );
    assert!(matches!(from_bpm, Ok(v) if approx_eq(v.speed_ratio(), 1.25, 1e-12)));

    let from_sr = VarispeedRatio::from_sample_rate_shift(
        48_000.0,
        44_100.0,
        VarispeedMode::SpeedAndPitch,
        TapeTransportDirection::Forward,
        &cfg,
    );
    assert!(matches!(from_sr, Ok(v) if approx_eq(v.speed_ratio(), 44_100.0 / 48_000.0, 1e-12)));

    let from_dur = VarispeedRatio::from_durations(
        10.0,
        20.0,
        VarispeedMode::SpeedAndPitch,
        TapeTransportDirection::Forward,
        &cfg,
    );
    assert!(matches!(from_dur, Ok(v) if approx_eq(v.speed_ratio(), 0.5, 1e-12)));
}

#[test]
fn percent_offset_round_trip() {
    let cfg = VarispeedConfig::default();
    let v = VarispeedRatio::from_percent_offset(
        50.0,
        VarispeedMode::SpeedAndPitch,
        TapeTransportDirection::Forward,
        &cfg,
    );
    assert!(v.is_ok());
    if let Ok(r) = v {
        assert!(approx_eq(r.speed_ratio(), 1.5, 1e-12));
        assert!(approx_eq(r.percent_offset(), 50.0, 1e-12));
    }
    let bad = VarispeedRatio::from_percent_offset(
        500.0,
        VarispeedMode::SpeedAndPitch,
        TapeTransportDirection::Forward,
        &cfg,
    );
    assert!(matches!(bad, Err(VarispeedError::PercentOutOfRange { .. })));
}

#[test]
fn invert_and_compose_operations() {
    let cfg = VarispeedConfig::default();
    let a = VarispeedRatio::from_ratio(
        2.0,
        VarispeedMode::SpeedAndPitch,
        TapeTransportDirection::Reverse,
        &cfg,
    );
    let b = VarispeedRatio::from_ratio(
        0.5,
        VarispeedMode::SpeedAndPitch,
        TapeTransportDirection::Reverse,
        &cfg,
    );
    assert!(a.is_ok() && b.is_ok());
    if let (Ok(va), Ok(vb)) = (&a, &b) {
        let composed = va.compose(vb, &cfg);
        assert!(matches!(composed, Ok(v) if v.is_nominal(1e-12)));
        let inv = va.invert(&cfg);
        assert!(matches!(
            inv,
            Ok(v) if approx_eq(v.speed_ratio(), 0.5, 1e-12) && v.direction() == TapeTransportDirection::Reverse
        ));
    }

    let c = VarispeedRatio::from_ratio(
        1.5,
        VarispeedMode::SpeedOnly,
        TapeTransportDirection::Forward,
        &cfg,
    );
    if let (Ok(va), Ok(vc)) = (&a, &c) {
        let mismatch = va.compose(vc, &cfg);
        assert!(matches!(
            mismatch,
            Err(VarispeedError::IncompatibleModes { .. })
        ));
    }
}

#[test]
fn duration_and_sample_mapping_round_trip() {
    let cfg = VarispeedConfig::default();
    let v = VarispeedRatio::from_ratio(
        2.0,
        VarispeedMode::SpeedAndPitch,
        TapeTransportDirection::Forward,
        &cfg,
    );
    assert!(v.is_ok());
    if let Ok(ratio) = v {
        let mapped = map_duration_secs(12.0, &ratio, &cfg);
        assert!(matches!(mapped, Ok(d) if approx_eq(d, 6.0, 1e-12)));
        let unmapped = unmap_duration_secs(6.0, &ratio, &cfg);
        assert!(matches!(unmapped, Ok(d) if approx_eq(d, 12.0, 1e-12)));
        let frame = map_sample_position(96_000, &ratio);
        assert!(matches!(frame, Ok(48_000)));
        let mapping = build_duration_mapping(10.0, 48_000.0, 120.0, &ratio, &cfg);
        assert!(mapping.is_ok());
        if let Ok(m) = mapping {
            assert_eq!(m.source_samples, 480_000);
            assert_eq!(m.mapped_samples, 240_000);
            assert!(approx_eq(m.effective_playback_rate_hz, 96_000.0, 1e-9));
            assert!(approx_eq(m.effective_bpm, 240.0, 1e-9));
        }
    }
}

#[test]
fn timeline_position_mapping_forward_and_reverse() {
    let cfg = VarispeedConfig::default();
    let fwd = VarispeedRatio::from_ratio(
        2.0,
        VarispeedMode::SpeedAndPitch,
        TapeTransportDirection::Forward,
        &cfg,
    );
    let rev = VarispeedRatio::from_ratio(
        2.0,
        VarispeedMode::SpeedAndPitch,
        TapeTransportDirection::Reverse,
        &cfg,
    );
    assert!(fwd.is_ok() && rev.is_ok());
    if let (Ok(vf), Ok(vr)) = (fwd, rev) {
        let pf = map_timeline_position(14.0, 10.0, 8.0, &vf, &cfg);
        assert!(matches!(pf, Ok(p) if approx_eq(p, 12.0, 1e-12)));
        let pr = map_timeline_position(12.0, 10.0, 8.0, &vr, &cfg);
        assert!(matches!(pr, Ok(p) if approx_eq(p, 13.0, 1e-12)));
        let oob = map_timeline_position(20.0, 10.0, 8.0, &vf, &cfg);
        assert!(matches!(
            oob,
            Err(VarispeedError::ClipPositionOutOfBounds { .. })
        ));
    }
}

#[test]
fn accumulate_segments_and_error_cases() {
    let cfg = VarispeedConfig::default();
    let r1 = VarispeedRatio::from_ratio(
        1.0,
        VarispeedMode::SpeedAndPitch,
        TapeTransportDirection::Forward,
        &cfg,
    );
    let r2 = VarispeedRatio::from_ratio(
        2.0,
        VarispeedMode::SpeedAndPitch,
        TapeTransportDirection::Forward,
        &cfg,
    );
    assert!(r1.is_ok() && r2.is_ok());
    if let (Ok(v1), Ok(v2)) = (r1, r2) {
        let total = accumulate_tape_duration(&[4.0, 6.0], &[v1, v2], &cfg);
        assert!(matches!(total, Ok(t) if approx_eq(t, 7.0, 1e-12)));
        let mismatch = accumulate_tape_duration(&[4.0], &[v1, v2], &cfg);
        assert!(matches!(
            mismatch,
            Err(VarispeedError::SegmentCountMismatch { .. })
        ));
    }
    let empty = accumulate_tape_duration(&[], &[], &cfg);
    assert!(matches!(empty, Err(VarispeedError::EmptyTapeSegments)));
}

#[test]
fn unit_conversion_helpers_and_validation_errors() {
    let cfg = VarispeedConfig::default();
    let st = ratio_to_semitones(2.0);
    assert!(matches!(st, Ok(v) if approx_eq(v, 12.0, 1e-12)));
    let r_st = semitones_to_ratio(-24.0);
    assert!(matches!(r_st, Ok(v) if approx_eq(v, 0.25, 1e-12)));
    let cents = ratio_to_cents(0.5);
    assert!(matches!(cents, Ok(v) if approx_eq(v, -1200.0, 1e-9)));
    let r_c = cents_to_ratio(1200.0);
    assert!(matches!(r_c, Ok(v) if approx_eq(v, 2.0, 1e-12)));

    assert!(matches!(
        ratio_to_semitones(0.0),
        Err(VarispeedError::NonPositiveValue { .. })
    ));
    assert!(matches!(
        semitones_to_ratio(f64::NAN),
        Err(VarispeedError::NonFiniteInput { .. })
    ));
    assert!(matches!(
        VarispeedRatio::from_ratio(
            8.0,
            VarispeedMode::SpeedAndPitch,
            TapeTransportDirection::Forward,
            &cfg
        ),
        Err(VarispeedError::RatioOutOfRange { .. })
    ));

    let bad_cfg = VarispeedConfig {
        min_ratio: 2.0,
        max_ratio: 1.0,
        ..VarispeedConfig::default()
    };
    assert!(matches!(
        bad_cfg.validate(),
        Err(VarispeedError::InvalidConfigRange { .. })
    ));

    let err_text = format!("{}", VarispeedError::EmptyTapeSegments);
    assert!(err_text.contains("磁带分段"));
}

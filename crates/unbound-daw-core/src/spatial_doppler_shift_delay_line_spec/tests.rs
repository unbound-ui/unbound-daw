use super::{
    AcousticMedium, DelayLineSpec, DopplerConfig, DopplerDelayLineError, DopplerFormulaMode,
    DopplerFrameInput, InterpolationMode, ListenerKinematics, MediumPreset, SourceKinematics,
    SupersonicPolicy, Vec3, compute_interpolation_weights, estimate_zipper_risk_zh,
    evaluate_doppler_frame, evaluate_fractional_delay, plan_doppler_sequence, sanitize_denormal,
    thiran_allpass_coeff,
};

fn make_frame(
    timestamp_ms: f64,
    source_id: &str,
    src_pos: (f64, f64, f64),
    src_vel: (f64, f64, f64),
    lst_pos: (f64, f64, f64),
    lst_vel: (f64, f64, f64),
) -> DopplerFrameInput {
    DopplerFrameInput {
        timestamp_ms,
        source: SourceKinematics {
            source_id: source_id.to_string(),
            position_m: Vec3 {
                x: src_pos.0,
                y: src_pos.1,
                z: src_pos.2,
            },
            velocity_mps: Vec3 {
                x: src_vel.0,
                y: src_vel.1,
                z: src_vel.2,
            },
        },
        listener: ListenerKinematics {
            position_m: Vec3 {
                x: lst_pos.0,
                y: lst_pos.1,
                z: lst_pos.2,
            },
            velocity_mps: Vec3 {
                x: lst_vel.0,
                y: lst_vel.1,
                z: lst_vel.2,
            },
        },
    }
}

#[test]
fn stationary_source_has_unity_pitch_and_exact_delay() {
    let cfg = DopplerConfig::default_studio(48_000.0);
    let input = make_frame(
        0.0,
        "声源A",
        (34.321, 0.0, 0.0),
        (0.0, 0.0, 0.0),
        (0.0, 0.0, 0.0),
        (0.0, 0.0, 0.0),
    );
    let res = evaluate_doppler_frame(&cfg, None, 0.0, &input);
    assert!(res.is_ok());
    if let Ok(frame) = res {
        assert!((frame.effective_pitch_ratio - 1.0).abs() < 1.0e-9);
        assert!(frame.pitch_shift_semitones.abs() < 1.0e-9);
        assert!((frame.target_delay_ms - 100.0).abs() < 1.0e-6);
        assert!((frame.target_delay_samples - 4_800.0).abs() < 1.0e-3);
        assert!(!frame.supersonic_clamped);
        assert!(!frame.slew_limited);
        assert!(!frame.buffer_overflow_clamped);
    }
}

#[test]
fn approaching_source_raises_pitch_and_receding_lowers_pitch() {
    let cfg = DopplerConfig::default_studio(48_000.0);
    let approaching = make_frame(
        0.0,
        "汽车",
        (50.0, 0.0, 0.0),
        (-30.0, 0.0, 0.0),
        (0.0, 0.0, 0.0),
        (0.0, 0.0, 0.0),
    );
    let receding = make_frame(
        10.0,
        "汽车",
        (50.0, 0.0, 0.0),
        (30.0, 0.0, 0.0),
        (0.0, 0.0, 0.0),
        (0.0, 0.0, 0.0),
    );
    let f_app = evaluate_doppler_frame(&cfg, None, 0.0, &approaching);
    let f_rec = evaluate_doppler_frame(&cfg, None, 0.0, &receding);
    assert!(f_app.is_ok());
    assert!(f_rec.is_ok());
    if let (Ok(app), Ok(rec)) = (f_app, f_rec) {
        assert!(app.effective_pitch_ratio > 1.0);
        assert!(app.pitch_shift_semitones > 0.0);
        assert!(rec.effective_pitch_ratio < 1.0);
        assert!(rec.pitch_shift_semitones < 0.0);
    }
}

#[test]
fn supersonic_policy_clamp_and_reject_behave_properly() {
    let mut cfg = DopplerConfig::default_studio(48_000.0);
    let fast = make_frame(
        0.0,
        "喷气机",
        (20.0, 0.0, 0.0),
        (-500.0, 0.0, 0.0),
        (0.0, 0.0, 0.0),
        (0.0, 0.0, 0.0),
    );

    cfg.supersonic_policy = SupersonicPolicy::ClampToSubsonic;
    let clamped = evaluate_doppler_frame(&cfg, None, 0.0, &fast);
    assert!(clamped.is_ok());
    if let Ok(frame) = clamped {
        assert!(frame.supersonic_clamped);
        assert!(frame.effective_pitch_ratio <= cfg.max_pitch_ratio);
    }

    cfg.supersonic_policy = SupersonicPolicy::Reject;
    let rejected = evaluate_doppler_frame(&cfg, None, 0.0, &fast);
    assert!(matches!(
        rejected,
        Err(DopplerDelayLineError::SupersonicInputRejected { .. })
    ));
    if let Err(err) = rejected {
        assert!(err.message_zh().contains("超音速"));
    }
}

#[test]
fn medium_presets_and_temperature_formula_validate() {
    let p0 = AcousticMedium::from_preset(MediumPreset::DryAir0C);
    let p20 = AcousticMedium::from_preset(MediumPreset::DryAir20C);
    let p24 = AcousticMedium::from_preset(MediumPreset::HumidStudio24C);
    assert!(p0.speed_of_sound_mps < p20.speed_of_sound_mps);
    assert!(p20.speed_of_sound_mps < p24.speed_of_sound_mps);
    assert_eq!(p20.preset.to_string(), "20°C 干燥空气");

    let custom = AcousticMedium::from_temperature_and_humidity(25.0, 60.0);
    assert!(custom.is_ok());
    if let Ok(m) = custom {
        assert!(m.speed_of_sound_mps > 346.0);
    }
    assert!(matches!(
        AcousticMedium::from_temperature_and_humidity(-100.0, 50.0),
        Err(DopplerDelayLineError::InvalidTemperature { .. })
    ));
    assert!(matches!(
        AcousticMedium::from_temperature_and_humidity(20.0, 120.0),
        Err(DopplerDelayLineError::InvalidHumidity { .. })
    ));
}

#[test]
fn interpolation_weights_sum_to_unity_for_all_modes() {
    let modes = [
        InterpolationMode::Nearest,
        InterpolationMode::Linear,
        InterpolationMode::CubicHermite,
        InterpolationMode::Lagrange4,
        InterpolationMode::AllpassThiran,
    ];
    for mode in modes {
        let eval = compute_interpolation_weights(mode, 0.37);
        assert!(eval.is_ok());
        if let Ok(item) = eval {
            assert!((item.dc_gain - 1.0).abs() < 1.0e-9);
            assert_eq!(item.tap_count, mode.tap_count());
        }
    }
    assert!(matches!(
        compute_interpolation_weights(InterpolationMode::Linear, 1.0),
        Err(DopplerDelayLineError::InvalidFractionalOffset { .. })
    ));
}

#[test]
fn fractional_delay_reproduces_linear_ramp_accurately() {
    let ramp = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0];
    let lin = evaluate_fractional_delay(InterpolationMode::Linear, &ramp, 2.25);
    let lag = evaluate_fractional_delay(InterpolationMode::Lagrange4, &ramp, 2.25);
    let cub = evaluate_fractional_delay(InterpolationMode::CubicHermite, &ramp, 2.25);
    assert!(lin.is_ok());
    assert!(lag.is_ok());
    assert!(cub.is_ok());
    if let (Ok(v_lin), Ok(v_lag), Ok(v_cub)) = (lin, lag, cub) {
        assert!((v_lin - 2.25).abs() < 1.0e-9);
        assert!((v_lag - 2.25).abs() < 1.0e-9);
        assert!((v_cub - 2.25).abs() < 1.0e-9);
    }
}

#[test]
fn thiran_allpass_coefficient_bounds() {
    let low = thiran_allpass_coeff(0.0);
    let mid = thiran_allpass_coeff(0.5);
    let high = thiran_allpass_coeff(0.99);
    assert!(low.is_ok());
    assert!(mid.is_ok());
    assert!(high.is_ok());
    if let (Ok(a0), Ok(a1), Ok(a2)) = (low, mid, high) {
        assert!(a0 > a1);
        assert!(a1 > a2);
        assert!(a2 > 0.0);
        assert!((a1 - (1.0 / 3.0)).abs() < 1.0e-9);
    }
}

#[test]
fn ring_buffer_capacity_and_overflow_clamp() {
    let spec = DelayLineSpec {
        sample_rate_hz: 48_000.0,
        max_delay_ms: 50.0,
        interpolation: InterpolationMode::Lagrange4,
        extra_guard_samples: 8,
        power_of_two_capacity: true,
    };
    let cap = spec.required_ring_samples();
    assert!(cap.is_ok());
    if let Ok(c) = cap {
        assert!(c.is_power_of_two());
        assert!(c >= 2_416);
    }

    let mut cfg = DopplerConfig::default_studio(48_000.0);
    cfg.delay_line = spec;
    let far = make_frame(
        0.0,
        "远端",
        (200.0, 0.0, 0.0),
        (0.0, 0.0, 0.0),
        (0.0, 0.0, 0.0),
        (0.0, 0.0, 0.0),
    );
    let frame = evaluate_doppler_frame(&cfg, None, 0.0, &far);
    assert!(frame.is_ok());
    if let Ok(f) = frame {
        assert!(f.buffer_overflow_clamped);
    }
}

#[test]
fn slew_limiting_protects_against_large_delay_jump() {
    let mut cfg = DopplerConfig::default_studio(48_000.0);
    cfg.formula_mode = DopplerFormulaMode::SmoothSlewLimited;
    cfg.delay_smoothing_ms = 0.0;
    cfg.max_delay_slew_samples_per_sample = 0.1;
    let jump = make_frame(
        10.0,
        "跳变声源",
        (100.0, 0.0, 0.0),
        (0.0, 0.0, 0.0),
        (0.0, 0.0, 0.0),
        (0.0, 0.0, 0.0),
    );
    let frame = evaluate_doppler_frame(&cfg, Some(100.0), 1.0, &jump);
    assert!(frame.is_ok());
    if let Ok(f) = frame {
        assert!(f.slew_limited);
        assert!(f.delay_slew_samples_per_sample <= 0.1 + 1.0e-9);
    }
}

#[test]
fn sequence_report_is_deterministic_and_tracks_mode_counts() {
    let cfg = DopplerConfig::default_studio(48_000.0);
    let seq = [
        make_frame(
            0.0,
            "列车",
            (80.0, 2.0, 0.0),
            (-25.0, 0.0, 0.0),
            (0.0, 0.0, 0.0),
            (0.0, 0.0, 0.0),
        ),
        make_frame(
            20.0,
            "列车",
            (79.5, 2.0, 0.0),
            (-25.0, 0.0, 0.0),
            (0.0, 0.0, 0.0),
            (0.0, 0.0, 0.0),
        ),
        make_frame(
            40.0,
            "列车",
            (79.0, 2.0, 0.0),
            (-25.0, 0.0, 0.0),
            (0.0, 0.0, 0.0),
            (0.0, 0.0, 0.0),
        ),
    ];
    let r1 = plan_doppler_sequence(&cfg, &seq);
    let r2 = plan_doppler_sequence(&cfg, &seq);
    assert!(r1.is_ok());
    assert!(r2.is_ok());
    if let (Ok(a), Ok(b)) = (r1, r2) {
        assert_eq!(a.digest_fnv1a64, b.digest_fnv1a64);
        assert_eq!(a.frames.len(), 3);
        assert_eq!(
            a.mode_counts.get(InterpolationMode::Lagrange4.label_zh()),
            Some(&3)
        );
        assert!(a.max_pitch_ratio > 1.0);
    }
}

#[test]
fn sequence_rejects_empty_and_non_monotonic_timestamps() {
    let cfg = DopplerConfig::default_studio(48_000.0);
    assert!(matches!(
        plan_doppler_sequence(&cfg, &[]),
        Err(DopplerDelayLineError::EmptyFrameSequence)
    ));
    let bad_ts = [
        make_frame(
            10.0,
            "声源",
            (5.0, 0.0, 0.0),
            (0.0, 0.0, 0.0),
            (0.0, 0.0, 0.0),
            (0.0, 0.0, 0.0),
        ),
        make_frame(
            10.0,
            "声源",
            (4.0, 0.0, 0.0),
            (0.0, 0.0, 0.0),
            (0.0, 0.0, 0.0),
            (0.0, 0.0, 0.0),
        ),
    ];
    assert!(matches!(
        plan_doppler_sequence(&cfg, &bad_ts),
        Err(DopplerDelayLineError::NonMonotonicTimestamp { .. })
    ));
}

#[test]
fn denormal_sanitization_and_zipper_risk_labels() {
    assert_eq!(sanitize_denormal(1.0e-30), 0.0);
    assert_eq!(sanitize_denormal(-0.0), 0.0);
    assert_eq!(sanitize_denormal(0.5), 0.5);
    assert!(estimate_zipper_risk_zh(0.01).contains("极低风险"));
    assert!(estimate_zipper_risk_zh(0.1).contains("低风险"));
    assert!(estimate_zipper_risk_zh(0.4).contains("中风险"));
    assert!(estimate_zipper_risk_zh(1.2).contains("高风险"));
}

#[test]
fn invalid_source_id_and_non_finite_vec_are_rejected() {
    let cfg = DopplerConfig::default_studio(48_000.0);
    let blank_id = make_frame(
        0.0,
        "   ",
        (5.0, 0.0, 0.0),
        (0.0, 0.0, 0.0),
        (0.0, 0.0, 0.0),
        (0.0, 0.0, 0.0),
    );
    assert!(matches!(
        evaluate_doppler_frame(&cfg, None, 0.0, &blank_id),
        Err(DopplerDelayLineError::InvalidSourceId)
    ));
    assert!(matches!(
        Vec3::new(f64::NAN, 0.0, 0.0),
        Err(DopplerDelayLineError::NonFiniteValue { .. })
    ));
}

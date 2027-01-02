use super::{
    DopplerClampMode, DopplerDelayLineSpec, DopplerSpecConfig, DopplerSpecError, EmitterKinematics,
    compute_delay_ms, compute_pitch_ratio, evaluate_batch, evaluate_emitter, smoothing_coeff,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn default_config_passes_validation() {
    let config = DopplerSpecConfig::default();
    assert!(config.validate().is_ok());
}

#[test]
fn rejects_invalid_config_bounds() {
    let mut bad_sound = DopplerSpecConfig::default();
    bad_sound.speed_of_sound_mps = 0.0;
    assert!(matches!(
        bad_sound.validate(),
        Err(DopplerSpecError::InvalidSpeedOfSound { .. })
    ));

    let mut bad_rate = DopplerSpecConfig::default();
    bad_rate.sample_rate_hz = 0;
    assert!(matches!(
        bad_rate.validate(),
        Err(DopplerSpecError::InvalidSampleRate { value: 0 })
    ));

    let mut bad_speed = DopplerSpecConfig::default();
    bad_speed.max_radial_speed_mps = bad_speed.speed_of_sound_mps;
    assert!(matches!(
        bad_speed.validate(),
        Err(DopplerSpecError::InvalidMaxRadialSpeed { .. })
    ));

    let mut bad_factor = DopplerSpecConfig::default();
    bad_factor.doppler_factor = 2.5;
    assert!(matches!(
        bad_factor.validate(),
        Err(DopplerSpecError::InvalidDopplerFactor { .. })
    ));

    let mut bad_pitch = DopplerSpecConfig::default();
    bad_pitch.min_pitch_ratio = 1.2;
    assert!(matches!(
        bad_pitch.validate(),
        Err(DopplerSpecError::InvalidPitchRatioBounds { .. })
    ));

    let mut bad_delay = DopplerSpecConfig::default();
    bad_delay.min_delay_ms = 600.0;
    assert!(matches!(
        bad_delay.validate(),
        Err(DopplerSpecError::InvalidDelayBounds { .. })
    ));

    let mut bad_slew = DopplerSpecConfig::default();
    bad_slew.max_delay_slew_ms_per_sec = 0.0;
    assert!(matches!(
        bad_slew.validate(),
        Err(DopplerSpecError::InvalidSlewRate { .. })
    ));

    let mut bad_smooth = DopplerSpecConfig::default();
    bad_smooth.smoothing_time_ms = 600.0;
    assert!(matches!(
        bad_smooth.validate(),
        Err(DopplerSpecError::InvalidSmoothingTime { .. })
    ));
}

#[test]
fn delay_and_pitch_ratio_follow_doppler_physics() {
    let delay = compute_delay_ms(34.3, 343.0);
    assert!(matches!(delay, Ok(v) if approx_eq(v, 100.0, 1e-9)));

    let approaching = compute_pitch_ratio(-34.3, 343.0, 1.0);
    assert!(matches!(approaching, Ok(v) if v > 1.0 && approx_eq(v, 343.0 / 308.7, 1e-9)));

    let receding = compute_pitch_ratio(34.3, 343.0, 1.0);
    assert!(matches!(receding, Ok(v) if v < 1.0 && approx_eq(v, 343.0 / 377.3, 1e-9)));

    assert!(matches!(
        compute_delay_ms(-1.0, 343.0),
        Err(DopplerSpecError::InvalidNegativeDistance { .. })
    ));
    assert!(matches!(
        compute_pitch_ratio(-343.0, 343.0, 1.0),
        Err(DopplerSpecError::InvalidMaxRadialSpeed { .. })
    ));
}

#[test]
fn smoothing_coefficient_behaves_monotonically() {
    let instant = smoothing_coeff(0.0, 256, 48_000);
    assert!(matches!(instant, Ok(v) if approx_eq(v, 1.0, 1e-12)));

    let fast = smoothing_coeff(5.0, 256, 48_000);
    let slow = smoothing_coeff(50.0, 256, 48_000);
    match (fast, slow) {
        (Ok(f), Ok(s)) => {
            assert!(f > s);
            assert!(f > 0.0 && f <= 1.0);
            assert!(s > 0.0 && s <= 1.0);
        }
        _ => assert!(false),
    }
}

#[test]
fn clamps_speed_pitch_and_slew_in_clamped_mode() {
    let mut config = DopplerSpecConfig::default();
    config.max_radial_speed_mps = 200.0;
    config.max_pitch_ratio = 1.5;
    config.max_delay_slew_ms_per_sec = 100.0;
    config.smoothing_time_ms = 0.0;

    let input = EmitterKinematics {
        emitter_id: String::from("jet-1"),
        distance_m: 100.0,
        relative_radial_speed_mps: -260.0,
        previous_delay_ms: 10.0,
        block_frames: 480,
    };

    let eval = evaluate_emitter(&config, &input, DopplerClampMode::Clamped);
    match eval {
        Ok(result) => {
            assert!(result.speed_clamped);
            assert!(approx_eq(result.clamped_radial_speed_mps, -200.0, 1e-9));
            assert!(result.pitch_clamped);
            assert!(approx_eq(result.clamped_pitch_ratio, 1.5, 1e-9));
            assert!(result.slew_limited);
            assert!(approx_eq(result.smoothed_delay_ms, 11.0, 1e-9));
            assert!(approx_eq(result.applied_slew_ms_per_sec, 100.0, 1e-6));
            assert!(result.delay_samples > 0.0);
            assert!(result.pitch_semitones > 0.0);
        }
        Err(_) => assert!(false),
    }
}

#[test]
fn rejects_out_of_bounds_in_rejected_mode() {
    let mut config = DopplerSpecConfig::default();
    config.max_delay_ms = 50.0;

    let input = EmitterKinematics {
        emitter_id: String::from("far-source"),
        distance_m: 100.0,
        relative_radial_speed_mps: 0.0,
        previous_delay_ms: 10.0,
        block_frames: 256,
    };

    assert!(matches!(
        evaluate_emitter(&config, &input, DopplerClampMode::Rejected),
        Err(DopplerSpecError::DelayOutOfBounds { .. })
    ));

    let mut pitch_config = DopplerSpecConfig::default();
    pitch_config.max_radial_speed_mps = 200.0;
    pitch_config.max_pitch_ratio = 1.2;
    let fast_input = EmitterKinematics {
        emitter_id: String::from("fast-source"),
        distance_m: 3.43,
        relative_radial_speed_mps: -180.0,
        previous_delay_ms: 10.0,
        block_frames: 256,
    };
    assert!(matches!(
        evaluate_emitter(&pitch_config, &fast_input, DopplerClampMode::Rejected),
        Err(DopplerSpecError::PitchRatioOutOfBounds { .. })
    ));

    let mut slew_config = DopplerSpecConfig::default();
    slew_config.max_delay_slew_ms_per_sec = 10.0;
    slew_config.smoothing_time_ms = 0.0;
    let jump_input = EmitterKinematics {
        emitter_id: String::from("jump-source"),
        distance_m: 34.3,
        relative_radial_speed_mps: 0.0,
        previous_delay_ms: 1.0,
        block_frames: 480,
    };
    assert!(matches!(
        evaluate_emitter(&slew_config, &jump_input, DopplerClampMode::Rejected),
        Err(DopplerSpecError::SlewRateExceeded { .. })
    ));
}

#[test]
fn zero_shift_mode_keeps_unity_pitch() {
    let config = DopplerSpecConfig::default();
    let input = EmitterKinematics {
        emitter_id: String::from("static-override"),
        distance_m: 3.43,
        relative_radial_speed_mps: -90.0,
        previous_delay_ms: 10.0,
        block_frames: 256,
    };
    let eval = evaluate_emitter(&config, &input, DopplerClampMode::ZeroShift);
    match eval {
        Ok(result) => {
            assert!(approx_eq(result.clamped_radial_speed_mps, 0.0, 1e-12));
            assert!(approx_eq(result.clamped_pitch_ratio, 1.0, 1e-12));
            assert!(approx_eq(result.pitch_semitones, 0.0, 1e-12));
            assert!(!result.speed_clamped);
            assert!(!result.pitch_clamped);
        }
        Err(_) => assert!(false),
    }
}

#[test]
fn batch_evaluation_aggregates_and_rejects_duplicates() {
    let config = DopplerSpecConfig::default();
    assert!(matches!(
        evaluate_batch(&config, &[], DopplerClampMode::Clamped),
        Err(DopplerSpecError::EmptyBatch)
    ));

    let items = vec![
        EmitterKinematics {
            emitter_id: String::from("alpha"),
            distance_m: 3.43,
            relative_radial_speed_mps: -50.0,
            previous_delay_ms: 10.0,
            block_frames: 256,
        },
        EmitterKinematics {
            emitter_id: String::from("beta"),
            distance_m: 6.86,
            relative_radial_speed_mps: 200.0,
            previous_delay_ms: 2.0,
            block_frames: 256,
        },
    ];

    let report = evaluate_batch(&config, &items, DopplerClampMode::Clamped);
    match report {
        Ok(summary) => {
            assert_eq!(summary.evaluations.len(), 2);
            assert!(summary.clamped_emitters.contains("beta"));
            assert!(summary.slew_limited_emitters.contains("beta"));
            assert!(summary.max_pitch_ratio_observed > 1.0);
            assert!(summary.min_pitch_ratio_observed < 1.0);
            assert!(summary.max_applied_slew_ms_per_sec > 0.0);
        }
        Err(_) => assert!(false),
    }

    let dup = vec![items[0].clone(), items[0].clone()];
    assert!(matches!(
        evaluate_batch(&config, &dup, DopplerClampMode::Clamped),
        Err(DopplerSpecError::DuplicateEmitterId { .. })
    ));
}

#[test]
fn delay_line_spec_tracks_state_per_emitter() {
    let config = DopplerSpecConfig::default();
    let tracker = DopplerDelayLineSpec::new(config);
    let mut tracker = match tracker {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert!(tracker.register_emitter(String::from("lead"), 10.0).is_ok());
    assert!(matches!(
        tracker.register_emitter(String::from("lead"), 12.0),
        Err(DopplerSpecError::DuplicateEmitterId { .. })
    ));
    assert!(matches!(
        tracker.last_delay_ms("missing"),
        Err(DopplerSpecError::UnknownEmitterId { .. })
    ));

    let step = tracker.step_emitter("lead", 34.3, -20.0, 480, DopplerClampMode::Clamped);
    match step {
        Ok(eval) => {
            let stored = tracker.last_delay_ms("lead");
            assert!(matches!(stored, Ok(v) if approx_eq(v, eval.smoothed_delay_ms, 1e-12)));
            assert!(eval.smoothed_delay_ms > 10.0);
            assert!(tracker.emitter_ids().contains("lead"));
        }
        Err(_) => assert!(false),
    }
}

#[test]
fn error_messages_are_non_empty_chinese() {
    let err = DopplerSpecError::PitchRatioOutOfBounds {
        ratio: 3.5,
        min_ratio: 0.5,
        max_ratio: 2.0,
    };
    let text = err.to_string();
    assert!(text.contains("音高倍率"));
    assert!(text.contains("3.5"));

    let non_finite = evaluate_emitter(
        &DopplerSpecConfig::default(),
        &EmitterKinematics {
            emitter_id: String::from("nan"),
            distance_m: f64::NAN,
            relative_radial_speed_mps: 0.0,
            previous_delay_ms: 1.0,
            block_frames: 256,
        },
        DopplerClampMode::Clamped,
    );
    assert!(matches!(
        non_finite,
        Err(DopplerSpecError::InvalidNonFiniteInput { .. })
    ));
}

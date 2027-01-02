use super::{
    TransientShaper, TransientShaperConfig, TransientShaperError, db_to_linear, exp_f32, tanh_f32,
};

fn build_default_shaper() -> TransientShaper {
    match TransientShaper::new(TransientShaperConfig::default()) {
        Ok(shaper) => shaper,
        Err(err) => {
            assert!(false, "初始化失败: {err}");
            loop {}
        }
    }
}

fn build_shaper(cfg: TransientShaperConfig) -> TransientShaper {
    match TransientShaper::new(cfg) {
        Ok(shaper) => shaper,
        Err(err) => {
            assert!(false, "初始化失败: {err}");
            loop {}
        }
    }
}

#[test]
fn config_validation_rejects_invalid_values() {
    let cases = [
        (
            TransientShaperConfig {
                sample_rate_hz: 4_000.0,
                ..TransientShaperConfig::default()
            },
            TransientShaperError::InvalidSampleRate,
        ),
        (
            TransientShaperConfig {
                attack_gain_db: 30.0,
                ..TransientShaperConfig::default()
            },
            TransientShaperError::InvalidAttackGain,
        ),
        (
            TransientShaperConfig {
                sustain_gain_db: -30.0,
                ..TransientShaperConfig::default()
            },
            TransientShaperError::InvalidSustainGain,
        ),
        (
            TransientShaperConfig {
                fast_attack_ms: 0.0,
                ..TransientShaperConfig::default()
            },
            TransientShaperError::InvalidFastAttackTime,
        ),
        (
            TransientShaperConfig {
                fast_release_ms: 900.0,
                ..TransientShaperConfig::default()
            },
            TransientShaperError::InvalidFastReleaseTime,
        ),
        (
            TransientShaperConfig {
                slow_attack_ms: 0.5,
                ..TransientShaperConfig::default()
            },
            TransientShaperError::InvalidSlowAttackTime,
        ),
        (
            TransientShaperConfig {
                slow_release_ms: 5_000.0,
                ..TransientShaperConfig::default()
            },
            TransientShaperError::InvalidSlowReleaseTime,
        ),
        (
            TransientShaperConfig {
                sensitivity: 0.0,
                ..TransientShaperConfig::default()
            },
            TransientShaperError::InvalidSensitivity,
        ),
        (
            TransientShaperConfig {
                output_gain_db: f32::NAN,
                ..TransientShaperConfig::default()
            },
            TransientShaperError::InvalidOutputGain,
        ),
        (
            TransientShaperConfig {
                mix: 1.5,
                ..TransientShaperConfig::default()
            },
            TransientShaperError::InvalidMix,
        ),
    ];

    for (cfg, expected) in cases {
        assert_eq!(TransientShaper::new(cfg).err(), Some(expected));
        let display_text = format!("{expected}");
        assert!(!display_text.is_empty());
    }
}

#[test]
fn unity_config_preserves_moderate_signal() {
    let mut shaper = build_default_shaper();
    for i in 0..256 {
        let input = if i % 2 == 0 { 0.35 } else { -0.35 };
        let output = shaper.process_sample(input);
        assert!((output - input).abs() < 1.0e-5);
    }
    let tel = shaper.telemetry();
    assert_eq!(tel.processed_samples, 256);
    assert!(tel.applied_gain_db.abs() < 1.0e-5);
}

#[test]
fn positive_attack_boosts_transient_onset() {
    let cfg = TransientShaperConfig {
        attack_gain_db: 12.0,
        sustain_gain_db: 0.0,
        soft_clip: false,
        ..TransientShaperConfig::default()
    };
    let mut shaper = build_shaper(cfg);
    let mut max_output = 0.0_f32;
    for _ in 0..128 {
        let out = shaper.process_sample(0.2);
        if out > max_output {
            max_output = out;
        }
    }
    let tel = shaper.telemetry();
    assert!(max_output > 0.25);
    assert!(tel.fast_env >= tel.slow_env);
    assert!(tel.attack_activity > 0.0);
}

#[test]
fn positive_sustain_boosts_decay_tail() {
    let cfg = TransientShaperConfig {
        attack_gain_db: 0.0,
        sustain_gain_db: 12.0,
        soft_clip: false,
        ..TransientShaperConfig::default()
    };
    let mut shaper = build_shaper(cfg);
    for _ in 0..4_800 {
        let _ = shaper.process_sample(0.4);
    }
    let mut tail_out = 0.0_f32;
    for _ in 0..2_400 {
        tail_out = shaper.process_sample(0.05);
    }
    let tel = shaper.telemetry();
    assert!(tail_out > 0.06);
    assert!(tel.fast_env < tel.slow_env);
    assert!(tel.sustain_activity > 0.0);
    assert!(tel.applied_gain_db > 0.0);
}

#[test]
fn negative_attack_attenuates_sharp_onset() {
    let cfg = TransientShaperConfig {
        attack_gain_db: -12.0,
        sustain_gain_db: 0.0,
        soft_clip: false,
        ..TransientShaperConfig::default()
    };
    let mut shaper = build_shaper(cfg);
    let mut min_after_warmup = 1.0_f32;
    for i in 0..64 {
        let out = shaper.process_sample(0.3);
        if i >= 12 && out < min_after_warmup {
            min_after_warmup = out;
        }
    }
    assert!(min_after_warmup < 0.25);
}

#[test]
fn stereo_processing_links_detector_and_checks_length() {
    let cfg = TransientShaperConfig {
        attack_gain_db: 9.0,
        soft_clip: false,
        ..TransientShaperConfig::default()
    };
    let mut shaper = build_shaper(cfg);
    let mut left = [0.0_f32; 64];
    let mut right = [0.25_f32; 64];
    let res = shaper.process_stereo_in_place(&mut left, &mut right);
    assert_eq!(res, Ok(()));
    assert!(right[32] > 0.28);
    assert_eq!(left[32], 0.0);

    let mut short_right = [0.1_f32; 32];
    let mismatch = shaper.process_stereo_in_place(&mut left, &mut short_right);
    assert_eq!(mismatch, Err(TransientShaperError::MismatchedStereoLength));
}

#[test]
fn non_finite_inputs_are_sanitized_and_reset_clears_state() {
    let mut shaper = build_default_shaper();
    assert_eq!(shaper.process_sample(f32::NAN), 0.0);
    assert_eq!(shaper.process_sample(f32::INFINITY), 0.0);
    assert_eq!(shaper.process_sample(f32::NEG_INFINITY), 0.0);
    let _ = shaper.process_sample(0.5);
    assert!(shaper.telemetry().fast_env > 0.0);

    shaper.reset();
    let tel = shaper.telemetry();
    assert_eq!(tel.fast_env, 0.0);
    assert_eq!(tel.slow_env, 0.0);
    assert_eq!(tel.diff_env, 0.0);
    assert_eq!(tel.attack_activity, 0.0);
    assert_eq!(tel.sustain_activity, 0.0);
    assert_eq!(tel.applied_gain_db, 0.0);
    assert_eq!(tel.applied_gain_linear, 1.0);
    assert_eq!(tel.processed_samples, 0);
}

#[test]
fn dry_wet_mix_zero_outputs_exact_dry_signal() {
    let cfg = TransientShaperConfig {
        attack_gain_db: 18.0,
        sustain_gain_db: -18.0,
        mix: 0.0,
        ..TransientShaperConfig::default()
    };
    let mut shaper = build_shaper(cfg);
    for i in 0..100 {
        let input = (i as f32) * 0.005;
        assert_eq!(shaper.process_sample(input), input);
    }
}

#[test]
fn math_helpers_and_soft_clip_behave_accurately() {
    assert!((exp_f32(0.0) - 1.0).abs() < 1.0e-6);
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-6);
    assert!((db_to_linear(6.0206) - 2.0).abs() < 1.0e-2);
    assert!((tanh_f32(0.0)).abs() < 1.0e-6);
    assert!(tanh_f32(12.0) == 1.0);
    assert!(tanh_f32(-12.0) == -1.0);

    let cfg = TransientShaperConfig {
        output_gain_db: 24.0,
        soft_clip: true,
        ..TransientShaperConfig::default()
    };
    let mut shaper = build_shaper(cfg);
    let out = shaper.process_sample(0.95);
    assert!(out <= 1.0);
    assert!(out > 0.9);
}

#[test]
fn mono_buffer_and_update_config_work() {
    let mut shaper = build_default_shaper();
    let mut buf = [0.1_f32; 64];
    shaper.process_mono_in_place(&mut buf);
    assert_eq!(shaper.telemetry().processed_samples, 64);

    let next_cfg = TransientShaperConfig {
        sample_rate_hz: 96_000.0,
        attack_gain_db: 6.0,
        ..TransientShaperConfig::default()
    };
    assert_eq!(shaper.update_config(next_cfg), Ok(()));
    assert_eq!(shaper.config().sample_rate_hz, 96_000.0);
}

use super::{
    GateState, NoiseGateConfig, NoiseGateError, NoiseGateHysteresisDsp, db_to_linear, linear_to_db,
    max_lookahead_samples, max_sample_rate_hz, min_sample_rate_hz, one_pole_coeff_from_ms,
    spectral_band_count,
};

#[test]
fn default_config_and_limits_are_valid() {
    let cfg = NoiseGateConfig::default();
    assert_eq!(cfg.validate(), Ok(()));
    assert_eq!(max_lookahead_samples(), 256);
    assert_eq!(spectral_band_count(), 8);
    assert!((min_sample_rate_hz() - 8_000.0).abs() < 1e-3);
    assert!((max_sample_rate_hz() - 384_000.0).abs() < 1e-3);
    assert!((cfg.hysteresis_db() - 6.0).abs() < 1e-4);
}

#[test]
fn config_validation_reports_chinese_errors() {
    let base = NoiseGateConfig::default();

    let bad_cases = [
        (
            NoiseGateConfig {
                sample_rate_hz: 4_000.0,
                ..base
            },
            NoiseGateError::InvalidSampleRate,
        ),
        (
            NoiseGateConfig {
                open_threshold_db: 5.0,
                ..base
            },
            NoiseGateError::InvalidThresholdRange,
        ),
        (
            NoiseGateConfig {
                open_threshold_db: -45.0,
                close_threshold_db: -30.0,
                ..base
            },
            NoiseGateError::HysteresisOrderInverted,
        ),
        (
            NoiseGateConfig {
                attack_ms: 0.01,
                ..base
            },
            NoiseGateError::InvalidAttackMs,
        ),
        (
            NoiseGateConfig {
                hold_ms: -1.0,
                ..base
            },
            NoiseGateError::InvalidHoldMs,
        ),
        (
            NoiseGateConfig {
                release_ms: 0.5,
                ..base
            },
            NoiseGateError::InvalidReleaseMs,
        ),
        (
            NoiseGateConfig {
                floor_db: -120.0,
                ..base
            },
            NoiseGateError::InvalidFloorDb,
        ),
        (
            NoiseGateConfig {
                lookahead_samples: 512,
                ..base
            },
            NoiseGateError::InvalidLookaheadSamples,
        ),
        (
            NoiseGateConfig {
                knee_db: 30.0,
                ..base
            },
            NoiseGateError::InvalidKneeDb,
        ),
        (
            NoiseGateConfig {
                sidechain_hpf_hz: 10.0,
                ..base
            },
            NoiseGateError::InvalidSidechainHpf,
        ),
        (
            NoiseGateConfig {
                sidechain_lpf_hz: 200.0,
                ..base
            },
            NoiseGateError::InvalidSidechainLpf,
        ),
        (
            NoiseGateConfig {
                sidechain_hpf_hz: 1_500.0,
                sidechain_lpf_hz: 1_000.0,
                ..base
            },
            NoiseGateError::SidechainBandInverted,
        ),
        (
            NoiseGateConfig {
                spectral_oversubtract: 0.2,
                ..base
            },
            NoiseGateError::InvalidSpectralOversubtract,
        ),
        (
            NoiseGateConfig {
                spectral_smoothing: 1.0,
                ..base
            },
            NoiseGateError::InvalidSpectralSmoothing,
        ),
        (
            NoiseGateConfig {
                spectral_floor_db: -80.0,
                ..base
            },
            NoiseGateError::InvalidSpectralFloorDb,
        ),
    ];

    for (cfg, expected) in bad_cases {
        assert_eq!(cfg.validate(), Err(expected));
        assert!(!expected.message_zh().is_empty());
        assert!(expected.message_zh().chars().any(|c| !c.is_ascii()));
    }
    assert!(
        NoiseGateError::BufferLengthMismatch
            .message_zh()
            .chars()
            .any(|c| !c.is_ascii())
    );
    assert!(
        NoiseGateError::InvalidNoiseProfileSample
            .message_zh()
            .chars()
            .any(|c| !c.is_ascii())
    );
}

#[test]
fn gate_state_labels_are_chinese() {
    let states = [
        GateState::Closed,
        GateState::Attacking,
        GateState::Open,
        GateState::Holding,
        GateState::Releasing,
    ];
    for state in states {
        let label = state.label_zh();
        assert!(!label.is_empty());
        assert!(label.chars().any(|c| !c.is_ascii()));
    }
}

#[test]
fn db_linear_conversions_round_trip() {
    assert!((db_to_linear(0.0) - 1.0).abs() < 1e-4);
    assert!((db_to_linear(-6.0) - 0.501_187).abs() < 5e-4);
    assert!((db_to_linear(-20.0) - 0.1).abs() < 5e-4);
    assert!((db_to_linear(-60.0) - 0.001).abs() < 5e-5);
    assert_eq!(db_to_linear(-120.0), 0.0);
    assert_eq!(db_to_linear(f32::NAN), 0.0);

    for db in [-60.0_f32, -40.0, -24.0, -12.0, -6.0, -1.0, 0.0] {
        let lin = db_to_linear(db);
        let back = linear_to_db(lin);
        assert!((back - db).abs() < 0.05);
    }

    assert_eq!(linear_to_db(0.0), -120.0);
    assert_eq!(linear_to_db(f32::INFINITY), -120.0);
    let coeff = one_pole_coeff_from_ms(10.0, 48_000.0);
    assert!(coeff > 0.99 && coeff < 1.0);
    assert_eq!(one_pole_coeff_from_ms(0.0, 48_000.0), 0.0);
}

#[test]
fn hysteresis_state_machine_opens_holds_and_closes() {
    let cfg = NoiseGateConfig {
        sample_rate_hz: 48_000.0,
        open_threshold_db: -20.0,
        close_threshold_db: -32.0,
        attack_ms: 0.5,
        hold_ms: 5.0,
        release_ms: 10.0,
        floor_db: -60.0,
        lookahead_samples: 0,
        knee_db: 0.0,
        sidechain_hpf_hz: 0.0,
        sidechain_lpf_hz: 0.0,
        spectral_gate_enabled: false,
        ..NoiseGateConfig::default()
    };
    let mut dsp = match NoiseGateHysteresisDsp::new(cfg) {
        Ok(engine) => engine,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };

    let mid_level = db_to_linear(-26.0);
    for _ in 0..400 {
        let _ = dsp.process_sample_mono(mid_level);
    }
    assert_eq!(dsp.telemetry().state, GateState::Closed);

    let loud_level = db_to_linear(-10.0);
    for _ in 0..800 {
        let _ = dsp.process_sample_mono(loud_level);
    }
    assert_eq!(dsp.telemetry().state, GateState::Open);
    assert!(dsp.telemetry().open_transitions >= 1);

    for _ in 0..600 {
        let _ = dsp.process_sample_mono(mid_level);
    }
    assert_eq!(dsp.telemetry().state, GateState::Open);

    let quiet_level = db_to_linear(-50.0);
    for _ in 0..100 {
        let _ = dsp.process_sample_mono(quiet_level);
    }
    assert!(matches!(
        dsp.telemetry().state,
        GateState::Open | GateState::Holding
    ));

    for _ in 0..4_500 {
        let _ = dsp.process_sample_mono(quiet_level);
    }
    assert!(matches!(
        dsp.telemetry().state,
        GateState::Releasing | GateState::Closed
    ));
    assert!(dsp.telemetry().close_transitions >= 1);
}

#[test]
fn spectral_gate_attenuates_noise_and_passes_signal() {
    let cfg = NoiseGateConfig {
        sample_rate_hz: 48_000.0,
        open_threshold_db: -80.0,
        close_threshold_db: -85.0,
        attack_ms: 0.2,
        hold_ms: 20.0,
        release_ms: 10.0,
        floor_db: -80.0,
        lookahead_samples: 0,
        knee_db: 0.0,
        sidechain_hpf_hz: 0.0,
        sidechain_lpf_hz: 0.0,
        spectral_gate_enabled: true,
        spectral_oversubtract: 2.0,
        spectral_smoothing: 0.7,
        spectral_floor_db: -24.0,
        stereo_link: true,
    };
    let mut dsp = match NoiseGateHysteresisDsp::new(cfg) {
        Ok(engine) => engine,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };

    let noise_profile = [db_to_linear(-30.0); 8];
    assert_eq!(dsp.set_noise_profile(&noise_profile), Ok(()));
    assert_eq!(dsp.noise_profile()[0], noise_profile[0]);

    let mut bad_profile = noise_profile;
    bad_profile[3] = -0.1;
    assert_eq!(
        dsp.set_noise_profile(&bad_profile),
        Err(NoiseGateError::InvalidNoiseProfileSample)
    );

    let quiet = db_to_linear(-42.0);
    let mut quiet_energy = 0.0_f32;
    for i in 0..4_000 {
        let sign = if (i % 2) == 0 { 1.0 } else { -1.0 };
        let y = dsp.process_sample_mono(quiet * sign);
        if i >= 2_500 {
            quiet_energy += y * y;
        }
    }
    let avg_in_energy = quiet * quiet * 1_500.0;
    assert!(quiet_energy < avg_in_energy * 0.25);

    let loud = db_to_linear(-6.0);
    let mut loud_out_peak = 0.0_f32;
    for i in 0..3_000 {
        let sign = if (i % 8) < 4 { 1.0 } else { -1.0 };
        let y = dsp.process_sample_mono(loud * sign);
        if i >= 2_000 {
            let ay = y.abs();
            if ay > loud_out_peak {
                loud_out_peak = ay;
            }
        }
    }
    assert!(loud_out_peak > loud * 0.6);

    dsp.reset_noise_profile();
    assert!((dsp.noise_profile()[0] - db_to_linear(-54.0)).abs() < 1e-4);
}

#[test]
fn noise_learn_updates_profile() {
    let cfg = NoiseGateConfig::default();
    let mut dsp = match NoiseGateHysteresisDsp::new(cfg) {
        Ok(engine) => engine,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };
    let initial = dsp.noise_profile()[0];
    dsp.set_noise_learn(true);
    assert!(dsp.is_noise_learning());
    for i in 0..2_000 {
        let s = if (i % 2) == 0 { 0.02 } else { -0.02 };
        let _ = dsp.process_sample_mono(s);
    }
    let learned = dsp.noise_profile()[7];
    assert!(learned > initial);
    assert!(dsp.telemetry().is_learning);
    dsp.set_noise_learn(false);
    assert!(!dsp.is_noise_learning());
}

#[test]
fn bypass_sidechain_and_sanitization_behave_safely() {
    let cfg = NoiseGateConfig {
        lookahead_samples: 8,
        sidechain_hpf_hz: 0.0,
        sidechain_lpf_hz: 0.0,
        spectral_gate_enabled: false,
        ..NoiseGateConfig::default()
    };
    let mut dsp = match NoiseGateHysteresisDsp::new(cfg) {
        Ok(engine) => engine,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };

    dsp.set_bypassed(true);
    assert!(dsp.is_bypassed());
    assert!((dsp.process_sample_mono(0.25) - 0.25).abs() < 1e-6);
    assert_eq!(dsp.process_sample_mono(f32::NAN), 0.0);
    assert_eq!(dsp.process_sample_mono(f32::INFINITY), 0.0);
    assert!(dsp.telemetry().sanitized_events >= 2);
    dsp.set_bypassed(false);

    let mut out = [0.0_f32; 4];
    let err = dsp.process_block_mono(&[0.1; 3], &mut out);
    assert_eq!(err, Err(NoiseGateError::BufferLengthMismatch));

    let sc_out = dsp.process_sample_with_sidechain_mono(0.5, 0.0);
    assert!(sc_out.is_finite());
}

#[test]
fn stereo_processing_is_deterministic_and_checks_lengths() {
    let cfg = NoiseGateConfig::default();
    let mut a = match NoiseGateHysteresisDsp::new(cfg) {
        Ok(engine) => engine,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };
    let mut b = match NoiseGateHysteresisDsp::new(cfg) {
        Ok(engine) => engine,
        Err(err) => {
            assert_eq!(err.message_zh(), "");
            return;
        }
    };

    let mut l_in = [0.0_f32; 128];
    let mut r_in = [0.0_f32; 128];
    for i in 0..128 {
        let phase = (i as f32) * 0.1;
        l_in[i] = if (i % 16) < 8 { 0.2 } else { -0.2 } + phase * 0.001;
        r_in[i] = if (i % 16) < 8 { -0.15 } else { 0.15 };
    }

    let mut l_out_a = [0.0_f32; 128];
    let mut r_out_a = [0.0_f32; 128];
    let mut l_out_b = [0.0_f32; 128];
    let mut r_out_b = [0.0_f32; 128];

    assert_eq!(
        a.process_block_stereo(&l_in, &r_in, &mut l_out_a, &mut r_out_a),
        Ok(())
    );
    assert_eq!(
        b.process_block_stereo(&l_in, &r_in, &mut l_out_b, &mut r_out_b),
        Ok(())
    );
    assert_eq!(l_out_a, l_out_b);
    assert_eq!(r_out_a, r_out_b);

    let mut short = [0.0_f32; 64];
    assert_eq!(
        a.process_block_stereo(&l_in, &r_in, &mut short, &mut r_out_a),
        Err(NoiseGateError::BufferLengthMismatch)
    );
    assert_eq!(a.set_config(cfg), Ok(()));
    a.reset();
    assert_eq!(a.telemetry().state, GateState::Closed);
}

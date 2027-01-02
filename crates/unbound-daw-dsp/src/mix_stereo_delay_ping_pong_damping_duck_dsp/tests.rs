use super::*;

#[test]
fn test_default_config_is_valid() {
    let cfg = PingPongDampingDuckConfig::default();
    assert_eq!(cfg.validate(), Ok(()));
    let dsp = PingPongDampingDuckDsp::new(cfg);
    assert!(dsp.is_ok());
}

#[test]
fn test_validation_errors_are_chinese() {
    let mut cfg = PingPongDampingDuckConfig::default();
    cfg.sample_rate_hz = 100.0;
    let err = match PingPongDampingDuckDsp::new(cfg) {
        Err(e) => e,
        Ok(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(err, DelayError::InvalidSampleRate);
    assert!(format!("{err}").contains("采样率"));

    cfg = PingPongDampingDuckConfig::default();
    cfg.feedback = 1.05;
    assert_eq!(cfg.validate(), Err(DelayError::InvalidFeedback));

    cfg = PingPongDampingDuckConfig::default();
    cfg.damping_cutoff_hz = cfg.sample_rate_hz * 0.5;
    assert_eq!(cfg.validate(), Err(DelayError::InvalidDampingCutoff));

    cfg = PingPongDampingDuckConfig::default();
    cfg.sync_mode = DelaySyncMode::TempoSync {
        bpm: 10.0,
        left: SyncDivision::Quarter,
        right: SyncDivision::Eighth,
    };
    assert_eq!(cfg.validate(), Err(DelayError::InvalidTempo));

    cfg = PingPongDampingDuckConfig::default();
    cfg.duck_attack_ms = 0.0;
    assert_eq!(cfg.validate(), Err(DelayError::InvalidDuckTime));

    cfg = PingPongDampingDuckConfig::default();
    cfg.input_pan = 1.5;
    assert_eq!(cfg.validate(), Err(DelayError::InvalidInputPan));
}

#[test]
fn test_tempo_sync_divisions() {
    let ms_quarter = SyncDivision::Quarter.delay_ms(120.0);
    assert_eq!(ms_quarter, Ok(500.0));
    let ms_eighth_dotted = SyncDivision::EighthDotted.delay_ms(120.0);
    assert_eq!(ms_eighth_dotted, Ok(375.0));
    let ms_sixteenth = SyncDivision::Sixteenth.delay_ms(120.0);
    assert_eq!(ms_sixteenth, Ok(125.0));
}

#[test]
fn test_ping_pong_alternates_left_and_right() {
    let cfg = PingPongDampingDuckConfig {
        sample_rate_hz: 48_000.0,
        sync_mode: DelaySyncMode::FreeMs {
            left_ms: 1.0,
            right_ms: 1.0,
        },
        feedback: 0.7,
        damping_cutoff_hz: 20_000.0,
        mix: 1.0,
        stereo_width: 1.0,
        input_pan: -1.0,
        duck_enabled: false,
        duck_threshold: 0.2,
        duck_depth: 0.0,
        duck_attack_ms: 5.0,
        duck_release_ms: 50.0,
    };
    let mut dsp = match PingPongDampingDuckDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let delay_len = 48usize;
    let first = match dsp.process_sample(1.0, 1.0) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(first.left, 0.0);
    assert_eq!(first.right, 0.0);

    let mut echo1_l = 0.0;
    let mut echo1_r = 0.0;
    let mut echo2_l = 0.0;
    let mut echo2_r = 0.0;

    let mut n = 1usize;
    while n <= delay_len * 3 {
        let frame = match dsp.process_sample(0.0, 0.0) {
            Ok(f) => f,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        if n == delay_len {
            echo1_l = frame.left;
            echo1_r = frame.right;
        } else if n == delay_len * 2 {
            echo2_l = frame.left;
            echo2_r = frame.right;
        }
        n += 1;
    }

    assert!(echo1_l > 0.5);
    assert!(echo1_r.abs() < 1.0e-5);
    assert!(echo2_r > 0.2);
    assert!(echo2_l.abs() < 1.0e-5);
}

#[test]
fn test_high_frequency_damping_attenuates_more_than_low_cutoff() {
    let measure = |cutoff: f32| -> f32 {
        let cfg = PingPongDampingDuckConfig {
            sample_rate_hz: 48_000.0,
            sync_mode: DelaySyncMode::FreeMs {
                left_ms: 0.5,
                right_ms: 0.5,
            },
            feedback: 0.85,
            damping_cutoff_hz: cutoff,
            mix: 1.0,
            stereo_width: 1.0,
            input_pan: -1.0,
            duck_enabled: false,
            duck_threshold: 0.2,
            duck_depth: 0.0,
            duck_attack_ms: 5.0,
            duck_release_ms: 50.0,
        };
        let mut dsp = match PingPongDampingDuckDsp::new(cfg) {
            Ok(d) => d,
            Err(_) => {
                assert!(false);
                return 0.0;
            }
        };
        let mut energy = 0.0f32;
        let mut i = 0usize;
        while i < 600 {
            let inp = if i == 0 { 1.0 } else { 0.0 };
            let f = match dsp.process_sample(inp, inp) {
                Ok(v) => v,
                Err(_) => {
                    assert!(false);
                    return 0.0;
                }
            };
            energy += f.left * f.left + f.right * f.right;
            i += 1;
        }
        energy
    };

    let bright_energy = measure(18_000.0);
    let dark_energy = measure(600.0);
    assert!(dark_energy < bright_energy);
}

#[test]
fn test_ducking_envelope_reduces_wet_gain_and_recovers() {
    let cfg = PingPongDampingDuckConfig {
        sample_rate_hz: 48_000.0,
        sync_mode: DelaySyncMode::FreeMs {
            left_ms: 1.0,
            right_ms: 1.0,
        },
        feedback: 0.5,
        damping_cutoff_hz: 6_000.0,
        mix: 1.0,
        stereo_width: 1.0,
        input_pan: 0.0,
        duck_enabled: true,
        duck_threshold: 0.1,
        duck_depth: 0.8,
        duck_attack_ms: 2.0,
        duck_release_ms: 10.0,
    };
    let mut dsp = match PingPongDampingDuckDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut ducked_gain = 1.0f32;
    let mut i = 0usize;
    while i < 1500 {
        let frame = match dsp.process_sample_sidechain(0.0, 0.0, 0.9, 0.9) {
            Ok(f) => f,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        ducked_gain = frame.wet_gain;
        i += 1;
    }
    assert!(ducked_gain < 0.5);

    let mut recovered_gain = 0.0f32;
    let mut j = 0usize;
    while j < 4000 {
        let frame = match dsp.process_sample_sidechain(0.0, 0.0, 0.0, 0.0) {
            Ok(f) => f,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        recovered_gain = frame.wet_gain;
        j += 1;
    }
    assert!(recovered_gain > 0.95);
}

#[test]
fn test_stereo_width_zero_collapses_wet_to_mono() {
    let cfg = PingPongDampingDuckConfig {
        sample_rate_hz: 48_000.0,
        sync_mode: DelaySyncMode::FreeMs {
            left_ms: 1.0,
            right_ms: 1.0,
        },
        feedback: 0.5,
        damping_cutoff_hz: 12_000.0,
        mix: 1.0,
        stereo_width: 0.0,
        input_pan: -1.0,
        duck_enabled: false,
        duck_threshold: 0.2,
        duck_depth: 0.0,
        duck_attack_ms: 5.0,
        duck_release_ms: 50.0,
    };
    let mut dsp = match PingPongDampingDuckDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut i = 0usize;
    while i < 200 {
        let inp = if i == 0 { 1.0 } else { 0.0 };
        let frame = match dsp.process_sample(inp, inp) {
            Ok(f) => f,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!((frame.left - frame.right).abs() < 1.0e-6);
        i += 1;
    }
}

#[test]
fn test_block_processing_and_reset() {
    let cfg = PingPongDampingDuckConfig {
        sample_rate_hz: 48_000.0,
        sync_mode: DelaySyncMode::FreeMs {
            left_ms: 0.5,
            right_ms: 0.5,
        },
        feedback: 0.6,
        damping_cutoff_hz: 5_000.0,
        mix: 0.5,
        stereo_width: 1.0,
        input_pan: -0.5,
        duck_enabled: true,
        duck_threshold: 0.1,
        duck_depth: 0.5,
        duck_attack_ms: 5.0,
        duck_release_ms: 50.0,
    };
    let mut dsp = match PingPongDampingDuckDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut left = [0.0f32; 64];
    let mut right = [0.0f32; 64];
    left[0] = 0.8;
    right[0] = 0.8;
    assert_eq!(dsp.process_block(&mut left, &mut right), Ok(()));
    assert!((left[0] - 0.4).abs() < 1.0e-5);
    assert!(left[24].abs() > 0.01);

    let mut short = [0.0f32; 4];
    assert_eq!(
        dsp.process_block(&mut left, &mut short),
        Err(DelayError::LengthMismatch)
    );

    dsp.reset();
    let frame = match dsp.process_sample(0.0, 0.0) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(frame.left, 0.0);
    assert_eq!(frame.right, 0.0);
    assert_eq!(frame.wet_gain, 1.0);
}

#[test]
fn test_rejects_non_finite_input() {
    let mut dsp = match PingPongDampingDuckDsp::new(PingPongDampingDuckConfig::default()) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        dsp.process_sample(f32::NAN, 0.0),
        Err(DelayError::InvalidInput)
    );
    assert_eq!(
        dsp.process_sample_sidechain(0.0, 0.0, f32::INFINITY, 0.0),
        Err(DelayError::InvalidInput)
    );
}

#[test]
fn test_exp_neg_approx_accuracy() {
    assert!((exp_neg_approx(0.0) - 1.0).abs() < 1.0e-6);
    assert!((exp_neg_approx(1.0) - core::f32::consts::E.recip()).abs() < 1.0e-5);
    assert_eq!(exp_neg_approx(30.0), 0.0);
}

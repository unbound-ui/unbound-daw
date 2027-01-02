use super::*;

#[test]
fn test_default_config_and_validation() {
    let cfg = HkCrossoverConfig::default();
    assert!(cfg.validate().is_ok());

    let mut bad_sr = cfg;
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(bad_sr.validate(), Err(HorbachKeeleError::InvalidSampleRate));

    let mut even_taps = cfg;
    even_taps.tap_count = 64;
    assert_eq!(
        even_taps.validate(),
        Err(HorbachKeeleError::InvalidTapCount)
    );

    let mut bad_order = cfg;
    bad_order.crossover_hz = [2_000.0, 1_000.0, 8_000.0];
    assert_eq!(
        bad_order.validate(),
        Err(HorbachKeeleError::UnorderedCrossoverFrequencies)
    );

    let mut bad_fc = cfg;
    bad_fc.crossover_hz[0] = 5.0;
    assert_eq!(
        bad_fc.validate(),
        Err(HorbachKeeleError::InvalidCrossoverFrequency)
    );

    let mut nan_cfg = cfg;
    nan_cfg.transition_ratio = f64::NAN;
    assert_eq!(
        nan_cfg.validate(),
        Err(HorbachKeeleError::NonFiniteParameter)
    );
}

#[test]
fn test_chinese_error_messages_non_empty() {
    let errors = [
        HorbachKeeleError::InvalidSampleRate,
        HorbachKeeleError::InvalidTapCount,
        HorbachKeeleError::InvalidCrossoverFrequency,
        HorbachKeeleError::UnorderedCrossoverFrequencies,
        HorbachKeeleError::InvalidTransitionRatio,
        HorbachKeeleError::InvalidKaiserBeta,
        HorbachKeeleError::InvalidSharpness,
        HorbachKeeleError::InvalidBandIndex,
        HorbachKeeleError::InvalidGainDb,
        HorbachKeeleError::NonFiniteParameter,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn test_exact_linear_phase_symmetry_and_reconstruction() {
    let shapes = [
        HkTransitionShape::RaisedCosine,
        HkTransitionShape::CubicHermite,
        HkTransitionShape::QuinticSmooth,
        HkTransitionShape::HorbachKeeleSharp,
    ];
    let modes = [
        HkBandMode::TwoWay,
        HkBandMode::ThreeWay,
        HkBandMode::FourWay,
    ];

    for mode in modes {
        for shape in shapes {
            let cfg = HkCrossoverConfig {
                sample_rate_hz: 48_000.0,
                tap_count: 127,
                mode,
                crossover_hz: [200.0, 2_000.0, 8_000.0],
                transition_ratio: 0.35,
                shape,
                kaiser_beta: 6.0,
                sharpness: 6.0,
            };
            let dsp = match HorbachKeeleCrossover::new(cfg) {
                Ok(v) => v,
                Err(e) => {
                    assert!(false, "初始化失败: {e}");
                    return;
                }
            };
            let err = dsp.reconstruction_impulse_error();
            assert!(err < 1.0e-12, "重构误差过大: {err}");

            let bands = mode.band_count();
            let taps = cfg.tap_count;
            let mut b = 0;
            while b < bands {
                let kernel = match dsp.band_kernel(b) {
                    Ok(k) => k,
                    Err(e) => {
                        assert!(false, "获取滤波核失败: {e}");
                        return;
                    }
                };
                assert_eq!(kernel.len(), taps);
                let mut i = 0;
                while i < taps / 2 {
                    let diff = (kernel[i] - kernel[taps - 1 - i]).abs();
                    assert!(diff < 1.0e-12, "线性相位对称性破坏: {diff}");
                    i += 1;
                }
                b += 1;
            }
        }
    }
}

#[test]
fn test_frequency_separation_and_dc_unity() {
    let cfg = HkCrossoverConfig {
        sample_rate_hz: 48_000.0,
        tap_count: 127,
        mode: HkBandMode::TwoWay,
        crossover_hz: [1_000.0, 4_000.0, 10_000.0],
        transition_ratio: 0.30,
        shape: HkTransitionShape::RaisedCosine,
        kaiser_beta: 6.5,
        sharpness: 6.0,
    };
    let dsp = match HorbachKeeleCrossover::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let low_dc = dsp.magnitude_response(0, 0.0).unwrap_or(0.0);
    let high_dc = dsp.magnitude_response(1, 0.0).unwrap_or(1.0);
    assert!((low_dc - 1.0).abs() < 1.0e-9);
    assert!(high_dc < 1.0e-9);

    let low_hi_db = dsp.magnitude_response_db(0, 10_000.0).unwrap_or(0.0);
    let high_hi_db = dsp.magnitude_response_db(1, 10_000.0).unwrap_or(-100.0);
    assert!(low_hi_db < -40.0, "低通高频衰减不足: {low_hi_db}");
    assert!(high_hi_db.abs() < 0.2, "高通高频偏离 0 dB: {high_hi_db}");

    let low_at_fc = dsp.magnitude_response(0, 1_000.0).unwrap_or(0.0);
    let high_at_fc = dsp.magnitude_response(1, 1_000.0).unwrap_or(0.0);
    assert!(
        (low_at_fc + high_at_fc - 1.0).abs() < 0.05,
        "分频点幅度互补误差过大: low={low_at_fc}, high={high_at_fc}"
    );
}

#[test]
fn test_impulse_processing_matches_delay_and_non_finite_sanitization() {
    let cfg = HkCrossoverConfig {
        sample_rate_hz: 48_000.0,
        tap_count: 63,
        mode: HkBandMode::ThreeWay,
        crossover_hz: [300.0, 3_000.0, 10_000.0],
        transition_ratio: 0.35,
        shape: HkTransitionShape::QuinticSmooth,
        kaiser_beta: 5.5,
        sharpness: 6.0,
    };
    let mut dsp = match HorbachKeeleCrossover::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let delay = dsp.group_delay_samples();
    assert_eq!(delay, 31);

    let mut input = [0.0_f32; 96];
    let mut output = [0.0_f32; 96];
    input[0] = 1.0;
    dsp.process_block_sum(&input, &mut output);

    let mut n = 0;
    while n < output.len() {
        let expected = if n == delay { 1.0 } else { 0.0 };
        assert!((output[n] - expected).abs() < 1.0e-5, "采样 {n} 偏差过大");
        n += 1;
    }

    let _ = dsp.process_sample_sum(f32::NAN);
    let _ = dsp.process_sample_sum(f32::INFINITY);
    let tel = dsp.telemetry();
    assert_eq!(tel.sanitized_samples, 2);
    assert_eq!(tel.processed_samples, 98);
}

#[test]
fn test_band_mix_controls_solo_mute_and_invert() {
    let cfg = HkCrossoverConfig::default();
    let mut dsp = match HorbachKeeleCrossover::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    assert!(
        dsp.set_band_control(
            1,
            BandMixControl {
                gain_db: 0.0,
                muted: false,
                solo: true,
                invert_phase: false,
            },
        )
        .is_ok()
    );
    let out = dsp.process_sample_bands(1.0);
    assert_eq!(out[0], 0.0);
    assert_eq!(out[2], 0.0);

    dsp.reset();
    assert!(
        dsp.set_band_control(
            1,
            BandMixControl {
                gain_db: 0.0,
                muted: true,
                solo: false,
                invert_phase: false,
            },
        )
        .is_ok()
    );
    let out_muted = dsp.process_sample_bands(1.0);
    assert_eq!(out_muted[1], 0.0);

    assert_eq!(
        dsp.set_band_control(3, BandMixControl::default()),
        Err(HorbachKeeleError::InvalidBandIndex)
    );
}

#[test]
fn test_stereo_processor_symmetry() {
    let cfg = HkCrossoverConfig::default();
    let mut stereo = match HorbachKeeleCrossoverStereo::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "立体声初始化失败: {e}");
            return;
        }
    };

    let (l_sum, r_sum) = stereo.process_frame_sum(0.5, -0.5);
    assert!((l_sum + r_sum).abs() < 1.0e-6);
    assert_eq!(stereo.telemetry_left().processed_samples, 1);
    assert_eq!(stereo.telemetry_right().processed_samples, 1);
}

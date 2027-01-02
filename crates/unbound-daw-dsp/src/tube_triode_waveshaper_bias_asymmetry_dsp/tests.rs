use super::{
    StereoTubeTriodeWaveshaper, TubeTriodeChannelProcessor, TubeTriodeConfig, TubeTriodeError,
    TubeTriodeProfile, TubeTriodeWaveshaper, db_to_linear, exp_approx, tanh_approx,
};

const PI: f32 = 3.141_592_7;
const TWO_PI: f32 = 6.283_185_5;

fn sin_approx(angle: f32) -> f32 {
    let mut x = angle % TWO_PI;
    if x > PI {
        x -= TWO_PI;
    } else if x < -PI {
        x += TWO_PI;
    }
    if x > PI * 0.5 {
        x = PI - x;
    } else if x < -PI * 0.5 {
        x = -PI - x;
    }
    let x2 = x * x;
    x * (1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 / 5040.0)))
}

fn cos_approx(angle: f32) -> f32 {
    sin_approx(angle + PI * 0.5)
}

fn sqrt_approx(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = x.max(1.0) * 0.5;
    for _ in 0..16 {
        y = 0.5 * (y + x / y);
    }
    y
}

fn dft_magnitude(samples: &[f32], freq_hz: f32, sample_rate_hz: f32) -> f32 {
    let n = samples.len();
    if n == 0 {
        return 0.0;
    }
    let omega = TWO_PI * freq_hz / sample_rate_hz;
    let mut re = 0.0_f32;
    let mut im = 0.0_f32;
    for (idx, &s) in samples.iter().enumerate() {
        let phase = omega * (idx as f32);
        re += s * cos_approx(phase);
        im -= s * sin_approx(phase);
    }
    let scale = 2.0 / (n as f32);
    sqrt_approx(re * re + im * im) * scale
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0_f32;
    for &s in samples {
        sum += s * s;
    }
    sqrt_approx(sum / (samples.len() as f32))
}

#[test]
fn config_validation_rejects_out_of_range_values_with_chinese_messages() {
    let base = TubeTriodeConfig::default();
    assert!(base.validate().is_ok());

    let invalid_cases = [
        (
            TubeTriodeConfig {
                sample_rate_hz: 4_000.0,
                ..base
            },
            TubeTriodeError::InvalidSampleRate,
        ),
        (
            TubeTriodeConfig { drive: 0.1, ..base },
            TubeTriodeError::InvalidDrive,
        ),
        (
            TubeTriodeConfig {
                static_bias: -1.5,
                ..base
            },
            TubeTriodeError::InvalidStaticBias,
        ),
        (
            TubeTriodeConfig {
                bias_drift_depth: 1.2,
                ..base
            },
            TubeTriodeError::InvalidBiasDriftDepth,
        ),
        (
            TubeTriodeConfig {
                grid_threshold: 0.9,
                ..base
            },
            TubeTriodeError::InvalidGridThreshold,
        ),
        (
            TubeTriodeConfig {
                bias_attack_ms: 0.05,
                ..base
            },
            TubeTriodeError::InvalidAttackMs,
        ),
        (
            TubeTriodeConfig {
                bias_release_ms: 3_000.0,
                ..base
            },
            TubeTriodeError::InvalidReleaseMs,
        ),
        (
            TubeTriodeConfig {
                even_harmonic_amount: 1.5,
                ..base
            },
            TubeTriodeError::InvalidEvenHarmonicAmount,
        ),
        (
            TubeTriodeConfig {
                odd_harmonic_amount: -0.1,
                ..base
            },
            TubeTriodeError::InvalidOddHarmonicAmount,
        ),
        (
            TubeTriodeConfig {
                asymmetry_ratio: f32::NAN,
                ..base
            },
            TubeTriodeError::InvalidAsymmetryRatio,
        ),
        (
            TubeTriodeConfig {
                pre_aa_cutoff_hz: 24_000.0,
                ..base
            },
            TubeTriodeError::InvalidPreAaCutoffHz,
        ),
        (
            TubeTriodeConfig {
                post_aa_cutoff_hz: 500.0,
                ..base
            },
            TubeTriodeError::InvalidPostAaCutoffHz,
        ),
        (
            TubeTriodeConfig {
                dc_block_cutoff_hz: 120.0,
                ..base
            },
            TubeTriodeError::InvalidDcBlockCutoffHz,
        ),
        (
            TubeTriodeConfig {
                dry_wet_mix: -0.2,
                ..base
            },
            TubeTriodeError::InvalidDryWetMix,
        ),
        (
            TubeTriodeConfig {
                output_trim_db: 30.0,
                ..base
            },
            TubeTriodeError::InvalidOutputTrimDb,
        ),
    ];

    for (cfg, expected) in invalid_cases {
        let err = match cfg.validate() {
            Ok(()) => {
                assert!(false, "预期非法配置应返回错误");
                return;
            }
            Err(e) => e,
        };
        assert_eq!(err, expected);
        assert!(!err.message().is_empty());
        assert!(!err.message().is_ascii());
    }
}

#[test]
fn core_math_helpers_are_accurate_and_bounded() {
    assert!((tanh_approx(0.0) - 0.0).abs() < 1.0e-6);
    assert!((tanh_approx(1.0) - 0.761_594_2).abs() < 1.0e-4);
    assert!((tanh_approx(-1.0) + 0.761_594_2).abs() < 1.0e-4);
    assert!((tanh_approx(10.0) - 1.0).abs() < 1.0e-6);
    assert!((exp_approx(0.0) - 1.0).abs() < 1.0e-5);
    assert!((exp_approx(1.0) - 2.718_281_7).abs() < 2.0e-4);
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-5);
    assert!((db_to_linear(6.0206) - 2.0).abs() < 5.0e-3);
    assert!((db_to_linear(-6.0206) - 0.5).abs() < 5.0e-3);
}

#[test]
fn dynamic_cathode_bias_drift_attacks_under_load_and_recovers_in_silence() {
    let cfg = TubeTriodeConfig {
        sample_rate_hz: 48_000.0,
        drive: 5.0,
        static_bias: -0.15,
        bias_drift_depth: 0.65,
        grid_threshold: 0.05,
        bias_attack_ms: 2.0,
        bias_release_ms: 30.0,
        ..TubeTriodeConfig::default()
    };
    let mut proc = match TubeTriodeChannelProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };

    for idx in 0..2_400 {
        let phase = TWO_PI * 500.0 * (idx as f32) / 48_000.0;
        let _ = proc.process_sample(0.75 * sin_approx(phase));
    }
    let loaded_env = proc.current_bias_envelope();
    let loaded_shift = proc.telemetry().current_bias_shift;
    assert!(loaded_env > 0.25);
    assert!(loaded_shift < -0.15);

    for _ in 0..9_600 {
        let _ = proc.process_sample(0.0);
    }
    let recovered_env = proc.current_bias_envelope();
    let recovered_shift = proc.telemetry().current_bias_shift;
    assert!(recovered_env < loaded_env * 0.05);
    assert!(recovered_shift.abs() < loaded_shift.abs() * 0.05);
}

#[test]
fn even_and_odd_harmonic_ratios_shape_spectrum_as_expected() {
    let sr = 48_000.0_f32;
    let freq = 1_000.0_f32;
    let warmup = 4_800_usize;
    let window = 480_usize;

    let even_cfg = TubeTriodeConfig {
        sample_rate_hz: sr,
        drive: 3.5,
        static_bias: -0.20,
        bias_drift_depth: 0.15,
        even_harmonic_amount: 0.95,
        odd_harmonic_amount: 0.0,
        asymmetry_ratio: 0.80,
        auto_gain_compensate: false,
        ..TubeTriodeConfig::default()
    };
    let mut even_proc = match TubeTriodeChannelProcessor::new(even_cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };
    let mut even_buf = [0.0_f32; 480];
    for idx in 0..(warmup + window) {
        let s = 0.55 * sin_approx(TWO_PI * freq * (idx as f32) / sr);
        let y = even_proc.process_sample(s);
        if idx >= warmup {
            even_buf[idx - warmup] = y;
        }
    }
    let even_h2 = dft_magnitude(&even_buf, 2_000.0, sr);
    let even_h3 = dft_magnitude(&even_buf, 3_000.0, sr);
    assert!(even_h2 > 0.05);
    assert!(even_h2 > even_h3 * 2.0);

    let odd_cfg = TubeTriodeConfig {
        sample_rate_hz: sr,
        drive: 3.5,
        static_bias: 0.0,
        bias_drift_depth: 0.0,
        even_harmonic_amount: 0.0,
        odd_harmonic_amount: 1.0,
        asymmetry_ratio: 0.0,
        auto_gain_compensate: false,
        ..TubeTriodeConfig::default()
    };
    let mut odd_proc = match TubeTriodeChannelProcessor::new(odd_cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };
    let mut odd_buf = [0.0_f32; 480];
    for idx in 0..(warmup + window) {
        let s = 0.55 * sin_approx(TWO_PI * freq * (idx as f32) / sr);
        let y = odd_proc.process_sample(s);
        if idx >= warmup {
            odd_buf[idx - warmup] = y;
        }
    }
    let odd_h2 = dft_magnitude(&odd_buf, 2_000.0, sr);
    let odd_h3 = dft_magnitude(&odd_buf, 3_000.0, sr);
    assert!(odd_h3 > 0.03);
    assert!(odd_h3 > odd_h2 * 10.0);
}

#[test]
fn dc_blocker_removes_asymmetric_rectification_offset() {
    let sr = 48_000.0_f32;
    let mut proc =
        match TubeTriodeChannelProcessor::from_profile(TubeTriodeProfile::AsymmetricVintage, sr) {
            Ok(p) => p,
            Err(e) => {
                assert!(false, "初始化失败: {}", e.message());
                return;
            }
        };

    for idx in 0..16_000 {
        let s = 0.7 * sin_approx(TWO_PI * 1_000.0 * (idx as f32) / sr);
        let _ = proc.process_sample(s);
    }
    let mut sum = 0.0_f32;
    let count = 960_usize;
    for idx in 0..count {
        let s = 0.7 * sin_approx(TWO_PI * 1_000.0 * ((idx + 16_000) as f32) / sr);
        sum += proc.process_sample(s);
    }
    let dc_mean = (sum / (count as f32)).abs();
    assert!(dc_mean < 0.01);
}

#[test]
fn pre_and_post_anti_aliasing_filters_attenuate_near_nyquist_energy() {
    let sr = 48_000.0_f32;
    let cfg = TubeTriodeConfig {
        sample_rate_hz: sr,
        drive: 1.0,
        static_bias: 0.0,
        bias_drift_depth: 0.0,
        even_harmonic_amount: 0.0,
        odd_harmonic_amount: 0.0,
        asymmetry_ratio: 0.0,
        pre_aa_cutoff_hz: 6_000.0,
        post_aa_cutoff_hz: 6_000.0,
        auto_gain_compensate: false,
        ..TubeTriodeConfig::default()
    };
    let mut low_proc = match TubeTriodeChannelProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };
    let mut high_proc = match TubeTriodeChannelProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };

    let mut low_out = [0.0_f32; 480];
    let mut high_out = [0.0_f32; 480];
    for idx in 0..960 {
        let lo = 0.4 * sin_approx(TWO_PI * 1_000.0 * (idx as f32) / sr);
        let hi = 0.4 * sin_approx(TWO_PI * 18_000.0 * (idx as f32) / sr);
        let y_lo = low_proc.process_sample(lo);
        let y_hi = high_proc.process_sample(hi);
        if idx >= 480 {
            low_out[idx - 480] = y_lo;
            high_out[idx - 480] = y_hi;
        }
    }
    assert!(rms(&high_out) < rms(&low_out) * 0.65);
}

#[test]
fn non_finite_and_subnormal_inputs_are_sanitized_and_flushed() {
    let mut proc =
        match TubeTriodeChannelProcessor::from_profile(TubeTriodeProfile::Hot12Ax7, 48_000.0) {
            Ok(p) => p,
            Err(e) => {
                assert!(false, "初始化失败: {}", e.message());
                return;
            }
        };

    let hostile = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-42_f32,
        -1.0e-42_f32,
        0.5_f32,
        -0.5_f32,
        0.0_f32,
    ];
    for &sample in &hostile {
        let y = proc.process_sample(sample);
        assert!(y.is_finite());
        assert!(!y.is_subnormal());
    }
    let tel = proc.telemetry();
    assert_eq!(tel.non_finite_input_count, 3);
    assert!(tel.subnormal_flush_count >= 2);
    assert!(!tel.health_status_text().is_ascii());
}

#[test]
fn dry_wet_mix_and_auto_gain_compensation_behave_consistently() {
    let sr = 48_000.0_f32;
    let dry_cfg = TubeTriodeConfig {
        sample_rate_hz: sr,
        dry_wet_mix: 0.0,
        output_trim_db: 0.0,
        ..TubeTriodeConfig::default()
    };
    let mut dry_proc = match TubeTriodeChannelProcessor::new(dry_cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };
    for idx in 0..128 {
        let x = 0.35 * sin_approx(TWO_PI * 1_000.0 * (idx as f32) / sr);
        let y = dry_proc.process_sample(x);
        assert!((y - x).abs() < 1.0e-5);
    }

    let low_drive_cfg = TubeTriodeConfig {
        sample_rate_hz: sr,
        drive: 1.2,
        auto_gain_compensate: true,
        ..TubeTriodeConfig::default()
    };
    let high_drive_cfg = TubeTriodeConfig {
        sample_rate_hz: sr,
        drive: 10.0,
        auto_gain_compensate: true,
        ..TubeTriodeConfig::default()
    };
    let mut p_lo = match TubeTriodeChannelProcessor::new(low_drive_cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };
    let mut p_hi = match TubeTriodeChannelProcessor::new(high_drive_cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "初始化失败: {}", e.message());
            return;
        }
    };
    let mut lo_buf = [0.0_f32; 480];
    let mut hi_buf = [0.0_f32; 480];
    for idx in 0..1_440 {
        let x = 0.22 * sin_approx(TWO_PI * 800.0 * (idx as f32) / sr);
        let y_lo = p_lo.process_sample(x);
        let y_hi = p_hi.process_sample(x);
        if idx >= 960 {
            lo_buf[idx - 960] = y_lo;
            hi_buf[idx - 960] = y_hi;
        }
    }
    let ratio = rms(&hi_buf) / rms(&lo_buf).max(1.0e-6);
    assert!(ratio > 0.45 && ratio < 2.2);
}

#[test]
fn stereo_waveshaper_supports_linked_bias_interleaved_and_reset() {
    let cfg = TubeTriodeConfig {
        sample_rate_hz: 48_000.0,
        drive: 4.5,
        bias_drift_depth: 0.5,
        link_stereo_bias: true,
        ..TubeTriodeConfig::default()
    };
    let mut stereo = match StereoTubeTriodeWaveshaper::new(cfg, 2) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "立体声初始化失败: {}", e.message());
            return;
        }
    };

    let mut left = [0.0_f32; 256];
    let mut right = [0.0_f32; 256];
    for idx in 0..256 {
        left[idx] = 0.8 * sin_approx(TWO_PI * 600.0 * (idx as f32) / 48_000.0);
        right[idx] = 0.0;
    }
    assert!(
        stereo
            .process_stereo_in_place(&mut left, &mut right)
            .is_ok()
    );

    let left_tel = match stereo.channel_telemetry(0) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "读取左声道遥测失败: {}", e.message());
            return;
        }
    };
    let right_tel = match stereo.channel_telemetry(1) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "读取右声道遥测失败: {}", e.message());
            return;
        }
    };
    assert!((left_tel.current_bias_shift - right_tel.current_bias_shift).abs() < 1.0e-6);
    assert!(left_tel.current_bias_shift < -0.05);

    let mut bad_interleaved = [0.0_f32; 5];
    assert_eq!(
        stereo.process_interleaved_in_place(&mut bad_interleaved),
        Err(TubeTriodeError::BufferLengthMismatch)
    );

    let bad_channels = TubeTriodeWaveshaper::<2>::new(cfg, 3);
    assert!(matches!(
        bad_channels,
        Err(TubeTriodeError::InvalidChannelCount)
    ));

    stereo.reset();
    let mut run_a = [0.25_f32, -0.25, 0.5, -0.5];
    let mut run_b = run_a;
    assert!(stereo.process_interleaved_in_place(&mut run_a).is_ok());
    stereo.reset();
    assert!(stereo.process_interleaved_in_place(&mut run_b).is_ok());
    for idx in 0..4 {
        assert!((run_a[idx] - run_b[idx]).abs() < 1.0e-6);
    }
}

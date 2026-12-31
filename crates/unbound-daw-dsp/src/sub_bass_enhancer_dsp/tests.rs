use super::{
    StereoSubBassEnhancer, SubBassEnhancer, SubBassEnhancerConfig, SubBassEnhancerError,
    SubHarmonicMode, abs_f32, abs_f64, cos_f64, db_to_linear_f64, exp_f64, linear_to_db_f64,
    ln_f64, sin_f64, sqrt_f64, tanh_f64,
};

fn build_enhancer(config: SubBassEnhancerConfig) -> SubBassEnhancer {
    match SubBassEnhancer::new(config) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "初始化失败: {}", err);
            loop {}
        }
    }
}

fn build_stereo_enhancer(config: SubBassEnhancerConfig) -> StereoSubBassEnhancer {
    match StereoSubBassEnhancer::new(config) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "立体声初始化失败: {}", err);
            loop {}
        }
    }
}

fn measure_rms(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum_sq = 0.0_f64;
    for &sample in samples {
        let v = sample as f64;
        sum_sq += v * v;
    }
    sqrt_f64(sum_sq / (samples.len() as f64))
}

fn count_positive_zero_crossings(samples: &[f32]) -> usize {
    let mut count = 0_usize;
    let mut i = 1_usize;
    while i < samples.len() {
        if samples[i - 1] <= 0.0 && samples[i] > 0.0 {
            count += 1;
        }
        i += 1;
    }
    count
}

#[test]
fn pure_core_math_accuracy() {
    assert!(abs_f64(sqrt_f64(4.0) - 2.0) < 1.0e-12);
    assert!(abs_f64(sqrt_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(sin_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(cos_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(ln_f64(exp_f64(1.5)) - 1.5) < 1.0e-10);
    assert!(abs_f64(tanh_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(tanh_f64(25.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(tanh_f64(-25.0) + 1.0) < 1.0e-12);
    assert!(abs_f64(linear_to_db_f64(db_to_linear_f64(-6.0)) + 6.0) < 1.0e-8);
}

#[test]
fn config_validation_and_chinese_errors() {
    let default_cfg = SubBassEnhancerConfig::default();
    assert!(default_cfg.validate().is_ok());

    let cases = [
        (
            SubBassEnhancerConfig {
                sample_rate_hz: 1_000.0,
                ..default_cfg
            },
            SubBassEnhancerError::InvalidSampleRate,
        ),
        (
            SubBassEnhancerConfig {
                sample_rate_hz: f64::NAN,
                ..default_cfg
            },
            SubBassEnhancerError::InvalidSampleRate,
        ),
        (
            SubBassEnhancerConfig {
                crossover_hz: 500.0,
                ..default_cfg
            },
            SubBassEnhancerError::InvalidCrossoverFrequency,
        ),
        (
            SubBassEnhancerConfig {
                low_cut_hz: 120.0,
                crossover_hz: 110.0,
                ..default_cfg
            },
            SubBassEnhancerError::InvalidLowCutFrequency,
        ),
        (
            SubBassEnhancerConfig {
                drive: 0.1,
                ..default_cfg
            },
            SubBassEnhancerError::InvalidDrive,
        ),
        (
            SubBassEnhancerConfig {
                ceiling_db: 1.0,
                ..default_cfg
            },
            SubBassEnhancerError::InvalidCeilingDb,
        ),
        (
            SubBassEnhancerConfig {
                dry_mix: 1.5,
                ..default_cfg
            },
            SubBassEnhancerError::InvalidDryMix,
        ),
        (
            SubBassEnhancerConfig {
                wet_mix: -0.2,
                ..default_cfg
            },
            SubBassEnhancerError::InvalidWetMix,
        ),
        (
            SubBassEnhancerConfig {
                harmonic_mix: f32::INFINITY,
                ..default_cfg
            },
            SubBassEnhancerError::InvalidHarmonicMix,
        ),
        (
            SubBassEnhancerConfig {
                sub_octave_level: 1.1,
                ..default_cfg
            },
            SubBassEnhancerError::InvalidSubOctaveLevel,
        ),
    ];

    for (cfg, expected) in cases {
        let actual = cfg.validate();
        assert_eq!(actual, Err(expected));
        let msg = expected.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|ch| ch >= '\u{4E00}' && ch <= '\u{9FFF}'));
    }
}

#[test]
fn crossover_attenuates_high_frequency_excitation() {
    let sr = 48_000.0_f64;
    let cfg = SubBassEnhancerConfig {
        sample_rate_hz: sr,
        crossover_hz: 100.0,
        dry_mix: 0.0,
        wet_mix: 1.0,
        mode: SubHarmonicMode::FullWaveDoubler,
        ..SubBassEnhancerConfig::default()
    };
    let mut low_proc = build_enhancer(cfg);
    let mut high_proc = build_enhancer(cfg);

    let mut low_out = [0.0_f32; 2048];
    let mut high_out = [0.0_f32; 2048];
    let mut i = 0_usize;
    while i < 2048 {
        let t = (i as f64) / sr;
        let low_in = (0.5 * sin_f64(core::f64::consts::TAU * 60.0 * t)) as f32;
        let high_in = (0.5 * sin_f64(core::f64::consts::TAU * 1_500.0 * t)) as f32;
        low_out[i] = low_proc.process_sample(low_in);
        high_out[i] = high_proc.process_sample(high_in);
        i += 1;
    }

    let low_rms = measure_rms(&low_out[512..]);
    let high_rms = measure_rms(&high_out[512..]);
    assert!(low_rms > 0.05);
    assert!(high_rms < low_rms * 0.05);
}

#[test]
fn full_wave_doubler_increases_frequency() {
    let sr = 48_000.0_f64;
    let cfg = SubBassEnhancerConfig {
        sample_rate_hz: sr,
        crossover_hz: 150.0,
        dry_mix: 0.0,
        wet_mix: 1.0,
        drive: 1.0,
        mode: SubHarmonicMode::FullWaveDoubler,
        ..SubBassEnhancerConfig::default()
    };
    let mut proc_unit = build_enhancer(cfg);

    let mut input = [0.0_f32; 4096];
    let mut output = [0.0_f32; 4096];
    let mut i = 0_usize;
    while i < 4096 {
        let t = (i as f64) / sr;
        input[i] = (0.4 * sin_f64(core::f64::consts::TAU * 60.0 * t)) as f32;
        i += 1;
    }
    assert!(proc_unit.process_block(&input, &mut output).is_ok());

    let in_cross = count_positive_zero_crossings(&input[1024..]);
    let out_cross = count_positive_zero_crossings(&output[1024..]);
    assert!(out_cross > in_cross + 1);
}

#[test]
fn half_wave_and_sub_octave_modes_produce_valid_audio() {
    let sr = 48_000.0_f64;
    let modes = [
        SubHarmonicMode::HalfWaveDoubler,
        SubHarmonicMode::SubOctaveDivider,
        SubHarmonicMode::HybridBlend,
    ];
    for mode in modes {
        let cfg = SubBassEnhancerConfig {
            sample_rate_hz: sr,
            dry_mix: 0.0,
            wet_mix: 1.0,
            mode,
            ..SubBassEnhancerConfig::default()
        };
        let mut proc_unit = build_enhancer(cfg);
        let mut buf = [0.0_f32; 2048];
        let mut i = 0_usize;
        while i < 2048 {
            let t = (i as f64) / sr;
            buf[i] = (0.5 * sin_f64(core::f64::consts::TAU * 70.0 * t)) as f32;
            i += 1;
        }
        proc_unit.process_block_in_place(&mut buf);
        let rms = measure_rms(&buf[512..]);
        assert!(rms > 0.02);
        for &sample in &buf {
            assert!(sample.is_finite());
        }
    }
}

#[test]
fn low_cut_protection_removes_dc_offset() {
    let cfg = SubBassEnhancerConfig {
        sample_rate_hz: 48_000.0,
        crossover_hz: 120.0,
        low_cut_hz: 30.0,
        enable_low_cut: true,
        dry_mix: 0.0,
        wet_mix: 1.0,
        mode: SubHarmonicMode::HalfWaveDoubler,
        ..SubBassEnhancerConfig::default()
    };
    let mut proc_unit = build_enhancer(cfg);

    let mut last = 0.0_f32;
    let mut i = 0_usize;
    while i < 16_000 {
        last = proc_unit.process_sample(0.6);
        i += 1;
    }
    assert!(abs_f32(last) < 0.05);
}

#[test]
fn soft_limiter_respects_ceiling() {
    let ceiling_db = -3.0_f64;
    let ceiling_lin = db_to_linear_f64(ceiling_db) as f32;
    let cfg = SubBassEnhancerConfig {
        sample_rate_hz: 48_000.0,
        drive: 10.0,
        ceiling_db,
        dry_mix: 1.0,
        wet_mix: 1.0,
        ..SubBassEnhancerConfig::default()
    };
    let mut proc_unit = build_enhancer(cfg);
    let mut max_out = 0.0_f32;
    let mut i = 0_usize;
    while i < 1024 {
        let out = proc_unit.process_sample(4.0);
        assert!(out.is_finite());
        let peak = abs_f32(out);
        if peak > max_out {
            max_out = peak;
        }
        i += 1;
    }
    assert!(max_out <= ceiling_lin + 1.0e-5);
    assert!(proc_unit.stats().max_limiter_reduction_db > 0.0);
}

#[test]
fn nan_inf_and_denormal_protection() {
    let cfg = SubBassEnhancerConfig::default();
    let mut proc_unit = build_enhancer(cfg);

    let inputs = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-38_f32,
        0.25,
    ];
    for &sample in &inputs {
        let out = proc_unit.process_sample(sample);
        assert!(out.is_finite());
    }
    assert!(proc_unit.stats().sanitized_samples >= 3);

    proc_unit.reset();
    let silent = proc_unit.process_sample(0.0);
    assert_eq!(silent, 0.0);
}

#[test]
fn stereo_linked_limiting_and_mismatch_error() {
    let cfg = SubBassEnhancerConfig {
        ceiling_db: -3.0,
        dry_mix: 1.0,
        wet_mix: 0.5,
        ..SubBassEnhancerConfig::default()
    };
    let mut stereo = build_stereo_enhancer(cfg);

    let mut left = [0.2_f32; 64];
    let mut right_short = [0.2_f32; 32];
    assert_eq!(
        stereo.process_stereo_blocks(&mut left, &mut right_short),
        Err(SubBassEnhancerError::BufferLengthMismatch)
    );

    let mut right = [0.2_f32; 64];
    left[0] = 3.5;
    right[0] = 0.35;
    assert!(stereo.process_stereo_blocks(&mut left, &mut right).is_ok());
    let ceiling_lin = db_to_linear_f64(-3.0) as f32;
    assert!(abs_f32(left[0]) <= ceiling_lin + 1.0e-5);
    assert!(abs_f32(right[0]) <= ceiling_lin + 1.0e-5);
    assert!(left[0] > right[0]);
}

#[test]
fn dry_only_bypass_preserves_signal() {
    let cfg = SubBassEnhancerConfig {
        dry_mix: 1.0,
        wet_mix: 0.0,
        ceiling_db: 0.0,
        ..SubBassEnhancerConfig::default()
    };
    let mut proc_unit = build_enhancer(cfg);
    let out = proc_unit.process_sample(0.45);
    assert!(abs_f32(out - 0.45) < 1.0e-6);
}

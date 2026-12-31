use std::f64::consts::PI;

use super::{
    DENORMAL_FLUSH_THRESHOLD, DeterministicPrng, DitherDistribution, DitherError,
    DitherNoiseShapingConfig, DitherNoiseShapingDsp, MAX_SHAPING_CHANNELS, NoiseShapingOrder,
    PCM16_MAX, PCM16_MIN, PCM24_MAX, PCM24_MIN, TargetBitDepth, pack_pcm16_le, pack_pcm24_le,
    sanitize_input_sample,
};

fn compute_error_hf_ratio(errors: &[f64]) -> f64 {
    let mut diff_energy = 0.0_f64;
    let mut sum_energy = 0.0_f64;
    for i in 1..errors.len() {
        let d = errors[i] - errors[i - 1];
        let a = errors[i] + errors[i - 1];
        diff_energy += d * d;
        sum_energy += a * a;
    }
    let total = diff_energy + sum_energy;
    if total > 0.0 {
        diff_energy / total
    } else {
        0.5
    }
}

#[test]
fn config_validation_reports_chinese_errors() {
    let bad_channels = DitherNoiseShapingConfig {
        channels: 0,
        ..DitherNoiseShapingConfig::default()
    };
    let err = DitherNoiseShapingDsp::new(bad_channels).err();
    assert_eq!(err, Some(DitherError::InvalidChannelCount { channels: 0 }));
    if let Some(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("声道数"));
    }

    let too_many_channels = DitherNoiseShapingConfig {
        channels: MAX_SHAPING_CHANNELS + 1,
        ..DitherNoiseShapingConfig::default()
    };
    assert_eq!(
        DitherNoiseShapingDsp::new(too_many_channels).err(),
        Some(DitherError::InvalidChannelCount {
            channels: MAX_SHAPING_CHANNELS + 1
        })
    );

    let bad_sr = DitherNoiseShapingConfig {
        sample_rate_hz: f64::NAN,
        ..DitherNoiseShapingConfig::default()
    };
    let sr_err = DitherNoiseShapingDsp::new(bad_sr).err();
    assert_eq!(sr_err, Some(DitherError::InvalidSampleRate));
    if let Some(e) = sr_err {
        assert!(e.to_string().contains("采样率"));
    }

    let bad_amp = DitherNoiseShapingConfig {
        dither_amplitude_lsb: 3.0,
        ..DitherNoiseShapingConfig::default()
    };
    let amp_err = DitherNoiseShapingDsp::new(bad_amp).err();
    assert_eq!(amp_err, Some(DitherError::InvalidDitherAmplitude));
    if let Some(e) = amp_err {
        assert!(e.to_string().contains("抖动幅度"));
    }

    let bd_err = TargetBitDepth::from_u16(32).err();
    assert_eq!(bd_err, Some(DitherError::InvalidBitDepth { bit_depth: 32 }));
    if let Some(e) = bd_err {
        assert!(e.to_string().contains("目标位深"));
    }
}

#[test]
fn deterministic_prng_is_reproducible_and_bounded() {
    let mut a = DeterministicPrng::new(42);
    let mut b = DeterministicPrng::new(42);
    let mut c = DeterministicPrng::new(0);
    let mut d = DeterministicPrng::new(0);

    for _ in 0..256 {
        let va = a.next_tpdf_lsb();
        let vb = b.next_tpdf_lsb();
        assert_eq!(va.to_bits(), vb.to_bits());
        assert!((-1.0..=1.0).contains(&va));

        let vc = c.next_rpdf_lsb();
        let vd = d.next_rpdf_lsb();
        assert_eq!(vc.to_bits(), vd.to_bits());
        assert!((-0.5..0.5).contains(&vc));
    }

    let ch0 = DeterministicPrng::for_channel(1234, 0).next_u64();
    let ch1 = DeterministicPrng::for_channel(1234, 1).next_u64();
    assert_ne!(ch0, ch1);
}

#[test]
fn tpdf_and_rpdf_variance_match_theory() {
    let mut prng_r = DeterministicPrng::new(99);
    let mut prng_t = DeterministicPrng::new(99);
    let count = 20_000;
    let mut sum_r = 0.0_f64;
    let mut sq_r = 0.0_f64;
    let mut sum_t = 0.0_f64;
    let mut sq_t = 0.0_f64;

    for _ in 0..count {
        let r = prng_r.next_rpdf_lsb();
        let t = prng_t.next_tpdf_lsb();
        sum_r += r;
        sq_r += r * r;
        sum_t += t;
        sq_t += t * t;
    }

    let n = count as f64;
    let mean_r = sum_r / n;
    let var_r = sq_r / n - mean_r * mean_r;
    let mean_t = sum_t / n;
    let var_t = sq_t / n - mean_t * mean_t;

    assert!(mean_r.abs() < 0.02);
    assert!(mean_t.abs() < 0.02);
    assert!((var_r - (1.0 / 12.0)).abs() < 0.01);
    assert!((var_t - (1.0 / 6.0)).abs() < 0.015);
}

#[test]
fn noise_shaping_pushes_error_energy_to_high_frequencies() {
    let total = 4096;
    let mut input = vec![0.0_f64; total];
    for (i, slot) in input.iter_mut().enumerate() {
        let t = i as f64 / 48_000.0;
        *slot = 0.002 * (2.0 * PI * 440.0 * t).sin();
    }

    let orders = [
        NoiseShapingOrder::Off,
        NoiseShapingOrder::FirstOrder,
        NoiseShapingOrder::SecondOrder,
        NoiseShapingOrder::ThirdOrder,
    ];
    let mut ratios = [0.0_f64; 4];

    for (idx, order) in orders.iter().enumerate() {
        let config = DitherNoiseShapingConfig {
            bit_depth: TargetBitDepth::Bit16,
            distribution: DitherDistribution::Tpdf,
            shaping_order: *order,
            sample_rate_hz: 48_000.0,
            seed: 2027,
            channels: 1,
            dither_amplitude_lsb: 1.0,
        };
        let mut dsp = match DitherNoiseShapingDsp::new(config) {
            Ok(v) => v,
            Err(_) => return,
        };
        let mut out = vec![0_i32; total];
        assert!(dsp.process_block_pcm_f64(0, &input, &mut out).is_ok());

        let mut errs = vec![0.0_f64; total];
        for i in 0..total {
            errs[i] = (out[i] as f64) - input[i] * (PCM16_MAX as f64);
        }
        ratios[idx] = compute_error_hf_ratio(&errs);
    }

    assert!(ratios[0] > 0.4 && ratios[0] < 0.6);
    assert!(ratios[1] > ratios[0] + 0.15);
    assert!(ratios[2] > ratios[1]);
    assert!(ratios[3] > ratios[0] + 0.15);
}

#[test]
fn saturation_clamping_and_packing_work_for_16_and_24_bit() {
    let config16 = DitherNoiseShapingConfig {
        bit_depth: TargetBitDepth::Bit16,
        distribution: DitherDistribution::Off,
        shaping_order: NoiseShapingOrder::Off,
        channels: 1,
        ..DitherNoiseShapingConfig::default()
    };
    let mut dsp16 = match DitherNoiseShapingDsp::new(config16) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(dsp16.process_sample_pcm(0, 2.5), Ok(PCM16_MAX));
    assert_eq!(dsp16.process_sample_pcm(0, -2.5), Ok(PCM16_MIN));
    assert_eq!(dsp16.stats().clipped_positive_count, 1);
    assert_eq!(dsp16.stats().clipped_negative_count, 1);
    assert_eq!(pack_pcm16_le(PCM16_MAX + 50), PCM16_MAX.to_le_bytes()[..2]);
    assert_eq!(pack_pcm16_le(PCM16_MIN - 50), PCM16_MIN.to_le_bytes()[..2]);

    let config24 = DitherNoiseShapingConfig {
        bit_depth: TargetBitDepth::Bit24,
        distribution: DitherDistribution::Off,
        shaping_order: NoiseShapingOrder::Off,
        channels: 1,
        ..DitherNoiseShapingConfig::default()
    };
    let mut dsp24 = match DitherNoiseShapingDsp::new(config24) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(dsp24.process_sample_pcm(0, 3.0), Ok(PCM24_MAX));
    assert_eq!(dsp24.process_sample_pcm(0, -3.0), Ok(PCM24_MIN));
    assert_eq!(pack_pcm24_le(PCM24_MAX + 100), [0xFF, 0xFF, 0x7F]);
    assert_eq!(pack_pcm24_le(PCM24_MIN - 100), [0x00, 0x00, 0x80]);
}

#[test]
fn non_finite_and_denormal_inputs_are_sanitized() {
    let config = DitherNoiseShapingConfig {
        bit_depth: TargetBitDepth::Bit24,
        distribution: DitherDistribution::Off,
        shaping_order: NoiseShapingOrder::ThirdOrder,
        channels: 1,
        ..DitherNoiseShapingConfig::default()
    };
    let mut dsp = match DitherNoiseShapingDsp::new(config) {
        Ok(v) => v,
        Err(_) => return,
    };

    assert_eq!(dsp.process_sample_pcm(0, f64::NAN), Ok(0));
    assert_eq!(dsp.process_sample_pcm(0, f64::INFINITY), Ok(0));
    assert_eq!(dsp.process_sample_pcm(0, f64::NEG_INFINITY), Ok(0));
    assert_eq!(dsp.process_sample_pcm(0, 1.0e-315), Ok(0));
    assert_eq!(dsp.process_sample_f64(0, -0.0), Ok(0.0));

    let stats = dsp.stats();
    assert_eq!(stats.sanitized_non_finite_count, 3);
    assert_eq!(stats.flushed_denormal_count, 1);

    let (val, non_finite, denormal) = sanitize_input_sample(DENORMAL_FLUSH_THRESHOLD * 0.5);
    assert_eq!(val, 0.0);
    assert!(!non_finite);
    assert!(denormal);
}

#[test]
fn stereo_processing_and_error_guards_behave_deterministically() {
    let mono_config = DitherNoiseShapingConfig {
        channels: 1,
        ..DitherNoiseShapingConfig::default()
    };
    let mut mono = match DitherNoiseShapingDsp::new(mono_config) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut out_l = [0_i32; 4];
    let mut out_r = [0_i32; 4];
    let stereo_err = mono
        .process_stereo_pcm_f64(&[0.0; 4], &[0.0; 4], &mut out_l, &mut out_r)
        .err();
    assert_eq!(
        stereo_err,
        Some(DitherError::StereoRequiresAtLeastTwoChannels { channels: 1 })
    );

    let stereo_config = DitherNoiseShapingConfig {
        channels: 2,
        bit_depth: TargetBitDepth::Bit24,
        distribution: DitherDistribution::Tpdf,
        shaping_order: NoiseShapingOrder::SecondOrder,
        ..DitherNoiseShapingConfig::default()
    };
    let mut s1 = match DitherNoiseShapingDsp::new(stereo_config) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut s2 = match DitherNoiseShapingDsp::new(stereo_config) {
        Ok(v) => v,
        Err(_) => return,
    };

    let in_l = [0.1, -0.2, 0.3, -0.4];
    let in_r = [-0.1, 0.2, -0.3, 0.4];
    let mut l1 = [0_i32; 4];
    let mut r1 = [0_i32; 4];
    let mut l2 = [0_i32; 4];
    let mut r2 = [0_i32; 4];

    assert!(
        s1.process_stereo_pcm_f64(&in_l, &in_r, &mut l1, &mut r1)
            .is_ok()
    );
    assert!(
        s2.process_stereo_pcm_f64(&in_l, &in_r, &mut l2, &mut r2)
            .is_ok()
    );
    assert_eq!(l1, l2);
    assert_eq!(r1, r2);
    assert_eq!(
        s1.process_sample_pcm(2, 0.0).err(),
        Some(DitherError::ChannelIndexOutOfRange {
            channel: 2,
            channels: 2
        })
    );
    assert_eq!(
        s1.process_block_pcm_f32(0, &[0.0_f32; 3], &mut [0_i32; 4])
            .err(),
        Some(DitherError::BufferLengthMismatch {
            input_len: 3,
            output_len: 4
        })
    );
}

#[test]
fn chunked_processing_matches_single_shot() {
    let config = DitherNoiseShapingConfig {
        bit_depth: TargetBitDepth::Bit24,
        distribution: DitherDistribution::Tpdf,
        shaping_order: NoiseShapingOrder::ThirdOrder,
        channels: 1,
        ..DitherNoiseShapingConfig::default()
    };
    let mut input = [0.0_f64; 128];
    for (i, slot) in input.iter_mut().enumerate() {
        *slot = 0.35 * (2.0 * PI * 997.0 * (i as f64) / 48_000.0).sin();
    }

    let mut whole = match DitherNoiseShapingDsp::new(config) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut chunked = match DitherNoiseShapingDsp::new(config) {
        Ok(v) => v,
        Err(_) => return,
    };

    let mut out_whole = [0_i32; 128];
    let mut out_chunked = [0_i32; 128];
    assert!(
        whole
            .process_block_pcm_f64(0, &input, &mut out_whole)
            .is_ok()
    );
    for start in (0..128).step_by(16) {
        assert!(
            chunked
                .process_block_pcm_f64(
                    0,
                    &input[start..start + 16],
                    &mut out_chunked[start..start + 16]
                )
                .is_ok()
        );
    }
    assert_eq!(out_whole, out_chunked);
    assert_eq!(whole.stats().processed_samples, 128);
    assert_eq!(chunked.stats().processed_samples, 128);
}

#[test]
fn reset_and_reconfigure_restore_initial_determinism() {
    let config = DitherNoiseShapingConfig {
        bit_depth: TargetBitDepth::Bit16,
        distribution: DitherDistribution::Rpdf,
        shaping_order: NoiseShapingOrder::FirstOrder,
        channels: 1,
        ..DitherNoiseShapingConfig::default()
    };
    let mut dsp = match DitherNoiseShapingDsp::new(config) {
        Ok(v) => v,
        Err(_) => return,
    };
    let first = dsp.process_sample_pcm(0, 0.12345);
    let _ = dsp.process_sample_pcm(0, -0.54321);
    dsp.reset();
    assert_eq!(dsp.stats().processed_samples, 0);
    assert_eq!(dsp.process_sample_pcm(0, 0.12345), first);

    let mut next_cfg = config;
    next_cfg.bit_depth = TargetBitDepth::Bit24;
    assert!(dsp.reconfigure(next_cfg).is_ok());
    assert_eq!(dsp.config().bit_depth, TargetBitDepth::Bit24);
    assert_eq!(dsp.stats().processed_samples, 0);
}

#[test]
fn source_hygiene_guard() {
    let mod_src = include_str!("mod.rs");
    let tests_src = include_str!("tests.rs");
    let universal_forbidden = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("un", "safe"),
        concat!("ex", "tern "),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("Rg", "ba"),
    ];
    let prod_forbidden = [
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pa", "nic!("),
        concat!("to", "do!("),
        concat!("unim", "plemented!("),
        concat!("Vec", "::"),
        concat!("vec", "!["),
        concat!("Box", "::"),
    ];

    for token in universal_forbidden {
        assert!(!mod_src.contains(token));
        assert!(!tests_src.contains(token));
    }
    for token in prod_forbidden {
        assert!(!mod_src.contains(token));
    }
}

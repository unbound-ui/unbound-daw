use super::*;

#[test]
fn hadamard_matrix_is_orthogonal_and_energy_preserving() {
    let input = [0.75, -0.4, 0.25, 0.6];
    let mixed = hadamard_mix_4(input);
    let roundtrip = hadamard_mix_4(mixed);

    let in_energy: f32 = input.iter().map(|v| v * v).sum();
    let mix_energy: f32 = mixed.iter().map(|v| v * v).sum();
    assert!((in_energy - mix_energy).abs() < 1.0e-5);

    for i in 0..FDN_CHANNELS {
        assert!((input[i] - roundtrip[i]).abs() < 1.0e-5);
    }
}

#[test]
fn delay_lengths_are_distinct_primes_within_bounds() {
    let sample_rates = [44100.0f32, 48000.0, 96000.0, 192000.0];
    let sizes = [0.25f32, 0.75, 1.0, 1.5, 2.0];

    for sr in sample_rates {
        for size in sizes {
            let cfg = PlateReverbConfig {
                sample_rate_hz: sr,
                size,
                ..PlateReverbConfig::default()
            };
            let dsp_res = PlateReverbFdnDsp::try_new(cfg);
            assert!(dsp_res.is_ok());
            if let Ok(dsp) = dsp_res {
                let lengths = dsp.delay_lengths();
                for i in 0..FDN_CHANNELS {
                    assert!(is_prime(lengths[i]));
                    assert!(lengths[i] >= 13);
                    assert!(lengths[i] < MAX_DELAY_SAMPLES);
                    for j in (i + 1)..FDN_CHANNELS {
                        assert_ne!(lengths[i], lengths[j]);
                    }
                }
            }
        }
    }
}

#[test]
fn validation_rejects_invalid_parameters_with_chinese_errors() {
    let bad_configs = [
        (
            PlateReverbConfig {
                sample_rate_hz: 0.0,
                ..PlateReverbConfig::default()
            },
            PlateReverbError::InvalidSampleRate,
        ),
        (
            PlateReverbConfig {
                sample_rate_hz: f32::NAN,
                ..PlateReverbConfig::default()
            },
            PlateReverbError::InvalidSampleRate,
        ),
        (
            PlateReverbConfig {
                decay_time_s: 0.05,
                ..PlateReverbConfig::default()
            },
            PlateReverbError::InvalidDecayTime,
        ),
        (
            PlateReverbConfig {
                size: 3.0,
                ..PlateReverbConfig::default()
            },
            PlateReverbError::InvalidSize,
        ),
        (
            PlateReverbConfig {
                pre_delay_ms: -1.0,
                ..PlateReverbConfig::default()
            },
            PlateReverbError::InvalidPreDelay,
        ),
        (
            PlateReverbConfig {
                high_damping: 1.0,
                ..PlateReverbConfig::default()
            },
            PlateReverbError::InvalidHighDamping,
        ),
        (
            PlateReverbConfig {
                low_damping: 0.99,
                ..PlateReverbConfig::default()
            },
            PlateReverbError::InvalidLowDamping,
        ),
        (
            PlateReverbConfig {
                mix: 1.2,
                ..PlateReverbConfig::default()
            },
            PlateReverbError::InvalidMix,
        ),
    ];

    for (cfg, expected) in bad_configs {
        assert_eq!(PlateReverbFdnDsp::try_new(cfg).err(), Some(expected));
        assert!(!expected.message_zh().is_empty());
        assert!(expected.message_zh().chars().any(|c| c > '\u{4e00}'));
    }
}

#[test]
fn pre_delay_delays_initial_wet_onset() {
    let cfg = PlateReverbConfig {
        sample_rate_hz: 48000.0,
        pre_delay_ms: 10.0,
        mix: 1.0,
        high_damping: 0.0,
        low_damping: 0.0,
        ..PlateReverbConfig::default()
    };
    let dsp_res = PlateReverbFdnDsp::try_new(cfg);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        let pre = dsp.pre_delay_samples();
        let min_delay = *dsp.delay_lengths().iter().min().unwrap_or(&0);
        assert_eq!(pre, 480);

        let mut first_wet_sample = None;
        for n in 0..(pre + min_delay + 200) {
            let input = if n == 0 { 1.0 } else { 0.0 };
            let (l, r) = dsp.process_frame(input, input);
            if first_wet_sample.is_none() && (l.abs() > 1.0e-6 || r.abs() > 1.0e-6) {
                first_wet_sample = Some(n);
            }
        }
        assert!(first_wet_sample.is_some());
        if let Some(onset) = first_wet_sample {
            assert!(onset >= pre);
        }
    }
}

#[test]
fn dry_wet_mix_boundaries_behave_accurately() {
    let dry_cfg = PlateReverbConfig {
        mix: 0.0,
        ..PlateReverbConfig::default()
    };
    if let Ok(mut dsp) = PlateReverbFdnDsp::try_new(dry_cfg) {
        let (l, r) = dsp.process_frame(0.5, -0.25);
        assert!((l - 0.5).abs() < 1.0e-6);
        assert!((r + 0.25).abs() < 1.0e-6);
    } else {
        assert!(false);
    }

    let wet_cfg = PlateReverbConfig {
        mix: 1.0,
        pre_delay_ms: 0.0,
        ..PlateReverbConfig::default()
    };
    if let Ok(mut dsp) = PlateReverbFdnDsp::try_new(wet_cfg) {
        let (l, r) = dsp.process_frame(0.8, 0.8);
        assert!(l.abs() < 1.0e-6);
        assert!(r.abs() < 1.0e-6);
    } else {
        assert!(false);
    }
}

#[test]
fn impulse_response_decays_stably_and_high_damping_reduces_energy() {
    let low_damp_cfg = PlateReverbConfig {
        sample_rate_hz: 48000.0,
        decay_time_s: 0.8,
        pre_delay_ms: 0.0,
        high_damping: 0.05,
        low_damping: 0.0,
        mix: 1.0,
        ..PlateReverbConfig::default()
    };
    let high_damp_cfg = PlateReverbConfig {
        high_damping: 0.85,
        ..low_damp_cfg
    };

    let (Ok(mut low_dsp), Ok(mut high_dsp)) = (
        PlateReverbFdnDsp::try_new(low_damp_cfg),
        PlateReverbFdnDsp::try_new(high_damp_cfg),
    ) else {
        assert!(false);
        return;
    };

    let mut early_energy = 0.0f32;
    let mut late_energy = 0.0f32;
    let mut low_damp_total = 0.0f32;
    let mut high_damp_total = 0.0f32;

    for n in 0..48000 {
        let x = if n == 0 {
            1.0
        } else if n == 1 {
            -1.0
        } else {
            0.0
        };
        let (l1, r1) = low_dsp.process_frame(x, x);
        let (l2, r2) = high_dsp.process_frame(x, x);
        assert!(l1.is_finite() && r1.is_finite());
        assert!(l2.is_finite() && r2.is_finite());
        let e1 = l1 * l1 + r1 * r1;
        let e2 = l2 * l2 + r2 * r2;
        low_damp_total += e1;
        high_damp_total += e2;
        if (1500..10000).contains(&n) {
            early_energy += e1;
        }
        if n >= 36000 {
            late_energy += e1;
        }
    }

    assert!(early_energy > 1.0e-4);
    assert!(late_energy < early_energy * 0.25);
    assert!(high_damp_total < low_damp_total);
}

#[test]
fn low_damping_reduces_low_frequency_energy() {
    let base = PlateReverbConfig {
        sample_rate_hz: 48000.0,
        decay_time_s: 1.5,
        pre_delay_ms: 0.0,
        high_damping: 0.1,
        low_damping: 0.0,
        mix: 1.0,
        ..PlateReverbConfig::default()
    };
    let damped = PlateReverbConfig {
        low_damping: 0.8,
        ..base
    };

    let (Ok(mut no_lf_damp), Ok(mut with_lf_damp)) = (
        PlateReverbFdnDsp::try_new(base),
        PlateReverbFdnDsp::try_new(damped),
    ) else {
        assert!(false);
        return;
    };

    let mut e_plain = 0.0f32;
    let mut e_damped = 0.0f32;
    for n in 0..24000 {
        let x = if n < 4000 { 0.5 } else { 0.0 };
        let (l1, r1) = no_lf_damp.process_frame(x, x);
        let (l2, r2) = with_lf_damp.process_frame(x, x);
        e_plain += l1 * l1 + r1 * r1;
        e_damped += l2 * l2 + r2 * r2;
    }

    assert!(e_damped < e_plain);
}

#[test]
fn nan_inf_and_subnormals_are_sanitized() {
    let subnormal = f32::from_bits(1);
    assert!(subnormal.is_subnormal());
    assert_eq!(sanitize_sample(subnormal), 0.0);
    assert_eq!(sanitize_sample(f32::NAN), 0.0);
    assert_eq!(sanitize_sample(f32::INFINITY), 0.0);
    assert_eq!(sanitize_sample(f32::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_sample(999.0), MAX_ABS_SAMPLE);
    assert_eq!(sanitize_sample(-999.0), -MAX_ABS_SAMPLE);

    let cfg = PlateReverbConfig {
        pre_delay_ms: 0.0,
        mix: 0.8,
        ..PlateReverbConfig::default()
    };
    if let Ok(mut dsp) = PlateReverbFdnDsp::try_new(cfg) {
        let inputs = [
            (f32::NAN, f32::INFINITY),
            (f32::NEG_INFINITY, subnormal),
            (100.0, -100.0),
        ];
        for (l, r) in inputs {
            let (out_l, out_r) = dsp.process_frame(l, r);
            assert!(out_l.is_finite() && !out_l.is_subnormal());
            assert!(out_r.is_finite() && !out_r.is_subnormal());
        }
        assert!(dsp.telemetry().sanitized_events >= 4);
        dsp.reset();
        assert_eq!(dsp.telemetry().sanitized_events, 0);
        assert_eq!(dsp.telemetry().peak_wet, 0.0);
    } else {
        assert!(false);
    }
}

#[test]
fn stereo_block_processing_and_mismatch_error() {
    let cfg = PlateReverbConfig::default();
    if let Ok(mut dsp) = PlateReverbFdnDsp::try_new(cfg) {
        let in_l = [0.5f32; 8];
        let in_r = [0.5f32; 8];
        let mut out_l = [0.0f32; 8];
        let mut out_r = [0.0f32; 8];
        assert!(
            dsp.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)
                .is_ok()
        );
        for i in 0..8 {
            assert!(out_l[i].is_finite());
            assert!(out_r[i].is_finite());
        }

        let mut short_out = [0.0f32; 4];
        let err = dsp.process_stereo_block(&in_l, &in_r, &mut short_out, &mut out_r);
        assert_eq!(err.err(), Some(PlateReverbError::BlockLengthMismatch));
    } else {
        assert!(false);
    }
}

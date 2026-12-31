use super::*;

fn make_sine_rms(freq_hz: f64, sample_rate_hz: f64, frames: usize, settle: usize) -> f64 {
    let mut sum_sq = 0.0_f64;
    let mut idx = 0;
    while idx < frames {
        let phase = 2.0 * PI * freq_hz * (idx as f64) / sample_rate_hz;
        let (s, _) = sin_cos_f64(phase);
        if idx >= settle {
            sum_sq += s * s;
        }
        idx += 1;
    }
    let count = (frames - settle) as f64;
    sqrt_simple(sum_sq / count)
}

fn sqrt_simple(value: f64) -> f64 {
    if value <= 0.0 {
        return 0.0;
    }
    let mut est = if value > 1.0 { value * 0.5 } else { 1.0 };
    let mut step = 0;
    while step < 24 {
        est = 0.5 * (est + value / est);
        step += 1;
    }
    est
}

fn measure_band_rms(
    sat: &mut MultibandSaturator,
    freq_hz: f64,
    frames: usize,
    settle: usize,
) -> [f64; BAND_COUNT] {
    sat.reset();
    let sr = sat.sample_rate_hz();
    let mut energy = [0.0_f64; BAND_COUNT];
    let mut idx = 0;
    while idx < frames {
        let phase = 2.0 * PI * freq_hz * (idx as f64) / sr;
        let (s, _) = sin_cos_f64(phase);
        let bands = sat.split_bands_sample(s as f32);
        if idx >= settle {
            let mut b = 0;
            while b < BAND_COUNT {
                let v = f64::from(bands[b]);
                energy[b] += v * v;
                b += 1;
            }
        }
        idx += 1;
    }
    let count = (frames - settle) as f64;
    [
        sqrt_simple(energy[0] / count),
        sqrt_simple(energy[1] / count),
        sqrt_simple(energy[2] / count),
        sqrt_simple(energy[3] / count),
    ]
}

fn measure_output_rms(
    sat: &mut MultibandSaturator,
    freq_hz: f64,
    amplitude: f64,
    frames: usize,
    settle: usize,
) -> f64 {
    sat.reset();
    let sr = sat.sample_rate_hz();
    let mut energy = 0.0_f64;
    let mut idx = 0;
    while idx < frames {
        let phase = 2.0 * PI * freq_hz * (idx as f64) / sr;
        let (s, _) = sin_cos_f64(phase);
        let out = f64::from(sat.process_sample((s * amplitude) as f32));
        if idx >= settle {
            energy += out * out;
        }
        idx += 1;
    }
    sqrt_simple(energy / ((frames - settle) as f64))
}

#[test]
fn test_error_messages_are_non_empty_chinese() {
    let errors = [
        SaturatorError::InvalidSampleRate,
        SaturatorError::InvalidCrossoverFrequency,
        SaturatorError::InvalidCrossoverOrder,
        SaturatorError::InvalidBandIndex,
        SaturatorError::InvalidDriveDb,
        SaturatorError::InvalidHarmonicBias,
        SaturatorError::InvalidMix,
        SaturatorError::InvalidOutputGainDb,
        SaturatorError::InvalidDcBlockFrequency,
        SaturatorError::InvalidBypassSmoothMs,
        SaturatorError::BufferLengthMismatch,
    ];
    for err in errors {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

#[test]
fn test_parameter_validation_errors() {
    assert_eq!(
        MultibandSaturator::new(0.0).err(),
        Some(SaturatorError::InvalidSampleRate)
    );
    assert_eq!(
        MultibandSaturator::new(f64::NAN).err(),
        Some(SaturatorError::InvalidSampleRate)
    );
    assert_eq!(
        MultibandSaturator::new(500_000.0).err(),
        Some(SaturatorError::InvalidSampleRate)
    );

    let Ok(mut sat) = MultibandSaturator::new(48_000.0) else {
        assert!(false);
        return;
    };

    assert_eq!(
        sat.set_crossover(CrossoverConfig {
            low_mid_hz: 10.0,
            mid_high_hz: 1_000.0,
            high_air_hz: 5_000.0,
        }),
        Err(SaturatorError::InvalidCrossoverFrequency)
    );
    assert_eq!(
        sat.set_crossover(CrossoverConfig {
            low_mid_hz: 1_000.0,
            mid_high_hz: 1_050.0,
            high_air_hz: 5_000.0,
        }),
        Err(SaturatorError::InvalidCrossoverOrder)
    );
    assert_eq!(
        sat.set_band_params(4, BandParams::default()),
        Err(SaturatorError::InvalidBandIndex)
    );
    assert_eq!(
        sat.band_params(4).err(),
        Some(SaturatorError::InvalidBandIndex)
    );
    assert_eq!(
        sat.set_band_params(
            0,
            BandParams {
                drive_db: 40.0,
                ..BandParams::default()
            }
        ),
        Err(SaturatorError::InvalidDriveDb)
    );
    assert_eq!(
        sat.set_band_params(
            1,
            BandParams {
                even_bias: 1.5,
                ..BandParams::default()
            }
        ),
        Err(SaturatorError::InvalidHarmonicBias)
    );
    assert_eq!(
        sat.set_band_params(
            2,
            BandParams {
                odd_bias: -1.5,
                ..BandParams::default()
            }
        ),
        Err(SaturatorError::InvalidHarmonicBias)
    );
    assert_eq!(
        sat.set_band_params(
            2,
            BandParams {
                mix: 1.2,
                ..BandParams::default()
            }
        ),
        Err(SaturatorError::InvalidMix)
    );
    assert_eq!(
        sat.set_band_params(
            3,
            BandParams {
                output_gain_db: -30.0,
                ..BandParams::default()
            }
        ),
        Err(SaturatorError::InvalidOutputGainDb)
    );
    assert_eq!(
        sat.set_dc_block_hz(0.5),
        Err(SaturatorError::InvalidDcBlockFrequency)
    );
    assert_eq!(
        sat.set_bypass_smooth_ms(300.0),
        Err(SaturatorError::InvalidBypassSmoothMs)
    );

    let input = [0.0_f32; 4];
    let mut output = [0.0_f32; 3];
    assert_eq!(
        sat.process_block(&input, &mut output),
        Err(SaturatorError::BufferLengthMismatch)
    );
}

#[test]
fn test_lr4_band_separation() {
    let Ok(mut sat) = MultibandSaturator::new(48_000.0) else {
        assert!(false);
        return;
    };

    let low = measure_band_rms(&mut sat, 50.0, 4800, 1200);
    assert!(low[0] > low[1] * 8.0);
    assert!(low[0] > low[2] * 20.0);

    let mid = measure_band_rms(&mut sat, 500.0, 4800, 1200);
    assert!(mid[1] > mid[0] * 3.0);
    assert!(mid[1] > mid[2] * 3.0);

    let high = measure_band_rms(&mut sat, 2_500.0, 4800, 1200);
    assert!(high[2] > high[1] * 3.0);
    assert!(high[2] > high[3] * 3.0);

    let air = measure_band_rms(&mut sat, 12_000.0, 4800, 1200);
    assert!(air[3] > air[2] * 5.0);
    assert!(air[3] > air[1] * 20.0);
}

#[test]
fn test_lr4_flat_summation_when_bypassed() {
    let Ok(mut sat) = MultibandSaturator::new(48_000.0) else {
        assert!(false);
        return;
    };
    let bypass_params = BandParams {
        bypass: true,
        ..BandParams::default()
    };
    let mut b = 0;
    while b < BAND_COUNT {
        assert_eq!(sat.set_band_params(b, bypass_params), Ok(()));
        b += 1;
    }
    sat.reset();

    let test_freqs = [60.0, 180.0, 500.0, 1_200.0, 2_500.0, 5_000.0, 10_000.0];
    for freq in test_freqs {
        let in_rms = make_sine_rms(freq, 48_000.0, 6000, 1500);
        let out_rms = measure_output_rms(&mut sat, freq, 1.0, 6000, 1500);
        let diff = abs_f64(out_rms - in_rms);
        assert!(diff < 0.015);
    }
}

#[test]
fn test_soft_clip_curves_properties() {
    let curves = [
        SaturationCurve::Tanh,
        SaturationCurve::Atan,
        SaturationCurve::Cubic,
    ];
    for curve in curves {
        let zero = soft_clip_sample(0.0, curve);
        assert!(abs_f32(zero) < 1.0e-6);

        let pos = soft_clip_sample(0.5, curve);
        let neg = soft_clip_sample(-0.5, curve);
        assert!(abs_f32(pos + neg) < 1.0e-5);

        let small = soft_clip_sample(0.01, curve);
        assert!(abs_f32(small - 0.01) < 0.001);

        let loud_pos = soft_clip_sample(10.0, curve);
        let loud_neg = soft_clip_sample(-10.0, curve);
        assert!(loud_pos > 0.9 && loud_pos <= 1.0);
        assert!(loud_neg < -0.9 && loud_neg >= -1.0);
        assert!(soft_clip_sample(1.0, curve) > soft_clip_sample(0.5, curve));
    }
}

#[test]
fn test_drive_mix_and_auto_compensation() {
    let Ok(mut sat) = MultibandSaturator::new(48_000.0) else {
        assert!(false);
        return;
    };
    let dry_only = BandParams {
        drive_db: 24.0,
        mix: 0.0,
        dc_block_enabled: false,
        ..BandParams::default()
    };
    let mut b = 0;
    while b < BAND_COUNT {
        assert_eq!(sat.set_band_params(b, dry_only), Ok(()));
        b += 1;
    }
    let in_rms = make_sine_rms(1_000.0, 48_000.0, 4800, 1200) * 0.2;
    let out_dry = measure_output_rms(&mut sat, 1_000.0, 0.2, 4800, 1200);
    assert!(abs_f64(out_dry - in_rms) < 0.01);

    let wet_uncomp = BandParams {
        drive_db: 18.0,
        mix: 1.0,
        auto_compensate: false,
        curve: SaturationCurve::Tanh,
        ..BandParams::default()
    };
    b = 0;
    while b < BAND_COUNT {
        assert_eq!(sat.set_band_params(b, wet_uncomp), Ok(()));
        b += 1;
    }
    let out_loud = measure_output_rms(&mut sat, 1_000.0, 0.2, 4800, 1200);

    let wet_comp = BandParams {
        auto_compensate: true,
        ..wet_uncomp
    };
    b = 0;
    while b < BAND_COUNT {
        assert_eq!(sat.set_band_params(b, wet_comp), Ok(()));
        b += 1;
    }
    let out_comp = measure_output_rms(&mut sat, 1_000.0, 0.2, 4800, 1200);
    assert!(out_loud > out_comp * 1.5);
}

#[test]
fn test_even_bias_and_dc_blocker() {
    let Ok(mut sat) = MultibandSaturator::new(48_000.0) else {
        assert!(false);
        return;
    };
    assert_eq!(sat.set_dc_block_hz(20.0), Ok(()));

    let biased = BandParams {
        drive_db: 12.0,
        even_bias: 0.8,
        odd_bias: 0.0,
        mix: 1.0,
        dc_block_enabled: true,
        curve: SaturationCurve::Tanh,
        ..BandParams::default()
    };
    let mut b = 0;
    while b < BAND_COUNT {
        assert_eq!(sat.set_band_params(b, biased), Ok(()));
        b += 1;
    }

    let mut dc_sum = 0.0_f64;
    let total = 24_000;
    let settle = 12_000;
    let mut idx = 0;
    while idx < total {
        let out = f64::from(sat.process_sample(0.5));
        if idx >= settle {
            dc_sum += out;
        }
        idx += 1;
    }
    let dc_avg = dc_sum / ((total - settle) as f64);
    assert!(abs_f64(dc_avg) < 0.01);
}

#[test]
fn test_odd_bias_changes_harmonic_shaping() {
    let Ok(mut sat_a) = MultibandSaturator::new(48_000.0) else {
        assert!(false);
        return;
    };
    let Ok(mut sat_b) = MultibandSaturator::new(48_000.0) else {
        assert!(false);
        return;
    };
    let params_a = BandParams {
        drive_db: 10.0,
        odd_bias: 0.0,
        curve: SaturationCurve::Tanh,
        ..BandParams::default()
    };
    let params_b = BandParams {
        drive_db: 10.0,
        odd_bias: 0.9,
        curve: SaturationCurve::Tanh,
        ..BandParams::default()
    };
    let mut b = 0;
    while b < BAND_COUNT {
        assert_eq!(sat_a.set_band_params(b, params_a), Ok(()));
        assert_eq!(sat_b.set_band_params(b, params_b), Ok(()));
        b += 1;
    }
    let mut diff_energy = 0.0_f64;
    let mut idx = 0;
    while idx < 2000 {
        let (s, _) = sin_cos_f64(2.0 * PI * 800.0 * (idx as f64) / 48_000.0);
        let a = f64::from(sat_a.process_sample((s * 0.4) as f32));
        let c = f64::from(sat_b.process_sample((s * 0.4) as f32));
        let d = a - c;
        diff_energy += d * d;
        idx += 1;
    }
    assert!(diff_energy > 0.01);
}

#[test]
fn test_bypass_smoothing_transitions_gradually() {
    let Ok(mut sat) = MultibandSaturator::new(48_000.0) else {
        assert!(false);
        return;
    };
    assert_eq!(sat.set_bypass_smooth_ms(10.0), Ok(()));
    assert_eq!(
        sat.set_band_params(
            1,
            BandParams {
                drive_db: 12.0,
                bypass: false,
                ..BandParams::default()
            }
        ),
        Ok(())
    );
    assert_eq!(sat.band_bypass_blend(1), Ok(1.0));

    assert_eq!(
        sat.set_band_params(
            1,
            BandParams {
                drive_db: 12.0,
                bypass: true,
                ..BandParams::default()
            }
        ),
        Ok(())
    );

    let _ = sat.process_sample(0.1);
    let mid_blend = sat.band_bypass_blend(1);
    assert!(matches!(mid_blend, Ok(v) if v > 0.0 && v < 1.0));

    let mut idx = 0;
    while idx < 600 {
        let _ = sat.process_sample(0.1);
        idx += 1;
    }
    assert_eq!(sat.band_bypass_blend(1), Ok(0.0));
}

#[test]
fn test_nan_inf_denormal_protection_and_counts() {
    let Ok(mut sat) = MultibandSaturator::new(48_000.0) else {
        assert!(false);
        return;
    };
    let out_nan = sat.process_sample(f32::NAN);
    let out_inf = sat.process_sample(f32::INFINITY);
    let out_ninf = sat.process_sample(f32::NEG_INFINITY);
    let out_sub = sat.process_sample(1.0e-40_f32);

    assert!(out_nan.is_finite());
    assert!(out_inf.is_finite());
    assert!(out_ninf.is_finite());
    assert!(out_sub.is_finite());

    let stats = sat.stats();
    assert!(stats.nan_count >= 1);
    assert!(stats.inf_count >= 2);
    assert!(stats.denormal_count >= 1);
    assert!(stats.has_anomalies());

    sat.reset_stats();
    assert!(!sat.stats().has_anomalies());
    assert_eq!(sat.stats().clipped_count, 0);
}

#[test]
fn test_block_and_in_place_match_sample_processing() {
    let Ok(mut sat_sample) = MultibandSaturator::new(48_000.0) else {
        assert!(false);
        return;
    };
    let Ok(mut sat_block) = MultibandSaturator::new(48_000.0) else {
        assert!(false);
        return;
    };
    let Ok(mut sat_inplace) = MultibandSaturator::new(48_000.0) else {
        assert!(false);
        return;
    };

    let params = BandParams {
        drive_db: 9.0,
        even_bias: 0.2,
        odd_bias: 0.3,
        mix: 0.7,
        output_gain_db: -1.5,
        curve: SaturationCurve::Cubic,
        ..BandParams::default()
    };
    assert_eq!(sat_sample.set_band_params(2, params), Ok(()));
    assert_eq!(sat_block.set_band_params(2, params), Ok(()));
    assert_eq!(sat_inplace.set_band_params(2, params), Ok(()));

    let mut input = [0.0_f32; 64];
    let mut idx = 0;
    while idx < input.len() {
        let (s, _) = sin_cos_f64(2.0 * PI * 2_200.0 * (idx as f64) / 48_000.0);
        input[idx] = (s * 0.6) as f32;
        idx += 1;
    }

    let mut out_sample = [0.0_f32; 64];
    idx = 0;
    while idx < input.len() {
        out_sample[idx] = sat_sample.process_sample(input[idx]);
        idx += 1;
    }

    let mut out_block = [0.0_f32; 64];
    assert_eq!(sat_block.process_block(&input, &mut out_block), Ok(()));

    let mut out_inplace = input;
    sat_inplace.process_in_place(&mut out_inplace);

    idx = 0;
    while idx < input.len() {
        assert_eq!(out_sample[idx], out_block[idx]);
        assert_eq!(out_sample[idx], out_inplace[idx]);
        idx += 1;
    }
}

#[test]
fn test_set_sample_rate_reconfigures_and_resets() {
    let Ok(mut sat) = MultibandSaturator::new(48_000.0) else {
        assert!(false);
        return;
    };
    assert_eq!(sat.set_sample_rate(96_000.0), Ok(()));
    assert_eq!(sat.sample_rate_hz(), 96_000.0);
    let out = sat.process_sample(0.25);
    assert!(out.is_finite());
    assert_eq!(
        sat.set_sample_rate(4_000.0),
        Err(SaturatorError::InvalidSampleRate)
    );
}

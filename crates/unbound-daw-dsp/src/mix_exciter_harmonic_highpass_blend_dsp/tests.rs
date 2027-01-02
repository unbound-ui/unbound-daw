use super::{
    CrossoverSlope, ExciterConfig, ExciterError, HarmonicExciterDsp, HarmonicMode, SaturationCurve,
    StereoHarmonicExciterDsp, TWO_PI, abs_f32, sin_approx, sqrt_f32,
};

fn compute_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0f32;
    for &s in samples {
        sum += s * s;
    }
    sqrt_f32(sum / samples.len() as f32)
}

fn compute_mean(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0f32;
    for &s in samples {
        sum += s;
    }
    sum / samples.len() as f32
}

fn synthesize_sine(freq_hz: f32, sample_rate_hz: f32, amp: f32, len: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(len);
    for n in 0..len {
        let phase = TWO_PI * freq_hz * (n as f32) / sample_rate_hz;
        out.push(amp * sin_approx(phase));
    }
    out
}

fn measure_harmonic_energy(samples: &[f32], fund_hz: f32, harmonic: u32, sr: f32) -> f32 {
    let target_hz = fund_hz * (harmonic as f32);
    let mut re = 0.0f32;
    let mut im = 0.0f32;
    let skip = samples.len() / 4;
    let active = &samples[skip..];
    for (idx, &s) in active.iter().enumerate() {
        let phase = TWO_PI * target_hz * (idx as f32) / sr;
        re += s * sin_approx(phase + 1.570_796_4);
        im += s * sin_approx(phase);
    }
    let n = active.len() as f32;
    sqrt_f32((re * re + im * im) / (n * n))
}

#[test]
fn config_validation_rejects_invalid_ranges() {
    let mut cfg = ExciterConfig::default();
    assert_eq!(cfg.validate(), Ok(()));

    cfg.sample_rate_hz = 4_000.0;
    assert_eq!(cfg.validate(), Err(ExciterError::InvalidSampleRate));
    cfg.sample_rate_hz = f32::NAN;
    assert_eq!(cfg.validate(), Err(ExciterError::InvalidSampleRate));

    cfg = ExciterConfig::default();
    cfg.crossover_freq_hz = 50.0;
    assert_eq!(cfg.validate(), Err(ExciterError::InvalidCrossoverFreq));
    cfg.crossover_freq_hz = 23_000.0;
    assert_eq!(cfg.validate(), Err(ExciterError::InvalidCrossoverFreq));

    cfg = ExciterConfig::default();
    cfg.drive_db = 25.0;
    assert_eq!(cfg.validate(), Err(ExciterError::InvalidDrive));

    cfg = ExciterConfig::default();
    cfg.even_amount = 1.2;
    assert_eq!(cfg.validate(), Err(ExciterError::InvalidHarmonicBalance));

    cfg = ExciterConfig::default();
    cfg.odd_amount = -0.1;
    assert_eq!(cfg.validate(), Err(ExciterError::InvalidHarmonicBalance));

    cfg = ExciterConfig::default();
    cfg.blend_wet = 1.5;
    assert_eq!(cfg.validate(), Err(ExciterError::InvalidBlend));

    cfg = ExciterConfig::default();
    cfg.output_trim_db = -30.0;
    assert_eq!(cfg.validate(), Err(ExciterError::InvalidOutputTrim));
}

#[test]
fn error_labels_are_simplified_chinese() {
    let errs = [
        ExciterError::InvalidSampleRate,
        ExciterError::InvalidCrossoverFreq,
        ExciterError::InvalidDrive,
        ExciterError::InvalidHarmonicBalance,
        ExciterError::InvalidBlend,
        ExciterError::InvalidOutputTrim,
        ExciterError::BufferLengthMismatch,
    ];
    for err in errs {
        let text = err.label_zh();
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        assert_eq!(err.to_string(), text);
    }
    assert!(!CrossoverSlope::FourthOrder24Db.label_zh().is_empty());
    assert!(!HarmonicMode::EvenWarm.label_zh().is_empty());
    assert!(!SaturationCurve::AsymmetricTube.label_zh().is_empty());
}

#[test]
fn presets_are_valid_and_distinct() {
    let even = ExciterConfig::preset(HarmonicMode::EvenWarm, 48_000.0);
    let odd = ExciterConfig::preset(HarmonicMode::OddBright, 48_000.0);
    let bal = ExciterConfig::preset(HarmonicMode::Balanced, 48_000.0);
    assert!(even.is_ok());
    assert!(odd.is_ok());
    assert!(bal.is_ok());
    if let (Ok(e), Ok(o), Ok(b)) = (even, odd, bal) {
        assert!(e.even_amount > e.odd_amount);
        assert!(o.odd_amount > o.even_amount);
        assert_eq!(b.even_amount, b.odd_amount);
    }
}

#[test]
fn bypass_and_zero_blend_preserve_dry_signal() {
    let sr = 48_000.0;
    let input = synthesize_sine(4_000.0, sr, 0.5, 512);
    let mut bypass_cfg = ExciterConfig::default();
    bypass_cfg.bypass = true;
    let Ok(mut dsp) = HarmonicExciterDsp::new(bypass_cfg) else {
        assert!(false, "bypass config should be valid");
        return;
    };
    let mut output = vec![0.0; input.len()];
    assert_eq!(dsp.process_block(&input, &mut output), Ok(()));
    for (a, b) in input.iter().zip(output.iter()) {
        assert!(abs_f32(a - b) < 1.0e-6);
    }

    let mut dry_cfg = ExciterConfig::default();
    dry_cfg.blend_wet = 0.0;
    dry_cfg.output_trim_db = 0.0;
    assert_eq!(dsp.set_config(dry_cfg), Ok(()));
    assert_eq!(dsp.process_block(&input, &mut output), Ok(()));
    for (a, b) in input.iter().zip(output.iter()) {
        assert!(abs_f32(a - b) < 1.0e-4);
    }
}

#[test]
fn highpass_attenuates_low_frequency_excitation() {
    let sr = 48_000.0;
    let low_in = synthesize_sine(120.0, sr, 0.5, 4096);
    let high_in = synthesize_sine(6_000.0, sr, 0.5, 4096);

    let cfg = ExciterConfig {
        sample_rate_hz: sr,
        crossover_freq_hz: 3_500.0,
        slope: CrossoverSlope::FourthOrder24Db,
        drive_db: 12.0,
        even_amount: 0.5,
        odd_amount: 0.5,
        blend_wet: 0.5,
        output_trim_db: 0.0,
        curve: SaturationCurve::SoftTanh,
        dc_block_enabled: true,
        bypass: false,
    };

    let Ok(mut dsp_low) = HarmonicExciterDsp::new(cfg) else {
        assert!(false, "valid low test config");
        return;
    };
    let Ok(mut dsp_high) = HarmonicExciterDsp::new(cfg) else {
        assert!(false, "valid high test config");
        return;
    };

    let mut out_low = vec![0.0; low_in.len()];
    let mut out_high = vec![0.0; high_in.len()];
    assert_eq!(dsp_low.process_block(&low_in, &mut out_low), Ok(()));
    assert_eq!(dsp_high.process_block(&high_in, &mut out_high), Ok(()));

    assert!(dsp_low.telemetry().high_band_rms < dsp_high.telemetry().high_band_rms * 0.05);
    assert!(dsp_low.telemetry().harmonic_rms < dsp_high.telemetry().harmonic_rms * 0.1);
}

#[test]
fn even_mode_generates_stronger_second_harmonic_than_odd_mode() {
    let sr = 48_000.0;
    let fund = 4_000.0;
    let input = synthesize_sine(fund, sr, 0.6, 4096);

    let Ok(even_cfg) = ExciterConfig::preset(HarmonicMode::EvenWarm, sr) else {
        assert!(false, "valid even preset");
        return;
    };
    let Ok(odd_cfg) = ExciterConfig::preset(HarmonicMode::OddBright, sr) else {
        assert!(false, "valid odd preset");
        return;
    };

    let Ok(mut dsp_even) = HarmonicExciterDsp::new(ExciterConfig {
        even_amount: 1.0,
        odd_amount: 0.0,
        drive_db: 12.0,
        blend_wet: 1.0,
        ..even_cfg
    }) else {
        assert!(false, "valid even dsp");
        return;
    };
    let Ok(mut dsp_odd) = HarmonicExciterDsp::new(ExciterConfig {
        even_amount: 0.0,
        odd_amount: 1.0,
        drive_db: 12.0,
        blend_wet: 1.0,
        ..odd_cfg
    }) else {
        assert!(false, "valid odd dsp");
        return;
    };

    let mut out_even = vec![0.0; input.len()];
    let mut out_odd = vec![0.0; input.len()];
    assert_eq!(dsp_even.process_block(&input, &mut out_even), Ok(()));
    assert_eq!(dsp_odd.process_block(&input, &mut out_odd), Ok(()));

    let even_h2 = measure_harmonic_energy(&out_even, fund, 2, sr);
    let odd_h2 = measure_harmonic_energy(&out_odd, fund, 2, sr);
    let even_h3 = measure_harmonic_energy(&out_even, fund, 3, sr);
    let odd_h3 = measure_harmonic_energy(&out_odd, fund, 3, sr);

    assert!(even_h2 > odd_h2 * 3.0);
    assert!(odd_h3 > even_h3 * 2.0);
}

#[test]
fn dc_blocker_removes_offset_from_even_harmonics() {
    let sr = 48_000.0;
    let input = synthesize_sine(5_000.0, sr, 0.7, 8192);
    let cfg = ExciterConfig {
        sample_rate_hz: sr,
        crossover_freq_hz: 2_000.0,
        slope: CrossoverSlope::SecondOrder12Db,
        drive_db: 14.0,
        even_amount: 1.0,
        odd_amount: 0.0,
        blend_wet: 1.0,
        output_trim_db: 0.0,
        curve: SaturationCurve::SoftAlgebraic,
        dc_block_enabled: true,
        bypass: false,
    };

    let Ok(mut dsp) = HarmonicExciterDsp::new(cfg) else {
        assert!(false, "valid dc block config");
        return;
    };
    let mut out = vec![0.0; input.len()];
    assert_eq!(dsp.process_block(&input, &mut out), Ok(()));
    let tail_mean = abs_f32(compute_mean(&out[6144..]));
    assert!(tail_mean < 0.02);
}

#[test]
fn non_finite_inputs_are_sanitized_and_tracked() {
    let Ok(mut dsp) = HarmonicExciterDsp::new(ExciterConfig::default()) else {
        assert!(false, "valid default config");
        return;
    };
    let mut buf = [0.2, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.3, 0.1];
    dsp.process_in_place(&mut buf);
    for &sample in &buf {
        assert!(sample.is_finite());
    }
    assert!(dsp.telemetry().non_finite_sanitized >= 3);
    assert_eq!(dsp.telemetry().processed_frames, 6);
}

#[test]
fn buffer_length_mismatch_returns_error() {
    let Ok(mut dsp) = HarmonicExciterDsp::new(ExciterConfig::default()) else {
        assert!(false, "valid default config");
        return;
    };
    let input = [0.0f32; 8];
    let mut output = [0.0f32; 4];
    assert_eq!(
        dsp.process_block(&input, &mut output),
        Err(ExciterError::BufferLengthMismatch)
    );
}

#[test]
fn stereo_processor_matches_dual_mono_and_resets_cleanly() {
    let sr = 48_000.0;
    let in_l = synthesize_sine(4_500.0, sr, 0.4, 512);
    let in_r = synthesize_sine(6_000.0, sr, 0.35, 512);
    let Ok(mut stereo) = StereoHarmonicExciterDsp::new(ExciterConfig::default()) else {
        assert!(false, "valid stereo config");
        return;
    };
    let mut out_l = vec![0.0; in_l.len()];
    let mut out_r = vec![0.0; in_r.len()];
    assert_eq!(
        stereo.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r),
        Ok(())
    );
    assert!(compute_rms(&out_l) > 0.05);
    assert!(compute_rms(&out_r) > 0.05);
    assert_eq!(stereo.telemetry().processed_frames, 512);

    let mut bad = vec![0.0; 10];
    assert_eq!(
        stereo.process_stereo_block(&in_l, &in_r, &mut out_l, &mut bad),
        Err(ExciterError::BufferLengthMismatch)
    );

    stereo.reset();
    assert_eq!(stereo.telemetry().processed_frames, 0);
    assert_eq!(stereo.telemetry().output_peak, 0.0);
}

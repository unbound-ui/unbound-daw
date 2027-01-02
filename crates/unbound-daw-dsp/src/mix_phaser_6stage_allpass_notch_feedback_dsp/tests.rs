use super::{LfoWaveform, PhaserConfig, PhaserError, SixStagePhaserDsp, sin_unit, tan_half_omega};

fn measure_steady_rms(dsp: &mut SixStagePhaserDsp, freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let settle_samples = 4_096usize;
    let measure_samples = 8_192usize;
    let mut phase = 0.0_f64;
    let inc = freq_hz / sample_rate_hz;
    for _ in 0..settle_samples {
        let input = sin_unit(phase) as f32;
        let _ = dsp.process_mono(input);
        phase += inc;
    }
    let mut sum_sq = 0.0_f64;
    for _ in 0..measure_samples {
        let input = sin_unit(phase) as f32;
        let output = dsp.process_mono(input) as f64;
        sum_sq += output * output;
        phase += inc;
    }
    (sum_sq / (measure_samples as f64)).sqrt()
}

#[test]
fn stage_count_is_six() -> Result<(), PhaserError> {
    let dsp = SixStagePhaserDsp::new(PhaserConfig::default())?;
    assert_eq!(dsp.stage_count(), 6);
    Ok(())
}

#[test]
fn config_validation_rejects_out_of_range_and_uses_chinese_messages() {
    let cases = [
        (
            PhaserConfig {
                sample_rate_hz: 1_000.0,
                ..PhaserConfig::default()
            },
            PhaserError::InvalidSampleRate,
        ),
        (
            PhaserConfig {
                min_freq_hz: 5.0,
                ..PhaserConfig::default()
            },
            PhaserError::InvalidMinFrequency,
        ),
        (
            PhaserConfig {
                min_freq_hz: 500.0,
                max_freq_hz: 400.0,
                ..PhaserConfig::default()
            },
            PhaserError::InvalidMaxFrequency,
        ),
        (
            PhaserConfig {
                lfo_rate_hz: 25.0,
                ..PhaserConfig::default()
            },
            PhaserError::InvalidLfoRate,
        ),
        (
            PhaserConfig {
                feedback: 0.99,
                ..PhaserConfig::default()
            },
            PhaserError::InvalidFeedback,
        ),
        (
            PhaserConfig {
                wet_mix: 1.2,
                ..PhaserConfig::default()
            },
            PhaserError::InvalidWetMix,
        ),
        (
            PhaserConfig {
                stereo_phase_offset_cycles: 1.0,
                ..PhaserConfig::default()
            },
            PhaserError::InvalidStereoOffset,
        ),
        (
            PhaserConfig {
                output_gain_db: 18.0,
                ..PhaserConfig::default()
            },
            PhaserError::InvalidOutputGain,
        ),
    ];

    for (cfg, expected) in cases {
        assert_eq!(SixStagePhaserDsp::new(cfg).err(), Some(expected));
        assert!(expected.as_str().chars().any(|c| c > '\x7f'));
    }
}

#[test]
fn dry_mix_zero_passes_input_unchanged() -> Result<(), PhaserError> {
    let cfg = PhaserConfig {
        wet_mix: 0.0,
        feedback: 0.5,
        output_gain_db: 0.0,
        ..PhaserConfig::default()
    };
    let mut dsp = SixStagePhaserDsp::new(cfg)?;
    for idx in 0..256 {
        let x = sin_unit(idx as f64 * 0.031_25) as f32;
        let y = dsp.process_mono(x);
        assert!((y - x).abs() < 1.0e-6);
    }
    Ok(())
}

#[test]
fn pure_allpass_preserves_unity_magnitude_without_feedback() -> Result<(), PhaserError> {
    let sample_rate_hz = 48_000.0;
    let cfg = PhaserConfig {
        sample_rate_hz,
        min_freq_hz: 1_000.0,
        max_freq_hz: 1_000.1,
        lfo_rate_hz: 0.0,
        feedback: 0.0,
        wet_mix: 1.0,
        output_gain_db: 0.0,
        stereo_phase_offset_cycles: 0.0,
        waveform: LfoWaveform::Sine,
    };
    let mut dsp = SixStagePhaserDsp::new(cfg)?;
    let input_rms = (0.5_f64).sqrt();
    for test_hz in [120.0, 500.0, 1_000.0, 3_500.0, 9_000.0] {
        let out_rms = measure_steady_rms(&mut dsp, test_hz, sample_rate_hz);
        assert!((out_rms - input_rms).abs() < 0.01);
    }
    Ok(())
}

#[test]
fn six_stage_allpass_creates_three_deep_notches_at_half_mix() -> Result<(), PhaserError> {
    let sample_rate_hz = 48_000.0;
    let center_hz = 1_200.0;
    let notches = SixStagePhaserDsp::notch_frequencies_hz(center_hz, sample_rate_hz);
    assert!(notches[0] < notches[1] && notches[1] < notches[2]);

    let cfg = PhaserConfig {
        sample_rate_hz,
        min_freq_hz: center_hz,
        max_freq_hz: center_hz + 0.01,
        lfo_rate_hz: 0.0,
        feedback: 0.0,
        wet_mix: 0.5,
        output_gain_db: 0.0,
        stereo_phase_offset_cycles: 0.0,
        waveform: LfoWaveform::Sine,
    };
    for notch_hz in notches {
        let mut dsp = SixStagePhaserDsp::new(cfg)?;
        let out_rms = measure_steady_rms(&mut dsp, notch_hz, sample_rate_hz);
        assert!(out_rms < 0.02);
    }
    Ok(())
}

#[test]
fn log_frequency_lfo_sweep_hits_geometric_mean_at_midpoint() -> Result<(), PhaserError> {
    let cfg = PhaserConfig {
        min_freq_hz: 200.0,
        max_freq_hz: 3_200.0,
        lfo_rate_hz: 0.0,
        waveform: LfoWaveform::Triangle,
        ..PhaserConfig::default()
    };
    let mut dsp = SixStagePhaserDsp::new(cfg)?;
    dsp.set_lfo_phase(0.0);
    let _ = dsp.process_mono(0.0);
    let f_min = dsp.telemetry().current_freq_l_hz;
    assert!((f_min - 200.0).abs() < 1.0e-3);

    dsp.set_lfo_phase(0.25);
    let _ = dsp.process_mono(0.0);
    let f_mid = dsp.telemetry().current_freq_l_hz;
    assert!((f_mid - 800.0).abs() < 1.0e-2);

    dsp.set_lfo_phase(0.5);
    let _ = dsp.process_mono(0.0);
    let f_max = dsp.telemetry().current_freq_l_hz;
    assert!((f_max - 3_200.0).abs() < 1.0e-2);
    Ok(())
}

#[test]
fn positive_and_negative_feedback_remain_stable_and_differ() -> Result<(), PhaserError> {
    let pos_cfg = PhaserConfig {
        feedback: 0.85,
        wet_mix: 0.5,
        lfo_rate_hz: 0.0,
        ..PhaserConfig::default()
    };
    let neg_cfg = PhaserConfig {
        feedback: -0.85,
        wet_mix: 0.5,
        lfo_rate_hz: 0.0,
        ..PhaserConfig::default()
    };
    let mut pos_dsp = SixStagePhaserDsp::new(pos_cfg)?;
    let mut neg_dsp = SixStagePhaserDsp::new(neg_cfg)?;

    let mut diff_energy = 0.0_f64;
    for i in 0..2_048 {
        let input = if i == 0 { 1.0_f32 } else { 0.0_f32 };
        let y_pos = pos_dsp.process_mono(input);
        let y_neg = neg_dsp.process_mono(input);
        assert!(y_pos.is_finite() && y_pos.abs() < 4.0);
        assert!(y_neg.is_finite() && y_neg.abs() < 4.0);
        let d = (y_pos - y_neg) as f64;
        diff_energy += d * d;
    }
    assert!(diff_energy > 0.1);
    Ok(())
}

#[test]
fn stereo_block_applies_phase_offset_and_rejects_mismatch() -> Result<(), PhaserError> {
    let cfg = PhaserConfig {
        stereo_phase_offset_cycles: 0.5,
        lfo_rate_hz: 1.0,
        waveform: LfoWaveform::RampUp,
        ..PhaserConfig::default()
    };
    let mut dsp = SixStagePhaserDsp::new(cfg)?;
    let mut left = [0.25_f32; 64];
    let mut right = [0.25_f32; 64];
    assert!(dsp.process_stereo_block(&mut left, &mut right).is_ok());
    let tel = dsp.telemetry();
    assert!((tel.current_freq_l_hz - tel.current_freq_r_hz).abs() > 100.0);

    let mut short_right = [0.0_f32; 32];
    assert_eq!(
        dsp.process_stereo_block(&mut left, &mut short_right),
        Err(PhaserError::BufferLengthMismatch)
    );
    Ok(())
}

#[test]
fn allpass_coefficient_at_quarter_sample_rate_is_zero() {
    let sr = 48_000.0;
    let coeff = SixStagePhaserDsp::allpass_coefficient_for_hz(sr * 0.25, sr);
    assert!(coeff.abs() < 1.0e-10);
    let t = tan_half_omega(sr * 0.25, sr);
    assert!((t - 1.0).abs() < 1.0e-10);
}

#[test]
fn nan_and_inf_inputs_are_sanitized() -> Result<(), PhaserError> {
    let mut dsp = SixStagePhaserDsp::new(PhaserConfig::default())?;
    let out_nan = dsp.process_mono(f32::NAN);
    let out_inf = dsp.process_mono(f32::INFINITY);
    let out_neg_inf = dsp.process_mono(f32::NEG_INFINITY);
    assert!(out_nan.is_finite());
    assert!(out_inf.is_finite());
    assert!(out_neg_inf.is_finite());
    Ok(())
}

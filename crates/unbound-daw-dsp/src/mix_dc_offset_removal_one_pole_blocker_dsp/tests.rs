use super::*;

#[test]
fn cutoff_and_pole_round_trip() -> Result<(), DcBlockerError> {
    let sr = 48_000.0;
    let mut prev_pole = 1.0;
    for fc in [1.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0] {
        let pole = OnePoleDcBlockerDsp::cutoff_to_pole(fc, sr)?;
        assert!(pole >= OnePoleDcBlockerDsp::min_pole_coefficient());
        assert!(pole <= OnePoleDcBlockerDsp::max_pole_coefficient());
        assert!(pole < prev_pole);
        prev_pole = pole;
        let recovered = OnePoleDcBlockerDsp::pole_to_cutoff(pole, sr)?;
        assert!((recovered - fc).abs() < 1.0e-6);
    }
    Ok(())
}

#[test]
fn removes_pure_dc_offset() -> Result<(), DcBlockerError> {
    let cfg = DcBlockerConfig::default_with_rate(48_000.0, 2)?;
    let mut dsp = OnePoleDcBlockerDsp::new(cfg)?;
    let mut last = 1.0;
    for _ in 0..24_000 {
        last = dsp.process_sample_f64(0, 0.5)?;
    }
    assert!(last.abs() < 1.0e-4);
    let tel = dsp.telemetry(0)?;
    assert!((tel.last_dc_estimate - 0.5).abs() < 1.0e-3);
    assert_eq!(tel.processed_samples, 24_000);
    assert_eq!(tel.non_finite_input_count, 0);
    Ok(())
}

#[test]
fn preserves_ac_sine_while_removing_dc() -> Result<(), DcBlockerError> {
    let sr = 48_000.0;
    let mut cfg = DcBlockerConfig::default_with_rate(sr, 1)?;
    cfg.cutoff_hz = 10.0;
    let mut dsp = OnePoleDcBlockerDsp::new(cfg)?;
    let freq = 1_000.0;
    let dc = 0.35;
    let amp = 0.4;
    let mut sum = 0.0;
    let mut peak = 0.0_f64;
    let measure_count = 4_800_usize;
    for i in 0..24_000 {
        let phase = TWO_PI * freq * (i as f64) / sr;
        let x = dc + amp * cos_f64(phase);
        let y = dsp.process_sample_f64(0, x)?;
        if i >= 24_000 - measure_count {
            sum += y;
            if y.abs() > peak {
                peak = y.abs();
            }
        }
    }
    let mean = sum / (measure_count as f64);
    assert!(mean.abs() < 5.0e-3);
    assert!((peak - amp).abs() < 0.02);
    Ok(())
}

#[test]
fn unity_nyquist_normalization_matches_target_gain() -> Result<(), DcBlockerError> {
    let sr = 48_000.0;
    let mut cfg_norm = DcBlockerConfig::default_with_rate(sr, 1)?;
    cfg_norm.cutoff_hz = 200.0;
    cfg_norm.normalization = DcBlockerNormalization::UnityNyquist;
    let mut dsp_norm = OnePoleDcBlockerDsp::new(cfg_norm)?;

    let mut cfg_classic = cfg_norm;
    cfg_classic.normalization = DcBlockerNormalization::Classic;
    let mut dsp_classic = OnePoleDcBlockerDsp::new(cfg_classic)?;

    let mut peak_norm = 0.0_f64;
    let mut peak_classic = 0.0_f64;
    for i in 0..4_000 {
        let x = if i % 2 == 0 { 1.0 } else { -1.0 };
        let yn = dsp_norm.process_sample_f64(0, x)?;
        let yc = dsp_classic.process_sample_f64(0, x)?;
        if i >= 3_000 {
            if yn.abs() > peak_norm {
                peak_norm = yn.abs();
            }
            if yc.abs() > peak_classic {
                peak_classic = yc.abs();
            }
        }
    }
    assert!((peak_norm - 1.0).abs() < 1.0e-3);
    assert!(peak_classic > peak_norm);
    Ok(())
}

#[test]
fn multichannel_state_is_independent() -> Result<(), DcBlockerError> {
    let cfg = DcBlockerConfig::default_with_rate(48_000.0, 4)?;
    let mut dsp = OnePoleDcBlockerDsp::new(cfg)?;
    let mut buf = [0.0_f32; 8];
    for frame in 0..2 {
        buf[frame * 4] = 0.75;
        buf[frame * 4 + 1] = 0.0;
        buf[frame * 4 + 2] = -0.5;
        buf[frame * 4 + 3] = 0.0;
    }
    dsp.process_interleaved_f32(&mut buf)?;
    assert!(buf[1].abs() == 0.0);
    assert!(buf[3].abs() == 0.0);
    assert!(buf[5].abs() == 0.0);
    assert!(buf[7].abs() == 0.0);
    assert!(buf[0].abs() > 0.5);
    assert!(buf[2].abs() > 0.3);
    Ok(())
}

#[test]
fn smooth_reset_prevents_pop_step() -> Result<(), DcBlockerError> {
    let mut cfg = DcBlockerConfig::default_with_rate(48_000.0, 1)?;
    cfg.reset_fade_ms = 2.0;
    cfg.bypassed = false;
    let mut dsp = OnePoleDcBlockerDsp::new(cfg)?;
    assert_eq!(dsp.reset_fade_samples(), 96);
    for _ in 0..100 {
        let _ = dsp.process_sample_f64(0, 0.8)?;
    }
    dsp.reset_channel_smooth(0)?;
    assert!(dsp.telemetry(0)?.reset_fade_active);
    let first = dsp.process_sample_f64(0, 0.8)?;
    assert!(first.abs() < 1.0e-12);
    let second = dsp.process_sample_f64(0, 0.8)?;
    assert!(second.abs() < 1.0e-3);
    let mut last = 0.0;
    for _ in 0..200 {
        last = dsp.process_sample_f64(0, 0.8)?;
    }
    assert!(!dsp.telemetry(0)?.reset_fade_active);
    assert!(last.abs() > 0.5);
    Ok(())
}

#[test]
fn parameter_and_bypass_smoothing_converges() -> Result<(), DcBlockerError> {
    let mut cfg = DcBlockerConfig::default_with_rate(48_000.0, 1)?;
    cfg.smooth_time_ms = 5.0;
    let mut dsp = OnePoleDcBlockerDsp::new(cfg)?;
    let initial_pole = dsp.current_pole();
    dsp.set_cutoff_hz(100.0)?;
    let target_pole = dsp.target_pole();
    assert!(target_pole < initial_pole);
    let _ = dsp.process_sample_f64(0, 0.0)?;
    assert!(dsp.current_pole() < initial_pole);
    assert!(dsp.current_pole() > target_pole);
    for _ in 0..5_000 {
        let _ = dsp.process_sample_f64(0, 0.0)?;
    }
    assert!((dsp.current_pole() - target_pole).abs() < 1.0e-6);

    dsp.set_bypassed(true);
    let _ = dsp.process_sample_f64(0, 0.5)?;
    assert!(dsp.current_wet() < 1.0);
    assert!(dsp.current_wet() > 0.0);
    for _ in 0..5_000 {
        let _ = dsp.process_sample_f64(0, 0.5)?;
    }
    assert!((dsp.current_wet() - 0.0).abs() < 1.0e-6);
    let out = dsp.process_sample_f64(0, 0.5)?;
    assert!((out - 0.5).abs() < 1.0e-5);
    Ok(())
}

#[test]
fn rejects_invalid_parameters_with_chinese_messages() {
    let bad_sr = DcBlockerConfig::default_with_rate(1_000.0, 2);
    assert_eq!(bad_sr.err(), Some(DcBlockerError::InvalidSampleRate));
    if let Err(err) = bad_sr {
        assert!(!err.message_zh().is_ascii());
    }

    let bad_ch = DcBlockerConfig::default_with_rate(48_000.0, 0);
    assert_eq!(bad_ch.err(), Some(DcBlockerError::InvalidChannelCount));

    let bad_ch_hi = DcBlockerConfig::default_with_rate(48_000.0, 33);
    assert_eq!(bad_ch_hi.err(), Some(DcBlockerError::InvalidChannelCount));

    if let Ok(mut cfg) = DcBlockerConfig::default_with_rate(48_000.0, 2) {
        cfg.cutoff_hz = f64::NAN;
        assert_eq!(
            OnePoleDcBlockerDsp::new(cfg).err(),
            Some(DcBlockerError::NonFiniteParameter)
        );
        cfg.cutoff_hz = 500.0;
        assert_eq!(
            OnePoleDcBlockerDsp::new(cfg).err(),
            Some(DcBlockerError::InvalidCutoffFrequency)
        );
        cfg.cutoff_hz = 10.0;
        cfg.smooth_time_ms = -1.0;
        assert_eq!(
            OnePoleDcBlockerDsp::new(cfg).err(),
            Some(DcBlockerError::InvalidSmoothingTime)
        );
        cfg.smooth_time_ms = 5.0;
        cfg.reset_fade_ms = 100.0;
        assert_eq!(
            OnePoleDcBlockerDsp::new(cfg).err(),
            Some(DcBlockerError::InvalidResetFadeTime)
        );
        cfg.reset_fade_ms = 2.0;
        cfg.min_cutoff_hz = 50.0;
        cfg.max_cutoff_hz = 20.0;
        assert_eq!(
            OnePoleDcBlockerDsp::new(cfg).err(),
            Some(DcBlockerError::InvalidCutoffRange)
        );
    }

    assert_eq!(
        OnePoleDcBlockerDsp::cutoff_to_pole(0.0, 48_000.0).err(),
        Some(DcBlockerError::InvalidCutoffFrequency)
    );
    assert_eq!(
        OnePoleDcBlockerDsp::pole_to_cutoff(0.1, 48_000.0).err(),
        Some(DcBlockerError::InvalidPoleCoefficient)
    );
    assert_eq!(
        OnePoleDcBlockerDsp::pole_to_cutoff(1.0, 48_000.0).err(),
        Some(DcBlockerError::InvalidPoleCoefficient)
    );
}

#[test]
fn handles_buffer_mismatch_and_channel_bounds() -> Result<(), DcBlockerError> {
    let cfg = DcBlockerConfig::default_with_rate(48_000.0, 2)?;
    let mut dsp = OnePoleDcBlockerDsp::new(cfg)?;
    let input = [0.1_f64; 4];
    let mut output = [0.0_f64; 3];
    assert_eq!(
        dsp.process_block_f64(0, &input, &mut output).err(),
        Some(DcBlockerError::BufferLengthMismatch)
    );
    assert_eq!(
        dsp.process_sample_f64(2, 0.0).err(),
        Some(DcBlockerError::ChannelIndexOutOfRange)
    );
    let mut odd = [0.0_f32; 3];
    assert_eq!(
        dsp.process_interleaved_f32(&mut odd).err(),
        Some(DcBlockerError::BufferLengthMismatch)
    );
    Ok(())
}

#[test]
fn recovers_from_non_finite_and_remains_numerically_stable() -> Result<(), DcBlockerError> {
    let cfg = DcBlockerConfig::default_with_rate(96_000.0, 1)?;
    let mut dsp = OnePoleDcBlockerDsp::new(cfg)?;
    let _ = dsp.process_sample_f64(0, f64::NAN)?;
    let _ = dsp.process_sample_f64(0, f64::INFINITY)?;
    let _ = dsp.process_sample_f64(0, f64::NEG_INFINITY)?;
    assert_eq!(dsp.telemetry(0)?.non_finite_input_count, 3);
    let mut out = 0.0;
    for i in 0..100_000 {
        let x = if i % 10_000 == 0 { 1.0 } else { 1.0e-30 };
        out = dsp.process_sample_f64(0, x)?;
        assert!(out.is_finite());
    }
    assert!(out.abs() < 1.0e-2);
    dsp.set_cutoff_hz(1.0)?;
    dsp.snap_smoothing();
    let x_block = [0.25_f32; 64];
    let mut y_block = [0.0_f32; 64];
    dsp.process_block_f32(0, &x_block, &mut y_block)?;
    for sample in y_block {
        assert!(sample.is_finite());
    }
    dsp.reset_all();
    assert_eq!(dsp.telemetry(0)?.last_dc_estimate, 0.0);
    Ok(())
}

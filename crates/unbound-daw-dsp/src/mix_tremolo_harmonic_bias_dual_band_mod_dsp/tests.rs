use super::*;

fn default_engine() -> Result<DualBandHarmonicBiasTremolo, TremoloError> {
    DualBandHarmonicBiasTremolo::new(48_000.0, HarmonicBiasTremoloConfig::default())
}

#[test]
fn validates_sample_rate_and_config_bounds() -> Result<(), TremoloError> {
    let cfg = HarmonicBiasTremoloConfig::default();
    assert_eq!(
        DualBandHarmonicBiasTremolo::new(4_000.0, cfg).err(),
        Some(TremoloError::InvalidSampleRate)
    );
    assert_eq!(
        DualBandHarmonicBiasTremolo::new(f32::NAN, cfg).err(),
        Some(TremoloError::InvalidSampleRate)
    );

    let mut bad = cfg;
    bad.crossover_hz = 50.0;
    assert_eq!(
        bad.validate(48_000.0),
        Err(TremoloError::InvalidCrossoverHz)
    );

    bad = cfg;
    bad.rate_hz = 25.0;
    assert_eq!(bad.validate(48_000.0), Err(TremoloError::InvalidRateHz));

    bad = cfg;
    bad.depth_low = 1.2;
    assert_eq!(bad.validate(48_000.0), Err(TremoloError::InvalidDepth));

    bad = cfg;
    bad.harmonic_phase_deg = 400.0;
    assert_eq!(bad.validate(48_000.0), Err(TremoloError::InvalidPhaseDeg));

    bad = cfg;
    bad.bias_offset = 0.95;
    assert_eq!(bad.validate(48_000.0), Err(TremoloError::InvalidBiasOffset));

    bad = cfg;
    bad.drive = -0.1;
    assert_eq!(bad.validate(48_000.0), Err(TremoloError::InvalidDrive));

    bad = cfg;
    bad.mix = 1.5;
    assert_eq!(bad.validate(48_000.0), Err(TremoloError::InvalidMix));

    bad = cfg;
    bad.output_gain_db = 18.0;
    assert_eq!(
        bad.validate(48_000.0),
        Err(TremoloError::InvalidOutputGainDb)
    );

    bad = cfg;
    bad.auto_depth_sens = f32::INFINITY;
    assert_eq!(
        bad.validate(48_000.0),
        Err(TremoloError::InvalidAutoDepthSens)
    );

    assert!(DualBandHarmonicBiasTremolo::new(48_000.0, cfg).is_ok());
    Ok(())
}

#[test]
fn chinese_error_messages_are_present() {
    let errors = [
        TremoloError::InvalidSampleRate,
        TremoloError::InvalidCrossoverHz,
        TremoloError::InvalidRateHz,
        TremoloError::InvalidDepth,
        TremoloError::InvalidPhaseDeg,
        TremoloError::InvalidBiasOffset,
        TremoloError::InvalidDrive,
        TremoloError::InvalidMix,
        TremoloError::InvalidOutputGainDb,
        TremoloError::InvalidAutoDepthSens,
        TremoloError::BufferLengthMismatch,
    ];
    for err in errors {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn silence_in_produces_strict_silence_out() -> Result<(), TremoloError> {
    let mut eng = default_engine()?;
    for _ in 0..2_048 {
        let (l, r) = eng.process_frame(0.0, 0.0);
        assert!(l.abs() < 1.0e-6);
        assert!(r.abs() < 1.0e-6);
    }
    Ok(())
}

#[test]
fn zero_depth_zero_drive_preserves_energy() -> Result<(), TremoloError> {
    let cfg = HarmonicBiasTremoloConfig {
        depth_low: 0.0,
        depth_high: 0.0,
        drive: 0.0,
        bias_offset: 0.0,
        mix: 1.0,
        output_gain_db: 0.0,
        ..HarmonicBiasTremoloConfig::default()
    };
    let mut eng = DualBandHarmonicBiasTremolo::new(48_000.0, cfg)?;
    let mut in_energy = 0.0f32;
    let mut out_energy = 0.0f32;
    let freq = 850.0f32;
    for i in 0..4_800usize {
        let x = sin_approx(TAU * freq * (i as f32) / 48_000.0) * 0.5;
        let (y, _) = eng.process_frame(x, x);
        if i >= 1_000 {
            in_energy += x * x;
            out_energy += y * y;
        }
    }
    let ratio = out_energy / in_energy;
    assert!((ratio - 1.0).abs() < 0.05);
    Ok(())
}

#[test]
fn harmonic_phase_opposition_modulates_bands_in_counterphase() -> Result<(), TremoloError> {
    let mut eng = default_engine()?;
    let mut min_sum_abs = 2.0f32;
    let mut max_sum_abs = 0.0f32;
    for _ in 0..12_000 {
        let _ = eng.process_frame(0.25, 0.25);
        let t = eng.telemetry();
        let sum = (t.lfo_low_left + t.lfo_high_left).abs();
        if sum < min_sum_abs {
            min_sum_abs = sum;
        }
        if sum > max_sum_abs {
            max_sum_abs = sum;
        }
    }
    assert!(max_sum_abs < 1.0e-3);
    assert!(min_sum_abs < 1.0e-3);
    Ok(())
}

#[test]
fn all_waveforms_produce_bounded_finite_output() -> Result<(), TremoloError> {
    let waveforms = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::AsymmetricTube,
        LfoWaveform::SoftSquare,
    ];
    for wf in waveforms {
        let cfg = HarmonicBiasTremoloConfig {
            waveform: wf,
            drive: 0.75,
            bias_offset: 0.45,
            depth_low: 0.9,
            depth_high: 0.9,
            ..HarmonicBiasTremoloConfig::default()
        };
        let mut eng = DualBandHarmonicBiasTremolo::new(48_000.0, cfg)?;
        for i in 0..4_000usize {
            let x = sin_approx(TAU * 440.0 * (i as f32) / 48_000.0) * 0.6;
            let (l, r) = eng.process_frame(x, -x);
            assert!(l.is_finite() && r.is_finite());
            assert!(l.abs() < 2.0 && r.abs() < 2.0);
        }
    }
    Ok(())
}

#[test]
fn stereo_block_rejects_mismatched_buffers_and_processes_valid_block() -> Result<(), TremoloError> {
    let mut eng = default_engine()?;
    let in_l = [0.2f32; 64];
    let in_r = [0.2f32; 32];
    let mut out_l = [0.0f32; 64];
    let mut out_r = [0.0f32; 64];
    assert_eq!(
        eng.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r),
        Err(TremoloError::BufferLengthMismatch)
    );

    let in_r_ok = [0.2f32; 64];
    eng.process_stereo_block(&in_l, &in_r_ok, &mut out_l, &mut out_r)?;
    assert!(out_l.iter().all(|v| v.is_finite()));
    assert!(out_r.iter().all(|v| v.is_finite()));
    Ok(())
}

#[test]
fn non_finite_input_is_sanitized() -> Result<(), TremoloError> {
    let mut eng = default_engine()?;
    let (l, r) = eng.process_frame(f32::NAN, f32::INFINITY);
    assert!(l.is_finite() && r.is_finite());
    Ok(())
}

#[test]
fn reset_restores_initial_state() -> Result<(), TremoloError> {
    let mut eng = default_engine()?;
    for i in 0..500usize {
        let x = sin_approx(TAU * 220.0 * (i as f32) / 48_000.0) * 0.4;
        let _ = eng.process_frame(x, x);
    }
    eng.reset();
    let t = eng.telemetry();
    assert_eq!(t.env_level, 0.0);
    assert_eq!(t.peak_out, 0.0);
    let (l, r) = eng.process_frame(0.0, 0.0);
    assert_eq!(l, 0.0);
    assert_eq!(r, 0.0);
    Ok(())
}

#[test]
fn math_helpers_stay_accurate() {
    assert!((sin_approx(0.0)).abs() < 1.0e-5);
    assert!((sin_approx(FRAC_PI_2) - 1.0).abs() < 1.0e-5);
    assert!((cos_approx(0.0) - 1.0).abs() < 1.0e-5);
    assert!((tanh_approx(0.0)).abs() < 1.0e-6);
    assert!((tanh_approx(3.0) - 1.0).abs() < 0.05);
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-4);
    assert!((db_to_linear(6.0) - 1.995).abs() < 0.02);
}

#[test]
fn set_sample_rate_and_set_config_update_state() -> Result<(), TremoloError> {
    let mut eng = default_engine()?;
    let mut cfg = eng.config();
    cfg.rate_hz = 6.5;
    cfg.crossover_hz = 1_200.0;
    eng.set_config(cfg)?;
    eng.set_sample_rate(96_000.0)?;
    assert_eq!(eng.sample_rate(), 96_000.0);
    assert_eq!(eng.config().rate_hz, 6.5);
    assert_eq!(eng.config().crossover_hz, 1_200.0);
    assert_eq!(
        eng.set_sample_rate(1_000.0),
        Err(TremoloError::InvalidSampleRate)
    );
    Ok(())
}

use super::*;

#[test]
fn validation_rejects_invalid_parameters_with_chinese_messages() {
    let mut cfg = VelvetConfig::subtle_stereo_widen(48_000.0);

    cfg.sample_rate_hz = 4_000.0;
    let err = VelvetNoiseConvolverDecorrelator::new(cfg).err();
    assert_eq!(err, Some(VelvetDspError::InvalidSampleRate));
    assert!(format!("{}", VelvetDspError::InvalidSampleRate).contains("采样率无效"));

    cfg = VelvetConfig::subtle_stereo_widen(48_000.0);
    cfg.density_hz = 5.0;
    assert_eq!(
        VelvetNoiseConvolverDecorrelator::new(cfg).err(),
        Some(VelvetDspError::InvalidDensity)
    );

    cfg = VelvetConfig::subtle_stereo_widen(48_000.0);
    cfg.duration_ms = 500.0;
    assert_eq!(
        VelvetNoiseConvolverDecorrelator::new(cfg).err(),
        Some(VelvetDspError::InvalidDuration)
    );

    cfg = VelvetConfig::subtle_stereo_widen(48_000.0);
    cfg.jitter = 1.5;
    assert_eq!(
        VelvetNoiseConvolverDecorrelator::new(cfg).err(),
        Some(VelvetDspError::InvalidJitter)
    );

    cfg = VelvetConfig::subtle_stereo_widen(48_000.0);
    cfg.decay_db = -1.0;
    assert_eq!(
        VelvetNoiseConvolverDecorrelator::new(cfg).err(),
        Some(VelvetDspError::InvalidDecayDb)
    );

    cfg = VelvetConfig::subtle_stereo_widen(48_000.0);
    cfg.stages = 0;
    assert_eq!(
        VelvetNoiseConvolverDecorrelator::new(cfg).err(),
        Some(VelvetDspError::InvalidStages)
    );

    cfg = VelvetConfig::subtle_stereo_widen(48_000.0);
    cfg.decorrelation = -0.1;
    assert_eq!(
        VelvetNoiseConvolverDecorrelator::new(cfg).err(),
        Some(VelvetDspError::InvalidDecorrelation)
    );

    cfg = VelvetConfig::subtle_stereo_widen(48_000.0);
    cfg.dry_wet_mix = f64::NAN;
    assert_eq!(
        VelvetNoiseConvolverDecorrelator::new(cfg).err(),
        Some(VelvetDspError::InvalidMix)
    );

    cfg = VelvetConfig::subtle_stereo_widen(48_000.0);
    cfg.mono_crossover_hz = 2_000.0;
    assert_eq!(
        VelvetNoiseConvolverDecorrelator::new(cfg).err(),
        Some(VelvetDspError::InvalidCrossoverHz)
    );

    cfg = VelvetConfig::subtle_stereo_widen(48_000.0);
    cfg.damping = 1.0;
    assert_eq!(
        VelvetNoiseConvolverDecorrelator::new(cfg).err(),
        Some(VelvetDspError::InvalidDamping)
    );

    cfg = VelvetConfig::subtle_stereo_widen(48_000.0);
    cfg.output_gain_db = 30.0;
    assert_eq!(
        VelvetNoiseConvolverDecorrelator::new(cfg).err(),
        Some(VelvetDspError::InvalidGainDb)
    );

    cfg = VelvetConfig::subtle_stereo_widen(48_000.0);
    cfg.min_pulse_spacing_samples = MAX_DELAY_SAMPLES;
    assert_eq!(
        VelvetNoiseConvolverDecorrelator::new(cfg).err(),
        Some(VelvetDspError::InvalidMinSpacing)
    );

    cfg = VelvetConfig::subtle_stereo_widen(48_000.0);
    cfg.seed = 0;
    assert_eq!(
        VelvetNoiseConvolverDecorrelator::new(cfg).err(),
        Some(VelvetDspError::InvalidSeed)
    );
}

#[test]
fn sequence_is_deterministic_sparse_and_energy_normalized() {
    let a = VelvetSequence::build(
        48_000.0,
        1_500.0,
        40.0,
        0.9,
        18.0,
        DecayShape::Exponential,
        3,
        42,
    );
    let b = VelvetSequence::build(
        48_000.0,
        1_500.0,
        40.0,
        0.9,
        18.0,
        DecayShape::Exponential,
        3,
        42,
    );
    assert!(a.is_ok());
    assert!(b.is_ok());
    let seq_a = a.ok().map(|s| s);
    let seq_b = b.ok().map(|s| s);
    assert_eq!(seq_a, seq_b);

    if let Some(seq) = seq_a {
        assert!(seq.tap_count() > 10);
        assert!(seq.tap_count() < seq.length_samples());
        assert!(abs_f64(seq.energy_sum() - 1.0) < 1.0e-9);
        let taps = seq.taps();
        let mut i = 1usize;
        while i < taps.len() {
            assert!(taps[i].offset > taps[i - 1].offset + 3);
            assert!(abs_f64(taps[i].sign) == 1.0);
            i += 1;
        }
        assert!(seq.evaluate_impulse_rms() > 0.0);
    }
}

#[test]
fn decay_shapes_all_preserve_unit_energy() {
    let shapes = [
        DecayShape::Exponential,
        DecayShape::Gaussian,
        DecayShape::Linear,
        DecayShape::Flat,
    ];
    for shape in shapes {
        let res = VelvetSequence::build(48_000.0, 1_200.0, 30.0, 0.8, 24.0, shape, 2, 12345);
        assert!(res.is_ok());
        if let Ok(seq) = res {
            assert!(abs_f64(seq.energy_sum() - 1.0) < 1.0e-9);
        }
    }
}

#[test]
fn bypass_is_exact_and_sanitizes_non_finite_inputs() {
    let mut cfg = VelvetConfig::subtle_stereo_widen(48_000.0);
    cfg.bypass = true;
    let res = VelvetNoiseConvolverDecorrelator::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut proc_dsp) = res {
        assert_eq!(proc_dsp.process_sample(0.25, -0.5), (0.25, -0.5));
        assert_eq!(proc_dsp.process_sample(f64::NAN, f64::INFINITY), (0.0, 0.0));
        let metrics = proc_dsp.metrics();
        assert_eq!(metrics.sanitized_input_count, 2);
    }
}

#[test]
fn decorrelator_reduces_stereo_correlation_for_mono_impulse_and_noise() {
    let mut cfg = VelvetConfig::hall_diffuser(48_000.0);
    cfg.dry_wet_mix = 1.0;
    cfg.decorrelation = 1.0;
    cfg.stages = 1;
    cfg.mono_crossover_hz = 20.0;
    let res = VelvetNoiseConvolverDecorrelator::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut proc_dsp) = res {
        let mut rng = SplitMix64::new(99_991);
        let mut i = 0usize;
        while i < 4_096 {
            let x = (rng.next_unit() * 2.0 - 1.0) * 0.25;
            let (l, r) = proc_dsp.process_sample(x, x);
            assert!(l.is_finite());
            assert!(r.is_finite());
            i += 1;
        }
        let metrics = proc_dsp.metrics();
        assert!(abs_f64(metrics.last_measured_correlation) < 0.35);
        assert!(abs_f64(metrics.impulse_cross_correlation) < 0.5);
    }
}

#[test]
fn zero_decorrelation_keeps_left_and_right_identical() {
    let mut cfg = VelvetConfig::subtle_stereo_widen(48_000.0);
    cfg.decorrelation = 0.0;
    cfg.dry_wet_mix = 0.8;
    let res = VelvetNoiseConvolverDecorrelator::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut proc_dsp) = res {
        let mut i = 0usize;
        while i < 512 {
            let x = sin_f64(i as f64 * 0.15) * 0.3;
            let (l, r) = proc_dsp.process_sample(x, x);
            assert!(abs_f64(l - r) < 1.0e-12);
            i += 1;
        }
        assert!(proc_dsp.metrics().last_measured_correlation > 0.999);
    }
}

#[test]
fn mono_crossover_preserves_sub_bass_phase_coherence() {
    let mut cfg = VelvetConfig::mono_safe_master_width(48_000.0);
    cfg.mono_crossover_hz = 300.0;
    cfg.dry_wet_mix = 0.7;
    cfg.decorrelation = 1.0;
    let res = VelvetNoiseConvolverDecorrelator::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut proc_dsp) = res {
        let sr = 48_000.0;
        let freq = 45.0;
        let mut i = 0usize;
        while i < 4_800 {
            let x = sin_f64(TWO_PI * freq * (i as f64) / sr) * 0.4;
            let (l, r) = proc_dsp.process_sample(x, x);
            assert!(l.is_finite());
            assert!(r.is_finite());
            i += 1;
        }
        assert!(proc_dsp.metrics().last_measured_correlation > 0.85);
    }
}

#[test]
fn block_and_interleaved_processing_match_and_validate_lengths() {
    let cfg = VelvetConfig::tight_early_reflection(48_000.0);
    let r1 = VelvetNoiseConvolverDecorrelator::new(cfg);
    let r2 = VelvetNoiseConvolverDecorrelator::new(cfg);
    assert!(r1.is_ok() && r2.is_ok());
    if let (Ok(mut p1), Ok(mut p2)) = (r1, r2) {
        let mut left = [0.0f64; 128];
        let mut right = [0.0f64; 128];
        let mut interleaved = [0.0f64; 256];
        let mut i = 0usize;
        while i < 128 {
            let v = if i == 0 { 0.5 } else { 0.0 };
            left[i] = v;
            right[i] = v * 0.8;
            interleaved[i * 2] = v;
            interleaved[i * 2 + 1] = v * 0.8;
            i += 1;
        }
        assert!(p1.process_block(&mut left, &mut right).is_ok());
        assert!(p2.process_interleaved(&mut interleaved).is_ok());
        i = 0;
        while i < 128 {
            assert!(abs_f64(left[i] - interleaved[i * 2]) < 1.0e-12);
            assert!(abs_f64(right[i] - interleaved[i * 2 + 1]) < 1.0e-12);
            i += 1;
        }

        let mut short_r = [0.0f64; 64];
        assert_eq!(
            p1.process_block(&mut left, &mut short_r).err(),
            Some(VelvetDspError::InvalidBufferLength)
        );
        let mut odd = [0.0f64; 3];
        assert_eq!(
            p2.process_interleaved(&mut odd).err(),
            Some(VelvetDspError::InvalidBufferLength)
        );
    }
}

#[test]
fn reset_restores_initial_state_and_presets_are_valid() {
    let presets = [
        VelvetConfig::subtle_stereo_widen(44_100.0),
        VelvetConfig::hall_diffuser(48_000.0),
        VelvetConfig::tight_early_reflection(96_000.0),
        VelvetConfig::mono_safe_master_width(48_000.0),
    ];
    for cfg in presets {
        assert!(cfg.validate().is_ok());
        let res = VelvetNoiseConvolverDecorrelator::new(cfg);
        assert!(res.is_ok());
        if let Ok(mut p) = res {
            let first = p.process_sample(0.7, -0.3);
            let _ = p.process_sample(0.1, 0.2);
            p.reset();
            let second = p.process_sample(0.7, -0.3);
            assert_eq!(first, second);
            assert!(p.left_sequence(0).is_some());
            assert!(p.right_sequence(0).is_some());
            assert!(p.left_sequence(MAX_STAGES).is_none());
        }
    }
}

#[test]
fn set_mix_and_soft_limit_work_as_expected() {
    let mut cfg = VelvetConfig::subtle_stereo_widen(48_000.0);
    cfg.soft_limit_enabled = true;
    cfg.output_gain_db = 18.0;
    let res = VelvetNoiseConvolverDecorrelator::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut p) = res {
        assert_eq!(p.set_mix(1.2).err(), Some(VelvetDspError::InvalidMix));
        assert!(p.set_mix(0.0).is_ok());
        let (l, r) = p.process_sample(1.0, -1.0);
        assert!(abs_f64(l) <= 1.0);
        assert!(abs_f64(r) <= 1.0);
        assert!(abs_f64(p.metrics().theoretical_rms_gain - db_to_linear(18.0)) < 1.0e-6);
    }
}

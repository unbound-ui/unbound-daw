use super::*;

fn max_abs_diff(a: &[f32], b: &[f32]) -> f32 {
    let mut best = 0.0f32;
    let mut idx = 0usize;
    while idx < a.len() && idx < b.len() {
        let d = abs_f32(a[idx] - b[idx]);
        if d > best {
            best = d;
        }
        idx += 1;
    }
    best
}

fn all_finite(buf: &[f32]) -> bool {
    let mut idx = 0usize;
    while idx < buf.len() {
        if !buf[idx].is_finite() {
            return false;
        }
        idx += 1;
    }
    true
}

#[test]
fn pure_math_approximations_accuracy() {
    assert!(abs_f64(sin_approx_f64(0.0)) < 1.0e-9);
    assert!(abs_f64(sin_approx_f64(MATH_PI_F64 * 0.5) - 1.0) < 1.0e-6);
    assert!(abs_f64(cos_approx_f64(0.0) - 1.0) < 1.0e-6);
    assert!(abs_f64(cos_approx_f64(MATH_PI_F64) + 1.0) < 1.0e-6);
    assert!(abs_f64(tan_approx_f64(0.0)) < 1.0e-9);
    assert!(abs_f64(tanh_approx_f64(0.0)) < 1.0e-9);
    assert!(abs_f64(tanh_approx_f64(10.0) - 1.0) < 1.0e-9);
    assert!(abs_f64(tanh_approx_f64(-10.0) + 1.0) < 1.0e-9);
    assert!(abs_f64(sqrt_approx_f64(9.0) - 3.0) < 1.0e-9);
    assert!(abs_f64(sqrt_approx_f64(2.0) - core::f64::consts::SQRT_2) < 1.0e-9);
    assert!(abs_f64(exp_approx_f64(0.0) - 1.0) < 1.0e-9);
    assert!(abs_f64(exp_approx_f64(1.0) - core::f64::consts::E) < 1.0e-6);
    assert!(abs_f64(ln_approx_f64(1.0)) < 1.0e-9);
    assert!(abs_f64(ln_approx_f64(core::f64::consts::E) - 1.0) < 1.0e-6);
    assert!(abs_f64(db_to_linear(0.0) - 1.0) < 1.0e-6);
    assert!(abs_f64(db_to_linear(6.0) - 1.995_262) < 1.0e-3);
    assert!(abs_f64(linear_to_db(1.0)) < 1.0e-4);
    assert!(abs_f64(linear_to_db(0.5) + 6.0206) < 1.0e-2);
}

#[test]
fn config_defaults_and_presets_validate() {
    let c0 = SubharmonicConfig::default_bass_enhancer(48_000.0);
    let c1 = SubharmonicConfig::default_synth_octaver(48_000.0);
    let c2 = SubharmonicConfig::default_kick_sub_anchor(44_100.0);
    let c3 = SubharmonicConfig::default_mono_maker_sub(96_000.0);
    assert_eq!(c0.validate(), Ok(()));
    assert_eq!(c1.validate(), Ok(()));
    assert_eq!(c2.validate(), Ok(()));
    assert_eq!(c3.validate(), Ok(()));
    assert_ne!(c0.config_hash_u64(), c1.config_hash_u64());
    assert_ne!(c1.config_hash_u64(), c2.config_hash_u64());
    assert_ne!(c2.config_hash_u64(), c3.config_hash_u64());
}

#[test]
fn config_validation_rejects_invalid_values() {
    let base = SubharmonicConfig::default_bass_enhancer(48_000.0);

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(bad_sr.validate(), Err(SubharmonicError::InvalidSampleRate));

    let mut bad_nan = base;
    bad_nan.drive_db = f64::NAN;
    assert_eq!(
        bad_nan.validate(),
        Err(SubharmonicError::InvalidNonFiniteParameter)
    );

    let mut bad_band = base;
    bad_band.detect_hpf_hz = 300.0;
    bad_band.detect_lpf_hz = 200.0;
    assert_eq!(
        bad_band.validate(),
        Err(SubharmonicError::InvalidDetectBand)
    );

    let mut bad_xo = base;
    bad_xo.sub_crossover_hz = 900.0;
    assert_eq!(
        bad_xo.validate(),
        Err(SubharmonicError::InvalidCrossoverFrequency)
    );

    let mut bad_mix = base;
    bad_mix.wet_mix = 1.5;
    assert_eq!(bad_mix.validate(), Err(SubharmonicError::InvalidWetDryMix));

    let mut bad_duty = base;
    bad_duty.oct1_duty_cycle = 0.95;
    assert_eq!(bad_duty.validate(), Err(SubharmonicError::InvalidDutyCycle));

    let mut bad_hyst = base;
    bad_hyst.hysteresis_up = 0.01;
    bad_hyst.hysteresis_down = 0.05;
    assert_eq!(
        bad_hyst.validate(),
        Err(SubharmonicError::InvalidHysteresisRange)
    );

    let mut bad_period = base;
    bad_period.min_period_samples = 2;
    assert_eq!(
        bad_period.validate(),
        Err(SubharmonicError::InvalidPeriodBounds)
    );

    let mut bad_env = base;
    bad_env.env_release_ms = 0.1;
    assert_eq!(
        bad_env.validate(),
        Err(SubharmonicError::InvalidEnvelopeTiming)
    );

    let mut bad_gate = base;
    bad_gate.env_gate_threshold_db = 3.0;
    assert_eq!(
        bad_gate.validate(),
        Err(SubharmonicError::InvalidGateThreshold)
    );

    let mut bad_drive = base;
    bad_drive.drive_db = 48.0;
    assert_eq!(bad_drive.validate(), Err(SubharmonicError::InvalidDriveDb));

    let mut bad_ceil = base;
    bad_ceil.ceiling_db = 1.0;
    assert_eq!(bad_ceil.validate(), Err(SubharmonicError::InvalidCeilingDb));
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errs = [
        SubharmonicError::InvalidSampleRate,
        SubharmonicError::InvalidDetectBand,
        SubharmonicError::InvalidCrossoverFrequency,
        SubharmonicError::InvalidSubPostFilter,
        SubharmonicError::InvalidOutputHighPass,
        SubharmonicError::InvalidDryLowCut,
        SubharmonicError::InvalidDcBlockFrequency,
        SubharmonicError::InvalidLevelParameter,
        SubharmonicError::InvalidWetDryMix,
        SubharmonicError::InvalidDutyCycle,
        SubharmonicError::InvalidHysteresisRange,
        SubharmonicError::InvalidPeriodBounds,
        SubharmonicError::InvalidPitchLockInertia,
        SubharmonicError::InvalidEnvelopeTiming,
        SubharmonicError::InvalidEnvelopeSensitivity,
        SubharmonicError::InvalidEnvelopeExponent,
        SubharmonicError::InvalidGateThreshold,
        SubharmonicError::InvalidDuckDepth,
        SubharmonicError::InvalidDriveDb,
        SubharmonicError::InvalidBiasOffset,
        SubharmonicError::InvalidSmoothMs,
        SubharmonicError::InvalidOutputGainDb,
        SubharmonicError::InvalidCeilingDb,
        SubharmonicError::InvalidStereoWidth,
        SubharmonicError::InvalidPhaseOffset,
        SubharmonicError::BufferLengthMismatch,
        SubharmonicError::BlockSizeExceeded,
        SubharmonicError::PresetIndexOutOfRange,
        SubharmonicError::PresetSlotEmpty,
        SubharmonicError::InvalidNonFiniteParameter,
    ];
    let mut idx = 0usize;
    while idx < errs.len() {
        let msg = errs[idx].message();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
        idx += 1;
    }
}

#[test]
fn bypass_passes_audio_transparently() {
    let proc_res = SubharmonicBassProcessor::default_48k();
    assert!(proc_res.is_ok());
    let mut proc = match proc_res {
        Ok(p) => p,
        Err(_) => return,
    };
    proc.set_bypass(true);
    let mut input = [0.0f32; 512];
    let mut output = [0.0f32; 512];
    synth_sine_buffer(&mut input, 110.0, 0.5, 48_000.0);
    let res = proc.process_block_mono(&input, &mut output);
    assert_eq!(res, Ok(()));
    assert!(max_abs_diff(&input, &output) < 1.0e-6);
    assert!(proc.is_bypass());
}

#[test]
fn octave_divider_produces_subharmonic_energy_on_120hz_input() {
    let mut cfg = SubharmonicConfig::default_synth_octaver(48_000.0);
    cfg.topology = SubharmonicTopology::ZeroCrossPhaseLock;
    cfg.wave_shape = SubWaveShape::PureSine;
    cfg.wet_mix = 1.0;
    cfg.dry_mix = 0.0;
    cfg.oct1_level = 1.0;
    cfg.oct2_level = 0.0;
    cfg.fifth_sub_level = 0.0;
    cfg.drive_db = 0.0;
    cfg.sub_post_lpf_hz = 120.0;
    cfg.env_gate_threshold_db = -60.0;
    let mut proc = match SubharmonicBassProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut input = [0.0f32; 14_400];
    let mut output = [0.0f32; 14_400];
    synth_sine_buffer(&mut input, 120.0, 0.7, 48_000.0);
    let res = proc.process_block_mono(&input, &mut output);
    assert_eq!(res, Ok(()));
    assert!(all_finite(&output));

    let steady = &output[4_800..14_400];
    let rms = compute_rms_f32(steady);
    assert!(rms > 0.1);
    let est_hz = estimate_zero_cross_freq_hz(steady, 48_000.0);
    assert!(est_hz >= 45.0 && est_hz <= 75.0);
}

#[test]
fn sub_band_energy_ratio_increases_with_wet_mix() {
    let mut dry_cfg = SubharmonicConfig::default_bass_enhancer(48_000.0);
    dry_cfg.wet_mix = 0.0;
    dry_cfg.dry_mix = 1.0;
    dry_cfg.oct1_level = 1.0;
    dry_cfg.oct2_level = 0.0;
    dry_cfg.fifth_sub_level = 0.0;

    let mut wet_cfg = dry_cfg;
    wet_cfg.wet_mix = 0.9;
    wet_cfg.dry_mix = 0.4;

    let mut dry_proc = match SubharmonicBassProcessor::new(dry_cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut wet_proc = match SubharmonicBassProcessor::new(wet_cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut input = [0.0f32; 4_096];
    let mut out_dry = [0.0f32; 4_096];
    let mut out_wet = [0.0f32; 4_096];
    synth_sine_buffer(&mut input, 130.0, 0.65, 48_000.0);
    assert_eq!(dry_proc.process_block_mono(&input, &mut out_dry), Ok(()));
    assert_eq!(wet_proc.process_block_mono(&input, &mut out_wet), Ok(()));

    let dry_ratio = compute_sub_band_energy_ratio(&out_dry[1_024..], 48_000.0, 85.0);
    let wet_ratio = compute_sub_band_energy_ratio(&out_wet[1_024..], 48_000.0, 85.0);
    assert!(wet_ratio > dry_ratio + 0.1);
}

#[test]
fn non_finite_inputs_are_sanitized_and_counted() {
    let mut proc = match SubharmonicBassProcessor::default_48k() {
        Ok(p) => p,
        Err(_) => return,
    };
    let input = [
        0.0f32,
        f32::NAN,
        0.4,
        f32::INFINITY,
        -0.4,
        f32::NEG_INFINITY,
        0.1,
        0.0,
    ];
    let mut output = [0.0f32; 8];
    let res = proc.process_block_mono(&input, &mut output);
    assert_eq!(res, Ok(()));
    assert!(all_finite(&output));
    let meters = proc.meters();
    assert_eq!(meters.non_finite_hits, 3);
    assert_eq!(meters.processed_frames, 8);
}

#[test]
fn stereo_mid_side_sub_mono_keeps_high_correlation() {
    let mut cfg = SubharmonicConfig::default_mono_maker_sub(48_000.0);
    cfg.wet_mix = 1.0;
    cfg.dry_mix = 0.0;
    cfg.stereo_sub_mono_width = 0.0;
    cfg.stereo_link = StereoLinkMode::MidSideSubMono;
    let mut proc = match SubharmonicBassProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut in_l = [0.0f32; 2_048];
    let mut in_r = [0.0f32; 2_048];
    let mut out_l = [0.0f32; 2_048];
    let mut out_r = [0.0f32; 2_048];
    synth_sine_buffer(&mut in_l, 110.0, 0.6, 48_000.0);
    synth_sine_buffer(&mut in_r, 112.0, 0.5, 48_000.0);
    assert_eq!(
        proc.process_block_stereo(&in_l, &in_r, &mut out_l, &mut out_r),
        Ok(())
    );
    assert!(all_finite(&out_l));
    assert!(all_finite(&out_r));
    assert!(max_abs_diff(&out_l, &out_r) < 1.0e-5);
    assert!(proc.meters().phase_correlation > 0.99);
}

#[test]
fn interleaved_stereo_matches_planar_stereo() {
    let cfg = SubharmonicConfig::default_bass_enhancer(48_000.0);
    let mut p1 = match SubharmonicBassProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut p2 = match SubharmonicBassProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut in_l = [0.0f32; 256];
    let mut in_r = [0.0f32; 256];
    synth_sine_buffer(&mut in_l, 95.0, 0.5, 48_000.0);
    synth_sine_buffer(&mut in_r, 100.0, 0.45, 48_000.0);

    let mut out_l = [0.0f32; 256];
    let mut out_r = [0.0f32; 256];
    assert_eq!(
        p1.process_block_stereo(&in_l, &in_r, &mut out_l, &mut out_r),
        Ok(())
    );

    let mut interleaved_in = [0.0f32; 512];
    let mut interleaved_out = [0.0f32; 512];
    let mut idx = 0usize;
    while idx < 256 {
        interleaved_in[idx * 2] = in_l[idx];
        interleaved_in[idx * 2 + 1] = in_r[idx];
        idx += 1;
    }
    assert_eq!(
        p2.process_interleaved_stereo(&interleaved_in, &mut interleaved_out),
        Ok(())
    );
    let mut idx2 = 0usize;
    while idx2 < 256 {
        assert!(abs_f32(out_l[idx2] - interleaved_out[idx2 * 2]) < 1.0e-7);
        assert!(abs_f32(out_r[idx2] - interleaved_out[idx2 * 2 + 1]) < 1.0e-7);
        idx2 += 1;
    }
}

#[test]
fn gate_suppresses_sub_output_on_silence() {
    let mut cfg = SubharmonicConfig::default_kick_sub_anchor(48_000.0);
    cfg.wet_mix = 1.0;
    cfg.dry_mix = 0.0;
    let mut proc = match SubharmonicBassProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let input = [0.0f32; 1_024];
    let mut output = [0.0f32; 1_024];
    assert_eq!(proc.process_block_mono(&input, &mut output), Ok(()));
    assert!(compute_peak_f32(&output) < 1.0e-6);
    assert_eq!(proc.meters().gate_open_ratio, 0.0);
}

#[test]
fn preset_bank_save_load_clear_and_bounds() {
    let mut bank = match SubharmonicPresetBank::with_factory_defaults(48_000.0) {
        Ok(b) => b,
        Err(_) => return,
    };
    assert_eq!(bank.occupied_count(), 4);
    assert_eq!(bank.load(4), Err(SubharmonicError::PresetSlotEmpty));
    assert_eq!(bank.load(8), Err(SubharmonicError::PresetIndexOutOfRange));
    let custom = SubharmonicConfig::default_synth_octaver(48_000.0);
    assert_eq!(bank.save(7, custom), Ok(()));
    assert_eq!(bank.occupied_count(), 5);
    assert_eq!(bank.load(7), Ok(custom));
    assert_eq!(bank.clear(7), Ok(()));
    assert_eq!(bank.occupied_count(), 4);
    assert_eq!(
        bank.save(8, custom),
        Err(SubharmonicError::PresetIndexOutOfRange)
    );
}

#[test]
fn reset_and_determinism_hash_match() {
    let cfg = SubharmonicConfig::default_bass_enhancer(48_000.0);
    let mut proc = match SubharmonicBassProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut input = [0.0f32; 1_024];
    let mut out1 = [0.0f32; 1_024];
    let mut out2 = [0.0f32; 1_024];
    synth_sine_buffer(&mut input, 82.4, 0.6, 48_000.0);

    assert_eq!(proc.process_block_mono(&input, &mut out1), Ok(()));
    let h1 = proc.state_hash_u64();
    proc.reset();
    assert_eq!(proc.meters().processed_frames, 0);
    assert_eq!(proc.process_block_mono(&input, &mut out2), Ok(()));
    let h2 = proc.state_hash_u64();
    assert_eq!(h1, h2);
    assert!(max_abs_diff(&out1, &out2) < 1.0e-7);
}

#[test]
fn all_topologies_wave_shapes_and_saturators_run_clean() {
    let topologies = [
        SubharmonicTopology::ClassicFlipFlop,
        SubharmonicTopology::ZeroCrossPhaseLock,
        SubharmonicTopology::DualBandSynth,
        SubharmonicTopology::AnalogSquareBlend,
        SubharmonicTopology::HybridSubHarmonic,
    ];
    let shapes = [
        SubWaveShape::PureSine,
        SubWaveShape::WarmTriangle,
        SubWaveShape::SoftClippedSquare,
        SubWaveShape::OddHarmonicSaw,
        SubWaveShape::FilteredPulse,
    ];
    let curves = [
        SaturationCurve::SoftTanh,
        SaturationCurve::WarmTube,
        SaturationCurve::TapeAsymmetric,
        SaturationCurve::FoldbackMild,
        SaturationCurve::HardClamp,
    ];
    let limiters = [
        LimiterMode::Off,
        LimiterMode::SoftCeiling,
        LimiterMode::LookaheadFreePeak,
        LimiterMode::TrueClipGuard,
    ];
    let mut input = [0.0f32; 512];
    let mut output = [0.0f32; 512];
    synth_sine_buffer(&mut input, 100.0, 0.8, 48_000.0);

    let mut i = 0usize;
    while i < topologies.len() {
        let mut cfg = SubharmonicConfig::default_bass_enhancer(48_000.0);
        cfg.topology = topologies[i];
        cfg.wave_shape = shapes[i];
        cfg.saturation = curves[i];
        cfg.limiter_mode = limiters[i % limiters.len()];
        let mut proc = match SubharmonicBassProcessor::new(cfg) {
            Ok(p) => p,
            Err(_) => return,
        };
        assert_eq!(proc.process_block_mono(&input, &mut output), Ok(()));
        assert!(all_finite(&output));
        let diag = proc.diagnostics();
        assert_eq!(diag.sample_rate_hz, 48_000.0);
        assert!(!diag.bypass);
        i += 1;
    }
}

#[test]
fn buffer_mismatch_and_block_limit_errors() {
    let mut proc = match SubharmonicBassProcessor::default_48k() {
        Ok(p) => p,
        Err(_) => return,
    };
    let in_a = [0.0f32; 16];
    let mut out_b = [0.0f32; 8];
    assert_eq!(
        proc.process_block_mono(&in_a, &mut out_b),
        Err(SubharmonicError::BufferLengthMismatch)
    );
    let odd_in = [0.0f32; 7];
    let mut odd_out = [0.0f32; 7];
    assert_eq!(
        proc.process_interleaved_stereo(&odd_in, &mut odd_out),
        Err(SubharmonicError::BufferLengthMismatch)
    );
    let big_in = [0.0f32; MAX_STABLE_BLOCK + 1];
    let mut big_out = [0.0f32; MAX_STABLE_BLOCK + 1];
    assert_eq!(
        proc.process_block_mono(&big_in, &mut big_out),
        Err(SubharmonicError::BlockSizeExceeded)
    );
}

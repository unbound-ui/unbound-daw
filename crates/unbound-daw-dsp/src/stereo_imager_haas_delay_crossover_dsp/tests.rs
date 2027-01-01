use super::{
    FractionalDelayMode, HaasTargetChannel, LinkwitzRileyThreeBandCrossover,
    PhaseCompatibilityStatus, StereoImagerConfig, StereoImagerError, StereoImagerProcessor,
    sin_cos_f64,
};
use core::f64::consts::PI;

fn sine_sample(freq_hz: f64, sample_rate_hz: f64, index: usize, phase_offset: f64) -> f32 {
    let phase = 2.0 * PI * freq_hz * (index as f64) / sample_rate_hz + phase_offset;
    let (s, _) = sin_cos_f64(phase);
    s as f32
}

#[test]
fn config_validation_rejects_invalid_inputs_with_chinese_errors() {
    let mut cfg = StereoImagerConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(StereoImagerError::InvalidSampleRate));

    cfg = StereoImagerConfig::default();
    cfg.sample_rate_hz = f32::NAN;
    assert_eq!(cfg.validate(), Err(StereoImagerError::InvalidSampleRate));

    cfg = StereoImagerConfig::default();
    cfg.low_mid_crossover_hz = 2_000.0;
    cfg.mid_high_crossover_hz = 1_500.0;
    assert_eq!(
        cfg.validate(),
        Err(StereoImagerError::InvalidCrossoverFrequency)
    );

    cfg = StereoImagerConfig::default();
    cfg.bass_mono_cutoff_hz = 800.0;
    assert_eq!(
        cfg.validate(),
        Err(StereoImagerError::InvalidBassMonoCutoff)
    );

    cfg = StereoImagerConfig::default();
    cfg.high_width = 2.5;
    assert_eq!(cfg.validate(), Err(StereoImagerError::InvalidBandWidth));

    cfg = StereoImagerConfig::default();
    cfg.haas_delay_ms = 31.0;
    assert_eq!(cfg.validate(), Err(StereoImagerError::InvalidHaasDelayMs));

    cfg = StereoImagerConfig::default();
    cfg.phase_trim_radians = 4.0;
    assert_eq!(
        cfg.validate(),
        Err(StereoImagerError::InvalidPhaseTrimRadians)
    );

    cfg = StereoImagerConfig::default();
    cfg.smoothing_ms = -1.0;
    assert_eq!(cfg.validate(), Err(StereoImagerError::InvalidSmoothingMs));

    cfg = StereoImagerConfig::default();
    cfg.meter_window_ms = 1.0;
    assert_eq!(cfg.validate(), Err(StereoImagerError::InvalidMeterWindowMs));

    let all_errors = [
        StereoImagerError::InvalidSampleRate,
        StereoImagerError::InvalidCrossoverFrequency,
        StereoImagerError::InvalidBassMonoCutoff,
        StereoImagerError::InvalidBandWidth,
        StereoImagerError::InvalidHaasDelayMs,
        StereoImagerError::InvalidPhaseTrimRadians,
        StereoImagerError::InvalidSmoothingMs,
        StereoImagerError::InvalidMeterWindowMs,
        StereoImagerError::InvalidBufferLength,
        StereoImagerError::NonFiniteAudioInput,
    ];
    for err in all_errors {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(msg.chars().all(|ch| !ch.is_ascii_alphabetic()));
    }
}

#[test]
fn linkwitz_riley_three_band_reconstruction_is_flat_across_spectrum() {
    let sample_rate = 48_000.0_f32;
    let Ok(mut xover) = LinkwitzRileyThreeBandCrossover::new(sample_rate, 250.0, 2_500.0) else {
        assert!(false);
        return;
    };

    let test_freqs = [60.0, 250.0, 900.0, 2_500.0, 8_000.0];
    for freq in test_freqs {
        xover.reset();
        let mut in_energy = 0.0_f64;
        let mut out_energy = 0.0_f64;
        let total = 4_800_usize;
        let settle = 2_400_usize;
        for idx in 0..total {
            let s = sine_sample(freq, sample_rate as f64, idx, 0.0);
            let bands = xover.split(s);
            let sum = (bands.low + bands.mid + bands.high) as f64;
            if idx >= settle {
                in_energy += (s as f64) * (s as f64);
                out_energy += sum * sum;
            }
        }
        let ratio = out_energy / in_energy;
        assert!(ratio > 0.98 && ratio < 1.02);
    }

    xover.reset();
    let mut low_band_at_50 = 0.0_f64;
    let mut high_band_at_50 = 0.0_f64;
    for idx in 0..4_800_usize {
        let s = sine_sample(50.0, sample_rate as f64, idx, 0.0);
        let bands = xover.split(s);
        if idx >= 2_400 {
            low_band_at_50 += (bands.low as f64) * (bands.low as f64);
            high_band_at_50 += (bands.high as f64) * (bands.high as f64);
        }
    }
    assert!(low_band_at_50 > high_band_at_50 * 1_000.0);
}

#[test]
fn bass_mono_maker_converges_low_frequencies_and_supports_bypass() {
    let mut cfg = StereoImagerConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.bass_mono_enabled = true;
    cfg.bass_mono_cutoff_hz = 160.0;
    cfg.bass_mono_amount = 1.0;
    cfg.smoothing_ms = 0.0;

    let Ok(mut proc) = StereoImagerProcessor::new(cfg) else {
        assert!(false);
        return;
    };

    let mut side_energy_active = 0.0_f64;
    let mut mid_energy_active = 0.0_f64;
    for idx in 0..4_800_usize {
        let l = sine_sample(55.0, 48_000.0, idx, 0.0);
        let r = sine_sample(55.0, 48_000.0, idx, 0.5 * PI);
        let (ol, or) = proc.process_sample(l, r);
        if idx >= 2_400 {
            let m = 0.5 * ((ol + or) as f64);
            let s = 0.5 * ((ol - or) as f64);
            mid_energy_active += m * m;
            side_energy_active += s * s;
        }
    }
    assert!(mid_energy_active > 100.0);
    assert!(side_energy_active < mid_energy_active * 0.02);

    cfg.bass_mono_enabled = false;
    assert!(proc.update_config(cfg).is_ok());
    proc.reset();

    let mut side_energy_bypass = 0.0_f64;
    for idx in 0..4_800_usize {
        let l = sine_sample(55.0, 48_000.0, idx, 0.0);
        let r = sine_sample(55.0, 48_000.0, idx, 0.5 * PI);
        let (ol, or) = proc.process_sample(l, r);
        if idx >= 2_400 {
            let s = 0.5 * ((ol - or) as f64);
            side_energy_bypass += s * s;
        }
    }
    assert!(side_energy_bypass > side_energy_active * 25.0);
}

#[test]
fn mid_side_width_control_scales_side_component() {
    let mut cfg = StereoImagerConfig::default();
    cfg.bass_mono_enabled = false;
    cfg.smoothing_ms = 0.0;
    cfg.low_width = 0.0;
    cfg.mid_width = 0.0;
    cfg.high_width = 0.0;
    cfg.master_width = 1.0;

    let Ok(mut proc) = StereoImagerProcessor::new(cfg) else {
        assert!(false);
        return;
    };

    let mut max_diff_mono = 0.0_f32;
    for idx in 0..2_400_usize {
        let l = sine_sample(600.0, 48_000.0, idx, 0.0);
        let r = sine_sample(600.0, 48_000.0, idx, 0.5 * PI);
        let (ol, or) = proc.process_sample(l, r);
        if idx >= 1_200 {
            let diff = (ol - or).abs();
            if diff > max_diff_mono {
                max_diff_mono = diff;
            }
        }
    }
    assert!(max_diff_mono < 1.0e-5);

    cfg.low_width = 1.0;
    cfg.mid_width = 2.0;
    cfg.high_width = 1.0;
    assert!(proc.update_config(cfg).is_ok());
    proc.reset();

    let mut side_wide = 0.0_f64;
    for idx in 0..2_400_usize {
        let l = sine_sample(600.0, 48_000.0, idx, 0.0);
        let r = sine_sample(600.0, 48_000.0, idx, 0.5 * PI);
        let (ol, or) = proc.process_sample(l, r);
        if idx >= 1_200 {
            let s = 0.5 * ((ol - or) as f64);
            side_wide += s * s;
        }
    }
    assert!(side_wide > 100.0);
}

#[test]
fn haas_delay_linear_and_allpass_produce_expected_channel_offset() {
    for mode in [FractionalDelayMode::Linear, FractionalDelayMode::Allpass] {
        let mut cfg = StereoImagerConfig::default();
        cfg.sample_rate_hz = 48_000.0;
        cfg.bass_mono_enabled = false;
        cfg.smoothing_ms = 0.0;
        cfg.haas_target = HaasTargetChannel::Right;
        cfg.haas_delay_ms = 10.0;
        cfg.haas_delay_mode = mode;

        let Ok(mut proc) = StereoImagerProcessor::new(cfg) else {
            assert!(false);
            return;
        };

        let mut left_peak_idx = 0_usize;
        let mut left_peak_val = 0.0_f32;
        let mut right_peak_idx = 0_usize;
        let mut right_peak_val = 0.0_f32;

        for idx in 0..1_200_usize {
            let impulse = if idx == 0 { 1.0_f32 } else { 0.0_f32 };
            let (ol, or) = proc.process_sample(impulse, impulse);
            if ol.abs() > left_peak_val {
                left_peak_val = ol.abs();
                left_peak_idx = idx;
            }
            if or.abs() > right_peak_val {
                right_peak_val = or.abs();
                right_peak_idx = idx;
            }
        }

        let offset = right_peak_idx.saturating_sub(left_peak_idx);
        assert!(offset >= 478 && offset <= 482);
        assert!(right_peak_val > 0.5 * left_peak_val);
    }
}

#[test]
fn complementary_phase_trim_preserves_unity_magnitude_and_shifts_phase() {
    let mut cfg = StereoImagerConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.bass_mono_enabled = false;
    cfg.smoothing_ms = 0.0;
    cfg.phase_trim_radians = (0.5 * PI) as f32;

    let Ok(mut proc) = StereoImagerProcessor::new(cfg) else {
        assert!(false);
        return;
    };

    let mut left_energy = 0.0_f64;
    let mut right_energy = 0.0_f64;
    for idx in 0..4_800_usize {
        let s = sine_sample(1_000.0, 48_000.0, idx, 0.0);
        let (ol, or) = proc.process_sample(s, s);
        if idx >= 2_400 {
            left_energy += (ol as f64) * (ol as f64);
            right_energy += (or as f64) * (or as f64);
        }
    }
    let ratio = left_energy / right_energy;
    assert!(ratio > 0.98 && ratio < 1.02);

    let snap = proc.audit_snapshot();
    assert!(snap.pearson_correlation.abs() < 0.25);
}

#[test]
fn pearson_correlation_and_mono_fold_audit_detect_in_phase_out_of_phase_and_quadrature() {
    let mut cfg = StereoImagerConfig::default();
    cfg.bass_mono_enabled = false;
    cfg.smoothing_ms = 0.0;
    cfg.meter_window_ms = 20.0;

    let Ok(mut proc) = StereoImagerProcessor::new(cfg) else {
        assert!(false);
        return;
    };

    for idx in 0..4_800_usize {
        let s = sine_sample(1_000.0, 48_000.0, idx, 0.0);
        let _ = proc.process_sample(s, s);
    }
    let in_phase = proc.audit_snapshot();
    assert!(in_phase.pearson_correlation > 0.99);
    assert!(in_phase.mono_fold_energy_ratio > 0.99);
    assert_eq!(in_phase.compatibility, PhaseCompatibilityStatus::Safe);

    proc.reset();
    for idx in 0..4_800_usize {
        let s = sine_sample(1_000.0, 48_000.0, idx, 0.0);
        let _ = proc.process_sample(s, -s);
    }
    let out_of_phase = proc.audit_snapshot();
    assert!(out_of_phase.pearson_correlation < -0.99);
    assert!(out_of_phase.mono_fold_energy_ratio < 0.01);
    assert_eq!(
        out_of_phase.compatibility,
        PhaseCompatibilityStatus::PhaseCancellation
    );

    proc.reset();
    for idx in 0..4_800_usize {
        let l = sine_sample(1_000.0, 48_000.0, idx, 0.0);
        let r = sine_sample(1_000.0, 48_000.0, idx, 0.5 * PI);
        let _ = proc.process_sample(l, r);
    }
    let quad = proc.audit_snapshot();
    assert!(quad.pearson_correlation.abs() < 0.05);
    assert!(quad.mono_fold_energy_ratio > 0.45 && quad.mono_fold_energy_ratio < 0.55);
}

#[test]
fn reset_clears_all_internal_states_and_non_finite_guards_clean_and_reject() {
    let mut cfg = StereoImagerConfig::default();
    cfg.haas_delay_ms = 5.0;
    cfg.smoothing_ms = 0.0;

    let Ok(mut proc) = StereoImagerProcessor::new(cfg) else {
        assert!(false);
        return;
    };

    let (ol, or) = proc.process_sample(f32::NAN, f32::INFINITY);
    assert!(ol.is_finite());
    assert!(or.is_finite());
    assert_eq!(proc.audit_snapshot().non_finite_input_count, 2);

    let (dl, dr) = proc.process_sample(1.0e-38, -1.0e-38);
    assert_eq!(dl, 0.0);
    assert_eq!(dr, 0.0);

    assert_eq!(
        proc.process_sample_strict(f32::NEG_INFINITY, 0.0),
        Err(StereoImagerError::NonFiniteAudioInput)
    );

    let mut left_buf = [0.25_f32; 8];
    let mut right_buf = [0.25_f32; 4];
    assert_eq!(
        proc.process_block(&mut left_buf, &mut right_buf),
        Err(StereoImagerError::InvalidBufferLength)
    );

    let mut bad_l = [0.1_f32, f32::NAN, 0.2_f32];
    let mut bad_r = [0.1_f32, 0.2_f32, 0.3_f32];
    assert_eq!(
        proc.process_block_strict(&mut bad_l, &mut bad_r),
        Err(StereoImagerError::NonFiniteAudioInput)
    );

    let mut good_l = [0.5_f32; 64];
    let mut good_r = [0.5_f32; 64];
    assert!(proc.process_block(&mut good_l, &mut good_r).is_ok());

    proc.reset();
    let after_reset = proc.audit_snapshot();
    assert_eq!(after_reset.non_finite_input_count, 0);
    assert_eq!(after_reset.left_rms, 0.0);
    assert_eq!(after_reset.right_rms, 0.0);
    assert_eq!(after_reset.compatibility, PhaseCompatibilityStatus::Silent);

    let (z_l, z_r) = proc.process_sample(0.0, 0.0);
    assert_eq!(z_l, 0.0);
    assert_eq!(z_r, 0.0);
}

#[test]
fn fractional_haas_delay_left_channel_and_smooth_update() {
    let mut cfg = StereoImagerConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.bass_mono_enabled = false;
    cfg.smoothing_ms = 0.0;
    cfg.haas_target = HaasTargetChannel::Left;
    cfg.haas_delay_ms = 2.5;
    cfg.haas_delay_mode = FractionalDelayMode::Linear;

    let Ok(mut proc) = StereoImagerProcessor::new(cfg) else {
        assert!(false);
        return;
    };

    assert!((proc.effective_haas_delay_samples() - 120.0).abs() < 0.01);
    assert_eq!(proc.config().haas_target, HaasTargetChannel::Left);

    let mut left_peak_idx = 0_usize;
    let mut left_peak_val = 0.0_f32;
    let mut right_peak_idx = 0_usize;
    let mut right_peak_val = 0.0_f32;
    for idx in 0..400_usize {
        let impulse = if idx == 0 { 1.0_f32 } else { 0.0_f32 };
        let (ol, or) = proc.process_sample(impulse, impulse);
        if ol.abs() > left_peak_val {
            left_peak_val = ol.abs();
            left_peak_idx = idx;
        }
        if or.abs() > right_peak_val {
            right_peak_val = or.abs();
            right_peak_idx = idx;
        }
    }
    let offset = left_peak_idx.saturating_sub(right_peak_idx);
    assert!(offset >= 118 && offset <= 122);

    cfg.haas_delay_ms = 12.25;
    cfg.haas_delay_mode = FractionalDelayMode::Allpass;
    cfg.smoothing_ms = 5.0;
    assert!(proc.update_config(cfg).is_ok());
    for _ in 0..2_400_usize {
        let _ = proc.process_sample(0.1, 0.1);
    }
    assert!((proc.effective_haas_delay_samples() - 588.0).abs() < 2.0);
}

#[test]
fn empty_buffer_and_bounds_getters_behave_deterministically() {
    assert_eq!(StereoImagerConfig::min_sample_rate_hz(), 8_000.0);
    assert_eq!(StereoImagerConfig::max_sample_rate_hz(), 192_000.0);
    assert_eq!(StereoImagerConfig::max_haas_delay_ms(), 30.0);
    assert_eq!(StereoImagerConfig::max_haas_buffer_len(), 8_192);

    let Ok(mut proc) = StereoImagerProcessor::new(StereoImagerConfig::default()) else {
        assert!(false);
        return;
    };

    let mut empty_l: [f32; 0] = [];
    let mut empty_r: [f32; 0] = [];
    assert_eq!(
        proc.process_block(&mut empty_l, &mut empty_r),
        Err(StereoImagerError::InvalidBufferLength)
    );
    assert_eq!(
        proc.process_block_strict(&mut empty_l, &mut empty_r),
        Err(StereoImagerError::InvalidBufferLength)
    );

    let mut l = [0.2_f32; 32];
    let mut r = [0.2_f32; 32];
    let Ok(snap) = proc.process_block_strict(&mut l, &mut r) else {
        assert!(false);
        return;
    };
    assert_eq!(snap.non_finite_input_count, 0);
}

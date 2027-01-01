use super::{
    AutoWahConfig, AutoWahError, AutoWahPreset, DetectionMode, EnvelopeFilterAutoWahDsp,
    FilterMode, StereoMode, SweepDirection, compute_modulation_amount, compute_sweep_cutoff_hz,
    max_envelope_time_ms, max_resonance_q, max_sample_rate_hz, min_cutoff_hz, min_envelope_time_ms,
    min_resonance_q, min_sample_rate_hz,
};

fn build_base_config(sample_rate_hz: f64) -> AutoWahConfig {
    AutoWahConfig {
        sample_rate_hz,
        filter_mode: FilterMode::LowPass,
        detection_mode: DetectionMode::Peak,
        sweep_direction: SweepDirection::Up,
        invert_polarity: false,
        stereo_mode: StereoMode::Linked,
        min_freq_hz: 200.0,
        max_freq_hz: 3200.0,
        resonance_q: 2.0,
        resonance_drive: 0.0,
        attack_ms: 5.0,
        release_ms: 80.0,
        threshold_db: -48.0,
        sensitivity: 1.5,
        sidechain_filter_enabled: false,
        sidechain_low_hz: 80.0,
        sidechain_high_hz: 4000.0,
        input_gain_db: 0.0,
        output_gain_db: 0.0,
        dry_wet_mix: 1.0,
        smoothing_ms: 0.0,
    }
}

fn measure_sine_rms(
    mode: FilterMode,
    cutoff_hz: f64,
    test_freq_hz: f64,
    sample_rate_hz: f64,
) -> f64 {
    let mut cfg = build_base_config(sample_rate_hz);
    cfg.filter_mode = mode;
    cfg.min_freq_hz = cutoff_hz;
    cfg.max_freq_hz = cutoff_hz;
    cfg.resonance_q = 1.0;
    cfg.resonance_drive = 0.0;
    cfg.dry_wet_mix = 1.0;
    cfg.smoothing_ms = 0.0;

    let Ok(mut dsp) = EnvelopeFilterAutoWahDsp::new(cfg) else {
        assert!(false);
        return 0.0;
    };

    let warmup = 4096;
    let measure = 4096;
    let mut sum_sq = 0.0;
    let omega = 2.0 * std::f64::consts::PI * test_freq_hz / sample_rate_hz;
    for i in 0..(warmup + measure) {
        let sample = 0.5 * (omega * (i as f64)).sin();
        let out = dsp.process_mono(sample);
        if i >= warmup {
            sum_sq += out * out;
        }
    }
    (sum_sq / (measure as f64)).sqrt()
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

#[test]
fn up_and_down_sweep_direction_monotonicity() {
    let sr = 48000.0;
    let levels = [0.02, 0.15, 0.35, 0.65];

    let mut up_cutoffs = [0.0; 4];
    for (idx, &amp) in levels.iter().enumerate() {
        let mut cfg = build_base_config(sr);
        cfg.sweep_direction = SweepDirection::Up;
        let Ok(mut dsp) = EnvelopeFilterAutoWahDsp::new(cfg) else {
            assert!(false);
            return;
        };
        for _ in 0..2400 {
            let _ = dsp.process_mono(amp);
        }
        up_cutoffs[idx] = dsp.telemetry().cutoff_hz_left;
    }
    assert!(up_cutoffs[0] < up_cutoffs[1]);
    assert!(up_cutoffs[1] < up_cutoffs[2]);
    assert!(up_cutoffs[2] <= up_cutoffs[3]);
    assert!(up_cutoffs[3] <= 3200.0 + 1.0e-6);

    let mut down_cutoffs = [0.0; 4];
    for (idx, &amp) in levels.iter().enumerate() {
        let mut cfg = build_base_config(sr);
        cfg.sweep_direction = SweepDirection::Down;
        let Ok(mut dsp) = EnvelopeFilterAutoWahDsp::new(cfg) else {
            assert!(false);
            return;
        };
        for _ in 0..2400 {
            let _ = dsp.process_mono(amp);
        }
        down_cutoffs[idx] = dsp.telemetry().cutoff_hz_left;
    }
    assert!(down_cutoffs[0] > down_cutoffs[1]);
    assert!(down_cutoffs[1] > down_cutoffs[2]);
    assert!(down_cutoffs[2] >= down_cutoffs[3]);
    assert!(down_cutoffs[3] >= 200.0 - 1.0e-6);

    let mut inv_cfg = build_base_config(sr);
    inv_cfg.sweep_direction = SweepDirection::Up;
    inv_cfg.invert_polarity = true;
    let Ok(mut inv_dsp) = EnvelopeFilterAutoWahDsp::new(inv_cfg) else {
        assert!(false);
        return;
    };
    for _ in 0..2400 {
        let _ = inv_dsp.process_mono(0.65);
    }
    let inv_cutoff = inv_dsp.telemetry().cutoff_hz_left;
    assert!((inv_cutoff - down_cutoffs[3]).abs() < 1.0e-3);
}

#[test]
fn exponential_octave_mapping_hits_geometric_midpoint() {
    let mid = compute_sweep_cutoff_hz(0.5, 200.0, 3200.0, SweepDirection::Up, false, 48000.0);
    let geometric_mid = (200.0_f64 * 3200.0_f64).sqrt();
    assert!((mid - geometric_mid).abs() < 1.0e-6);

    let down_mid =
        compute_sweep_cutoff_hz(0.5, 200.0, 3200.0, SweepDirection::Down, false, 48000.0);
    assert!((down_mid - geometric_mid).abs() < 1.0e-6);

    assert_eq!(compute_modulation_amount(0.01, 0.05, 2.0), 0.0);
    assert!(compute_modulation_amount(0.5, 0.05, 1.0) > 0.4);
}

#[test]
fn svf_four_modes_frequency_response() {
    let sr = 48000.0;
    let fc = 1000.0;
    let f_low = 120.0;
    let f_high = 8000.0;

    let lp_low = measure_sine_rms(FilterMode::LowPass, fc, f_low, sr);
    let lp_high = measure_sine_rms(FilterMode::LowPass, fc, f_high, sr);
    assert!(lp_low > lp_high * 10.0);

    let bp_low = measure_sine_rms(FilterMode::BandPass, fc, f_low, sr);
    let bp_mid = measure_sine_rms(FilterMode::BandPass, fc, fc, sr);
    let bp_high = measure_sine_rms(FilterMode::BandPass, fc, f_high, sr);
    assert!(bp_mid > bp_low * 4.0);
    assert!(bp_mid > bp_high * 4.0);

    let hp_low = measure_sine_rms(FilterMode::HighPass, fc, f_low, sr);
    let hp_high = measure_sine_rms(FilterMode::HighPass, fc, f_high, sr);
    assert!(hp_high > hp_low * 10.0);

    let notch_low = measure_sine_rms(FilterMode::Notch, fc, f_low, sr);
    let notch_mid = measure_sine_rms(FilterMode::Notch, fc, fc, sr);
    let notch_high = measure_sine_rms(FilterMode::Notch, fc, f_high, sr);
    assert!(notch_low > notch_mid * 10.0);
    assert!(notch_high > notch_mid * 10.0);
}

#[test]
fn attack_and_release_time_constants_differentiate_speed() {
    let sr = 48000.0;

    let mut fast_atk_cfg = build_base_config(sr);
    fast_atk_cfg.attack_ms = 2.0;
    fast_atk_cfg.release_ms = 100.0;
    let mut slow_atk_cfg = build_base_config(sr);
    slow_atk_cfg.attack_ms = 80.0;
    slow_atk_cfg.release_ms = 100.0;

    let Ok(mut fast_atk) = EnvelopeFilterAutoWahDsp::new(fast_atk_cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut slow_atk) = EnvelopeFilterAutoWahDsp::new(slow_atk_cfg) else {
        assert!(false);
        return;
    };

    for _ in 0..480 {
        let _ = fast_atk.process_mono(0.8);
        let _ = slow_atk.process_mono(0.8);
    }
    assert!(fast_atk.telemetry().envelope_linked > slow_atk.telemetry().envelope_linked * 2.0);

    let mut fast_rel_cfg = build_base_config(sr);
    fast_rel_cfg.attack_ms = 1.0;
    fast_rel_cfg.release_ms = 10.0;
    let mut slow_rel_cfg = build_base_config(sr);
    slow_rel_cfg.attack_ms = 1.0;
    slow_rel_cfg.release_ms = 300.0;

    let Ok(mut fast_rel) = EnvelopeFilterAutoWahDsp::new(fast_rel_cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut slow_rel) = EnvelopeFilterAutoWahDsp::new(slow_rel_cfg) else {
        assert!(false);
        return;
    };

    for _ in 0..960 {
        let _ = fast_rel.process_mono(0.8);
        let _ = slow_rel.process_mono(0.8);
    }
    for _ in 0..960 {
        let _ = fast_rel.process_mono(0.0);
        let _ = slow_rel.process_mono(0.0);
    }
    assert!(fast_rel.telemetry().envelope_linked < slow_rel.telemetry().envelope_linked * 0.35);
}

#[test]
fn stereo_linked_vs_dual_independent_consistency() {
    let sr = 48000.0;

    let mut linked_cfg = build_base_config(sr);
    linked_cfg.stereo_mode = StereoMode::Linked;
    let Ok(mut linked_dsp) = EnvelopeFilterAutoWahDsp::new(linked_cfg) else {
        assert!(false);
        return;
    };

    for _ in 0..1200 {
        let _ = linked_dsp.process_stereo(0.75, 0.02);
    }
    let linked_tel = linked_dsp.telemetry();
    assert!((linked_tel.cutoff_hz_left - linked_tel.cutoff_hz_right).abs() < 1.0e-9);
    assert!((linked_tel.envelope_left - linked_tel.envelope_right).abs() < 1.0e-9);

    let mut dual_cfg = build_base_config(sr);
    dual_cfg.stereo_mode = StereoMode::DualIndependent;
    let Ok(mut dual_dsp) = EnvelopeFilterAutoWahDsp::new(dual_cfg) else {
        assert!(false);
        return;
    };

    for _ in 0..1200 {
        let _ = dual_dsp.process_stereo(0.75, 0.02);
    }
    let dual_tel = dual_dsp.telemetry();
    assert!(dual_tel.cutoff_hz_left > dual_tel.cutoff_hz_right * 2.0);
    assert!(dual_tel.envelope_left > dual_tel.envelope_right * 5.0);
}

#[test]
fn sidechain_bandpass_and_rms_detection_work() {
    let sr = 48000.0;
    let mut cfg = build_base_config(sr);
    cfg.detection_mode = DetectionMode::Rms;
    cfg.sidechain_filter_enabled = true;
    cfg.sidechain_low_hz = 400.0;
    cfg.sidechain_high_hz = 1600.0;

    let Ok(mut dsp_inband) = EnvelopeFilterAutoWahDsp::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut dsp_outband) = EnvelopeFilterAutoWahDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let w_in = 2.0 * std::f64::consts::PI * 900.0 / sr;
    let w_out = 2.0 * std::f64::consts::PI * 40.0 / sr;
    for i in 0..4800 {
        let _ = dsp_inband.process_mono(0.6 * (w_in * (i as f64)).sin());
        let _ = dsp_outband.process_mono(0.6 * (w_out * (i as f64)).sin());
    }
    assert!(dsp_inband.telemetry().envelope_linked > dsp_outband.telemetry().envelope_linked * 2.5);
}

#[test]
fn presets_dry_wet_mix_buffer_and_smoothing_stability() {
    let sr = 48000.0;
    let presets = [
        AutoWahPreset::FunkBass,
        AutoWahPreset::ClassicWah,
        AutoWahPreset::SynthSweep,
        AutoWahPreset::SubFilter,
    ];
    for preset in presets {
        let Ok(mut dsp) = EnvelopeFilterAutoWahDsp::from_preset(preset, sr) else {
            assert!(false);
            return;
        };
        let mut left = [0.25; 256];
        let mut right = [-0.25; 256];
        assert!(dsp.process_stereo_buffer(&mut left, &mut right).is_ok());
        for s in left.iter().chain(right.iter()) {
            assert!(s.is_finite());
        }
        assert_eq!(dsp.telemetry().samples_processed, 256);
    }

    let mut dry_cfg = build_base_config(sr);
    dry_cfg.dry_wet_mix = 0.0;
    let Ok(mut dry_dsp) = EnvelopeFilterAutoWahDsp::new(dry_cfg) else {
        assert!(false);
        return;
    };
    let out = dry_dsp.process_mono(0.42);
    assert!((out - 0.42).abs() < 1.0e-12);

    let mut smooth_cfg = build_base_config(sr);
    smooth_cfg.smoothing_ms = 10.0;
    let Ok(mut smooth_dsp) = EnvelopeFilterAutoWahDsp::new(smooth_cfg) else {
        assert!(false);
        return;
    };
    assert!(smooth_dsp.apply_preset(AutoWahPreset::SynthSweep).is_ok());
    let mut prev = smooth_dsp.process_mono(0.3);
    for _ in 0..512 {
        let cur = smooth_dsp.process_mono(0.3);
        assert!(cur.is_finite());
        assert!((cur - prev).abs() < 1.0);
        prev = cur;
    }

    let mut short_l = [0.0; 4];
    let mut long_r = [0.0; 8];
    let mismatch = smooth_dsp.process_stereo_buffer(&mut short_l, &mut long_r);
    assert_eq!(mismatch, Err(AutoWahError::BufferLengthMismatch));
}

#[test]
fn validation_errors_and_nan_inf_handling_use_chinese_messages() {
    let sr = 48000.0;
    assert!(min_sample_rate_hz() < max_sample_rate_hz());
    assert!(min_cutoff_hz() > 0.0);
    assert!(min_resonance_q() < max_resonance_q());
    assert!(min_envelope_time_ms() < max_envelope_time_ms());

    let mut bad_sr = build_base_config(sr);
    bad_sr.sample_rate_hz = f64::NAN;
    let err_sr = EnvelopeFilterAutoWahDsp::new(bad_sr).err();
    assert_eq!(err_sr, Some(AutoWahError::InvalidSampleRate));

    let mut bad_freq = build_base_config(sr);
    bad_freq.min_freq_hz = 2000.0;
    bad_freq.max_freq_hz = 500.0;
    assert_eq!(
        EnvelopeFilterAutoWahDsp::new(bad_freq).err(),
        Some(AutoWahError::InvalidFrequencyRange)
    );

    let mut bad_q = build_base_config(sr);
    bad_q.resonance_q = f64::INFINITY;
    assert_eq!(
        EnvelopeFilterAutoWahDsp::new(bad_q).err(),
        Some(AutoWahError::InvalidResonance)
    );

    let mut bad_env = build_base_config(sr);
    bad_env.attack_ms = 0.0;
    assert_eq!(
        EnvelopeFilterAutoWahDsp::new(bad_env).err(),
        Some(AutoWahError::InvalidEnvelopeTime)
    );

    let mut bad_thr = build_base_config(sr);
    bad_thr.threshold_db = 12.0;
    assert_eq!(
        EnvelopeFilterAutoWahDsp::new(bad_thr).err(),
        Some(AutoWahError::InvalidThreshold)
    );

    let mut bad_sens = build_base_config(sr);
    bad_sens.sensitivity = -0.5;
    assert_eq!(
        EnvelopeFilterAutoWahDsp::new(bad_sens).err(),
        Some(AutoWahError::InvalidSensitivity)
    );

    let mut bad_sc = build_base_config(sr);
    bad_sc.sidechain_low_hz = 3000.0;
    bad_sc.sidechain_high_hz = 1000.0;
    assert_eq!(
        EnvelopeFilterAutoWahDsp::new(bad_sc).err(),
        Some(AutoWahError::InvalidSidechainBand)
    );

    let mut bad_gain = build_base_config(sr);
    bad_gain.output_gain_db = 40.0;
    assert_eq!(
        EnvelopeFilterAutoWahDsp::new(bad_gain).err(),
        Some(AutoWahError::InvalidGainDb)
    );

    let mut bad_mix = build_base_config(sr);
    bad_mix.dry_wet_mix = 1.5;
    assert_eq!(
        EnvelopeFilterAutoWahDsp::new(bad_mix).err(),
        Some(AutoWahError::InvalidMix)
    );

    let mut bad_smooth = build_base_config(sr);
    bad_smooth.smoothing_ms = f64::NEG_INFINITY;
    assert_eq!(
        EnvelopeFilterAutoWahDsp::new(bad_smooth).err(),
        Some(AutoWahError::InvalidSmoothingMs)
    );

    let mut bad_drive = build_base_config(sr);
    bad_drive.resonance_drive = 9.0;
    assert_eq!(
        EnvelopeFilterAutoWahDsp::new(bad_drive).err(),
        Some(AutoWahError::InvalidDrive)
    );

    let all_errors = [
        AutoWahError::InvalidSampleRate,
        AutoWahError::InvalidFrequencyRange,
        AutoWahError::InvalidResonance,
        AutoWahError::InvalidEnvelopeTime,
        AutoWahError::InvalidThreshold,
        AutoWahError::InvalidSensitivity,
        AutoWahError::InvalidSidechainBand,
        AutoWahError::InvalidGainDb,
        AutoWahError::InvalidMix,
        AutoWahError::InvalidSmoothingMs,
        AutoWahError::InvalidDrive,
        AutoWahError::NonFiniteInput,
        AutoWahError::BufferLengthMismatch,
    ];
    for err in all_errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(contains_cjk(msg));
        assert_eq!(std::format!("{err}"), msg);
    }

    let Ok(mut dsp) = EnvelopeFilterAutoWahDsp::new(build_base_config(sr)) else {
        assert!(false);
        return;
    };
    assert_eq!(
        dsp.process_stereo_checked(f64::NAN, 0.0),
        Err(AutoWahError::NonFiniteInput)
    );
    assert_eq!(
        dsp.process_stereo_checked(0.0, f64::INFINITY),
        Err(AutoWahError::NonFiniteInput)
    );

    let (san_l, san_r) = dsp.process_stereo(f64::NAN, f64::NEG_INFINITY);
    assert!(san_l.is_finite());
    assert!(san_r.is_finite());
    assert_eq!(dsp.telemetry().sanitized_non_finite_count, 2);

    let mut hot_cfg = build_base_config(sr);
    hot_cfg.output_gain_db = 18.0;
    let Ok(mut hot_dsp) = EnvelopeFilterAutoWahDsp::new(hot_cfg) else {
        assert!(false);
        return;
    };
    for _ in 0..512 {
        let _ = hot_dsp.process_stereo(0.9, 0.9);
    }
    assert!(hot_dsp.telemetry().clip_count >= 1);
    hot_dsp.reset();
    assert_eq!(hot_dsp.telemetry().clip_count, 0);
    assert_eq!(hot_dsp.telemetry().samples_processed, 0);
}

use super::*;

fn measure_steady_sine_rms(filter: &mut StateVariableMorphFilter, freq_hz: f64, sr: f64) -> f64 {
    filter.reset_state();
    filter.snap_parameters();
    let warmup = 4096usize;
    let measure = 4096usize;
    let phase_inc = TAU * freq_hz / sr;
    let mut phase = 0.0;
    let mut idx = 0usize;
    while idx < warmup {
        let (s, _) = sin_cos_f64(phase);
        let _ = filter.process_mono_sample(s);
        phase += phase_inc;
        idx += 1;
    }
    let mut acc = 0.0;
    let mut m = 0usize;
    while m < measure {
        let (s, _) = sin_cos_f64(phase);
        let y = filter.process_mono_sample(s);
        acc += y * y;
        phase += phase_inc;
        m += 1;
    }
    sqrt_f64(acc / (measure as f64))
}

fn sine_input_rms() -> f64 {
    FRAC_1_SQRT_2
}

#[test]
fn test_config_validation_and_chinese_errors() {
    let valid = SvfMorphConfig::default_with_sample_rate(48_000.0);
    assert!(valid.validate().is_ok());

    let mut bad_sr = valid;
    bad_sr.sample_rate = 1_000.0;
    assert_eq!(bad_sr.validate(), Err(SvfMorphError::InvalidSampleRate));

    let mut bad_fc = valid;
    bad_fc.cutoff_hz = 24_000.0;
    assert_eq!(bad_fc.validate(), Err(SvfMorphError::InvalidCutoffHz));

    let mut bad_q = valid;
    bad_q.resonance_q = 0.01;
    assert_eq!(bad_q.validate(), Err(SvfMorphError::InvalidResonanceQ));

    let mut bad_morph = valid;
    bad_morph.morph = 1.25;
    assert_eq!(
        bad_morph.validate(),
        Err(SvfMorphError::InvalidMorphPosition)
    );

    let mut bad_depth = valid;
    bad_depth.notch_depth = -0.1;
    assert_eq!(bad_depth.validate(), Err(SvfMorphError::InvalidNotchDepth));

    let mut bad_smooth = valid;
    bad_smooth.smoothing_time_ms = -5.0;
    assert_eq!(
        bad_smooth.validate(),
        Err(SvfMorphError::InvalidSmoothingTimeMs)
    );

    let mut bad_mix = valid;
    bad_mix.mix = 1.5;
    assert_eq!(bad_mix.validate(), Err(SvfMorphError::InvalidMix));

    let mut bad_gain = valid;
    bad_gain.output_gain_db = 30.0;
    assert_eq!(bad_gain.validate(), Err(SvfMorphError::InvalidOutputGainDb));

    let mut bad_drive = valid;
    bad_drive.drive = 20.0;
    assert_eq!(bad_drive.validate(), Err(SvfMorphError::InvalidDrive));

    let mut bad_offset = valid;
    bad_offset.stereo_offset_semitones = 36.0;
    assert_eq!(
        bad_offset.validate(),
        Err(SvfMorphError::InvalidStereoOffsetSemitones)
    );

    let mut bad_nan = valid;
    bad_nan.cutoff_hz = f64::NAN;
    assert_eq!(bad_nan.validate(), Err(SvfMorphError::InvalidCutoffHz));
}

#[test]
fn test_notch_deep_rejection_and_passband_unity() {
    let sr = 48_000.0;
    let mut cfg = SvfMorphConfig::default_with_sample_rate(sr);
    cfg.cutoff_hz = 1_000.0;
    cfg.resonance_q = 4.0;
    cfg.morph = 0.0;
    cfg.notch_depth = 1.0;
    cfg.morph_mode = MorphCurveMode::NotchToBandpass;
    cfg.blend_law = MorphBlendLaw::Linear;
    cfg.smoothing_time_ms = 0.0;

    let mut filter = match StateVariableMorphFilter::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert_eq!(0u8, 1u8);
            return;
        }
    };

    let at_notch = measure_steady_sine_rms(&mut filter, 1_000.0, sr) / sine_input_rms();
    let at_low = measure_steady_sine_rms(&mut filter, 100.0, sr) / sine_input_rms();
    let at_high = measure_steady_sine_rms(&mut filter, 8_000.0, sr) / sine_input_rms();

    assert!(linear_to_db(at_notch) < -60.0);
    assert!(abs_f64(linear_to_db(at_low)) < 0.25);
    assert!(abs_f64(linear_to_db(at_high)) < 0.25);
}

#[test]
fn test_bandpass_unity_peak_and_skirt_attenuation() {
    let sr = 48_000.0;
    let mut cfg = SvfMorphConfig::default_with_sample_rate(sr);
    cfg.cutoff_hz = 1_500.0;
    cfg.resonance_q = 3.0;
    cfg.morph = 1.0;
    cfg.morph_mode = MorphCurveMode::NotchToBandpass;
    cfg.blend_law = MorphBlendLaw::EqualPower;
    cfg.smoothing_time_ms = 0.0;

    let mut filter = match StateVariableMorphFilter::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert_eq!(0u8, 1u8);
            return;
        }
    };

    let at_center = measure_steady_sine_rms(&mut filter, 1_500.0, sr) / sine_input_rms();
    let at_low = measure_steady_sine_rms(&mut filter, 120.0, sr) / sine_input_rms();
    let at_high = measure_steady_sine_rms(&mut filter, 12_000.0, sr) / sine_input_rms();

    assert!(abs_f64(linear_to_db(at_center)) < 0.1);
    assert!(linear_to_db(at_low) < -20.0);
    assert!(linear_to_db(at_high) < -20.0);
}

#[test]
fn test_continuous_notch_to_bandpass_morph_monotonicity() {
    let sr = 48_000.0;
    let morph_steps = [0.0, 0.25, 0.5, 0.75, 1.0];
    let mut center_gains = [0.0f64; 5];

    let mut i = 0usize;
    while i < morph_steps.len() {
        let mut cfg = SvfMorphConfig::default_with_sample_rate(sr);
        cfg.cutoff_hz = 1_000.0;
        cfg.resonance_q = 2.5;
        cfg.morph = morph_steps[i];
        cfg.notch_depth = 1.0;
        cfg.morph_mode = MorphCurveMode::NotchToBandpass;
        cfg.blend_law = MorphBlendLaw::EqualPower;
        cfg.smoothing_time_ms = 0.0;

        let mut filter = match StateVariableMorphFilter::new(cfg) {
            Ok(v) => v,
            Err(_) => {
                assert_eq!(0u8, 1u8);
                return;
            }
        };
        center_gains[i] = measure_steady_sine_rms(&mut filter, 1_000.0, sr) / sine_input_rms();
        i += 1;
    }

    assert!(center_gains[0] < 0.01);
    assert!(center_gains[1] > center_gains[0]);
    assert!(center_gains[2] > center_gains[1]);
    assert!(center_gains[3] > center_gains[2]);
    assert!(center_gains[4] > center_gains[3]);
    assert!(abs_f64(center_gains[4] - 1.0) < 0.02);
}

#[test]
fn test_variable_notch_depth_controls_center_attenuation() {
    let sr = 48_000.0;
    let mut cfg = SvfMorphConfig::default_with_sample_rate(sr);
    cfg.cutoff_hz = 1_000.0;
    cfg.resonance_q = 3.0;
    cfg.morph = 0.0;
    cfg.notch_depth = 0.5;
    cfg.morph_mode = MorphCurveMode::NotchToBandpass;
    cfg.blend_law = MorphBlendLaw::Linear;
    cfg.smoothing_time_ms = 0.0;

    let mut filter = match StateVariableMorphFilter::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert_eq!(0u8, 1u8);
            return;
        }
    };

    let half_depth_gain = measure_steady_sine_rms(&mut filter, 1_000.0, sr) / sine_input_rms();
    assert!(abs_f64(half_depth_gain - 0.5) < 0.015);

    assert!(filter.set_notch_depth(0.0).is_ok());
    let zero_depth_gain = measure_steady_sine_rms(&mut filter, 1_000.0, sr) / sine_input_rms();
    assert!(abs_f64(zero_depth_gain - 1.0) < 0.01);
}

#[test]
fn test_lp_notch_hp_and_full_cycle_morph_modes() {
    let sr = 48_000.0;
    let mut cfg = SvfMorphConfig::default_with_sample_rate(sr);
    cfg.cutoff_hz = 1_000.0;
    cfg.resonance_q = FRAC_1_SQRT_2;
    cfg.morph_mode = MorphCurveMode::LowpassNotchHighpass;
    cfg.blend_law = MorphBlendLaw::CosineSmooth;
    cfg.smoothing_time_ms = 0.0;

    cfg.morph = 0.0;
    let lp_low = evaluate_frequency_response(&cfg, 100.0).magnitude_db;
    let lp_high = evaluate_frequency_response(&cfg, 10_000.0).magnitude_db;
    assert!(abs_f64(lp_low) < 0.2);
    assert!(lp_high < -30.0);

    cfg.morph = 0.5;
    let nt_center = evaluate_frequency_response(&cfg, 1_000.0).magnitude_db;
    let nt_low = evaluate_frequency_response(&cfg, 100.0).magnitude_db;
    let nt_high = evaluate_frequency_response(&cfg, 10_000.0).magnitude_db;
    assert!(nt_center < -80.0);
    assert!(abs_f64(nt_low) < 0.2);
    assert!(abs_f64(nt_high) < 0.2);

    cfg.morph = 1.0;
    let hp_low = evaluate_frequency_response(&cfg, 100.0).magnitude_db;
    let hp_high = evaluate_frequency_response(&cfg, 10_000.0).magnitude_db;
    assert!(hp_low < -30.0);
    assert!(abs_f64(hp_high) < 0.2);

    cfg.morph_mode = MorphCurveMode::FullCycleLpNotchHpBp;
    cfg.morph = 0.0;
    let cyc_start = evaluate_frequency_response(&cfg, 250.0).magnitude_linear;
    cfg.morph = 1.0;
    let cyc_end = evaluate_frequency_response(&cfg, 250.0).magnitude_linear;
    assert!(abs_f64(cyc_start - cyc_end) < 1.0e-9);
}

#[test]
fn test_analytical_response_matches_time_domain_measurement() {
    let sr = 48_000.0;
    let mut cfg = SvfMorphConfig::default_with_sample_rate(sr);
    cfg.cutoff_hz = 1_200.0;
    cfg.resonance_q = 2.2;
    cfg.morph = 0.35;
    cfg.notch_depth = 0.9;
    cfg.morph_mode = MorphCurveMode::NotchToBandpass;
    cfg.blend_law = MorphBlendLaw::EqualPower;
    cfg.slope = FilterSlope::Db24;
    cfg.mix = 0.85;
    cfg.output_gain_db = -3.0;
    cfg.smoothing_time_ms = 0.0;

    let mut filter = match StateVariableMorphFilter::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert_eq!(0u8, 1u8);
            return;
        }
    };

    let test_freqs = [150.0, 600.0, 1_200.0, 2_400.0, 6_000.0];
    let mut grid = [FrequencyResponsePoint {
        frequency_hz: 0.0,
        magnitude_linear: 0.0,
        magnitude_db: 0.0,
        phase_rad: 0.0,
    }; 5];
    assert!(
        filter
            .compute_frequency_response_grid(&test_freqs, &mut grid)
            .is_ok()
    );

    let mut idx = 0usize;
    while idx < test_freqs.len() {
        let measured = measure_steady_sine_rms(&mut filter, test_freqs[idx], sr) / sine_input_rms();
        let measured_db = linear_to_db(measured);
        let expected_db = grid[idx].magnitude_db;
        assert!(abs_f64(measured_db - expected_db) < 0.15);
        idx += 1;
    }
}

#[test]
fn test_parameter_smoothing_prevents_zipper_discontinuity() {
    let sr = 48_000.0;
    let mut cfg = SvfMorphConfig::default_with_sample_rate(sr);
    cfg.cutoff_hz = 400.0;
    cfg.resonance_q = 2.0;
    cfg.morph = 0.0;
    cfg.smoothing_time_ms = 25.0;

    let mut filter = match StateVariableMorphFilter::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert_eq!(0u8, 1u8);
            return;
        }
    };

    let phase_inc = TAU * 440.0 / sr;
    let mut phase = 0.0;
    let mut i = 0usize;
    let mut prev = 0.0;
    while i < 512 {
        let (s, _) = sin_cos_f64(phase);
        prev = filter.process_mono_sample(s);
        phase += phase_inc;
        i += 1;
    }

    assert!(filter.set_cutoff_hz(4_000.0).is_ok());
    assert!(filter.set_morph(1.0).is_ok());
    assert!(filter.telemetry().smoothing_active);

    let mut max_step = 0.0;
    let mut k = 0usize;
    while k < 7_200 {
        let (s, _) = sin_cos_f64(phase);
        let y = filter.process_mono_sample(s);
        assert!(y.is_finite());
        let step = abs_f64(y - prev);
        if step > max_step {
            max_step = step;
        }
        prev = y;
        phase += phase_inc;
        k += 1;
    }

    assert!(max_step < 0.12);
    let tel = filter.telemetry();
    assert!(abs_f64(tel.active_cutoff_hz - 4_000.0) < 120.0);
    assert!(abs_f64(tel.active_morph - 1.0) < 0.03);
}

#[test]
fn test_stereo_mid_side_and_offset_topologies() {
    let sr = 48_000.0;
    let mut cfg = SvfMorphConfig::default_with_sample_rate(sr);
    cfg.cutoff_hz = 1_000.0;
    cfg.resonance_q = 4.0;
    cfg.morph = 0.0;
    cfg.notch_depth = 1.0;
    cfg.stereo_topology = StereoTopology::SideOnly;
    cfg.smoothing_time_ms = 0.0;

    let mut filter = match StateVariableMorphFilter::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert_eq!(0u8, 1u8);
            return;
        }
    };

    let phase_inc = TAU * 1_000.0 / sr;
    let mut phase = 0.0;
    let mut mid_err = 0.0;
    let mut side_acc = 0.0;
    let mut n = 0usize;
    while n < 4096 {
        let (s, _) = sin_cos_f64(phase);
        let in_l = s;
        let in_r = s;
        let (ol, or) = filter.process_stereo_frame(in_l, in_r);
        if n > 2048 {
            mid_err = max_f64(mid_err, abs_f64(ol - in_l));
            mid_err = max_f64(mid_err, abs_f64(or - in_r));
        }
        phase += phase_inc;
        n += 1;
    }
    assert!(mid_err < 1.0e-9);

    filter.reset_state();
    phase = 0.0;
    n = 0;
    while n < 4096 {
        let (s, _) = sin_cos_f64(phase);
        let (ol, or) = filter.process_stereo_frame(s, -s);
        if n > 2048 {
            let side_out = 0.5 * (ol - or);
            side_acc += side_out * side_out;
        }
        phase += phase_inc;
        n += 1;
    }
    let side_rms = sqrt_f64(side_acc / 2048.0);
    assert!(side_rms < 1.0e-3);

    cfg.stereo_topology = StereoTopology::StereoLinked;
    cfg.stereo_offset_semitones = 7.0;
    assert!(filter.update_config(cfg).is_ok());
    filter.snap_parameters();
    let cl = filter.active_left_coefficients();
    let cr = filter.active_right_coefficients();
    assert!(cr.g > cl.g);
}

#[test]
fn test_drive_stability_bypass_and_non_finite_sanitization() {
    let sr = 48_000.0;
    let mut cfg = SvfMorphConfig::from_preset(sr, SvfMorphPreset::WarmAnalogSweep);
    cfg.resonance_q = 18.0;
    cfg.drive = 6.0;
    cfg.smoothing_time_ms = 0.0;

    let mut filter = match StateVariableMorphFilter::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert_eq!(0u8, 1u8);
            return;
        }
    };

    let mut buf = [0.0f64; 512];
    buf[0] = 4.0;
    buf[1] = f64::NAN;
    buf[2] = f64::INFINITY;
    filter.process_mono_block_in_place(&mut buf);

    for &sample in &buf {
        assert!(sample.is_finite());
        assert!(abs_f64(sample) < 20.0);
    }
    assert_eq!(filter.telemetry().non_finite_input_count, 2);

    let strict_in = [0.25, f64::NAN, 0.5];
    let mut strict_out = [0.0; 3];
    assert_eq!(
        filter.process_mono_block_strict(&strict_in, &mut strict_out),
        Err(SvfMorphError::NonFiniteInput)
    );

    let mut interleaved = [0.1, -0.1, 0.2, -0.2, 0.3];
    assert_eq!(
        filter.process_interleaved_in_place(&mut interleaved, 2),
        Err(SvfMorphError::BufferLengthMismatch)
    );
    assert_eq!(
        filter.process_interleaved_in_place(&mut interleaved, 3),
        Err(SvfMorphError::InvalidChannelCount)
    );

    filter.set_bypass(true);
    let y = filter.process_mono_sample(0.42);
    assert!(abs_f64(y - 0.42) < 1.0e-12);
}

#[test]
fn test_all_presets_initialize_and_process_cleanly() {
    let presets = [
        SvfMorphPreset::SurgicalNotch,
        SvfMorphPreset::VocalFormantBandpass,
        SvfMorphPreset::NotchBandpassHybrid,
        SvfMorphPreset::WarmAnalogSweep,
        SvfMorphPreset::MidSidePresenceMorph,
        SvfMorphPreset::FullCycleDualStage,
    ];
    let mut idx = 0usize;
    while idx < presets.len() {
        let mut filter = match StateVariableMorphFilter::from_preset(48_000.0, presets[idx]) {
            Ok(v) => v,
            Err(_) => {
                assert_eq!(0u8, 1u8);
                return;
            }
        };
        let mut left = [0.0f64; 64];
        let mut right = [0.0f64; 64];
        left[0] = 1.0;
        right[0] = -0.8;
        assert!(
            filter
                .process_stereo_block_in_place(&mut left, &mut right)
                .is_ok()
        );
        let mut j = 0usize;
        while j < 64 {
            assert!(left[j].is_finite());
            assert!(right[j].is_finite());
            j += 1;
        }
        assert_eq!(filter.telemetry().processed_frames, 64);
        filter.reset_telemetry();
        assert_eq!(filter.telemetry().processed_frames, 0);
        idx += 1;
    }
}

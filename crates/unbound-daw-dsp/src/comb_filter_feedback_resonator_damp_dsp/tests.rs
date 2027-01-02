use super::*;

fn dft_magnitude(signal: &[f32], freq_hz: f32, sample_rate_hz: f32) -> f32 {
    let mut re = 0.0_f32;
    let mut im = 0.0_f32;
    let step = TAU_F32 * freq_hz / sample_rate_hz;
    for (idx, &sample) in signal.iter().enumerate() {
        let phase = step * (idx as f32);
        re += sample * cos_f32(phase);
        im -= sample * sin_f32(phase);
    }
    sqrt_f32(re * re + im * im)
}

fn rms_energy(signal: &[f32]) -> f32 {
    if signal.is_empty() {
        return 0.0;
    }
    let mut sum_sq = 0.0_f32;
    for &s in signal {
        sum_sq += s * s;
    }
    sqrt_f32(sum_sq / (signal.len() as f32))
}

fn build_config(sample_rate_hz: f32) -> CombStereoConfig {
    match CombStereoConfig::default_at(sample_rate_hz) {
        Ok(cfg) => cfg,
        Err(_) => fallback_default_config(sample_rate_hz),
    }
}

fn fallback_default_config(sample_rate_hz: f32) -> CombStereoConfig {
    CombStereoConfig {
        sample_rate_hz,
        topology: CombTopology::Feedback,
        polarity: FeedbackPolarity::Positive,
        interpolation: InterpolationMode::ThiranAllpassFirstOrder,
        saturation: SaturationMode::SoftTanh,
        tuning: TuningMode::FrequencyHz(220.0),
        feedforward_gain: 0.7,
        feedback_gain: 0.85,
        damping_cutoff_hz: 8000.0,
        dc_blocker_cutoff_hz: 20.0,
        dc_blocker_enabled: true,
        saturation_drive: 1.0,
        saturation_ceiling: 1.0,
        stereo_detune_cents: 0.0,
        stereo_cross_feedback: 0.0,
        invert_right_polarity: false,
        dry_wet_mix: 1.0,
        output_gain: 1.0,
        smoothing_ms: 0.0,
    }
}

fn build_resonator(cfg: CombStereoConfig) -> StereoCombResonator {
    match StereoCombResonator::new(cfg) {
        Ok(res) => res,
        Err(err) => {
            assert!(
                err.message().is_empty(),
                "构建谐振器失败：{}",
                err.message()
            );
            loop {}
        }
    }
}

#[test]
fn test_config_validation_chinese_errors() {
    assert_eq!(
        CombStereoConfig::default_at(0.0),
        Err(CombError::InvalidSampleRate)
    );
    assert_eq!(
        CombStereoConfig::default_at(f32::NAN),
        Err(CombError::InvalidSampleRate)
    );

    let mut cfg = build_config(48000.0);
    cfg.feedback_gain = 1.0;
    assert_eq!(cfg.validate(), Err(CombError::InvalidFeedbackGain));

    cfg = build_config(48000.0);
    cfg.damping_cutoff_hz = 24000.0;
    assert_eq!(cfg.validate(), Err(CombError::InvalidDampingCutoff));

    cfg = build_config(48000.0);
    cfg.dry_wet_mix = 1.25;
    assert_eq!(cfg.validate(), Err(CombError::InvalidMixRatio));

    cfg = build_config(48000.0);
    cfg.stereo_detune_cents = 80.0;
    assert_eq!(cfg.validate(), Err(CombError::InvalidStereoDetune));

    cfg = build_config(48000.0);
    cfg.tuning = TuningMode::MidiNote {
        note: 140.0,
        a4_hz: 440.0,
    };
    assert_eq!(cfg.validate(), Err(CombError::InvalidMidiNote));

    let all_errors = [
        CombError::InvalidSampleRate,
        CombError::InvalidDelaySamples,
        CombError::InvalidFrequency,
        CombError::InvalidMidiNote,
        CombError::InvalidReferencePitch,
        CombError::InvalidFeedbackGain,
        CombError::InvalidFeedforwardGain,
        CombError::InvalidDampingCutoff,
        CombError::InvalidDcBlockerCutoff,
        CombError::InvalidStereoDetune,
        CombError::InvalidCrossFeedback,
        CombError::InvalidMixRatio,
        CombError::InvalidOutputGain,
        CombError::InvalidDrive,
        CombError::InvalidCeiling,
        CombError::InvalidSmoothingTime,
        CombError::InvalidRt60,
        CombError::InvalidBufferLength,
    ];
    for err in all_errors {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
    }
}

#[test]
fn test_midi_and_frequency_tuning_accuracy() {
    let a4 = match midi_note_to_hz(69.0, 440.0) {
        Ok(v) => v,
        Err(_) => 0.0,
    };
    assert!(abs_f32(a4 - 440.0) < 1.0e-3);

    let a5 = match midi_note_to_hz(81.0, 440.0) {
        Ok(v) => v,
        Err(_) => 0.0,
    };
    assert!(abs_f32(a5 - 880.0) < 2.0e-3);

    let c4 = match midi_note_to_hz(60.0, 440.0) {
        Ok(v) => v,
        Err(_) => 0.0,
    };
    assert!(abs_f32(c4 - 261.6256) < 0.02);

    let delay_440 = match hz_to_delay_samples(440.0, 48000.0) {
        Ok(v) => v,
        Err(_) => 0.0,
    };
    assert!(abs_f32(delay_440 - (48000.0 / 440.0)) < 1.0e-4);
    assert_eq!(max_delay_capacity_samples(), 8192);
}

#[test]
fn test_feedforward_comb_peaks_and_notches() {
    let sr = 48000.0_f32;
    let f0 = 400.0_f32;
    let mut cfg = build_config(sr);
    cfg.topology = CombTopology::Feedforward;
    cfg.tuning = TuningMode::FrequencyHz(f0);
    cfg.feedforward_gain = 1.0;
    cfg.feedback_gain = 0.0;
    cfg.stereo_detune_cents = 0.0;
    cfg.smoothing_ms = 0.0;
    cfg.dc_blocker_enabled = false;
    cfg.saturation = SaturationMode::Bypass;

    let mut res_peak = build_resonator(cfg);
    let mut peak_buf = [0.0_f32; 512];
    for (i, slot) in peak_buf.iter_mut().enumerate() {
        let x = sin_f32(TAU_F32 * f0 * (i as f32) / sr);
        let (l, _) = res_peak.process_stereo_frame(x, x);
        *slot = l;
    }

    let mut res_notch = build_resonator(cfg);
    let mut notch_buf = [0.0_f32; 512];
    let notch_hz = f0 * 0.5;
    for (i, slot) in notch_buf.iter_mut().enumerate() {
        let x = sin_f32(TAU_F32 * notch_hz * (i as f32) / sr);
        let (l, _) = res_notch.process_stereo_frame(x, x);
        *slot = l;
    }

    let peak_rms = rms_energy(&peak_buf[200..]);
    let notch_rms = rms_energy(&notch_buf[200..]);
    assert!(peak_rms > 1.35);
    assert!(notch_rms < 0.05);
}

#[test]
fn test_positive_vs_negative_feedback_polarity_harmonics() {
    let sr = 48000.0_f32;
    let f0 = 300.0_f32;
    let mut cfg = build_config(sr);
    cfg.topology = CombTopology::Feedback;
    cfg.tuning = TuningMode::FrequencyHz(f0);
    cfg.feedback_gain = 0.92;
    cfg.damping_cutoff_hz = 20000.0;
    cfg.dc_blocker_enabled = false;
    cfg.saturation = SaturationMode::Bypass;
    cfg.stereo_detune_cents = 0.0;
    cfg.smoothing_ms = 0.0;

    cfg.polarity = FeedbackPolarity::Positive;
    let mut pos_res = build_resonator(cfg);
    let mut pos_ir = [0.0_f32; 2048];
    for (i, slot) in pos_ir.iter_mut().enumerate() {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (l, _) = pos_res.process_stereo_frame(x, x);
        *slot = l;
    }

    cfg.polarity = FeedbackPolarity::Negative;
    let mut neg_res = build_resonator(cfg);
    let mut neg_ir = [0.0_f32; 2048];
    for (i, slot) in neg_ir.iter_mut().enumerate() {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (l, _) = neg_res.process_stereo_frame(x, x);
        *slot = l;
    }

    let pos_at_f0 = dft_magnitude(
        &pos_ir,
        theoretical_harmonic_hz(f0, FeedbackPolarity::Positive, 0),
        sr,
    );
    let pos_at_half = dft_magnitude(
        &pos_ir,
        theoretical_harmonic_hz(f0, FeedbackPolarity::Negative, 0),
        sr,
    );
    let neg_at_f0 = dft_magnitude(
        &neg_ir,
        theoretical_harmonic_hz(f0, FeedbackPolarity::Positive, 0),
        sr,
    );
    let neg_at_half = dft_magnitude(
        &neg_ir,
        theoretical_harmonic_hz(f0, FeedbackPolarity::Negative, 0),
        sr,
    );
    let neg_at_1p5 = dft_magnitude(
        &neg_ir,
        theoretical_harmonic_hz(f0, FeedbackPolarity::Negative, 1),
        sr,
    );

    assert!(pos_at_f0 > pos_at_half * 5.0);
    assert!(neg_at_half > neg_at_f0 * 5.0);
    assert!(neg_at_1p5 > neg_at_f0 * 5.0);
}

#[test]
fn test_thiran_allpass_fractional_delay_pitch_precision() {
    let sr = 48000.0_f32;
    let target_hz = 440.0_f32;
    let mut cfg = build_config(sr);
    cfg.topology = CombTopology::Feedback;
    cfg.polarity = FeedbackPolarity::Positive;
    cfg.interpolation = InterpolationMode::ThiranAllpassFirstOrder;
    cfg.tuning = TuningMode::FrequencyHz(target_hz);
    cfg.feedback_gain = 0.96;
    cfg.damping_cutoff_hz = 22000.0;
    cfg.dc_blocker_enabled = false;
    cfg.saturation = SaturationMode::Bypass;
    cfg.stereo_detune_cents = 0.0;
    cfg.smoothing_ms = 0.0;

    let mut res = build_resonator(cfg);
    let mut ir = [0.0_f32; 4096];
    for (i, slot) in ir.iter_mut().enumerate() {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (l, _) = res.process_stereo_frame(x, x);
        *slot = l;
    }

    let mut best_hz = 435.0_f32;
    let mut best_mag = -1.0_f32;
    let mut step_idx = 0_usize;
    while step_idx <= 100 {
        let freq = 435.0 + (step_idx as f32) * 0.1;
        let mag = dft_magnitude(&ir, freq, sr);
        if mag > best_mag {
            best_mag = mag;
            best_hz = freq;
        }
        step_idx += 1;
    }

    assert!(abs_f32(best_hz - target_hz) <= 0.6);
}

#[test]
fn test_cubic_hermite_fractional_delay_accuracy_and_sweep() {
    let sr = 48000.0_f32;
    let mut delay_line = FractionalDelayLine::new();
    let test_freq = 250.0_f32;
    let frac_delay = 37.35_f32;
    let mut max_err = 0.0_f32;

    for i in 0..320_usize {
        let x = sin_f32(TAU_F32 * test_freq * (i as f32) / sr);
        let y = delay_line.read_fractional(frac_delay, InterpolationMode::CubicHermite);
        delay_line.write(x);
        if i >= 64 {
            let ref_y = sin_f32(TAU_F32 * test_freq * ((i as f32) - frac_delay) / sr);
            let err = abs_f32(y - ref_y);
            if err > max_err {
                max_err = err;
            }
        }
    }
    assert!(max_err < 0.002);

    let mut cfg = build_config(sr);
    cfg.interpolation = InterpolationMode::CubicHermite;
    cfg.tuning = TuningMode::MidiNote {
        note: 60.0,
        a4_hz: 440.0,
    };
    cfg.smoothing_ms = 5.0;
    cfg.feedback_gain = 0.8;
    let mut res = build_resonator(cfg);
    let mut prev_l = 0.0_f32;
    let mut max_jump = 0.0_f32;
    for i in 0..512_usize {
        if i == 128 {
            let _ = res.set_tuning(TuningMode::MidiNote {
                note: 67.0,
                a4_hz: 440.0,
            });
        }
        let x = 0.25 * sin_f32(TAU_F32 * 261.6256 * (i as f32) / sr);
        let (l, r) = res.process_stereo_frame(x, x);
        assert!(l.is_finite() && r.is_finite());
        let jump = abs_f32(l - prev_l);
        if i > 0 && jump > max_jump {
            max_jump = jump;
        }
        prev_l = l;
    }
    assert!(max_jump < 1.5);
}

#[test]
fn test_feedback_lowpass_damping_attenuates_high_harmonics() {
    let sr = 48000.0_f32;
    let f0 = 300.0_f32;
    let mut cfg_bright = build_config(sr);
    cfg_bright.topology = CombTopology::Feedback;
    cfg_bright.polarity = FeedbackPolarity::Positive;
    cfg_bright.tuning = TuningMode::FrequencyHz(f0);
    cfg_bright.feedback_gain = 0.94;
    cfg_bright.damping_cutoff_hz = 18000.0;
    cfg_bright.dc_blocker_enabled = false;
    cfg_bright.saturation = SaturationMode::Bypass;
    cfg_bright.stereo_detune_cents = 0.0;
    cfg_bright.smoothing_ms = 0.0;

    let mut cfg_dark = cfg_bright;
    cfg_dark.damping_cutoff_hz = 900.0;

    let mut res_bright = build_resonator(cfg_bright);
    let mut res_dark = build_resonator(cfg_dark);
    let mut bright_ir = [0.0_f32; 2048];
    let mut dark_ir = [0.0_f32; 2048];

    for i in 0..2048_usize {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (lb, _) = res_bright.process_stereo_frame(x, x);
        let (ld, _) = res_dark.process_stereo_frame(x, x);
        bright_ir[i] = lb;
        dark_ir[i] = ld;
    }

    let bright_h5 = dft_magnitude(&bright_ir, f0 * 5.0, sr);
    let dark_h5 = dft_magnitude(&dark_ir, f0 * 5.0, sr);
    let dark_h1 = dft_magnitude(&dark_ir, f0, sr);

    assert!(bright_h5 > dark_h5 * 2.5);
    assert!(dark_h1 > dark_h5 * 2.0);
}

#[test]
fn test_dc_blocker_removes_dc_offset_under_positive_feedback() {
    let sr = 48000.0_f32;
    let mut cfg = build_config(sr);
    cfg.topology = CombTopology::Feedback;
    cfg.polarity = FeedbackPolarity::Positive;
    cfg.tuning = TuningMode::DelaySamples(64.0);
    cfg.feedback_gain = 0.92;
    cfg.damping_cutoff_hz = 12000.0;
    cfg.dc_blocker_enabled = true;
    cfg.dc_blocker_cutoff_hz = 35.0;
    cfg.saturation = SaturationMode::Bypass;
    cfg.stereo_detune_cents = 0.0;
    cfg.smoothing_ms = 0.0;

    let mut res = build_resonator(cfg);
    let mut tail_sum = 0.0_f32;
    let mut tail_count = 0_usize;
    for i in 0..4096_usize {
        let x = if i < 256 { 0.5 } else { 0.0 };
        let (l, _) = res.process_stereo_frame(x, x);
        if i >= 2048 {
            tail_sum += l;
            tail_count += 1;
        }
    }
    let dc_mean = abs_f32(tail_sum / (tail_count as f32));
    assert!(dc_mean < 0.02);
}

#[test]
fn test_feedback_soft_saturation_and_divergence_protection() {
    let sr = 48000.0_f32;
    let mut cfg = build_config(sr);
    cfg.topology = CombTopology::Feedback;
    cfg.polarity = FeedbackPolarity::Positive;
    cfg.tuning = TuningMode::DelaySamples(48.0);
    cfg.feedback_gain = 0.985;
    cfg.saturation = SaturationMode::SoftTanh;
    cfg.saturation_drive = 4.0;
    cfg.saturation_ceiling = 1.0;
    cfg.stereo_detune_cents = 0.0;
    cfg.smoothing_ms = 0.0;

    let mut res = build_resonator(cfg);
    let mut max_out = 0.0_f32;
    for i in 0..4096_usize {
        let x = if i == 100 {
            f32::NAN
        } else if i == 101 {
            f32::INFINITY
        } else if i < 512 {
            6.0 * sin_f32(TAU_F32 * 1000.0 * (i as f32) / sr)
        } else {
            0.0
        };
        let (l, r) = res.process_stereo_frame(x, x);
        assert!(l.is_finite() && r.is_finite());
        let peak = max_f32(abs_f32(l), abs_f32(r));
        if peak > max_out {
            max_out = peak;
        }
    }
    assert!(max_out <= 1.05);
}

#[test]
fn test_stereo_micro_detune_widening_and_symmetry() {
    let sr = 48000.0_f32;
    let mut cfg = build_config(sr);
    cfg.topology = CombTopology::Feedback;
    cfg.tuning = TuningMode::FrequencyHz(220.0);
    cfg.feedback_gain = 0.9;
    cfg.stereo_detune_cents = 0.0;
    cfg.smoothing_ms = 0.0;

    let mut sym_res = build_resonator(cfg);
    let mut sym_diff = 0.0_f32;
    for i in 0..1024_usize {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (l, r) = sym_res.process_stereo_frame(x, x);
        sym_diff = max_f32(sym_diff, abs_f32(l - r));
    }
    assert!(sym_diff < 1.0e-6);

    cfg.stereo_detune_cents = 20.0;
    let mut wide_res = build_resonator(cfg);
    let mut side_sq = 0.0_f32;
    let mut mid_sq = 0.0_f32;
    for i in 0..2048_usize {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (l, r) = wide_res.process_stereo_frame(x, x);
        let side = 0.5 * (l - r);
        let mid = 0.5 * (l + r);
        side_sq += side * side;
        mid_sq += mid * mid;
    }
    assert!(side_sq > 0.05);
    assert!(mid_sq > 0.05);
    let telemetry = wide_res.telemetry();
    assert!(telemetry.left_delay_samples > telemetry.right_delay_samples);
}

#[test]
fn test_dual_bidirectional_comb_and_rt60_calibration() {
    let sr = 48000.0_f32;
    let delay = 240.0_f32;
    let rt60_sec = 0.5_f32;
    let fb = match rt60_to_feedback_gain(rt60_sec, delay, sr) {
        Ok(v) => v,
        Err(_) => 0.0,
    };
    assert!(fb > 0.90 && fb < 0.97);

    let mut cfg = build_config(sr);
    cfg.topology = CombTopology::DualBidirectional;
    cfg.tuning = TuningMode::DelaySamples(delay);
    cfg.feedforward_gain = 0.5;
    cfg.feedback_gain = fb;
    cfg.damping_cutoff_hz = 20000.0;
    cfg.dc_blocker_enabled = false;
    cfg.saturation = SaturationMode::Bypass;
    cfg.stereo_detune_cents = 0.0;
    cfg.smoothing_ms = 0.0;

    let mut res = build_resonator(cfg);
    assert!(res.set_rt60_seconds(rt60_sec).is_ok());

    let mut left_in = [0.0_f32; 512];
    let mut right_in = [0.0_f32; 512];
    left_in[0] = 1.0;
    right_in[0] = 1.0;
    let mut left_out = [0.0_f32; 512];
    let mut right_out = [0.0_f32; 512];
    assert!(
        res.process_stereo_block(&left_in, &right_in, &mut left_out, &mut right_out)
            .is_ok()
    );
    assert!(abs_f32(left_out[0] - 1.0) < 1.0e-5);
    let damp_a = exp_f32(-TAU_F32 * 20000.0 / sr);
    let target_tap = fb * (1.0 - damp_a) + 0.5;
    assert!(abs_f32(left_out[240] - target_tap) < 0.01);

    let mag_ff = comb_magnitude_response(
        200.0,
        sr,
        delay,
        0.5,
        fb,
        FeedbackPolarity::Positive,
        CombTopology::DualBidirectional,
    );
    assert!(mag_ff > 10.0);
}

#[test]
fn test_reset_restores_bit_exact_determinism_and_buffer_errors() {
    let sr = 48000.0_f32;
    let mut cfg = build_config(sr);
    cfg.topology = CombTopology::DualBidirectional;
    cfg.stereo_detune_cents = 10.0;
    cfg.stereo_cross_feedback = 0.15;
    cfg.smoothing_ms = 0.0;

    let mut res = build_resonator(cfg);
    let mut in_l = [0.0_f32; 256];
    let mut in_r = [0.0_f32; 256];
    for i in 0..256_usize {
        in_l[i] = sin_f32(TAU_F32 * 330.0 * (i as f32) / sr);
        in_r[i] = cos_f32(TAU_F32 * 330.0 * (i as f32) / sr);
    }

    let mut run1_l = [0.0_f32; 256];
    let mut run1_r = [0.0_f32; 256];
    assert!(
        res.process_stereo_block(&in_l, &in_r, &mut run1_l, &mut run1_r)
            .is_ok()
    );

    res.reset();

    let mut run2_l = [0.0_f32; 256];
    let mut run2_r = [0.0_f32; 256];
    assert!(
        res.process_stereo_block(&in_l, &in_r, &mut run2_l, &mut run2_r)
            .is_ok()
    );

    for i in 0..256_usize {
        assert_eq!(run1_l[i].to_bits(), run2_l[i].to_bits());
        assert_eq!(run1_r[i].to_bits(), run2_r[i].to_bits());
    }

    let mut short_out = [0.0_f32; 128];
    assert_eq!(
        res.process_stereo_block(&in_l, &in_r, &mut short_out, &mut run2_r),
        Err(CombError::InvalidBufferLength)
    );
    assert_eq!(
        res.process_stereo_in_place(&mut run2_l, &mut short_out),
        Err(CombError::InvalidBufferLength)
    );
}

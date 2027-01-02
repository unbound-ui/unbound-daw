use super::*;

fn synth_ar2_resonator(
    out: &mut [f64],
    sample_rate_hz: f64,
    formant_hz: f64,
    pole_radius: f64,
    pitch_hz: f64,
) {
    let omega = TAU * formant_hz / sample_rate_hz;
    let (_, cos_w) = sin_cos_f64(omega);
    let a1 = -2.0 * pole_radius * cos_w;
    let a2 = pole_radius * pole_radius;
    let period = (sample_rate_hz / pitch_hz) as usize;
    let safe_period = if period < 4 { 4 } else { period };

    let mut y1 = 0.0;
    let mut y2 = 0.0;
    let mut i = 0;
    while i < out.len() {
        let exc = if i % safe_period == 0 { 0.8 } else { 0.0 };
        let y = exc - a1 * y1 - a2 * y2;
        out[i] = y;
        y2 = y1;
        y1 = y;
        i += 1;
    }
}

fn synth_dual_formant_vowel(
    out: &mut [f64],
    sample_rate_hz: f64,
    f1_hz: f64,
    f2_hz: f64,
    pitch_hz: f64,
) {
    let r1 = 0.94;
    let r2 = 0.92;
    let (_, c1) = sin_cos_f64(TAU * f1_hz / sample_rate_hz);
    let (_, c2) = sin_cos_f64(TAU * f2_hz / sample_rate_hz);
    let a1_1 = -2.0 * r1 * c1;
    let a2_1 = r1 * r1;
    let a1_2 = -2.0 * r2 * c2;
    let a2_2 = r2 * r2;
    let period = (sample_rate_hz / pitch_hz) as usize;
    let safe_period = if period < 4 { 4 } else { period };

    let mut s1_1 = 0.0;
    let mut s1_2 = 0.0;
    let mut s2_1 = 0.0;
    let mut s2_2 = 0.0;
    let mut i = 0;
    while i < out.len() {
        let phase = (i % safe_period) as f64 / (safe_period as f64);
        let glottal = if phase < 0.08 { 0.9 } else { -0.08 };
        let y1 = glottal - a1_1 * s1_1 - a2_1 * s1_2;
        s1_2 = s1_1;
        s1_1 = y1;
        let y2 = y1 - a1_2 * s2_1 - a2_2 * s2_2;
        s2_2 = s2_1;
        s2_1 = y2;
        out[i] = y2 * 0.05;
        i += 1;
    }
}

fn synth_sawtooth(out: &mut [f64], sample_rate_hz: f64, freq_hz: f64) {
    let mut phase = 0.0;
    let inc = freq_hz / sample_rate_hz;
    let mut i = 0;
    while i < out.len() {
        out[i] = 2.0 * phase - 1.0;
        phase += inc;
        if phase >= 1.0 {
            phase -= 1.0;
        }
        i += 1;
    }
}

#[test]
fn config_validation_rejects_out_of_range_parameters_with_chinese_messages() {
    let base = match LpcVocoderConfig::vocal_preset(48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(bad_sr.validate(), Err(LpcVocoderError::InvalidSampleRate));
    assert!(
        LpcVocoderError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let mut bad_order = base;
    bad_order.lpc_order = 2;
    assert_eq!(bad_order.validate(), Err(LpcVocoderError::InvalidLpcOrder));
    assert!(
        LpcVocoderError::InvalidLpcOrder
            .message_zh()
            .contains("线性预测阶数")
    );

    let mut bad_frame = base;
    bad_frame.frame_size = 1024;
    assert_eq!(bad_frame.validate(), Err(LpcVocoderError::InvalidFrameSize));

    let mut bad_hop = base;
    bad_hop.hop_size = 0;
    assert_eq!(bad_hop.validate(), Err(LpcVocoderError::InvalidHopSize));

    let mut bad_shift = base;
    bad_shift.formant_shift_ratio = 3.0;
    assert_eq!(
        bad_shift.validate(),
        Err(LpcVocoderError::InvalidFormantShift)
    );

    let mut bad_bw = base;
    bad_bw.bandwidth_expansion = 1.05;
    assert_eq!(
        bad_bw.validate(),
        Err(LpcVocoderError::InvalidBandwidthExpansion)
    );

    let mut bad_dry_wet = base;
    bad_dry_wet.dry_wet = f64::NAN;
    assert_eq!(bad_dry_wet.validate(), Err(LpcVocoderError::InvalidDryWet));

    assert_eq!(min_lpc_order(), 4);
    assert_eq!(max_lpc_order(), 32);
    assert_eq!(min_frame_size(), 64);
    assert_eq!(max_frame_size(), 512);
    assert_eq!(max_formant_peaks(), 6);
    assert_eq!(min_sample_rate_hz(), 8_000.0);
    assert_eq!(max_sample_rate_hz(), 192_000.0);
}

#[test]
fn levinson_durbin_and_burg_recover_ar_formant_peak() {
    let sr = 16_000.0;
    let target_hz = 1_200.0;
    let mut raw = [0.0; 512];
    synth_ar2_resonator(&mut raw, sr, target_hz, 0.95, 160.0);

    let mut windowed = [0.0; 256];
    let mut i = 0;
    while i < 256 {
        let w = compute_window_sample(WindowFunction::Hann, i, 256);
        windowed[i] = raw[i + 128] * w;
        i += 1;
    }

    let ld = match solve_levinson_durbin(&windowed, 10, 0.992) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let burg = match solve_burg(&windowed, 10, 0.992) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert!(ld.is_stable());
    assert!(burg.is_stable());

    let ld_peaks = extract_formant_peaks(&ld, sr);
    let burg_peaks = extract_formant_peaks(&burg, sr);
    assert!(ld_peaks.count >= 1);
    assert!(burg_peaks.count >= 1);

    let mut ld_min_err = 10_000.0;
    for p in ld_peaks.active_peaks() {
        let diff = abs_f64(p.frequency_hz - target_hz);
        if diff < ld_min_err {
            ld_min_err = diff;
        }
    }
    let mut burg_min_err = 10_000.0;
    for p in burg_peaks.active_peaks() {
        let diff = abs_f64(p.frequency_hz - target_hz);
        if diff < burg_min_err {
            burg_min_err = diff;
        }
    }
    assert!(ld_min_err < 120.0);
    assert!(burg_min_err < 120.0);
}

#[test]
fn lattice_all_zero_and_all_pole_are_exact_inverses() {
    let order = 8;
    let coeffs = [0.42, -0.35, 0.28, -0.19, 0.14, -0.11, 0.07, -0.05];
    let mut inv = match AllZeroLatticeFilter::new(order) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut synth = match AllPoleLatticeFilter::new(order) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(inv.set_reflection_coeffs(&coeffs, 0.99).is_ok());
    assert!(synth.set_reflection_coeffs(&coeffs, 0.99).is_ok());

    let mut max_err = 0.0;
    let mut i = 0;
    while i < 256 {
        let (s1, _) = sin_cos_f64(0.17 * (i as f64));
        let (_, c2) = sin_cos_f64(0.43 * (i as f64));
        let x = 0.6 * s1 + 0.3 * c2;
        let residual = inv.process_sample(x);
        let reconstructed = synth.process_sample(residual);
        let err = abs_f64(reconstructed - x);
        if err > max_err {
            max_err = err;
        }
        i += 1;
    }
    assert!(max_err < 1.0e-11);
}

#[test]
fn ar_reflection_roundtrip_and_lar_smoothing_preserve_stability() {
    let order = 10;
    let prev = [
        0.85, -0.78, 0.65, -0.52, 0.41, -0.33, 0.22, -0.18, 0.12, -0.09,
    ];
    let targ = [
        -0.82, 0.74, -0.61, 0.49, -0.38, 0.29, -0.21, 0.15, -0.10, 0.06,
    ];

    let ar = match reflection_to_ar(&prev, order, 0.99) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let refl_back = match ar_to_reflection(&ar, order, 0.99) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut i = 0;
    while i < order {
        assert!(abs_f64(refl_back[i] - prev[i]) < 1.0e-9);
        i += 1;
    }

    let mut prev_full = [0.0; MAX_LPC_ORDER];
    let mut targ_full = [0.0; MAX_LPC_ORDER];
    let mut j = 0;
    while j < order {
        prev_full[j] = prev[j];
        targ_full[j] = targ[j];
        j += 1;
    }
    let smoothed = smooth_reflection_via_lar(&prev_full, &targ_full, order, 0.5, 0.99);
    let mut m = 0;
    while m < order {
        assert!(smoothed[m].is_finite());
        assert!(abs_f64(smoothed[m]) < 0.991);
        m += 1;
    }
}

#[test]
fn formant_shift_moves_spectral_peak_in_requested_direction() {
    let sr = 16_000.0;
    let mut raw = [0.0; 512];
    synth_ar2_resonator(&mut raw, sr, 1_000.0, 0.94, 150.0);

    let mut frame = [0.0; 256];
    let mut i = 0;
    while i < 256 {
        frame[i] = raw[i + 128] * compute_window_sample(WindowFunction::Hann, i, 256);
        i += 1;
    }

    let base = match solve_burg(&frame, 10, 0.99) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let shifted_up = match shift_lpc_formants(&base, 1.35, 0.99) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let shifted_down = match shift_lpc_formants(&base, 0.75, 0.99) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert!(shifted_up.is_stable());
    assert!(shifted_down.is_stable());

    let p_base = extract_formant_peaks(&base, sr);
    let p_up = extract_formant_peaks(&shifted_up, sr);
    let p_down = extract_formant_peaks(&shifted_down, sr);
    assert!(p_base.count >= 1);
    assert!(p_up.count >= 1);
    assert!(p_down.count >= 1);

    let f_base = p_base.peaks[0].frequency_hz;
    let f_up = p_up.peaks[0].frequency_hz;
    let f_down = p_down.peaks[0].frequency_hz;
    assert!(f_up > f_base + 120.0);
    assert!(f_down < f_base - 100.0);
}

#[test]
fn bandwidth_expansion_reduces_peak_sharpness() {
    let sr = 16_000.0;
    let mut raw = [0.0; 512];
    synth_ar2_resonator(&mut raw, sr, 1_500.0, 0.97, 140.0);

    let mut frame = [0.0; 256];
    let mut i = 0;
    while i < 256 {
        frame[i] = raw[i + 128] * compute_window_sample(WindowFunction::Hamming, i, 256);
        i += 1;
    }

    let base = match solve_burg(&frame, 8, 0.995) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let widened = match apply_bandwidth_expansion(&base, 0.88, 0.995) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(widened.is_stable());

    let omega = TAU * 1_500.0 / sr;
    let base_peak = base.spectral_envelope_db(omega);
    let wide_peak = widened.spectral_envelope_db(omega);
    assert!(wide_peak < base_peak);
}

#[test]
fn vocoder_end_to_end_shapes_carrier_and_gates_silence() {
    let sr = 16_000.0;
    let mut cfg = match LpcVocoderConfig::vocal_preset(sr) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.lpc_order = 12;
    cfg.frame_size = 256;
    cfg.hop_size = 64;
    cfg.coeff_smoothing = 0.4;

    let mut vocoder = match BurgLevinsonLpcFormantVocoder::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut modulator = [0.0; 1024];
    let mut carrier = [0.0; 1024];
    let mut output = [0.0; 1024];
    synth_dual_formant_vowel(&mut modulator, sr, 700.0, 1_800.0, 130.0);
    synth_sawtooth(&mut carrier, sr, 110.0);

    assert!(
        vocoder
            .process_block(&modulator, &carrier, &mut output)
            .is_ok()
    );

    let mut active_energy = 0.0;
    let mut i = 512;
    while i < 1024 {
        assert!(output[i].is_finite());
        assert!(abs_f64(output[i]) <= cfg.output_limiter_ceiling + 1.0e-6);
        active_energy += output[i] * output[i];
        i += 1;
    }
    assert!(active_energy > 1.0e-3);
    assert!(vocoder.telemetry().frames_analyzed >= 16);
    assert_eq!(vocoder.telemetry().samples_processed, 1024);
    assert!(vocoder.latest_solution().is_stable());

    let silence = [0.0; 1024];
    let mut gated_out = [0.0; 1024];
    assert!(
        vocoder
            .process_block(&silence, &carrier, &mut gated_out)
            .is_ok()
    );
    let mut tail_energy = 0.0;
    let mut j = 768;
    while j < 1024 {
        assert!(gated_out[j].is_finite());
        tail_energy += gated_out[j] * gated_out[j];
        j += 1;
    }
    assert!(tail_energy < 1.0e-6);
}

#[test]
fn vocoder_sanitizes_nan_inf_inputs_and_supports_runtime_reconfig() {
    let mut cfg = match LpcVocoderConfig::vocal_preset(44_100.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.method = LpcEstimationMethod::LevinsonDurbin;
    let mut vocoder = match BurgLevinsonLpcFormantVocoder::new(cfg) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let y1 = vocoder.process_sample(f64::NAN, f64::INFINITY);
    let y2 = vocoder.process_sample(f64::NEG_INFINITY, f64::NAN);
    assert!(y1.is_finite());
    assert!(y2.is_finite());

    let mut next_cfg = cfg;
    next_cfg.method = LpcEstimationMethod::Burg;
    next_cfg.lpc_order = 20;
    next_cfg.formant_shift_ratio = 1.2;
    next_cfg.window = WindowFunction::Blackman;
    assert!(vocoder.update_config(next_cfg).is_ok());
    assert_eq!(vocoder.config().lpc_order, 20);
    assert_eq!(vocoder.telemetry().active_order, 20);

    let short_mod = [0.1; 16];
    let short_car = [0.2; 15];
    let mut short_out = [0.0; 16];
    assert_eq!(
        vocoder.process_block(&short_mod, &short_car, &mut short_out),
        Err(LpcVocoderError::BufferLengthMismatch)
    );

    vocoder.reset();
    assert_eq!(vocoder.telemetry().samples_processed, 0);
    assert_eq!(vocoder.telemetry().frames_analyzed, 0);
}

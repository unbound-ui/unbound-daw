use super::*;

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0f64;
    for s in samples {
        let v = *s as f64;
        sum += v * v;
    }
    sqrt_f64(sum / samples.len() as f64) as f32
}

fn fill_sine(buf: &mut [f32], freq_hz: f32, sample_rate: f32, amp: f32) {
    let step = TAU_F64 * freq_hz as f64 / sample_rate as f64;
    for (i, slot) in buf.iter_mut().enumerate() {
        *slot = (sin_f64(i as f64 * step) * amp as f64) as f32;
    }
}

fn base_clean_params(sample_rate: f32) -> TapeFlangerParams {
    TapeFlangerParams {
        sample_rate,
        speed: TapeSpeedIps::Ips30,
        formulation: TapeFormulation::CleanMaster,
        polarity: FlangerPolarity::InvertedZeroCancel,
        sweep_mode: FlangerSweepMode::ManualThumb,
        interpolation: InterpolationMode::Lagrange4,
        manual_lag_ms: 0.0,
        max_lag_ms: 10.0,
        lfo_rate_hz: 0.25,
        lfo_depth: 0.0,
        stereo_offset: 0.0,
        feedback: 0.0,
        cross_feedback: 0.0,
        mix: 0.5,
        zero_crossing_gain: 1.0,
        wow_depth: 0.0,
        wow_rate_hz: 0.4,
        flutter_depth: 0.0,
        flutter_rate_hz: 7.5,
        drift_amount: 0.0,
        capstan_pressure: 0.5,
        reel_inertia: 0.5,
        manual_drag: 0.0,
        saturation_drive_db: 0.0,
        bias_amount: 0.0,
        head_bump_freq_hz: 118.0,
        head_bump_gain_db: 0.0,
        damping_freq_hz: 18000.0,
        high_pass_freq_hz: 20.0,
        output_gain_db: 0.0,
        bypass: false,
    }
}

#[test]
fn pure_math_primitives_accuracy() {
    assert!(abs_f64(sqrt_f64(9.0) - 3.0) < 1.0e-10);
    assert!(abs_f64(sqrt_f64(2.0) - core::f64::consts::SQRT_2) < 1.0e-10);
    assert_eq!(sqrt_f64(-4.0), 0.0);
    assert!(abs_f64(sin_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(sin_f64(PI_F64 * 0.5) - 1.0) < 1.0e-10);
    assert!(abs_f64(cos_f64(0.0) - 1.0) < 1.0e-10);
    assert!(abs_f64(cos_f64(PI_F64) + 1.0) < 1.0e-10);
    assert!(abs_f64(exp_f64(0.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(ln_f64(exp_f64(1.5)) - 1.5) < 1.0e-7);
    assert!(abs_f64(log10_f64(1000.0) - 3.0) < 1.0e-7);
    assert!(abs_f64(pow10_f64(1.0) - 10.0) < 1.0e-7);
    assert!(abs_f64(tanh_f64(0.0)) < 1.0e-12);
    assert!(abs_f64(tanh_f64(12.0) - 1.0) < 1.0e-12);
    assert!(abs_f64(tanh_f64(-12.0) + 1.0) < 1.0e-12);
    assert!(abs_f32(db_to_linear_f32(0.0) - 1.0) < 1.0e-6);
    assert!(abs_f32(db_to_linear_f32(-6.0206) - 0.5) < 1.0e-3);
    assert!(abs_f32(linear_to_db_f32(0.5) + 6.0206) < 1.0e-2);
    assert_eq!(sanitize_f32(f32::NAN), 0.0);
    assert_eq!(sanitize_f32(f32::INFINITY), 0.0);
    assert_eq!(sanitize_f32(1.0e-30), 0.0);
}

#[test]
fn lagrange_and_hermite_interpolation_reproduce_line() {
    let ym1 = 1.0f32;
    let y0 = 2.0f32;
    let y1 = 3.0f32;
    let y2 = 4.0f32;
    for step in 0..=8 {
        let frac = step as f32 * 0.125;
        let expected = 2.0 + frac;
        let lag = lagrange4_interp_f32(ym1, y0, y1, y2, frac);
        let her = hermite4_interp_f32(ym1, y0, y1, y2, frac);
        assert!(abs_f32(lag - expected) < 1.0e-5);
        assert!(abs_f32(her - expected) < 1.0e-5);
    }
}

#[test]
fn presets_are_valid_and_error_messages_chinese() {
    let presets = [
        TapeFlangerPreset::AbbeyZeroCancel,
        TapeFlangerPreset::ClassicJetSweep,
        TapeFlangerPreset::ThickStereoDoubler,
        TapeFlangerPreset::VintageReelDrift,
        TapeFlangerPreset::MasteringSubtleWidth,
    ];
    for preset in presets {
        let params = TapeFlangerParams::from_preset(preset, 48000.0);
        assert!(params.validate().is_ok());
        let engine = TapeFlangerEngine::from_preset(preset, 48000.0);
        assert!(engine.is_ok());
    }

    let errors = [
        TapeFlangerError::InvalidSampleRate,
        TapeFlangerError::InvalidManualLagMs,
        TapeFlangerError::InvalidMaxLagMs,
        TapeFlangerError::InvalidFeedback,
        TapeFlangerError::InvalidMix,
        TapeFlangerError::InvalidWowDepth,
        TapeFlangerError::InvalidFlutterDepth,
        TapeFlangerError::InvalidWowRate,
        TapeFlangerError::InvalidFlutterRate,
        TapeFlangerError::InvalidDriftAmount,
        TapeFlangerError::InvalidStereoOffset,
        TapeFlangerError::InvalidSaturationDrive,
        TapeFlangerError::InvalidBiasAmount,
        TapeFlangerError::InvalidHeadBumpFreq,
        TapeFlangerError::InvalidHeadBumpGain,
        TapeFlangerError::InvalidZeroCrossingGain,
        TapeFlangerError::InvalidDampingFreq,
        TapeFlangerError::InvalidHighPassFreq,
        TapeFlangerError::InvalidCapstanPressure,
        TapeFlangerError::InvalidReelInertia,
        TapeFlangerError::InvalidManualDrag,
        TapeFlangerError::InvalidLfoDepth,
        TapeFlangerError::InvalidLfoRate,
        TapeFlangerError::InvalidOutputGain,
        TapeFlangerError::BufferLengthMismatch,
        TapeFlangerError::NonFiniteInput,
    ];
    for err in errors {
        let msg = format!("{err}");
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn validation_rejects_out_of_range_parameters() {
    let mut p = base_clean_params(48000.0);
    p.sample_rate = 1000.0;
    assert_eq!(p.validate(), Err(TapeFlangerError::InvalidSampleRate));

    p = base_clean_params(48000.0);
    p.manual_lag_ms = 30.0;
    assert_eq!(p.validate(), Err(TapeFlangerError::InvalidManualLagMs));

    p = base_clean_params(48000.0);
    p.max_lag_ms = 0.2;
    assert_eq!(p.validate(), Err(TapeFlangerError::InvalidMaxLagMs));

    p = base_clean_params(48000.0);
    p.feedback = 1.05;
    assert_eq!(p.validate(), Err(TapeFlangerError::InvalidFeedback));

    p = base_clean_params(48000.0);
    p.cross_feedback = -1.02;
    assert_eq!(p.validate(), Err(TapeFlangerError::InvalidFeedback));

    p = base_clean_params(48000.0);
    p.mix = 1.2;
    assert_eq!(p.validate(), Err(TapeFlangerError::InvalidMix));

    p = base_clean_params(48000.0);
    p.wow_depth = -0.1;
    assert_eq!(p.validate(), Err(TapeFlangerError::InvalidWowDepth));

    p = base_clean_params(48000.0);
    p.flutter_depth = 1.1;
    assert_eq!(p.validate(), Err(TapeFlangerError::InvalidFlutterDepth));

    p = base_clean_params(48000.0);
    p.wow_rate_hz = 5.0;
    assert_eq!(p.validate(), Err(TapeFlangerError::InvalidWowRate));

    p = base_clean_params(48000.0);
    p.flutter_rate_hz = 1.0;
    assert_eq!(p.validate(), Err(TapeFlangerError::InvalidFlutterRate));

    p = base_clean_params(48000.0);
    p.drift_amount = f32::NAN;
    assert_eq!(p.validate(), Err(TapeFlangerError::InvalidDriftAmount));

    p = base_clean_params(48000.0);
    p.zero_crossing_gain = 0.2;
    assert_eq!(p.validate(), Err(TapeFlangerError::InvalidZeroCrossingGain));

    p = base_clean_params(48000.0);
    p.reel_inertia = 0.01;
    assert_eq!(p.validate(), Err(TapeFlangerError::InvalidReelInertia));

    p = base_clean_params(48000.0);
    p.output_gain_db = 40.0;
    assert_eq!(p.validate(), Err(TapeFlangerError::InvalidOutputGain));
}

#[test]
fn through_zero_inverted_mode_cancels_signal() {
    let sr = 48000.0;
    let params = base_clean_params(sr);
    let Ok(mut engine) = TapeFlangerEngine::new(params) else {
        return;
    };
    let mut in_l = [0.0f32; 2048];
    let mut in_r = [0.0f32; 2048];
    let mut out_l = [0.0f32; 2048];
    let mut out_r = [0.0f32; 2048];
    fill_sine(&mut in_l, 440.0, sr, 0.7);
    fill_sine(&mut in_r, 660.0, sr, 0.7);

    let res = engine.process_block(&in_l, &in_r, &mut out_l, &mut out_r);
    assert!(res.is_ok());

    let tail_l = &out_l[512..];
    let tail_r = &out_r[512..];
    assert!(rms(tail_l) < 1.0e-5);
    assert!(rms(tail_r) < 1.0e-5);

    let telem = engine.telemetry();
    assert!(telem.zero_crossing_proximity > 0.99);
    assert!(telem.null_depth_db < -80.0);
}

#[test]
fn in_phase_zero_lag_preserves_signal_energy() {
    let sr = 48000.0;
    let mut params = base_clean_params(sr);
    params.polarity = FlangerPolarity::InPhase;
    let Ok(mut engine) = TapeFlangerEngine::new(params) else {
        return;
    };
    let mut in_l = [0.0f32; 2048];
    let mut in_r = [0.0f32; 2048];
    let mut out_l = [0.0f32; 2048];
    let mut out_r = [0.0f32; 2048];
    fill_sine(&mut in_l, 440.0, sr, 0.5);
    fill_sine(&mut in_r, 440.0, sr, 0.5);

    assert!(
        engine
            .process_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );
    let in_rms = rms(&in_l[512..]);
    let out_rms = rms(&out_l[512..]);
    assert!(abs_f32(out_rms - in_rms) < 0.08);
}

#[test]
fn nonzero_lag_creates_comb_notch_contrast() {
    let sr = 48000.0;
    let mut params = base_clean_params(sr);
    params.manual_lag_ms = 1.0;
    params.polarity = FlangerPolarity::InvertedZeroCancel;
    let Ok(engine) = TapeFlangerEngine::new(params) else {
        return;
    };
    let notch = TapeFlangerEngine::estimate_comb_notch_hz(1.0);
    assert!(abs_f32(notch - 500.0) < 1.0);

    let resp_zero = engine.static_response_snapshot(1.0, 1000.0);
    let resp_half = engine.static_response_snapshot(1.0, 500.0);
    assert!(resp_zero < 0.01);
    assert!(resp_half > 0.99);
}

#[test]
fn capstan_wow_flutter_and_pressure_damping_work() {
    let sr = 48000.0;
    let mut low_pressure = base_clean_params(sr);
    low_pressure.wow_depth = 0.7;
    low_pressure.flutter_depth = 0.6;
    low_pressure.drift_amount = 0.4;
    low_pressure.capstan_pressure = 0.05;

    let mut high_pressure = low_pressure;
    high_pressure.capstan_pressure = 0.95;

    let Ok(mut eng_lo) = TapeFlangerEngine::new(low_pressure) else {
        return;
    };
    let Ok(mut eng_hi) = TapeFlangerEngine::new(high_pressure) else {
        return;
    };

    let mut max_wf_lo = 0.0f32;
    let mut max_wf_hi = 0.0f32;
    for _ in 0..4800 {
        let _ = eng_lo.process_frame(0.25, 0.25);
        let _ = eng_hi.process_frame(0.25, 0.25);
        let wf_lo = abs_f32(eng_lo.telemetry().wow_flutter_ms);
        let wf_hi = abs_f32(eng_hi.telemetry().wow_flutter_ms);
        if wf_lo > max_wf_lo {
            max_wf_lo = wf_lo;
        }
        if wf_hi > max_wf_hi {
            max_wf_hi = wf_hi;
        }
    }
    assert!(max_wf_lo > 0.2);
    assert!(max_wf_hi < max_wf_lo);
}

#[test]
fn manual_thumb_drag_shifts_lag_with_inertia() {
    let sr = 48000.0;
    let mut params = base_clean_params(sr);
    params.manual_drag = 0.65;
    params.reel_inertia = 0.4;
    let Ok(mut engine) = TapeFlangerEngine::new(params) else {
        return;
    };

    let _ = engine.process_frame(0.1, 0.1);
    let early_lag = engine.telemetry().lag_left_ms;
    for _ in 0..24000 {
        let _ = engine.process_frame(0.1, 0.1);
    }
    let settled_lag = engine.telemetry().lag_left_ms;
    assert!(settled_lag > early_lag);
    assert!(settled_lag > 4.0);
}

#[test]
fn high_feedback_stays_bounded_and_finite() {
    let sr = 48000.0;
    let mut params = base_clean_params(sr);
    params.polarity = FlangerPolarity::InPhase;
    params.manual_lag_ms = 2.2;
    params.feedback = 0.96;
    params.cross_feedback = 0.45;
    params.saturation_drive_db = 8.0;
    let Ok(mut engine) = TapeFlangerEngine::new(params) else {
        return;
    };

    let mut peak = 0.0f32;
    for i in 0..16384 {
        let impulse = if i == 0 { 1.0 } else { 0.0 };
        let (l, r) = engine.process_frame(impulse, impulse * 0.5);
        assert!(l.is_finite());
        assert!(r.is_finite());
        let p = abs_f32(l).max(abs_f32(r));
        if p > peak {
            peak = p;
        }
    }
    assert!(peak < 6.0);
    assert!(engine.telemetry().feedback_energy_db > -120.0);
}

#[test]
fn bypass_passes_input_through_untouched() {
    let sr = 48000.0;
    let mut params = base_clean_params(sr);
    params.bypass = true;
    params.output_gain_db = -18.0;
    let Ok(mut engine) = TapeFlangerEngine::new(params) else {
        return;
    };

    let (l, r) = engine.process_frame(0.37, -0.52);
    assert!(abs_f32(l - 0.37) < 1.0e-7);
    assert!(abs_f32(r + 0.52) < 1.0e-7);
    assert!(engine.telemetry().bypassed);
}

#[test]
fn block_and_interleaved_interfaces_match_and_validate() {
    let sr = 48000.0;
    let params = TapeFlangerParams::from_preset(TapeFlangerPreset::ClassicJetSweep, sr);
    let Ok(mut eng_a) = TapeFlangerEngine::new(params) else {
        return;
    };
    let Ok(mut eng_b) = TapeFlangerEngine::new(params) else {
        return;
    };

    let mut in_l = [0.0f32; 128];
    let mut in_r = [0.0f32; 128];
    fill_sine(&mut in_l, 330.0, sr, 0.4);
    fill_sine(&mut in_r, 550.0, sr, 0.4);

    let mut out_l = [0.0f32; 128];
    let mut out_r = [0.0f32; 128];
    assert!(
        eng_a
            .process_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );

    let mut inter_in = [0.0f32; 256];
    let mut inter_out = [0.0f32; 256];
    for i in 0..128 {
        inter_in[i * 2] = in_l[i];
        inter_in[i * 2 + 1] = in_r[i];
    }
    assert!(eng_b.process_interleaved(&inter_in, &mut inter_out).is_ok());

    for i in 0..128 {
        assert!(abs_f32(out_l[i] - inter_out[i * 2]) < 1.0e-6);
        assert!(abs_f32(out_r[i] - inter_out[i * 2 + 1]) < 1.0e-6);
    }

    let short = [0.0f32; 64];
    let mut bad_out = [0.0f32; 64];
    assert_eq!(
        eng_a.process_block(&in_l, &short, &mut bad_out, &mut out_r),
        Err(TapeFlangerError::BufferLengthMismatch)
    );

    in_l[10] = f32::NAN;
    assert_eq!(
        eng_a.process_block(&in_l, &in_r, &mut out_l, &mut out_r),
        Err(TapeFlangerError::NonFiniteInput)
    );
}

#[test]
fn mid_side_inverted_mode_cancels_mid_and_keeps_side() {
    let sr = 48000.0;
    let mut params = base_clean_params(sr);
    params.polarity = FlangerPolarity::MidSideInverted;
    let Ok(mut engine) = TapeFlangerEngine::new(params) else {
        return;
    };

    let mut in_l = [0.0f32; 1536];
    let mut in_r = [0.0f32; 1536];
    let mut out_l = [0.0f32; 1536];
    let mut out_r = [0.0f32; 1536];
    fill_sine(&mut in_l, 440.0, sr, 0.5);
    for i in 0..1536 {
        in_r[i] = -in_l[i];
    }
    assert!(
        engine
            .process_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );
    let out_rms_l = rms(&out_l[512..]);
    assert!(out_rms_l > 0.25);

    engine.reset();
    fill_sine(&mut in_r, 440.0, sr, 0.5);
    assert!(
        engine
            .process_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );
    assert!(rms(&out_l[512..]) < 1.0e-5);
}

#[test]
fn envelope_follower_and_dual_reel_modes_modulate_lag() {
    let sr = 48000.0;
    let mut params = base_clean_params(sr);
    params.sweep_mode = FlangerSweepMode::EnvelopeFollower;
    params.lfo_depth = 0.8;
    let Ok(mut eng_env) = TapeFlangerEngine::new(params) else {
        return;
    };
    for _ in 0..1200 {
        let _ = eng_env.process_frame(0.9, 0.9);
    }
    let high_env_lag = eng_env.telemetry().lag_left_ms;

    let mut params_rand = base_clean_params(sr);
    params_rand.sweep_mode = FlangerSweepMode::DualReelRandom;
    params_rand.wow_depth = 0.5;
    params_rand.drift_amount = 0.6;
    let Ok(mut eng_rand) = TapeFlangerEngine::new(params_rand) else {
        return;
    };
    for _ in 0..2000 {
        let _ = eng_rand.process_frame(0.3, 0.3);
    }
    let hist = eng_rand.lag_history();
    let mut non_zero = false;
    for v in hist {
        if abs_f32(v) > 0.01 {
            non_zero = true;
        }
    }
    assert!(high_env_lag > 0.5);
    assert!(non_zero);
}

#[test]
fn reset_clears_state_and_history() {
    let sr = 48000.0;
    let Ok(mut engine) = TapeFlangerEngine::from_preset(TapeFlangerPreset::VintageReelDrift, sr)
    else {
        return;
    };
    for _ in 0..1024 {
        let _ = engine.process_frame(0.8, -0.6);
    }
    engine.reset();
    let telem = engine.telemetry();
    assert_eq!(telem.lag_left_ms, 0.0);
    assert_eq!(telem.lag_right_ms, 0.0);
    assert_eq!(telem.velocity_ratio, 1.0);
    for v in engine.lag_history() {
        assert_eq!(v, 0.0);
    }
}

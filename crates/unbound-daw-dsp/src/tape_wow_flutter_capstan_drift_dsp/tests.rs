use super::{
    CapstanDriftConfig, FlutterModulatorConfig, InterpolationMode, StereoOffsetConfig,
    TapeSpeedProfile, TapeWowFlutterCapstanDriftDsp, TapeWowFlutterConfig, TapeWowFlutterError,
    WowModulatorConfig, abs_f32, cubic_hermite_interp, cubic_lagrange_interp, db_to_linear,
    exp_f32, ln_f32, sin_turns_f32, speed_ratio_to_cents, sqrt_f32,
};

#[test]
fn test_core_math_helpers_accuracy() {
    assert!(abs_f32(sin_turns_f32(0.0)) < 1.0e-6);
    assert!(abs_f32(sin_turns_f32(0.25) - 1.0) < 1.0e-5);
    assert!(abs_f32(sin_turns_f32(0.5)) < 1.0e-5);
    assert!(abs_f32(sin_turns_f32(0.75) + 1.0) < 1.0e-5);
    assert!(abs_f32(sin_turns_f32(-0.25) + 1.0) < 1.0e-5);

    assert!(abs_f32(sqrt_f32(4.0) - 2.0) < 1.0e-5);
    assert!(abs_f32(sqrt_f32(2.0) - 1.414_213_5) < 1.0e-5);
    assert_eq!(sqrt_f32(-1.0), 0.0);

    assert!(abs_f32(exp_f32(0.0) - 1.0) < 1.0e-5);
    assert!(abs_f32(exp_f32(1.0) - 2.718_281_7) < 1.0e-4);
    assert!(abs_f32(ln_f32(exp_f32(1.5)) - 1.5) < 1.0e-4);
    assert!(abs_f32(db_to_linear(0.0) - 1.0) < 1.0e-5);
    assert!(abs_f32(db_to_linear(-6.020_6) - 0.5) < 1.0e-3);
    assert!(abs_f32(speed_ratio_to_cents(2.0) - 1200.0) < 0.2);
}

#[test]
fn test_config_validation_and_chinese_errors() {
    let mut cfg = TapeWowFlutterConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 1000.0;
    let err = cfg.validate().err();
    assert_eq!(err, Some(TapeWowFlutterError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.message().contains("采样率"));
    }

    let mut cfg2 = TapeWowFlutterConfig::default();
    cfg2.wow.rate_hz = 0.1;
    assert_eq!(cfg2.validate(), Err(TapeWowFlutterError::InvalidWowRate));

    let mut cfg3 = TapeWowFlutterConfig::default();
    cfg3.flutter.rate_hz = 40.0;
    assert_eq!(
        cfg3.validate(),
        Err(TapeWowFlutterError::InvalidFlutterRate)
    );

    let mut cfg4 = TapeWowFlutterConfig::default();
    cfg4.capstan_drift.rate_hz = 5.0;
    assert_eq!(cfg4.validate(), Err(TapeWowFlutterError::InvalidDriftRate));

    let mut cfg5 = TapeWowFlutterConfig::default();
    cfg5.stereo.azimuth_offset_us = 400.0;
    assert_eq!(
        cfg5.validate(),
        Err(TapeWowFlutterError::InvalidAzimuthOffset)
    );

    let mut cfg6 = TapeWowFlutterConfig::default();
    cfg6.wet_mix = f32::NAN;
    assert_eq!(
        cfg6.validate(),
        Err(TapeWowFlutterError::NonFiniteParameter)
    );

    let mut cfg7 = TapeWowFlutterConfig::from_profile(TapeSpeedProfile::Cassette1875Ips, 192_000.0);
    cfg7.base_delay_ms = 12.0;
    cfg7.wow.depth_ms = 8.0;
    cfg7.capstan_drift.depth_ms = 6.0;
    assert_eq!(
        cfg7.validate(),
        Err(TapeWowFlutterError::DelayExceedsBufferCapacity)
    );
}

#[test]
fn test_cubic_hermite_and_lagrange_interpolation_accuracy() {
    let f = |x: f32| 0.35 * x * x - 0.8 * x + 0.25;
    let y_m1 = f(-1.0);
    let y0 = f(0.0);
    let y1 = f(1.0);
    let y2 = f(2.0);

    let frac = 0.37;
    let exact = f(frac);
    let herm = cubic_hermite_interp(y_m1, y0, y1, y2, frac);
    let lagr = cubic_lagrange_interp(y_m1, y0, y1, y2, frac);

    assert!(abs_f32(herm - exact) < 1.0e-5);
    assert!(abs_f32(lagr - exact) < 1.0e-5);

    let c0_h = cubic_hermite_interp(y_m1, y0, y1, y2, 0.0);
    let c1_h = cubic_hermite_interp(y_m1, y0, y1, y2, 1.0);
    let c0_l = cubic_lagrange_interp(y_m1, y0, y1, y2, 0.0);
    let c1_l = cubic_lagrange_interp(y_m1, y0, y1, y2, 1.0);
    assert!(abs_f32(c0_h - y0) < 1.0e-6);
    assert!(abs_f32(c1_h - y1) < 1.0e-6);
    assert!(abs_f32(c0_l - y0) < 1.0e-6);
    assert!(abs_f32(c1_l - y1) < 1.0e-6);
}

#[test]
fn test_deterministic_reset_bit_exact_reproducibility() {
    let cfg = TapeWowFlutterConfig::from_profile(TapeSpeedProfile::AgedReel75Ips, 48_000.0);
    let Ok(mut dsp) = TapeWowFlutterCapstanDriftDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let mut pass_a_l = [0.0f32; 256];
    let mut pass_a_r = [0.0f32; 256];
    let mut idx = 0;
    while idx < 256 {
        let phase = (idx as f32) * 0.013;
        let x = sin_turns_f32(phase) * 0.6;
        let (l, r) = dsp.process_stereo_sample(x, -x * 0.8);
        pass_a_l[idx] = l;
        pass_a_r[idx] = r;
        idx += 1;
    }
    let snap_a = dsp.telemetry();

    dsp.reset();
    let mut pass_b_l = [0.0f32; 256];
    let mut pass_b_r = [0.0f32; 256];
    idx = 0;
    while idx < 256 {
        let phase = (idx as f32) * 0.013;
        let x = sin_turns_f32(phase) * 0.6;
        let (l, r) = dsp.process_stereo_sample(x, -x * 0.8);
        pass_b_l[idx] = l;
        pass_b_r[idx] = r;
        idx += 1;
    }
    let snap_b = dsp.telemetry();

    idx = 0;
    while idx < 256 {
        assert_eq!(pass_a_l[idx].to_bits(), pass_b_l[idx].to_bits());
        assert_eq!(pass_a_r[idx].to_bits(), pass_b_r[idx].to_bits());
        idx += 1;
    }
    assert_eq!(snap_a.processed_frames, 256);
    assert_eq!(snap_a.processed_frames, snap_b.processed_frames);
    assert_eq!(
        snap_a.total_delay_left_samples.to_bits(),
        snap_b.total_delay_left_samples.to_bits()
    );
}

#[test]
fn test_wow_modulation_produces_low_frequency_delay_excursion() {
    let mut cfg = TapeWowFlutterConfig::default();
    cfg.base_delay_ms = 5.0;
    cfg.wow = WowModulatorConfig {
        rate_hz: 1.0,
        depth_ms: 2.0,
        asymmetry: 0.0,
    };
    cfg.flutter.depth_ms = 0.0;
    cfg.capstan_drift.depth_ms = 0.0;
    cfg.stereo.azimuth_offset_us = 0.0;
    cfg.stereo.phase_offset_deg = 0.0;

    let Ok(mut dsp) = TapeWowFlutterCapstanDriftDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let mut min_wow = 100.0f32;
    let mut max_wow = -100.0f32;
    let mut idx = 0;
    while idx < 48_000 {
        let _ = dsp.process_stereo_sample(0.0, 0.0);
        let snap = dsp.telemetry();
        if snap.wow_left_ms < min_wow {
            min_wow = snap.wow_left_ms;
        }
        if snap.wow_left_ms > max_wow {
            max_wow = snap.wow_left_ms;
        }
        idx += 1;
    }

    assert!(max_wow > 1.95 && max_wow <= 2.01);
    assert!(min_wow < -1.95 && min_wow >= -2.01);
}

#[test]
fn test_flutter_modulation_produces_mid_frequency_oscillation() {
    let mut cfg = TapeWowFlutterConfig::default();
    cfg.wow.depth_ms = 0.0;
    cfg.capstan_drift.depth_ms = 0.0;
    cfg.flutter = FlutterModulatorConfig {
        rate_hz: 15.0,
        depth_ms: 0.8,
        harmonic_mix: 0.4,
    };
    cfg.stereo.azimuth_offset_us = 0.0;
    cfg.stereo.phase_offset_deg = 0.0;

    let Ok(mut dsp) = TapeWowFlutterCapstanDriftDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let mut zero_crossings = 0u32;
    let mut prev = 0.0f32;
    let mut peak = 0.0f32;
    let mut idx = 0;
    while idx < 16_000 {
        let _ = dsp.process_stereo_sample(0.0, 0.0);
        let val = dsp.telemetry().flutter_left_ms;
        if abs_f32(val) > peak {
            peak = abs_f32(val);
        }
        if idx > 0 && ((prev < 0.0 && val >= 0.0) || (prev >= 0.0 && val < 0.0)) {
            zero_crossings += 1;
        }
        prev = val;
        idx += 1;
    }

    assert!(peak > 0.55 && peak <= 0.85);
    assert!(zero_crossings >= 8 && zero_crossings <= 24);
}

#[test]
fn test_capstan_drift_stochastic_smooth_and_seed_sensitive() {
    let mut cfg_a = TapeWowFlutterConfig::default();
    cfg_a.wow.depth_ms = 0.0;
    cfg_a.flutter.depth_ms = 0.0;
    cfg_a.capstan_drift = CapstanDriftConfig {
        rate_hz: 0.6,
        depth_ms: 1.5,
        seed: 0x1111_2222_3333_4444,
    };
    cfg_a.stereo.azimuth_offset_us = 0.0;

    let mut cfg_b = cfg_a;
    cfg_b.capstan_drift.seed = 0x9999_8888_7777_6666;

    let Ok(mut dsp_a) = TapeWowFlutterCapstanDriftDsp::new(cfg_a) else {
        assert!(false);
        return;
    };
    let Ok(mut dsp_b) = TapeWowFlutterCapstanDriftDsp::new(cfg_b) else {
        assert!(false);
        return;
    };

    let mut max_step_a = 0.0f32;
    let mut prev_a = 0.0f32;
    let mut diff_acc = 0.0f32;
    let mut max_abs_a = 0.0f32;
    let mut idx = 0;
    while idx < 12_000 {
        let _ = dsp_a.process_stereo_sample(0.0, 0.0);
        let _ = dsp_b.process_stereo_sample(0.0, 0.0);
        let da = dsp_a.telemetry().drift_left_ms;
        let db = dsp_b.telemetry().drift_left_ms;
        if idx > 0 {
            let step = abs_f32(da - prev_a);
            if step > max_step_a {
                max_step_a = step;
            }
        }
        prev_a = da;
        if abs_f32(da) > max_abs_a {
            max_abs_a = abs_f32(da);
        }
        diff_acc += abs_f32(da - db);
        idx += 1;
    }

    assert!(max_abs_a > 0.01 && max_abs_a <= 1.55);
    assert!(max_step_a < 0.01);
    assert!(diff_acc > 1.0);
}

#[test]
fn test_stereo_azimuth_and_phase_offset_create_channel_separation() {
    let mut cfg = TapeWowFlutterConfig::default();
    cfg.base_delay_ms = 5.0;
    cfg.wow = WowModulatorConfig {
        rate_hz: 1.5,
        depth_ms: 1.2,
        asymmetry: 0.0,
    };
    cfg.flutter.depth_ms = 0.0;
    cfg.capstan_drift.depth_ms = 0.0;
    cfg.stereo = StereoOffsetConfig {
        phase_offset_deg: 90.0,
        azimuth_offset_us: 120.0,
        drift_correlation: 1.0,
    };

    let Ok(mut dsp) = TapeWowFlutterCapstanDriftDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let mut max_delay_diff = 0.0f32;
    let mut idx = 0;
    while idx < 8_000 {
        let _ = dsp.process_stereo_sample(0.25, 0.25);
        let snap = dsp.telemetry();
        let diff = abs_f32(snap.total_delay_right_samples - snap.total_delay_left_samples);
        if diff > max_delay_diff {
            max_delay_diff = diff;
        }
        idx += 1;
    }

    assert!(max_delay_diff > 40.0);
}

#[test]
fn test_parameter_smoothing_and_delay_slew_limit_prevent_discontinuity() {
    let mut cfg = TapeWowFlutterConfig::default();
    cfg.base_delay_ms = 4.0;
    cfg.wow.depth_ms = 0.0;
    cfg.flutter.depth_ms = 0.0;
    cfg.capstan_drift.depth_ms = 0.0;
    cfg.smoothing_ms = 2.0;
    cfg.delay_slew_limit = 0.01;
    cfg.audio_slew_enabled = false;

    let Ok(mut dsp) = TapeWowFlutterCapstanDriftDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let mut idx = 0;
    while idx < 512 {
        let _ = dsp.process_stereo_sample(0.4, 0.4);
        idx += 1;
    }

    let mut jumped = cfg;
    jumped.base_delay_ms = 10.0;
    assert!(dsp.set_config(jumped).is_ok());

    let mut prev_delay = dsp.telemetry().total_delay_left_samples;
    let mut max_delta = 0.0f32;
    idx = 0;
    while idx < 256 {
        let _ = dsp.process_stereo_sample(0.4, 0.4);
        let cur_delay = dsp.telemetry().total_delay_left_samples;
        let delta = abs_f32(cur_delay - prev_delay);
        if delta > max_delta {
            max_delta = delta;
        }
        prev_delay = cur_delay;
        idx += 1;
    }

    assert!(max_delta <= 0.010_5);
    assert!(dsp.telemetry().delay_slew_clamped_samples > 0);
}

#[test]
fn test_audio_slew_limiter_caps_impulse_transient() {
    let mut cfg = TapeWowFlutterConfig::default();
    cfg.base_delay_ms = 2.0;
    cfg.wow.depth_ms = 0.0;
    cfg.flutter.depth_ms = 0.0;
    cfg.capstan_drift.depth_ms = 0.0;
    cfg.stereo.azimuth_offset_us = 0.0;
    cfg.audio_slew_enabled = true;
    cfg.audio_slew_limit = 0.15;

    let Ok(mut dsp) = TapeWowFlutterCapstanDriftDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let mut prev_out = 0.0f32;
    let mut max_jump = 0.0f32;
    let mut idx = 0;
    while idx < 300 {
        let sample = if idx >= 120 { 1.0 } else { 0.0 };
        let (out_l, _) = dsp.process_stereo_sample(sample, sample);
        if idx > 0 {
            let jump = abs_f32(out_l - prev_out);
            if jump > max_jump {
                max_jump = jump;
            }
        }
        prev_out = out_l;
        idx += 1;
    }

    assert!(max_jump <= 0.151);
    assert!(dsp.telemetry().audio_slew_clamped_samples > 0);
}

#[test]
fn test_bypass_crossfade_and_block_processing_consistency() {
    let mut cfg = TapeWowFlutterConfig::from_profile(TapeSpeedProfile::Studio15Ips, 48_000.0);
    cfg.bypass = true;
    cfg.smoothing_ms = 1.0;

    let Ok(mut dsp) = TapeWowFlutterCapstanDriftDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let in_l = [0.25f32; 64];
    let in_r = [-0.5f32; 64];
    let mut out_l = [0.0f32; 64];
    let mut out_r = [0.0f32; 64];

    assert!(
        dsp.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );
    assert!(abs_f32(out_l[63] - 0.25) < 1.0e-5);
    assert!(abs_f32(out_r[63] + 0.5) < 1.0e-5);

    let mut short_out = [0.0f32; 32];
    assert_eq!(
        dsp.process_stereo_block(&in_l, &in_r, &mut short_out, &mut out_r),
        Err(TapeWowFlutterError::BufferLengthMismatch)
    );
}

#[test]
fn test_non_finite_input_sanitization_and_mono_processing() {
    let Ok(mut dsp) =
        TapeWowFlutterCapstanDriftDsp::from_profile(TapeSpeedProfile::Mastering30Ips, 48_000.0)
    else {
        assert!(false);
        return;
    };

    let (l, r) = dsp.process_stereo_sample(f32::NAN, f32::INFINITY);
    assert!(l.is_finite());
    assert!(r.is_finite());
    assert_eq!(dsp.telemetry().non_finite_sanitized_samples, 2);

    let mut mono = [0.1f32, -0.2, 0.3, -0.4, 0.2, -0.1, 0.0, 0.15];
    dsp.process_mono_in_place(&mut mono);
    let mut idx = 0;
    while idx < mono.len() {
        assert!(mono[idx].is_finite());
        idx += 1;
    }
    assert_eq!(dsp.telemetry().processed_frames, 9);
}

#[test]
fn test_runtime_setters_and_interpolation_mode_switching() {
    let Ok(mut dsp) =
        TapeWowFlutterCapstanDriftDsp::from_profile(TapeSpeedProfile::Studio15Ips, 48_000.0)
    else {
        assert!(false);
        return;
    };

    assert!(
        dsp.set_wow(WowModulatorConfig {
            rate_hz: 2.2,
            depth_ms: 1.5,
            asymmetry: -0.35,
        })
        .is_ok()
    );
    assert!(
        dsp.set_flutter(FlutterModulatorConfig {
            rate_hz: 20.0,
            depth_ms: 0.45,
            harmonic_mix: 0.6,
        })
        .is_ok()
    );
    assert!(
        dsp.set_capstan_drift(CapstanDriftConfig {
            rate_hz: 0.35,
            depth_ms: 0.7,
            seed: 0xDEAD_BEEF_CAFE_BABE,
        })
        .is_ok()
    );
    assert!(
        dsp.set_stereo_offset(StereoOffsetConfig {
            phase_offset_deg: -45.0,
            azimuth_offset_us: -60.0,
            drift_correlation: 0.5,
        })
        .is_ok()
    );
    assert!(dsp.set_wet_mix(0.75).is_ok());
    assert!(dsp.set_output_gain_db(-3.0).is_ok());
    dsp.set_interpolation_mode(InterpolationMode::CubicLagrange);
    dsp.set_bypass(false);
    dsp.reseed(0x1234_5678_9ABC_DEF0);
    dsp.snap_smoothers();

    let mut left = [0.2f32; 64];
    let mut right = [-0.2f32; 64];
    assert!(dsp.process_stereo_in_place(&mut left, &mut right).is_ok());
    assert!(dsp.telemetry().peak_output_linear >= 0.0);
    dsp.reset_peak_meter();
    assert_eq!(dsp.telemetry().peak_output_linear, 0.0);
    assert_eq!(
        TapeWowFlutterCapstanDriftDsp::ring_buffer_capacity_samples(),
        4096
    );
    assert_eq!(
        TapeWowFlutterCapstanDriftDsp::supported_sample_rate_range_hz(),
        (8_000.0, 192_000.0)
    );
    assert_eq!(
        TapeWowFlutterCapstanDriftDsp::supported_wow_rate_range_hz(),
        (0.2, 4.0)
    );
    assert_eq!(
        TapeWowFlutterCapstanDriftDsp::supported_flutter_rate_range_hz(),
        (5.0, 30.0)
    );
}

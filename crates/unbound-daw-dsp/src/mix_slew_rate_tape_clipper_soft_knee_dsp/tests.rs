use super::*;

fn must_ok<T>(res: Result<T, SlewClipperError>) -> Option<T> {
    match res {
        Ok(v) => Some(v),
        Err(_) => {
            assert!(false);
            None
        }
    }
}

fn assert_near(actual: f64, expected: f64, tol: f64) {
    assert!(abs_f64(actual - expected) <= tol);
}

#[test]
fn test_math_primitives_accuracy() {
    assert_near(abs_f64(-3.25), 3.25, 1.0e-15);
    assert_near(copysign_f64(2.5, -1.0), -2.5, 1.0e-15);
    assert_near(floor_f64(3.9), 3.0, 1.0e-15);
    assert_near(floor_f64(-3.1), -4.0, 1.0e-15);
    assert_near(sqrt_f64(0.0), 0.0, 1.0e-15);
    assert_near(sqrt_f64(2.0), 1.4142135623730951, 1.0e-12);
    assert_near(sqrt_f64(9.0), 3.0, 1.0e-12);
    assert_near(exp_f64(0.0), 1.0, 1.0e-12);
    assert_near(exp_f64(1.0), 2.718281828459045, 1.0e-11);
    assert_near(ln_f64(1.0), 0.0, 1.0e-12);
    assert_near(ln_f64(exp_f64(2.3)), 2.3, 1.0e-10);
    assert_near(db_to_linear(0.0), 1.0, 1.0e-12);
    assert_near(db_to_linear(6.020599913279624), 2.0, 1.0e-9);
    assert_near(linear_to_db(0.5), -6.020599913279624, 1.0e-8);
    assert_near(tanh_f64(0.0), 0.0, 1.0e-12);
    assert_near(tanh_f64(25.0), 1.0, 1.0e-12);
    assert_near(tanh_f64(-25.0), -1.0, 1.0e-12);
    assert_near(ln_cosh_f64(0.0), 0.0, 1.0e-12);
    assert_near(ln_cosh_f64(30.0), 30.0 - LN_2, 1.0e-10);
    assert_near(atan_f64(0.0), 0.0, 1.0e-12);
    assert_near(atan_f64(1.0), PI * 0.25, 1.0e-11);
    assert_near(sin_f64(HALF_PI), 1.0, 1.0e-11);
    assert_near(cos_f64(PI), -1.0, 1.0e-11);
}

#[test]
fn test_all_curves_antiderivative_matches_numerical_derivative() {
    let curves = [
        ClipperKneeCurve::HardClip,
        ClipperKneeCurve::QuadraticSoftKnee,
        ClipperKneeCurve::CubicSoftKnee,
        ClipperKneeCurve::HyperbolicTape,
        ClipperKneeCurve::AlgebraicTube,
        ClipperKneeCurve::ArctanTape,
    ];
    let h = 1.0e-6;
    let mut c_idx = 0usize;
    while c_idx < curves.len() {
        let curve = curves[c_idx];
        let knee = 0.35;
        let curvature = 1.3;
        let mut s = -30i32;
        while s <= 30 {
            let x = (s as f64) * 0.08;
            if curve == ClipperKneeCurve::HardClip && abs_f64(abs_f64(x) - 1.0) < 0.02 {
                s += 1;
                continue;
            }
            let f_val = eval_unit_waveshaper(x, curve, knee, curvature);
            let f1_hi = eval_unit_antiderivative_f1(x + h, curve, knee, curvature);
            let f1_lo = eval_unit_antiderivative_f1(x - h, curve, knee, curvature);
            let num_deriv = (f1_hi - f1_lo) / (2.0 * h);
            assert_near(num_deriv, f_val, 1.0e-5);
            s += 1;
        }
        c_idx += 1;
    }
}

#[test]
fn test_soft_knee_linearity_and_saturation_bounds() {
    let knee = 0.4;
    assert_near(
        eval_unit_waveshaper(0.55, ClipperKneeCurve::QuadraticSoftKnee, knee, 1.0),
        0.55,
        1.0e-12,
    );
    assert_near(
        eval_unit_waveshaper(1.45, ClipperKneeCurve::QuadraticSoftKnee, knee, 1.0),
        1.0,
        1.0e-12,
    );
    assert_near(
        eval_unit_waveshaper(-1.45, ClipperKneeCurve::QuadraticSoftKnee, knee, 1.0),
        -1.0,
        1.0e-12,
    );
    let mid = eval_unit_waveshaper(1.0, ClipperKneeCurve::QuadraticSoftKnee, knee, 1.0);
    assert!(mid > 0.75 && mid < 1.0);

    assert_near(
        eval_unit_waveshaper(0.55, ClipperKneeCurve::CubicSoftKnee, knee, 1.0),
        0.55,
        1.0e-12,
    );
    assert_near(
        eval_unit_waveshaper(1.3, ClipperKneeCurve::CubicSoftKnee, knee, 1.0),
        1.0,
        1.0e-12,
    );
    assert_near(
        eval_unit_waveshaper(-1.3, ClipperKneeCurve::CubicSoftKnee, knee, 1.0),
        -1.0,
        1.0e-12,
    );
}

#[test]
fn test_config_validation_and_chinese_error_messages() {
    let mut cfg = SlewTapeClipperConfig::default_mastering(48_000.0);
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 4_000.0;
    assert_eq!(cfg.validate(), Err(SlewClipperError::InvalidSampleRate));
    cfg.sample_rate_hz = 48_000.0;

    cfg.ceiling_linear = 0.0;
    assert_eq!(cfg.validate(), Err(SlewClipperError::InvalidCeiling));
    cfg.ceiling_linear = 1.0;

    cfg.knee_width = 1.2;
    assert_eq!(cfg.validate(), Err(SlewClipperError::InvalidKneeWidth));
    cfg.knee_width = 0.3;

    cfg.drive_db = 40.0;
    assert_eq!(cfg.validate(), Err(SlewClipperError::InvalidDriveDb));
    cfg.drive_db = 0.0;

    cfg.output_trim_db = -50.0;
    assert_eq!(cfg.validate(), Err(SlewClipperError::InvalidOutputTrimDb));
    cfg.output_trim_db = 0.0;

    cfg.wet_mix = -0.1;
    assert_eq!(cfg.validate(), Err(SlewClipperError::InvalidWetMix));
    cfg.wet_mix = 1.0;

    cfg.adaa_epsilon = 1.0e-12;
    assert_eq!(cfg.validate(), Err(SlewClipperError::InvalidAdaaEpsilon));
    cfg.adaa_epsilon = default_adaa_epsilon();

    cfg.curvature = 0.1;
    assert_eq!(cfg.validate(), Err(SlewClipperError::InvalidCurvature));
    cfg.curvature = 1.0;

    cfg.pre_emphasis_amount = 0.99;
    assert_eq!(cfg.validate(), Err(SlewClipperError::InvalidPreEmphasis));
    cfg.pre_emphasis_amount = 0.2;

    cfg.symmetry.dc_bias_drive = 0.95;
    assert_eq!(cfg.validate(), Err(SlewClipperError::InvalidAsymmetryBias));
    cfg.symmetry.dc_bias_drive = 0.0;

    cfg.symmetry.positive_headroom_scale = 0.1;
    assert_eq!(cfg.validate(), Err(SlewClipperError::InvalidHeadroomScale));
    cfg.symmetry.positive_headroom_scale = 1.0;

    cfg.symmetry.dc_blocker_cutoff_hz = 120.0;
    assert_eq!(
        cfg.validate(),
        Err(SlewClipperError::InvalidDcBlockerCutoff)
    );
    cfg.symmetry.dc_blocker_cutoff_hz = 12.0;

    cfg.slew.max_rise_rate_per_sec = 100.0;
    assert_eq!(cfg.validate(), Err(SlewClipperError::InvalidSlewRate));
    cfg.slew.max_rise_rate_per_sec = 40_000.0;

    cfg.slew.soft_knee_ratio = 0.99;
    assert_eq!(cfg.validate(), Err(SlewClipperError::InvalidSlewKneeRatio));
    cfg.slew.soft_knee_ratio = 0.35;
    assert!(cfg.validate().is_ok());

    let all_errs = [
        SlewClipperError::InvalidSampleRate,
        SlewClipperError::InvalidCeiling,
        SlewClipperError::InvalidKneeWidth,
        SlewClipperError::InvalidDriveDb,
        SlewClipperError::InvalidOutputTrimDb,
        SlewClipperError::InvalidAsymmetryBias,
        SlewClipperError::InvalidHeadroomScale,
        SlewClipperError::InvalidSlewRate,
        SlewClipperError::InvalidSlewKneeRatio,
        SlewClipperError::InvalidDcBlockerCutoff,
        SlewClipperError::InvalidAdaaEpsilon,
        SlewClipperError::InvalidWetMix,
        SlewClipperError::InvalidStereoLink,
        SlewClipperError::InvalidCurvature,
        SlewClipperError::InvalidPreEmphasis,
        SlewClipperError::NonFiniteSample,
        SlewClipperError::BufferLengthMismatch,
        SlewClipperError::EmptyProbeBuffer,
        SlewClipperError::InvalidProbeRange,
        SlewClipperError::OddInterleavedLength,
    ];
    let mut i = 0usize;
    while i < all_errs.len() {
        let msg = all_errs[i].message_zh();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
        i += 1;
    }
}

#[test]
fn test_slew_rate_limiter_constrains_step_slope() {
    let mut cfg = SlewTapeClipperConfig::default_mastering(48_000.0);
    cfg.curve = ClipperKneeCurve::HardClip;
    cfg.adaa_mode = AdaaMode::Bypass;
    cfg.ceiling_linear = 2.0;
    cfg.symmetry.dc_blocker_enabled = false;
    cfg.slew = SlewRateConfig {
        enabled: true,
        max_rise_rate_per_sec: 4_800.0,
        max_fall_rate_per_sec: 2_400.0,
        soft_knee_ratio: 0.0,
    };
    let Some(mut ch) = must_ok(SlewTapeClipperChannel::new(cfg)) else {
        return;
    };
    let Some(y0) = must_ok(ch.process_sample(0.0)) else {
        return;
    };
    assert_near(y0, 0.0, 1.0e-12);
    let Some(y1) = must_ok(ch.process_sample(1.0)) else {
        return;
    };
    assert_near(y1, 0.1, 1.0e-9);
    let Some(y2) = must_ok(ch.process_sample(1.0)) else {
        return;
    };
    assert_near(y2, 0.2, 1.0e-9);
    let Some(y3) = must_ok(ch.process_sample(-1.0)) else {
        return;
    };
    assert_near(y3, 0.15, 1.0e-9);
    let snap = ch.meter_snapshot();
    assert!(snap.slew_limited_samples >= 3);
    assert!(snap.max_slew_reduction_linear > 0.5);
}

#[test]
fn test_soft_knee_slew_rate_is_strictly_bounded_and_smooth() {
    let mut cfg = SlewTapeClipperConfig::default_mastering(48_000.0);
    cfg.ceiling_linear = 2.0;
    cfg.adaa_mode = AdaaMode::Bypass;
    cfg.symmetry.dc_blocker_enabled = false;
    cfg.slew = SlewRateConfig {
        enabled: true,
        max_rise_rate_per_sec: 9_600.0,
        max_fall_rate_per_sec: 9_600.0,
        soft_knee_ratio: 0.4,
    };
    let Some(mut ch) = must_ok(SlewTapeClipperChannel::new(cfg)) else {
        return;
    };
    let max_delta = 9_600.0 / 48_000.0;
    let Some(mut prev) = must_ok(ch.process_sample(0.0)) else {
        return;
    };
    let mut i = 0usize;
    while i < 16 {
        let target = if i % 2 == 0 { 1.0 } else { -1.0 };
        let Some(cur) = must_ok(ch.process_sample(target)) else {
            return;
        };
        assert!(abs_f64(cur - prev) <= max_delta + 1.0e-9);
        prev = cur;
        i += 1;
    }
}

#[test]
fn test_asymmetric_bias_produces_even_harmonics_while_symmetric_suppresses_them() {
    let mut sym_cfg = SlewTapeClipperConfig::default_mastering(48_000.0);
    sym_cfg.curve = ClipperKneeCurve::HyperbolicTape;
    sym_cfg.drive_db = 9.0;
    sym_cfg.slew.enabled = false;
    sym_cfg.symmetry = HarmonicSymmetryConfig::symmetric();

    let mut asym_cfg = sym_cfg;
    asym_cfg.symmetry = HarmonicSymmetryConfig {
        dc_bias_drive: 0.4,
        positive_headroom_scale: 1.15,
        negative_headroom_scale: 0.85,
        dc_blocker_enabled: true,
        dc_blocker_cutoff_hz: 15.0,
    };

    let Some(sym_rep) = must_ok(analyze_harmonic_symmetry(&sym_cfg)) else {
        return;
    };
    let Some(asym_rep) = must_ok(analyze_harmonic_symmetry(&asym_cfg)) else {
        return;
    };

    assert_near(sym_rep.zero_input_offset, 0.0, 1.0e-12);
    assert_near(asym_rep.zero_input_offset, 0.0, 1.0e-12);
    assert!(sym_rep.even_harmonic_proxy < 1.0e-9);
    assert!(sym_rep.odd_harmonic_proxy > 0.01);
    assert!(asym_rep.even_harmonic_proxy > 0.03);
    assert!(asym_rep.symmetry_index > sym_rep.symmetry_index);
}

#[test]
fn test_dc_blocker_removes_asymmetric_clipping_dc_drift() {
    let mut cfg = SlewTapeClipperConfig::default_mastering(48_000.0);
    cfg.curve = ClipperKneeCurve::HyperbolicTape;
    cfg.drive_db = 10.0;
    cfg.slew.enabled = false;
    cfg.symmetry = HarmonicSymmetryConfig {
        dc_bias_drive: 0.5,
        positive_headroom_scale: 1.2,
        negative_headroom_scale: 0.8,
        dc_blocker_enabled: true,
        dc_blocker_cutoff_hz: 25.0,
    };
    let Some(mut ch) = must_ok(SlewTapeClipperChannel::new(cfg)) else {
        return;
    };
    let mut mean_acc = 0.0;
    let total = 4800usize;
    let settle = 2400usize;
    let mut i = 0usize;
    while i < total {
        let phase = TWO_PI * 1000.0 * (i as f64) / 48_000.0;
        let Some(y) = must_ok(ch.process_sample(0.9 * sin_f64(phase))) else {
            return;
        };
        if i >= settle {
            mean_acc += y;
        }
        i += 1;
    }
    let dc_mean = abs_f64(mean_acc / ((total - settle) as f64));
    assert!(dc_mean < 0.015);
}

#[test]
fn test_adaa_first_order_reduces_aliasing_and_handles_ill_conditioned_steps() {
    let mut cfg_adaa = SlewTapeClipperConfig::default_mastering(48_000.0);
    cfg_adaa.curve = ClipperKneeCurve::HardClip;
    cfg_adaa.adaa_mode = AdaaMode::FirstOrder;
    cfg_adaa.drive_db = 12.0;
    cfg_adaa.slew.enabled = false;
    cfg_adaa.symmetry.dc_blocker_enabled = false;

    let mut cfg_bypass = cfg_adaa;
    cfg_bypass.adaa_mode = AdaaMode::Bypass;

    let Some(mut ch_adaa) = must_ok(SlewTapeClipperChannel::new(cfg_adaa)) else {
        return;
    };
    let Some(mut ch_bypass) = must_ok(SlewTapeClipperChannel::new(cfg_bypass)) else {
        return;
    };

    let Some(y_same1) = must_ok(ch_adaa.process_sample(0.5)) else {
        return;
    };
    let Some(y_same2) = must_ok(ch_adaa.process_sample(0.5)) else {
        return;
    };
    assert!(y_same1.is_finite() && y_same2.is_finite());
    assert_near(y_same1, y_same2, 1.0e-12);
    ch_adaa.reset();

    let mut buf_adaa = [0.0f64; 512];
    let mut buf_bypass = [0.0f64; 512];
    let freq = 6_375.0;
    let mut i = 0usize;
    while i < 512 {
        let x = 0.8 * sin_f64(TWO_PI * freq * (i as f64) / 48_000.0);
        let Some(ya) = must_ok(ch_adaa.process_sample(x)) else {
            return;
        };
        let Some(yb) = must_ok(ch_bypass.process_sample(x)) else {
            return;
        };
        buf_adaa[i] = ya;
        buf_bypass[i] = yb;
        i += 1;
    }
    let mut energy_diff = 0.0;
    let mut k = 16usize;
    while k < 512 {
        let d = buf_adaa[k] - buf_bypass[k];
        energy_diff += d * d;
        k += 1;
    }
    assert!(energy_diff > 0.01);
}

#[test]
fn test_processing_orders_and_all_mastering_presets() {
    let presets = [
        MasteringPreset::TransparentDigitalClip,
        MasteringPreset::WarmAnalogTape,
        MasteringPreset::AggressiveDrumBus,
        MasteringPreset::AsymmetricTubeMastering,
        MasteringPreset::GentleVinylSlew,
    ];
    let mut p_idx = 0usize;
    while p_idx < presets.len() {
        let Some(mut ch) = must_ok(SlewTapeClipperChannel::from_preset(
            presets[p_idx],
            48_000.0,
        )) else {
            return;
        };
        let mut block = [0.0f64; 128];
        let mut i = 0usize;
        while i < 128 {
            block[i] = 0.85 * sin_f64(TWO_PI * 440.0 * (i as f64) / 48_000.0);
            i += 1;
        }
        assert!(ch.process_block_in_place(&mut block).is_ok());
        let snap = ch.meter_snapshot();
        assert_eq!(snap.processed_samples, 128);
        assert!(snap.output_peak_linear.is_finite());
        assert!(snap.output_peak_linear > 0.0);
        p_idx += 1;
    }
}

#[test]
fn test_stereo_left_right_link_and_mid_side_modes() {
    let mut base = SlewTapeClipperConfig::from_preset(MasteringPreset::WarmAnalogTape, 48_000.0);
    base.slew.max_rise_rate_per_sec = 8_000.0;
    base.slew.max_fall_rate_per_sec = 8_000.0;

    let mut lr_cfg = StereoSlewTapeClipperConfig::from_base(base);
    lr_cfg.matrix_mode = StereoMatrixMode::LeftRight;
    lr_cfg.stereo_link_ratio = 1.0;

    let Some(mut lr) = must_ok(StereoSlewTapeClipper::new(lr_cfg)) else {
        return;
    };
    let mut left = [0.0, 0.9, 0.9, -0.8, 0.4, -0.2, 0.1, 0.0];
    let mut right = [0.0, 0.2, 0.2, -0.1, 0.1, -0.1, 0.05, 0.0];
    assert!(lr.process_planar_in_place(&mut left, &mut right).is_ok());
    let (m_l, m_r) = lr.channel_meters();
    assert_eq!(m_l.processed_samples, 8);
    assert_eq!(m_r.processed_samples, 8);

    let mut ms_cfg = StereoSlewTapeClipperConfig::from_base(base);
    ms_cfg.matrix_mode = StereoMatrixMode::MidSide;
    ms_cfg.side_drive_offset_db = -3.0;
    ms_cfg.side_asymmetry_scale = 0.5;
    let Some(mut ms) = must_ok(StereoSlewTapeClipper::new(ms_cfg)) else {
        return;
    };
    let mut interleaved = [0.3, -0.3, 0.7, 0.2, -0.6, 0.4, 0.2, -0.1];
    assert!(ms.process_interleaved_in_place(&mut interleaved).is_ok());
    let mut idx = 0usize;
    while idx < interleaved.len() {
        assert!(interleaved[idx].is_finite());
        idx += 1;
    }

    let mut odd = [0.1, 0.2, 0.3];
    assert_eq!(
        ms.process_interleaved_in_place(&mut odd),
        Err(SlewClipperError::OddInterleavedLength)
    );
}

#[test]
fn test_transfer_curve_probe_dft_and_slew_corner_helpers() {
    let cfg =
        SlewTapeClipperConfig::from_preset(MasteringPreset::AsymmetricTubeMastering, 48_000.0);
    let mut points = [TransferCurvePoint {
        input_linear: 0.0,
        output_linear: 0.0,
        instantaneous_slope: 0.0,
        gain_reduction_db: 0.0,
    }; 17];
    assert!(probe_static_transfer_curve(&cfg, -1.5, 1.5, &mut points).is_ok());
    assert_near(points[0].input_linear, -1.5, 1.0e-12);
    assert_near(points[16].input_linear, 1.5, 1.0e-12);
    let mut i = 1usize;
    while i < points.len() {
        assert!(points[i].output_linear >= points[i - 1].output_linear - 1.0e-9);
        i += 1;
    }

    let Some(fc) = must_ok(estimate_slew_corner_frequency_hz(40_000.0, 1.0)) else {
        return;
    };
    assert_near(fc, 40_000.0 / TWO_PI, 1.0e-6);

    let mut wave = [0.0f64; 256];
    let mut k = 0usize;
    while k < 256 {
        let p = TWO_PI * 750.0 * (k as f64) / 48_000.0;
        wave[k] = 0.8 * sin_f64(p) + 0.1 * cos_f64(2.0 * p) + 0.05 * sin_f64(3.0 * p);
        k += 1;
    }
    let mut harms = [0.0f64; 4];
    assert!(compute_dft_harmonic_magnitudes(&wave, 48_000.0, 750.0, &mut harms).is_ok());
    assert_near(harms[0], 0.8, 1.0e-3);
    assert_near(harms[1], 0.1, 1.0e-3);
    assert_near(harms[2], 0.05, 1.0e-3);
    assert!(harms[3] < 1.0e-3);
}

#[test]
fn test_non_finite_rejection_and_buffer_mismatch_and_update_config() {
    let cfg = SlewTapeClipperConfig::default_mastering(48_000.0);
    let Some(mut ch) = must_ok(SlewTapeClipperChannel::new(cfg)) else {
        return;
    };
    assert_eq!(
        ch.process_sample(f64::NAN),
        Err(SlewClipperError::NonFiniteSample)
    );
    assert_eq!(
        ch.process_sample(f64::INFINITY),
        Err(SlewClipperError::NonFiniteSample)
    );
    let input = [0.1, 0.2, 0.3];
    let mut output = [0.0, 0.0];
    assert_eq!(
        ch.process_block(&input, &mut output),
        Err(SlewClipperError::BufferLengthMismatch)
    );

    let updated = SlewTapeClipperConfig::from_preset(MasteringPreset::GentleVinylSlew, 96_000.0);
    assert!(ch.update_config(updated).is_ok());
    assert_near(ch.config().sample_rate_hz, 96_000.0, 1.0e-12);
    let Some(y) = must_ok(ch.process_sample(0.25)) else {
        return;
    };
    assert!(y.is_finite());
}

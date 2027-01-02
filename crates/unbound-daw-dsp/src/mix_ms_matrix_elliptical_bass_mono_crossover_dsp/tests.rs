use super::*;

fn sin_f64(angle: f64) -> f64 {
    let two_pi = 2.0 * PI;
    let mut x = angle % two_pi;
    if x > PI {
        x -= two_pi;
    } else if x < -PI {
        x += two_pi;
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let mut a = if x < 0.0 { -x } else { x };
    if a > PI * 0.5 {
        a = PI - a;
    }
    let a2 = a * a;
    sign * a * (1.0 - a2 / 6.0 * (1.0 - a2 / 20.0 * (1.0 - a2 / 42.0 * (1.0 - a2 / 72.0))))
}

fn rms_slice(values: &[f64], skip: usize) -> f64 {
    if values.len() <= skip {
        return 0.0;
    }
    let mut acc = 0.0;
    let mut idx = skip;
    let count = (values.len() - skip) as f64;
    while idx < values.len() {
        acc += values[idx] * values[idx];
        idx += 1;
    }
    (acc / count).sqrt()
}

fn measure_side_ratio(slope: EllipticalSlope, cutoff_hz: f64, tone_hz: f64) -> f64 {
    let sr = 48_000.0;
    let frames = 9_600;
    let skip = 4_800;
    let cfg = EllipticalConfig {
        sample_rate_hz: sr,
        cutoff_hz,
        slope,
        ..EllipticalConfig::default()
    };
    let dsp_res = EllipticalBassMonoDsp::new(cfg);
    assert!(dsp_res.is_ok());
    let mut dsp = match dsp_res {
        Ok(val) => val,
        Err(_) => return 0.0,
    };

    let mut side_out = [0.0_f64; 9_600];
    let mut side_in = [0.0_f64; 9_600];
    let mut idx = 0;
    while idx < frames {
        let s = sin_f64(2.0 * PI * tone_hz * (idx as f64) / sr);
        let (l, r) = (s, -s);
        let (_, s_in) = EllipticalBassMonoDsp::encode_ms(l, r);
        let (out_l, out_r) = dsp.process_sample(l, r);
        let (_, s_out) = EllipticalBassMonoDsp::encode_ms(out_l, out_r);
        side_in[idx] = s_in;
        side_out[idx] = s_out;
        idx += 1;
    }
    let in_rms = rms_slice(&side_in, skip);
    let out_rms = rms_slice(&side_out, skip);
    if in_rms <= 1.0e-12 {
        0.0
    } else {
        out_rms / in_rms
    }
}

#[test]
fn ms_matrix_equal_power_roundtrip() {
    let pairs = [(0.5, -0.25), (1.0, 1.0), (1.0, -1.0), (-0.8, 0.35)];
    for (l, r) in pairs {
        let (m, s) = EllipticalBassMonoDsp::encode_ms(l, r);
        let energy_lr = l * l + r * r;
        let energy_ms = m * m + s * s;
        assert!((energy_lr - energy_ms).abs() < 1.0e-12);
        let (rl, rr) = EllipticalBassMonoDsp::decode_ms(m, s);
        assert!((l - rl).abs() < 1.0e-12);
        assert!((r - rr).abs() < 1.0e-12);
    }
}

#[test]
fn config_validation_rejects_invalid_values() {
    let bad_sr = EllipticalConfig {
        sample_rate_hz: 1_000.0,
        ..EllipticalConfig::default()
    };
    assert_eq!(
        EllipticalBassMonoDsp::new(bad_sr).err(),
        Some(EllipticalError::InvalidSampleRate)
    );

    let bad_fc_low = EllipticalConfig {
        cutoff_hz: 10.0,
        ..EllipticalConfig::default()
    };
    assert_eq!(
        EllipticalBassMonoDsp::new(bad_fc_low).err(),
        Some(EllipticalError::InvalidCutoffHz)
    );

    let bad_fc_high = EllipticalConfig {
        cutoff_hz: 400.0,
        ..EllipticalConfig::default()
    };
    assert_eq!(
        EllipticalBassMonoDsp::new(bad_fc_high).err(),
        Some(EllipticalError::InvalidCutoffHz)
    );

    let bad_trim = EllipticalConfig {
        side_trim_db: f64::NAN,
        ..EllipticalConfig::default()
    };
    assert_eq!(
        EllipticalBassMonoDsp::new(bad_trim).err(),
        Some(EllipticalError::InvalidTrimDb)
    );
}

#[test]
fn error_messages_and_labels_are_chinese() {
    assert!(!EllipticalError::InvalidSampleRate.message_zh().is_empty());
    assert!(!EllipticalError::InvalidCutoffHz.message_zh().is_empty());
    assert!(!EllipticalError::InvalidTrimDb.message_zh().is_empty());
    assert!(
        !EllipticalError::MismatchedBufferLength
            .message_zh()
            .is_empty()
    );
    assert!(!EllipticalError::NonFiniteInput.message_zh().is_empty());
    assert!(!EllipticalSlope::Db6.label_zh().is_empty());
    assert!(!EllipticalSlope::Db12.label_zh().is_empty());
    assert!(!EllipticalSlope::Db24.label_zh().is_empty());
    assert!(!MonitorMode::Normal.label_zh().is_empty());
    assert!(!MonitorMode::BassMonoOnly.label_zh().is_empty());
    assert!(!MonitorMode::RemovedSideOnly.label_zh().is_empty());
}

#[test]
fn side_attenuation_increases_with_slope_below_cutoff() {
    let cutoff = 160.0;
    let tone = 40.0;
    let r6 = measure_side_ratio(EllipticalSlope::Db6, cutoff, tone);
    let r12 = measure_side_ratio(EllipticalSlope::Db12, cutoff, tone);
    let r24 = measure_side_ratio(EllipticalSlope::Db24, cutoff, tone);

    assert!(r6 < 0.35);
    assert!(r12 < r6);
    assert!(r24 < r12);
    assert!(r24 < 0.02);
}

#[test]
fn side_passes_cleanly_above_cutoff() {
    let cutoff = 100.0;
    let tone = 2_000.0;
    let r6 = measure_side_ratio(EllipticalSlope::Db6, cutoff, tone);
    let r12 = measure_side_ratio(EllipticalSlope::Db12, cutoff, tone);
    let r24 = measure_side_ratio(EllipticalSlope::Db24, cutoff, tone);

    assert!(r6 > 0.99);
    assert!(r12 > 0.99);
    assert!(r24 > 0.99);
}

#[test]
fn mid_allpass_preserves_unit_magnitude() {
    let sr = 48_000.0;
    let slopes = [
        EllipticalSlope::Db6,
        EllipticalSlope::Db12,
        EllipticalSlope::Db24,
    ];
    for slope in slopes {
        let cfg = EllipticalConfig {
            sample_rate_hz: sr,
            cutoff_hz: 150.0,
            slope,
            mid_phase_match: true,
            ..EllipticalConfig::default()
        };
        let dsp_res = EllipticalBassMonoDsp::new(cfg);
        assert!(dsp_res.is_ok());
        let mut dsp = match dsp_res {
            Ok(val) => val,
            Err(_) => return,
        };
        let mut out_m = [0.0_f64; 4_800];
        let mut in_m = [0.0_f64; 4_800];
        let mut idx = 0;
        while idx < out_m.len() {
            let s = sin_f64(2.0 * PI * 150.0 * (idx as f64) / sr);
            let (m_in, _) = EllipticalBassMonoDsp::encode_ms(s, s);
            let (ol, or) = dsp.process_sample(s, s);
            let (m_out, s_out) = EllipticalBassMonoDsp::encode_ms(ol, or);
            assert!(s_out.abs() < 1.0e-12);
            in_m[idx] = m_in;
            out_m[idx] = m_out;
            idx += 1;
        }
        let ratio = rms_slice(&out_m, 2_400) / rms_slice(&in_m, 2_400);
        assert!((ratio - 1.0).abs() < 0.02);
    }
}

#[test]
fn monitor_modes_isolate_bass_mono_and_removed_side() {
    let sr = 48_000.0;
    let cfg = EllipticalConfig {
        sample_rate_hz: sr,
        cutoff_hz: 150.0,
        slope: EllipticalSlope::Db24,
        ..EllipticalConfig::default()
    };
    let dsp_res = EllipticalBassMonoDsp::new(cfg);
    assert!(dsp_res.is_ok());
    let mut dsp = match dsp_res {
        Ok(val) => val,
        Err(_) => return,
    };

    dsp.set_bass_mono_listen(true);
    assert_eq!(dsp.config().monitor_mode, MonitorMode::BassMonoOnly);
    let mut idx = 0;
    while idx < 2_400 {
        let low_l = sin_f64(2.0 * PI * 50.0 * (idx as f64) / sr);
        let low_r = 0.2 * low_l;
        let (ol, or) = dsp.process_sample(low_l, low_r);
        assert!((ol - or).abs() < 1.0e-12);
        idx += 1;
    }

    dsp.reset();
    dsp.set_monitor_mode(MonitorMode::RemovedSideOnly);
    let mut max_removed = 0.0_f64;
    idx = 0;
    while idx < 2_400 {
        let low = sin_f64(2.0 * PI * 50.0 * (idx as f64) / sr);
        let (ol, or) = dsp.process_sample(low, -low);
        assert!((ol + or).abs() < 1.0e-12);
        let abs_l = if ol < 0.0 { -ol } else { ol };
        if abs_l > max_removed {
            max_removed = abs_l;
        }
        idx += 1;
    }
    assert!(max_removed > 0.7);
}

#[test]
fn block_processing_handles_non_finite_and_mismatched_lengths() {
    let mut dsp = match EllipticalBassMonoDsp::new(EllipticalConfig::default()) {
        Ok(val) => val,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut short_l = [0.1_f64; 2];
    let mut long_r = [0.1_f64; 3];
    assert_eq!(
        dsp.process_block(&mut short_l, &mut long_r).err(),
        Some(EllipticalError::MismatchedBufferLength)
    );

    let mut l_san = [f64::NAN, 0.25, f64::INFINITY, -0.25];
    let mut r_san = [0.1, f64::NEG_INFINITY, 0.0, 0.25];
    assert!(dsp.process_block(&mut l_san, &mut r_san).is_ok());
    assert!(dsp.telemetry().non_finite_sanitized >= 3);
    for sample in l_san.iter().chain(r_san.iter()) {
        assert!(sample.is_finite());
    }

    let strict_cfg = EllipticalConfig {
        sanitize_non_finite: false,
        ..EllipticalConfig::default()
    };
    assert!(dsp.set_config(strict_cfg).is_ok());
    let mut l_bad = [0.0_f64, f64::NAN];
    let mut r_bad = [0.0_f64, 0.0];
    assert_eq!(
        dsp.process_block(&mut l_bad, &mut r_bad).err(),
        Some(EllipticalError::NonFiniteInput)
    );

    let mut lf = [0.5_f32, -0.25, 0.1, 0.0];
    let mut rf = [-0.5_f32, 0.25, -0.1, 0.0];
    assert!(dsp.process_block_f32(&mut lf, &mut rf).is_ok());
    assert!(lf[0].is_finite());
    assert!(rf[0].is_finite());
}

#[test]
fn bypass_and_trim_controls_behave_accurately() {
    let mut dsp = match EllipticalBassMonoDsp::new(EllipticalConfig::default()) {
        Ok(val) => val,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    dsp.set_bypass(true);
    let (ol, or) = dsp.process_sample(0.42, -0.19);
    assert!((ol - 0.42).abs() < 1.0e-12);
    assert!((or + 0.19).abs() < 1.0e-12);

    dsp.set_bypass(false);
    assert!(dsp.set_mid_trim_db(-6.0).is_ok());
    assert!(dsp.set_side_trim_db(3.0).is_ok());
    assert_eq!(
        dsp.set_mid_trim_db(30.0).err(),
        Some(EllipticalError::InvalidTrimDb)
    );
    assert_eq!(
        dsp.set_side_trim_db(-30.0).err(),
        Some(EllipticalError::InvalidTrimDb)
    );
    assert!((dsp.config().mid_trim_db + 6.0).abs() < 1.0e-12);
    assert!((dsp.config().side_trim_db - 3.0).abs() < 1.0e-12);
}

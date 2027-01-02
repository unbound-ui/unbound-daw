use super::{
    BassMonoSlope, MsWidthShaperError, PhaseGuardStatus, StereoMsWidthConfig,
    StereoMsWidthShaperDsp, decode_ms_equal_power, encode_ms_equal_power, equal_power_pan_gains,
};

const TEST_TWO_PI: f64 = 6.283185307179586;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn make_tone(freq_hz: f64, sample_rate_hz: f64, index: usize, phase_rad: f64) -> f64 {
    let angle = TEST_TWO_PI * freq_hz * (index as f64) / sample_rate_hz + phase_rad;
    angle.sin()
}

#[test]
fn equal_power_ms_matrix_roundtrip_and_energy_conservation() {
    let pairs = [
        (0.8, 0.2),
        (-0.6, 0.9),
        (1.0, 1.0),
        (0.5, -0.5),
        (-0.35, -0.75),
    ];
    for (left, right) in pairs {
        let (mid, side) = encode_ms_equal_power(left, right);
        let in_energy = left * left + right * right;
        let ms_energy = mid * mid + side * side;
        assert!(approx_eq(in_energy, ms_energy, 1.0e-12));

        let (rec_l, rec_r) = decode_ms_equal_power(mid, side);
        assert!(approx_eq(left, rec_l, 1.0e-12));
        assert!(approx_eq(right, rec_r, 1.0e-12));
    }
}

#[test]
fn unity_passthrough_preserves_stereo_signal() {
    let cfg = StereoMsWidthConfig {
        bass_mono_enabled: false,
        phase_protection_enabled: false,
        width_percent: 100.0,
        pan_balance: 0.0,
        ..StereoMsWidthConfig::default()
    };
    let Ok(mut dsp) = StereoMsWidthShaperDsp::new(cfg) else {
        assert!(false, "默认配置构造失败");
        return;
    };

    for i in 0..256 {
        let l = make_tone(440.0, 48_000.0, i, 0.0) * 0.6;
        let r = make_tone(660.0, 48_000.0, i, 0.4) * 0.4;
        let (out_l, out_r) = dsp.process_frame(l, r);
        assert!(approx_eq(out_l, l, 1.0e-12));
        assert!(approx_eq(out_r, r, 1.0e-12));
    }
}

#[test]
fn width_zero_collapses_to_mono_and_width_200_doubles_side() {
    let cfg_mono = StereoMsWidthConfig {
        width_percent: 0.0,
        bass_mono_enabled: false,
        phase_protection_enabled: false,
        ..StereoMsWidthConfig::default()
    };
    let Ok(mut dsp_mono) = StereoMsWidthShaperDsp::new(cfg_mono) else {
        assert!(false, "单声道配置构造失败");
        return;
    };
    let (ml, mr) = dsp_mono.process_frame(0.8, -0.2);
    assert!(approx_eq(ml, mr, 1.0e-12));
    assert!(approx_eq(ml, 0.3, 1.0e-12));

    let cfg_wide = StereoMsWidthConfig {
        width_percent: 200.0,
        bass_mono_enabled: false,
        phase_protection_enabled: false,
        ..StereoMsWidthConfig::default()
    };
    let Ok(mut dsp_wide) = StereoMsWidthShaperDsp::new(cfg_wide) else {
        assert!(false, "加宽配置构造失败");
        return;
    };
    let (wl, wr) = dsp_wide.process_frame(0.6, 0.2);
    let (m_in, s_in) = encode_ms_equal_power(0.6, 0.2);
    let (m_out, s_out) = encode_ms_equal_power(wl, wr);
    assert!(approx_eq(m_out, m_in, 1.0e-12));
    assert!(approx_eq(s_out, s_in * 2.0, 1.0e-12));
}

#[test]
fn bass_mono_crossover_attenuates_low_side_and_keeps_high_side() {
    let sr = 48_000.0;
    let cfg = StereoMsWidthConfig {
        sample_rate_hz: sr,
        bass_mono_enabled: true,
        bass_mono_freq_hz: 150.0,
        bass_mono_slope: BassMonoSlope::Order24DbPerOct,
        phase_protection_enabled: false,
        ..StereoMsWidthConfig::default()
    };
    let Ok(mut dsp) = StereoMsWidthShaperDsp::new(cfg) else {
        assert!(false, "低频单声道配置构造失败");
        return;
    };

    let mut low_side_energy = 0.0;
    let mut low_mid_energy = 0.0;
    for i in 0..8_000 {
        let low = make_tone(40.0, sr, i, 0.0);
        let (out_l, out_r) = dsp.process_frame(low, 0.0);
        if i >= 4_000 {
            let (m, s) = encode_ms_equal_power(out_l, out_r);
            low_mid_energy += m * m;
            low_side_energy += s * s;
        }
    }
    assert!(low_side_energy < low_mid_energy * 0.01);

    dsp.reset();
    let mut high_side_energy = 0.0;
    let mut high_mid_energy = 0.0;
    for i in 0..4_000 {
        let high = make_tone(2_000.0, sr, i, 0.0);
        let (out_l, out_r) = dsp.process_frame(high, 0.0);
        if i >= 2_000 {
            let (m, s) = encode_ms_equal_power(out_l, out_r);
            high_mid_energy += m * m;
            high_side_energy += s * s;
        }
    }
    assert!(high_side_energy > high_mid_energy * 0.9);
}

#[test]
fn bass_mono_12db_and_24db_slopes_differ_in_stopband() {
    let sr = 48_000.0;
    let cfg_12 = StereoMsWidthConfig {
        sample_rate_hz: sr,
        bass_mono_enabled: true,
        bass_mono_freq_hz: 200.0,
        bass_mono_slope: BassMonoSlope::Order12DbPerOct,
        phase_protection_enabled: false,
        ..StereoMsWidthConfig::default()
    };
    let cfg_24 = StereoMsWidthConfig {
        bass_mono_slope: BassMonoSlope::Order24DbPerOct,
        ..cfg_12
    };
    let (Ok(mut dsp12), Ok(mut dsp24)) = (
        StereoMsWidthShaperDsp::new(cfg_12),
        StereoMsWidthShaperDsp::new(cfg_24),
    ) else {
        assert!(false, "斜率对比配置构造失败");
        return;
    };

    let mut side12 = 0.0;
    let mut side24 = 0.0;
    for i in 0..6_000 {
        let sig = make_tone(50.0, sr, i, 0.0);
        let (l12, r12) = dsp12.process_frame(sig, -sig);
        let (l24, r24) = dsp24.process_frame(sig, -sig);
        if i >= 3_000 {
            let (_, s12) = encode_ms_equal_power(l12, r12);
            let (_, s24) = encode_ms_equal_power(l24, r24);
            side12 += s12 * s12;
            side24 += s24 * s24;
        }
    }
    assert!(side24 < side12 * 0.15);
}

#[test]
fn equal_power_pan_balance_preserves_total_power_and_extremes() {
    let (cl, cr) = equal_power_pan_gains(0.0);
    assert!(approx_eq(cl, 1.0, 1.0e-12));
    assert!(approx_eq(cr, 1.0, 1.0e-12));

    let (ll, lr) = equal_power_pan_gains(-1.0);
    assert!(approx_eq(ll * ll + lr * lr, 2.0, 1.0e-12));
    assert!(approx_eq(lr, 0.0, 1.0e-12));

    let (rl, rr) = equal_power_pan_gains(1.0);
    assert!(approx_eq(rl * rl + rr * rr, 2.0, 1.0e-12));
    assert!(approx_eq(rl, 0.0, 1.0e-12));

    for step in -10..=10 {
        let pan = (step as f64) * 0.1;
        let (gl, gr) = equal_power_pan_gains(pan);
        assert!(approx_eq(gl * gl + gr * gr, 2.0, 1.0e-11));
    }
}

#[test]
fn pearson_correlation_and_negative_phase_auto_narrowing_protection() {
    let sr = 48_000.0;
    let cfg = StereoMsWidthConfig {
        sample_rate_hz: sr,
        width_percent: 140.0,
        bass_mono_enabled: false,
        correlation_window_ms: 20.0,
        phase_protection_enabled: true,
        phase_protection_threshold: 0.0,
        phase_protection_min_width_ratio: 0.0,
        phase_protection_attack_ms: 5.0,
        phase_protection_release_ms: 40.0,
        ..StereoMsWidthConfig::default()
    };
    let Ok(mut dsp) = StereoMsWidthShaperDsp::new(cfg) else {
        assert!(false, "相位保护配置构造失败");
        return;
    };

    for i in 0..8_000 {
        let mid_sig = make_tone(500.0, sr, i, 0.0) * 0.25;
        let side_sig = make_tone(700.0, sr, i, 0.3) * 0.85;
        let (l, r) = decode_ms_equal_power(mid_sig, side_sig);
        let _ = dsp.process_frame(l, r);
    }

    let tel = dsp.telemetry();
    assert!(tel.input_correlation < -0.5);
    assert!(tel.protection_gain_scale < 0.45);
    assert!(tel.output_correlation > tel.input_correlation + 0.4);
    assert!(tel.protection_active_frames > 0);
    assert!(matches!(
        tel.guard_status,
        PhaseGuardStatus::ActiveNarrowing | PhaseGuardStatus::MonoCollapsed
    ));
    assert!(!tel.guard_status.description().is_empty());

    for i in 0..12_000 {
        let mono = make_tone(600.0, sr, i, 0.0) * 0.6;
        let _ = dsp.process_frame(mono, mono);
    }
    let recovered = dsp.telemetry();
    assert!(recovered.input_correlation > 0.95);
    assert!(recovered.protection_gain_scale > 0.95);
    assert_eq!(recovered.guard_status, PhaseGuardStatus::Normal);
}

#[test]
fn pure_antiphase_triggers_mono_collapse_protection() {
    let sr = 48_000.0;
    let cfg = StereoMsWidthConfig {
        sample_rate_hz: sr,
        bass_mono_enabled: false,
        correlation_window_ms: 10.0,
        phase_protection_enabled: true,
        phase_protection_threshold: 0.0,
        phase_protection_min_width_ratio: 0.0,
        phase_protection_attack_ms: 2.0,
        phase_protection_release_ms: 50.0,
        ..StereoMsWidthConfig::default()
    };
    let Ok(mut dsp) = StereoMsWidthShaperDsp::new(cfg) else {
        assert!(false, "反相保护配置构造失败");
        return;
    };

    for i in 0..4_000 {
        let s = make_tone(1_000.0, sr, i, 0.0) * 0.7;
        let _ = dsp.process_frame(s, -s);
    }
    let tel = dsp.telemetry();
    assert!(tel.input_correlation < -0.95);
    assert!(tel.protection_gain_scale < 0.02);
    assert_eq!(tel.guard_status, PhaseGuardStatus::MonoCollapsed);
    assert_eq!(tel.guard_status.description(), "严重反相已强制单声道收束");
}

#[test]
fn parameter_smoothing_prevents_zipper_step_jumps() {
    let cfg = StereoMsWidthConfig {
        sample_rate_hz: 48_000.0,
        width_percent: 0.0,
        bass_mono_enabled: false,
        phase_protection_enabled: false,
        smoothing_ms: 20.0,
        ..StereoMsWidthConfig::default()
    };
    let Ok(mut dsp) = StereoMsWidthShaperDsp::new(cfg) else {
        assert!(false, "平滑配置构造失败");
        return;
    };

    let mut updated = cfg;
    updated.width_percent = 200.0;
    assert!(dsp.update_config(updated).is_ok());

    let mut prev_diff = 0.0;
    let mut max_step_delta = 0.0;
    for _ in 0..4_800 {
        let (l, r) = dsp.process_frame(1.0, -1.0);
        let diff = (l - r).abs();
        let step_delta = (diff - prev_diff).abs();
        if step_delta > max_step_delta {
            max_step_delta = step_delta;
        }
        prev_diff = diff;
    }
    assert!(max_step_delta < 0.02);
    assert!(approx_eq(prev_diff, 4.0, 0.05));
}

#[test]
fn block_processing_and_error_handling_messages_are_chinese() {
    let Ok(mut dsp) = StereoMsWidthShaperDsp::new(StereoMsWidthConfig::default()) else {
        assert!(false, "默认块处理构造失败");
        return;
    };

    let mut left = [0.5_f64; 32];
    let mut right_short = [0.5_f64; 16];
    let mismatch = dsp.process_block_in_place(&mut left, &mut right_short);
    assert_eq!(mismatch, Err(MsWidthShaperError::BufferLengthMismatch));
    assert!(
        MsWidthShaperError::BufferLengthMismatch
            .message()
            .contains("长度不一致")
    );

    let mut left_nan = [0.2_f64, f64::NAN];
    let mut right_ok = [0.2_f64, 0.2_f64];
    let non_finite = dsp.process_block_in_place(&mut left_nan, &mut right_ok);
    assert_eq!(non_finite, Err(MsWidthShaperError::NonFiniteSampleDetected));
    assert!(
        MsWidthShaperError::NonFiniteSampleDetected
            .message()
            .contains("非有限")
    );

    let mut l32 = [0.4_f32; 64];
    let mut r32 = [0.2_f32; 64];
    let res = dsp.process_block_f32_in_place(&mut l32, &mut r32);
    assert!(res.is_ok());

    let invalid_cases = [
        StereoMsWidthConfig {
            sample_rate_hz: 1_000.0,
            ..StereoMsWidthConfig::default()
        },
        StereoMsWidthConfig {
            width_percent: 250.0,
            ..StereoMsWidthConfig::default()
        },
        StereoMsWidthConfig {
            pan_balance: 1.5,
            ..StereoMsWidthConfig::default()
        },
        StereoMsWidthConfig {
            bass_mono_freq_hz: 10.0,
            ..StereoMsWidthConfig::default()
        },
        StereoMsWidthConfig {
            smoothing_ms: 0.0,
            ..StereoMsWidthConfig::default()
        },
        StereoMsWidthConfig {
            correlation_window_ms: 1.0,
            ..StereoMsWidthConfig::default()
        },
        StereoMsWidthConfig {
            phase_protection_threshold: 0.9,
            ..StereoMsWidthConfig::default()
        },
        StereoMsWidthConfig {
            phase_protection_min_width_ratio: -0.1,
            ..StereoMsWidthConfig::default()
        },
        StereoMsWidthConfig {
            phase_protection_attack_ms: 0.5,
            ..StereoMsWidthConfig::default()
        },
        StereoMsWidthConfig {
            output_trim_db: 20.0,
            ..StereoMsWidthConfig::default()
        },
    ];
    for bad_cfg in invalid_cases {
        let err = StereoMsWidthShaperDsp::new(bad_cfg);
        assert!(err.is_err());
        if let Err(code) = err {
            assert!(!code.message().is_empty());
        }
    }
}

#[test]
fn bypass_and_non_finite_single_frame_sanitization() {
    let cfg = StereoMsWidthConfig {
        bypass: true,
        width_percent: 0.0,
        ..StereoMsWidthConfig::default()
    };
    let Ok(mut dsp) = StereoMsWidthShaperDsp::new(cfg) else {
        assert!(false, "旁路配置构造失败");
        return;
    };
    let (l, r) = dsp.process_frame(0.75, -0.25);
    assert!(approx_eq(l, 0.75, 1.0e-12));
    assert!(approx_eq(r, -0.25, 1.0e-12));

    let (sl, sr) = dsp.process_frame(f64::NAN, f64::INFINITY);
    assert_eq!(sl, 0.0);
    assert_eq!(sr, 0.0);

    let (f32_l, f32_r) = dsp.process_frame_f32(0.5_f32, -0.5_f32);
    assert!(approx_eq(f32_l as f64, 0.5, 1.0e-6));
    assert!(approx_eq(f32_r as f64, -0.5, 1.0e-6));
}

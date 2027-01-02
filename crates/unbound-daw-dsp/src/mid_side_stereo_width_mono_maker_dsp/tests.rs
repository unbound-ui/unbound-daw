use core::f64::consts::{PI, SQRT_2, TAU};

use super::{
    LinkwitzRiley4Crossover, LowEnergyCompensationMode, MidSideMonoMakerDsp, MonitorMode,
    MonoMakerConfig, MonoMakerCurve, MonoMakerError, OnePoleSmoother, StereoCorrelationMeter,
    WidthMatrixLaw, apply_width_matrix, balance_gains, db_to_linear_f64, decode_mid_side,
    encode_mid_side, exp_f64, flush_denormal_f64, linear_to_db_f64, ln_f64, log10_f64, pow10_f64,
    sanitize_f32, sanitize_f64, sin_cos_f64, sqrt_f64,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn fill_sine_phase(buf: &mut [f64], freq_hz: f64, sr: f64, amp: f64, phase_rad: f64) {
    let mut i = 0usize;
    while i < buf.len() {
        let (s, _) = sin_cos_f64(TAU * freq_hz * (i as f64) / sr + phase_rad);
        buf[i] = amp * s;
        i += 1;
    }
}

fn rms_slice(buf: &[f64]) -> f64 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut acc = 0.0;
    let mut i = 0usize;
    while i < buf.len() {
        acc += buf[i] * buf[i];
        i += 1;
    }
    sqrt_f64(acc / (buf.len() as f64))
}

#[test]
fn pure_core_math_primitives_high_precision() {
    assert!(approx_eq(sqrt_f64(0.0), 0.0, 1.0e-15));
    assert!(approx_eq(sqrt_f64(-4.0), 0.0, 1.0e-15));
    assert!(approx_eq(sqrt_f64(2.0), SQRT_2, 1.0e-14));
    assert!(approx_eq(sqrt_f64(144.0), 12.0, 1.0e-13));
    assert!(approx_eq(sqrt_f64(1.0e-10), 1.0e-5, 1.0e-15));

    let (s0, c0) = sin_cos_f64(0.0);
    let (sh, ch) = sin_cos_f64(PI * 0.5);
    let (sq, cq) = sin_cos_f64(PI * 0.25);
    let (sb, cb) = sin_cos_f64(10.0 * TAU + PI * 0.5);
    assert!(approx_eq(s0, 0.0, 1.0e-15) && approx_eq(c0, 1.0, 1.0e-15));
    assert!(approx_eq(sh, 1.0, 1.0e-14) && approx_eq(ch, 0.0, 1.0e-14));
    assert!(approx_eq(sq, 1.0 / SQRT_2, 1.0e-14) && approx_eq(cq, 1.0 / SQRT_2, 1.0e-14));
    assert!(approx_eq(sb, 1.0, 1.0e-12) && approx_eq(cb, 0.0, 1.0e-12));

    assert!(approx_eq(exp_f64(0.0), 1.0, 1.0e-14));
    assert!(approx_eq(exp_f64(1.0), core::f64::consts::E, 1.0e-13));
    assert!(approx_eq(ln_f64(core::f64::consts::E), 1.0, 1.0e-13));
    assert!(approx_eq(ln_f64(exp_f64(-3.25)), -3.25, 1.0e-12));
    assert!(approx_eq(log10_f64(1_000.0), 3.0, 1.0e-12));
    assert!(approx_eq(pow10_f64(2.0), 100.0, 1.0e-11));

    assert!(approx_eq(db_to_linear_f64(0.0), 1.0, 1.0e-12));
    assert!(approx_eq(
        db_to_linear_f64(6.020_599_913_279_624),
        2.0,
        1.0e-10
    ));
    assert!(approx_eq(
        db_to_linear_f64(-6.020_599_913_279_624),
        0.5,
        1.0e-10
    ));
    assert!(approx_eq(linear_to_db_f64(1.0), 0.0, 1.0e-12));
    assert!(approx_eq(linear_to_db_f64(0.0), -120.0, 1.0e-12));

    assert_eq!(sanitize_f64(f64::NAN), 0.0);
    assert_eq!(sanitize_f64(f64::INFINITY), 0.0);
    assert_eq!(sanitize_f32(f32::NEG_INFINITY), 0.0);
    assert_eq!(flush_denormal_f64(1.0e-35), 0.0);
    assert_eq!(flush_denormal_f64(1.0e-10), 1.0e-10);
}

#[test]
fn validation_and_simplified_chinese_error_messages() {
    type E = MonoMakerError;
    let base = MonoMakerConfig::default();
    assert!(base.validate(48_000.0).is_ok());
    assert_eq!(
        MidSideMonoMakerDsp::new(4_000.0, base),
        Err(E::InvalidSampleRate)
    );
    assert!(E::InvalidSampleRate.message().contains("采样率"));

    let chk = |f: fn(&mut MonoMakerConfig), sr: f64, e: E, kw: &str| {
        let mut c = base;
        f(&mut c);
        assert_eq!(c.validate(sr), Err(e));
        assert!(e.message().contains(kw));
    };
    chk(
        |c| c.crossover_hz = 10.0,
        48_000.0,
        E::InvalidCrossoverFrequency,
        "分频",
    );
    chk(
        |c| c.crossover_hz = 1_900.0,
        8_000.0,
        E::InvalidCrossoverFrequency,
        "分频",
    );
    chk(|c| c.high_width = 2.5, 48_000.0, E::InvalidWidth, "宽度");
    chk(
        |c| c.mono_maker_amount = -0.1,
        48_000.0,
        E::InvalidMonoAmount,
        "单声道",
    );
    chk(|c| c.mid_gain_db = 30.0, 48_000.0, E::InvalidGainDb, "增益");
    chk(
        |c| c.stereo_balance = 1.5,
        48_000.0,
        E::InvalidBalance,
        "平衡",
    );
    chk(
        |c| c.max_compensation_db = 9.0,
        48_000.0,
        E::InvalidMaxCompensationDb,
        "补偿",
    );
    chk(
        |c| c.smoothing_time_ms = 0.1,
        48_000.0,
        E::InvalidSmoothingTimeMs,
        "平滑",
    );
    chk(
        |c| c.correlation_window_ms = 5_000.0,
        48_000.0,
        E::InvalidCorrelationWindowMs,
        "相关",
    );
    chk(
        |c| c.phase_warning_threshold = -1.5,
        48_000.0,
        E::InvalidPhaseWarningThreshold,
        "告警",
    );
}

#[test]
fn mid_side_encode_decode_roundtrip() {
    let pairs = [
        (0.8, 0.8),
        (0.7, -0.7),
        (0.9, -0.2),
        (-0.45, 0.65),
        (0.0, 0.0),
    ];
    let mut i = 0usize;
    while i < pairs.len() {
        let (l, r) = pairs[i];
        let (m, s) = encode_mid_side(l, r);
        let (l2, r2) = decode_mid_side(m, s);
        assert!(approx_eq(l, l2, 1.0e-14) && approx_eq(r, r2, 1.0e-14));
        i += 1;
    }
}

#[test]
fn lr4_crossover_flat_sum_and_minus_6db_at_cutoff() {
    let sr = 48_000.0;
    let fc = 150.0;
    let xover = LinkwitzRiley4Crossover::new(fc, sr);

    assert!(approx_eq(
        linear_to_db_f64(xover.low_magnitude_at(fc)),
        -6.0206,
        0.05
    ));
    assert!(approx_eq(
        linear_to_db_f64(xover.high_magnitude_at(fc)),
        -6.0206,
        0.05
    ));

    let lp_oct = linear_to_db_f64(xover.low_magnitude_at(fc * 2.0));
    let hp_oct = linear_to_db_f64(xover.high_magnitude_at(fc * 0.5));
    assert!(lp_oct < -22.0 && lp_oct > -26.5);
    assert!(hp_oct < -22.0 && hp_oct > -26.5);

    let probe_freqs = [20.0, 50.0, 100.0, 150.0, 300.0, 1_000.0, 5_000.0, 15_000.0];
    let mut i = 0usize;
    while i < probe_freqs.len() {
        let sum_db = linear_to_db_f64(xover.summed_magnitude_at(probe_freqs[i]));
        assert!(approx_eq(sum_db, 0.0, 0.02));
        i += 1;
    }
}

#[test]
fn transparent_passthrough_preserves_rms_across_bands() {
    let sr = 48_000.0;
    let Ok(mut dsp) = MidSideMonoMakerDsp::new(sr, MonoMakerConfig::transparent_passthrough())
    else {
        assert!(false, "初始化透明直通 DSP 失败");
        return;
    };

    let freqs = [60.0, 120.0, 2_000.0];
    let mut f_idx = 0usize;
    while f_idx < freqs.len() {
        dsp.reset();
        let mut left = [0.0_f64; 4_096];
        let mut right = [0.0_f64; 4_096];
        fill_sine_phase(&mut left, freqs[f_idx], sr, 0.6, 0.0);
        fill_sine_phase(&mut right, freqs[f_idx], sr, 0.4, 0.7);
        let in_l = rms_slice(&left[2_048..]);
        let in_r = rms_slice(&right[2_048..]);

        assert!(
            dsp.process_block_in_place_f64(&mut left, &mut right)
                .is_ok()
        );
        assert!(approx_eq(rms_slice(&left[2_048..]), in_l, 0.015));
        assert!(approx_eq(rms_slice(&right[2_048..]), in_r, 0.015));
        f_idx += 1;
    }
}

#[test]
fn low_band_mono_maker_eliminates_low_side_and_keeps_high_stereo() {
    let sr = 48_000.0;
    let cfg = MonoMakerConfig {
        crossover_hz: 150.0,
        mono_maker_amount: 1.0,
        mono_maker_curve: MonoMakerCurve::Linear,
        low_energy_compensation: LowEnergyCompensationMode::Off,
        ..MonoMakerConfig::default()
    };
    let Ok(mut dsp) = MidSideMonoMakerDsp::new(sr, cfg) else {
        assert!(false, "初始化低频单声道收束器失败");
        return;
    };

    let mut left_lo = [0.0_f64; 8_192];
    let mut right_lo = [0.0_f64; 8_192];
    fill_sine_phase(&mut left_lo, 55.0, sr, 0.8, 0.0);
    fill_sine_phase(&mut right_lo, 55.0, sr, 0.2, 0.0);

    let Ok(tele_lo) = dsp.process_block_in_place_f64(&mut left_lo, &mut right_lo) else {
        assert!(false, "低频块处理失败");
        return;
    };
    let mut side_acc = 0.0;
    let mut mid_acc = 0.0;
    let mut i = 4_096usize;
    while i < left_lo.len() {
        let (m, s) = encode_mid_side(left_lo[i], right_lo[i]);
        mid_acc += m * m;
        side_acc += s * s;
        i += 1;
    }
    assert!(sqrt_f64(mid_acc / 4_096.0) > 0.3);
    assert!(sqrt_f64(side_acc / 4_096.0) < 0.005);
    assert!(tele_lo.low_band_correlation > 0.99);

    dsp.reset();
    let mut left_hi = [0.0_f64; 8_192];
    let mut right_hi = [0.0_f64; 8_192];
    fill_sine_phase(&mut left_hi, 2_500.0, sr, 0.5, 0.0);
    fill_sine_phase(&mut right_hi, 2_500.0, sr, 0.5, PI);

    let Ok(tele_hi) = dsp.process_block_in_place_f64(&mut left_hi, &mut right_hi) else {
        assert!(false, "高频块处理失败");
        return;
    };
    assert!(rms_slice(&left_hi[4_096..]) > 0.34);
    assert!(rms_slice(&right_hi[4_096..]) > 0.34);
    assert!(tele_hi.high_band_correlation < -0.95);
}

#[test]
fn mono_maker_curves_progressive_attenuation() {
    let curves = [
        MonoMakerCurve::Linear,
        MonoMakerCurve::Smoothstep,
        MonoMakerCurve::Cosine,
        MonoMakerCurve::HardMono,
    ];
    let mut c_idx = 0usize;
    while c_idx < curves.len() {
        let curve = curves[c_idx];
        assert!(approx_eq(curve.apply(0.0), 0.0, 1.0e-12));
        assert!(approx_eq(curve.apply(1.0), 1.0, 1.0e-12));
        assert!(curve.apply(0.25) <= curve.apply(0.5) && curve.apply(0.5) <= curve.apply(0.75));
        c_idx += 1;
    }

    let sr = 48_000.0;
    let amounts = [0.0, 0.5, 1.0];
    let mut side_rms_values = [0.0_f64; 3];
    let mut a_idx = 0usize;
    while a_idx < amounts.len() {
        let cfg = MonoMakerConfig {
            crossover_hz: 200.0,
            mono_maker_amount: amounts[a_idx],
            mono_maker_curve: MonoMakerCurve::Linear,
            low_energy_compensation: LowEnergyCompensationMode::Off,
            ..MonoMakerConfig::default()
        };
        let Ok(mut dsp) = MidSideMonoMakerDsp::new(sr, cfg) else {
            assert!(false, "初始化渐进衰减 DSP 失败");
            return;
        };
        let mut left = [0.0_f64; 4_096];
        let mut right = [0.0_f64; 4_096];
        fill_sine_phase(&mut left, 60.0, sr, 0.8, 0.0);
        assert!(
            dsp.process_block_in_place_f64(&mut left, &mut right)
                .is_ok()
        );
        let mut s_acc = 0.0;
        let mut k = 2_048usize;
        while k < left.len() {
            let (_, s) = encode_mid_side(left[k], right[k]);
            s_acc += s * s;
            k += 1;
        }
        side_rms_values[a_idx] = sqrt_f64(s_acc / 2_048.0);
        a_idx += 1;
    }
    assert!(side_rms_values[0] > side_rms_values[1]);
    assert!(side_rms_values[1] > side_rms_values[2]);
    assert!(side_rms_values[2] < 0.005);
}

#[test]
fn low_band_energy_compensation_recovers_power_and_caps_safely() {
    let sr = 48_000.0;
    let cfg_off = MonoMakerConfig {
        crossover_hz: 200.0,
        mono_maker_amount: 1.0,
        mono_maker_curve: MonoMakerCurve::Linear,
        low_energy_compensation: LowEnergyCompensationMode::Off,
        ..MonoMakerConfig::default()
    };
    let cfg_adapt = MonoMakerConfig {
        low_energy_compensation: LowEnergyCompensationMode::AdaptiveRms,
        max_compensation_db: 3.0,
        ..cfg_off
    };

    let Ok(mut dsp_off) = MidSideMonoMakerDsp::new(sr, cfg_off) else {
        assert!(false, "初始化无补偿 DSP 失败");
        return;
    };
    let Ok(mut dsp_adapt) = MidSideMonoMakerDsp::new(sr, cfg_adapt) else {
        assert!(false, "初始化自适应补偿 DSP 失败");
        return;
    };

    let mut l_off = [0.0_f64; 12_000];
    let mut r_off = [0.0_f64; 12_000];
    fill_sine_phase(&mut l_off, 60.0, sr, 0.8, 0.0);
    let mut l_adapt = l_off;
    let mut r_adapt = r_off;
    let in_rms = rms_slice(&l_off[6_000..]);
    let in_power = in_rms * in_rms;

    let Ok(tele_off) = dsp_off.process_block_in_place_f64(&mut l_off, &mut r_off) else {
        assert!(false, "无补偿块处理失败");
        return;
    };
    let Ok(tele_adapt) = dsp_adapt.process_block_in_place_f64(&mut l_adapt, &mut r_adapt) else {
        assert!(false, "自适应补偿块处理失败");
        return;
    };

    let p_off = rms_slice(&l_off[6_000..]) * rms_slice(&l_off[6_000..])
        + rms_slice(&r_off[6_000..]) * rms_slice(&r_off[6_000..]);
    let p_adapt = rms_slice(&l_adapt[6_000..]) * rms_slice(&l_adapt[6_000..])
        + rms_slice(&r_adapt[6_000..]) * rms_slice(&r_adapt[6_000..]);

    assert!(approx_eq(tele_off.low_energy_compensation_db, 0.0, 0.01));
    assert!(tele_adapt.low_energy_compensation_db > 2.0);
    assert!(tele_adapt.low_energy_compensation_db <= 3.05);
    assert!(p_adapt > p_off * 1.5);
    assert!(approx_eq(p_adapt, in_power, in_power * 0.12));

    dsp_adapt.reset();
    let mut anti_l = [0.0_f64; 4_096];
    let mut anti_r = [0.0_f64; 4_096];
    fill_sine_phase(&mut anti_l, 60.0, sr, 0.5, 0.0);
    fill_sine_phase(&mut anti_r, 60.0, sr, 0.5, PI);
    let Ok(tele_anti) = dsp_adapt.process_block_in_place_f64(&mut anti_l, &mut anti_r) else {
        assert!(false, "纯反相信号块处理失败");
        return;
    };
    assert!(tele_anti.low_energy_compensation_db.is_finite());
    assert!(tele_anti.low_energy_compensation_db <= 3.05);
}

#[test]
fn high_band_width_matrix_standard_and_constant_power() {
    let (m0, s0) = apply_width_matrix(0.5, 0.5, 0.0, WidthMatrixLaw::Standard);
    let (m2, s2) = apply_width_matrix(0.5, 0.5, 2.0, WidthMatrixLaw::Standard);
    assert!(approx_eq(m0, 0.5, 1.0e-12) && approx_eq(s0, 0.0, 1.0e-12));
    assert!(approx_eq(m2, 0.5, 1.0e-12) && approx_eq(s2, 1.0, 1.0e-12));

    let widths = [0.0, 0.5, 1.0, 1.5, 2.0];
    let mut i = 0usize;
    while i < widths.len() {
        let (mc, sc) = apply_width_matrix(0.6, 0.6, widths[i], WidthMatrixLaw::ConstantPower);
        assert!(approx_eq(mc * mc + sc * sc, 0.72, 1.0e-12));
        i += 1;
    }

    let (bl0, br0) = balance_gains(0.0);
    let (bl_l, br_l) = balance_gains(-1.0);
    assert!(approx_eq(bl0, 1.0, 1.0e-12) && approx_eq(br0, 1.0, 1.0e-12));
    assert!(approx_eq(bl_l, SQRT_2, 1.0e-12) && approx_eq(br_l, 0.0, 1.0e-12));
}

#[test]
fn correlation_meter_tracks_in_phase_quadrature_and_antiphase() {
    let sr = 48_000.0;
    let mut meter = StereoCorrelationMeter::new(50.0, sr);

    let mut i = 0usize;
    while i < 12_000 {
        let (s, _) = sin_cos_f64(TAU * 440.0 * (i as f64) / sr);
        meter.push(s * 0.5, s * 0.5);
        i += 1;
    }
    assert!(meter.correlation() > 0.99);

    meter.reset();
    let mut j = 0usize;
    while j < 12_000 {
        let (s, c) = sin_cos_f64(TAU * 440.0 * (j as f64) / sr);
        meter.push(s * 0.5, c * 0.5);
        j += 1;
    }
    assert!(meter.correlation().abs() < 0.05);

    meter.reset();
    let mut k = 0usize;
    while k < 12_000 {
        let (s, _) = sin_cos_f64(TAU * 440.0 * (k as f64) / sr);
        meter.push(s * 0.5, -s * 0.5);
        k += 1;
    }
    assert!(meter.correlation() < -0.99);
    assert!(meter.min_correlation_hold() < -0.95);
    assert!(meter.snapshot().side_to_mid_db > 50.0);
}

#[test]
fn dual_band_correlation_and_phase_warning_telemetry() {
    let sr = 48_000.0;
    let cfg = MonoMakerConfig {
        crossover_hz: 200.0,
        mono_maker_amount: 1.0,
        mono_maker_curve: MonoMakerCurve::HardMono,
        low_energy_compensation: LowEnergyCompensationMode::Off,
        correlation_window_ms: 50.0,
        phase_warning_threshold: 0.0,
        ..MonoMakerConfig::default()
    };
    let Ok(mut dsp) = MidSideMonoMakerDsp::new(sr, cfg) else {
        assert!(false, "初始化双频段相关性测试 DSP 失败");
        return;
    };

    let mut left = [0.0_f64; 12_000];
    let mut right = [0.0_f64; 12_000];
    let mut i = 0usize;
    while i < left.len() {
        let (lo_s, _) = sin_cos_f64(TAU * 60.0 * (i as f64) / sr);
        let (hi_s, _) = sin_cos_f64(TAU * 3_000.0 * (i as f64) / sr);
        left[i] = 0.35 * lo_s + 0.6 * hi_s;
        right[i] = 0.1 * lo_s - 0.6 * hi_s;
        i += 1;
    }

    let Ok(tele) = dsp.process_block_in_place_f64(&mut left, &mut right) else {
        assert!(false, "双频段相关性块处理失败");
        return;
    };
    assert!(tele.low_band_correlation > 0.99);
    assert!(tele.high_band_correlation < -0.95);
    assert!(tele.output_correlation < 0.0 && tele.phase_warning_active);
    assert_eq!(tele.frames_processed, 12_000);

    dsp.reset_meters();
    let cleared = dsp.telemetry();
    assert_eq!(cleared.output_peak_left, 0.0);
    assert_eq!(cleared.output_peak_right, 0.0);
}

#[test]
fn monitor_modes_and_smoother_step_response() {
    let sr = 48_000.0;
    let mut smoother = OnePoleSmoother::new(0.0, 10.0, sr);
    smoother.set_target(1.0);
    let first = smoother.next();
    assert!(first > 0.0 && first < 0.05);
    let mut n = 0usize;
    while n < 4_800 {
        smoother.next();
        n += 1;
    }
    assert!(approx_eq(smoother.current(), 1.0, 1.0e-3));

    let mut cfg = MonoMakerConfig::transparent_passthrough();
    cfg.monitor_mode = MonitorMode::MidOnly;
    let Ok(mut dsp) = MidSideMonoMakerDsp::new(sr, cfg) else {
        assert!(false, "初始化监听模式 DSP 失败");
        return;
    };
    let (ml, mr) = dsp.process_sample_f64(0.8, 0.2);
    assert!(approx_eq(ml, mr, 1.0e-12));

    cfg.monitor_mode = MonitorMode::SideOnly;
    assert!(dsp.set_config(cfg).is_ok());
    let (sl, sr_out) = dsp.process_sample_f64(0.8, 0.2);
    assert!(approx_eq(sl, -sr_out, 1.0e-12));

    cfg.monitor_mode = MonitorMode::Bypass;
    assert!(dsp.set_config(cfg).is_ok());
    let (bl, br) = dsp.process_sample_f64(0.6, -0.3);
    assert!(approx_eq(bl, 0.6, 1.0e-12) && approx_eq(br, -0.3, 1.0e-12));
}

#[test]
fn block_apis_error_handling_and_nan_safety() {
    let sr = 48_000.0;
    let Ok(mut dsp) = MidSideMonoMakerDsp::new(sr, MonoMakerConfig::mastering_tight_bass()) else {
        assert!(false, "初始化预设 DSP 失败");
        return;
    };

    let mut l_short = [0.0_f64; 8];
    let mut r_long = [0.0_f64; 16];
    assert_eq!(
        dsp.process_block_in_place_f64(&mut l_short, &mut r_long),
        Err(MonoMakerError::MismatchedChannelBuffers)
    );

    let mut odd = [0.1_f32; 5];
    assert_eq!(
        dsp.process_interleaved_in_place_f32(&mut odd),
        Err(MonoMakerError::OddInterleavedLength)
    );

    let mut even = [0.2_f32, -0.1, f32::NAN, f32::INFINITY, 0.3, 0.3];
    let Ok(tele) = dsp.process_interleaved_in_place_f32(&mut even) else {
        assert!(false, "交错立体声处理失败");
        return;
    };
    let mut idx = 0usize;
    while idx < even.len() {
        assert!(even[idx].is_finite());
        idx += 1;
    }
    assert!(tele.output_correlation.is_finite());

    let mut l32 = [0.4_f32; 64];
    let mut r32 = [-0.2_f32; 64];
    assert!(dsp.process_block_in_place_f32(&mut l32, &mut r32).is_ok());
    assert!(l32[63].is_finite() && r32[63].is_finite());
}

#[test]
fn presets_and_multi_sample_rate_reconfiguration() {
    let presets = [
        MonoMakerConfig::transparent_passthrough(),
        MonoMakerConfig::mastering_tight_bass(),
        MonoMakerConfig::vinyl_safe_cut(),
    ];
    let rates = [44_100.0, 48_000.0, 96_000.0, 192_000.0];

    let mut p_idx = 0usize;
    while p_idx < presets.len() {
        let Ok(mut dsp) = MidSideMonoMakerDsp::new(48_000.0, presets[p_idx]) else {
            assert!(false, "预设初始化失败");
            return;
        };
        let mut r_idx = 0usize;
        while r_idx < rates.len() {
            assert!(dsp.set_sample_rate(rates[r_idx]).is_ok());
            assert_eq!(dsp.sample_rate_hz(), rates[r_idx]);
            let (l, r) = dsp.process_sample_f64(0.5, -0.25);
            assert!(l.is_finite() && r.is_finite());
            let fc = dsp.config().crossover_hz;
            let xo = dsp.crossover();
            assert!(approx_eq(
                linear_to_db_f64(xo.summed_magnitude_at(fc)),
                0.0,
                0.02
            ));
            assert!(approx_eq(
                linear_to_db_f64(xo.low_magnitude_at(fc)),
                -6.0206,
                0.05
            ));
            assert!(approx_eq(
                linear_to_db_f64(xo.high_magnitude_at(fc)),
                -6.0206,
                0.05
            ));
            r_idx += 1;
        }
        p_idx += 1;
    }
}

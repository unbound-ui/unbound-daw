use super::{
    MidSideTiltEq, MidSideTiltEqConfig, MidSideTiltEqError, MonoMakerSlope, decode_mid_side,
    encode_mid_side,
};
use core::f32::consts::PI;

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn sin_test(x: f32) -> f32 {
    let mut t = x;
    let two_pi = 2.0 * PI;
    while t > PI {
        t -= two_pi;
    }
    while t < -PI {
        t += two_pi;
    }
    if t > PI * 0.5 {
        t = PI - t;
    } else if t < -PI * 0.5 {
        t = -PI - t;
    }
    let x2 = t * t;
    t * (1.0
        + x2 * (-1.0 / 6.0 + x2 * (1.0 / 120.0 + x2 * (-1.0 / 5040.0 + x2 * (1.0 / 362880.0)))))
}

fn measure_sine_rms(
    proc: &mut MidSideTiltEq,
    freq_hz: f32,
    sample_rate: f32,
    left_amp: f32,
    right_amp: f32,
    frames: usize,
) -> (f32, f32) {
    let mut sum_m = 0.0_f64;
    let mut sum_s = 0.0_f64;
    let warmup = frames / 2;
    let mut i = 0;
    while i < frames {
        let phase = 2.0 * PI * freq_hz * (i as f32) / sample_rate;
        let w = sin_test(phase);
        let (out_l, out_r) = proc.process_sample(left_amp * w, right_amp * w);
        if i >= warmup {
            let (m, s) = encode_mid_side(out_l, out_r);
            sum_m += (m as f64) * (m as f64);
            sum_s += (s as f64) * (s as f64);
        }
        i += 1;
    }
    let count = (frames - warmup) as f64;
    ((sum_m / count) as f32, (sum_s / count) as f32)
}

#[test]
fn test_mid_side_roundtrip_identity() {
    let samples = [(0.5_f32, -0.25_f32), (1.0, 1.0), (-0.8, 0.3), (0.0, 0.0)];
    let mut i = 0;
    while i < samples.len() {
        let (l, r) = samples[i];
        let (m, s) = encode_mid_side(l, r);
        let (l2, r2) = decode_mid_side(m, s);
        assert!(abs_f32(l - l2) < 1.0e-6);
        assert!(abs_f32(r - r2) < 1.0e-6);
        i += 1;
    }
}

#[test]
fn test_config_validation_chinese_errors() {
    let mut cfg = MidSideTiltEqConfig::default();
    cfg.sample_rate = 1_000.0;
    assert_eq!(
        MidSideTiltEq::new(cfg).err(),
        Some(MidSideTiltEqError::InvalidSampleRate)
    );

    let mut cfg = MidSideTiltEqConfig::default();
    cfg.pivot_freq_hz = 10.0;
    assert_eq!(
        MidSideTiltEq::new(cfg).err(),
        Some(MidSideTiltEqError::InvalidPivotFrequency)
    );

    let mut cfg = MidSideTiltEqConfig::default();
    cfg.mid_tilt_db = 20.0;
    assert_eq!(
        MidSideTiltEq::new(cfg).err(),
        Some(MidSideTiltEqError::InvalidTiltDb)
    );

    let mut cfg = MidSideTiltEqConfig::default();
    cfg.side_mono_freq_hz = 5.0;
    assert_eq!(
        MidSideTiltEq::new(cfg).err(),
        Some(MidSideTiltEqError::InvalidSideMonoFreq)
    );

    let mut cfg = MidSideTiltEqConfig::default();
    cfg.mix = 1.5;
    assert_eq!(
        MidSideTiltEq::new(cfg).err(),
        Some(MidSideTiltEqError::InvalidMix)
    );

    let mut cfg = MidSideTiltEqConfig::default();
    cfg.smoothing_ms = f32::NAN;
    assert_eq!(
        MidSideTiltEq::new(cfg).err(),
        Some(MidSideTiltEqError::NonFiniteParameter)
    );

    let msg = MidSideTiltEqError::MismatchedChannelLength.message_zh();
    assert!(!msg.is_empty());
    assert!(msg.contains("长度不一致"));
}

#[test]
fn test_flat_tilt_unity_and_bypass() {
    let cfg = MidSideTiltEqConfig {
        side_mono_enabled: false,
        smoothing_ms: 0.0,
        ..MidSideTiltEqConfig::default()
    };
    let proc_res = MidSideTiltEq::new(cfg);
    assert!(proc_res.is_ok());
    let Ok(mut proc) = proc_res else {
        return;
    };

    let (out_l, out_r) = proc.process_sample(0.4, -0.2);
    assert!(abs_f32(out_l - 0.4) < 1.0e-5);
    assert!(abs_f32(out_r + 0.2) < 1.0e-5);

    proc.set_bypass(true);
    let (bp_l, bp_r) = proc.process_sample(-0.6, 0.7);
    assert!(abs_f32(bp_l + 0.6) < 1.0e-6);
    assert!(abs_f32(bp_r - 0.7) < 1.0e-6);
}

#[test]
fn test_positive_tilt_brightens_and_negative_warms() {
    let sr = 48_000.0;
    let bright_cfg = MidSideTiltEqConfig {
        sample_rate: sr,
        pivot_freq_hz: 1_000.0,
        mid_tilt_db: 6.0,
        side_mono_enabled: false,
        smoothing_ms: 0.0,
        ..MidSideTiltEqConfig::default()
    };
    let Ok(mut bright_lo) = MidSideTiltEq::new(bright_cfg) else {
        return;
    };
    let Ok(mut bright_hi) = MidSideTiltEq::new(bright_cfg) else {
        return;
    };
    let (lo_e, _) = measure_sine_rms(&mut bright_lo, 100.0, sr, 0.5, 0.5, 4_096);
    let (hi_e, _) = measure_sine_rms(&mut bright_hi, 8_000.0, sr, 0.5, 0.5, 4_096);
    assert!(hi_e > lo_e * 3.0);

    let warm_cfg = MidSideTiltEqConfig {
        mid_tilt_db: -6.0,
        ..bright_cfg
    };
    let Ok(mut warm_lo) = MidSideTiltEq::new(warm_cfg) else {
        return;
    };
    let Ok(mut warm_hi) = MidSideTiltEq::new(warm_cfg) else {
        return;
    };
    let (wlo_e, _) = measure_sine_rms(&mut warm_lo, 100.0, sr, 0.5, 0.5, 4_096);
    let (whi_e, _) = measure_sine_rms(&mut warm_hi, 8_000.0, sr, 0.5, 0.5, 4_096);
    assert!(wlo_e > whi_e * 3.0);
}

#[test]
fn test_side_low_frequency_mono_maker() {
    let sr = 48_000.0;
    let slopes = [
        MonoMakerSlope::Slope6Db,
        MonoMakerSlope::Slope12Db,
        MonoMakerSlope::Slope24Db,
    ];
    let mut prev_low_side = 10.0_f32;
    let mut s_idx = 0;
    while s_idx < slopes.len() {
        let cfg = MidSideTiltEqConfig {
            sample_rate: sr,
            side_mono_enabled: true,
            side_mono_freq_hz: 180.0,
            side_mono_slope: slopes[s_idx],
            smoothing_ms: 0.0,
            ..MidSideTiltEqConfig::default()
        };
        let Ok(mut proc_lo) = MidSideTiltEq::new(cfg) else {
            return;
        };
        let Ok(mut proc_hi) = MidSideTiltEq::new(cfg) else {
            return;
        };
        let (_, low_side) = measure_sine_rms(&mut proc_lo, 45.0, sr, 0.5, -0.5, 8_192);
        let (_, high_side) = measure_sine_rms(&mut proc_hi, 2_000.0, sr, 0.5, -0.5, 8_192);
        assert!(low_side < high_side * 0.25);
        assert!(low_side < prev_low_side);
        prev_low_side = low_side;
        s_idx += 1;
    }
}

#[test]
fn test_denormal_and_nonfinite_protection() {
    let cfg = MidSideTiltEqConfig::default();
    let Ok(mut proc) = MidSideTiltEq::new(cfg) else {
        return;
    };
    let (o1, o2) = proc.process_sample(f32::NAN, f32::INFINITY);
    assert!(o1.is_finite() && o1 == 0.0);
    assert!(o2.is_finite() && o2 == 0.0);

    let (o3, o4) = proc.process_sample(1.0e-30, -1.0e-35);
    assert!(o3.is_finite() && o3 == 0.0);
    assert!(o4.is_finite() && o4 == 0.0);

    let tel = proc.telemetry();
    assert!(tel.sanitized_samples >= 4);
    assert_eq!(tel.frames_processed, 2);
}

#[test]
fn test_parameter_smoothing_avoids_step_jump() {
    let cfg = MidSideTiltEqConfig {
        mid_gain_db: 0.0,
        smoothing_ms: 20.0,
        side_mono_enabled: false,
        ..MidSideTiltEqConfig::default()
    };
    let Ok(mut proc) = MidSideTiltEq::new(cfg) else {
        return;
    };
    let (y0, _) = proc.process_sample(0.5, 0.5);
    assert!(abs_f32(y0 - 0.5) < 1.0e-4);

    let mut next_cfg = cfg;
    next_cfg.mid_gain_db = 12.0;
    assert!(proc.set_config(next_cfg).is_ok());
    let (y1, _) = proc.process_sample(0.5, 0.5);
    assert!(y1 > y0 && y1 < 0.6);

    let mut i = 0;
    let mut last = y1;
    while i < 8_000 {
        let (yl, _) = proc.process_sample(0.5, 0.5);
        last = yl;
        i += 1;
    }
    assert!(last > 1.8);
}

#[test]
fn test_process_block_and_mismatch_error() {
    let cfg = MidSideTiltEqConfig::default();
    let Ok(mut proc) = MidSideTiltEq::new(cfg) else {
        return;
    };
    let mut left = [0.2_f32; 16];
    let mut right = [0.2_f32; 8];
    assert_eq!(
        proc.process_block(&mut left, &mut right),
        Err(MidSideTiltEqError::MismatchedChannelLength)
    );

    let mut l_ok = [0.25_f32; 64];
    let mut r_ok = [0.25_f32; 64];
    assert!(proc.process_block(&mut l_ok, &mut r_ok).is_ok());
    let tel = proc.telemetry();
    assert_eq!(tel.frames_processed, 64);
    assert!(tel.stereo_correlation > 0.99);
}

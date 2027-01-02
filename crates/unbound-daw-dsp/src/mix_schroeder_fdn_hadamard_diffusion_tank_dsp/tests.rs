use super::{
    DiffusionTankConfig, ReverbError, SchroederFdnDiffusionTank, apply_hadamard_8x8,
    compute_rt60_feedback_gain,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    let diff = if a >= b { a - b } else { b - a };
    diff <= eps
}

fn l2_norm_8(v: [f64; 8]) -> f64 {
    let mut sum = 0.0;
    let mut i = 0usize;
    while i < 8 {
        sum += v[i] * v[i];
        i += 1;
    }
    sum
}

#[test]
fn hadamard_8x8_is_orthogonal_and_energy_preserving() {
    let input = [1.0, -0.5, 0.25, 0.75, -0.8, 0.4, -0.1, 0.6];
    let mixed = apply_hadamard_8x8(input);
    assert!(approx_eq(l2_norm_8(input), l2_norm_8(mixed), 1.0e-12));

    let restored = apply_hadamard_8x8(mixed);
    let mut i = 0usize;
    while i < 8 {
        assert!(approx_eq(input[i], restored[i], 1.0e-12));
        i += 1;
    }
}

#[test]
fn rt60_feedback_gain_matches_minus_60db_decay() {
    let sr = 48000.0;
    let rt60 = 2.0;
    let delay = 2400.0;
    let g = compute_rt60_feedback_gain(delay, sr, rt60);
    let loops = (sr * rt60) / delay;
    let mut amp = 1.0;
    let mut i = 0usize;
    while i < loops as usize {
        amp *= g;
        i += 1;
    }
    assert!(approx_eq(amp, 0.001, 1.0e-4));
}

#[test]
fn config_validation_rejects_invalid_parameters_with_chinese_errors() {
    let mut cfg = DiffusionTankConfig::default();
    cfg.sample_rate_hz = 1000.0;
    assert_eq!(cfg.validate(), Err(ReverbError::InvalidSampleRate));
    assert!(
        ReverbError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    cfg = DiffusionTankConfig::default();
    cfg.decay_rt60_s = 0.01;
    assert_eq!(cfg.validate(), Err(ReverbError::InvalidDecayTime));
    assert!(ReverbError::InvalidDecayTime.message_zh().contains("RT60"));

    cfg = DiffusionTankConfig::default();
    cfg.damping = 1.0;
    assert_eq!(cfg.validate(), Err(ReverbError::InvalidDamping));

    cfg = DiffusionTankConfig::default();
    cfg.diffusion = 0.99;
    assert_eq!(cfg.validate(), Err(ReverbError::InvalidDiffusion));

    cfg = DiffusionTankConfig::default();
    cfg.low_cut_hz = 1500.0;
    cfg.high_cut_hz = 1200.0;
    assert_eq!(cfg.validate(), Err(ReverbError::InvalidCrossoverCutoff));
    assert!(
        ReverbError::InvalidCrossoverCutoff
            .message_zh()
            .contains("低切频率")
    );

    cfg = DiffusionTankConfig::default();
    cfg.wet_mix = f64::NAN;
    assert_eq!(cfg.validate(), Err(ReverbError::InvalidWetMix));

    cfg = DiffusionTankConfig::default();
    cfg.output_gain_db = 24.0;
    assert_eq!(cfg.validate(), Err(ReverbError::InvalidOutputGain));
}

#[test]
fn impulse_response_builds_smooth_decorrelated_stereo_tail() {
    let mut cfg = DiffusionTankConfig::default();
    cfg.pre_delay_ms = 0.0;
    cfg.wet_mix = 1.0;
    cfg.decay_rt60_s = 1.5;
    cfg.early_level = 0.25;
    cfg.late_level = 0.9;
    let mut tank = match SchroederFdnDiffusionTank::new(cfg) {
        Ok(t) => t,
        Err(_) => return assert!(false),
    };

    let mut early_energy = 0.0;
    let mut late_energy = 0.0;
    let mut cross_corr = 0.0;
    let mut norm_l = 0.0;
    let mut norm_r = 0.0;

    let total = 24000usize;
    let mut n = 0usize;
    while n < total {
        let in_s = if n == 0 { 1.0 } else { 0.0 };
        let (out_l, out_r) = tank.process_sample(in_s, in_s);
        assert!(out_l.is_finite() && out_r.is_finite());
        let e = out_l * out_l + out_r * out_r;
        if n < 8000 {
            early_energy += e;
        } else if n >= 16000 {
            late_energy += e;
        }
        cross_corr += out_l * out_r;
        norm_l += out_l * out_l;
        norm_r += out_r * out_r;
        n += 1;
    }

    assert!(early_energy > 1.0e-4);
    assert!(late_energy > 1.0e-6);
    assert!(late_energy < early_energy);
    assert!(norm_l > 0.0 && norm_r > 0.0);
    let denom = norm_l.sqrt() * norm_r.sqrt();
    let corr = (cross_corr / denom).abs();
    assert!(corr < 0.85);
}

#[test]
fn freeze_mode_sustains_tank_energy_without_decay() {
    let mut cfg = DiffusionTankConfig::default();
    cfg.pre_delay_ms = 0.0;
    cfg.wet_mix = 1.0;
    cfg.decay_rt60_s = 1.0;
    cfg.damping = 0.0;
    cfg.mod_depth_ms = 0.0;
    let mut tank = match SchroederFdnDiffusionTank::new(cfg) {
        Ok(t) => t,
        Err(_) => return assert!(false),
    };

    let mut n = 0usize;
    while n < 4096 {
        let s = if n < 128 { 0.4 } else { 0.0 };
        let _ = tank.process_sample(s, -s);
        n += 1;
    }
    tank.set_freeze(true);
    let mut m = 0usize;
    while m < 2048 {
        let _ = tank.process_sample(0.0, 0.0);
        m += 1;
    }
    let e_start = tank.telemetry().tank_energy;
    assert!(e_start > 1.0e-4);
    assert!(tank.telemetry().freeze_active);

    let mut k = 0usize;
    while k < 16000 {
        let _ = tank.process_sample(0.0, 0.0);
        k += 1;
    }
    let e_later = tank.telemetry().tank_energy;
    assert!(e_later > e_start * 0.5);
}

#[test]
fn bypass_and_reset_behave_deterministically() {
    let mut cfg = DiffusionTankConfig::default();
    cfg.bypass = true;
    let mut tank = match SchroederFdnDiffusionTank::new(cfg) {
        Ok(t) => t,
        Err(_) => return assert!(false),
    };
    let (out_l, out_r) = tank.process_sample(0.37, -0.52);
    assert!(approx_eq(out_l, 0.37, 1.0e-12));
    assert!(approx_eq(out_r, -0.52, 1.0e-12));

    tank.set_bypass(false);
    let mut i = 0usize;
    while i < 512 {
        let _ = tank.process_sample(0.5, 0.5);
        i += 1;
    }
    assert!(tank.telemetry().processed_frames > 1);
    tank.reset();
    let t = tank.telemetry();
    assert_eq!(t.processed_frames, 0);
    assert_eq!(t.tank_energy, 0.0);
    assert_eq!(t.clipped_samples, 0);
}

#[test]
fn block_processing_validates_buffers_and_non_finite_values() {
    let cfg = DiffusionTankConfig::default();
    let mut tank = match SchroederFdnDiffusionTank::new(cfg) {
        Ok(t) => t,
        Err(_) => return assert!(false),
    };

    let mut l_short = [0.0f64; 4];
    let mut r_long = [0.0f64; 8];
    assert_eq!(
        tank.process_block_f64(&mut l_short, &mut r_long),
        Err(ReverbError::InvalidBufferLength)
    );

    let mut l_nan = [0.0f64, f64::NAN, 0.0, 0.0];
    let mut r_ok = [0.0f64; 4];
    assert_eq!(
        tank.process_block_f64(&mut l_nan, &mut r_ok),
        Err(ReverbError::NonFiniteInput)
    );

    let mut l_f32 = [0.5f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let mut r_f32 = [-0.5f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    assert_eq!(tank.process_block_f32(&mut l_f32, &mut r_f32), Ok(()));
    assert!(l_f32[0].is_finite() && r_f32[0].is_finite());

    let (san_l, san_r) = tank.process_sample(f64::INFINITY, f64::NEG_INFINITY);
    assert!(san_l.is_finite() && san_r.is_finite());
    assert!(tank.telemetry().non_finite_resets >= 1);
}

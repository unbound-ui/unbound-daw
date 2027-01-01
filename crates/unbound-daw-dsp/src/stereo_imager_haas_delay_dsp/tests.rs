use super::*;

#[test]
fn config_validation_returns_chinese_errors() {
    let mut cfg = HaasDelayConfig::default();
    cfg.sample_rate_hz = 4000.0;
    assert_eq!(cfg.validate(), Err(HaasDelayError::InvalidSampleRate));
    assert!(
        HaasDelayError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    cfg = HaasDelayConfig::default();
    cfg.delay_ms = 0.5;
    assert_eq!(cfg.validate(), Err(HaasDelayError::InvalidDelayMs));
    assert!(
        HaasDelayError::InvalidDelayMs
            .message_zh()
            .contains("1.0 ms")
    );

    cfg = HaasDelayConfig::default();
    cfg.delay_ms = 40.0;
    assert_eq!(cfg.validate(), Err(HaasDelayError::InvalidDelayMs));

    cfg = HaasDelayConfig::default();
    cfg.low_crossover_hz = 20.0;
    assert_eq!(cfg.validate(), Err(HaasDelayError::InvalidCrossoverHz));

    cfg = HaasDelayConfig::default();
    cfg.width = 2.5;
    assert_eq!(cfg.validate(), Err(HaasDelayError::InvalidWidth));

    cfg = HaasDelayConfig::default();
    cfg.mix = 1.2;
    assert_eq!(cfg.validate(), Err(HaasDelayError::InvalidMix));

    cfg = HaasDelayConfig::default();
    cfg.correlation_floor = -1.5;
    assert_eq!(cfg.validate(), Err(HaasDelayError::InvalidCorrelationFloor));

    cfg = HaasDelayConfig::default();
    cfg.output_gain = 5.0;
    assert_eq!(cfg.validate(), Err(HaasDelayError::InvalidOutputGain));

    cfg = HaasDelayConfig::default();
    cfg.smoothing_ms = 0.0;
    assert_eq!(cfg.validate(), Err(HaasDelayError::InvalidSmoothingMs));
}

#[test]
fn delay_line_fractional_interpolation_matches_expected_offset() {
    let mut cfg = HaasDelayConfig::default();
    cfg.sample_rate_hz = 48000.0;
    cfg.delay_ms = 2.0;
    cfg.target = HaasDelayTarget::Right;
    cfg.low_bypass_enabled = false;
    cfg.anti_phase_protect = false;
    cfg.mix = 1.0;
    cfg.width = 1.0;

    let mut proc = match StereoImagerHaasDelay::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败: {}", err);
            return;
        }
    };

    let expected_delay = 96usize;
    let mut peak_l_idx = 0usize;
    let mut peak_r_idx = 0usize;
    let mut peak_l = 0.0_f32;
    let mut peak_r = 0.0_f32;

    for i in 0..200usize {
        let impulse = if i == 0 { 1.0 } else { 0.0 };
        let (out_l, out_r) = proc.process_frame(impulse, impulse);
        if abs_f32(out_l) > peak_l {
            peak_l = abs_f32(out_l);
            peak_l_idx = i;
        }
        if abs_f32(out_r) > peak_r {
            peak_r = abs_f32(out_r);
            peak_r_idx = i;
        }
    }

    assert_eq!(peak_l_idx, 0);
    assert_eq!(peak_r_idx, expected_delay);
    assert!(peak_r > 0.9);
}

#[test]
fn low_frequency_mono_bypass_keeps_sub_bass_compact() {
    let mut cfg = HaasDelayConfig::default();
    cfg.sample_rate_hz = 48000.0;
    cfg.delay_ms = 15.0;
    cfg.low_bypass_enabled = true;
    cfg.low_crossover_hz = 250.0;
    cfg.anti_phase_protect = false;
    cfg.mix = 1.0;
    cfg.width = 1.0;

    let mut proc = match StereoImagerHaasDelay::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败: {}", err);
            return;
        }
    };

    let mut side_energy = 0.0_f32;
    let mut mid_energy = 0.0_f32;
    for i in 0..4000usize {
        let phase = 2.0 * PI_F32 * 50.0 * (i as f32) / 48000.0;
        let x = approx_sin_f32(phase) * 0.5;
        let (out_l, out_r) = proc.process_frame(x, x);
        if i >= 2000 {
            let mid = 0.5 * (out_l + out_r);
            let side = 0.5 * (out_l - out_r);
            mid_energy += mid * mid;
            side_energy += side * side;
        }
    }

    assert!(mid_energy > 10.0);
    assert!(side_energy < mid_energy * 0.12);
}

#[test]
fn anti_phase_input_triggers_correlation_protection() {
    let mut cfg = HaasDelayConfig::default();
    cfg.sample_rate_hz = 48000.0;
    cfg.delay_ms = 1.0;
    cfg.low_bypass_enabled = false;
    cfg.anti_phase_protect = true;
    cfg.correlation_floor = 0.0;
    cfg.width = 1.5;
    cfg.mix = 1.0;
    cfg.smoothing_ms = 5.0;

    let mut proc = match StereoImagerHaasDelay::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败: {}", err);
            return;
        }
    };

    for i in 0..6000usize {
        let phase = 2.0 * PI_F32 * 100.0 * (i as f32) / 48000.0;
        let sig = approx_sin_f32(phase) * 0.5;
        let _ = proc.process_frame(sig, -sig);
    }

    let tel = proc.telemetry();
    assert!(tel.correlation < 0.0);
    assert!(tel.phase_alert);
    assert!(tel.protection_active_frames > 100);
    assert!(tel.protection_factor < 0.5);
}

#[test]
fn bypass_and_zero_mix_pass_through_cleanly() {
    let mut cfg = HaasDelayConfig::default();
    cfg.bypass = true;
    let mut proc = match StereoImagerHaasDelay::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败: {}", err);
            return;
        }
    };
    let (l, r) = proc.process_frame(0.25, -0.5);
    assert!((l - 0.25).abs() < 1.0e-6);
    assert!((r + 0.5).abs() < 1.0e-6);

    cfg.bypass = false;
    cfg.mix = 0.0;
    assert_eq!(proc.set_config(cfg), Ok(()));
    proc.reset();
    let (l2, r2) = proc.process_frame(0.4, -0.2);
    assert!((l2 - 0.4).abs() < 1.0e-6);
    assert!((r2 + 0.2).abs() < 1.0e-6);
}

#[test]
fn non_finite_and_denormal_samples_are_sanitized() {
    let mut proc = match StereoImagerHaasDelay::new(HaasDelayConfig::default()) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败: {}", err);
            return;
        }
    };
    let (l, r) = proc.process_frame(f32::NAN, f32::INFINITY);
    assert!(l.is_finite());
    assert!(r.is_finite());
    assert_eq!(proc.telemetry().sanitized_samples, 2);

    let (dl, dr) = proc.process_frame(1.0e-30, -1.0e-30);
    assert_eq!(dl, 0.0);
    assert_eq!(dr, 0.0);
}

#[test]
fn symmetric_and_left_right_modes_produce_expected_itd() {
    let mut cfg = HaasDelayConfig::default();
    cfg.delay_ms = 10.0;
    cfg.target = HaasDelayTarget::Symmetric;
    let proc_sym = match StereoImagerHaasDelay::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败: {}", err);
            return;
        }
    };
    let tel_sym = proc_sym.telemetry();
    assert!((tel_sym.effective_delay_samples_left - 240.0).abs() < 1.0e-3);
    assert!((tel_sym.effective_delay_samples_right - 240.0).abs() < 1.0e-3);

    cfg.target = HaasDelayTarget::Left;
    let proc_left = match StereoImagerHaasDelay::new(cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败: {}", err);
            return;
        }
    };
    let tel_left = proc_left.telemetry();
    assert!((tel_left.effective_delay_samples_left - 480.0).abs() < 1.0e-3);
    assert!(tel_left.effective_delay_samples_right < 1.0e-3);
}

#[test]
fn process_block_and_reset_clear_state() {
    let mut proc = match StereoImagerHaasDelay::new(HaasDelayConfig::default()) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败: {}", err);
            return;
        }
    };
    let mut left = [0.25_f32; 64];
    let mut right = [0.25_f32; 32];
    assert_eq!(
        proc.process_block(&mut left, &mut right),
        Err(HaasDelayError::BlockLengthMismatch)
    );

    let mut right_ok = [0.25_f32; 64];
    assert_eq!(proc.process_block(&mut left, &mut right_ok), Ok(()));
    assert!(proc.telemetry().output_peak > 0.0);

    proc.reset();
    assert_eq!(proc.telemetry().output_peak, 0.0);
    assert_eq!(proc.telemetry().sanitized_samples, 0);
    assert_eq!(proc.telemetry().protection_active_frames, 0);
}

fn approx_sin_f32(x: f32) -> f32 {
    let two_pi = 2.0 * PI_F32;
    let mut wrapped = x;
    while wrapped > PI_F32 {
        wrapped -= two_pi;
    }
    while wrapped < -PI_F32 {
        wrapped += two_pi;
    }
    let y = 4.0 * wrapped / PI_F32 - 4.0 * wrapped * abs_f32(wrapped) / (PI_F32 * PI_F32);
    0.225 * (y * abs_f32(y) - y) + y
}

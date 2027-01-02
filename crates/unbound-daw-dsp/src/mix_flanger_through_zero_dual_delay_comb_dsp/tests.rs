use super::*;

#[test]
fn default_config_is_valid() {
    let cfg = FlangerConfig::default();
    assert!(cfg.validate().is_ok());
    let flanger = ThroughZeroCombFlanger::new(cfg);
    assert!(flanger.is_ok());
}

#[test]
fn validation_rejects_invalid_params_with_chinese_errors() {
    let base = FlangerConfig::default();

    let mut c = base;
    c.sample_rate = 100.0;
    assert_eq!(c.validate(), Err(FlangerError::InvalidSampleRate));
    assert!(FlangerError::InvalidSampleRate.message().contains("采样率"));

    let mut c = base;
    c.center_delay_ms = 0.1;
    assert_eq!(c.validate(), Err(FlangerError::InvalidCenterDelay));
    assert!(
        FlangerError::InvalidCenterDelay
            .message()
            .contains("基准延迟")
    );

    let mut c = base;
    c.depth_ms = c.center_delay_ms + 1.0;
    assert_eq!(c.validate(), Err(FlangerError::InvalidDepth));
    assert!(FlangerError::InvalidDepth.message().contains("调制深度"));

    let mut c = base;
    c.rate_hz = 0.0;
    assert_eq!(c.validate(), Err(FlangerError::InvalidRateHz));
    assert!(FlangerError::InvalidRateHz.message().contains("振荡速率"));

    let mut c = base;
    c.feedback = 0.99;
    assert_eq!(c.validate(), Err(FlangerError::InvalidFeedback));
    assert!(FlangerError::InvalidFeedback.message().contains("反馈系数"));

    let mut c = base;
    c.mix = 1.5;
    assert_eq!(c.validate(), Err(FlangerError::InvalidMix));
    assert!(FlangerError::InvalidMix.message().contains("干湿比"));

    let mut c = base;
    c.stereo_phase_deg = 400.0;
    assert_eq!(c.validate(), Err(FlangerError::InvalidStereoPhase));
    assert!(
        FlangerError::InvalidStereoPhase
            .message()
            .contains("立体声相位差")
    );

    let mut c = base;
    c.damping = -0.1;
    assert_eq!(c.validate(), Err(FlangerError::InvalidDamping));
    assert!(FlangerError::InvalidDamping.message().contains("阻尼"));

    let mut c = base;
    c.smoothing_ms = 500.0;
    assert_eq!(c.validate(), Err(FlangerError::InvalidSmoothingMs));
    assert!(
        FlangerError::InvalidSmoothingMs
            .message()
            .contains("平滑时间")
    );
}

#[test]
fn through_zero_negative_polarity_produces_exact_null() {
    let cfg = FlangerConfig {
        sample_rate: 48_000.0,
        center_delay_ms: 2.0,
        depth_ms: 1.5,
        rate_hz: 1.0,
        feedback: 0.0,
        mix: 1.0,
        stereo_phase_deg: 0.0,
        damping: 0.0,
        smoothing_ms: 0.0,
        lfo_shape: LfoShape::Sine,
        polarity: DelayPolarity::Negative,
        interp_mode: InterpMode::Linear,
    };
    let mut flanger = match ThroughZeroCombFlanger::new(cfg) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    assert!(flanger.set_manual_offset(Some(0.0)).is_ok());

    let mut max_err = 0.0_f32;
    for i in 0..300 {
        let phase = (i as f32) * 0.05;
        let x = approx_sin_unit(wrap_unit(phase));
        let (out_l, out_r) = flanger.process_frame(x, x);
        if i > 120 {
            let err_l = abs_f32(out_l);
            let err_r = abs_f32(out_r);
            if err_l > max_err {
                max_err = err_l;
            }
            if err_r > max_err {
                max_err = err_r;
            }
        }
    }
    assert!(max_err < 1.0e-6, "过零反相抵消残差过大: {}", max_err);
    assert!(flanger.is_at_zero_crossing());
}

#[test]
fn through_zero_positive_polarity_sums_constructively() {
    let cfg = FlangerConfig {
        sample_rate: 48_000.0,
        center_delay_ms: 2.0,
        depth_ms: 1.5,
        rate_hz: 1.0,
        feedback: 0.0,
        mix: 1.0,
        stereo_phase_deg: 0.0,
        damping: 0.0,
        smoothing_ms: 0.0,
        lfo_shape: LfoShape::Sine,
        polarity: DelayPolarity::Positive,
        interp_mode: InterpMode::CubicLagrange,
    };
    let mut flanger = match ThroughZeroCombFlanger::new(cfg) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    assert!(flanger.set_manual_offset(Some(0.0)).is_ok());

    let mut out_l = 0.0_f32;
    for _ in 0..200 {
        let (l, _) = flanger.process_frame(0.5, 0.5);
        out_l = l;
    }
    assert!(
        abs_f32(out_l - 0.5) < 1.0e-5,
        "正相叠加输出偏离预期: {}",
        out_l
    );
}

#[test]
fn lfo_sweeps_trigger_zero_crossings_and_stereo_separation() {
    let cfg = FlangerConfig {
        sample_rate: 48_000.0,
        center_delay_ms: 4.0,
        depth_ms: 3.0,
        rate_hz: 5.0,
        feedback: 0.4,
        mix: 0.5,
        stereo_phase_deg: 90.0,
        damping: 0.2,
        smoothing_ms: 0.0,
        lfo_shape: LfoShape::Triangle,
        polarity: DelayPolarity::Negative,
        interp_mode: InterpMode::CubicLagrange,
    };
    let mut flanger = match ThroughZeroCombFlanger::new(cfg) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    let mut diff_energy = 0.0_f32;
    for i in 0..24_000 {
        let s = approx_sin_unit(wrap_unit((i as f32) * 0.01));
        let (l, r) = flanger.process_frame(s, s);
        assert!(l.is_finite() && r.is_finite());
        let d = l - r;
        diff_energy += d * d;
    }
    let tel = flanger.telemetry();
    assert!(
        tel.zero_crossings_left >= 2,
        "左声道未检测到足够过零点: {}",
        tel.zero_crossings_left
    );
    assert!(
        tel.zero_crossings_right >= 2,
        "右声道未检测到足够过零点: {}",
        tel.zero_crossings_right
    );
    assert!(
        diff_energy > 1.0,
        "立体声相位差未产生声道差异: {}",
        diff_energy
    );
    assert_eq!(tel.processed_frames, 24_000);
}

#[test]
fn block_processing_and_error_guards() {
    let cfg = FlangerConfig::default();
    let mut flanger = match ThroughZeroCombFlanger::new(cfg) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    let in_l = [0.2_f32; 16];
    let in_r = [0.2_f32; 16];
    let mut out_l = [0.0_f32; 16];
    let mut out_r = [0.0_f32; 8];
    assert_eq!(
        flanger.process_block(&in_l, &in_r, &mut out_l, &mut out_r),
        Err(FlangerError::BufferLengthMismatch)
    );

    let mut out_r_ok = [0.0_f32; 16];
    assert!(
        flanger
            .process_block_checked(&in_l, &in_r, &mut out_l, &mut out_r_ok)
            .is_ok()
    );

    assert_eq!(
        flanger.process_frame_checked(f32::NAN, 0.0),
        Err(FlangerError::NonFiniteSample)
    );
    assert_eq!(
        flanger.set_manual_offset(Some(1.5)),
        Err(FlangerError::InvalidManualOffset)
    );
}

#[test]
fn high_feedback_remains_bounded_and_finite() {
    let cfg = FlangerConfig {
        feedback: 0.95,
        damping: 0.1,
        mix: 1.0,
        rate_hz: 2.0,
        ..FlangerConfig::default()
    };
    let mut flanger = match ThroughZeroCombFlanger::new(cfg) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    for i in 0..10_000 {
        let impulse = if i % 1000 == 0 { 1.0 } else { 0.0 };
        let (l, r) = flanger.process_frame(impulse, -impulse);
        assert!(l.is_finite() && r.is_finite());
        assert!(abs_f32(l) <= 4.0 && abs_f32(r) <= 4.0);
    }
}

#[test]
fn reset_clears_state_and_telemetry() {
    let mut flanger = match ThroughZeroCombFlanger::new(FlangerConfig::default()) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    for _ in 0..500 {
        let _ = flanger.process_frame(0.8, 0.8);
    }
    assert!(flanger.telemetry().processed_frames == 500);
    flanger.reset();
    let tel = flanger.telemetry();
    assert_eq!(tel.processed_frames, 0);
    assert_eq!(tel.zero_crossings_left, 0);
    assert_eq!(tel.peak_output_abs, 0.0);
    assert_eq!(flanger.process_frame(0.0, 0.0), (0.0, 0.0));
}

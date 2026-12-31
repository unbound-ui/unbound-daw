use super::*;

#[test]
fn default_config_and_labels_are_valid_zh() {
    let cfg = PhaserConfig::default();
    assert!(cfg.validate().is_ok());
    assert_eq!(cfg.stage_count.stage_count(), 8);
    assert_eq!(PhaserStageCount::Two.label_zh(), "二阶相位");
    assert_eq!(PhaserStageCount::Four.label_zh(), "四阶相位");
    assert_eq!(PhaserStageCount::Six.label_zh(), "六阶相位");
    assert_eq!(PhaserStageCount::Eight.label_zh(), "八阶相位");
    assert_eq!(PhaserLfoWaveform::Sine.label_zh(), "正弦波");
    assert_eq!(PhaserLfoWaveform::Triangle.label_zh(), "三角波");
    assert_eq!(PhaserLfoWaveform::RampUp.label_zh(), "上升锯齿波");
    assert_eq!(PhaserLfoWaveform::RampDown.label_zh(), "下降锯齿波");
    assert_eq!(PhaserLfoWaveform::LogSine.label_zh(), "对数正弦波");
    assert_eq!(PhaserFeedbackMode::Positive.label_zh(), "正反馈");
    assert_eq!(PhaserFeedbackMode::Negative.label_zh(), "负反馈");
}

#[test]
fn validation_rejects_out_of_range_and_non_finite() {
    assert_eq!(
        AnalogPhaser8StageDsp::default_at(1_000.0).err(),
        Some(PhaserError::InvalidSampleRate)
    );
    assert_eq!(
        AnalogPhaser8StageDsp::default_at(f32::NAN).err(),
        Some(PhaserError::InvalidSampleRate)
    );

    let mut cfg = PhaserConfig::default();
    cfg.rate_hz = 0.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidRateHz));

    cfg = PhaserConfig::default();
    cfg.min_freq_hz = 10.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidMinFreqHz));

    cfg = PhaserConfig::default();
    cfg.max_freq_hz = 30_000.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidMaxFreqHz));

    cfg = PhaserConfig::default();
    cfg.min_freq_hz = 2_000.0;
    cfg.max_freq_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidFreqOrder));

    cfg = PhaserConfig::default();
    cfg.depth = 1.5;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidDepth));

    cfg = PhaserConfig::default();
    cfg.feedback = 0.99;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidFeedback));

    cfg = PhaserConfig::default();
    cfg.stereo_phase_deg = -1.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidStereoPhaseDeg));

    cfg = PhaserConfig::default();
    cfg.mix = f32::INFINITY;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidMix));

    cfg = PhaserConfig::default();
    cfg.analog_drive = 1.2;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidDrive));

    cfg = PhaserConfig::default();
    cfg.output_trim_db = -30.0;
    assert_eq!(cfg.validate(), Err(PhaserError::InvalidOutputTrimDb));

    assert!(
        PhaserError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );
    assert!(
        PhaserError::MismatchedChannelLen
            .message_zh()
            .contains("长度")
    );
    assert!(PhaserError::NonFiniteInput.message_zh().contains("非有限"));
    assert!(PhaserError::OddInterleavedLen.message_zh().contains("偶数"));
}

#[test]
fn bypass_returns_input_and_mix_zero_is_dry() {
    let mut cfg = PhaserConfig::default();
    cfg.bypassed = true;
    let Ok(mut dsp) = AnalogPhaser8StageDsp::new(48_000.0, cfg) else {
        assert!(false);
        return;
    };
    let (l, r) = dsp.process_frame(0.42, -0.31);
    assert!((l - 0.42).abs() < 1e-6);
    assert!((r + 0.31).abs() < 1e-6);

    cfg.bypassed = false;
    cfg.mix = 0.0;
    cfg.output_trim_db = 0.0;
    assert!(dsp.set_config(cfg).is_ok());
    let (dl, dr) = dsp.process_frame(0.25, -0.5);
    assert!((dl - 0.25).abs() < 1e-6);
    assert!((dr + 0.5).abs() < 1e-6);
}

#[test]
fn eight_stage_phaser_produces_notch_attenuation() {
    let sr = 48_000.0_f32;
    let mut cfg = PhaserConfig::default();
    cfg.stage_count = PhaserStageCount::Eight;
    cfg.rate_hz = 0.01;
    cfg.min_freq_hz = 1_000.0;
    cfg.max_freq_hz = 1_000.1;
    cfg.depth = 0.0;
    cfg.feedback = 0.0;
    cfg.mix = 0.5;
    cfg.analog_drive = 0.0;
    cfg.output_trim_db = 0.0;

    let measure_power = |freq: f64| -> Option<f64> {
        let mut dsp = AnalogPhaser8StageDsp::new(sr, cfg).ok()?;
        let mut energy = 0.0_f64;
        let total = 4_096_usize;
        let settle = 1_024_usize;
        let mut n = 0_usize;
        while n < total {
            let x = core_sin(TAU * freq * (n as f64) / f64::from(sr)) as f32;
            let (y, _) = dsp.process_frame(x, x);
            if n >= settle {
                let yf = f64::from(y);
                energy += yf * yf;
            }
            n += 1;
        }
        Some(energy / ((total - settle) as f64))
    };

    let Some(notch_power) = measure_power(199.0) else {
        assert!(false);
        return;
    };
    let Some(peak_power) = measure_power(1_000.0) else {
        assert!(false);
        return;
    };
    assert!(notch_power < 0.01);
    assert!(peak_power > 0.45);
}

#[test]
fn stereo_offset_diverges_channels_and_reset_is_deterministic() {
    let mut cfg = PhaserConfig::default();
    cfg.stereo_phase_deg = 90.0;
    cfg.rate_hz = 2.5;
    cfg.mix = 0.7;
    let Ok(mut dsp) = AnalogPhaser8StageDsp::new(48_000.0, cfg) else {
        assert!(false);
        return;
    };

    let mut max_diff = 0.0_f32;
    let mut first_run = [0.0_f32; 64];
    let mut idx = 0_usize;
    while idx < 512 {
        let x = core_sin(TAU * 440.0 * (idx as f64) / 48_000.0) as f32 * 0.5;
        let (l, r) = dsp.process_frame(x, x);
        assert!(l.is_finite() && r.is_finite());
        let diff = (l - r).abs();
        if diff > max_diff {
            max_diff = diff;
        }
        if idx < first_run.len() {
            first_run[idx] = l;
        }
        idx += 1;
    }
    assert!(max_diff > 0.05);
    let tel = dsp.telemetry();
    assert_eq!(tel.stage_count, 8);
    assert!(tel.cutoff_left_hz >= cfg.min_freq_hz);
    assert!(tel.cutoff_right_hz >= cfg.min_freq_hz);

    dsp.reset();
    idx = 0;
    while idx < first_run.len() {
        let x = core_sin(TAU * 440.0 * (idx as f64) / 48_000.0) as f32 * 0.5;
        let (l, _) = dsp.process_frame(x, x);
        assert!((l - first_run[idx]).abs() < 1e-6);
        idx += 1;
    }
}

#[test]
fn feedback_and_analog_drive_remain_bounded() {
    let mut cfg = PhaserConfig::default();
    cfg.feedback = 0.95;
    cfg.feedback_mode = PhaserFeedbackMode::Negative;
    cfg.analog_drive = 1.0;
    cfg.mix = 1.0;
    cfg.rate_hz = 4.0;
    let Ok(mut dsp) = AnalogPhaser8StageDsp::new(44_100.0, cfg) else {
        assert!(false);
        return;
    };

    let mut idx = 0_usize;
    while idx < 4_096 {
        let x = if idx % 64 < 32 { 0.8_f32 } else { -0.8_f32 };
        let (l, r) = dsp.process_frame(x, -x);
        assert!(l.is_finite() && r.is_finite());
        assert!(l.abs() < 8.0 && r.abs() < 8.0);
        idx += 1;
    }
}

#[test]
fn block_processing_validates_lengths_and_finite_samples() {
    let Ok(mut dsp) = AnalogPhaser8StageDsp::default_at(48_000.0) else {
        assert!(false);
        return;
    };
    let mut left = [0.1_f32, 0.2, 0.3];
    let mut right_bad = [0.1_f32, 0.2];
    assert_eq!(
        dsp.process_stereo_in_place(&mut left, &mut right_bad),
        Err(PhaserError::MismatchedChannelLen)
    );

    let mut right_nan = [0.1_f32, f32::NAN, 0.3];
    assert_eq!(
        dsp.process_stereo_in_place(&mut left, &mut right_nan),
        Err(PhaserError::NonFiniteInput)
    );

    let mut odd = [0.1_f32, 0.2, 0.3];
    assert_eq!(
        dsp.process_interleaved_in_place(&mut odd),
        Err(PhaserError::OddInterleavedLen)
    );

    let mut interleaved = [0.2_f32, -0.2, 0.4, -0.4];
    assert!(dsp.process_interleaved_in_place(&mut interleaved).is_ok());
    assert!(interleaved[0].is_finite() && interleaved[3].is_finite());
}

#[test]
fn core_math_helpers_match_expected_values() {
    assert!(core_sin(0.0).abs() < 1e-12);
    assert!((core_sin(FRAC_PI_2) - 1.0).abs() < 1e-12);
    assert!((core_cos(0.0) - 1.0).abs() < 1e-12);
    assert!((core_exp2(0.0) - 1.0).abs() < 1e-9);
    assert!((core_exp2(3.0) - 8.0).abs() < 1e-9);
    assert!((core_exp2(-2.0) - 0.25).abs() < 1e-9);
    assert!((core_log2_pos(1.0)).abs() < 1e-9);
    assert!((core_log2_pos(8.0) - 3.0).abs() < 1e-9);
    assert!(core_tanh(0.0).abs() < 1e-12);
    assert!(core_tanh(10.0) > 0.9999);
    assert!(core_tanh(-10.0) < -0.9999);
}

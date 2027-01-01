use super::{
    ChannelTopology, ExciterAphexTiltConfig, ExciterAphexTiltDsp, ExciterAphexTiltError,
    ExciterMode, OutputSafety, OversamplingFactor, TiltPosition,
};

fn build_dsp(config: ExciterAphexTiltConfig) -> ExciterAphexTiltDsp {
    match ExciterAphexTiltDsp::new(config) {
        Ok(dsp) => dsp,
        Err(err) => {
            assert!(false, "初始化失败: {}", err);
            loop {}
        }
    }
}

fn fill_sine(buf: &mut [f32], freq_hz: f32, sample_rate_hz: f32, amp: f32) {
    let two_pi = 2.0 * core::f32::consts::PI;
    let mut idx = 0;
    while idx < buf.len() {
        let t = (idx as f32) / sample_rate_hz;
        let phase = (two_pi * freq_hz * t) % two_pi;
        let mut p = phase;
        if p > core::f32::consts::PI {
            p -= two_pi;
        }
        let p2 = p * p;
        let s = p * (1.0 + p2 * (-1.0 / 6.0 + p2 * (1.0 / 120.0 - p2 / 5_040.0)));
        buf[idx] = s * amp;
        idx += 1;
    }
}

fn compute_rms(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0_f64;
    let mut idx = 0;
    while idx < buf.len() {
        let v = buf[idx] as f64;
        sum += v * v;
        idx += 1;
    }
    let mean = sum / (buf.len() as f64);
    let mut y = if mean > 0.0 { mean * 0.5 } else { 0.0 };
    if y > 0.0 {
        let mut k = 0;
        while k < 12 {
            y = 0.5 * (y + mean / y);
            k += 1;
        }
    }
    y as f32
}

#[test]
fn config_validation_returns_chinese_errors() {
    let mut cfg = ExciterAphexTiltConfig::default_for_sample_rate(48_000.0);
    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(
        cfg.validate(),
        Err(ExciterAphexTiltError::InvalidSampleRate)
    );
    assert!(
        ExciterAphexTiltError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let mut cfg2 = ExciterAphexTiltConfig::default_for_sample_rate(48_000.0);
    cfg2.tune_hz = 25_000.0;
    assert_eq!(
        cfg2.validate(),
        Err(ExciterAphexTiltError::InvalidTuneFrequency)
    );

    let mut cfg3 = ExciterAphexTiltConfig::default_for_sample_rate(48_000.0);
    cfg3.tilt_gain_db = 20.0;
    assert_eq!(cfg3.validate(), Err(ExciterAphexTiltError::InvalidTiltGain));

    let mut cfg4 = ExciterAphexTiltConfig::default_for_sample_rate(48_000.0);
    cfg4.bias = 0.99;
    assert_eq!(cfg4.validate(), Err(ExciterAphexTiltError::InvalidBias));

    let mut cfg5 = ExciterAphexTiltConfig::default_for_sample_rate(48_000.0);
    cfg5.harmonic_mix = 1.5;
    assert_eq!(
        cfg5.validate(),
        Err(ExciterAphexTiltError::InvalidHarmonicMix)
    );
}

#[test]
fn presets_are_valid_and_labels_are_chinese() {
    let modes = [
        ExciterMode::AphexClassic,
        ExciterMode::AirExciter,
        ExciterMode::TapeWarmth,
        ExciterMode::MasteringCrisp,
    ];
    let mut idx = 0;
    while idx < modes.len() {
        let mode = modes[idx];
        assert!(!mode.label_zh().is_empty());
        let cfg = ExciterAphexTiltConfig::from_preset(mode, 48_000.0);
        assert!(cfg.validate().is_ok());
        let dsp = build_dsp(cfg);
        assert_eq!(dsp.config().mode, mode);
        idx += 1;
    }
    assert!(!TiltPosition::PreExciter.label_zh().is_empty());
    assert!(!TiltPosition::PostExciter.label_zh().is_empty());
    assert!(!TiltPosition::ExcitedPathOnly.label_zh().is_empty());
    assert!(!OversamplingFactor::X1.label_zh().is_empty());
    assert!(!OversamplingFactor::X2.label_zh().is_empty());
    assert!(!ChannelTopology::StereoLinked.label_zh().is_empty());
    assert!(!ChannelTopology::MidSide.label_zh().is_empty());
    assert!(!OutputSafety::Off.label_zh().is_empty());
    assert!(!OutputSafety::SoftLimit.label_zh().is_empty());
    assert!(!OutputSafety::HardClip.label_zh().is_empty());
}

#[test]
fn tilt_eq_pivot_unity_and_symmetry() {
    let mut cfg = ExciterAphexTiltConfig::default_for_sample_rate(48_000.0);
    cfg.tilt_pivot_hz = 1_000.0;
    cfg.tilt_gain_db = 6.0;
    cfg.tilt_slope = 0.7;
    let pos_dsp = build_dsp(cfg);

    cfg.tilt_gain_db = -6.0;
    let neg_dsp = build_dsp(cfg);

    let pivot_pos = match pos_dsp.tilt_magnitude_db_at(1_000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "查询支点频响失败");
            return;
        }
    };
    let low_pos = match pos_dsp.tilt_magnitude_db_at(125.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "查询低频频响失败");
            return;
        }
    };
    let high_pos = match pos_dsp.tilt_magnitude_db_at(8_000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "查询高频频响失败");
            return;
        }
    };
    let high_neg = match neg_dsp.tilt_magnitude_db_at(8_000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "查询反向高频频响失败");
            return;
        }
    };

    assert!(pivot_pos.abs() < 0.25);
    assert!(low_pos < -2.0);
    assert!(high_pos > 2.0);
    assert!((high_pos + high_neg).abs() < 0.25);
    assert_eq!(
        pos_dsp.tilt_magnitude_db_at(30_000.0),
        Err(ExciterAphexTiltError::InvalidQueryFrequency)
    );
}

#[test]
fn excited_hp_attenuates_low_end_and_passes_high_end() {
    let mut cfg = ExciterAphexTiltConfig::default_for_sample_rate(48_000.0);
    cfg.tune_hz = 4_000.0;
    let dsp = build_dsp(cfg);

    let low_db = match dsp.excited_hp_magnitude_db_at(250.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "查询低频高通频响失败");
            return;
        }
    };
    let high_db = match dsp.excited_hp_magnitude_db_at(12_000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false, "查询高频高通频响失败");
            return;
        }
    };
    assert!(low_db < -40.0);
    assert!(high_db > -1.0 && high_db < 0.5);
}

#[test]
fn harmonic_exciter_generates_energy_in_delta_mode() {
    let mut cfg = ExciterAphexTiltConfig::default_for_sample_rate(48_000.0);
    cfg.tune_hz = 2_000.0;
    cfg.harmonic_drive_db = 12.0;
    cfg.harmonic_mix = 0.8;
    cfg.tilt_gain_db = 0.0;
    cfg.smooth_ms = 0.0;
    cfg.bypass_ramp_ms = 0.0;
    cfg.oversampling = OversamplingFactor::X2;
    let mut dsp = build_dsp(cfg);
    dsp.set_delta_listen(true);
    dsp.snap_smoothing();

    let mut left = [0.0_f32; 1024];
    let mut right = [0.0_f32; 1024];
    fill_sine(&mut left, 4_500.0, 48_000.0, 0.5);
    fill_sine(&mut right, 4_500.0, 48_000.0, 0.5);

    assert!(dsp.process_stereo_block(&mut left, &mut right).is_ok());
    let delta_rms = compute_rms(&left[256..]);
    assert!(delta_rms > 0.05);
    let tel = dsp.telemetry();
    assert_eq!(tel.frames_processed, 1024);
    assert!(tel.peak_excited > 0.05);
}

#[test]
fn non_finite_and_denormal_inputs_are_sanitized() {
    let cfg = ExciterAphexTiltConfig::default_for_sample_rate(48_000.0);
    let mut dsp = build_dsp(cfg);

    let (l1, r1) = dsp.process_sample_stereo(f32::NAN, f32::INFINITY);
    let (l2, r2) = dsp.process_sample_stereo(1.0e-30, -1.0e-30);
    assert!(l1.is_finite() && r1.is_finite());
    assert!(l2.is_finite() && r2.is_finite());

    let tel = dsp.telemetry();
    assert_eq!(tel.sanitized_input_count, 2);
    assert!(tel.denormal_flush_count >= 2);
}

#[test]
fn bypass_and_interleaved_and_mid_side_work() {
    let mut cfg = ExciterAphexTiltConfig::default_for_sample_rate(48_000.0);
    cfg.topology = ChannelTopology::MidSide;
    cfg.tilt_position = TiltPosition::PreExciter;
    cfg.smooth_ms = 0.0;
    cfg.bypass_ramp_ms = 0.0;
    cfg.output_safety = OutputSafety::HardClip;
    let mut dsp = build_dsp(cfg);
    dsp.set_bypass(true);
    dsp.snap_smoothing();

    let (out_l, out_r) = dsp.process_sample_stereo(0.25, -0.4);
    assert!((out_l - 0.25).abs() < 1.0e-6);
    assert!((out_r + 0.4).abs() < 1.0e-6);

    dsp.set_bypass(false);
    dsp.snap_smoothing();
    let mut interleaved = [0.2_f32, -0.2, 0.3, -0.1, 0.0, 0.0];
    assert!(dsp.process_interleaved(&mut interleaved, 2).is_ok());
    assert_eq!(
        dsp.process_interleaved(&mut [0.0_f32; 3], 2),
        Err(ExciterAphexTiltError::InvalidBufferLength)
    );
    assert_eq!(
        dsp.process_interleaved(&mut [0.0_f32; 3], 3),
        Err(ExciterAphexTiltError::InvalidChannelCount)
    );
}

#[test]
fn reset_is_bit_deterministic() {
    let cfg = ExciterAphexTiltConfig::from_preset(ExciterMode::AirExciter, 48_000.0);
    let mut dsp = build_dsp(cfg);

    let mut a_l = [0.0_f32; 256];
    let mut a_r = [0.0_f32; 256];
    fill_sine(&mut a_l, 5_000.0, 48_000.0, 0.4);
    fill_sine(&mut a_r, 3_500.0, 48_000.0, 0.4);
    let mut b_l = a_l;
    let mut b_r = a_r;

    assert!(dsp.process_stereo_block(&mut a_l, &mut a_r).is_ok());
    dsp.reset();
    assert!(dsp.process_stereo_block(&mut b_l, &mut b_r).is_ok());

    let mut idx = 0;
    while idx < a_l.len() {
        assert_eq!(a_l[idx].to_bits(), b_l[idx].to_bits());
        assert_eq!(a_r[idx].to_bits(), b_r[idx].to_bits());
        idx += 1;
    }
}

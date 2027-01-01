use super::{
    BandId, BandShaperConfig, DetectorMode, LimiterMode, MultibandTransientConfig,
    MultibandTransientShaper, TransientShaperError,
};

fn build_default_shaper() -> Result<MultibandTransientShaper, TransientShaperError> {
    MultibandTransientShaper::new(MultibandTransientConfig::default())
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

#[test]
fn config_validation_rejects_invalid_params_with_zh_errors() {
    let mut bad_sr = MultibandTransientConfig::default();
    bad_sr.sample_rate_hz = 1000.0;
    let err = MultibandTransientShaper::new(bad_sr).err();
    assert_eq!(err, Some(TransientShaperError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(contains_cjk(e.message_zh()));
    }

    let mut bad_order = MultibandTransientConfig::default();
    bad_order.low_mid_freq_hz = 3500.0;
    bad_order.mid_high_freq_hz = 2000.0;
    let err_order = MultibandTransientShaper::new(bad_order).err();
    assert_eq!(err_order, Some(TransientShaperError::InvalidCrossoverOrder));

    let mut bad_band = BandShaperConfig::default();
    bad_band.fast_attack_ms = 50.0;
    bad_band.slow_attack_ms = 10.0;
    let mut cfg = MultibandTransientConfig::default();
    cfg.bands[1] = bad_band;
    assert_eq!(
        MultibandTransientShaper::new(cfg).err(),
        Some(TransientShaperError::InvalidEnvelopeOrder)
    );

    assert_eq!(
        BandId::from_index(3).err(),
        Some(TransientShaperError::InvalidBandIndex)
    );
}

#[test]
fn attack_boost_increases_transient_burst_peak() {
    let mut neutral_cfg = MultibandTransientConfig::default();
    neutral_cfg.limiter_mode = LimiterMode::Off;
    let mut boost_cfg = neutral_cfg;
    boost_cfg.bands[1].attack_db = 12.0;
    boost_cfg.bands[1].sensitivity = 4.0;

    let mut neutral = match MultibandTransientShaper::new(neutral_cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let mut boosted = match MultibandTransientShaper::new(boost_cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    let mut neutral_peak = 0.0_f32;
    let mut boost_peak = 0.0_f32;
    let mut frame = 0_usize;
    while frame < 2048 {
        let sample = if frame < 1000 {
            0.05
        } else if frame < 1120 {
            0.45
        } else {
            0.05
        };
        let phase = (frame as f32) * 0.13;
        let carrier = phase.sin();
        let x = sample * carrier;
        let n_out = neutral.process_sample_mono(x);
        let b_out = boosted.process_sample_mono(x);
        if frame >= 1000 && frame < 1120 {
            if n_out.abs() > neutral_peak {
                neutral_peak = n_out.abs();
            }
            if b_out.abs() > boost_peak {
                boost_peak = b_out.abs();
            }
        }
        frame += 1;
    }
    assert!(boost_peak > neutral_peak * 1.15);
}

#[test]
fn sustain_cut_reduces_decay_tail_level() {
    let mut neutral_cfg = MultibandTransientConfig::default();
    neutral_cfg.limiter_mode = LimiterMode::Off;
    let mut cut_cfg = neutral_cfg;
    cut_cfg.bands[1].sustain_db = -14.0;
    cut_cfg.bands[1].sensitivity = 5.0;
    cut_cfg.detector_mode = DetectorMode::Rms;

    let mut neutral = match MultibandTransientShaper::new(neutral_cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let mut cut = match MultibandTransientShaper::new(cut_cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    let mut neutral_tail = 0.0_f32;
    let mut cut_tail = 0.0_f32;
    let mut frame = 0_usize;
    while frame < 4096 {
        let amp = if frame < 1200 { 0.6 } else { 0.12 };
        let x = amp * ((frame as f32) * 0.14).sin();
        let n_out = neutral.process_sample_mono(x);
        let c_out = cut.process_sample_mono(x);
        if frame >= 1800 && frame < 3200 {
            neutral_tail += n_out * n_out;
            cut_tail += c_out * c_out;
        }
        frame += 1;
    }
    assert!(cut_tail < neutral_tail * 0.75);
}

#[test]
fn soft_limiter_protects_output_below_ceiling() {
    let mut cfg = MultibandTransientConfig::default();
    cfg.limiter_mode = LimiterMode::SoftKnee;
    cfg.limiter_ceiling_db = -1.0;
    cfg.limiter_knee_db = 3.0;
    cfg.output_gain_db = 12.0;

    let mut shaper = match MultibandTransientShaper::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    let mut left = [0.0_f32; 512];
    let mut right = [0.0_f32; 512];
    let mut i = 0_usize;
    while i < left.len() {
        let w = ((i as f32) * 0.11).sin();
        left[i] = 0.9 * w;
        right[i] = -0.9 * w;
        i += 1;
    }
    assert!(shaper.process_block_stereo(&mut left, &mut right).is_ok());
    let ceiling_lin = 10.0_f32.powf(-1.0 / 20.0);
    for sample in left.iter().chain(right.iter()) {
        assert!(sample.is_finite());
        assert!(sample.abs() <= ceiling_lin + 1.0e-3);
    }
    assert!(shaper.telemetry().max_limiter_reduction_db > 1.0);
}

#[test]
fn non_finite_inputs_are_sanitized_and_counted() {
    let mut shaper = match build_default_shaper() {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    let (l1, r1) = shaper.process_sample_stereo(f32::NAN, f32::INFINITY);
    let (l2, r2) = shaper.process_sample_stereo(f32::NEG_INFINITY, 0.0);
    assert!(l1.is_finite() && r1.is_finite() && l2.is_finite() && r2.is_finite());
    assert!(shaper.telemetry().non_finite_sanitized >= 3);
    assert_eq!(shaper.telemetry().processed_frames, 2);
}

#[test]
fn block_length_mismatch_returns_error() {
    let mut shaper = match build_default_shaper() {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let mut left = [0.0_f32; 16];
    let mut right = [0.0_f32; 8];
    assert_eq!(
        shaper.process_block_stereo(&mut left, &mut right).err(),
        Some(TransientShaperError::BufferLengthMismatch)
    );
}

#[test]
fn solo_mute_and_bypass_controls_work() {
    let mut cfg = MultibandTransientConfig::default();
    cfg.bands[0].mute = true;
    cfg.bands[1].mute = true;
    cfg.bands[2].mute = true;
    let mut shaper = match MultibandTransientShaper::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };
    let (l, r) = shaper.process_sample_stereo(0.5, -0.5);
    assert!(l.abs() < 1.0e-5 && r.abs() < 1.0e-5);

    shaper.set_bypassed(true);
    let mut last_l = 0.0_f32;
    let mut i = 0;
    while i < 2048 {
        let (out_l, _) = shaper.process_sample_stereo(0.5, 0.5);
        last_l = out_l;
        i += 1;
    }
    assert!((last_l - 0.5).abs() < 0.02);
    shaper.reset();
    assert_eq!(shaper.telemetry().processed_frames, 0);
}

use super::{DeclickConfig, DeclickError, TransientDeclickProcessor};

fn fill_sine(buf: &mut [f32], amp: f32, omega: f64) {
    let c_step = cos_taylor(omega);
    let s_step = sin_taylor(omega);
    let mut c = 1.0f64;
    let mut s = 0.0f64;
    for slot in buf.iter_mut() {
        *slot = (amp as f64 * s) as f32;
        let next_c = c * c_step - s * s_step;
        let next_s = s * c_step + c * s_step;
        c = next_c;
        s = next_s;
    }
}

fn sin_taylor(x: f64) -> f64 {
    let x2 = x * x;
    x * (1.0 - x2 / 6.0 * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0)))
}

fn cos_taylor(x: f64) -> f64 {
    let x2 = x * x;
    1.0 - x2 / 2.0 * (1.0 - x2 / 12.0 * (1.0 - x2 / 30.0))
}

#[test]
fn config_validation_rejects_invalid_values() {
    assert_eq!(
        DeclickConfig::default_for_rate(4_000.0).unwrap_err(),
        DeclickError::InvalidSampleRate
    );
    assert_eq!(
        DeclickConfig::default_for_rate(f32::NAN).unwrap_err(),
        DeclickError::InvalidSampleRate
    );
    let mut cfg = DeclickConfig::default();
    cfg.sensitivity = 0.1;
    assert_eq!(
        cfg.validate().unwrap_err(),
        DeclickError::InvalidSensitivity
    );
    cfg = DeclickConfig::default();
    cfg.min_abs_diff = -0.01;
    assert_eq!(cfg.validate().unwrap_err(), DeclickError::InvalidMinAbsDiff);
    cfg = DeclickConfig::default();
    cfg.max_click_len = 0;
    assert_eq!(
        cfg.validate().unwrap_err(),
        DeclickError::InvalidMaxClickLen
    );
    cfg = DeclickConfig::default();
    cfg.context_samples = 1;
    assert_eq!(
        cfg.validate().unwrap_err(),
        DeclickError::InvalidContextSamples
    );
    cfg = DeclickConfig::default();
    cfg.guard_samples = 5;
    assert_eq!(
        cfg.validate().unwrap_err(),
        DeclickError::InvalidGuardSamples
    );
    cfg = DeclickConfig::default();
    cfg.mix = 1.5;
    assert_eq!(cfg.validate().unwrap_err(), DeclickError::InvalidMix);
}

#[test]
fn error_messages_are_non_empty_chinese() {
    let all = [
        DeclickError::InvalidSampleRate,
        DeclickError::InvalidSensitivity,
        DeclickError::InvalidMinAbsDiff,
        DeclickError::InvalidMaxClickLen,
        DeclickError::InvalidContextSamples,
        DeclickError::InvalidGuardSamples,
        DeclickError::InvalidMix,
        DeclickError::InvalidBuffer,
        DeclickError::ChannelLengthMismatch,
        DeclickError::NonFiniteSample,
    ];
    for err in all {
        let msg = err.message();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

#[test]
fn clean_sine_produces_zero_detections_and_is_bit_exact() {
    let mut buf = [0.0f32; 256];
    fill_sine(&mut buf, 0.5, 0.08);
    let original = buf;
    let mut proc = TransientDeclickProcessor::new(DeclickConfig::default()).unwrap();
    let report = proc.process_in_place(&mut buf).unwrap();
    assert_eq!(report.clicks_detected, 0);
    assert_eq!(report.samples_repaired, 0);
    assert_eq!(report.max_repair_delta, 0.0);
    assert!(report.recorded_spans().is_empty());
    assert_eq!(buf, original);
}

#[test]
fn repairs_single_sample_impulse_click_with_cubic_hermite() {
    let mut truth = [0.0f32; 256];
    fill_sine(&mut truth, 0.4, 0.06);
    let mut buf = truth;
    buf[128] += 0.9;

    let mut cfg = DeclickConfig::default();
    cfg.guard_samples = 0;
    let mut proc = TransientDeclickProcessor::new(cfg).unwrap();
    let report = proc.process_in_place(&mut buf).unwrap();

    assert_eq!(report.clicks_detected, 1);
    assert!(report.samples_repaired >= 1);
    assert!(report.max_repair_delta > 0.5);
    assert!((buf[128] - truth[128]).abs() < 0.02);
    assert_eq!(proc.total_clicks_detected(), 1);
}

#[test]
fn repairs_multi_sample_click_burst() {
    let mut truth = [0.0f32; 256];
    fill_sine(&mut truth, 0.35, 0.05);
    let mut buf = truth;
    buf[100] += 0.85;
    buf[101] -= 0.75;
    buf[102] += 0.9;

    let mut cfg = DeclickConfig::default();
    cfg.guard_samples = 1;
    let mut proc = TransientDeclickProcessor::new(cfg).unwrap();
    let report = proc.process_in_place(&mut buf).unwrap();

    assert!(report.clicks_detected >= 1);
    assert!(report.samples_repaired >= 3);
    for idx in 100..=102 {
        assert!((buf[idx] - truth[idx]).abs() < 0.05);
    }
}

#[test]
fn ignores_long_transient_exceeding_max_click_len() {
    let mut buf = [0.0f32; 256];
    let mut idx = 100usize;
    while idx < 130 {
        buf[idx] = if idx % 2 == 0 { 0.8 } else { -0.8 };
        idx += 1;
    }
    let original = buf;
    let mut cfg = DeclickConfig::default();
    cfg.max_click_len = 8;
    let mut proc = TransientDeclickProcessor::new(cfg).unwrap();
    let report = proc.process_in_place(&mut buf).unwrap();
    assert_eq!(report.clicks_detected, 0);
    assert_eq!(buf, original);
}

#[test]
fn mix_parameter_controls_dry_wet_blend() {
    let mut truth = [0.0f32; 128];
    fill_sine(&mut truth, 0.25, 0.05);
    let mut dry_buf = truth;
    dry_buf[64] += 0.8;
    let spiked = dry_buf[64];

    let mut cfg_dry = DeclickConfig::default();
    cfg_dry.mix = 0.0;
    cfg_dry.guard_samples = 0;
    let mut proc_dry = TransientDeclickProcessor::new(cfg_dry).unwrap();
    let report = proc_dry.process_in_place(&mut dry_buf).unwrap();
    assert_eq!(report.clicks_detected, 1);
    assert_eq!(dry_buf[64], spiked);

    let mut half_buf = truth;
    half_buf[64] = spiked;
    let mut cfg_half = DeclickConfig::default();
    cfg_half.mix = 0.5;
    cfg_half.guard_samples = 0;
    let mut proc_half = TransientDeclickProcessor::new(cfg_half).unwrap();
    let _ = proc_half.process_in_place(&mut half_buf).unwrap();
    let expected_mid = spiked + 0.5 * (truth[64] - spiked);
    assert!((half_buf[64] - expected_mid).abs() < 0.03);
}

#[test]
fn rejects_non_finite_and_short_buffers() {
    let mut proc = TransientDeclickProcessor::new(DeclickConfig::default()).unwrap();
    let mut short = [0.0f32; 4];
    assert_eq!(
        proc.process_in_place(&mut short).unwrap_err(),
        DeclickError::InvalidBuffer
    );

    let mut bad = [0.0f32; 64];
    bad[10] = f32::NAN;
    assert_eq!(
        proc.process_in_place(&mut bad).unwrap_err(),
        DeclickError::NonFiniteSample
    );

    bad[10] = f32::INFINITY;
    assert_eq!(
        proc.process_in_place(&mut bad).unwrap_err(),
        DeclickError::NonFiniteSample
    );
}

#[test]
fn stereo_processing_and_mismatch_error() {
    let mut left = [0.0f32; 128];
    let mut right = [0.0f32; 128];
    fill_sine(&mut left, 0.3, 0.05);
    fill_sine(&mut right, 0.3, 0.07);
    let left_truth = left[60];
    let right_truth = right[80];
    left[60] += 0.7;
    right[80] -= 0.7;

    let mut cfg = DeclickConfig::default();
    cfg.guard_samples = 0;
    let mut proc = TransientDeclickProcessor::new(cfg).unwrap();
    let (lr, rr) = proc.process_stereo_in_place(&mut left, &mut right).unwrap();
    assert_eq!(lr.clicks_detected, 1);
    assert_eq!(rr.clicks_detected, 1);
    assert!((left[60] - left_truth).abs() < 0.02);
    assert!((right[80] - right_truth).abs() < 0.02);
    assert_eq!(proc.total_clicks_detected(), 2);

    proc.reset();
    assert_eq!(proc.total_clicks_detected(), 0);
    assert_eq!(proc.total_samples_repaired(), 0);

    let mut short_r = [0.0f32; 64];
    assert_eq!(
        proc.process_stereo_in_place(&mut left, &mut short_r)
            .unwrap_err(),
        DeclickError::ChannelLengthMismatch
    );
}

#[test]
fn cubic_hermite_reproduces_quadratic_curve_across_click() {
    let mut truth = [0.0f32; 128];
    for (idx, slot) in truth.iter_mut().enumerate() {
        let x = (idx as f32 - 64.0) / 64.0;
        *slot = 0.25 * x * x - 0.1 * x + 0.05;
    }
    let mut buf = truth;
    buf[64] += 0.6;

    let mut cfg = DeclickConfig::default();
    cfg.guard_samples = 0;
    cfg.context_samples = 4;
    let mut proc = TransientDeclickProcessor::new(cfg).unwrap();
    let report = proc.process_in_place(&mut buf).unwrap();
    assert_eq!(report.clicks_detected, 1);
    assert!((buf[64] - truth[64]).abs() < 1.0e-4);
}

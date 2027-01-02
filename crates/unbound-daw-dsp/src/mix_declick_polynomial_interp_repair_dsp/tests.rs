use super::*;

fn eval_cubic(t: f32) -> f32 {
    0.000_02 * t * t * t - 0.000_8 * t * t + 0.01 * t - 0.15
}

fn abs_diff(a: f32, b: f32) -> f32 {
    if a >= b { a - b } else { b - a }
}

#[test]
fn config_validation_rejects_invalid_params() {
    let mut cfg = DeclickConfig::default_config();
    assert_eq!(cfg.validate(), Ok(()));

    cfg.sample_rate_hz = 0.0;
    assert_eq!(cfg.validate(), Err(DeclickError::InvalidSampleRate));

    cfg = DeclickConfig::default_config();
    cfg.sensitivity_sigma = -1.0;
    assert_eq!(cfg.validate(), Err(DeclickError::InvalidSensitivity));

    cfg = DeclickConfig::default_config();
    cfg.abs_threshold_floor = -0.1;
    assert_eq!(cfg.validate(), Err(DeclickError::InvalidFloorThreshold));

    cfg = DeclickConfig::default_config();
    cfg.max_click_samples = 0;
    assert_eq!(cfg.validate(), Err(DeclickError::InvalidMaxClickSamples));

    cfg = DeclickConfig::default_config();
    cfg.max_click_samples = 65;
    assert_eq!(cfg.validate(), Err(DeclickError::InvalidMaxClickSamples));

    cfg = DeclickConfig::default_config();
    cfg.min_separation_samples = cfg.max_click_samples + 1;
    assert_eq!(cfg.validate(), Err(DeclickError::InvalidMinSeparation));

    cfg = DeclickConfig::default_config();
    cfg.guard_samples = 3;
    assert_eq!(cfg.validate(), Err(DeclickError::InvalidGuardSamples));

    cfg = DeclickConfig::default_config();
    cfg.strength = 1.5;
    assert_eq!(cfg.validate(), Err(DeclickError::InvalidStrength));
}

#[test]
fn error_messages_are_non_empty_chinese() {
    let all = [
        DeclickError::InvalidSampleRate,
        DeclickError::InvalidSensitivity,
        DeclickError::InvalidFloorThreshold,
        DeclickError::InvalidMaxClickSamples,
        DeclickError::InvalidMinSeparation,
        DeclickError::InvalidGuardSamples,
        DeclickError::InvalidStrength,
        DeclickError::InvalidFrameLength,
        DeclickError::NonFiniteInputSample,
        DeclickError::OutputBufferLengthMismatch,
        DeclickError::BoundaryAnchorUnavailable,
        DeclickError::InvalidRepairSpan,
        DeclickError::EventCapacityExceeded,
    ];
    for err in all {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
    }
}

#[test]
fn cubic_poly_interp_reconstructs_exact_cubic() {
    let mut buf = [0.0_f32; 32];
    for (i, slot) in buf.iter_mut().enumerate() {
        *slot = eval_cubic(i as f32);
    }

    let expected = [buf[12], buf[13], buf[14], buf[15]];
    buf[12] = 0.95;
    buf[13] = -0.9;
    buf[14] = 0.85;
    buf[15] = -0.8;

    let res = repair_span_cubic(&mut buf, 12, 16, 1.0, false);
    assert!(res.is_ok());

    for (k, exp_val) in expected.iter().enumerate() {
        let diff = abs_diff(buf[12 + k], *exp_val);
        assert!(diff < 1.0e-5);
    }
}

#[test]
fn processor_detects_and_repairs_single_impulse_click() {
    let mut buf = [0.0_f32; 128];
    for (i, slot) in buf.iter_mut().enumerate() {
        *slot = eval_cubic(i as f32);
    }
    let clean_ref = buf;
    buf[64] += 0.85;

    let cfg = DeclickConfig {
        guard_samples: 0,
        ..DeclickConfig::default_config()
    };
    let Ok(mut proc) = DeclickProcessor::new(cfg) else {
        assert!(false);
        return;
    };
    let mut events = [ClickEvent::empty(); 16];
    let Ok(stats) = proc.process_in_place(&mut buf, &mut events) else {
        assert!(false);
        return;
    };

    assert_eq!(stats.samples_processed, 128);
    assert!(stats.clicks_detected >= 1);
    assert!(stats.samples_repaired >= 1);
    assert!(stats.max_correction > 0.5);
    assert!(abs_diff(buf[64], clean_ref[64]) < 1.0e-4);
}

#[test]
fn clean_signal_has_zero_false_positives() {
    let mut buf = [0.0_f32; 128];
    for (i, slot) in buf.iter_mut().enumerate() {
        *slot = 0.002 * (i as f32) - 0.1;
    }
    let mut proc = match DeclickProcessor::new(DeclickConfig::default_config()) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut events = [ClickEvent::empty(); 8];
    let stats = match proc.process_in_place(&mut buf, &mut events) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(stats.clicks_detected, 0);
    assert_eq!(stats.samples_repaired, 0);
    assert_eq!(stats.max_correction, 0.0);
}

#[test]
fn wide_burst_is_skipped_not_destroyed() {
    let mut buf = [0.0_f32; 128];
    for i in 40..65 {
        buf[i] = if i % 2 == 0 { 0.8 } else { -0.8 };
    }
    let cfg = DeclickConfig {
        max_click_samples: 6,
        min_separation_samples: 2,
        guard_samples: 1,
        ..DeclickConfig::default_config()
    };
    let mut proc = match DeclickProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut events = [ClickEvent::empty(); 8];
    let stats = match proc.process_in_place(&mut buf, &mut events) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(stats.clicks_skipped_too_wide >= 1);
    assert_eq!(stats.clicks_detected, 0);
    assert_eq!(buf[50], 0.8);
}

#[test]
fn process_into_rejects_mismatched_and_non_finite() {
    let mut proc = match DeclickProcessor::new(DeclickConfig::default_config()) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut events = [ClickEvent::empty(); 4];
    let input = [0.0_f32; 16];
    let mut short_out = [0.0_f32; 12];
    assert_eq!(
        proc.process_into(&input, &mut short_out, &mut events),
        Err(DeclickError::OutputBufferLengthMismatch)
    );

    let mut bad_input = [0.0_f32; 16];
    bad_input[5] = f32::NAN;
    let mut out = [0.0_f32; 16];
    assert_eq!(
        proc.process_into(&bad_input, &mut out, &mut events),
        Err(DeclickError::NonFiniteInputSample)
    );
}

#[test]
fn strength_blend_and_unit_clip_work() {
    let mut buf = [0.0_f32; 16];
    buf[4] = 0.2;
    buf[5] = 0.9;
    buf[6] = 0.0;
    buf[7] = 0.9;
    buf[8] = 0.2;

    let orig = buf[6];
    let mut half = buf;
    let res = repair_span_cubic(&mut half, 6, 7, 0.5, false);
    assert!(res.is_ok());
    let mut full = buf;
    let res_full = repair_span_cubic(&mut full, 6, 7, 1.0, false);
    assert!(res_full.is_ok());

    let mid = orig + (full[6] - orig) * 0.5;
    assert!(abs_diff(half[6], mid) < 1.0e-5);

    let mut clipped = buf;
    let res_clip = repair_span_cubic(&mut clipped, 6, 7, 1.0, true);
    assert!(res_clip.is_ok());
    assert!(clipped[6] >= -1.0 && clipped[6] <= 1.0);
}

#[test]
fn second_diff_and_short_buffer_checks() {
    let short = [0.0_f32; 4];
    assert_eq!(
        estimate_noise_floor_d2(&short),
        Err(DeclickError::InvalidFrameLength)
    );
    assert_eq!(compute_second_diff_at(&short, 0), None);
    assert_eq!(compute_second_diff_at(&short, 3), None);
    assert_eq!(compute_second_diff_at(&[1.0, 3.0, 2.0], 1), Some(-3.0));
}

#[test]
fn boundary_anchor_and_event_capacity_errors() {
    let mut buf = [0.0_f32; 10];
    assert_eq!(
        repair_span_cubic(&mut buf, 1, 2, 1.0, false),
        Err(DeclickError::BoundaryAnchorUnavailable)
    );
    assert_eq!(
        repair_span_cubic(&mut buf, 8, 9, 1.0, false),
        Err(DeclickError::BoundaryAnchorUnavailable)
    );
    assert_eq!(
        repair_span_cubic(&mut buf, 5, 5, 1.0, false),
        Err(DeclickError::InvalidRepairSpan)
    );

    let mut noisy = [0.0_f32; 128];
    noisy[20] = 0.9;
    noisy[60] = -0.9;
    noisy[100] = 0.9;
    let mut proc = match DeclickProcessor::new(DeclickConfig::default_config()) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut tiny_events = [ClickEvent::empty(); 1];
    assert_eq!(
        proc.process_in_place(&mut noisy, &mut tiny_events),
        Err(DeclickError::EventCapacityExceeded)
    );
}

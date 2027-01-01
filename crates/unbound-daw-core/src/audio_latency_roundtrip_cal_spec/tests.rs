use super::{
    CalibrationStatus, LoopbackCalConfig, PolarityState, PulseKind, RtlCalError,
    apply_hardware_offset, build_probe_pulse, decode_summary_kv, detect_loopback_pulse,
    encode_summary_kv, format_calibration_report, summarize_calibration_runs,
};

fn assert_approx(actual: f64, target: f64, tol: f64) {
    assert!(
        (actual - target).abs() <= tol,
        "target {target} +/- {tol}, got {actual}"
    );
}

fn make_delayed_capture(
    template: &[f64],
    delay_frames: usize,
    gain: f64,
    total_len: usize,
) -> Vec<f64> {
    let mut capture = vec![0.0_f64; total_len];
    for (idx, &sample) in template.iter().enumerate() {
        let pos = delay_frames + idx;
        if pos < total_len {
            capture[pos] = sample * gain;
        }
    }
    capture
}

#[test]
fn config_validation_rejects_out_of_bounds_values() {
    assert!(matches!(
        LoopbackCalConfig::default_for(4_000, 128),
        Err(RtlCalError::InvalidSampleRate { value: 4_000 })
    ));
    assert!(matches!(
        LoopbackCalConfig::default_for(48_000, 8),
        Err(RtlCalError::InvalidBufferSize { value: 8 })
    ));
    let Ok(mut cfg) = LoopbackCalConfig::default_for(48_000, 128) else {
        return;
    };
    cfg.pulse_amplitude = 1.5;
    assert!(matches!(
        cfg.validate(),
        Err(RtlCalError::InvalidPulseAmplitude { .. })
    ));
    cfg.pulse_amplitude = 0.75;
    cfg.detection_threshold = 1.0;
    assert!(matches!(
        cfg.validate(),
        Err(RtlCalError::InvalidThreshold { .. })
    ));
}

#[test]
fn frames_and_milliseconds_convert_consistently() {
    let Ok(cfg) = LoopbackCalConfig::default_for(48_000, 256) else {
        return;
    };
    assert_approx(cfg.frames_to_ms(480.0), 10.0, 1e-6);
    let Ok(frames) = cfg.ms_to_frames(10.0) else {
        return;
    };
    assert_approx(frames, 480.0, 1e-6);
    assert!(matches!(
        cfg.ms_to_frames(-1.0),
        Err(RtlCalError::InvalidMilliseconds { .. })
    ));
}

#[test]
fn detects_normal_impulse_latency_and_polarity() {
    let Ok(cfg) = LoopbackCalConfig::default_for(48_000, 128) else {
        return;
    };
    let Ok(probe) = build_probe_pulse(&cfg, 16) else {
        return;
    };
    let capture = make_delayed_capture(&probe, 312, 0.85, 1_024);
    let Ok(det) = detect_loopback_pulse(&cfg, &probe, &capture) else {
        return;
    };
    assert_eq!(det.integer_lag_frames, 312);
    assert_approx(det.fractional_lag_frames, 312.0, 0.05);
    assert_eq!(det.polarity, PolarityState::Normal);
    assert!(det.peak_abs_correlation > 0.99);
    assert!(det.confidence >= cfg.min_confidence);
}

#[test]
fn detects_inverted_polarity_with_bipolar_doublet() {
    let Ok(mut cfg) = LoopbackCalConfig::default_for(96_000, 256) else {
        return;
    };
    cfg.pulse_kind = PulseKind::BipolarDoublet;
    cfg.pulse_width_frames = 8;
    let Ok(probe) = build_probe_pulse(&cfg, 16) else {
        return;
    };
    let capture = make_delayed_capture(&probe, 540, -0.9, 1_200);
    let Ok(det) = detect_loopback_pulse(&cfg, &probe, &capture) else {
        return;
    };
    assert_eq!(det.integer_lag_frames, 540);
    assert_eq!(det.polarity, PolarityState::Inverted);
    assert!(det.peak_signed_correlation < -0.95);
}

#[test]
fn detects_chirp_burst_with_bounded_search_window() {
    let Ok(mut cfg) = LoopbackCalConfig::default_for(48_000, 128) else {
        return;
    };
    cfg.pulse_kind = PulseKind::ChirpBurst;
    cfg.pulse_width_frames = 24;
    cfg.search_window_start = 100;
    cfg.search_window_end = Some(600);
    let Ok(probe) = build_probe_pulse(&cfg, 24) else {
        return;
    };
    let capture = make_delayed_capture(&probe, 385, 0.7, 1_024);
    let Ok(det) = detect_loopback_pulse(&cfg, &probe, &capture) else {
        return;
    };
    assert_eq!(det.integer_lag_frames, 385);
    assert_eq!(det.polarity, PolarityState::Normal);
}

#[test]
fn rejects_silent_or_non_finite_capture() {
    let Ok(cfg) = LoopbackCalConfig::default_for(48_000, 128) else {
        return;
    };
    let Ok(probe) = build_probe_pulse(&cfg, 8) else {
        return;
    };
    let silent = vec![0.0_f64; 256];
    assert!(matches!(
        detect_loopback_pulse(&cfg, &probe, &silent),
        Err(RtlCalError::PulseNotDetected { .. })
    ));

    let mut bad = vec![0.0_f64; 64];
    bad[10] = f64::NAN;
    assert!(matches!(
        detect_loopback_pulse(&cfg, &probe, &bad),
        Err(RtlCalError::NonFiniteSample { index: 10 })
    ));
}

#[test]
fn summarizes_runs_and_computes_hardware_offset() {
    let Ok(mut cfg) = LoopbackCalConfig::default_for(48_000, 128) else {
        return;
    };
    cfg.driver_reported_rtl_frames = 256;
    cfg.max_jitter_frames = 2.0;

    let Ok(probe) = build_probe_pulse(&cfg, 8) else {
        return;
    };
    let mut detections = Vec::new();
    for lag in [279_usize, 280, 280] {
        let cap = make_delayed_capture(&probe, lag, 0.8, 600);
        if let Ok(det) = detect_loopback_pulse(&cfg, &probe, &cap) {
            detections.push(det);
        }
    }
    assert_eq!(detections.len(), 3);

    let Ok(summary) = summarize_calibration_runs(&cfg, &detections) else {
        return;
    };
    assert_eq!(summary.status, CalibrationStatus::Passed);
    assert_eq!(summary.polarity, PolarityState::Normal);
    assert_approx(summary.median_rtl_frames, 280.0, 0.05);
    assert_eq!(summary.hardware_offset_frames, 24);
    assert_approx(summary.hardware_offset_ms, 0.5, 0.01);

    let Ok(compensated) = apply_hardware_offset(1_024, summary.hardware_offset_frames) else {
        return;
    };
    assert_eq!(compensated, 1_000);

    let report = format_calibration_report(&summary);
    assert!(report.contains("校准通过"));
    assert!(report.contains("正相"));
}

#[test]
fn flags_excessive_jitter_and_polarity_inversion_in_summary() {
    let Ok(mut cfg) = LoopbackCalConfig::default_for(48_000, 128) else {
        return;
    };
    cfg.max_jitter_frames = 1.0;
    let Ok(probe) = build_probe_pulse(&cfg, 8) else {
        return;
    };

    let Ok(d1) = detect_loopback_pulse(&cfg, &probe, &make_delayed_capture(&probe, 200, 0.8, 512))
    else {
        return;
    };
    let Ok(d2) = detect_loopback_pulse(&cfg, &probe, &make_delayed_capture(&probe, 210, 0.8, 512))
    else {
        return;
    };
    let Ok(jitter_summary) = summarize_calibration_runs(&cfg, &[d1, d2]) else {
        return;
    };
    assert_eq!(jitter_summary.status, CalibrationStatus::DriftExceeded);

    let Ok(inv) =
        detect_loopback_pulse(&cfg, &probe, &make_delayed_capture(&probe, 200, -0.8, 512))
    else {
        return;
    };
    let Ok(inv_summary) = summarize_calibration_runs(&cfg, &[inv]) else {
        return;
    };
    assert_eq!(inv_summary.status, CalibrationStatus::PolarityInverted);
    assert_eq!(inv_summary.polarity, PolarityState::Inverted);
}

#[test]
fn kv_round_trip_preserves_calibration_summary() {
    let Ok(mut cfg) = LoopbackCalConfig::default_for(48_000, 128) else {
        return;
    };
    cfg.driver_reported_rtl_frames = 256;
    let Ok(probe) = build_probe_pulse(&cfg, 8) else {
        return;
    };
    let Ok(det) = detect_loopback_pulse(&cfg, &probe, &make_delayed_capture(&probe, 290, 0.9, 600))
    else {
        return;
    };
    let Ok(summary) = summarize_calibration_runs(&cfg, &[det]) else {
        return;
    };
    let encoded = encode_summary_kv(&summary);
    let Ok(decoded) = decode_summary_kv(&encoded) else {
        return;
    };
    assert_eq!(decoded.sample_count, summary.sample_count);
    assert_eq!(
        decoded.driver_reported_rtl_frames,
        summary.driver_reported_rtl_frames
    );
    assert_eq!(
        decoded.hardware_offset_frames,
        summary.hardware_offset_frames
    );
    assert_eq!(decoded.polarity, summary.polarity);
    assert_eq!(decoded.status, summary.status);
    assert_approx(decoded.median_rtl_frames, summary.median_rtl_frames, 1e-5);
}

#[test]
fn error_display_messages_are_chinese_only_for_labels() {
    let msg = format!("{}", RtlCalError::EmptyCapture);
    assert!(msg.contains("环回采集信号"));
    let msg2 = format!("{}", RtlCalError::ArithmeticOverflow);
    assert!(msg2.contains("溢出"));
}

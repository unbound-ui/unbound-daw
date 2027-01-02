use super::*;

fn sine_pair(
    frames: usize,
    sample_rate: u32,
    freq_hz: f64,
    phase_offset_rad: f64,
) -> (Vec<f64>, Vec<f64>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = i as f64 / f64::from(sample_rate);
        let omega = 2.0 * core::f64::consts::PI * freq_hz * t;
        left.push(0.5 * omega.sin());
        right.push(0.5 * (omega + phase_offset_rad).sin());
    }
    (left, right)
}

#[test]
fn test_spec_validation_rejects_invalid_values() -> Result<(), String> {
    assert!(matches!(
        PhaseWindowSpec::default_spec(0),
        Err(PhaseWindowError::InvalidSampleRate { hz: 0 })
    ));

    let mut bad_window = PhaseWindowSpec::default_spec(48_000).map_err(|e| e.to_string())?;
    bad_window.window_duration_ms = 0;
    assert!(matches!(
        bad_window.validate(),
        Err(PhaseWindowError::InvalidWindowDurationMs { ms: 0 })
    ));

    let mut bad_release = PhaseWindowSpec::default_spec(48_000).map_err(|e| e.to_string())?;
    bad_release.release_ms = 0;
    assert!(matches!(
        bad_release.validate(),
        Err(PhaseWindowError::InvalidReleaseMs { ms: 0 })
    ));

    let mut bad_range = PhaseWindowSpec::default_spec(48_000).map_err(|e| e.to_string())?;
    bad_range.critical_threshold = -1.2;
    assert!(matches!(
        bad_range.validate(),
        Err(PhaseWindowError::ThresholdOutOfRange { .. })
    ));

    let mut bad_order = PhaseWindowSpec::default_spec(48_000).map_err(|e| e.to_string())?;
    bad_order.critical_threshold = 0.2;
    bad_order.warning_threshold = 0.1;
    assert!(matches!(
        bad_order.validate(),
        Err(PhaseWindowError::InvalidThresholdOrder { .. })
    ));

    let mut bad_floor = PhaseWindowSpec::default_spec(48_000).map_err(|e| e.to_string())?;
    bad_floor.silence_floor_dbfs = 0.0;
    assert!(matches!(
        bad_floor.validate(),
        Err(PhaseWindowError::InvalidSilenceFloor { .. })
    ));

    let mut bad_drop = PhaseWindowSpec::default_spec(48_000).map_err(|e| e.to_string())?;
    bad_drop.mono_drop_caution_db = 6.0;
    bad_drop.mono_drop_fail_db = 6.0;
    assert!(matches!(
        bad_drop.validate(),
        Err(PhaseWindowError::InvalidMonoDropOrder { .. })
    ));

    Ok(())
}

#[test]
fn test_in_phase_signal_is_compatible() -> Result<(), String> {
    let spec = PhaseWindowSpec::default_spec(48_000).map_err(|e| e.to_string())?;
    let (left, right) = sine_pair(4800, 48_000, 440.0, 0.0);
    let report = audit_channel(&spec, "主干人声", &left, &right).map_err(|e| e.to_string())?;

    assert_eq!(report.verdict, CompatibilityVerdict::Compatible);
    assert!(report.incidents.is_empty());
    assert!((report.mean_correlation - 1.0).abs() < 1.0e-6);
    assert!(report.max_mono_drop_db < 1.0e-6);
    assert_eq!(report.active_frames, 4799);
    Ok(())
}

#[test]
fn test_anti_phase_signal_triggers_incompatible_and_incident() -> Result<(), String> {
    let spec = PhaseWindowSpec::default_spec(48_000).map_err(|e| e.to_string())?;
    let (left, right) = sine_pair(4800, 48_000, 440.0, core::f64::consts::PI);
    let report = audit_channel(&spec, "反相合成器", &left, &right).map_err(|e| e.to_string())?;

    assert_eq!(report.verdict, CompatibilityVerdict::Incompatible);
    assert_eq!(report.incidents.len(), 1);
    assert!(report.min_correlation < -0.99);
    assert!(report.max_mono_drop_db > 60.0);
    assert!((report.longest_out_of_phase_ms - 100.0).abs() < 1.0);
    Ok(())
}

#[test]
fn test_quadrature_signal_triggers_caution_drop() -> Result<(), String> {
    let spec = PhaseWindowSpec::default_spec(48_000).map_err(|e| e.to_string())?;
    let (left, right) = sine_pair(4800, 48_000, 1000.0, core::f64::consts::FRAC_PI_2);
    let report = audit_channel(&spec, "宽声场铺底", &left, &right).map_err(|e| e.to_string())?;

    let last = match report.samples.last() {
        Some(point) => point,
        None => return Err("采样结果为空".to_string()),
    };
    assert!(last.raw_correlation.abs() < 0.05);
    assert!((last.mono_drop_db - 3.01).abs() < 0.2);
    assert_eq!(report.verdict, CompatibilityVerdict::Caution);
    Ok(())
}

#[test]
fn test_silent_signal_is_classified_silent_and_compatible() -> Result<(), String> {
    let spec = PhaseWindowSpec::default_spec(48_000).map_err(|e| e.to_string())?;
    let left = vec![0.0; 1024];
    let right = vec![0.0; 1024];
    let report = audit_channel(&spec, "静音总线", &left, &right).map_err(|e| e.to_string())?;

    assert_eq!(report.active_frames, 0);
    assert_eq!(report.verdict, CompatibilityVerdict::Compatible);
    assert_eq!(
        report.zone_counts.get(&CorrelationZone::Silent).copied(),
        Some(1024)
    );
    Ok(())
}

#[test]
fn test_ballistic_attack_and_release_behavior() -> Result<(), String> {
    let spec = PhaseWindowSpec {
        sample_rate_hz: 1000,
        window_duration_ms: 1,
        release_ms: 100,
        critical_threshold: -0.5,
        warning_threshold: 0.0,
        healthy_threshold: 0.3,
        silence_floor_dbfs: -70.0,
        max_out_of_phase_sustain_ms: 5,
        mono_drop_caution_db: 3.0,
        mono_drop_fail_db: 6.0,
    };
    let mut meter = SlidingCorrelationMeter::new(spec).map_err(|e| e.to_string())?;
    assert_eq!(meter.window_capacity(), 1);

    let p0 = meter.process_frame(0, 0.5, 0.5);
    assert!((p0.smoothed_correlation - 1.0).abs() < 1.0e-6);

    let p1 = meter.process_frame(1, 0.5, -0.5);
    assert!((p1.smoothed_correlation + 1.0).abs() < 1.0e-6);

    let p2 = meter.process_frame(2, 0.5, 0.5);
    assert!(p2.smoothed_correlation < 0.0 && p2.smoothed_correlation > -1.0);

    meter.reset();
    let p_after = meter.process_frame(0, 0.5, 0.5);
    assert!((p_after.smoothed_correlation - 1.0).abs() < 1.0e-6);
    Ok(())
}

#[test]
fn test_input_validation_errors_are_chinese() -> Result<(), String> {
    let spec = PhaseWindowSpec::default_spec(48_000).map_err(|e| e.to_string())?;
    let empty_name = audit_channel(&spec, "  ", &[0.1], &[0.1]);
    assert!(matches!(
        empty_name,
        Err(PhaseWindowError::EmptyChannelName)
    ));

    let mismatch = audit_channel(&spec, "鼓组", &[0.1, 0.2], &[0.1]);
    assert!(matches!(
        mismatch,
        Err(PhaseWindowError::ChannelLengthMismatch { .. })
    ));

    let empty_buf = audit_channel(&spec, "贝斯", &[], &[]);
    assert!(matches!(
        empty_buf,
        Err(PhaseWindowError::EmptyAudioBlock { .. })
    ));

    let nan_err = audit_channel(&spec, "吉他", &[f64::NAN], &[0.0]);
    assert!(matches!(
        nan_err,
        Err(PhaseWindowError::NonFiniteSample { .. })
    ));
    if let Err(err) = nan_err {
        assert!(err.to_string().contains("非有限"));
    }
    Ok(())
}

#[test]
fn test_batch_audit_duplicate_and_report_format() -> Result<(), String> {
    let spec = PhaseWindowSpec::default_spec(48_000).map_err(|e| e.to_string())?;
    let (in_l, in_r) = sine_pair(2400, 48_000, 440.0, 0.0);
    let (out_l, out_r) = sine_pair(2400, 48_000, 440.0, core::f64::consts::PI);

    let dup = vec![
        ("人声".to_string(), in_l.clone(), in_r.clone()),
        ("人声".to_string(), in_l.clone(), in_r.clone()),
    ];
    assert!(matches!(
        audit_channels(&spec, &dup),
        Err(PhaseWindowError::DuplicateChannel { .. })
    ));

    let batch = vec![
        ("人声".to_string(), in_l, in_r),
        ("合成器".to_string(), out_l, out_r),
    ];
    let summary = audit_channels(&spec, &batch).map_err(|e| e.to_string())?;
    assert_eq!(summary.overall_verdict, CompatibilityVerdict::Incompatible);
    assert!(summary.flagged_channels.contains("合成器"));
    assert!(!summary.flagged_channels.contains("人声"));

    let text = format_audit_report(&summary);
    assert!(text.contains("立体声相位相关与单声道兼容审计报告"));
    assert!(text.contains("单声道不兼容"));
    Ok(())
}

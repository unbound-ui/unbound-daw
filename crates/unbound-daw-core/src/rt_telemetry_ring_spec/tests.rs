use super::{
    BudgetAlertLevel, DEFAULT_RING_CAPACITY, LoadShedAction, RtBudgetProfile, RtCallbackEvent,
    RtTelemetryRing, TelemetryError, build_summary, diagnose_budget, fnv1a64,
};

#[test]
fn commercial_preset_deadlines_match_spec() -> Result<(), TelemetryError> {
    let p44 = RtBudgetProfile::from_commercial_preset(44_100, 128)?;
    assert_eq!(p44.deadline_us, 2_902);
    let p48_128 = RtBudgetProfile::from_commercial_preset(48_000, 128)?;
    assert_eq!(p48_128.deadline_us, 2_667);
    let p48_64 = RtBudgetProfile::from_commercial_preset(48_000, 64)?;
    assert_eq!(p48_64.deadline_us, 1_333);
    let p96_256 = RtBudgetProfile::from_commercial_preset(96_000, 256)?;
    assert_eq!(p96_256.deadline_us, 2_667);
    let p96_128 = RtBudgetProfile::from_commercial_preset(96_000, 128)?;
    assert_eq!(p96_128.deadline_us, 1_333);
    let p96_64 = RtBudgetProfile::from_commercial_preset(96_000, 64)?;
    assert_eq!(p96_64.deadline_us, 667);

    let computed = RtBudgetProfile::compute_deadline_us(48_000, 128)?;
    assert_eq!(computed, 2_667);
    assert_eq!(
        RtBudgetProfile::from_commercial_preset(48_000, 512),
        Err(TelemetryError::UnsupportedPreset)
    );
    Ok(())
}

#[test]
fn validation_returns_chinese_errors() -> Result<(), TelemetryError> {
    assert_eq!(
        RtBudgetProfile::new(0, 128, 2_667, 7_000, 9_000, 0),
        Err(TelemetryError::InvalidSampleRate)
    );
    assert_eq!(
        RtBudgetProfile::new(48_000, 0, 2_667, 7_000, 9_000, 0),
        Err(TelemetryError::InvalidBlockFrames)
    );
    assert_eq!(
        RtBudgetProfile::new(48_000, 128, 0, 7_000, 9_000, 0),
        Err(TelemetryError::InvalidBudgetMicros)
    );
    assert_eq!(
        RtBudgetProfile::new(48_000, 128, 2_667, 9_000, 7_000, 0),
        Err(TelemetryError::InvalidThresholdOrder)
    );
    assert_eq!(
        RtCallbackEvent::new(0, 0, 100, 2_667, 0, 0, f64::NAN),
        Err(TelemetryError::InvalidPeakAmplitude)
    );
    assert_eq!(
        RtCallbackEvent::new(0, 0, 100, 2_667, 0, 0, -0.1),
        Err(TelemetryError::InvalidPeakAmplitude)
    );
    assert_eq!(
        RtTelemetryRing::<0>::new(),
        Err(TelemetryError::CapacityMismatch)
    );

    let msg = TelemetryError::SequenceRegression.to_string();
    assert!(msg.contains("单调递增"));
    Ok(())
}

#[test]
fn ring_overflow_drop_and_window_order() -> Result<(), TelemetryError> {
    let mut ring: RtTelemetryRing<4> = RtTelemetryRing::new()?;
    for idx in 0_u64..7 {
        let overwritten = ring.push_auto_seq(idx * 1_000, 200 + idx * 50, 2_000, 0, 1, 0.25)?;
        assert_eq!(overwritten, idx >= 4);
    }

    assert_eq!(ring.len(), 4);
    assert!(ring.is_full());
    assert_eq!(ring.total_written(), 7);
    assert_eq!(ring.overflow_dropped(), 3);

    let snap = ring.snapshot();
    assert_eq!(snap.latest_sequence, 6);
    let slice = snap.as_slice();
    assert_eq!(slice.len(), 4);
    assert_eq!(slice[0].sequence, 3);
    assert_eq!(slice[3].sequence, 6);

    let mut window = [RtCallbackEvent::empty(); 2];
    let copied = snap.read_window(2, &mut window)?;
    assert_eq!(copied, 2);
    assert_eq!(window[0].sequence, 5);
    assert_eq!(window[1].sequence, 6);

    let snapshot_again = ring.snapshot();
    assert_eq!(snap, snapshot_again);

    let regressed = RtCallbackEvent::new(2, 9_000, 100, 2_000, 0, 0, 0.1)?;
    assert_eq!(
        ring.try_push(regressed),
        Err(TelemetryError::SequenceRegression)
    );
    Ok(())
}

#[test]
fn histogram_percentiles_and_metrics() -> Result<(), TelemetryError> {
    let profile = RtBudgetProfile::from_commercial_preset(48_000, 128)?;
    let mut ring: RtTelemetryRing<DEFAULT_RING_CAPACITY> = RtTelemetryRing::new()?;
    for idx in 0_u64..20 {
        let duration_us = if idx == 19 { 2_500 } else { 500 + idx * 50 };
        ring.push_auto_seq(idx * 2_667_000, duration_us, profile.deadline_us, 0, 2, 0.5)?;
    }

    let snap = ring.snapshot();
    let hist = snap.histogram(profile.deadline_us)?;
    assert_eq!(hist.total_samples, 20);
    assert!(hist.p50_us <= hist.p95_us);
    assert!(hist.p95_us <= hist.p99_us);

    let metrics = snap.metrics(&profile)?;
    assert_eq!(metrics.sample_count, 20);
    assert_eq!(metrics.min_duration_us, 500);
    assert_eq!(metrics.max_duration_us, 2_500);
    assert_eq!(metrics.total_denormal_flush_count, 40);
    assert_eq!(metrics.total_xrun_count, 0);
    Ok(())
}

#[test]
fn alert_level_and_load_shed_diagnosis() -> Result<(), TelemetryError> {
    let profile = RtBudgetProfile::from_commercial_preset(48_000, 128)?;

    let mut normal_ring: RtTelemetryRing<8> = RtTelemetryRing::new()?;
    for idx in 0_u64..8 {
        normal_ring.push_auto_seq(idx, 600, profile.deadline_us, 0, 0, 0.3)?;
    }
    let normal_diag = diagnose_budget(&normal_ring.snapshot().metrics(&profile)?, &profile);
    assert_eq!(normal_diag.alert_level, BudgetAlertLevel::Normal);
    assert_eq!(normal_diag.recommended_action, LoadShedAction::None);

    let mut warn_ring: RtTelemetryRing<8> = RtTelemetryRing::new()?;
    for idx in 0_u64..8 {
        warn_ring.push_auto_seq(idx, 2_000, profile.deadline_us, 0, 4, 0.6)?;
    }
    let warn_diag = diagnose_budget(&warn_ring.snapshot().metrics(&profile)?, &profile);
    assert_eq!(warn_diag.alert_level, BudgetAlertLevel::Warning);
    assert_eq!(
        warn_diag.recommended_action,
        LoadShedAction::ReduceReverbDensity
    );

    let mut overload_ring: RtTelemetryRing<8> = RtTelemetryRing::new()?;
    for idx in 0_u64..8 {
        overload_ring.push_auto_seq(idx, 2_500, profile.deadline_us, 0, 0, 0.9)?;
    }
    let overload_diag = diagnose_budget(&overload_ring.snapshot().metrics(&profile)?, &profile);
    assert_eq!(overload_diag.alert_level, BudgetAlertLevel::Overload);
    assert_eq!(
        overload_diag.recommended_action,
        LoadShedAction::FreezeHeavyTracks
    );

    let mut xrun_ring: RtTelemetryRing<8> = RtTelemetryRing::new()?;
    for idx in 0_u64..8 {
        let xrun = if idx == 7 { 1 } else { 0 };
        xrun_ring.push_auto_seq(idx, 800, profile.deadline_us, xrun, 0, 0.4)?;
    }
    let xrun_diag = diagnose_budget(&xrun_ring.snapshot().metrics(&profile)?, &profile);
    assert_eq!(xrun_diag.alert_level, BudgetAlertLevel::Overload);
    assert!(xrun_diag.xrun_detected);
    assert_eq!(
        xrun_diag.recommended_action,
        LoadShedAction::EmergencyBufferExpand
    );
    Ok(())
}

#[test]
fn btreemap_summary_and_fnv1a_digest_verify() -> Result<(), TelemetryError> {
    let profile = RtBudgetProfile::from_commercial_preset(96_000, 128)?;
    let mut ring: RtTelemetryRing<16> = RtTelemetryRing::new()?;
    for idx in 0_u64..10 {
        ring.push_auto_seq(idx * 500, 350 + idx * 10, profile.deadline_us, 0, 1, 0.42)?;
    }

    let snap = ring.snapshot();
    let digest = snap.digest_fnv1a64();
    snap.verify_digest(digest)?;
    assert_eq!(
        snap.verify_digest(digest ^ 1),
        Err(TelemetryError::DigestMismatch)
    );

    let summary = build_summary(&snap, &profile)?;
    summary.verify()?;
    assert_eq!(summary.fields.len(), 18);
    assert_eq!(summary.digest_hex.len(), 16);
    assert_eq!(
        summary.fields.get("alert_level").map(String::as_str),
        Some("正常")
    );

    let mut tampered = summary.clone();
    tampered.fields.insert("xrun_total", "99".to_string());
    assert_eq!(tampered.verify(), Err(TelemetryError::DigestMismatch));

    assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a64(b"foobar"), 0x8594_4171_f739_67e8);
    Ok(())
}

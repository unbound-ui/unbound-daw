use super::*;

#[test]
fn config_validation_rejects_bad_parameters() {
    let mut cfg = IemSafetyConfig::default_stage();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 0;
    assert_eq!(
        IemSafetyEngine::new(cfg.clone()).err(),
        Some(IemSafetyError::InvalidSampleRate)
    );

    cfg = IemSafetyConfig::default_stage();
    cfg.max_audit_events = 0;
    assert_eq!(
        IemSafetyEngine::new(cfg.clone()).err(),
        Some(IemSafetyError::AuditLimitInvalid)
    );

    cfg = IemSafetyConfig::default_stage();
    cfg.reference_spl_db = -1.0;
    assert_eq!(
        IemSafetyEngine::new(cfg.clone()).err(),
        Some(IemSafetyError::InvalidSplReference)
    );

    cfg = IemSafetyConfig::default_stage();
    cfg.limiter_ceiling_dbfs = 1.0;
    assert!(matches!(
        IemSafetyEngine::new(cfg),
        Err(IemSafetyError::InvalidConfig(_))
    ));
}

#[test]
fn register_and_remove_channels_with_chinese_errors() -> Result<(), IemSafetyError> {
    let mut engine = IemSafetyEngine::new(IemSafetyConfig::default_stage())?;
    engine.register_channel(1, "主唱")?;
    engine.register_channel(2, " ")?;
    assert_eq!(engine.channel_ids(), vec![1, 2]);

    let dup = engine.register_channel(1, "主唱重复");
    assert_eq!(dup, Err(IemSafetyError::DuplicateChannel(1)));
    assert!(
        dup.err()
            .map(|e| e.to_string().contains("重复注册"))
            .unwrap_or(false)
    );

    let missing = engine.channel_snapshot(99);
    assert_eq!(missing, Err(IemSafetyError::ChannelNotFound(99)));
    assert!(
        missing
            .err()
            .map(|e| e.to_string().contains("不存在"))
            .unwrap_or(false)
    );

    let snap2 = engine.channel_snapshot(2)?;
    assert_eq!(snap2.label, "耳返通道-2");
    assert_eq!(snap2.state, CircuitState::Armed);

    engine.remove_channel(2)?;
    assert_eq!(engine.channel_ids(), vec![1]);
    assert_eq!(
        engine.remove_channel(2),
        Err(IemSafetyError::ChannelNotFound(2))
    );
    Ok(())
}

#[test]
fn nan_and_inf_trigger_instant_mute_and_latch() -> Result<(), IemSafetyError> {
    let mut cfg = IemSafetyConfig::default_stage();
    cfg.hold_ms = 5.0;
    cfg.recovery_ramp_ms = 5.0;
    cfg.latch_after_trips = 2;
    let mut engine = IemSafetyEngine::new(cfg)?;
    engine.register_channel(1, "吉他手")?;

    let mut block1 = vec![0.1, f64::NAN, 0.2, 0.2];
    let r1 = engine.process_block(1, &mut block1)?;
    assert_eq!(r1.sanitized_non_finite_count, 1);
    assert!(r1.tripped);
    assert_eq!(r1.final_state, CircuitState::MutedHold);
    assert_eq!(r1.final_gain, 0.0);
    assert_eq!(block1[1], 0.0);
    assert_eq!(block1[2], 0.0);
    assert_eq!(block1[3], 0.0);

    let mut block2 = vec![f64::INFINITY, 0.1, 0.1];
    let r2 = engine.process_block(1, &mut block2)?;
    assert_eq!(r2.sanitized_non_finite_count, 1);
    assert_eq!(r2.final_state, CircuitState::LatchedMute);
    assert_eq!(r2.final_gain, 0.0);

    assert!(engine.any_tripped());
    assert!(
        engine
            .channels_in_state(CircuitState::LatchedMute)
            .contains(&1)
    );

    engine.manual_reset_channel(1)?;
    assert!(!engine.any_tripped());
    assert_eq!(
        engine.manual_reset_channel(1),
        Err(IemSafetyError::NotRecoverable(1))
    );
    Ok(())
}

#[test]
fn burst_clipping_trips_and_recovers_gradually() -> Result<(), IemSafetyError> {
    let mut cfg = IemSafetyConfig::default_stage();
    cfg.sample_rate_hz = 1_000;
    cfg.trip_burst_samples = 3;
    cfg.hold_ms = 2.0;
    cfg.recovery_ramp_ms = 4.0;
    cfg.latch_after_trips = 5;
    let mut engine = IemSafetyEngine::new(cfg)?;
    engine.register_channel(7, "贝斯")?;

    let mut trip_block = vec![1.2, 1.2, 1.2, 0.5];
    let r1 = engine.process_block(7, &mut trip_block)?;
    assert!(r1.tripped);
    assert_eq!(r1.clipped_sample_count, 3);
    assert_eq!(r1.final_state, CircuitState::MutedHold);
    assert_eq!(trip_block[3], 0.0);

    let mut hold_block = vec![0.2, 0.2];
    let r2 = engine.process_block(7, &mut hold_block)?;
    assert_eq!(r2.final_state, CircuitState::Recovering);
    assert_eq!(hold_block[0], 0.0);
    assert!((r2.final_gain - 0.25).abs() < 1.0e-9);

    let mut mid_ramp = vec![0.5, 0.5];
    let r3 = engine.process_block(7, &mut mid_ramp)?;
    assert_eq!(r3.final_state, CircuitState::Recovering);
    assert!((r3.final_gain - 0.75).abs() < 1.0e-9);
    assert!(mid_ramp[0] > 0.0 && mid_ramp[1] > mid_ramp[0]);

    let mut end_ramp = vec![0.5, 0.5];
    let r4 = engine.process_block(7, &mut end_ramp)?;
    assert_eq!(r4.final_state, CircuitState::Armed);
    assert!((r4.final_gain - 1.0).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn multi_channel_spl_dose_accumulation_and_audit_log() -> Result<(), IemSafetyError> {
    let mut cfg = IemSafetyConfig::default_stage();
    cfg.sample_rate_hz = 1_000;
    cfg.reference_spl_db = 118.0;
    cfg.dose_reference_db = 85.0;
    cfg.dose_exchange_rate_db = 3.0;
    cfg.dose_reference_duration_sec = 1.0;
    cfg.dose_warning_pct = 50.0;
    cfg.dose_critical_pct = 100.0;
    cfg.spl_warning_db = 95.0;
    cfg.spl_critical_db = 105.0;
    cfg.trip_burst_samples = 10_000;
    cfg.max_audit_events = 32;
    let mut engine = IemSafetyEngine::new(cfg)?;
    engine.register_channel(1, "主唱A")?;
    engine.register_channel(2, "鼓手B")?;

    let mut blocks = BTreeMap::new();
    blocks.insert(1, vec![0.5; 500]);
    blocks.insert(2, vec![0.02; 500]);

    let reports = engine.process_multi_channel(&mut blocks)?;
    assert_eq!(reports.len(), 2);
    let (Some(a), Some(b)) = (reports.get(&1), reports.get(&2)) else {
        return Err(IemSafetyError::ChannelNotFound(1));
    };
    assert!(a.rms_spl_db > b.rms_spl_db);
    assert!(a.dose_pct > b.dose_pct);
    assert!(a.dose_pct >= 100.0);

    assert!(engine.max_dose_pct() >= 100.0);
    let crit = engine.audit_events_min_severity(SafetySeverity::Critical);
    assert!(!crit.is_empty());

    let ch1_events = engine.audit_events_for_channel(1);
    assert!(!ch1_events.is_empty());

    let summary = engine.audit_summary();
    assert_eq!(summary.total_events, engine.audit_events().len());
    assert!(summary.affected_channels.contains(&1));
    assert!(summary.affected_channels.contains(&2));
    assert!(summary.by_severity.contains_key(&SafetySeverity::Critical));
    assert!(summary.by_kind.contains_key(&SafetyEventKind::SplCritical));

    engine.reset_channel_dose(1)?;
    let snap = engine.channel_snapshot(1)?;
    assert_eq!(snap.dose_pct, 0.0);
    assert!(!snap.dose_warning_emitted);
    assert!(!snap.dose_critical_emitted);

    assert_eq!(
        engine.process_block(1, &mut []),
        Err(IemSafetyError::InvalidBlockSize)
    );
    assert_eq!(engine.config().sample_rate_hz, 1_000);
    assert_eq!(SafetySeverity::Trip.label_zh(), "熔断");
    assert_eq!(CircuitState::Armed.label_zh(), "就绪");
    assert_eq!(SafetyEventKind::DoseReset.label_zh(), "剂量清零");
    Ok(())
}

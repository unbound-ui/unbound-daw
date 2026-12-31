use super::*;

#[test]
fn default_config_is_valid() {
    let cfg = SyncSpecConfig::default_commercial();
    assert!(cfg.validate().is_ok());
    assert_eq!(cfg.heartbeat.warn_after_ms(), 20);
    assert_eq!(cfg.heartbeat.timeout_after_ms(), 50);
    assert_eq!(cfg.fade_budget.min_samples(), 96);
    assert_eq!(cfg.fade_budget.target_samples(), 480);
    assert_eq!(cfg.fade_budget.max_samples(), 2_400);
    assert!(cfg.fade_budget.fits_latency_budget(50.0));
    assert!(!cfg.fade_budget.fits_latency_budget(95.0));
}

#[test]
fn crossfade_curves_preserve_endpoints_and_energy() {
    let (out0, in0) = CrossfadeCurve::EqualPower.evaluate_gains(0.0);
    let (out1, in1) = CrossfadeCurve::EqualPower.evaluate_gains(1.0);
    let (outm, inm) = CrossfadeCurve::EqualPower.evaluate_gains(0.5);
    assert!((out0 - 1.0).abs() < 1e-9 && in0.abs() < 1e-9);
    assert!(out1.abs() < 1e-9 && (in1 - 1.0).abs() < 1e-9);
    assert!((outm * outm + inm * inm - 1.0).abs() < 1e-9);

    let (l_out, l_in) = CrossfadeCurve::Linear.evaluate_gains(0.25);
    assert!((l_out + l_in - 1.0).abs() < 1e-9);

    let (c_out, c_in) = CrossfadeCurve::CosineHalf.evaluate_gains(0.5);
    assert!((c_out - 0.5).abs() < 1e-9 && (c_in - 0.5).abs() < 1e-9);

    let (n_out, n_in) = CrossfadeCurve::EqualPower.evaluate_gains(f64::NAN);
    assert!((n_out - 1.0).abs() < 1e-9 && n_in.abs() < 1e-9);
}

#[test]
fn invalid_configs_return_chinese_errors() {
    let mut cfg = SyncSpecConfig::default_commercial();
    cfg.heartbeat.timeout_miss_count = cfg.heartbeat.warn_miss_count;
    assert_eq!(cfg.validate(), Err(SyncSpecError::InvalidHeartbeatConfig));

    let mut cfg2 = SyncSpecConfig::default_commercial();
    cfg2.drift.max_phase_deg = 2.0;
    assert_eq!(cfg2.validate(), Err(SyncSpecError::InvalidDriftThreshold));

    let mut cfg3 = SyncSpecConfig::default_commercial();
    cfg3.fade_budget.sample_rate_hz = 0;
    assert_eq!(cfg3.validate(), Err(SyncSpecError::InvalidSampleRate));

    let mut cfg4 = SyncSpecConfig::default_commercial();
    cfg4.max_audit_entries = 0;
    assert_eq!(cfg4.validate(), Err(SyncSpecError::InvalidAuditCapacity));

    assert!(
        SyncSpecError::InvalidFadeBudget
            .to_string()
            .contains("淡化窗")
    );
}

#[test]
fn heartbeat_timeout_triggers_click_free_failover() -> Result<(), SyncSpecError> {
    let cfg = SyncSpecConfig::default_commercial();
    let mut ctrl = LiveBackupSyncController::new(cfg, 1_000)?;

    ctrl.record_heartbeat(MachineRole::Backup, 1_020)?;
    let (ph, bh) = ctrl.evaluate_health(1_025)?;
    assert_eq!(ph, NodeHealth::Degraded);
    assert_eq!(bh, NodeHealth::Healthy);
    assert!(ctrl.evaluate_failover(1_025)?.is_none());

    ctrl.record_heartbeat(MachineRole::Backup, 1_045)?;
    let plan = ctrl.evaluate_failover(1_055)?;
    assert!(plan.is_some());
    if let Some(p) = plan {
        assert!((p.duration_ms - 10.0).abs() < 1e-9);
        assert_eq!(p.duration_samples, 480);
        assert!(p.zero_crossing_aligned);
    }

    let snap = ctrl.snapshot();
    assert_eq!(snap.active_role, MachineRole::Backup);
    assert_eq!(snap.sync_state, SyncState::FailedOver);
    assert_eq!(snap.failover_count, 1);
    assert_eq!(
        ctrl.audit_log().last().map(|e| e.kind),
        Some(AuditEventKind::FailoverTriggered)
    );
    Ok(())
}

#[test]
fn failover_refused_when_backup_unhealthy() -> Result<(), SyncSpecError> {
    let cfg = SyncSpecConfig::default_commercial();
    let mut ctrl = LiveBackupSyncController::new(cfg, 0)?;
    assert_eq!(
        ctrl.evaluate_failover(100),
        Err(SyncSpecError::BackupNotHealthy)
    );
    assert_eq!(ctrl.snapshot().active_role, MachineRole::Primary);
    Ok(())
}

#[test]
fn drift_validation_detects_warning_and_exceed() -> Result<(), SyncSpecError> {
    let cfg = SyncSpecConfig::default_commercial();
    let mut ctrl = LiveBackupSyncController::new(cfg, 0)?;

    let ok = ctrl.validate_drift(DriftSample {
        timestamp_ms: 10,
        phase_error_deg: 2.0,
        timecode_error_ms: 0.2,
        sample_offset: 12,
    })?;
    assert!(ok.within_warn && ok.within_limit);
    assert_eq!(ctrl.snapshot().sync_state, SyncState::Locked);

    let warn = ctrl.validate_drift(DriftSample {
        timestamp_ms: 20,
        phase_error_deg: 8.0,
        timecode_error_ms: 0.8,
        sample_offset: 48,
    })?;
    assert!(!warn.within_warn && warn.within_limit);
    assert_eq!(ctrl.snapshot().sync_state, SyncState::Drifting);

    let bad = ctrl.validate_drift(DriftSample {
        timestamp_ms: 30,
        phase_error_deg: 25.0,
        timecode_error_ms: 3.5,
        sample_offset: 120,
    })?;
    assert!(!bad.within_limit);
    assert_eq!(ctrl.snapshot().sync_state, SyncState::OutOfSync);

    let nan_res = ctrl.validate_drift(DriftSample {
        timestamp_ms: 40,
        phase_error_deg: f64::NAN,
        timecode_error_ms: 0.1,
        sample_offset: 1,
    });
    assert_eq!(nan_res, Err(SyncSpecError::NonFiniteMetric));
    Ok(())
}

#[test]
fn failback_requires_hold_window_drift_lock_and_token_confirmation() -> Result<(), SyncSpecError> {
    let mut cfg = SyncSpecConfig::default_commercial();
    cfg.failback.min_healthy_hold_ms = 60;
    let mut ctrl = LiveBackupSyncController::new(cfg, 0)?;

    ctrl.record_heartbeat(MachineRole::Backup, 45)?;
    assert!(ctrl.evaluate_failover(55)?.is_some());

    ctrl.record_heartbeat(MachineRole::Primary, 100)?;
    ctrl.record_heartbeat(MachineRole::Backup, 100)?;
    assert_eq!(
        ctrl.request_failback(110, "控制台值班员"),
        Err(SyncSpecError::HoldWindowNotElapsed)
    );

    for step in (120..=180).step_by(10) {
        ctrl.record_heartbeat(MachineRole::Primary, step)?;
        ctrl.record_heartbeat(MachineRole::Backup, step)?;
    }
    let _ = ctrl.validate_drift(DriftSample {
        timestamp_ms: 185,
        phase_error_deg: 30.0,
        timecode_error_ms: 4.0,
        sample_offset: 200,
    })?;
    assert_eq!(
        ctrl.request_failback(190, "控制台值班员"),
        Err(SyncSpecError::DriftTooLargeForFailback)
    );

    let _ = ctrl.validate_drift(DriftSample {
        timestamp_ms: 192,
        phase_error_deg: 1.5,
        timecode_error_ms: 0.1,
        sample_offset: 8,
    })?;
    let req = ctrl.request_failback(195, "控制台值班员")?;
    assert!(ctrl.snapshot().has_pending_failback);

    assert_eq!(
        ctrl.confirm_failback(196, req.token + 99, "控制台值班员"),
        Err(SyncSpecError::ConfirmationTokenMismatch)
    );

    let plan = ctrl.confirm_failback(198, req.token, "控制台值班员")?;
    assert_eq!(plan.duration_samples, 480);
    let snap = ctrl.snapshot();
    assert_eq!(snap.active_role, MachineRole::Primary);
    assert_eq!(snap.sync_state, SyncState::Locked);
    assert_eq!(snap.failback_count, 1);
    assert!(!snap.has_pending_failback);
    Ok(())
}

#[test]
fn failback_expires_and_cancel_prevents_jump() -> Result<(), SyncSpecError> {
    let mut cfg = SyncSpecConfig::default_commercial();
    cfg.failback.min_healthy_hold_ms = 60;
    cfg.failback.confirm_window_ms = 100;
    let mut ctrl = LiveBackupSyncController::new(cfg, 0)?;

    ctrl.record_heartbeat(MachineRole::Backup, 45)?;
    assert!(ctrl.evaluate_failover(55)?.is_some());

    for step in (100..=180).step_by(10) {
        ctrl.record_heartbeat(MachineRole::Primary, step)?;
        ctrl.record_heartbeat(MachineRole::Backup, step)?;
    }
    let req = ctrl.request_failback(185, "音响师")?;

    for step in (190..=290).step_by(10) {
        ctrl.record_heartbeat(MachineRole::Primary, step)?;
        ctrl.record_heartbeat(MachineRole::Backup, step)?;
    }
    assert_eq!(
        ctrl.confirm_failback(295, req.token, "音响师"),
        Err(SyncSpecError::ConfirmationExpired)
    );
    assert_eq!(ctrl.snapshot().active_role, MachineRole::Backup);

    let req2 = ctrl.request_failback(298, "音响师")?;
    ctrl.cancel_failback(299, "音响师")?;
    assert_eq!(
        ctrl.confirm_failback(300, req2.token, "音响师"),
        Err(SyncSpecError::FailbackNotRequested)
    );
    Ok(())
}

#[test]
fn audit_log_enforces_capacity_and_tracks_drops() -> Result<(), SyncSpecError> {
    let mut log = AuditLog::new(3)?;
    for i in 0..5_u64 {
        log.push(
            i * 10,
            MachineRole::Primary,
            AuditEventKind::DriftWithinLimit,
            format!("记录{}", i),
        );
    }
    assert_eq!(log.len(), 3);
    assert_eq!(log.dropped_count(), 2);
    assert_eq!(log.entries().first().map(|e| e.seq), Some(3));
    assert_eq!(log.last().map(|e| e.seq), Some(5));
    Ok(())
}

#[test]
fn clock_regression_is_rejected() -> Result<(), SyncSpecError> {
    let cfg = SyncSpecConfig::default_commercial();
    let mut ctrl = LiveBackupSyncController::new(cfg, 500)?;
    assert_eq!(
        ctrl.record_heartbeat(MachineRole::Primary, 499),
        Err(SyncSpecError::ClockRegression)
    );
    Ok(())
}

#[test]
fn fade_budget_rejects_insufficient_window() {
    let budget = FadeWindowBudget {
        sample_rate_hz: 48_000,
        min_fade_ms: 4.0,
        target_fade_ms: 10.0,
        max_fade_ms: 40.0,
        curve: CrossfadeCurve::CosineHalf,
        max_switch_latency_ms: 80.0,
    };
    assert_eq!(
        budget.compute_fade_plan(2.0),
        Err(SyncSpecError::InvalidFadeBudget)
    );
    assert_eq!(
        budget.compute_fade_plan(f64::INFINITY),
        Err(SyncSpecError::NonFiniteMetric)
    );
}

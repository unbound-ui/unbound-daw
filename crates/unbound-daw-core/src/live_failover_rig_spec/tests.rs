use super::*;

fn sample_hb(node_id: &str, timestamp_ms: u64, sequence: u64) -> RigHeartbeatSample {
    RigHeartbeatSample {
        node_id: node_id.to_string(),
        timestamp_ms,
        sequence,
        clock_locked: true,
        clock_drift_ppm: 5,
        dropout_count: 0,
        cpu_load_permille: 280,
        claiming_active: false,
    }
}

fn build_standard_config(policy_mode: FailoverPolicyMode) -> FailoverRigConfig {
    FailoverRigConfig {
        rig_id: "main-stage-rig-a".to_string(),
        policy_mode,
        timing: FailoverTimingSpec::default(),
        audit_capacity: default_audit_capacity(),
        auto_fence_split_brain: true,
        nodes: vec![
            RigNodeSpec::new(
                "node-primary",
                "主演出机 A",
                RigRole::Primary,
                0,
                AudioLinkProtocol::DantePrimarySecondary,
                ClockLockMode::PtpV2,
                true,
            ),
            RigNodeSpec::new(
                "node-standby-1",
                "热备演出机 B",
                RigRole::HotStandby,
                1,
                AudioLinkProtocol::DantePrimarySecondary,
                ClockLockMode::PtpV2,
                true,
            ),
            RigNodeSpec::new(
                "node-cold-1",
                "冷备演出机 C",
                RigRole::ColdSpare,
                2,
                AudioLinkProtocol::MadiOptical,
                ClockLockMode::WordClock,
                true,
            ),
            RigNodeSpec::new(
                "node-observer",
                "舞台监看终端",
                RigRole::Observer,
                9,
                AudioLinkProtocol::LocalDualInterface,
                ClockLockMode::Internal,
                false,
            ),
        ],
    }
}

#[test]
fn config_validation_rejects_invalid_topology_and_timing() {
    let mut cfg = build_standard_config(FailoverPolicyMode::Automatic);
    cfg.rig_id = "   ".to_string();
    assert_eq!(cfg.validate(), Err(FailoverRigError::EmptyRigId));

    let mut cfg = build_standard_config(FailoverPolicyMode::Automatic);
    cfg.timing.heartbeat_interval_ms = 10;
    assert!(matches!(
        cfg.validate(),
        Err(FailoverRigError::InvalidHeartbeatIntervalMs { .. })
    ));

    let mut cfg = build_standard_config(FailoverPolicyMode::Automatic);
    cfg.timing.crossfade_ramp_ms = 500;
    assert!(matches!(
        cfg.validate(),
        Err(FailoverRigError::InvalidCrossfadeRampMs { .. })
    ));

    let mut cfg = build_standard_config(FailoverPolicyMode::Automatic);
    cfg.nodes[1].role = RigRole::Primary;
    assert_eq!(cfg.validate(), Err(FailoverRigError::DuplicatePrimaryRole));

    let mut cfg = build_standard_config(FailoverPolicyMode::Automatic);
    cfg.nodes[0].role = RigRole::HotStandby;
    assert_eq!(cfg.validate(), Err(FailoverRigError::MissingPrimaryNode));

    let mut cfg = build_standard_config(FailoverPolicyMode::Automatic);
    cfg.nodes[2].node_id = "node-standby-1".to_string();
    assert_eq!(
        cfg.validate(),
        Err(FailoverRigError::DuplicateNodeId(
            "node-standby-1".to_string()
        ))
    );
}

#[test]
fn automatic_failover_triggers_on_primary_heartbeat_timeout() -> Result<(), FailoverRigError> {
    let mut engine = FailoverRigEngine::new(build_standard_config(FailoverPolicyMode::Automatic))?;
    assert_eq!(engine.active_node_id(), "node-primary");
    assert_eq!(engine.active_bus_target(), BusSourceTarget::PrimaryBus);

    engine.record_heartbeat(sample_hb("node-primary", 1_000, 1))?;
    engine.record_heartbeat(sample_hb("node-standby-1", 1_000, 1))?;
    engine.record_heartbeat(sample_hb("node-cold-1", 1_000, 1))?;

    let stay = engine.evaluate_at(1_100);
    assert_eq!(stay.kind, SwitchDecisionKind::StayOnCurrent);
    assert!(stay.bus_command.is_none());

    engine.record_heartbeat(sample_hb("node-standby-1", 1_900, 2))?;
    let switched = engine.evaluate_at(1_900);
    assert_eq!(switched.kind, SwitchDecisionKind::SwitchToStandby);
    assert_eq!(switched.active_node_id, "node-standby-1");
    assert_eq!(switched.trigger, FailoverTrigger::PrimaryOffline);
    assert_eq!(engine.active_bus_target(), BusSourceTarget::StandbyBus);
    let cmd = match switched.bus_command {
        Some(cmd) => cmd,
        None => return Err(FailoverRigError::PendingConfirmNotFound),
    };
    assert_eq!(cmd.target_bus, BusSourceTarget::StandbyBus);
    assert_eq!(cmd.ramp_ms, default_failover_ramp_ms());
    Ok(())
}

#[test]
fn manual_confirm_workflow_confirm_and_cancel() -> Result<(), FailoverRigError> {
    let mut engine =
        FailoverRigEngine::new(build_standard_config(FailoverPolicyMode::ManualConfirm))?;
    engine.record_heartbeat(sample_hb("node-primary", 1_000, 1))?;
    engine.record_heartbeat(sample_hb("node-standby-1", 1_000, 1))?;
    engine.record_heartbeat(sample_hb("node-standby-1", 1_400, 2))?;

    let pending = engine.evaluate_at(1_400);
    assert_eq!(pending.kind, SwitchDecisionKind::PendingOperatorConfirm);
    assert_eq!(engine.active_node_id(), "node-primary");
    assert!(engine.pending_confirm().is_some());

    engine.cancel_pending_switch(1_450)?;
    assert!(engine.pending_confirm().is_none());
    assert_eq!(engine.active_node_id(), "node-primary");

    let pending_again = engine.evaluate_at(1_460);
    assert_eq!(
        pending_again.kind,
        SwitchDecisionKind::PendingOperatorConfirm
    );
    let confirmed = engine.confirm_pending_switch(1_500)?;
    assert_eq!(confirmed.kind, SwitchDecisionKind::SwitchToStandby);
    assert_eq!(engine.active_node_id(), "node-standby-1");
    assert!(engine.pending_confirm().is_none());
    Ok(())
}

#[test]
fn locked_on_primary_blocks_automatic_failover() -> Result<(), FailoverRigError> {
    let mut engine =
        FailoverRigEngine::new(build_standard_config(FailoverPolicyMode::LockedOnPrimary))?;
    engine.record_heartbeat(sample_hb("node-primary", 1_000, 1))?;
    engine.record_heartbeat(sample_hb("node-standby-1", 2_000, 2))?;

    let decision = engine.evaluate_at(2_000);
    assert_eq!(decision.kind, SwitchDecisionKind::BlockedLockedOnPrimary);
    assert_eq!(engine.active_node_id(), "node-primary");
    assert!(decision.bus_command.is_none());
    Ok(())
}

#[test]
fn split_brain_fences_rogue_active_node_and_allows_unfence() -> Result<(), FailoverRigError> {
    let mut engine = FailoverRigEngine::new(build_standard_config(FailoverPolicyMode::Automatic))?;
    engine.record_heartbeat(sample_hb("node-primary", 1_000, 1))?;
    let mut rogue = sample_hb("node-standby-1", 1_050, 1);
    rogue.claiming_active = true;
    engine.record_heartbeat(rogue)?;

    let fenced = engine.evaluate_at(1_060);
    assert_eq!(fenced.kind, SwitchDecisionKind::FencedSplitBrain);
    assert_eq!(fenced.candidate_node_id.as_deref(), Some("node-standby-1"));
    assert_eq!(
        engine.node_runtime("node-standby-1").map(|n| n.fenced),
        Some(true)
    );
    assert_eq!(
        engine.node_runtime("node-standby-1").map(|n| n.health),
        Some(RigHealth::Isolated)
    );

    engine.unfence_node("node-standby-1", 1_200)?;
    assert_eq!(
        engine.node_runtime("node-standby-1").map(|n| n.fenced),
        Some(false)
    );
    assert_eq!(
        engine.node_runtime("node-standby-1").map(|n| n.health),
        Some(RigHealth::Offline)
    );
    Ok(())
}

#[test]
fn clock_loss_and_dropout_burst_trigger_degraded_failover() -> Result<(), FailoverRigError> {
    let mut engine = FailoverRigEngine::new(build_standard_config(FailoverPolicyMode::Automatic))?;
    engine.record_heartbeat(sample_hb("node-standby-1", 2_000, 1))?;

    let mut bad_clock = sample_hb("node-primary", 2_000, 1);
    bad_clock.clock_locked = false;
    bad_clock.clock_drift_ppm = 120;
    let health = engine.record_heartbeat(bad_clock)?;
    assert_eq!(health, RigHealth::Degraded);

    let decision = engine.evaluate_at(2_010);
    assert_eq!(decision.kind, SwitchDecisionKind::SwitchToStandby);
    assert_eq!(decision.trigger, FailoverTrigger::ClockSyncLost);
    assert_eq!(engine.active_node_id(), "node-standby-1");

    let mut dropout_engine =
        FailoverRigEngine::new(build_standard_config(FailoverPolicyMode::Automatic))?;
    dropout_engine.record_heartbeat(sample_hb("node-standby-1", 3_000, 1))?;
    let mut burst = sample_hb("node-primary", 3_000, 1);
    burst.dropout_count = 5;
    dropout_engine.record_heartbeat(burst)?;
    let drop_decision = dropout_engine.evaluate_at(3_010);
    assert_eq!(drop_decision.trigger, FailoverTrigger::AudioDropoutBurst);
    Ok(())
}

#[test]
fn manual_switch_validates_target_and_cooldown_blocks_flap() -> Result<(), FailoverRigError> {
    let mut engine = FailoverRigEngine::new(build_standard_config(FailoverPolicyMode::Automatic))?;
    engine.record_heartbeat(sample_hb("node-primary", 1_000, 1))?;
    engine.record_heartbeat(sample_hb("node-standby-1", 1_000, 1))?;
    engine.record_heartbeat(sample_hb("node-observer", 1_000, 1))?;

    assert_eq!(
        engine.request_manual_switch("node-primary", 1_050),
        Err(FailoverRigError::NodeAlreadyActive(
            "node-primary".to_string()
        ))
    );
    assert!(matches!(
        engine.request_manual_switch("node-observer", 1_050),
        Err(FailoverRigError::InvalidOperatorSwitchTarget { .. })
    ));
    assert!(matches!(
        engine.request_manual_switch("node-cold-1", 1_050),
        Err(FailoverRigError::InvalidOperatorSwitchTarget { .. })
    ));

    let switched = engine.request_manual_switch("node-standby-1", 1_100)?;
    assert_eq!(switched.kind, SwitchDecisionKind::SwitchToStandby);
    assert_eq!(engine.active_node_id(), "node-standby-1");

    engine.record_heartbeat(sample_hb("node-primary", 2_850, 2))?;
    let blocked = engine.evaluate_at(2_900);
    assert_eq!(blocked.kind, SwitchDecisionKind::BlockedCooldownActive);
    assert_eq!(engine.active_node_id(), "node-standby-1");
    Ok(())
}

#[test]
fn heartbeat_rejects_timestamp_and_sequence_regression() -> Result<(), FailoverRigError> {
    let mut engine = FailoverRigEngine::new(build_standard_config(FailoverPolicyMode::Automatic))?;
    engine.record_heartbeat(sample_hb("node-primary", 5_000, 10))?;

    assert!(matches!(
        engine.record_heartbeat(sample_hb("node-primary", 4_999, 11)),
        Err(FailoverRigError::TimestampRegression { .. })
    ));
    assert!(matches!(
        engine.record_heartbeat(sample_hb("node-primary", 5_001, 9)),
        Err(FailoverRigError::SequenceRegression { .. })
    ));
    Ok(())
}

#[test]
fn audit_log_enforces_ring_capacity_and_summary_counts() -> Result<(), FailoverRigError> {
    let mut cfg = build_standard_config(FailoverPolicyMode::LockedOnPrimary);
    cfg.audit_capacity = 8;
    let mut engine = FailoverRigEngine::new(cfg)?;
    engine.record_heartbeat(sample_hb("node-primary", 1_000, 1))?;
    engine.record_heartbeat(sample_hb("node-standby-1", 1_000, 1))?;

    for step in 0_u64..12 {
        let now = 2_000 + step * 500;
        engine.record_heartbeat(sample_hb("node-standby-1", now, step + 2))?;
        let _ = engine.evaluate_at(now);
    }

    assert_eq!(engine.audit_log().len(), 8);
    assert_eq!(engine.audit_log()[0].seq, 5);
    assert_eq!(engine.audit_log()[7].seq, 12);

    let summary = engine.canonical_summary();
    assert_eq!(summary.rig_id, "main-stage-rig-a");
    assert_eq!(summary.total_nodes, 4);
    assert_eq!(summary.healthy_count, 1);
    assert_eq!(summary.offline_count, 3);
    assert_eq!(summary.audit_count, 8);
    assert!(!summary.has_pending_confirm);
    assert_eq!(ext_key(), "live_failover_rig_spec_v1");
    Ok(())
}

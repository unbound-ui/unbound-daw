use super::*;

fn healthy_sample() -> NodeHealthSample {
    NodeHealthSample {
        cpu_load_permille: 180,
        dsp_headroom_permille: 920,
        link_loss_permille: 0,
        audio_buffer_underruns: 0,
        clock_drift_us: 25,
        heartbeat_jitter_ms: 4,
    }
}

fn degraded_sample() -> NodeHealthSample {
    NodeHealthSample {
        cpu_load_permille: 900,
        dsp_headroom_permille: 200,
        link_loss_permille: 300,
        audio_buffer_underruns: 3,
        clock_drift_us: 400,
        heartbeat_jitter_ms: 50,
    }
}

fn make_packet(
    sender: NodeRole,
    epoch: u64,
    sequence: u64,
    received_at_ms: u64,
    claimed_active: bool,
    sample: NodeHealthSample,
) -> HeartbeatPacket {
    HeartbeatPacket {
        sender,
        epoch,
        sequence,
        sent_at_ms: received_at_ms.saturating_sub(2),
        received_at_ms,
        claimed_active,
        sample,
    }
}

fn bootstrap_ready_pair(arbiter: &mut RedundancyFailoverArbiter) {
    let beats = [100_u64, 150, 200, 250];
    for (idx, ts) in beats.iter().enumerate() {
        let seq = (idx as u64) + 1;
        let p_res = arbiter.ingest_heartbeat(make_packet(
            NodeRole::Primary,
            1,
            seq,
            *ts,
            true,
            healthy_sample(),
        ));
        assert!(p_res.is_ok());
        let s_res = arbiter.ingest_heartbeat(make_packet(
            NodeRole::Standby,
            1,
            seq,
            *ts,
            false,
            healthy_sample(),
        ));
        assert!(s_res.is_ok());
    }
}

#[test]
fn health_score_grades_and_validation() {
    let cfg = HealthScoreConfig::default();
    let opt = evaluate_node_health(&healthy_sample(), &cfg);
    match opt {
        Ok(report) => {
            assert_eq!(report.grade, HealthGrade::Optimal);
            assert!(report.score_permille >= cfg.optimal_threshold);
        }
        Err(err) => assert!(false, "预期健康评分成功，实际失败：{err}"),
    }

    let deg = evaluate_node_health(&degraded_sample(), &cfg);
    match deg {
        Ok(report) => {
            assert!(report.score_permille <= cfg.failover_trigger_score);
            assert!(report.grade == HealthGrade::Critical || report.grade == HealthGrade::Offline);
        }
        Err(err) => assert!(false, "预期降级评分成功，实际失败：{err}"),
    }

    let mut invalid = healthy_sample();
    invalid.cpu_load_permille = 1001;
    let err_res = evaluate_node_health(&invalid, &cfg);
    assert!(matches!(err_res, Err(FailoverError::InvalidSample(_))));
    if let Err(err) = err_res {
        assert!(err.to_string().contains("处理器负载千分比"));
    }
}

#[test]
fn heartbeat_jitter_tolerance_avoids_false_failover() {
    let cfg = FailoverSpecConfig::default();
    let mut arbiter = match RedundancyFailoverArbiter::new(cfg, NodeRole::Primary, 1, 0) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "初始化仲裁器失败：{err}");
            return;
        }
    };
    bootstrap_ready_pair(&mut arbiter);

    let jitter_beat = arbiter.ingest_heartbeat(make_packet(
        NodeRole::Primary,
        1,
        5,
        420,
        true,
        healthy_sample(),
    ));
    assert!(jitter_beat.is_ok());

    let decision = arbiter.advance_and_arbitrate(420);
    assert!(matches!(
        decision,
        Ok(ArbitrationDecision::HoldCurrent {
            active_role: NodeRole::Primary,
            epoch: 1
        })
    ));

    let counts = arbiter.audit_event_counts();
    assert_eq!(
        counts.get(&AuditEventKind::HeartbeatJitterWarning),
        Some(&1)
    );
}

#[test]
fn primary_timeout_triggers_mute_guard_failover_and_epoch_increment() {
    let cfg = FailoverSpecConfig::default();
    let mut arbiter = match RedundancyFailoverArbiter::new(cfg, NodeRole::Primary, 1, 0) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "初始化仲裁器失败：{err}");
            return;
        }
    };
    bootstrap_ready_pair(&mut arbiter);

    let standby_keepalive = [300_u64, 350, 400, 450, 500, 550];
    for (idx, ts) in standby_keepalive.iter().enumerate() {
        let res = arbiter.ingest_heartbeat(make_packet(
            NodeRole::Standby,
            1,
            5 + (idx as u64),
            *ts,
            false,
            healthy_sample(),
        ));
        assert!(res.is_ok());
    }

    let decision = arbiter.advance_and_arbitrate(555);
    assert!(matches!(
        decision,
        Ok(ArbitrationDecision::SwitchoverStarted {
            from_role: NodeRole::Primary,
            target_role: NodeRole::Standby,
            target_epoch: 2,
            trigger: SwitchoverTrigger::PrimaryHeartbeatTimeout
        })
    ));
    assert!(arbiter.is_in_mute_guard());
    assert_eq!(arbiter.output_gain_permille(555), 1000);
    assert_eq!(arbiter.output_gain_permille(562), 533);

    let hold_decision = arbiter.advance_and_arbitrate(575);
    assert!(matches!(
        hold_decision,
        Ok(ArbitrationDecision::SwitchoverInProgress {
            output_gain_permille: 0,
            ..
        })
    ));
    assert_eq!(arbiter.active_role(), NodeRole::Standby);
    assert_eq!(arbiter.current_epoch(), 2);
    assert!(arbiter.fenced_nodes().contains(&NodeRole::Primary));

    let fade_in = arbiter.advance_and_arbitrate(597);
    assert!(matches!(
        fade_in,
        Ok(ArbitrationDecision::SwitchoverInProgress { .. })
    ));
    assert!(arbiter.output_gain_permille(597) > 0 && arbiter.output_gain_permille(597) < 1000);

    let done = arbiter.advance_and_arbitrate(610);
    assert!(matches!(
        done,
        Ok(ArbitrationDecision::HoldCurrent {
            active_role: NodeRole::Standby,
            epoch: 2
        })
    ));
    assert!(!arbiter.is_in_mute_guard());
    assert_eq!(arbiter.output_gain_permille(610), 1000);
}

#[test]
fn stale_epoch_and_split_brain_are_fenced() {
    let cfg = FailoverSpecConfig::default();
    let mut arbiter = match RedundancyFailoverArbiter::new(cfg, NodeRole::Standby, 3, 100) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "初始化仲裁器失败：{err}");
            return;
        }
    };

    let stale = arbiter.ingest_heartbeat(make_packet(
        NodeRole::Primary,
        2,
        1,
        150,
        true,
        healthy_sample(),
    ));
    assert!(matches!(
        stale,
        Err(FailoverError::StaleEpoch {
            sender: NodeRole::Primary,
            packet_epoch: 2,
            current_epoch: 3
        })
    ));
    assert!(arbiter.fenced_nodes().contains(&NodeRole::Primary));

    let split_brain = arbiter.ingest_heartbeat(make_packet(
        NodeRole::Primary,
        3,
        2,
        200,
        true,
        healthy_sample(),
    ));
    assert!(matches!(
        split_brain,
        Err(FailoverError::SplitBrainConflict {
            sender: NodeRole::Primary,
            active_role: NodeRole::Standby,
            epoch: 3
        })
    ));

    let counts = arbiter.audit_event_counts();
    assert_eq!(counts.get(&AuditEventKind::SplitBrainFenced), Some(&2));
}

#[test]
fn manual_lock_blocks_auto_failover_and_allows_explicit_override() {
    let cfg = FailoverSpecConfig::default();
    let mut arbiter = match RedundancyFailoverArbiter::new(cfg, NodeRole::Primary, 1, 0) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "初始化仲裁器失败：{err}");
            return;
        }
    };
    bootstrap_ready_pair(&mut arbiter);

    let lock_res = arbiter.lock_master(NodeRole::Primary, "调音师甲", "主唱独奏期间锁定主控", 260);
    assert!(lock_res.is_ok());

    let deg_res = arbiter.ingest_heartbeat(make_packet(
        NodeRole::Primary,
        1,
        5,
        300,
        true,
        degraded_sample(),
    ));
    assert!(deg_res.is_ok());
    let s_res = arbiter.ingest_heartbeat(make_packet(
        NodeRole::Standby,
        1,
        5,
        300,
        false,
        healthy_sample(),
    ));
    assert!(s_res.is_ok());

    let blocked = arbiter.advance_and_arbitrate(305);
    assert!(matches!(
        blocked,
        Ok(ArbitrationDecision::BlockedByManualLock {
            locked_role: NodeRole::Primary,
            trigger: SwitchoverTrigger::PrimaryHealthDegraded
        })
    ));

    let denied =
        arbiter.manual_force_switch(NodeRole::Standby, "调音师乙", "尝试无覆盖切机", false, 310);
    assert!(matches!(
        denied,
        Err(FailoverError::ManualLockActive { .. })
    ));

    let forced =
        arbiter.manual_force_switch(NodeRole::Standby, "调音师乙", "确认切至热备节点", true, 315);
    assert!(matches!(
        forced,
        Ok(ArbitrationDecision::SwitchoverStarted {
            from_role: NodeRole::Primary,
            target_role: NodeRole::Standby,
            target_epoch: 2,
            trigger: SwitchoverTrigger::ManualOperatorCommand
        })
    ));
    assert!(matches!(arbiter.manual_lock(), ManualLockState::Unlocked));
}

#[test]
fn cooldown_prevents_flapping_and_audit_filters_by_epoch() {
    let mut cfg = FailoverSpecConfig::default();
    cfg.mute_guard.switch_cooldown_ms = 5000;
    cfg.max_audit_entries = 128;

    let mut arbiter = match RedundancyFailoverArbiter::new(cfg, NodeRole::Primary, 1, 0) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "初始化仲裁器失败：{err}");
            return;
        }
    };
    bootstrap_ready_pair(&mut arbiter);

    let first_switch = arbiter.manual_force_switch(
        NodeRole::Standby,
        "现场总控",
        "演前链路切换演练",
        false,
        260,
    );
    assert!(first_switch.is_ok());

    let done = arbiter.advance_and_arbitrate(320);
    assert!(matches!(
        done,
        Ok(ArbitrationDecision::HoldCurrent {
            active_role: NodeRole::Standby,
            epoch: 2
        })
    ));

    let recovery_ts = [350_u64, 400, 450, 500];
    for (idx, ts) in recovery_ts.iter().enumerate() {
        let seq = 5 + (idx as u64);
        let p = arbiter.ingest_heartbeat(make_packet(
            NodeRole::Primary,
            2,
            seq,
            *ts,
            false,
            healthy_sample(),
        ));
        assert!(p.is_ok());
        let s = arbiter.ingest_heartbeat(make_packet(
            NodeRole::Standby,
            2,
            seq,
            *ts,
            true,
            degraded_sample(),
        ));
        assert!(s.is_ok());
    }

    let cooled = arbiter.advance_and_arbitrate(510);
    assert!(matches!(
        cooled,
        Ok(ArbitrationDecision::BlockedByCooldown {
            trigger: SwitchoverTrigger::PrimaryHealthDegraded,
            ..
        })
    ));

    let epoch2_logs = arbiter.audit_logs_by_epoch(2);
    assert!(!epoch2_logs.is_empty());
    assert!(epoch2_logs.iter().all(|entry| entry.epoch == 2));
}

#[test]
fn invalid_configs_and_unlock_errors_return_chinese_messages() {
    let mut cfg = FailoverSpecConfig::default();
    cfg.mute_guard.mute_hold_ms = 0;
    let err = RedundancyFailoverArbiter::new(cfg, NodeRole::Primary, 1, 0);
    assert!(matches!(err, Err(FailoverError::InvalidConfig(_))));
    if let Err(e) = err {
        assert!(e.to_string().contains("静音保护保持窗口"));
    }

    let mut arbiter = match RedundancyFailoverArbiter::new(
        FailoverSpecConfig::default(),
        NodeRole::Primary,
        1,
        100,
    ) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "初始化仲裁器失败：{err}");
            return;
        }
    };
    let unlock_err = arbiter.unlock_master("调音师甲", 110);
    assert!(matches!(unlock_err, Err(FailoverError::NotLocked)));
    if let Err(e) = unlock_err {
        assert!(e.to_string().contains("人工锁定"));
    }

    let regress_err = arbiter.advance_and_arbitrate(50);
    assert!(matches!(
        regress_err,
        Err(FailoverError::TimestampRegression { .. })
    ));
}

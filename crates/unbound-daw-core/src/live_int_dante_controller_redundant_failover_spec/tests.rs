use super::*;

fn default_controller() -> DanteRedundantFailoverController {
    match DanteRedundantFailoverController::new(
        LinkHealthPolicy::default(),
        FailoverPolicy::default(),
        HoldoverPolicy::default(),
    ) {
        Ok(ctrl) => ctrl,
        Err(err) => {
            assert!(false, "初始化控制器失败：{}", err);
            loop {}
        }
    }
}

fn healthy_sample(ts: u64) -> LinkTelemetrySample {
    LinkTelemetrySample {
        timestamp_ms: ts,
        link_up: true,
        packet_loss_ppm: 50,
        jitter_us: 80,
        latency_us: 350,
        crc_errors: 0,
        multicast_drop_count: 0,
        ptp_offset_ns: 120,
    }
}

fn critical_sample(ts: u64) -> LinkTelemetrySample {
    LinkTelemetrySample {
        timestamp_ms: ts,
        link_up: true,
        packet_loss_ppm: 12_000,
        jitter_us: 1_500,
        latency_us: 6_500,
        crc_errors: 6,
        multicast_drop_count: 15,
        ptp_offset_ns: 18_000,
    }
}

fn offline_sample(ts: u64) -> LinkTelemetrySample {
    LinkTelemetrySample {
        timestamp_ms: ts,
        link_up: false,
        packet_loss_ppm: 1_000_000,
        jitter_us: 0,
        latency_us: 0,
        crc_errors: 0,
        multicast_drop_count: 0,
        ptp_offset_ns: 0,
    }
}

fn clock_node(
    id: &str,
    priority1: u8,
    priority2: u8,
    preferred: bool,
    stable_uptime_ms: u64,
    last_sync_ms: u64,
) -> ClockNodeState {
    ClockNodeState {
        node_id: id.to_string(),
        label: id.to_string(),
        priority1,
        priority2,
        clock_class: 6,
        clock_accuracy_ns: 100,
        preferred_leader: preferred,
        link_available: true,
        synced: true,
        offset_ns: 50,
        last_sync_ms,
        stable_uptime_ms,
    }
}

#[test]
fn policy_validation_rejects_invalid_thresholds() {
    let mut bad_health = LinkHealthPolicy::default();
    bad_health.warn_loss_ppm = 9_000;
    bad_health.critical_loss_ppm = 5_000;
    assert!(
        DanteRedundantFailoverController::new(
            bad_health,
            FailoverPolicy::default(),
            HoldoverPolicy::default(),
        )
        .is_err()
    );

    let mut bad_failover = FailoverPolicy::default();
    bad_failover.bad_samples_to_switch = 0;
    assert!(
        DanteRedundantFailoverController::new(
            LinkHealthPolicy::default(),
            bad_failover,
            HoldoverPolicy::default(),
        )
        .is_err()
    );

    let mut bad_holdover = HoldoverPolicy::default();
    bad_holdover.warning_holdover_ms = 60_000;
    bad_holdover.max_holdover_ms = 30_000;
    assert!(
        DanteRedundantFailoverController::new(
            LinkHealthPolicy::default(),
            FailoverPolicy::default(),
            bad_holdover,
        )
        .is_err()
    );
}

#[test]
fn link_health_scoring_and_hysteresis() {
    let mut ctrl = default_controller();
    let r1 = ctrl.ingest_link_sample(DanteLinkNetwork::Primary, healthy_sample(100));
    assert!(r1.is_ok());
    if let Ok(report) = r1 {
        assert_eq!(report.grade, LinkHealthGrade::Healthy);
        assert_eq!(report.score, 100);
        assert_eq!(report.consecutive_good, 1);
    }

    let r2 = ctrl.ingest_link_sample(DanteLinkNetwork::Primary, critical_sample(200));
    assert!(r2.is_ok());
    if let Ok(report) = r2 {
        assert_eq!(report.grade, LinkHealthGrade::Critical);
        assert_eq!(
            report.primary_reason,
            Some(FailoverReason::PacketLossCritical)
        );
        assert_eq!(report.consecutive_bad, 1);
    }

    let r3 = ctrl.ingest_link_sample(DanteLinkNetwork::Primary, healthy_sample(150));
    assert!(matches!(
        r3,
        Err(DanteFailoverError::TimestampRegression { .. })
    ));
}

#[test]
fn seamless_failover_and_auto_revert_flow() {
    let mut ctrl = default_controller();
    assert!(
        ctrl.register_flow(
            "foh-main",
            "主扩总线",
            FlowRedundancyMode::DualRedundant,
            DanteLinkNetwork::Primary,
            true,
        )
        .is_ok()
    );
    assert!(
        ctrl.ingest_link_sample(DanteLinkNetwork::Primary, healthy_sample(100))
            .is_ok()
    );
    assert!(
        ctrl.ingest_link_sample(DanteLinkNetwork::Secondary, healthy_sample(100))
            .is_ok()
    );

    let stay = ctrl.evaluate_flow_failover("foh-main", 100);
    assert_eq!(stay, Ok(FailoverDecision::Stay));
    assert!(ctrl.healthy_flow_ids().contains("foh-main"));

    assert!(
        ctrl.ingest_link_sample(DanteLinkNetwork::Primary, critical_sample(200))
            .is_ok()
    );
    assert_eq!(
        ctrl.evaluate_flow_failover("foh-main", 200),
        Ok(FailoverDecision::Stay)
    );

    assert!(
        ctrl.ingest_link_sample(DanteLinkNetwork::Primary, critical_sample(300))
            .is_ok()
    );
    let switched = ctrl.evaluate_flow_failover("foh-main", 300);
    assert_eq!(
        switched,
        Ok(FailoverDecision::Switch {
            from: DanteLinkNetwork::Primary,
            to: DanteLinkNetwork::Secondary,
            seamless: true,
            reason: FailoverReason::PacketLossCritical,
        })
    );
    if let Some(flow) = ctrl.flow_state("foh-main") {
        assert_eq!(flow.active_link, DanteLinkNetwork::Secondary);
        assert_eq!(flow.switch_count, 1);
        assert!(!flow.degraded_single_path);
    }

    for i in 0..14u64 {
        assert!(
            ctrl.ingest_link_sample(DanteLinkNetwork::Primary, healthy_sample(400 + i * 50))
                .is_ok()
        );
    }
    let blocked_cd = ctrl.evaluate_flow_failover("foh-main", 1_500);
    assert!(matches!(
        blocked_cd,
        Ok(FailoverDecision::BlockedByCooldown { .. })
    ));

    let reverted = ctrl.evaluate_flow_failover("foh-main", 3_000);
    assert_eq!(
        reverted,
        Ok(FailoverDecision::Switch {
            from: DanteLinkNetwork::Secondary,
            to: DanteLinkNetwork::Primary,
            seamless: true,
            reason: FailoverReason::RecoveredAutoRevert,
        })
    );
    assert_eq!(ctrl.failover_history().len(), 2);
}

#[test]
fn show_lock_blocks_auto_revert_and_respects_freeze_policy() {
    let mut ctrl = default_controller();
    assert!(
        ctrl.register_flow(
            "stage-left",
            "舞台左声道",
            FlowRedundancyMode::DualRedundant,
            DanteLinkNetwork::Primary,
            true,
        )
        .is_ok()
    );
    assert!(
        ctrl.ingest_link_sample(DanteLinkNetwork::Secondary, healthy_sample(100))
            .is_ok()
    );
    assert!(
        ctrl.ingest_link_sample(DanteLinkNetwork::Primary, offline_sample(200))
            .is_ok()
    );
    assert!(
        ctrl.ingest_link_sample(DanteLinkNetwork::Primary, offline_sample(300))
            .is_ok()
    );
    assert!(matches!(
        ctrl.evaluate_flow_failover("stage-left", 300),
        Ok(FailoverDecision::Switch {
            to: DanteLinkNetwork::Secondary,
            ..
        })
    ));

    assert!(
        ctrl.lock_show(
            ShowLockMode::PreventAutoRevert,
            500,
            "调音师甲",
            "正式演出期间禁止自动回切",
            Some(DanteLinkNetwork::Secondary),
        )
        .is_ok()
    );

    for i in 0..10u64 {
        assert!(
            ctrl.ingest_link_sample(DanteLinkNetwork::Primary, healthy_sample(1_000 + i * 300))
                .is_ok()
        );
    }
    let blocked = ctrl.evaluate_flow_failover("stage-left", 5_000);
    assert_eq!(
        blocked,
        Ok(FailoverDecision::BlockedByShowLock {
            current: DanteLinkNetwork::Secondary,
            requested: DanteLinkNetwork::Primary,
            mode: ShowLockMode::PreventAutoRevert,
        })
    );

    let denied_manual = ctrl.manual_switch_flow(
        "stage-left",
        DanteLinkNetwork::Primary,
        5_200,
        "调音师甲",
        "尝试无覆盖手动回切",
        false,
    );
    assert!(matches!(
        denied_manual,
        Err(DanteFailoverError::ShowLockActive { .. })
    ));

    let allowed_manual = ctrl.manual_switch_flow(
        "stage-left",
        DanteLinkNetwork::Primary,
        5_300,
        "调音师甲",
        "中场休息确认主网稳定后回切",
        true,
    );
    assert!(matches!(
        allowed_manual,
        Ok(FailoverDecision::Switch {
            from: DanteLinkNetwork::Secondary,
            to: DanteLinkNetwork::Primary,
            reason: FailoverReason::ManualOperatorSwitch,
            ..
        })
    ));
    assert_eq!(ctrl.show_lock_state().override_count, 1);

    assert!(
        ctrl.lock_show(
            ShowLockMode::FreezeTopology,
            6_000,
            "调音师甲",
            "压轴曲目冻结拓扑",
            Some(DanteLinkNetwork::Primary),
        )
        .is_ok()
    );
    assert!(
        ctrl.ingest_link_sample(DanteLinkNetwork::Primary, offline_sample(6_200))
            .is_ok()
    );
    assert!(
        ctrl.ingest_link_sample(DanteLinkNetwork::Primary, offline_sample(6_300))
            .is_ok()
    );
    let bypass = ctrl.evaluate_flow_failover("stage-left", 6_300);
    assert_eq!(
        bypass,
        Ok(FailoverDecision::Switch {
            from: DanteLinkNetwork::Primary,
            to: DanteLinkNetwork::Secondary,
            seamless: true,
            reason: FailoverReason::EmergencyShowLockBypass,
        })
    );
    assert!(
        ctrl.unlock_show(7_000, "调音师甲", "演出结束解除锁定")
            .is_ok()
    );
}

#[test]
fn clock_holdover_and_deterministic_reelection() {
    let mut ctrl = default_controller();
    assert!(
        ctrl.register_clock_node(clock_node("clk-pref", 10, 10, true, 20_000, 1_000))
            .is_ok()
    );
    assert!(
        ctrl.register_clock_node(clock_node("clk-b", 20, 10, false, 20_000, 1_000))
            .is_ok()
    );
    assert!(
        ctrl.register_clock_node(clock_node("clk-c", 20, 20, false, 20_000, 1_000))
            .is_ok()
    );

    let initial = ctrl.evaluate_clock_arbitration(1_000);
    assert!(initial.is_ok());
    if let Ok(res) = initial {
        assert_eq!(res.selected_leader_id.as_deref(), Some("clk-pref"));
        assert_eq!(res.role, ClockRole::PreferredLeader);
        assert!(res.used_preferred_leader);
    }

    assert!(
        ctrl.update_clock_node("clk-pref", false, false, 0, 1_000, 0)
            .is_ok()
    );
    assert!(
        ctrl.update_clock_node("clk-b", false, false, 0, 1_000, 0)
            .is_ok()
    );
    assert!(
        ctrl.update_clock_node("clk-c", false, false, 0, 1_000, 0)
            .is_ok()
    );

    let holdover_start = ctrl.evaluate_clock_arbitration(2_000);
    assert!(holdover_start.is_ok());
    if let Ok(res) = holdover_start {
        assert_eq!(res.role, ClockRole::Holdover);
        assert!(res.holdover.active);
        assert!(!res.holdover.expired);
        assert_eq!(res.selected_leader_id, None);
    }

    let holdover_warn = ctrl.evaluate_clock_arbitration(15_000);
    assert!(holdover_warn.is_ok());
    if let Ok(res) = holdover_warn {
        assert_eq!(res.role, ClockRole::Holdover);
        assert!(res.holdover.warning_reached);
        assert!(!res.holdover.expired);
        assert!(res.holdover.estimated_drift_ns > 0);
    }

    assert!(
        ctrl.update_clock_node("clk-b", true, true, 40, 16_000, 10_000)
            .is_ok()
    );
    assert!(
        ctrl.update_clock_node("clk-c", true, true, 40, 16_000, 10_000)
            .is_ok()
    );
    let elected_b = ctrl.evaluate_clock_arbitration(16_000);
    assert!(elected_b.is_ok());
    if let Ok(res) = elected_b {
        assert_eq!(res.selected_leader_id.as_deref(), Some("clk-b"));
        assert_eq!(res.role, ClockRole::Leader);
        assert!(!res.holdover.active);
        assert!(!ctrl.holdover_status().active);
    }
    assert!(
        ctrl.update_clock_node("clk-b", true, true, 40, 18_000, 12_000)
            .is_ok()
    );

    assert!(
        ctrl.update_clock_node("clk-pref", true, true, 20, 18_000, 1_000)
            .is_ok()
    );
    let not_yet_reclaimed = ctrl.evaluate_clock_arbitration(18_000);
    if let Ok(res) = not_yet_reclaimed {
        assert_eq!(res.selected_leader_id.as_deref(), Some("clk-b"));
    }
    assert!(
        ctrl.update_clock_node("clk-b", true, true, 40, 20_000, 14_000)
            .is_ok()
    );

    assert!(
        ctrl.update_clock_node("clk-pref", true, true, 20, 20_000, 6_000)
            .is_ok()
    );
    let reclaimed = ctrl.evaluate_clock_arbitration(20_000);
    if let Ok(res) = reclaimed {
        assert_eq!(res.selected_leader_id.as_deref(), Some("clk-pref"));
        assert_eq!(res.role, ClockRole::PreferredLeader);
        assert!(res.used_preferred_leader);
    }
    assert_eq!(ctrl.active_leader_id(), Some("clk-pref"));
    assert_eq!(ctrl.clock_role(), ClockRole::PreferredLeader);
}

#[test]
fn single_path_mode_and_standby_offline_handling() {
    let mut ctrl = default_controller();
    assert!(
        ctrl.register_flow(
            "talkback",
            "对讲单路",
            FlowRedundancyMode::PrimaryOnly,
            DanteLinkNetwork::Primary,
            false,
        )
        .is_ok()
    );
    assert!(
        ctrl.ingest_link_sample(DanteLinkNetwork::Primary, offline_sample(100))
            .is_ok()
    );
    assert_eq!(
        ctrl.evaluate_flow_failover("talkback", 100),
        Ok(FailoverDecision::DegradeSinglePath {
            active: DanteLinkNetwork::Primary,
            reason: FailoverReason::LinkOffline,
        })
    );

    assert!(
        ctrl.register_flow(
            "monitor",
            "返听冗余",
            FlowRedundancyMode::DualRedundant,
            DanteLinkNetwork::Primary,
            true,
        )
        .is_ok()
    );
    assert!(ctrl.set_flow_standby_ready("monitor", false).is_ok());
    assert!(
        ctrl.ingest_link_sample(DanteLinkNetwork::Primary, offline_sample(200))
            .is_ok()
    );
    assert!(
        ctrl.ingest_link_sample(DanteLinkNetwork::Secondary, offline_sample(200))
            .is_ok()
    );
    assert_eq!(
        ctrl.evaluate_flow_failover("monitor", 200),
        Ok(FailoverDecision::BlockedByStandbyUnusable {
            current: DanteLinkNetwork::Primary,
            standby_grade: LinkHealthGrade::Offline,
        })
    );
    assert!(!ctrl.audit_log().is_empty());
}

use super::{
    ActiveBusSource, COMBINED_LIVE_FRAME_PRIMITIVE_BUDGET, CONSOLE_MAX_FRAME_PRIMITIVES,
    COPY_BUS_PRIMARY, COPY_BUS_STANDBY, COPY_STATUS_ALL_NOMINAL, COPY_STATUS_CRITICAL,
    COPY_STATUS_DEGRADED, COPY_STATUS_FALLBACK, CoreAuditEventSnapshot, CoreNodeSnapshot,
    CoreWatchdogSnapshot, DEFAULT_FAILOVER_RAMP_MS, FailoverEventSeverity, FailoverMode,
    FailoverPolicyMode, FailoverReason, LivePerformanceTelemetrySnapshot, MAX_FAILOVER_EVENTS,
    MAX_VISIBLE_EVENTS, MAX_WATCHDOG_NODES, NodeHealthStatus, NodeRole,
    WATCHDOG_MAX_FRAME_PRIMITIVES, WatchdogBridgeError, WatchdogNodeHealth, WatchdogNodeRole,
    derive_stable_node_id, map_active_bus_label_zh, map_failover_mode_to_ui,
    map_failover_reason_label_zh, map_failover_reason_severity, map_node_health_to_ui,
    map_node_role_to_ui, map_role_to_bus_source, map_ui_health_to_core, map_ui_policy_to_core,
    map_ui_role_to_core, project_audit_event_vm, project_node_vm, project_telemetry_overlay,
    project_watchdog_degraded_fallback, project_watchdog_state, sanitize_bounded_f32,
    validate_manual_failover, validate_node_topology,
};

fn sample_node(
    node_id: &str,
    name: &str,
    role: NodeRole,
    health: NodeHealthStatus,
) -> CoreNodeSnapshot {
    CoreNodeSnapshot {
        node_id: node_id.to_string(),
        display_name: name.to_string(),
        role,
        health,
        heartbeat_rtt_ms: 1.5,
        cpu_load_permille: 320,
        sync_lag_ms: 0.4,
        buffer_underruns: 0,
        missed_heartbeats: 0,
        clock_locked: true,
        split_brain_flagged: false,
        uptime_secs: 3600,
        status_detail: "心跳正常".to_string(),
    }
}

fn sample_snapshot(mode: FailoverMode) -> CoreWatchdogSnapshot {
    CoreWatchdogSnapshot {
        cluster_id: "stage-main".to_string(),
        active_node_id: Some("primary-a".to_string()),
        failover_mode: mode,
        auto_armed: true,
        split_brain_fenced: false,
        nodes: vec![
            sample_node(
                "primary-a",
                "主机甲",
                NodeRole::Primary,
                NodeHealthStatus::Healthy,
            ),
            sample_node(
                "standby-b",
                "热备乙",
                NodeRole::HotStandby,
                NodeHealthStatus::Healthy,
            ),
            sample_node(
                "cold-c",
                "冷备丙",
                NodeRole::ColdSpare,
                NodeHealthStatus::Healthy,
            ),
            sample_node(
                "observer-d",
                "仲裁丁",
                NodeRole::Observer,
                NodeHealthStatus::Healthy,
            ),
        ],
        audit_log: Vec::new(),
    }
}

#[test]
fn role_mapping_is_exhaustive_and_round_trips() {
    let roles = [
        (NodeRole::Primary, WatchdogNodeRole::Primary),
        (NodeRole::HotStandby, WatchdogNodeRole::HotStandby),
        (NodeRole::ColdSpare, WatchdogNodeRole::ColdSpare),
        (NodeRole::Observer, WatchdogNodeRole::Monitor),
    ];
    for (core_role, ui_role) in roles {
        assert_eq!(map_node_role_to_ui(core_role), ui_role);
        assert_eq!(map_ui_role_to_core(ui_role), core_role);
        assert!(!ui_role.label_zh().is_empty());
    }
}

#[test]
fn health_mapping_is_exhaustive_and_preserves_isolation_as_offline() {
    assert_eq!(
        map_node_health_to_ui(NodeHealthStatus::Healthy),
        WatchdogNodeHealth::Healthy
    );
    assert_eq!(
        map_node_health_to_ui(NodeHealthStatus::Degraded),
        WatchdogNodeHealth::Degraded
    );
    assert_eq!(
        map_node_health_to_ui(NodeHealthStatus::MissedHeartbeat),
        WatchdogNodeHealth::Unresponsive
    );
    assert_eq!(
        map_node_health_to_ui(NodeHealthStatus::Isolated),
        WatchdogNodeHealth::Offline
    );
    assert_eq!(
        map_node_health_to_ui(NodeHealthStatus::Offline),
        WatchdogNodeHealth::Offline
    );

    assert_eq!(
        map_ui_health_to_core(WatchdogNodeHealth::Healthy),
        NodeHealthStatus::Healthy
    );
    assert_eq!(
        map_ui_health_to_core(WatchdogNodeHealth::Degraded),
        NodeHealthStatus::Degraded
    );
    assert_eq!(
        map_ui_health_to_core(WatchdogNodeHealth::Unresponsive),
        NodeHealthStatus::MissedHeartbeat
    );
    assert_eq!(
        map_ui_health_to_core(WatchdogNodeHealth::Offline),
        NodeHealthStatus::Offline
    );
    assert!(WatchdogNodeHealth::Healthy.is_failover_ready());
    assert!(WatchdogNodeHealth::Degraded.is_failover_ready());
    assert!(!WatchdogNodeHealth::Unresponsive.is_failover_ready());
    assert!(!WatchdogNodeHealth::Offline.is_failover_ready());
}

#[test]
fn policy_mode_mapping_is_exhaustive_and_round_trips() {
    let modes = [
        (FailoverMode::Automatic, FailoverPolicyMode::Automatic),
        (
            FailoverMode::ManualConfirm,
            FailoverPolicyMode::AssistedConfirm,
        ),
        (
            FailoverMode::LockedOnPrimary,
            FailoverPolicyMode::ManualLocked,
        ),
    ];
    for (core_mode, ui_mode) in modes {
        assert_eq!(map_failover_mode_to_ui(core_mode), ui_mode);
        assert_eq!(map_ui_policy_to_core(ui_mode), core_mode);
        assert!(!ui_mode.label_zh().is_empty());
    }
}

#[test]
fn failover_reason_and_bus_mappings_are_localized() {
    assert_eq!(
        map_failover_reason_severity(FailoverReason::ManualSwitch),
        FailoverEventSeverity::Info
    );
    assert_eq!(
        map_failover_reason_severity(FailoverReason::XrunSpike),
        FailoverEventSeverity::Warning
    );
    assert_eq!(
        map_failover_reason_severity(FailoverReason::ClockDriftExceeded),
        FailoverEventSeverity::Warning
    );
    assert_eq!(
        map_failover_reason_severity(FailoverReason::AudioSpecMismatch),
        FailoverEventSeverity::Warning
    );
    assert_eq!(
        map_failover_reason_severity(FailoverReason::HeartbeatTimeout),
        FailoverEventSeverity::Critical
    );
    assert_eq!(
        map_failover_reason_severity(FailoverReason::SplitBrainFenced),
        FailoverEventSeverity::Critical
    );
    assert_eq!(
        map_failover_reason_severity(FailoverReason::PrimaryOffline),
        FailoverEventSeverity::Critical
    );

    for reason in [
        FailoverReason::HeartbeatTimeout,
        FailoverReason::XrunSpike,
        FailoverReason::ClockDriftExceeded,
        FailoverReason::SplitBrainFenced,
        FailoverReason::ManualSwitch,
        FailoverReason::AudioSpecMismatch,
        FailoverReason::PrimaryOffline,
    ] {
        assert!(!map_failover_reason_label_zh(reason).is_empty());
    }

    assert_eq!(
        map_active_bus_label_zh(ActiveBusSource::PrimaryBus),
        COPY_BUS_PRIMARY
    );
    assert_eq!(
        map_active_bus_label_zh(ActiveBusSource::StandbyBus),
        COPY_BUS_STANDBY
    );
    assert_eq!(
        map_role_to_bus_source(NodeRole::Primary),
        Some(ActiveBusSource::PrimaryBus)
    );
    assert_eq!(
        map_role_to_bus_source(NodeRole::HotStandby),
        Some(ActiveBusSource::StandbyBus)
    );
    assert_eq!(
        map_role_to_bus_source(NodeRole::ColdSpare),
        Some(ActiveBusSource::StandbyBus)
    );
    assert_eq!(map_role_to_bus_source(NodeRole::Observer), None);
}

#[test]
fn project_node_vm_sanitizes_and_degrades_split_brain_node() {
    let mut node = sample_node(
        "standby-b",
        "   ",
        NodeRole::HotStandby,
        NodeHealthStatus::Healthy,
    );
    node.heartbeat_rtt_ms = f32::NAN;
    node.cpu_load_permille = 1500;
    node.sync_lag_ms = 999.0;
    node.split_brain_flagged = true;

    let vm = project_node_vm(&node);
    assert_eq!(vm.label, "standby-b");
    assert_eq!(vm.role, WatchdogNodeRole::HotStandby);
    assert_eq!(vm.health, WatchdogNodeHealth::Offline);
    assert_eq!(vm.heartbeat_rtt_ms, 0.0);
    assert_eq!(vm.cpu_load_pct, 100.0);
    assert_eq!(vm.sync_lag_ms, 250.0);
    assert!(!vm.clock_locked);
    assert_eq!(vm.node_id, derive_stable_node_id("standby-b"));
    assert_ne!(vm.node_id, 0);
}

#[test]
fn telemetry_overlay_detects_non_finite_and_peak_delta_anomalies() {
    let nominal = LivePerformanceTelemetrySnapshot {
        effective_latency_samples: 128,
        bypassed_insert_count: 2,
        active_bus: ActiveBusSource::PrimaryBus,
        crossfade_progress: 0.5,
        sanitized_non_finite_count: 0,
        peak_delta_on_switch: 0.02,
    };
    let ok_vm = project_telemetry_overlay(&nominal);
    assert!(!ok_vm.telemetry_degraded);
    assert!((ok_vm.crossfade_progress_pct - 50.0).abs() <= 1.0e-4);
    assert_eq!(ok_vm.active_bus_label_zh, COPY_BUS_PRIMARY);

    let degraded = LivePerformanceTelemetrySnapshot {
        effective_latency_samples: 256,
        bypassed_insert_count: 4,
        active_bus: ActiveBusSource::StandbyBus,
        crossfade_progress: f32::INFINITY,
        sanitized_non_finite_count: 3,
        peak_delta_on_switch: 0.12,
    };
    let bad_vm = project_telemetry_overlay(&degraded);
    assert!(bad_vm.telemetry_degraded);
    assert_eq!(bad_vm.crossfade_progress_pct, 0.0);
    assert_eq!(bad_vm.active_bus_label_zh, COPY_BUS_STANDBY);
    assert!(bad_vm.summary_zh.contains("遥测降级"));
}

#[test]
fn project_watchdog_state_handles_nominal_degraded_and_critical_states() {
    let mut snapshot = sample_snapshot(FailoverMode::Automatic);
    for seq in 1..=(MAX_FAILOVER_EVENTS as u64 + 4) {
        snapshot.audit_log.push(CoreAuditEventSnapshot {
            seq,
            timestamp_ms: 1000 + seq * 100,
            from_node: "primary-a".to_string(),
            to_node: "standby-b".to_string(),
            reason: FailoverReason::ManualSwitch,
            switch_budget_ms: 8,
        });
    }
    let nominal_tel = LivePerformanceTelemetrySnapshot::default();
    let proj = project_watchdog_state(&snapshot, &nominal_tel);
    assert_eq!(proj.overall_status_zh, COPY_STATUS_ALL_NOMINAL);
    assert!(proj.auto_armed);
    assert_eq!(proj.nodes.len(), MAX_WATCHDOG_NODES);
    assert_eq!(proj.failover_events.len(), MAX_VISIBLE_EVENTS);
    assert_eq!(proj.failover_events[0].seq, MAX_FAILOVER_EVENTS as u64 + 4);
    assert!(proj.degraded_reason_zh.is_none());

    let mut degraded_tel = nominal_tel;
    degraded_tel.sanitized_non_finite_count = 1;
    let degraded_proj = project_watchdog_state(&snapshot, &degraded_tel);
    assert_eq!(degraded_proj.overall_status_zh, COPY_STATUS_DEGRADED);
    assert!(degraded_proj.degraded_reason_zh.is_some());

    snapshot.split_brain_fenced = true;
    let critical_proj = project_watchdog_state(&snapshot, &nominal_tel);
    assert_eq!(critical_proj.overall_status_zh, COPY_STATUS_CRITICAL);
    assert!(!critical_proj.auto_armed);
}

#[test]
fn empty_topology_and_fallback_projection_use_safe_defaults() {
    let mut empty = sample_snapshot(FailoverMode::Automatic);
    empty.nodes.clear();
    let proj = project_watchdog_state(&empty, &LivePerformanceTelemetrySnapshot::default());
    assert_eq!(proj.overall_status_zh, COPY_STATUS_FALLBACK);
    assert_eq!(proj.policy, FailoverPolicyMode::ManualLocked);
    assert!(!proj.auto_armed);
    assert!(proj.telemetry.telemetry_degraded);
    assert!(proj.degraded_reason_zh.is_some());

    let explicit = project_watchdog_degraded_fallback("");
    assert_eq!(explicit.overall_status_zh, COPY_STATUS_FALLBACK);
    assert!(explicit.degraded_reason_zh.is_some());
}

#[test]
fn manual_failover_validation_enforces_mode_and_health_guards() {
    let auto_snap = sample_snapshot(FailoverMode::Automatic);
    assert_eq!(
        validate_manual_failover(&auto_snap, "standby-b"),
        Ok(ActiveBusSource::StandbyBus)
    );
    assert_eq!(
        validate_manual_failover(&auto_snap, "observer-d"),
        Err(WatchdogBridgeError::ObserverCannotPromote {
            node_id: "observer-d".to_string(),
        })
    );
    assert_eq!(
        validate_manual_failover(&auto_snap, "missing"),
        Err(WatchdogBridgeError::TargetNodeMissing {
            node_id: "missing".to_string(),
        })
    );

    let mut offline_snap = sample_snapshot(FailoverMode::Automatic);
    offline_snap.nodes[1].health = NodeHealthStatus::Offline;
    assert_eq!(
        validate_manual_failover(&offline_snap, "standby-b"),
        Err(WatchdogBridgeError::OfflineStandbyBlocksFailover {
            node_id: "standby-b".to_string(),
        })
    );

    let mut split_snap = sample_snapshot(FailoverMode::Automatic);
    split_snap.nodes[1].split_brain_flagged = true;
    assert_eq!(
        validate_manual_failover(&split_snap, "standby-b"),
        Err(WatchdogBridgeError::SplitBrainBlocksFailover {
            node_id: "standby-b".to_string(),
        })
    );

    let manual_snap = sample_snapshot(FailoverMode::ManualConfirm);
    let err = validate_manual_failover(&manual_snap, "standby-b");
    assert_eq!(
        err,
        Err(WatchdogBridgeError::ManualConfirmRequired {
            from_node: "primary-a".to_string(),
            target_node: "standby-b".to_string(),
        })
    );
    if let Err(display_err) = err {
        assert!(display_err.to_string().contains("人工确认"));
    }

    let locked_snap = sample_snapshot(FailoverMode::LockedOnPrimary);
    assert_eq!(
        validate_manual_failover(&locked_snap, "standby-b"),
        Err(WatchdogBridgeError::PrimaryLocked {
            target_node: "standby-b".to_string(),
        })
    );
}

#[test]
fn topology_validation_and_budgets_match_rfc_contract() {
    let mut nodes = vec![sample_node(
        "primary-a",
        "主机甲",
        NodeRole::Primary,
        NodeHealthStatus::Healthy,
    )];
    assert_eq!(validate_node_topology(&nodes), Ok(()));
    nodes.push(sample_node(
        "  ",
        "空标识",
        NodeRole::HotStandby,
        NodeHealthStatus::Healthy,
    ));
    assert_eq!(
        validate_node_topology(&nodes),
        Err(WatchdogBridgeError::EmptyNodeId)
    );

    let too_many: Vec<CoreNodeSnapshot> = (0..=MAX_WATCHDOG_NODES)
        .map(|idx| {
            sample_node(
                &format!("n-{idx}"),
                "节点",
                NodeRole::ColdSpare,
                NodeHealthStatus::Healthy,
            )
        })
        .collect();
    assert_eq!(
        validate_node_topology(&too_many),
        Err(WatchdogBridgeError::NodeLimitExceeded {
            actual: MAX_WATCHDOG_NODES + 1,
            max: MAX_WATCHDOG_NODES,
        })
    );

    assert!(
        CONSOLE_MAX_FRAME_PRIMITIVES + WATCHDOG_MAX_FRAME_PRIMITIVES
            <= COMBINED_LIVE_FRAME_PRIMITIVE_BUDGET
    );
    assert!((DEFAULT_FAILOVER_RAMP_MS - 8.0).abs() <= 1.0e-5);
    assert_eq!(sanitize_bounded_f32(-5.0, 10.0), 0.0);
    assert_eq!(sanitize_bounded_f32(f32::NEG_INFINITY, 10.0), 0.0);
    assert_eq!(sanitize_bounded_f32(20.0, 10.0), 10.0);

    let event = project_audit_event_vm(&CoreAuditEventSnapshot {
        seq: 7,
        timestamp_ms: 2000,
        from_node: "primary-a".to_string(),
        to_node: "standby-b".to_string(),
        reason: FailoverReason::SplitBrainFenced,
        switch_budget_ms: 8,
    });
    assert_eq!(event.severity, FailoverEventSeverity::Critical);
    assert_eq!(event.summary, "裂脑防护隔离");
    assert_eq!(event.timestamp_label, "序号 7");
}

#[test]
fn source_hygiene_guard_passes_all_red_lines() {
    let sources: [(&str, &str); 2] = [
        ("mod.rs", include_str!("mod.rs")),
        ("tests.rs", include_str!("tests.rs")),
    ];
    let forbidden: [&str; 14] = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("trans", "mute"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "wrap"),
        concat!("ex", "pect("),
        concat!("pa", "nic!"),
        concat!("to", "do!"),
        concat!("unim", "plemented!"),
        concat!("Draw2dColor::", "Rgba"),
    ];
    for (name, content) in sources {
        for token in forbidden {
            assert!(!content.contains(token), "发现禁用标记 {token} 于 {name}");
        }
    }
}

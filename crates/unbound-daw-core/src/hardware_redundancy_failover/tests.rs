use std::collections::BTreeMap;

use crate::hardware_redundancy_failover::{
    FailoverDecision, FailoverMode, FailoverReason, HARDWARE_REDUNDANCY_FAILOVER_EXT_KEY,
    HARDWARE_REDUNDANCY_SCHEMA_VERSION, MAX_AUDIT_LOG_EVENTS, NodeHealthStatus, NodeHeartbeat,
    NodeRole, RedundancyConfig, RedundancyError, RedundancyNodeSpec, RedundancyWatchdog,
    WatchdogPolicy, load_hardware_redundancy, remove_hardware_redundancy, save_hardware_redundancy,
};
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn make_node(
    node_id: &str,
    display_name: &str,
    role: NodeRole,
    sample_rate_hz: u32,
    buffer_frames: u32,
    priority: u8,
) -> RedundancyNodeSpec {
    RedundancyNodeSpec {
        node_id: node_id.to_string(),
        display_name: display_name.to_string(),
        role,
        device_fingerprint: format!("fp-{node_id}"),
        sample_rate_hz,
        buffer_frames,
        priority,
    }
}

fn default_policy(failover_mode: FailoverMode) -> WatchdogPolicy {
    WatchdogPolicy {
        heartbeat_interval_ms: 100,
        missed_threshold: 3,
        xrun_spike_limit: 2,
        max_clock_drift_ppm: 50,
        cooldown_ms: 500,
        failover_mode,
        fencing_enabled: true,
    }
}

fn make_config(failover_mode: FailoverMode) -> RedundancyConfig {
    RedundancyConfig {
        schema_version: HARDWARE_REDUNDANCY_SCHEMA_VERSION,
        cluster_id: "stage-main".to_string(),
        display_name: "主舞台冗余集群".to_string(),
        nodes: vec![
            make_node("primary-a", "主机 A", NodeRole::Primary, 48_000, 128, 100),
            make_node("standby-b", "热备 B", NodeRole::HotStandby, 48_000, 128, 90),
            make_node("cold-c", "冷备 C", NodeRole::ColdSpare, 48_000, 128, 80),
            make_node(
                "observer-d",
                "观察器 D",
                NodeRole::Observer,
                48_000,
                128,
                10,
            ),
        ],
        policy: default_policy(failover_mode),
        extra_metadata: BTreeMap::new(),
    }
}

#[allow(clippy::too_many_arguments)]
fn heartbeat(
    node_id: &str,
    reported_role: NodeRole,
    timestamp_ms: u64,
    sample_rate_hz: u32,
    buffer_frames: u32,
    xrun_count: u16,
    clock_drift_ppm: i32,
    sequence: u64,
) -> NodeHeartbeat {
    NodeHeartbeat {
        node_id: node_id.to_string(),
        reported_role,
        timestamp_ms,
        sample_rate_hz,
        buffer_frames,
        xrun_count,
        clock_drift_ppm,
        cpu_load_permille: 250,
        sequence,
    }
}

#[test]
fn new_selects_highest_priority_primary() -> Result<(), RedundancyError> {
    let watchdog = RedundancyWatchdog::new(make_config(FailoverMode::Automatic))?;
    assert_eq!(watchdog.active_node_id(), Some("primary-a"));
    assert!(!watchdog.is_split_brain_fenced());
    assert!(watchdog.audit_log().is_empty());
    Ok(())
}

#[test]
fn config_validation_rejects_invalid_inputs() {
    let mut bad_schema = make_config(FailoverMode::Automatic);
    bad_schema.schema_version = 99;
    assert_eq!(
        RedundancyWatchdog::new(bad_schema),
        Err(RedundancyError::UnsupportedSchemaVersion(99))
    );

    let mut dup_node = make_config(FailoverMode::Automatic);
    dup_node.nodes.push(make_node(
        "primary-a",
        "重复主节点",
        NodeRole::HotStandby,
        48_000,
        128,
        50,
    ));
    assert_eq!(
        RedundancyWatchdog::new(dup_node),
        Err(RedundancyError::DuplicateNodeId {
            node_id: "primary-a".to_string(),
        })
    );

    let mut zero_interval = make_config(FailoverMode::Automatic);
    zero_interval.policy.heartbeat_interval_ms = 0;
    assert!(matches!(
        RedundancyWatchdog::new(zero_interval),
        Err(RedundancyError::InvalidConfig { .. })
    ));
}

#[test]
fn automatic_failover_on_heartbeat_timeout() -> Result<(), RedundancyError> {
    let mut watchdog = RedundancyWatchdog::new(make_config(FailoverMode::Automatic))?;
    let _ = watchdog.ingest_heartbeat(heartbeat(
        "primary-a",
        NodeRole::Primary,
        1_000,
        48_000,
        128,
        0,
        0,
        1,
    ));
    let _ = watchdog.ingest_heartbeat(heartbeat(
        "standby-b",
        NodeRole::HotStandby,
        1_250,
        48_000,
        128,
        0,
        0,
        1,
    ));

    let early = watchdog.poll_timeouts(1_200);
    assert!(early.is_empty());
    assert_eq!(watchdog.active_node_id(), Some("primary-a"));

    let decisions = watchdog.poll_timeouts(1_300);
    assert_eq!(watchdog.active_node_id(), Some("standby-b"));
    assert_eq!(watchdog.audit_log().len(), 1);
    assert_eq!(watchdog.audit_log()[0].from_node, "primary-a");
    assert_eq!(watchdog.audit_log()[0].to_node, "standby-b");
    assert_eq!(
        watchdog.audit_log()[0].reason,
        FailoverReason::HeartbeatTimeout
    );
    assert!(
        decisions
            .iter()
            .any(|item| matches!(item, FailoverDecision::Promoted { .. }))
    );
    Ok(())
}

#[test]
fn cooldown_prevents_anti_flap_oscillation() -> Result<(), RedundancyError> {
    let mut watchdog = RedundancyWatchdog::new(make_config(FailoverMode::Automatic))?;
    let _ = watchdog.ingest_heartbeat(heartbeat(
        "primary-a",
        NodeRole::Primary,
        1_000,
        48_000,
        128,
        0,
        0,
        1,
    ));
    let _ = watchdog.ingest_heartbeat(heartbeat(
        "standby-b",
        NodeRole::HotStandby,
        1_200,
        48_000,
        128,
        0,
        0,
        1,
    ));
    let _ = watchdog.ingest_heartbeat(heartbeat(
        "cold-c",
        NodeRole::ColdSpare,
        1_200,
        48_000,
        128,
        0,
        0,
        1,
    ));

    let _ = watchdog.poll_timeouts(1_300);
    assert_eq!(watchdog.active_node_id(), Some("standby-b"));

    let suppressed = watchdog.poll_timeouts(1_600);
    assert_eq!(watchdog.active_node_id(), Some("standby-b"));
    assert!(
        suppressed
            .iter()
            .any(|item| matches!(item, FailoverDecision::CooldownSuppressed { .. }))
    );

    let _ = watchdog.ingest_heartbeat(heartbeat(
        "cold-c",
        NodeRole::ColdSpare,
        1_750,
        48_000,
        128,
        0,
        0,
        2,
    ));
    let after_cooldown = watchdog.poll_timeouts(1_800);
    assert_eq!(watchdog.active_node_id(), Some("cold-c"));
    assert!(
        after_cooldown
            .iter()
            .any(|item| matches!(item, FailoverDecision::Promoted { .. }))
    );
    Ok(())
}

#[test]
fn split_brain_fencing_isolates_lower_priority_primary() -> Result<(), RedundancyError> {
    let mut config = make_config(FailoverMode::Automatic);
    config.nodes[1] = make_node(
        "standby-b",
        "竞争主节点 B",
        NodeRole::Primary,
        48_000,
        128,
        80,
    );
    let mut watchdog = RedundancyWatchdog::new(config)?;
    let _ = watchdog.ingest_heartbeat(heartbeat(
        "primary-a",
        NodeRole::Primary,
        1_000,
        48_000,
        128,
        0,
        0,
        1,
    ));

    let decisions = watchdog.ingest_heartbeat(heartbeat(
        "standby-b",
        NodeRole::Primary,
        1_050,
        48_000,
        128,
        0,
        0,
        1,
    ));
    assert!(watchdog.is_split_brain_fenced());
    assert_eq!(watchdog.active_node_id(), Some("primary-a"));
    assert_eq!(
        watchdog.node_state("standby-b").map(|s| s.health),
        Some(NodeHealthStatus::Isolated)
    );
    assert!(decisions.iter().any(|item| matches!(
        item,
        FailoverDecision::NodeFenced { node_id, winner_node_id, .. }
        if node_id == "standby-b" && winner_node_id == "primary-a"
    )));

    watchdog.acknowledge_recovery("standby-b", 1_200)?;
    assert!(!watchdog.is_split_brain_fenced());
    assert_eq!(
        watchdog.node_state("standby-b").map(|s| s.health),
        Some(NodeHealthStatus::Healthy)
    );
    Ok(())
}

#[test]
fn split_brain_fencing_tie_breaks_by_lexicographical_node_id() -> Result<(), RedundancyError> {
    let mut config = make_config(FailoverMode::Automatic);
    config.nodes[0] = make_node("node-z", "节点 Z", NodeRole::Primary, 48_000, 128, 100);
    config.nodes[1] = make_node("node-a", "节点 A", NodeRole::Primary, 48_000, 128, 100);
    let mut watchdog = RedundancyWatchdog::new(config)?;
    assert_eq!(watchdog.active_node_id(), Some("node-a"));

    let _ = watchdog.ingest_heartbeat(heartbeat(
        "node-a",
        NodeRole::Primary,
        1_000,
        48_000,
        128,
        0,
        0,
        1,
    ));
    let decisions = watchdog.ingest_heartbeat(heartbeat(
        "node-z",
        NodeRole::Primary,
        1_050,
        48_000,
        128,
        0,
        0,
        1,
    ));
    assert_eq!(watchdog.active_node_id(), Some("node-a"));
    assert_eq!(
        watchdog.node_state("node-z").map(|s| s.health),
        Some(NodeHealthStatus::Isolated)
    );
    assert!(decisions.iter().any(|item| matches!(
        item,
        FailoverDecision::NodeFenced { node_id, winner_node_id, .. }
        if node_id == "node-z" && winner_node_id == "node-a"
    )));
    Ok(())
}

#[test]
fn mismatched_audio_spec_cannot_be_promoted() -> Result<(), RedundancyError> {
    let mut config = make_config(FailoverMode::Automatic);
    config.nodes[1] = make_node("standby-b", "热备 B", NodeRole::HotStandby, 96_000, 128, 90);
    config.nodes[2] = make_node("cold-c", "冷备 C", NodeRole::ColdSpare, 48_000, 256, 80);
    let mut watchdog = RedundancyWatchdog::new(config)?;

    assert!(matches!(
        watchdog.trigger_manual_failover("standby-b", 1_000),
        Err(RedundancyError::AudioSpecMismatch { .. })
    ));

    let _ = watchdog.ingest_heartbeat(heartbeat(
        "primary-a",
        NodeRole::Primary,
        1_000,
        48_000,
        128,
        0,
        0,
        1,
    ));
    let decisions = watchdog.poll_timeouts(1_400);
    assert_eq!(watchdog.active_node_id(), Some("primary-a"));
    assert!(
        decisions
            .iter()
            .any(|item| matches!(item, FailoverDecision::NoStandbyAvailable { .. }))
    );
    Ok(())
}

#[test]
fn xrun_spike_and_clock_drift_trigger_degraded_and_failover() -> Result<(), RedundancyError> {
    let mut watchdog = RedundancyWatchdog::new(make_config(FailoverMode::Automatic))?;
    let xrun_decisions = watchdog.ingest_heartbeat(heartbeat(
        "primary-a",
        NodeRole::Primary,
        1_000,
        48_000,
        128,
        5,
        0,
        1,
    ));
    assert_eq!(watchdog.active_node_id(), Some("standby-b"));
    assert_eq!(
        watchdog.node_state("primary-a").map(|s| s.health),
        Some(NodeHealthStatus::Degraded)
    );
    assert!(xrun_decisions.iter().any(|item| matches!(
        item,
        FailoverDecision::Promoted { event } if event.reason == FailoverReason::XrunSpike
    )));

    let drift_decisions = watchdog.ingest_heartbeat(heartbeat(
        "standby-b",
        NodeRole::HotStandby,
        1_600,
        48_000,
        128,
        0,
        80,
        2,
    ));
    assert_eq!(watchdog.active_node_id(), Some("cold-c"));
    assert!(drift_decisions.iter().any(|item| matches!(
        item,
        FailoverDecision::Promoted { event } if event.reason == FailoverReason::ClockDriftExceeded
    )));
    Ok(())
}

#[test]
fn manual_confirm_and_locked_primary_modes_behave_explicitly() -> Result<(), RedundancyError> {
    let mut manual = RedundancyWatchdog::new(make_config(FailoverMode::ManualConfirm))?;
    let _ = manual.ingest_heartbeat(heartbeat(
        "primary-a",
        NodeRole::Primary,
        1_000,
        48_000,
        128,
        0,
        0,
        1,
    ));
    let decisions = manual.poll_timeouts(1_400);
    assert_eq!(manual.active_node_id(), Some("primary-a"));
    assert!(decisions.iter().any(|item| matches!(
        item,
        FailoverDecision::ManualConfirmRequired { target_node, .. } if target_node == "standby-b"
    )));
    let event = manual.trigger_manual_failover("standby-b", 1_450)?;
    assert_eq!(event.reason, FailoverReason::ManualSwitch);
    assert_eq!(manual.active_node_id(), Some("standby-b"));

    let mut locked = RedundancyWatchdog::new(make_config(FailoverMode::LockedOnPrimary))?;
    let _ = locked.ingest_heartbeat(heartbeat(
        "primary-a",
        NodeRole::Primary,
        1_000,
        48_000,
        128,
        0,
        0,
        1,
    ));
    let locked_decisions = locked.poll_timeouts(1_400);
    assert!(
        locked_decisions
            .iter()
            .any(|item| matches!(item, FailoverDecision::PrimaryLockedSuppressed { .. }))
    );
    assert!(matches!(
        locked.trigger_manual_failover("standby-b", 1_450),
        Err(RedundancyError::LockedOnPrimary { .. })
    ));
    Ok(())
}

#[test]
fn observer_cannot_be_promoted_manually() -> Result<(), RedundancyError> {
    let mut watchdog = RedundancyWatchdog::new(make_config(FailoverMode::ManualConfirm))?;
    assert!(matches!(
        watchdog.trigger_manual_failover("observer-d", 1_000),
        Err(RedundancyError::NodeNotEligible { .. })
    ));
    Ok(())
}

#[test]
fn audit_log_is_bounded_at_256_events() -> Result<(), RedundancyError> {
    let mut config = make_config(FailoverMode::ManualConfirm);
    config.policy.cooldown_ms = 0;
    let mut watchdog = RedundancyWatchdog::new(config)?;
    for step in 0..300_u64 {
        let target = if step % 2 == 0 {
            "standby-b"
        } else {
            "primary-a"
        };
        let _ = watchdog.trigger_manual_failover(target, 1_000 + step)?;
    }
    assert_eq!(watchdog.audit_log().len(), MAX_AUDIT_LOG_EVENTS);
    assert_eq!(watchdog.audit_log()[0].seq, 45);
    assert_eq!(watchdog.audit_log()[MAX_AUDIT_LOG_EVENTS - 1].seq, 300);
    Ok(())
}

#[test]
fn persistence_json_and_project_extra_fields_round_trip() -> Result<(), RedundancyError> {
    let mut watchdog = RedundancyWatchdog::new(make_config(FailoverMode::Automatic))?;
    let _ = watchdog.ingest_heartbeat(heartbeat(
        "primary-a",
        NodeRole::Primary,
        1_000,
        48_000,
        128,
        0,
        0,
        1,
    ));
    let _ = watchdog.trigger_manual_failover("standby-b", 1_200)?;

    let json = watchdog.to_extra_field_json()?;
    let restored = RedundancyWatchdog::from_extra_field_json(&json)?;
    assert_eq!(restored, watchdog);

    let timebase = Timebase::new(
        BpmMilli::new(120_000).map_err(|e| RedundancyError::Serialization(e.to_string()))?,
        TimeSignature::new(4, BeatUnit::Quarter)
            .map_err(|e| RedundancyError::Serialization(e.to_string()))?,
    );
    let mut project = Project::new(
        NonEmptyString::new("现场冗余测试工程")
            .map_err(|e| RedundancyError::Serialization(e.to_string()))?,
        timebase,
    );
    save_hardware_redundancy(&mut project, &watchdog)?;
    assert!(
        project
            .extra_fields
            .contains_key(HARDWARE_REDUNDANCY_FAILOVER_EXT_KEY)
    );
    let loaded = load_hardware_redundancy(&project)?;
    assert_eq!(loaded, Some(watchdog));
    assert!(remove_hardware_redundancy(&mut project));
    assert_eq!(load_hardware_redundancy(&project)?, None);

    assert!(matches!(
        RedundancyWatchdog::from_extra_field_json(r#"{"schema_version":2,"watchdog":{}}"#),
        Err(RedundancyError::Serialization(_))
    ));
    Ok(())
}

#[test]
fn zh_cn_labels_are_non_empty_and_localized() {
    assert_eq!(NodeRole::Primary.label_zh(), "主节点");
    assert_eq!(NodeRole::HotStandby.label_zh(), "热备节点");
    assert_eq!(NodeRole::ColdSpare.label_zh(), "冷备节点");
    assert_eq!(NodeRole::Observer.label_zh(), "观察节点");
    assert_eq!(NodeHealthStatus::Isolated.label_zh(), "已隔离");
    assert_eq!(FailoverMode::Automatic.label_zh(), "自动切换");
    assert_eq!(FailoverReason::SplitBrainFenced.label_zh(), "裂脑防护隔离");
}

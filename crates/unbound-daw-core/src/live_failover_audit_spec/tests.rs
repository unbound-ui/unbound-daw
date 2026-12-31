use super::{
    ActiveBusSource, DEFAULT_FAILOVER_RAMP_MS, DrillVerdict, FailoverAuditError,
    FailoverAuditRingLog, FailoverDecisionKind, FailoverEventSeverity, FailoverMode,
    FailoverReason, HysteresisConfig, MAX_AUDIT_LOG_EVENTS, NodeHealthStatus, NodeHeartbeat,
    NodeRole, PreloadAuditPolicy, PreloadSlotState, RedundancyAuditMachine, RedundancyNodeSpec,
    SongPreloadSnapshot, TARGET_SETLIST_SONG_COUNT, evaluate_preload_completeness,
};

fn base_topology() -> Vec<RedundancyNodeSpec> {
    vec![
        RedundancyNodeSpec {
            node_id: 1,
            label: String::from("主控台-A"),
            role: NodeRole::Primary,
            priority: 100,
            bus_source: ActiveBusSource::PrimaryBus,
        },
        RedundancyNodeSpec {
            node_id: 2,
            label: String::from("热备台-B"),
            role: NodeRole::HotStandby,
            priority: 90,
            bus_source: ActiveBusSource::StandbyBus,
        },
        RedundancyNodeSpec {
            node_id: 3,
            label: String::from("冷备台-C"),
            role: NodeRole::ColdSpare,
            priority: 50,
            bus_source: ActiveBusSource::StandbyBus,
        },
        RedundancyNodeSpec {
            node_id: 4,
            label: String::from("观察台-D"),
            role: NodeRole::Observer,
            priority: 10,
            bus_source: ActiveBusSource::StandbyBus,
        },
    ]
}

fn fifty_ready_songs() -> Vec<SongPreloadSnapshot> {
    (0..TARGET_SETLIST_SONG_COUNT)
        .map(|idx| SongPreloadSnapshot {
            song_id: (idx as u64).saturating_add(1),
            slot_index: idx as u16,
            state: if idx == 0 {
                PreloadSlotState::Active
            } else {
                PreloadSlotState::Ready
            },
            loaded_stems: 8,
            expected_stems: 8,
            memory_kib: 64 * 1024,
            checksum_verified: true,
            standby_mirrored: true,
        })
        .collect()
}

fn build_machine(mode: FailoverMode) -> Result<RedundancyAuditMachine, FailoverAuditError> {
    RedundancyAuditMachine::new(
        mode,
        HysteresisConfig::default(),
        base_topology(),
        MAX_AUDIT_LOG_EVENTS,
        1000,
    )
}

#[test]
fn config_and_topology_validation() -> Result<(), FailoverAuditError> {
    let mut bad = HysteresisConfig::default();
    bad.miss_timeout_ms = bad.heartbeat_interval_ms;
    assert!(bad.validate().is_err());

    let no_primary = vec![RedundancyNodeSpec {
        node_id: 2,
        label: String::from("热备"),
        role: NodeRole::HotStandby,
        priority: 90,
        bus_source: ActiveBusSource::StandbyBus,
    }];
    let res = RedundancyAuditMachine::new(
        FailoverMode::Automatic,
        HysteresisConfig::default(),
        no_primary,
        16,
        0,
    );
    assert!(matches!(
        res,
        Err(FailoverAuditError::InvalidPrimaryTopology { .. })
    ));

    let dup = vec![
        RedundancyNodeSpec {
            node_id: 1,
            label: String::from("A"),
            role: NodeRole::Primary,
            priority: 100,
            bus_source: ActiveBusSource::PrimaryBus,
        },
        RedundancyNodeSpec {
            node_id: 1,
            label: String::from("B"),
            role: NodeRole::HotStandby,
            priority: 90,
            bus_source: ActiveBusSource::StandbyBus,
        },
    ];
    let res_dup = RedundancyAuditMachine::new(
        FailoverMode::Automatic,
        HysteresisConfig::default(),
        dup,
        16,
        0,
    );
    assert!(matches!(
        res_dup,
        Err(FailoverAuditError::DuplicateNodeId { node_id: 1 })
    ));
    Ok(())
}

#[test]
fn heartbeat_jitter_hysteresis_and_recovery() -> Result<(), FailoverAuditError> {
    let mut m = build_machine(FailoverMode::Automatic)?;

    let _ = m.ingest_heartbeat(NodeHeartbeat {
        node_id: 1,
        timestamp_ms: 1050,
        jitter_ms: 80,
        fencing_epoch: 1,
        claims_active: true,
        cpu_permille: 450,
        xrun_delta: 0,
    })?;
    assert_eq!(
        m.node_state(1).map(|n| n.health),
        Some(NodeHealthStatus::Degraded)
    );

    for step in 1..=3 {
        let _ = m.ingest_heartbeat(NodeHeartbeat {
            node_id: 1,
            timestamp_ms: 1050 + step * 50,
            jitter_ms: 5,
            fencing_epoch: 1,
            claims_active: true,
            cpu_permille: 400,
            xrun_delta: 0,
        })?;
        assert_eq!(
            m.node_state(1).map(|n| n.health),
            Some(NodeHealthStatus::Degraded)
        );
    }

    let _ = m.ingest_heartbeat(NodeHeartbeat {
        node_id: 1,
        timestamp_ms: 1250,
        jitter_ms: 4,
        fencing_epoch: 1,
        claims_active: true,
        cpu_permille: 380,
        xrun_delta: 0,
    })?;
    assert_eq!(
        m.node_state(1).map(|n| n.health),
        Some(NodeHealthStatus::Healthy)
    );
    Ok(())
}

#[test]
fn automatic_failover_and_cooldown_guard() -> Result<(), FailoverAuditError> {
    let mut m = build_machine(FailoverMode::Automatic)?;

    for tick in 1..=2 {
        let now = 1000 + tick * 200;
        let _ = m.ingest_heartbeat(NodeHeartbeat {
            node_id: 2,
            timestamp_ms: now,
            jitter_ms: 2,
            fencing_epoch: 1,
            claims_active: false,
            cpu_permille: 200,
            xrun_delta: 0,
        })?;
        let d = m.tick_watchdog(now);
        assert!(matches!(d.kind, FailoverDecisionKind::NoChange));
    }

    let now_switch = 1600;
    let _ = m.ingest_heartbeat(NodeHeartbeat {
        node_id: 2,
        timestamp_ms: now_switch,
        jitter_ms: 2,
        fencing_epoch: 1,
        claims_active: false,
        cpu_permille: 200,
        xrun_delta: 0,
    })?;
    let switched = m.tick_watchdog(now_switch);
    assert_eq!(
        switched.kind,
        FailoverDecisionKind::Switched {
            from_node_id: 1,
            to_node_id: 2,
            target_bus: ActiveBusSource::StandbyBus,
            ramp_ms: DEFAULT_FAILOVER_RAMP_MS,
        }
    );
    assert_eq!(m.active_node_id(), 2);
    assert_eq!(m.current_epoch(), 2);
    assert_eq!(m.switch_count(), 1);

    let d_cool = m.tick_watchdog(1800);
    let d_cool2 = m.tick_watchdog(2000);
    let d_cool3 = m.tick_watchdog(2200);
    assert!(matches!(d_cool.kind, FailoverDecisionKind::NoChange));
    assert!(matches!(d_cool2.kind, FailoverDecisionKind::NoChange));
    assert!(matches!(
        d_cool3.kind,
        FailoverDecisionKind::Blocked {
            reason: FailoverReason::CooldownBlocked
        }
    ));
    Ok(())
}

#[test]
fn split_brain_fencing_and_stale_epoch_rejection() -> Result<(), FailoverAuditError> {
    let mut m = build_machine(FailoverMode::Automatic)?;

    let split = m.ingest_heartbeat(NodeHeartbeat {
        node_id: 2,
        timestamp_ms: 1100,
        jitter_ms: 3,
        fencing_epoch: 2,
        claims_active: true,
        cpu_permille: 300,
        xrun_delta: 0,
    })?;
    assert_eq!(
        split.kind,
        FailoverDecisionKind::SplitBrainResolved {
            winner_node_id: 2,
            fenced_node_id: 1,
            new_epoch: 3,
        }
    );
    assert_eq!(m.split_brain_count(), 1);
    assert_eq!(m.node_state(1).map(|n| n.is_fenced), Some(true));
    assert_eq!(
        m.node_state(1).map(|n| n.health),
        Some(NodeHealthStatus::Isolated)
    );

    let stale = m.ingest_heartbeat(NodeHeartbeat {
        node_id: 1,
        timestamp_ms: 1150,
        jitter_ms: 2,
        fencing_epoch: 1,
        claims_active: true,
        cpu_permille: 300,
        xrun_delta: 0,
    });
    assert!(matches!(
        stale,
        Err(FailoverAuditError::StaleEpoch {
            node_id: 1,
            provided: 1,
            current: 3
        })
    ));
    assert_eq!(m.rejected_stale_epoch_count(), 1);

    let fenced = m.ingest_heartbeat(NodeHeartbeat {
        node_id: 1,
        timestamp_ms: 1200,
        jitter_ms: 2,
        fencing_epoch: 3,
        claims_active: false,
        cpu_permille: 300,
        xrun_delta: 0,
    });
    assert!(matches!(
        fenced,
        Err(FailoverAuditError::NodeFenced { node_id: 1 })
    ));

    m.clear_fence(1, 1300)?;
    assert_eq!(m.node_state(1).map(|n| n.is_fenced), Some(false));
    assert_eq!(
        m.node_state(1).map(|n| n.health),
        Some(NodeHealthStatus::Degraded)
    );
    Ok(())
}

#[test]
fn manual_confirm_and_locked_policy() -> Result<(), FailoverAuditError> {
    let mut m = build_machine(FailoverMode::ManualConfirm)?;

    for tick in 1..=3 {
        let now = 1000 + tick * 200;
        let _ = m.ingest_heartbeat(NodeHeartbeat {
            node_id: 2,
            timestamp_ms: now,
            jitter_ms: 2,
            fencing_epoch: 1,
            claims_active: false,
            cpu_permille: 200,
            xrun_delta: 0,
        })?;
        let d = m.tick_watchdog(now);
        if tick == 3 {
            assert_eq!(
                d.kind,
                FailoverDecisionKind::PendingManualConfirm {
                    from_node_id: 1,
                    to_node_id: 2,
                    target_epoch: 2,
                }
            );
        }
    }

    let mismatch = m.confirm_pending_failover(3, 2, 1650);
    assert!(matches!(
        mismatch,
        Err(FailoverAuditError::PendingMismatch { .. })
    ));

    let confirmed = m.confirm_pending_failover(2, 2, 1660)?;
    assert_eq!(confirmed.active_node_id, 2);
    assert_eq!(m.pending_failover(), None);

    m.set_mode(FailoverMode::LockedOnPrimary);
    let locked = m.request_manual_switch(1, 1700);
    assert!(matches!(locked, Err(FailoverAuditError::LockedOnPrimary)));

    m.set_mode(FailoverMode::Automatic);
    let observer_err = m.request_manual_switch(4, 1750);
    assert!(matches!(
        observer_err,
        Err(FailoverAuditError::InvalidManualTarget { node_id: 4, .. })
    ));
    Ok(())
}

#[test]
fn audit_ring_log_overflow_and_chronological_order() -> Result<(), FailoverAuditError> {
    assert!(matches!(
        FailoverAuditRingLog::new(0),
        Err(FailoverAuditError::InvalidRingCapacity { capacity: 0 })
    ));
    assert!(matches!(
        FailoverAuditRingLog::new(MAX_AUDIT_LOG_EVENTS + 1),
        Err(FailoverAuditError::InvalidRingCapacity { .. })
    ));

    let mut ring = FailoverAuditRingLog::new(4)?;
    for i in 1..=6u64 {
        ring.push(
            i * 100,
            1,
            if i % 2 == 0 {
                FailoverEventSeverity::Critical
            } else {
                FailoverEventSeverity::Warning
            },
            FailoverReason::DrillInjectedFault,
            Some(1),
            Some(2),
            format!("演练事件 {i}"),
        );
    }

    assert_eq!(ring.len(), 4);
    assert_eq!(ring.dropped_count(), 2);
    assert_eq!(ring.total_recorded(), 6);
    let seqs: Vec<u64> = ring.chronological().into_iter().map(|e| e.seq).collect();
    assert_eq!(seqs, vec![3, 4, 5, 6]);
    assert_eq!(ring.latest().map(|e| e.seq), Some(6));
    assert_eq!(ring.count_by_severity(FailoverEventSeverity::Critical), 2);
    assert_eq!(ring.count_by_reason(FailoverReason::DrillInjectedFault), 4);
    Ok(())
}

#[test]
fn fifty_song_preload_audit_and_drill_summary() -> Result<(), FailoverAuditError> {
    let m = build_machine(FailoverMode::Automatic)?;
    let policy = PreloadAuditPolicy::default();
    let songs = fifty_ready_songs();

    let summary = m.build_drill_summary(&songs, &policy)?;
    assert_eq!(summary.overall_verdict, DrillVerdict::Pass);
    assert_eq!(summary.preload_report.completeness_permille, 1000);
    assert_eq!(summary.preload_report.ready_or_active_count, 50);
    assert!(summary.summary_zh.contains("通过"));

    let mut warn_songs = songs.clone();
    if let Some(last) = warn_songs.last_mut() {
        last.standby_mirrored = false;
    }
    let warn_report = evaluate_preload_completeness(&warn_songs, &policy)?;
    assert_eq!(warn_report.verdict, DrillVerdict::Warn);
    assert_eq!(warn_report.unmirrored_count, 1);

    let mut fail_songs = songs;
    if let Some(first) = fail_songs.get_mut(1) {
        first.state = PreloadSlotState::Failed { code: 404 };
    }
    let fail_report = evaluate_preload_completeness(&fail_songs, &policy)?;
    assert_eq!(fail_report.verdict, DrillVerdict::Fail);
    assert_eq!(fail_report.failed_count, 1);

    let mut bad_progress = fail_songs;
    if let Some(item) = bad_progress.get_mut(2) {
        item.state = PreloadSlotState::Preloading {
            progress_permille: 1200,
        };
    }
    assert!(matches!(
        evaluate_preload_completeness(&bad_progress, &policy),
        Err(FailoverAuditError::InvalidPreloadProgress {
            song_id: 3,
            progress_permille: 1200
        })
    ));
    Ok(())
}

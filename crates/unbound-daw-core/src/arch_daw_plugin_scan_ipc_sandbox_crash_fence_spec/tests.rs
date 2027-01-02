use std::collections::BTreeSet;

use super::{
    CrashDisposition, CrashSignal, FenceToken, IpcEnvelope, IpcFrameKind, IpcProcessOutcome,
    PluginArch, PluginFingerprint, PluginFormat, PluginMetadataSummary, PluginScanCandidate,
    PluginScanFenceCoordinator, PluginScanStatus, PolicyPreset, SandboxIsolationLevel,
    SandboxWorkerState, ScanFenceError, ScanFencePolicy,
};

fn make_candidate(id: &str, priority: u16, hash: u64) -> PluginScanCandidate {
    PluginScanCandidate {
        plugin_id: id.to_string(),
        display_name: format!("测试插件-{}", id),
        fingerprint: PluginFingerprint {
            path_canonical: format!("/plugins/{}.vst3", id),
            format: PluginFormat::Vst3,
            arch: PluginArch::X86_64,
            file_size_bytes: 2_048_000,
            mtime_epoch_ms: 1_700_000_000_000,
            content_hash_fnv64: hash,
        },
        priority,
        estimated_cost_ms: 120,
        tags: BTreeSet::new(),
    }
}

fn make_meta(id: &str) -> PluginMetadataSummary {
    PluginMetadataSummary {
        plugin_id: id.to_string(),
        vendor: "无界声学".to_string(),
        version: "1.2.0".to_string(),
        audio_inputs: 2,
        audio_outputs: 2,
        has_midi_in: true,
        has_gui: true,
        latency_samples: 64,
        probe_duration_ms: 85,
    }
}

fn ok_envelope(fence: FenceToken, seq_no: u64, ts: u64, id: &str) -> IpcEnvelope {
    IpcEnvelope {
        fence,
        seq_no,
        timestamp_ms: ts,
        plugin_id: Some(id.to_string()),
        payload_bytes: 512,
        kind: IpcFrameKind::ProbeMetadataOk,
        metadata: Some(make_meta(id)),
        detail_zh: String::new(),
    }
}

#[test]
fn policy_presets_validate_and_reject_invalid_bounds() {
    for preset in [
        PolicyPreset::BalancedDesktop,
        PolicyPreset::StrictStudioAudit,
        PolicyPreset::FastIncrementalRescan,
        PolicyPreset::LowMemorySafeMode,
    ] {
        let policy = ScanFencePolicy::from_preset(preset);
        assert!(policy.validate().is_ok());
    }

    let mut bad = ScanFencePolicy::from_preset(PolicyPreset::BalancedDesktop);
    bad.max_concurrent_workers = 0;
    let err = match bad.validate() {
        Err(e) => e,
        Ok(()) => return assert!(false),
    };
    assert!(err.message_zh().contains("并发沙箱工作进程数"));

    let mut bad_mem = ScanFencePolicy::from_preset(PolicyPreset::BalancedDesktop);
    bad_mem.resource_limit.max_memory_mb = 16;
    assert!(bad_mem.validate().is_err());

    let mut bad_wall = ScanFencePolicy::from_preset(PolicyPreset::BalancedDesktop);
    bad_wall.resource_limit.wall_timeout_ms = bad_wall.resource_limit.max_cpu_time_ms - 1;
    assert!(bad_wall.validate().is_err());
}

#[test]
fn batch_crash_attributes_suspect_and_requeues_innocent_bystanders() {
    let mut policy = ScanFencePolicy::from_preset(PolicyPreset::BalancedDesktop);
    policy.max_plugins_per_worker_batch = 4;
    policy.max_retries_per_plugin = 1;
    policy.consecutive_crash_trip_threshold = 2;

    let mut coord = match PluginScanFenceCoordinator::new(101, policy, 1_000) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let registered = coord.register_candidates(vec![
        make_candidate("p1_bad", 1, 0x11),
        make_candidate("p2_good", 2, 0x22),
        make_candidate("p3_good", 3, 0x33),
        make_candidate("p4_good", 4, 0x44),
    ]);
    assert_eq!(registered, Ok(4));

    let fence = match coord.spawn_worker(None, 1_010) {
        Ok(f) => f,
        Err(_) => return assert!(false),
    };
    let batch = match coord.dispatch_next_batch(fence.worker_id, 1_020) {
        Ok(b) => b,
        Err(_) => return assert!(false),
    };
    assert_eq!(batch, vec!["p1_bad", "p2_good", "p3_good", "p4_good"]);

    let crash = match coord.report_worker_crash(fence.worker_id, CrashSignal::Segfault, 1_200) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    assert_eq!(crash.attributed_plugin_id.as_deref(), Some("p1_bad"));
    assert_eq!(
        crash.disposition,
        Some(CrashDisposition::RetryInDedicatedSandbox)
    );
    assert_eq!(
        crash.requeued_innocent_plugins,
        vec!["p2_good", "p3_good", "p4_good"]
    );
    assert!(!crash.degraded_single_mode_active);

    assert_eq!(
        coord.plugin_status("p1_bad"),
        Some(&PluginScanStatus::Pending)
    );
    assert_eq!(
        coord.plugin_status("p2_good"),
        Some(&PluginScanStatus::Pending)
    );

    let stale_res = coord.ingest_ipc_envelope(ok_envelope(fence, 1, 1_250, "p1_bad"));
    assert!(matches!(
        stale_res,
        Err(ScanFenceError::StaleFenceToken { .. })
    ));

    let dedicated_fence =
        match coord.spawn_worker(Some(SandboxIsolationLevel::SinglePluginDedicated), 1_300) {
            Ok(f) => f,
            Err(_) => return assert!(false),
        };
    let retry_batch = match coord.dispatch_next_batch(dedicated_fence.worker_id, 1_310) {
        Ok(b) => b,
        Err(_) => return assert!(false),
    };
    assert_eq!(retry_batch, vec!["p1_bad"]);

    let second_crash =
        match coord.report_worker_crash(dedicated_fence.worker_id, CrashSignal::Segfault, 1_400) {
            Ok(c) => c,
            Err(_) => return assert!(false),
        };
    assert_eq!(
        second_crash.disposition,
        Some(CrashDisposition::QuarantineImmediately)
    );
    assert!(second_crash.degraded_single_mode_active);
    assert_eq!(
        coord.plugin_status("p1_bad"),
        Some(&PluginScanStatus::Quarantined)
    );
    assert!(coord.quarantine_entry("p1_bad").is_some());
    assert_eq!(coord.attempt_history("p1_bad").len(), 2);

    let report = coord.audit_report();
    assert_eq!(report.total_crash_events, 2);
    assert_eq!(report.innocent_requeued_total, 3);
    assert_eq!(report.stale_fence_rejected_total, 1);
    assert!(report.degraded_single_mode);
}

#[test]
fn degraded_single_mode_recovers_after_stable_probes() {
    let mut policy = ScanFencePolicy::from_preset(PolicyPreset::BalancedDesktop);
    policy.consecutive_crash_trip_threshold = 1;
    policy.stable_probes_to_recover_batch = 2;
    policy.max_plugins_per_worker_batch = 4;

    let mut coord = match PluginScanFenceCoordinator::new(202, policy, 0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    assert!(
        coord
            .register_candidates(vec![
                make_candidate("bad", 1, 0x01),
                make_candidate("ok1", 2, 0x02),
                make_candidate("ok2", 3, 0x03),
                make_candidate("ok3", 4, 0x04),
                make_candidate("ok4", 5, 0x05),
            ])
            .is_ok()
    );

    let w1 = match coord.spawn_worker(None, 10) {
        Ok(f) => f,
        Err(_) => return assert!(false),
    };
    assert!(coord.dispatch_next_batch(w1.worker_id, 20).is_ok());
    assert!(
        coord
            .report_worker_crash(w1.worker_id, CrashSignal::Abort, 30)
            .is_ok()
    );
    assert!(coord.is_degraded_single_mode());

    let w1_recycled = match coord.recycle_worker(
        w1.worker_id,
        Some(SandboxIsolationLevel::RestrictedToken),
        40,
    ) {
        Ok(f) => f,
        Err(_) => return assert!(false),
    };

    let b1 = match coord.dispatch_next_batch(w1_recycled.worker_id, 50) {
        Ok(b) => b,
        Err(_) => return assert!(false),
    };
    assert_eq!(b1, vec!["ok1"]);
    assert!(
        coord
            .ingest_ipc_envelope(ok_envelope(w1_recycled, 1, 60, "ok1"))
            .is_ok()
    );
    assert!(coord.is_degraded_single_mode());

    let b2 = match coord.dispatch_next_batch(w1_recycled.worker_id, 70) {
        Ok(b) => b,
        Err(_) => return assert!(false),
    };
    assert_eq!(b2, vec!["ok2"]);
    assert!(
        coord
            .ingest_ipc_envelope(ok_envelope(w1_recycled, 2, 80, "ok2"))
            .is_ok()
    );
    assert!(!coord.is_degraded_single_mode());

    let b3 = match coord.dispatch_next_batch(w1_recycled.worker_id, 90) {
        Ok(b) => b,
        Err(_) => return assert!(false),
    };
    assert_eq!(b3, vec!["ok3", "ok4"]);
}

#[test]
fn watchdog_trips_on_heartbeat_loss_and_wall_timeout() {
    let mut policy = ScanFencePolicy::from_preset(PolicyPreset::BalancedDesktop);
    policy.resource_limit.heartbeat_interval_ms = 500;
    policy.resource_limit.max_missed_heartbeats = 3;
    policy.resource_limit.wall_timeout_ms = 5_000;
    policy.resource_limit.max_cpu_time_ms = 2_000;

    let mut coord = match PluginScanFenceCoordinator::new(303, policy, 10_000) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    assert!(
        coord
            .register_candidates(vec![
                make_candidate("hung_hb", 1, 0xa1),
                make_candidate("hung_wall", 2, 0xa2),
            ])
            .is_ok()
    );

    let w1 = match coord.spawn_worker(Some(SandboxIsolationLevel::SinglePluginDedicated), 10_000) {
        Ok(f) => f,
        Err(_) => return assert!(false),
    };
    let w2 = match coord.spawn_worker(Some(SandboxIsolationLevel::SinglePluginDedicated), 10_000) {
        Ok(f) => f,
        Err(_) => return assert!(false),
    };
    assert_eq!(
        coord.dispatch_next_batch(w1.worker_id, 10_000),
        Ok(vec!["hung_hb".to_string()])
    );
    assert_eq!(
        coord.dispatch_next_batch(w2.worker_id, 10_000),
        Ok(vec!["hung_wall".to_string()])
    );

    for step in 1..=3 {
        let ts = 10_000 + step * 500;
        let hb = IpcEnvelope {
            fence: w2,
            seq_no: step,
            timestamp_ms: ts,
            plugin_id: Some("hung_wall".to_string()),
            payload_bytes: 64,
            kind: IpcFrameKind::ProbeHeartbeat,
            metadata: None,
            detail_zh: String::new(),
        };
        assert!(matches!(
            coord.ingest_ipc_envelope(hb),
            Ok(IpcProcessOutcome::HeartbeatRecorded { .. })
        ));
    }

    let trips_hb = coord.tick_watchdogs(11_500);
    assert_eq!(trips_hb.len(), 1);
    assert_eq!(trips_hb[0].worker_id, w1.worker_id);
    assert_eq!(trips_hb[0].signal, CrashSignal::HeartbeatLost);

    let hb_keepalive = IpcEnvelope {
        fence: w2,
        seq_no: 4,
        timestamp_ms: 14_900,
        plugin_id: Some("hung_wall".to_string()),
        payload_bytes: 64,
        kind: IpcFrameKind::ProbeHeartbeat,
        metadata: None,
        detail_zh: String::new(),
    };
    assert!(coord.ingest_ipc_envelope(hb_keepalive).is_ok());

    let trips_wall = coord.tick_watchdogs(15_000);
    assert_eq!(trips_wall.len(), 1);
    assert_eq!(trips_wall[0].worker_id, w2.worker_id);
    assert_eq!(trips_wall[0].signal, CrashSignal::WatchdogTimeout);
}

#[test]
fn checkpoint_integrity_and_resumable_diff_plan() {
    let mut policy = ScanFencePolicy::from_preset(PolicyPreset::BalancedDesktop);
    policy.max_retries_per_plugin = 0;
    policy.quarantine_ttl_ms = 10_000;

    let mut coord = match PluginScanFenceCoordinator::new(404, policy.clone(), 1_000) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    assert!(
        coord
            .register_candidates(vec![
                make_candidate("ok_keep", 1, 0x101),
                make_candidate("ok_updated", 2, 0x102),
                make_candidate("bad_stay", 3, 0x103),
                make_candidate("bad_updated", 4, 0x104),
                make_candidate("bad_expired", 5, 0x105),
                make_candidate("pending_left", 6, 0x106),
                make_candidate("removed_old", 7, 0x107),
            ])
            .is_ok()
    );

    let w_ok = match coord.spawn_worker(Some(SandboxIsolationLevel::SinglePluginDedicated), 1_000) {
        Ok(f) => f,
        Err(_) => return assert!(false),
    };
    for (idx, id) in ["ok_keep", "ok_updated"].iter().enumerate() {
        assert_eq!(
            coord.dispatch_next_batch(w_ok.worker_id, 1_100 + idx as u64 * 50),
            Ok(vec![(*id).to_string()])
        );
        assert!(
            coord
                .ingest_ipc_envelope(ok_envelope(
                    w_ok,
                    idx as u64 + 1,
                    1_120 + idx as u64 * 50,
                    id,
                ))
                .is_ok()
        );
    }

    for (idx, id) in ["bad_stay", "bad_updated", "bad_expired"]
        .iter()
        .enumerate()
    {
        let ts = if *id == "bad_expired" {
            1_200
        } else {
            2_000 + idx as u64 * 10
        };
        let w = match coord.spawn_worker(Some(SandboxIsolationLevel::SinglePluginDedicated), ts) {
            Ok(f) => f,
            Err(_) => return assert!(false),
        };
        assert_eq!(
            coord.dispatch_next_batch(w.worker_id, ts),
            Ok(vec![(*id).to_string()])
        );
        assert!(
            coord
                .report_worker_crash(w.worker_id, CrashSignal::Segfault, ts)
                .is_ok()
        );
    }

    let mut cp = coord.build_checkpoint(3_000);
    assert!(cp.verify_integrity().is_ok());

    let mut tampered = cp.clone();
    tampered.degraded_single_mode = !tampered.degraded_single_mode;
    assert!(matches!(
        tampered.verify_integrity(),
        Err(ScanFenceError::CheckpointChecksumMismatch { .. })
    ));

    let next_disk = vec![
        make_candidate("ok_keep", 1, 0x101),
        make_candidate("ok_updated", 2, 0x999),
        make_candidate("bad_stay", 3, 0x103),
        make_candidate("bad_updated", 4, 0x888),
        make_candidate("bad_expired", 5, 0x105),
        make_candidate("pending_left", 6, 0x106),
        make_candidate("brand_new", 8, 0x108),
    ];

    let mut resumed = match PluginScanFenceCoordinator::new(405, policy, 11_500) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let plan = match resumed.resume_from_checkpoint(&cp, next_disk, 11_500) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };

    assert!(plan.reuse_verified.contains("ok_keep"));
    assert!(plan.reprobe_changed.contains("ok_updated"));
    assert!(plan.reprobe_changed.contains("bad_updated"));
    assert!(plan.respect_quarantine.contains("bad_stay"));
    assert!(plan.reprobe_expired_quarantine.contains("bad_expired"));
    assert!(plan.resume_pending.contains("pending_left"));
    assert!(plan.newly_discovered.contains("brand_new"));
    assert!(plan.removed_from_disk.contains("removed_old"));
    assert_eq!(plan.total_to_scan(), 5);

    assert_eq!(
        resumed.plugin_status("ok_keep"),
        Some(&PluginScanStatus::SkippedCached)
    );
    assert_eq!(
        resumed.plugin_status("bad_stay"),
        Some(&PluginScanStatus::Quarantined)
    );
    assert_eq!(
        resumed.plugin_status("bad_expired"),
        Some(&PluginScanStatus::Pending)
    );

    cp.schema_version = 99;
    assert!(matches!(
        cp.verify_integrity(),
        Err(ScanFenceError::CheckpointSchemaMismatch {
            found: 99,
            required: 1
        })
    ));
}

#[test]
fn manual_quarantine_override_and_worker_recycle_lifecycle() {
    let mut policy = ScanFencePolicy::from_preset(PolicyPreset::LowMemorySafeMode);
    policy.max_retries_per_plugin = 0;
    policy.max_plugins_before_recycle = 2;

    let mut coord = match PluginScanFenceCoordinator::new(505, policy, 0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    assert!(
        coord
            .register_candidates(vec![
                make_candidate("flaky", 1, 0x51),
                make_candidate("clean_a", 2, 0x52),
                make_candidate("clean_b", 3, 0x53),
            ])
            .is_ok()
    );

    let w1 = match coord.spawn_worker(Some(SandboxIsolationLevel::SinglePluginDedicated), 10) {
        Ok(f) => f,
        Err(_) => return assert!(false),
    };
    assert_eq!(
        coord.dispatch_next_batch(w1.worker_id, 20),
        Ok(vec!["flaky".to_string()])
    );
    assert!(
        coord
            .report_worker_crash(w1.worker_id, CrashSignal::IllegalInstruction, 30)
            .is_ok()
    );
    assert_eq!(
        coord.plugin_status("flaky"),
        Some(&PluginScanStatus::Quarantined)
    );

    assert!(coord.release_quarantine_override("flaky").is_ok());
    assert_eq!(
        coord.plugin_status("flaky"),
        Some(&PluginScanStatus::Pending)
    );

    let w1_new = match coord.recycle_worker(
        w1.worker_id,
        Some(SandboxIsolationLevel::SinglePluginDedicated),
        40,
    ) {
        Ok(f) => f,
        Err(_) => return assert!(false),
    };
    assert!(w1_new.epoch > w1.epoch);

    assert_eq!(
        coord.dispatch_next_batch(w1_new.worker_id, 50),
        Ok(vec!["flaky".to_string()])
    );
    assert!(
        coord
            .ingest_ipc_envelope(ok_envelope(w1_new, 1, 60, "flaky"))
            .is_ok()
    );
    assert_eq!(
        coord.plugin_status("flaky"),
        Some(&PluginScanStatus::Verified)
    );

    assert_eq!(
        coord.dispatch_next_batch(w1_new.worker_id, 70),
        Ok(vec!["clean_a".to_string()])
    );
    let outcome = match coord.ingest_ipc_envelope(ok_envelope(w1_new, 2, 80, "clean_a")) {
        Ok(o) => o,
        Err(_) => return assert!(false),
    };
    assert!(matches!(
        outcome,
        IpcProcessOutcome::PluginVerified {
            worker_needs_recycle: true,
            ..
        }
    ));
    let slot = match coord.worker_slot(w1_new.worker_id) {
        Some(s) => s,
        None => return assert!(false),
    };
    assert_eq!(slot.state, SandboxWorkerState::Recycling);
    assert!(coord.dispatch_next_batch(w1_new.worker_id, 90).is_err());
}

#[test]
fn ipc_validation_rejects_sequence_regression_and_soft_error_continues_batch() {
    let policy = ScanFencePolicy::from_preset(PolicyPreset::BalancedDesktop);
    let mut coord = match PluginScanFenceCoordinator::new(606, policy, 0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    assert!(
        coord
            .register_candidates(vec![
                make_candidate("soft_bad", 1, 0x61),
                make_candidate("after_soft", 2, 0x62),
            ])
            .is_ok()
    );

    let fence = match coord.spawn_worker(None, 10) {
        Ok(f) => f,
        Err(_) => return assert!(false),
    };
    let hello = IpcEnvelope {
        fence,
        seq_no: 1,
        timestamp_ms: 15,
        plugin_id: None,
        payload_bytes: 32,
        kind: IpcFrameKind::WorkerHello,
        metadata: None,
        detail_zh: String::new(),
    };
    assert_eq!(
        coord.ingest_ipc_envelope(hello.clone()),
        Ok(IpcProcessOutcome::HelloAccepted {
            worker_id: fence.worker_id
        })
    );
    assert!(matches!(
        coord.ingest_ipc_envelope(hello),
        Err(ScanFenceError::IpcSequenceRegression { .. })
    ));

    let batch = match coord.dispatch_next_batch(fence.worker_id, 20) {
        Ok(b) => b,
        Err(_) => return assert!(false),
    };
    assert_eq!(batch, vec!["soft_bad", "after_soft"]);

    let soft = IpcEnvelope {
        fence,
        seq_no: 2,
        timestamp_ms: 40,
        plugin_id: Some("soft_bad".to_string()),
        payload_bytes: 128,
        kind: IpcFrameKind::ProbeSoftError,
        metadata: None,
        detail_zh: "缺少运行库依赖".to_string(),
    };
    assert_eq!(
        coord.ingest_ipc_envelope(soft),
        Ok(IpcProcessOutcome::PluginSoftFailed {
            plugin_id: "soft_bad".to_string(),
            next_in_batch: Some("after_soft".to_string()),
            worker_needs_recycle: false,
        })
    );
    assert_eq!(
        coord.plugin_status("soft_bad"),
        Some(&PluginScanStatus::SoftFailed)
    );

    assert!(
        coord
            .ingest_ipc_envelope(ok_envelope(fence, 3, 60, "after_soft"))
            .is_ok()
    );
    assert_eq!(
        coord.plugin_status("after_soft"),
        Some(&PluginScanStatus::Verified)
    );
    assert!(coord.verified_metadata("after_soft").is_some());

    let shutdown = IpcEnvelope {
        fence,
        seq_no: 4,
        timestamp_ms: 70,
        plugin_id: None,
        payload_bytes: 16,
        kind: IpcFrameKind::WorkerShuttingDown,
        metadata: None,
        detail_zh: String::new(),
    };
    assert_eq!(
        coord.ingest_ipc_envelope(shutdown),
        Ok(IpcProcessOutcome::WorkerGracefullyClosed {
            worker_id: fence.worker_id
        })
    );
}

use super::*;

fn gib(n: u64) -> u64 {
    n * 1024 * 1024 * 1024
}

fn mib(n: u64) -> u64 {
    n * 1024 * 1024
}

fn sample_estimate() -> AutosaveWriteEstimate {
    AutosaveWriteEstimate {
        project_meta_bytes: mib(16),
        undo_journal_bytes: mib(32),
        peak_cache_bytes: mib(64),
        staged_audio_bytes: mib(48),
        requires_atomic_temp_copy: true,
    }
}

fn default_guard() -> AutosaveDiskQuotaGuard {
    let policy = AutosaveDiskQuotaPolicy::default();
    let res = AutosaveDiskQuotaGuard::new(policy);
    assert!(res.is_ok());
    match res {
        Ok(guard) => guard,
        Err(_) => fallback_empty_guard(),
    }
}

fn fallback_empty_guard() -> AutosaveDiskQuotaGuard {
    let policy = AutosaveDiskQuotaPolicy::default();
    match AutosaveDiskQuotaGuard::new(policy) {
        Ok(g) => g,
        Err(_) => loop {},
    }
}

fn must_volume(
    id: &str,
    label: &str,
    total: u64,
    free: u64,
    is_removable: bool,
    is_network_share: bool,
) -> DiskVolumeSnapshot {
    let res = DiskVolumeSnapshot::new(
        id,
        label,
        total,
        free,
        mib(512),
        100,
        is_removable,
        is_network_share,
    );
    assert!(res.is_ok());
    match res {
        Ok(v) => v,
        Err(_) => DiskVolumeSnapshot {
            volume_id: String::new(),
            mount_label: String::new(),
            total_bytes: 1,
            free_bytes: 0,
            autosave_used_bytes: 0,
            observed_at_tick: 0,
            is_removable: false,
            is_network_share: false,
        },
    }
}

#[test]
fn watermark_thresholds_validate_strict_order() {
    let mut bad = WatermarkThresholds::default();
    bad.warning_free_ratio_bps = bad.notice_free_ratio_bps;
    assert!(matches!(
        bad.validate(),
        Err(DiskQuotaError::InvalidThresholdOrder { .. })
    ));

    let mut bad_margin = WatermarkThresholds::default();
    bad_margin.hysteresis_margin_bps = 2500;
    assert!(matches!(
        bad_margin.validate(),
        Err(DiskQuotaError::InvalidHysteresisMargin { margin_bps: 2500 })
    ));

    let mut bad_reserve = WatermarkThresholds::default();
    bad_reserve.min_reserve_bytes = 0;
    assert_eq!(
        bad_reserve.validate(),
        Err(DiskQuotaError::InvalidReserveBytes)
    );
}

#[test]
fn volume_snapshot_rejects_invalid_capacity_and_free_ratio() {
    assert_eq!(
        DiskVolumeSnapshot::new("   ", "空卷", gib(100), gib(10), 0, 1, false, false),
        Err(DiskQuotaError::InvalidVolumeId)
    );
    assert_eq!(
        DiskVolumeSnapshot::new("v1", "零容量", 0, 0, 0, 1, false, false),
        Err(DiskQuotaError::InvalidTotalCapacity)
    );
    assert_eq!(
        DiskVolumeSnapshot::new("v1", "越界", gib(10), gib(11), 0, 1, false, false),
        Err(DiskQuotaError::FreeExceedsTotal {
            free_bytes: gib(11),
            total_bytes: gib(10),
        })
    );
    let vol = must_volume("v1", "工程盘", gib(100), gib(15), false, false);
    assert_eq!(vol.free_ratio_bps(), 1500);
    assert_eq!(vol.used_bytes(), gib(85));
}

#[test]
fn watermark_classification_and_hysteresis_prevent_flapping() {
    let thresholds = WatermarkThresholds::default();
    assert_eq!(
        thresholds.classify_raw(2500, gib(50)),
        DiskWatermarkLevel::Healthy
    );
    assert_eq!(
        thresholds.classify_raw(1800, gib(50)),
        DiskWatermarkLevel::Notice
    );
    assert_eq!(
        thresholds.classify_raw(950, gib(50)),
        DiskWatermarkLevel::Warning
    );
    assert_eq!(
        thresholds.classify_raw(450, gib(50)),
        DiskWatermarkLevel::Critical
    );
    assert_eq!(
        thresholds.classify_raw(150, gib(50)),
        DiskWatermarkLevel::Emergency
    );
    assert_eq!(
        thresholds.classify_raw(8000, mib(200)),
        DiskWatermarkLevel::Emergency
    );

    assert_eq!(
        thresholds.apply_hysteresis(DiskWatermarkLevel::Warning, 1100, gib(50)),
        DiskWatermarkLevel::Warning
    );
    assert_eq!(
        thresholds.apply_hysteresis(DiskWatermarkLevel::Warning, 1200, gib(50)),
        DiskWatermarkLevel::Notice
    );
    assert_eq!(
        thresholds.apply_hysteresis(DiskWatermarkLevel::Emergency, 300, gib(50)),
        DiskWatermarkLevel::Emergency
    );
    assert_eq!(
        thresholds.apply_hysteresis(DiskWatermarkLevel::Emergency, 400, gib(50)),
        DiskWatermarkLevel::Critical
    );
}

#[test]
fn healthy_volume_runs_normal_mode_without_notification() {
    let mut guard = default_guard();
    assert!(
        guard
            .register_volume(must_volume(
                "main",
                "主工程盘",
                gib(500),
                gib(250),
                false,
                false
            ))
            .is_ok()
    );
    let report = match guard.evaluate_autosave("main", &sample_estimate(), 10) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert_eq!(report.current_level, DiskWatermarkLevel::Healthy);
    assert_eq!(report.current_mode, DegradationMode::Normal);
    assert_eq!(report.effective_interval_secs, 300);
    assert!(report.actions.is_empty());
    assert!(!report.notification_suppressed_by_cooldown);
}

#[test]
fn warning_and_cooldown_suppress_duplicate_toasts_until_escalation() {
    let mut guard = default_guard();
    assert!(
        guard
            .register_volume(must_volume(
                "main",
                "主工程盘",
                gib(100),
                gib(8),
                false,
                false
            ))
            .is_ok()
    );
    let r1 = match guard.evaluate_autosave("main", &sample_estimate(), 100) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert_eq!(r1.current_level, DiskWatermarkLevel::Warning);
    assert_eq!(r1.current_mode, DegradationMode::SkipPeakCache);
    assert_eq!(r1.effective_interval_secs, 600);
    assert!(
        r1.actions
            .iter()
            .any(|a| matches!(a, WarningAction::EmitToast { .. }))
    );

    let r2 = match guard.evaluate_autosave("main", &sample_estimate(), 120) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert!(r2.notification_suppressed_by_cooldown);
    assert!(
        !r2.actions
            .iter()
            .any(|a| matches!(a, WarningAction::EmitToast { .. }))
    );

    assert!(
        guard
            .update_volume_snapshot(must_volume(
                "main",
                "主工程盘",
                gib(100),
                gib(4),
                false,
                false
            ))
            .is_ok()
    );
    let r3 = match guard.evaluate_autosave("main", &sample_estimate(), 130) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert_eq!(r3.current_level, DiskWatermarkLevel::Critical);
    assert!(!r3.notification_suppressed_by_cooldown);
    assert!(r3.actions.iter().any(|a| matches!(
        a,
        WarningAction::EmitToast {
            level: DiskWatermarkLevel::Critical,
            ..
        }
    )));
}

#[test]
fn eviction_plan_respects_pinned_latest_and_min_keep_slots() {
    let mut guard = default_guard();
    assert!(
        guard
            .register_volume(must_volume(
                "main",
                "主工程盘",
                gib(100),
                gib(4),
                false,
                false
            ))
            .is_ok()
    );
    let slots = [
        AutosaveCandidate {
            slot_id: String::from("s1"),
            volume_id: String::from("main"),
            size_bytes: mib(200),
            created_at_tick: 1,
            pinned: true,
            is_latest_checkpoint: false,
        },
        AutosaveCandidate {
            slot_id: String::from("s2"),
            volume_id: String::from("main"),
            size_bytes: mib(200),
            created_at_tick: 2,
            pinned: false,
            is_latest_checkpoint: false,
        },
        AutosaveCandidate {
            slot_id: String::from("s3"),
            volume_id: String::from("main"),
            size_bytes: mib(200),
            created_at_tick: 3,
            pinned: false,
            is_latest_checkpoint: false,
        },
        AutosaveCandidate {
            slot_id: String::from("s4"),
            volume_id: String::from("main"),
            size_bytes: mib(200),
            created_at_tick: 4,
            pinned: false,
            is_latest_checkpoint: true,
        },
    ];
    for slot in slots {
        assert!(guard.register_autosave_slot(slot).is_ok());
    }

    let report = match guard.evaluate_autosave("main", &sample_estimate(), 200) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert_eq!(report.current_mode, DegradationMode::EvictOlderAutosaves);
    assert_eq!(report.evicted_slot_ids, vec![String::from("s2")]);

    let reclaimed = guard.commit_eviction_plan(&report.evicted_slot_ids);
    assert_eq!(reclaimed, mib(200));
    assert_eq!(
        guard.build_diagnostics_snapshot().get("slot_count"),
        Some(&String::from("3"))
    );
}

#[test]
fn emergency_redirects_to_local_fallback_before_removable_or_network() {
    let mut guard = default_guard();
    assert!(
        guard
            .register_volume(must_volume(
                "primary",
                "主盘",
                gib(100),
                mib(150),
                false,
                false
            ))
            .is_ok()
    );
    assert!(
        guard
            .register_volume(must_volume(
                "net",
                "网络盘",
                gib(500),
                gib(400),
                false,
                true
            ))
            .is_ok()
    );
    assert!(
        guard
            .register_volume(must_volume(
                "usb",
                "移动盘",
                gib(500),
                gib(350),
                true,
                false
            ))
            .is_ok()
    );
    assert!(
        guard
            .register_volume(must_volume(
                "local_nvme",
                "本地固态",
                gib(500),
                gib(200),
                false,
                false
            ))
            .is_ok()
    );
    assert!(guard.add_fallback_volume("net").is_ok());
    assert!(guard.add_fallback_volume("usb").is_ok());
    assert!(guard.add_fallback_volume("local_nvme").is_ok());

    let report = match guard.evaluate_autosave("primary", &sample_estimate(), 300) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert_eq!(report.current_level, DiskWatermarkLevel::Emergency);
    assert_eq!(report.fallback_volume_id, Some(String::from("local_nvme")));
    assert_eq!(report.current_mode, DegradationMode::CompressMetadataOnly);
    assert!(
        report
            .actions
            .iter()
            .any(|a| matches!(a, WarningAction::RedirectToFallbackVolume { .. }))
    );
}

#[test]
fn emergency_without_fallback_or_space_pauses_autosave() {
    let mut guard = default_guard();
    assert!(
        guard
            .register_volume(must_volume(
                "primary",
                "主盘",
                gib(100),
                mib(64),
                false,
                false
            ))
            .is_ok()
    );
    let report = match guard.evaluate_autosave("primary", &sample_estimate(), 400) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert_eq!(report.current_level, DiskWatermarkLevel::Emergency);
    assert_eq!(report.current_mode, DegradationMode::PausedReadOnly);
    assert!(
        report
            .actions
            .iter()
            .any(|a| matches!(a, WarningAction::PauseAutosave { .. }))
    );
    assert!(report.summary_message.contains("主盘"));
    assert!(report.summary_message.contains("暂停自动保存"));
    assert_eq!(guard.audit_records().len(), 1);
}

#[test]
fn error_display_messages_are_chinese_and_clear() {
    let err = DiskQuotaError::VolumeNotRegistered {
        volume_id: String::from("vol-x"),
    };
    assert!(err.to_string().contains("未找到已注册的磁盘卷"));
    let policy_bad = AutosaveDiskQuotaPolicy {
        base_interval_secs: 0,
        ..AutosaveDiskQuotaPolicy::default()
    };
    assert_eq!(
        AutosaveDiskQuotaGuard::new(policy_bad).err(),
        Some(DiskQuotaError::InvalidBaseInterval)
    );
    let bad_estimate = AutosaveWriteEstimate {
        project_meta_bytes: 0,
        ..sample_estimate()
    };
    let mut guard = default_guard();
    assert!(
        guard
            .register_volume(must_volume("v1", "盘一", gib(100), gib(50), false, false))
            .is_ok()
    );
    assert!(matches!(
        guard.evaluate_autosave("v1", &bad_estimate, 1),
        Err(DiskQuotaError::InvalidSnapshotEstimate { .. })
    ));
}

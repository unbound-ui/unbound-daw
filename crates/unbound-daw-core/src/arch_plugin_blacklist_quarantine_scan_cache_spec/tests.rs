use super::*;

fn sample_fp(id: &str, sha: &str, version: &str) -> PluginFingerprint {
    PluginFingerprint {
        plugin_id: id.to_string(),
        bundle_id: format!("com.example.{id}"),
        vendor: "ExampleAudio".to_string(),
        name: format!("插件 {id}"),
        version: version.to_string(),
        format: PluginFormat::Vst3,
        arch: PluginArchitecture::X86_64,
        normalized_path: format!("/Library/Audio/Plug-Ins/VST3/{id}.vst3"),
        binary_sha256: sha.to_string(),
        file_size_bytes: 1_048_576,
        modified_epoch_ms: 1_700_000_000_000,
        sdk_version: "3.7.9".to_string(),
    }
}

#[test]
fn enum_tokens_and_severity_weights_roundtrip() {
    assert_eq!(PluginFormat::from_token("VST3"), Some(PluginFormat::Vst3));
    assert_eq!(
        PluginFormat::from_token("au"),
        Some(PluginFormat::AudioUnit)
    );
    assert_eq!(PluginFormat::from_token("unknown"), None);
    assert_eq!(PluginFormat::Internal.display_name(), "内置插件");

    assert_eq!(
        PluginArchitecture::from_token("arm64"),
        Some(PluginArchitecture::Aarch64)
    );
    assert!(PluginArchitecture::X86_64.is_64bit());
    assert!(!PluginArchitecture::X86.is_64bit());

    assert_eq!(ScanStage::Discovery.stage_order(), 1);
    assert_eq!(ScanStage::Teardown.stage_order(), 10);
    assert!(ScanStage::AudioProbe.is_runtime_sensitive());
    assert!(!ScanStage::Discovery.is_runtime_sensitive());

    assert!(ScanOutcome::Verified.is_success());
    assert!(ScanOutcome::SkippedCached.is_success());
    assert!(ScanOutcome::Crashed.should_count_as_failure());
    assert!(!ScanOutcome::LicenseRequired.should_count_as_failure());
    assert_eq!(
        ScanOutcome::from_token("timed_out"),
        Some(ScanOutcome::TimedOut)
    );

    assert!(CrashSeverity::MemoryCorruption.blocks_auto_retry());
    assert!(CrashSeverity::FatalSignal.blocks_auto_retry());
    assert!(!CrashSeverity::Recoverable.blocks_auto_retry());
    assert!(
        CrashSeverity::MemoryCorruption.severity_weight()
            > CrashSeverity::FatalSignal.severity_weight()
    );
}

#[test]
fn error_display_messages_are_chinese() {
    let err = SpecError::EmptyPluginId;
    assert_eq!(err.to_string(), "插件标识不能为空");

    let trans = SpecError::InvalidStateTransition {
        plugin_id: "synth-a".to_string(),
        from: QuarantineState::Active,
        to: QuarantineState::Probation,
    };
    assert!(trans.to_string().contains("不允许从状态"));

    let mismatch = SpecError::SignatureMismatch {
        plugin_id: "eq-b".to_string(),
        expected: "aaa".to_string(),
        actual: "bbb".to_string(),
    };
    assert!(mismatch.to_string().contains("签名不匹配"));
}

#[test]
fn fingerprint_validation_and_diffing() {
    let fp = sample_fp("comp1", "sha-1", "1.0.0");
    assert!(fp.validate().is_ok());

    let mut bad = fp.clone();
    bad.plugin_id = "   ".to_string();
    assert_eq!(bad.validate(), Err(SpecError::EmptyPluginId));

    let mut bad_size = fp.clone();
    bad_size.file_size_bytes = 0;
    assert!(matches!(
        bad_size.validate(),
        Err(SpecError::InvalidPluginMetadata(_))
    ));

    let same = fp.clone();
    let delta_same = fp.diff(&same);
    assert!(delta_same.is_identical());
    assert!(!delta_same.requires_full_rescan());

    let mut meta_changed = fp.clone();
    meta_changed.version = "1.0.1".to_string();
    let delta_meta = fp.diff(&meta_changed);
    assert!(!delta_meta.requires_full_rescan());
    assert!(delta_meta.requires_metadata_refresh());

    let mut bin_changed = fp.clone();
    bin_changed.binary_sha256 = "sha-2".to_string();
    let delta_bin = fp.diff(&bin_changed);
    assert!(delta_bin.requires_full_rescan());
}

#[test]
fn policy_validation_and_exponential_cooldown() {
    let policy = QuarantinePolicy::default();
    assert!(policy.validate().is_ok());
    assert_eq!(policy.compute_cooldown_ms(0), 0);
    assert_eq!(policy.compute_cooldown_ms(1), 60_000);
    assert_eq!(policy.compute_cooldown_ms(2), 120_000);
    assert_eq!(policy.compute_cooldown_ms(3), 240_000);
    assert_eq!(policy.compute_cooldown_ms(50), policy.max_cooldown_ms);

    let mut invalid = policy.clone();
    invalid.blacklist_after_crashes = 0;
    assert!(matches!(
        invalid.validate(),
        Err(SpecError::InvalidThreshold(_))
    ));

    let mut bad_backoff = policy;
    bad_backoff.backoff_multiplier_bps = 9_999;
    assert_eq!(
        bad_backoff.validate(),
        Err(SpecError::InvalidBackoffFactor(9_999))
    );
}

#[test]
fn cache_store_integrity_validity_and_touch() {
    let mut store = ScanCacheStore::new(1, 10_000, 16).ok();
    assert!(store.is_some());
    let Some(store) = store.as_mut() else {
        return;
    };

    let fp = sample_fp("reverb", "hash-rev-1", "2.1.0");
    let inserted = store.record_verified_scan(fp.clone(), 1_000, 120);
    assert!(inserted.is_ok());
    assert_eq!(store.len(), 1);

    let hit = store.check_and_touch(&fp, 5_000);
    assert_eq!(hit, Ok(CacheValidityStatus::FreshHit));
    assert_eq!(store.stats().total_hits, 1);

    let expired = store.check_and_touch(&fp, 12_000);
    assert_eq!(expired, Ok(CacheValidityStatus::ExpiredTtl));

    let mut modified_fp = fp.clone();
    modified_fp.binary_sha256 = "hash-rev-2".to_string();
    let sig_changed = store.check_and_touch(&modified_fp, 2_000);
    assert_eq!(sig_changed, Ok(CacheValidityStatus::SignatureChanged));

    let mut ver_fp = fp.clone();
    ver_fp.version = "2.2.0".to_string();
    let meta = store.check_and_touch(&ver_fp, 2_000);
    assert_eq!(meta, Ok(CacheValidityStatus::MetadataMismatch));

    let missing_fp = sample_fp("other", "hash-other", "1.0.0");
    assert_eq!(
        store.check_and_touch(&missing_fp, 2_000),
        Ok(CacheValidityStatus::MissingEntry)
    );
}

#[test]
fn cache_invalidation_pruning_and_compaction() {
    let Ok(mut store) = ScanCacheStore::new(1, 5_000, 3) else {
        return;
    };
    let fp1 = sample_fp("p1", "h1", "1.0");
    let fp2 = sample_fp("p2", "h2", "1.0");
    let fp3 = sample_fp("p3", "h3", "1.0");
    let fp4 = sample_fp("p4", "h4", "1.0");

    assert!(store.record_verified_scan(fp1.clone(), 100, 10).is_ok());
    assert!(store.record_verified_scan(fp2.clone(), 200, 10).is_ok());
    assert!(store.record_verified_scan(fp3.clone(), 300, 10).is_ok());
    assert_eq!(
        store.check_and_touch(&fp1, 400),
        Ok(CacheValidityStatus::FreshHit)
    );

    assert!(store.record_verified_scan(fp4, 500, 10).is_ok());
    assert_eq!(store.len(), 3);

    assert_eq!(store.invalidate_plugin("p1"), 1);
    assert_eq!(store.stats().invalidated_entries, 1);

    let pruned = store.prune_expired_and_invalid(600);
    assert_eq!(pruned, 1);
    assert_eq!(store.len(), 2);

    assert_eq!(store.compact_to_limit(1), Ok(1));
    assert_eq!(store.len(), 1);
}

#[test]
fn cache_snapshot_roundtrip_and_corruption_rejection() {
    let Ok(mut store) = ScanCacheStore::new(2, 60_000, 32) else {
        return;
    };
    let fp = sample_fp("delay-pro", "sha-delay", "3.0.1");
    assert!(store.record_verified_scan(fp.clone(), 10_000, 45).is_ok());

    let snapshot = store.export_snapshot();
    let restored = ScanCacheStore::import_snapshot(&snapshot);
    assert!(restored.is_ok());
    if let Ok(restored_store) = restored {
        assert_eq!(restored_store.len(), 1);
        assert_eq!(restored_store.schema_version(), 2);
        let key = ScanCacheKey::derive(&fp, 2);
        assert!(key.is_ok());
        if let Ok(k) = key {
            assert!(restored_store.get(k.as_str()).is_some());
        }
    }

    let bad_header = ScanCacheStore::import_snapshot("WRONG_HEADER");
    assert!(matches!(
        bad_header,
        Err(SpecError::SnapshotFormatError { line_number: 1, .. })
    ));

    let bad_entry =
        ScanCacheStore::import_snapshot("CACHE_SNAPSHOT_V1|schema=1|ttl=100|max=10\nENTRY|bad");
    assert!(matches!(
        bad_entry,
        Err(SpecError::SnapshotFormatError { line_number: 2, .. })
    ));
}

#[test]
fn crash_escalation_quarantine_to_blacklist() {
    let policy = QuarantinePolicy {
        quarantine_after_crashes: 1,
        blacklist_after_crashes: 3,
        ..QuarantinePolicy::default()
    };
    let Ok(mut registry) = BlacklistQuarantineRegistry::new(policy) else {
        return;
    };
    let fp = sample_fp("bad-eq", "sha-bad-1", "1.0.0");

    let e1 = registry.record_crash(
        fp.clone(),
        CrashSignalKind::OutOfMemory,
        ScanStage::AudioProbe,
        1_000,
        Some(137),
        true,
        "首次内存不足".to_string(),
    );
    assert!(e1.is_ok());
    assert_eq!(e1.map(|e| e.state), Ok(QuarantineState::Quarantined));

    let e2 = registry.record_crash(
        fp.clone(),
        CrashSignalKind::OutOfMemory,
        ScanStage::AudioProbe,
        200_000,
        Some(137),
        true,
        "第二次内存不足".to_string(),
    );
    assert_eq!(e2.map(|e| e.state), Ok(QuarantineState::Quarantined));

    let e3 = registry.record_crash(
        fp,
        CrashSignalKind::OutOfMemory,
        ScanStage::PluginInit,
        500_000,
        Some(137),
        true,
        "第三次崩溃升级黑名单".to_string(),
    );
    assert!(e3.is_ok());
    if let Ok(entry) = e3 {
        assert_eq!(entry.state, QuarantineState::Blacklisted);
        assert_eq!(entry.crash_count, 3);
        assert_eq!(entry.audit_trail.len(), 3);
    }
}

#[test]
fn memory_corruption_escalates_on_second_crash() {
    let Ok(mut registry) = BlacklistQuarantineRegistry::new(QuarantinePolicy::default()) else {
        return;
    };
    let fp = sample_fp("corrupt-synth", "sha-c1", "1.0.0");
    assert!(
        registry
            .record_crash(
                fp.clone(),
                CrashSignalKind::Segfault,
                ScanStage::EditorOpen,
                1_000,
                Some(139),
                true,
                "段错误".to_string()
            )
            .is_ok()
    );
    let second = registry.record_crash(
        fp,
        CrashSignalKind::Segfault,
        ScanStage::EditorOpen,
        500_000,
        Some(139),
        true,
        "再次段错误".to_string(),
    );
    assert_eq!(second.map(|e| e.state), Ok(QuarantineState::Blacklisted));
}

#[test]
fn incremental_scan_planning_respects_cache_and_quarantine() {
    let Ok(mut registry) = BlacklistQuarantineRegistry::new(QuarantinePolicy::default()) else {
        return;
    };
    let Ok(mut cache) = ScanCacheStore::from_policy(registry.policy()) else {
        return;
    };

    let fp_cached = sample_fp("cached-fx", "sha-1", "1.0.0");
    let fp_new = sample_fp("new-fx", "sha-2", "1.0.0");
    let fp_quarantined = sample_fp("q-fx", "sha-3", "1.0.0");
    let fp_stale = sample_fp("stale-fx", "sha-4", "1.0.0");
    let mut fp_meta = sample_fp("meta-fx", "sha-5", "1.0.0");

    assert!(
        cache
            .record_verified_scan(fp_cached.clone(), 1_000, 20)
            .is_ok()
    );
    assert!(cache.record_verified_scan(fp_stale, 1_000, 20).is_ok());
    assert!(
        cache
            .record_verified_scan(fp_meta.clone(), 1_000, 20)
            .is_ok()
    );
    fp_meta.version = "1.0.1".to_string();

    assert!(
        registry
            .record_crash(
                fp_quarantined.clone(),
                CrashSignalKind::WatchdogTimeout,
                ScanStage::PluginInit,
                1_000,
                None,
                true,
                "超时".to_string()
            )
            .is_ok()
    );

    let discovered = vec![fp_cached, fp_new, fp_quarantined, fp_meta];
    let plan = cache.plan_incremental_scan(&discovered, &registry, 2_000);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.cached_hits, vec!["cached-fx".to_string()]);
        assert_eq!(plan.needs_full_scan, vec!["new-fx".to_string()]);
        assert_eq!(plan.needs_metadata_refresh, vec!["meta-fx".to_string()]);
        assert_eq!(plan.skipped_quarantined, vec!["q-fx".to_string()]);
        assert_eq!(plan.stale_keys.len(), 1);
        assert_eq!(plan.cache_hit_rate_bps(), 3_333);

        let summary = ScanSessionSummary::from_plan(&plan, 2_000);
        assert_eq!(summary.discovered_count, 4);
        assert_eq!(summary.duration_ms(), 0);
    }
}

#[test]
fn safe_recovery_probation_promotion_and_fatal_guard() {
    let policy = QuarantinePolicy {
        quarantine_after_crashes: 1,
        blacklist_after_crashes: 3,
        base_cooldown_ms: 1_000,
        probation_pass_threshold: 2,
        allow_fatal_signal_auto_retry: false,
        ..QuarantinePolicy::default()
    };
    let Ok(mut registry) = BlacklistQuarantineRegistry::new(policy) else {
        return;
    };
    let Ok(mut cache) = ScanCacheStore::from_policy(registry.policy()) else {
        return;
    };

    let fp = sample_fp("recover-me", "sha-rec", "1.0.0");
    assert!(
        registry
            .record_crash(
                fp.clone(),
                CrashSignalKind::OutOfMemory,
                ScanStage::AudioProbe,
                1_000,
                None,
                true,
                "偶发 OOM".to_string()
            )
            .is_ok()
    );

    let probe_too_early = RecoveryProbeResult {
        plugin_id: fp.plugin_id.clone(),
        binary_sha256: fp.binary_sha256.clone(),
        probed_at_ms: 1_500,
        sandbox_mode: true,
        passed: true,
        duration_ms: 100,
        stage_reached: ScanStage::Teardown,
        crash_signal: None,
        memory_peak_kb: 20_000,
        note: "冷却未结束".to_string(),
    };
    let r_early =
        SafeRecoveryVerifier::apply_probe_result(&mut registry, &mut cache, &fp, &probe_too_early);
    assert_eq!(
        r_early.map(|r| r.decision),
        Ok(RecoveryGateDecision::KeepQuarantined)
    );

    let probe_pass_1 = RecoveryProbeResult {
        probed_at_ms: 2_500,
        ..probe_too_early.clone()
    };
    let r1 =
        SafeRecoveryVerifier::apply_probe_result(&mut registry, &mut cache, &fp, &probe_pass_1);
    assert_eq!(r1.map(|r| r.new_state), Ok(QuarantineState::Probation));

    let probe_pass_2 = RecoveryProbeResult {
        probed_at_ms: 3_500,
        ..probe_too_early
    };
    let r2 =
        SafeRecoveryVerifier::apply_probe_result(&mut registry, &mut cache, &fp, &probe_pass_2);
    assert!(r2.is_ok());
    if let Ok(report) = r2 {
        assert_eq!(report.decision, RecoveryGateDecision::AllowPromotion);
        assert_eq!(report.new_state, QuarantineState::Cleared);
    }
    assert_eq!(cache.len(), 1);

    let fp_fatal = sample_fp("fatal-pl", "sha-fatal", "1.0.0");
    assert!(
        registry
            .record_crash(
                fp_fatal.clone(),
                CrashSignalKind::Abort,
                ScanStage::PluginInit,
                1_000,
                Some(134),
                true,
                "SIGABRT".to_string()
            )
            .is_ok()
    );
    let gate_fatal = SafeRecoveryVerifier::evaluate_eligibility(
        &registry,
        &fp_fatal.plugin_id,
        &fp_fatal.binary_sha256,
        50_000,
    );
    assert_eq!(gate_fatal, Ok(RecoveryGateDecision::RequireUserOverride));

    assert!(
        registry
            .grant_user_override(&fp_fatal.plugin_id, 50_000, "用户批准沙盒复检".to_string())
            .is_ok()
    );
    let gate_after = SafeRecoveryVerifier::evaluate_eligibility(
        &registry,
        &fp_fatal.plugin_id,
        &fp_fatal.binary_sha256,
        50_000,
    );
    assert_eq!(gate_after, Ok(RecoveryGateDecision::HoldInProbation));
}

#[test]
fn scope_rules_upgrade_supersede_and_diagnostics() {
    let Ok(mut registry) = BlacklistQuarantineRegistry::new(QuarantinePolicy::default()) else {
        return;
    };
    let fp = sample_fp("upgrade-pl", "sha-old", "1.0.0");
    assert!(
        registry
            .record_crash(
                fp.clone(),
                CrashSignalKind::WatchdogTimeout,
                ScanStage::DynamicLoad,
                1_000,
                None,
                true,
                "加载挂起".to_string()
            )
            .is_ok()
    );

    assert!(matches!(
        registry.set_scope(&fp.plugin_id, BlacklistScope::VendorGlobal, 2_000),
        Err(SpecError::InvalidThreshold(_))
    ));
    assert!(
        registry
            .set_scope(&fp.plugin_id, BlacklistScope::BundleIdentifier, 2_000)
            .is_ok()
    );

    let diag = registry.build_diagnostics(2_000);
    assert_eq!(diag.total_tracked, 1);
    assert_eq!(diag.cooldown_active_count, 1);
    assert_eq!(diag.by_scope.get("bundle_identifier"), Some(&1));

    let upgraded = sample_fp("upgrade-pl", "sha-new", "1.1.0");
    assert_eq!(registry.supersede_on_upgrade(&upgraded, 3_000), Ok(true));
    assert_eq!(
        registry.get("upgrade-pl").map(|e| e.state),
        Some(QuarantineState::Superseded)
    );

    assert!(
        registry
            .manual_reset("upgrade-pl", 4_000, "手动重置".to_string())
            .is_ok()
    );
    assert_eq!(
        registry.get("upgrade-pl").map(|e| e.state),
        Some(QuarantineState::Cleared)
    );
}

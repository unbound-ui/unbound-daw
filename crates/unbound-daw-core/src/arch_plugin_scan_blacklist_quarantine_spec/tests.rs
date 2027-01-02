use super::{
    BinaryFingerprint, BlacklistSeverity, CrashSignalKind, IncrementalDecision,
    IncrementalMatchMode, PluginDescriptorSummary, PluginFormat, PluginScanQuarantineEngine,
    PluginScanSpecConfig, QuarantineLifecycleState, RetestCommand, ScanFailureKind,
    ScanTriggerSource, SpecError, SpecRegistry, SubprocessProbeOutcome, TargetArch,
};
use std::collections::{BTreeMap, BTreeSet};

fn make_sha256(seed_hex_char: char) -> String {
    let mut s = String::with_capacity(64);
    for _ in 0..64 {
        s.push(seed_hex_char);
    }
    s
}

fn make_header_hash(seed_hex_char: char) -> String {
    let mut s = String::with_capacity(32);
    for _ in 0..32 {
        s.push(seed_hex_char);
    }
    s
}

fn sample_fingerprint(
    path: &str,
    format: PluginFormat,
    arch: TargetArch,
    version: &str,
    hash_char: char,
    mtime_ms: u64,
    size_bytes: u64,
) -> BinaryFingerprint {
    BinaryFingerprint {
        plugin_path: String::from(path),
        format,
        arch,
        file_size_bytes: size_bytes,
        mtime_epoch_ms: mtime_ms,
        header_hash_hex: make_header_hash(hash_char),
        content_sha256_hex: make_sha256(hash_char),
        bundle_version: String::from(version),
        host_abi_revision: 12,
    }
}

fn sample_descriptor(uid: &str, name: &str) -> PluginDescriptorSummary {
    PluginDescriptorSummary {
        plugin_uid: String::from(uid),
        display_name: String::from(name),
        vendor: String::from("Unbound Labs"),
        category: String::from("Dynamics"),
        audio_input_channels: 2,
        audio_output_channels: 2,
        supports_midi: true,
        latency_samples: 64,
        is_64bit_float_capable: true,
    }
}

#[test]
fn builtin_presets_and_registry_validate_cleanly() {
    let registry = match SpecRegistry::with_builtin_presets() {
        Ok(reg) => reg,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(registry.validate_all().is_ok());
    let ids = registry.list_spec_ids();
    assert_eq!(ids.len(), 4);
    assert!(ids.contains("arch-w99-standard-studio"));
    assert!(ids.contains("arch-w99-strict-live-stage"));
    assert!(ids.contains("arch-w99-fast-incremental-dev"));
    assert!(ids.contains("arch-w99-forensic-audit"));

    let digest_a = registry.registry_digest_u64();
    let digest_b = registry.registry_digest_u64();
    assert_eq!(digest_a, digest_b);
    assert_ne!(digest_a, 0);

    let mut dup_reg = registry.clone();
    let dup_err = dup_reg.register(PluginScanSpecConfig::standard_studio_preset());
    assert!(matches!(dup_err, Err(SpecError::DuplicateEntry(_))));
}

#[test]
fn fingerprint_validation_rejects_bad_paths_and_hashes() {
    let mut bad_ext = sample_fingerprint(
        "/Library/Audio/Plug-Ins/VST3/Comp.dll",
        PluginFormat::Vst3,
        TargetArch::X86_64,
        "1.0.0",
        'a',
        1_700_000_000_000,
        512_000,
    );
    assert!(matches!(
        bad_ext.validate(),
        Err(SpecError::InvalidPathFormat { .. })
    ));

    bad_ext.plugin_path = String::from("/Library/Audio/Plug-Ins/VST3/Comp.vst3");
    bad_ext.content_sha256_hex = String::from("zzzz");
    assert!(matches!(
        bad_ext.validate(),
        Err(SpecError::InvalidHashFormat { .. })
    ));

    bad_ext.content_sha256_hex = make_sha256('a');
    bad_ext.file_size_bytes = 0;
    assert!(matches!(
        bad_ext.validate(),
        Err(SpecError::InvalidRange { .. })
    ));
}

#[test]
fn incremental_cache_skips_unchanged_and_detects_drift_or_upgrade() {
    let config = PluginScanSpecConfig::standard_studio_preset();
    let mut engine = match PluginScanQuarantineEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    let fp_v1 = sample_fingerprint(
        "/opt/plugins/eq.clap",
        PluginFormat::Clap,
        TargetArch::X86_64,
        "1.2.0",
        '1',
        1_700_000_100_000,
        2_048_000,
    );
    let now = 1_700_000_200_000;

    let dec_new = engine.evaluate_incremental_decision("eq.clap", &fp_v1, now, false);
    assert_eq!(dec_new, Ok(IncrementalDecision::RescanNewPlugin));

    assert!(
        engine
            .begin_subprocess_probe(
                "eq.clap",
                fp_v1.clone(),
                ScanTriggerSource::StartupIncremental,
                now
            )
            .is_ok()
    );
    assert!(
        engine
            .record_probe_outcome(
                "eq.clap",
                SubprocessProbeOutcome::Succeeded {
                    descriptor: sample_descriptor("com.unbound.eq", "Pro EQ"),
                    elapsed_ms: 140,
                    peak_memory_mb: 120,
                    worker_pid: 4001,
                },
                ScanTriggerSource::StartupIncremental,
                now + 140,
            )
            .is_ok()
    );

    let mut fp_within_skew = fp_v1.clone();
    fp_within_skew.mtime_epoch_ms += 1_500;
    let dec_hit =
        engine.evaluate_incremental_decision("eq.clap", &fp_within_skew, now + 5_000, false);
    assert_eq!(dec_hit, Ok(IncrementalDecision::SkipUnchangedCacheHit));

    let mut fp_mtime_drifted = fp_v1.clone();
    fp_mtime_drifted.mtime_epoch_ms += 5_000;
    let dec_drift =
        engine.evaluate_incremental_decision("eq.clap", &fp_mtime_drifted, now + 5_000, false);
    assert_eq!(dec_drift, Ok(IncrementalDecision::RescanMetadataDrifted));

    let mut fp_header_changed = fp_v1.clone();
    fp_header_changed.header_hash_hex = make_header_hash('9');
    let dec_hash =
        engine.evaluate_incremental_decision("eq.clap", &fp_header_changed, now + 5_000, false);
    assert_eq!(dec_hash, Ok(IncrementalDecision::RescanHashMismatch));

    let fp_v2 = sample_fingerprint(
        "/opt/plugins/eq.clap",
        PluginFormat::Clap,
        TargetArch::X86_64,
        "1.3.0",
        '2',
        1_700_000_300_000,
        2_100_000,
    );
    let dec_upgrade = engine.evaluate_incremental_decision("eq.clap", &fp_v2, now + 10_000, false);
    assert_eq!(dec_upgrade, Ok(IncrementalDecision::RescanBinaryUpgraded));
}

#[test]
fn crash_and_timeout_auto_quarantine_then_escalate_to_permanent() {
    let mut config = PluginScanSpecConfig::standard_studio_preset();
    config.quarantine_policy.auto_blacklist_crash_threshold = 1;
    config.quarantine_policy.auto_blacklist_timeout_threshold = 2;
    config.quarantine_policy.permanent_block_threshold = 3;

    let mut engine = match PluginScanQuarantineEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    let fp_crash = sample_fingerprint(
        "/opt/plugins/crash_synth.vst3",
        PluginFormat::Vst3,
        TargetArch::X86_64,
        "2.0.1",
        'c',
        1_700_000_100_000,
        8_192_000,
    );
    let t0 = 1_700_001_000_000;

    assert!(
        engine
            .begin_subprocess_probe(
                "crash_synth",
                fp_crash.clone(),
                ScanTriggerSource::StartupIncremental,
                t0
            )
            .is_ok()
    );
    let ev1 = engine.record_probe_outcome(
        "crash_synth",
        SubprocessProbeOutcome::Failed {
            failure_kind: ScanFailureKind::SubprocessSignalCrash(CrashSignalKind::SigSegv),
            elapsed_ms: 420,
            peak_memory_mb: 310,
            worker_pid: 5101,
            diagnostic_summary: String::from("初始化音频总线时发生空指针解引用"),
        },
        ScanTriggerSource::StartupIncremental,
        t0 + 420,
    );
    let ev1 = match ev1 {
        Ok(ev) => ev,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(ev1.to_state, QuarantineLifecycleState::QuarantinedAuto);

    let dec_cool =
        engine.evaluate_incremental_decision("crash_synth", &fp_crash, t0 + 10_000, false);
    assert_eq!(
        dec_cool,
        Ok(IncrementalDecision::SkipActiveQuarantineCooldown)
    );

    let after_cooldown = t0 + 86_400_000 + 5_000;
    let dec_expired =
        engine.evaluate_incremental_decision("crash_synth", &fp_crash, after_cooldown, false);
    assert_eq!(
        dec_expired,
        Ok(IncrementalDecision::RescanQuarantineExpired)
    );

    assert!(
        engine
            .begin_subprocess_probe(
                "crash_synth",
                fp_crash.clone(),
                ScanTriggerSource::QuarantineRecoveryProbe,
                after_cooldown
            )
            .is_ok()
    );
    assert!(
        engine
            .record_probe_outcome(
                "crash_synth",
                SubprocessProbeOutcome::Failed {
                    failure_kind: ScanFailureKind::SubprocessTimeout,
                    elapsed_ms: 9_500,
                    peak_memory_mb: 256,
                    worker_pid: 5102,
                    diagnostic_summary: String::from("扫描子进程心跳超时无响应"),
                },
                ScanTriggerSource::QuarantineRecoveryProbe,
                after_cooldown + 9_500,
            )
            .is_ok()
    );

    let t2 = after_cooldown + 86_400_000 + 20_000;
    assert!(
        engine
            .begin_subprocess_probe(
                "crash_synth",
                fp_crash.clone(),
                ScanTriggerSource::QuarantineRecoveryProbe,
                t2
            )
            .is_ok()
    );
    let ev3 = engine.record_probe_outcome(
        "crash_synth",
        SubprocessProbeOutcome::Failed {
            failure_kind: ScanFailureKind::SubprocessSignalCrash(CrashSignalKind::SigAbrt),
            elapsed_ms: 300,
            peak_memory_mb: 190,
            worker_pid: 5103,
            diagnostic_summary: String::from("堆破坏触发中止信号"),
        },
        ScanTriggerSource::QuarantineRecoveryProbe,
        t2 + 300,
    );
    let ev3 = match ev3 {
        Ok(ev) => ev,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(ev3.to_state, QuarantineLifecycleState::QuarantinedPermanent);

    let reasons = engine.quarantined_failure_reasons();
    let reason_text = match reasons.get("crash_synth") {
        Some(text) => text,
        None => {
            assert!(false);
            return;
        }
    };
    assert!(reason_text.contains("SIGABRT"));
    assert!(reason_text.contains("堆破坏触发中止信号"));
}

#[test]
fn binary_upgrade_clears_quarantine_and_triggers_automatic_rescan() {
    let config = PluginScanSpecConfig::standard_studio_preset();
    let mut engine = match PluginScanQuarantineEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    let fp_v1 = sample_fingerprint(
        "/Library/Audio/Plug-Ins/Components/Verb.component",
        PluginFormat::Au,
        TargetArch::X86_64,
        "1.0.0",
        'a',
        1_700_000_000_000,
        4_000_000,
    );
    let t0 = 1_700_002_000_000;

    assert!(
        engine
            .begin_subprocess_probe(
                "verb.au",
                fp_v1.clone(),
                ScanTriggerSource::StartupIncremental,
                t0
            )
            .is_ok()
    );
    assert!(
        engine
            .record_probe_outcome(
                "verb.au",
                SubprocessProbeOutcome::Failed {
                    failure_kind: ScanFailureKind::SubprocessSignalCrash(
                        CrashSignalKind::AccessViolation
                    ),
                    elapsed_ms: 210,
                    peak_memory_mb: 180,
                    worker_pid: 6001,
                    diagnostic_summary: String::from("旧版本加载卷积脉冲越界"),
                },
                ScanTriggerSource::StartupIncremental,
                t0 + 210,
            )
            .is_ok()
    );

    let fp_v2 = sample_fingerprint(
        "/Library/Audio/Plug-Ins/Components/Verb.component",
        PluginFormat::Au,
        TargetArch::X86_64,
        "1.1.0",
        'b',
        1_700_003_000_000,
        4_250_000,
    );
    let dec = engine.evaluate_incremental_decision("verb.au", &fp_v2, t0 + 10_000, false);
    assert_eq!(dec, Ok(IncrementalDecision::RescanBinaryUpgraded));

    assert!(
        engine
            .begin_subprocess_probe(
                "verb.au",
                fp_v2,
                ScanTriggerSource::BinaryUpgradeDetected,
                t0 + 10_500
            )
            .is_ok()
    );
    let ev_ok = engine.record_probe_outcome(
        "verb.au",
        SubprocessProbeOutcome::Succeeded {
            descriptor: sample_descriptor("com.unbound.verb", "Hall Verb"),
            elapsed_ms: 190,
            peak_memory_mb: 160,
            worker_pid: 6002,
        },
        ScanTriggerSource::BinaryUpgradeDetected,
        t0 + 10_690,
    );
    let ev_ok = match ev_ok {
        Ok(ev) => ev,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(ev_ok.to_state, QuarantineLifecycleState::VerifiedActive);
    let loadable = engine.query_loadable_plugins();
    assert!(loadable.contains_key("verb.au"));
}

#[test]
fn user_forced_retest_probation_and_whitelist_state_machine() {
    let config = PluginScanSpecConfig::standard_studio_preset();
    let mut engine = match PluginScanQuarantineEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    let fp = sample_fingerprint(
        "/opt/plugins/vintage_tape.vst3",
        PluginFormat::Vst3,
        TargetArch::X86_64,
        "3.4.0",
        'd',
        1_700_000_000_000,
        6_400_000,
    );
    let t0 = 1_700_005_000_000;

    assert!(
        engine
            .begin_subprocess_probe(
                "vintage_tape",
                fp.clone(),
                ScanTriggerSource::StartupIncremental,
                t0
            )
            .is_ok()
    );
    assert!(
        engine
            .record_probe_outcome(
                "vintage_tape",
                SubprocessProbeOutcome::Failed {
                    failure_kind: ScanFailureKind::SubprocessSignalCrash(CrashSignalKind::SigBus),
                    elapsed_ms: 180,
                    peak_memory_mb: 240,
                    worker_pid: 7001,
                    diagnostic_summary: String::from("未对齐内存读取引发总线异常"),
                },
                ScanTriggerSource::StartupIncremental,
                t0 + 180,
            )
            .is_ok()
    );

    let req_ev = engine.apply_retest_command(
        "vintage_tape",
        RetestCommand::RequestUserForceRetest,
        "用户已更新系统音频驱动并要求强制重测",
        t0 + 1_000,
    );
    assert!(req_ev.is_ok());

    assert!(
        engine
            .begin_subprocess_probe(
                "vintage_tape",
                fp.clone(),
                ScanTriggerSource::UserForcedRetest,
                t0 + 2_000
            )
            .is_ok()
    );
    let probe1 = engine.record_probe_outcome(
        "vintage_tape",
        SubprocessProbeOutcome::Succeeded {
            descriptor: sample_descriptor("com.unbound.tape", "Vintage Tape"),
            elapsed_ms: 230,
            peak_memory_mb: 200,
            worker_pid: 7002,
        },
        ScanTriggerSource::UserForcedRetest,
        t0 + 2_230,
    );
    let probe1 = match probe1 {
        Ok(ev) => ev,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(probe1.to_state, QuarantineLifecycleState::ProbationRetest);

    let early_approve = engine.apply_retest_command(
        "vintage_tape",
        RetestCommand::ApproveAfterCleanProbe,
        "提前申请转正",
        t0 + 3_000,
    );
    assert!(matches!(early_approve, Err(SpecError::PolicyConflict(_))));

    let wl_ev = engine.apply_retest_command(
        "vintage_tape",
        RetestCommand::PromoteToWhitelist,
        "混音工程紧急依赖该磁带插件，用户确认强制白名单放行",
        t0 + 3_500,
    );
    let wl_ev = match wl_ev {
        Ok(ev) => ev,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(wl_ev.to_state, QuarantineLifecycleState::WhitelistedForced);
    assert!(engine.query_loadable_plugins().contains_key("vintage_tape"));

    let revoke_ev = engine.apply_retest_command(
        "vintage_tape",
        RetestCommand::RevokeWhitelistToQuarantine,
        "白名单运行期间再次出现爆音，撤销放行",
        t0 + 4_500,
    );
    let revoke_ev = match revoke_ev {
        Ok(ev) => ev,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(
        revoke_ev.to_state,
        QuarantineLifecycleState::QuarantinedAuto
    );
    assert!(!engine.query_loadable_plugins().contains_key("vintage_tape"));
}

#[test]
fn batch_scan_plan_timeout_detection_and_missing_reconciliation() {
    let mut config = PluginScanSpecConfig::standard_studio_preset();
    config.subprocess_guard.max_concurrent_workers = 2;
    config.cache_policy.match_mode = IncrementalMatchMode::FullContentSha256;

    let mut engine = match PluginScanQuarantineEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    let t0 = 1_700_010_000_000;
    let fp_a = sample_fingerprint(
        "/opt/plugins/a.clap",
        PluginFormat::Clap,
        TargetArch::X86_64,
        "1.0.0",
        'a',
        t0,
        1_000_000,
    );
    let fp_b = sample_fingerprint(
        "/opt/plugins/b.vst3",
        PluginFormat::Vst3,
        TargetArch::X86_64,
        "1.0.0",
        'b',
        t0,
        1_200_000,
    );
    let fp_c = sample_fingerprint(
        "/opt/plugins/c.component",
        PluginFormat::Au,
        TargetArch::X86_64,
        "1.0.0",
        'c',
        t0,
        1_400_000,
    );

    let mut candidates = BTreeMap::new();
    candidates.insert(String::from("a.clap"), fp_a.clone());
    candidates.insert(String::from("b.vst3"), fp_b.clone());
    candidates.insert(String::from("c.au"), fp_c.clone());

    let mut forced = BTreeSet::new();
    forced.insert(String::from("c.au"));

    let plan_res = engine.build_scan_plan(&candidates, t0 + 1_000, &forced);
    let (items, summary) = match plan_res {
        Ok(v) => v,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(summary.total_candidates, 3);
    assert_eq!(summary.scheduled_new, 3);
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].plugin_key, "a.clap");
    assert_eq!(summary.estimated_worst_case_ms, 19_000);

    assert!(
        engine
            .begin_subprocess_probe("a.clap", fp_a, ScanTriggerSource::StartupIncremental, t0)
            .is_ok()
    );
    assert!(
        engine
            .begin_subprocess_probe(
                "b.vst3",
                fp_b,
                ScanTriggerSource::StartupIncremental,
                t0 + 100
            )
            .is_ok()
    );
    let slot_err = engine.begin_subprocess_probe(
        "c.au",
        fp_c,
        ScanTriggerSource::StartupIncremental,
        t0 + 200,
    );
    assert!(matches!(slot_err, Err(SpecError::QuotaExceeded { .. })));

    let timed_out = engine.detect_timed_out_workers(t0 + 9_500);
    assert_eq!(timed_out, vec![String::from("a.clap")]);

    assert!(
        engine
            .record_probe_outcome(
                "a.clap",
                SubprocessProbeOutcome::Succeeded {
                    descriptor: sample_descriptor("com.unbound.a", "Plugin A"),
                    elapsed_ms: 90,
                    peak_memory_mb: 100,
                    worker_pid: 8001,
                },
                ScanTriggerSource::StartupIncremental,
                t0 + 9_550,
            )
            .is_ok()
    );
    assert!(
        engine
            .record_probe_outcome(
                "b.vst3",
                SubprocessProbeOutcome::Succeeded {
                    descriptor: sample_descriptor("com.unbound.b", "Plugin B"),
                    elapsed_ms: 110,
                    peak_memory_mb: 110,
                    worker_pid: 8002,
                },
                ScanTriggerSource::StartupIncremental,
                t0 + 9_600,
            )
            .is_ok()
    );

    let mut discovered = BTreeSet::new();
    discovered.insert(String::from("a.clap"));
    let retired_events = engine.reconcile_missing_binaries(&discovered, t0 + 12_000);
    assert_eq!(retired_events.len(), 1);
    assert_eq!(retired_events[0].plugin_key, "b.vst3");
    assert_eq!(
        retired_events[0].to_state,
        QuarantineLifecycleState::RetiredMissing
    );

    let report = engine.audit_report(t0 + 12_000);
    assert_eq!(report.total_plugins, 2);
    assert_eq!(report.verified_active, 1);
    assert_eq!(report.retired_missing, 1);
    assert_eq!(
        report.format_breakdown.get(&PluginFormat::Clap),
        Some(&1usize)
    );
    assert_eq!(
        report.format_breakdown.get(&PluginFormat::Vst3),
        Some(&1usize)
    );
}

#[test]
fn strict_live_stage_blocks_whitelist_override_and_memory_limit_quarantines() {
    let config = PluginScanSpecConfig::strict_live_stage_preset();
    let mut engine = match PluginScanQuarantineEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    let fp = sample_fingerprint(
        "/opt/plugins/heavy_sampler.vst3",
        PluginFormat::Vst3,
        TargetArch::Aarch64,
        "4.0.0",
        'e',
        1_700_020_000_000,
        12_000_000,
    );
    let t0 = 1_700_020_100_000;

    assert!(
        engine
            .begin_subprocess_probe(
                "heavy_sampler",
                fp,
                ScanTriggerSource::StartupIncremental,
                t0
            )
            .is_ok()
    );
    let mem_ev = engine.record_probe_outcome(
        "heavy_sampler",
        SubprocessProbeOutcome::Succeeded {
            descriptor: sample_descriptor("com.unbound.heavy", "Heavy Sampler"),
            elapsed_ms: 850,
            peak_memory_mb: 1_536,
            worker_pid: 9001,
        },
        ScanTriggerSource::StartupIncremental,
        t0 + 850,
    );
    let mem_ev = match mem_ev {
        Ok(ev) => ev,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(mem_ev.to_state, QuarantineLifecycleState::QuarantinedAuto);
    let rec = match engine.record("heavy_sampler") {
        Some(r) => r,
        None => {
            assert!(false);
            return;
        }
    };
    assert_eq!(rec.severity, Some(BlacklistSeverity::HardCrash));

    let deny_wl = engine.apply_retest_command(
        "heavy_sampler",
        RetestCommand::PromoteToWhitelist,
        "尝试现场演出强行放行",
        t0 + 2_000,
    );
    assert!(matches!(deny_wl, Err(SpecError::PolicyConflict(_))));
}

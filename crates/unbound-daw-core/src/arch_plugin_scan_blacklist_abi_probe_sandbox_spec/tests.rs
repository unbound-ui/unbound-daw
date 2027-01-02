use super::{
    AbiSignature, BlacklistReason, BlacklistScope, PluginBinaryIdentity, PluginFormat,
    PluginScanError, PluginScanSandboxManager, PluginScanStatus, ProbeExecutionOutcome,
    ProbeVerdict, SandboxIsolationProfile, SandboxPolicyConfig,
};

fn sample_identity(id: &str, hash: &str) -> PluginBinaryIdentity {
    PluginBinaryIdentity {
        plugin_id: id.to_string(),
        format: PluginFormat::Vst3,
        binary_path: format!("/opt/plugins/{id}.vst3"),
        version_label: "1.2.0".to_string(),
        file_size_bytes: 2_048_576,
        content_hash_hex: hash.to_string(),
        last_modified_ms: 1_000,
        expected_abi_major: 3,
    }
}

fn sample_abi(major: u16) -> AbiSignature {
    AbiSignature {
        major,
        minor: 7,
        patch: 1,
        host_pointer_bits: 64,
        calling_abi_tag: "c-vst3".to_string(),
        symbol_digest_hex: "deadbeef01234567".to_string(),
    }
}

fn new_manager() -> PluginScanSandboxManager {
    let cfg = SandboxPolicyConfig {
        max_consecutive_failures: 3,
        default_cooldown_ms: 10_000,
        max_backoff_ms: 60_000,
        max_concurrent_probes: 2,
        min_rescan_interval_ms: 2_000,
        auto_unban_on_hash_change: true,
        max_history_per_plugin: 4,
        default_profile: SandboxIsolationProfile::default(),
    };
    PluginScanSandboxManager::new(cfg).ok().unwrap_or_else(|| {
        let fallback = SandboxPolicyConfig::default();
        match PluginScanSandboxManager::new(fallback) {
            Ok(m) => m,
            Err(_) => loop {},
        }
    })
}

#[test]
fn config_and_profile_reject_unsafe_relaxations() {
    let mut bad_profile = SandboxIsolationProfile::default();
    bad_profile.allow_network = true;
    let err = bad_profile.validate();
    assert!(matches!(err, Err(PluginScanError::InvalidConfig(_))));
    if let Err(e) = err {
        assert!(e.to_string().contains("沙箱配置无效"));
    }

    let mut bad_cfg = SandboxPolicyConfig::default();
    bad_cfg.max_consecutive_failures = 0;
    assert!(matches!(
        PluginScanSandboxManager::new(bad_cfg),
        Err(PluginScanError::InvalidConfig(_))
    ));
}

#[test]
fn happy_path_register_queue_probe_verify() {
    let mut mgr = new_manager();
    let id = "org.unbound.eq";
    assert!(
        mgr.register_plugin(sample_identity(id, "aabbccdd11223344"), 100)
            .is_ok()
    );
    assert!(mgr.queue_probe(id, 110).is_ok());
    let ctx = mgr.begin_probe(id, "p-001".to_string(), 120, None);
    assert!(ctx.is_ok());
    assert_eq!(mgr.active_probe_count(), 1);

    let outcome = ProbeExecutionOutcome::Passed {
        abi_signature: sample_abi(3),
        observed_latency_ms: 150,
        peak_memory_mb: 128,
        exported_plugin_count: 1,
    };
    let rec = mgr.complete_probe(id, outcome, 270);
    assert!(rec.is_ok());
    if let Ok(r) = rec {
        assert_eq!(r.verdict, ProbeVerdict::Verified);
    }
    assert_eq!(mgr.active_probe_count(), 0);
    let stored = mgr.get_record(id);
    assert_eq!(stored.map(|r| r.status), Some(PluginScanStatus::Verified));
}

#[test]
fn repeated_crash_triggers_auto_blacklist_and_rescan_unban() {
    let mut mgr = new_manager();
    let id = "org.unbound.unstable";
    assert!(
        mgr.register_plugin(sample_identity(id, "1122334455667788"), 1_000)
            .is_ok()
    );

    for attempt in 0..3u64 {
        let base = 1_100 + attempt * 500;
        assert!(mgr.queue_probe(id, base).is_ok());
        assert!(
            mgr.begin_probe(id, format!("crash-{attempt}"), base + 10, None)
                .is_ok()
        );
        let outcome = ProbeExecutionOutcome::Crashed {
            signal_code: 11,
            crash_reason: "段错误".to_string(),
        };
        let done = mgr.complete_probe(id, outcome, base + 20);
        assert!(done.is_ok());
    }

    let rec = mgr.get_record(id);
    assert_eq!(rec.map(|r| r.status), Some(PluginScanStatus::Blacklisted));
    assert!(mgr.queue_probe(id, 3_000).is_err());

    let too_early = mgr.request_rescan(id, 5_000, false);
    assert!(matches!(
        too_early,
        Err(PluginScanError::CooldownNotElapsed { .. })
    ));

    let rescan_ok = mgr.request_rescan(id, 13_000, false);
    assert!(rescan_ok.is_ok());
    assert_eq!(
        mgr.get_record(id).map(|r| r.status),
        Some(PluginScanStatus::RescanPending)
    );

    assert!(
        mgr.begin_probe(id, "rescan-1".to_string(), 13_100, None)
            .is_ok()
    );
    let pass = ProbeExecutionOutcome::Passed {
        abi_signature: sample_abi(3),
        observed_latency_ms: 80,
        peak_memory_mb: 96,
        exported_plugin_count: 1,
    };
    assert!(mgr.complete_probe(id, pass, 13_180).is_ok());
    assert_eq!(
        mgr.get_record(id).map(|r| r.status),
        Some(PluginScanStatus::UnbannedVerified)
    );
    assert!(
        mgr.get_record(id)
            .and_then(|r| r.blacklist_entry.as_ref())
            .is_none()
    );
}

#[test]
fn fatal_policy_violation_requires_manual_override_for_rescan() {
    let mut mgr = new_manager();
    let id = "org.unbound.rogue";
    assert!(
        mgr.register_plugin(sample_identity(id, "9988776655443322"), 100)
            .is_ok()
    );
    assert!(mgr.queue_probe(id, 110).is_ok());
    assert!(mgr.begin_probe(id, "sec-1".to_string(), 120, None).is_ok());

    let violation = ProbeExecutionOutcome::PolicyViolation {
        violation_code: "NET_CONNECT".to_string(),
        detail: "试图发起外网连接".to_string(),
    };
    let done = mgr.complete_probe(id, violation, 140);
    assert!(done.is_ok());
    if let Ok(r) = done {
        assert_eq!(r.verdict, ProbeVerdict::FatalQuarantine);
    }

    let auto_rescan = mgr.request_rescan(id, 999_999, false);
    assert!(matches!(
        auto_rescan,
        Err(PluginScanError::ManualOverrideRequired(_))
    ));
    assert!(mgr.request_rescan(id, 999_999, true).is_ok());
}

#[test]
fn concurrent_probe_limit_and_duplicate_probe_id_are_enforced() {
    let mut mgr = new_manager();
    assert!(
        mgr.register_plugin(sample_identity("p.a", "aaaa1111bbbb2222"), 10)
            .is_ok()
    );
    assert!(
        mgr.register_plugin(sample_identity("p.b", "cccc3333dddd4444"), 10)
            .is_ok()
    );
    assert!(
        mgr.register_plugin(sample_identity("p.c", "eeee5555ffff6666"), 10)
            .is_ok()
    );

    assert!(mgr.queue_probe("p.a", 20).is_ok());
    assert!(mgr.queue_probe("p.b", 20).is_ok());
    assert!(mgr.queue_probe("p.c", 20).is_ok());

    assert!(
        mgr.begin_probe("p.a", "dup-id".to_string(), 30, None)
            .is_ok()
    );
    let dup = mgr.begin_probe("p.b", "dup-id".to_string(), 31, None);
    assert!(matches!(dup, Err(PluginScanError::DuplicateProbeId(_))));

    assert!(
        mgr.begin_probe("p.b", "ok-id-2".to_string(), 32, None)
            .is_ok()
    );
    let over = mgr.begin_probe("p.c", "ok-id-3".to_string(), 33, None);
    assert!(matches!(
        over,
        Err(PluginScanError::ConcurrentProbeLimitReached {
            active: 2,
            limit: 2
        })
    ));
}

#[test]
fn hash_change_auto_resets_exact_hash_blacklist_but_preserves_all_versions_block() {
    let mut mgr = new_manager();
    let id_a = "org.unbound.hashchange";
    let mut ident_a = sample_identity(id_a, "1010101010101010");
    assert!(mgr.register_plugin(ident_a.clone(), 100).is_ok());
    assert!(mgr.queue_probe(id_a, 110).is_ok());
    assert!(
        mgr.begin_probe(id_a, "abi-bad".to_string(), 120, None)
            .is_ok()
    );
    let bad_abi = ProbeExecutionOutcome::AbiMismatch {
        expected_major: 3,
        actual_major: 2,
        detail: "不兼容旧版接口".to_string(),
    };
    assert!(mgr.complete_probe(id_a, bad_abi, 150).is_ok());
    assert_eq!(
        mgr.get_record(id_a).map(|r| r.status),
        Some(PluginScanStatus::Blacklisted)
    );

    ident_a.content_hash_hex = "2020202020202020".to_string();
    let unlocked = mgr.update_binary_identity(ident_a, 200);
    assert_eq!(unlocked, Ok(true));
    assert_eq!(
        mgr.get_record(id_a).map(|r| r.status),
        Some(PluginScanStatus::RescanPending)
    );

    let id_b = "org.unbound.globalban";
    let mut ident_b = sample_identity(id_b, "3030303030303030");
    assert!(mgr.register_plugin(ident_b.clone(), 100).is_ok());
    assert!(
        mgr.manual_blacklist(
            id_b,
            BlacklistScope::PluginIdAllVersions,
            "存在已知严重漏洞".to_string(),
            120
        )
        .is_ok()
    );
    ident_b.content_hash_hex = "4040404040404040".to_string();
    let unlocked_b = mgr.update_binary_identity(ident_b.clone(), 200);
    assert_eq!(unlocked_b, Ok(false));
    assert!(mgr.check_blacklist_match(&ident_b).is_some());
}

#[test]
fn summary_and_state_digest_are_deterministic() {
    let mut mgr = new_manager();
    assert!(
        mgr.register_plugin(sample_identity("z.plugin", "abcdef0123456789"), 10)
            .is_ok()
    );
    assert!(
        mgr.register_plugin(sample_identity("a.plugin", "0123456789abcdef"), 10)
            .is_ok()
    );
    assert!(
        mgr.manual_blacklist(
            "a.plugin",
            BlacklistScope::PluginIdVersion,
            "测试封禁".to_string(),
            20
        )
        .is_ok()
    );

    let summary_1 = mgr.build_summary(1_000);
    let summary_2 = mgr.build_summary(1_000);
    assert_eq!(summary_1, summary_2);
    assert_eq!(summary_1.total_plugins, 2);
    assert_eq!(
        summary_1
            .blacklist_reason_counts
            .get(&BlacklistReason::ManualBlock),
        Some(&1)
    );
    assert_eq!(summary_1.state_digest_hex.len(), 16);
}

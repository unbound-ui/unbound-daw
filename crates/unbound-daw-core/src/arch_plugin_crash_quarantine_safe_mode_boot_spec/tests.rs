use super::*;

fn pid(raw: &str) -> PluginId {
    match PluginId::new(raw) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "构造测试插件标识失败：{}", err);
            loop {}
        }
    }
}

fn core_plugin(id: &str, fp: &str) -> PluginDescriptor {
    PluginDescriptor {
        id: pid(id),
        display_name: format!("核心模块 {}", id),
        vendor: "Unbound Audio".to_string(),
        version: "1.0.0".to_string(),
        kind: PluginKind::CoreBuiltIn,
        fingerprint: fp.to_string(),
        critical_for_audio_engine: true,
    }
}

fn optional_first_party_plugin(id: &str) -> PluginDescriptor {
    PluginDescriptor {
        id: pid(id),
        display_name: format!("官方扩展 {}", id),
        vendor: "Unbound Audio".to_string(),
        version: "1.2.0".to_string(),
        kind: PluginKind::FirstPartyOptional,
        fingerprint: format!("fp-{}", id),
        critical_for_audio_engine: false,
    }
}

fn third_party_plugin(id: &str, version: &str) -> PluginDescriptor {
    PluginDescriptor {
        id: pid(id),
        display_name: format!("第三方插件 {}", id),
        vendor: "ThirdParty DSP".to_string(),
        version: version.to_string(),
        kind: PluginKind::ThirdParty,
        fingerprint: format!("fp-{}-{}", id, version),
        critical_for_audio_engine: false,
    }
}

fn build_orchestrator_with_plugins(policy: SafeModePolicy) -> BootOrchestrator {
    let mut orch = match BootOrchestrator::new(policy) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "初始化编排器失败：{}", err);
            loop {}
        }
    };
    assert!(
        orch.register_core_whitelist_entry(pid("core.mixer"), "sha256-core-mixer", 10)
            .is_ok()
    );
    assert!(
        orch.register_core_whitelist_entry(pid("core.master_bus"), "sha256-core-master", 10)
            .is_ok()
    );
    assert!(
        orch.register_plugin(core_plugin("core.mixer", "sha256-core-mixer"), 11)
            .is_ok()
    );
    assert!(
        orch.register_plugin(core_plugin("core.master_bus", "sha256-core-master"), 11)
            .is_ok()
    );
    assert!(
        orch.register_plugin(optional_first_party_plugin("opt.spectrum"), 12)
            .is_ok()
    );
    for idx in 1..=6 {
        let name = format!("vst3.vendor.fx{}", idx);
        assert!(
            orch.register_plugin(third_party_plugin(&name, "2.0.0"), 13)
                .is_ok()
        );
    }
    orch
}

#[test]
fn consecutive_boot_crashes_trigger_safe_mode_and_whitelist_passthrough() {
    let policy = SafeModePolicy {
        consecutive_crash_threshold: 3,
        crash_window_secs: 300,
        ..SafeModePolicy::default()
    };
    let mut orch = build_orchestrator_with_plugins(policy);

    for step in 0..3u64 {
        let ts = 100 + step * 30;
        let plan = match orch.begin_boot(ts, false) {
            Ok(p) => p,
            Err(err) => {
                assert!(false, "开始启动失败：{}", err);
                return;
            }
        };
        assert_eq!(plan.mode, BootMode::Normal);
        assert!(plan.allowed_plugins.contains(&pid("core.mixer")));
        assert!(plan.allowed_plugins.contains(&pid("vst3.vendor.fx1")));
        assert!(orch.advance_boot_phase(BootPhase::PluginLoad).is_ok());

        let latched = match orch.record_boot_crash(ts + 5, None, "SIGSEGV@plugin_init") {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "记录崩溃失败：{}", err);
                return;
            }
        };
        assert_eq!(latched, step == 2);
    }

    let safe_plan = match orch.plan_next_boot(220, false) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "规划安全模式启动失败：{}", err);
            return;
        }
    };
    assert_eq!(safe_plan.mode, BootMode::SafeMode);
    assert_eq!(safe_plan.consecutive_crash_count, 3);
    assert_eq!(safe_plan.whitelisted_core_plugins.len(), 2);
    assert!(safe_plan.allowed_plugins.contains(&pid("core.mixer")));
    assert!(safe_plan.allowed_plugins.contains(&pid("core.master_bus")));
    assert!(!safe_plan.allowed_plugins.contains(&pid("vst3.vendor.fx1")));
    assert!(!safe_plan.allowed_plugins.contains(&pid("opt.spectrum")));
    assert_eq!(safe_plan.deferred_plugins.len(), 7);
    assert!(orch.snapshot().safe_mode_active);
}

#[test]
fn crash_window_expiration_resets_consecutive_crash_streak() {
    let policy = SafeModePolicy {
        consecutive_crash_threshold: 2,
        crash_window_secs: 60,
        ..SafeModePolicy::default()
    };
    let mut orch = build_orchestrator_with_plugins(policy);

    assert!(orch.begin_boot(100, false).is_ok());
    assert_eq!(orch.record_boot_crash(105, None, "crash-1"), Ok(false));

    let plan_after_window = match orch.plan_next_boot(250, false) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "时间窗外规划失败：{}", err);
            return;
        }
    };
    assert_eq!(plan_after_window.mode, BootMode::Normal);
    assert_eq!(plan_after_window.consecutive_crash_count, 0);

    assert!(orch.begin_boot(250, false).is_ok());
    assert_eq!(orch.record_boot_crash(255, None, "crash-2"), Ok(false));
    assert_eq!(orch.snapshot().consecutive_boot_crashes, 1);
}

#[test]
fn bisect_localizes_and_quarantines_culprit_plugin() {
    let mut orch = build_orchestrator_with_plugins(SafeModePolicy::default());
    let culprit = pid("vst3.vendor.fx5");

    let session = match orch.start_bisect_session(300, None) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "启动二分定位失败：{}", err);
            return;
        }
    };
    assert_eq!(session.candidates.len(), 6);
    assert_eq!(session.active_batch.len(), 3);
    assert_eq!(session.deferred_batch.len(), 3);

    let mut isolated: Option<PluginId> = None;
    let mut step_ts = 310u64;
    for _ in 0..8 {
        let plan = match orch.plan_next_boot(step_ts, false) {
            Ok(p) => p,
            Err(err) => {
                assert!(false, "规划二分轮次失败：{}", err);
                return;
            }
        };
        assert_eq!(plan.mode, BootMode::BisectRecovery);
        assert!(plan.allowed_plugins.contains(&pid("core.mixer")));
        assert!(plan.allowed_plugins.contains(&pid("core.master_bus")));

        let round_outcome = if plan.allowed_plugins.contains(&culprit) {
            BisectRoundOutcome::Crashed
        } else {
            BisectRoundOutcome::Passed
        };

        let result = match orch.record_bisect_round(round_outcome, step_ts + 5, "EXC_BAD_ACCESS") {
            Ok(r) => r,
            Err(err) => {
                assert!(false, "记录二分结果失败：{}", err);
                return;
            }
        };
        step_ts += 20;
        match result {
            BisectStepResult::ContinueNextRound { .. } => {}
            BisectStepResult::CulpritIsolated {
                culprit: found,
                rounds_executed,
            } => {
                assert!(rounds_executed <= 4);
                isolated = Some(found);
                break;
            }
            other => {
                assert!(false, "非预期的二分结果：{:?}", other);
                return;
            }
        }
    }

    assert_eq!(isolated, Some(culprit.clone()));
    assert!(orch.active_bisect().is_none());

    let entry = match orch.quarantine_entry(&culprit) {
        Some(e) => e,
        None => {
            assert!(false, "定位后的故障插件未写入隔离区");
            return;
        }
    };
    assert_eq!(entry.status, QuarantineStatus::Quarantined);
    assert_eq!(entry.reason, QuarantineReason::BisectCulpritIsolated);

    let normal_plan = match orch.plan_next_boot(500, false) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "隔离后规划正常启动失败：{}", err);
            return;
        }
    };
    assert_eq!(normal_plan.mode, BootMode::Normal);
    assert!(!normal_plan.allowed_plugins.contains(&culprit));
    assert!(normal_plan.skipped_quarantined_plugins.contains(&culprit));
    assert!(
        normal_plan
            .allowed_plugins
            .contains(&pid("vst3.vendor.fx1"))
    );
}

#[test]
fn core_builtin_whitelist_protection_and_tamper_rejection() {
    let mut orch = build_orchestrator_with_plugins(SafeModePolicy::default());

    let protect_err = orch.quarantine_plugin(
        &pid("core.mixer"),
        QuarantineReason::ManualOperatorBlock,
        BootPhase::PluginLoad,
        100,
        "manual",
    );
    assert_eq!(
        protect_err,
        Err(QuarantineError::CoreBuiltInProtected(pid("core.mixer")))
    );

    let mut bad_candidates = BTreeSet::new();
    bad_candidates.insert(pid("core.mixer"));
    assert_eq!(
        orch.start_bisect_session(105, Some(bad_candidates)),
        Err(QuarantineError::CoreBuiltInProtected(pid("core.mixer")))
    );

    assert!(
        orch.register_core_whitelist_entry(pid("core.dsp_router"), "sha256-trusted", 110)
            .is_ok()
    );
    let tampered = core_plugin("core.dsp_router", "sha256-tampered");
    let tamper_res = orch.register_plugin(tampered, 111);
    assert!(matches!(
        tamper_res,
        Err(QuarantineError::CoreWhitelistFingerprintMismatch { .. })
    ));

    assert!(
        orch.register_plugin(core_plugin("core.unlisted", "sha256-unlisted"), 112)
            .is_ok()
    );
    let plan = match orch.plan_next_boot(120, true) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "强制安全模式规划失败：{}", err);
            return;
        }
    };
    assert_eq!(plan.mode, BootMode::SafeMode);
    assert!(plan.allowed_plugins.contains(&pid("core.mixer")));
    assert!(!plan.allowed_plugins.contains(&pid("core.unlisted")));
    assert!(plan.deferred_plugins.contains(&pid("core.unlisted")));
}

#[test]
fn manual_recovery_verification_restore_and_permanent_block_upgrade_flow() {
    let policy = SafeModePolicy {
        max_failed_recoveries: 2,
        verification_min_uptime_secs: 60,
        verification_min_audio_blocks: 512,
        ..SafeModePolicy::default()
    };
    let mut orch = build_orchestrator_with_plugins(policy);
    let target = pid("vst3.vendor.fx2");

    assert!(
        orch.quarantine_plugin(
            &target,
            QuarantineReason::RepeatedRuntimeFault,
            BootPhase::AudioGraphInit,
            200,
            "NaN output overflow",
        )
        .is_ok()
    );

    let ticket1 =
        match orch.request_manual_recovery_verification(&target, "op-alice", "首次人工复测", 210)
        {
            Ok(t) => t,
            Err(err) => {
                assert!(false, "发起首次恢复验证失败：{}", err);
                return;
            }
        };
    assert_eq!(ticket1.plugin_id, target);

    let verify_plan = match orch.plan_next_boot(215, false) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "规划人工验证启动失败：{}", err);
            return;
        }
    };
    assert_eq!(verify_plan.mode, BootMode::ManualVerification);
    assert_eq!(verify_plan.verification_target, Some(target.clone()));
    assert!(verify_plan.allowed_plugins.contains(&target));
    assert!(verify_plan.allowed_plugins.contains(&pid("core.mixer")));
    assert!(
        !verify_plan
            .allowed_plugins
            .contains(&pid("vst3.vendor.fx1"))
    );

    let fail1 = match orch.submit_recovery_verification_report(VerificationProbeReport {
        uptime_secs: 20,
        audio_blocks_processed: 100,
        fault_count: 0,
        crashed: false,
        fault_signature: None,
        reported_at_secs: 235,
    }) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "提交首次验证报告失败：{}", err);
            return;
        }
    };
    assert!(matches!(
        fail1,
        RecoveryVerificationOutcome::ReQuarantined {
            permanently_blocked: false,
            ..
        }
    ));

    assert!(
        orch.request_manual_recovery_verification(&target, "op-alice", "二次复测", 250)
            .is_ok()
    );
    let fail2 = match orch.submit_recovery_verification_report(VerificationProbeReport {
        uptime_secs: 5,
        audio_blocks_processed: 16,
        fault_count: 1,
        crashed: true,
        fault_signature: Some("SIGABRT@process".to_string()),
        reported_at_secs: 256,
    }) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "提交二次验证报告失败：{}", err);
            return;
        }
    };
    assert!(matches!(
        fail2,
        RecoveryVerificationOutcome::ReQuarantined {
            permanently_blocked: true,
            ..
        }
    ));

    assert_eq!(
        orch.request_manual_recovery_verification(&target, "op-bob", "未升级尝试恢复", 300),
        Err(QuarantineError::VersionUnchangedForBlockedPlugin(
            target.clone()
        ))
    );

    assert!(
        orch.update_plugin_version(&target, "2.1.0", "fp-fx2-2.1.0", 310)
            .is_ok()
    );
    let ticket3 = match orch.request_manual_recovery_verification(
        &target,
        "op-bob",
        "升级至 2.1.0 后复测",
        320,
    ) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "升级后发起验证失败：{}", err);
            return;
        }
    };
    assert_eq!(ticket3.candidate_version, "2.1.0");

    let ok_outcome = match orch.submit_recovery_verification_report(VerificationProbeReport {
        uptime_secs: 120,
        audio_blocks_processed: 1024,
        fault_count: 0,
        crashed: false,
        fault_signature: None,
        reported_at_secs: 450,
    }) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "提交通过验证报告失败：{}", err);
            return;
        }
    };
    assert_eq!(
        ok_outcome,
        RecoveryVerificationOutcome::RestoredToActive {
            ticket_id: ticket3.ticket_id,
            plugin_id: target.clone(),
        }
    );
    assert!(orch.quarantine_entry(&target).is_none());
    assert_eq!(orch.snapshot().quarantined_count, 0);
    assert_eq!(orch.snapshot().permanently_blocked_count, 0);
}

#[test]
fn bisect_no_repro_and_budget_exhausted_and_cancel_flows() {
    let policy = SafeModePolicy {
        max_bisect_rounds: 2,
        ..SafeModePolicy::default()
    };
    let mut orch = build_orchestrator_with_plugins(policy);

    assert!(orch.start_bisect_session(100, None).is_ok());
    let r1 = match orch.record_bisect_round(BisectRoundOutcome::Passed, 110, "") {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "第一轮通过记录失败：{}", err);
            return;
        }
    };
    assert!(matches!(r1, BisectStepResult::ContinueNextRound { .. }));

    let r2 = match orch.record_bisect_round(BisectRoundOutcome::Crashed, 120, "flaky") {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "第二轮记录失败：{}", err);
            return;
        }
    };
    assert!(matches!(
        r2,
        BisectStepResult::BudgetExhausted {
            rounds_executed: 2,
            ..
        }
    ));

    let mut single = BTreeSet::new();
    single.insert(pid("vst3.vendor.fx1"));
    assert!(orch.start_bisect_session(130, Some(single)).is_ok());
    let no_repro = match orch.record_bisect_round(BisectRoundOutcome::Passed, 140, "") {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "无复现记录失败：{}", err);
            return;
        }
    };
    assert!(matches!(
        no_repro,
        BisectStepResult::NoReproInCandidates {
            rounds_executed: 1,
            ..
        }
    ));

    assert!(orch.start_bisect_session(150, None).is_ok());
    assert!(orch.cancel_bisect_session(155).is_ok());
    assert!(orch.active_bisect().is_none());
}

#[test]
fn suspected_plugin_auto_quarantine_and_safe_mode_clear_and_error_display_chinese() {
    let policy = SafeModePolicy {
        consecutive_crash_threshold: 2,
        auto_quarantine_fault_threshold: 2,
        allow_first_party_optional_in_safe_mode: true,
        ..SafeModePolicy::default()
    };
    let mut orch = build_orchestrator_with_plugins(policy);
    let suspect = pid("vst3.vendor.fx3");

    assert!(orch.begin_boot(10, false).is_ok());
    assert!(orch.advance_boot_phase(BootPhase::AudioGraphInit).is_ok());
    assert_eq!(
        orch.record_boot_crash(15, Some(&suspect), "DSP_CRASH_1"),
        Ok(false)
    );
    assert!(orch.quarantine_entry(&suspect).is_none());

    assert!(orch.begin_boot(20, false).is_ok());
    assert!(orch.advance_boot_phase(BootPhase::AudioGraphInit).is_ok());
    assert_eq!(
        orch.record_boot_crash(25, Some(&suspect), "DSP_CRASH_2"),
        Ok(true)
    );
    let entry = match orch.quarantine_entry(&suspect) {
        Some(e) => e,
        None => {
            assert!(false, "达到故障阈值后应自动隔离可疑插件");
            return;
        }
    };
    assert_eq!(entry.reason, QuarantineReason::BootCrashThresholdExceeded);

    let safe_plan = match orch.plan_next_boot(30, false) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "安全模式规划失败：{}", err);
            return;
        }
    };
    assert_eq!(safe_plan.mode, BootMode::SafeMode);
    assert!(safe_plan.allowed_plugins.contains(&pid("opt.spectrum")));
    assert!(!safe_plan.allowed_plugins.contains(&suspect));

    orch.clear_safe_mode_latch(40);
    assert!(orch.begin_boot(45, false).is_ok());
    assert_eq!(orch.mark_boot_succeeded(50), Ok(BootMode::Normal));

    assert!(
        orch.request_manual_recovery_verification(&suspect, "op-c", "取消测试", 60)
            .is_ok()
    );
    assert_eq!(
        orch.cancel_manual_recovery_verification(65),
        Ok(suspect.clone())
    );
    assert_eq!(
        orch.quarantine_entry(&suspect).map(|e| e.status),
        Some(QuarantineStatus::Quarantined)
    );

    let bad_policy = SafeModePolicy {
        consecutive_crash_threshold: 0,
        ..SafeModePolicy::default()
    };
    let err_msg = match BootOrchestrator::new(bad_policy) {
        Err(e) => e.to_string(),
        Ok(_) => {
            assert!(false, "无效策略应返回错误");
            return;
        }
    };
    assert!(err_msg.contains("连续启动崩溃阈值"));
    assert!(PluginId::new("   ").is_err());
    assert!(orch.audit_log().len() >= 10);
}

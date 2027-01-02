use super::*;
use std::collections::BTreeMap;

fn make_supervisor() -> PluginSandboxSupervisor {
    match PluginSandboxSupervisor::new(SandboxSupervisorConfig::recommended_default()) {
        Ok(sup) => sup,
        Err(err) => {
            assert!(false, "默认配置初始化失败：{}", err);
            loop {}
        }
    }
}

fn sample_reg(
    plugin_id: &str,
    vendor_id: &str,
    risk_tier: PluginRiskTier,
    memory_mb: u32,
    preferred: Option<IsolationStrategy>,
) -> PluginRegistration {
    PluginRegistration {
        plugin_id: plugin_id.to_string(),
        display_name: format!("插件-{}", plugin_id),
        vendor_id: vendor_id.to_string(),
        risk_tier,
        requested_memory_mb: memory_mb,
        preferred_strategy: preferred,
    }
}

fn safe_probe() -> AudioRecoveryProbe {
    AudioRecoveryProbe {
        dc_offset_milli: 2,
        peak_dbfs_x10: -6,
        contains_non_finite: false,
        actual_fade_out_frames: 128,
        actual_fade_in_frames: 128,
    }
}

#[test]
fn test_config_validation_rejects_invalid_values_with_chinese_errors() {
    let mut cfg = SandboxSupervisorConfig::recommended_default();
    cfg.pool.max_processes = 0;
    let err_msg = match SandboxSupervisorConfig::validate(&cfg) {
        Err(e) => e.to_string(),
        Ok(()) => String::new(),
    };
    assert!(err_msg.contains("最大沙箱进程数必须大于零"));

    let mut cfg2 = SandboxSupervisorConfig::recommended_default();
    cfg2.watchdog.hard_timeout_ms = cfg2.watchdog.soft_timeout_ms;
    let err_msg2 = match PluginSandboxSupervisor::new(cfg2) {
        Err(e) => e.to_string(),
        Ok(_) => String::new(),
    };
    assert!(err_msg2.contains("硬超时阈值必须严格大于软超时阈值"));

    let mut cfg3 = SandboxSupervisorConfig::recommended_default();
    cfg3.circuit.jitter_percent = 30;
    let err_msg3 = match PluginSandboxSupervisor::new(cfg3) {
        Err(e) => e.to_string(),
        Ok(_) => String::new(),
    };
    assert!(err_msg3.contains("确定性抖动比例不得超过百分之二十五"));

    let mut cfg4 = SandboxSupervisorConfig::recommended_default();
    cfg4.recovery.fade_in_frames = 16;
    let err_msg4 = match PluginSandboxSupervisor::new(cfg4) {
        Err(e) => e.to_string(),
        Ok(_) => String::new(),
    };
    assert!(err_msg4.contains("防爆音淡出与淡入过渡帧数均不得少于 32 帧"));
}

#[test]
fn test_isolation_strategy_routing_and_pool_sharing() {
    let mut sup = make_supervisor();

    let p_builtin = match sup.register_plugin(
        sample_reg(
            "eq-core",
            "unbound",
            PluginRiskTier::BuiltinTrusted,
            128,
            None,
        ),
        100,
    ) {
        Ok(id) => id,
        Err(e) => {
            assert!(false, "注册内置插件失败：{}", e);
            return;
        }
    };
    assert_eq!(p_builtin, "pool-inproc-builtin");

    let p_v1 = match sup.register_plugin(
        sample_reg(
            "synth-a",
            "acme",
            PluginRiskTier::VerifiedThirdParty,
            256,
            Some(IsolationStrategy::TrustedInProcess),
        ),
        110,
    ) {
        Ok(id) => id,
        Err(e) => {
            assert!(false, "注册第三方插件失败：{}", e);
            return;
        }
    };
    assert_eq!(p_v1, "pool-vendor-acme");

    let p_v2 = match sup.register_plugin(
        sample_reg(
            "synth-b",
            "acme",
            PluginRiskTier::VerifiedThirdParty,
            256,
            None,
        ),
        120,
    ) {
        Ok(id) => id,
        Err(e) => {
            assert!(false, "注册同厂商插件失败：{}", e);
            return;
        }
    };
    assert_eq!(p_v2, "pool-vendor-acme");

    let p_exp = match sup.register_plugin(
        sample_reg(
            "exp-fx",
            "acme",
            PluginRiskTier::HighRiskExperimental,
            256,
            Some(IsolationStrategy::SharedVendorPool),
        ),
        130,
    ) {
        Ok(id) => id,
        Err(e) => {
            assert!(false, "注册高风险插件失败：{}", e);
            return;
        }
    };
    assert_eq!(p_exp, "pool-dedicated-exp-fx");

    let pool = match sup.pool("pool-vendor-acme") {
        Some(p) => p,
        None => {
            assert!(false, "缺少厂商共享进程池");
            return;
        }
    };
    assert_eq!(pool.member_plugin_ids.len(), 2);
    assert_eq!(pool.allocated_memory_mb, 512);
    assert_eq!(sup.config().pool.shm_ring_buffer_frames, 512);
}

#[test]
fn test_watchdog_soft_warning_hard_timeout_and_overrun_detection() {
    let mut sup = make_supervisor();
    let _ = sup.register_plugin(
        sample_reg(
            "reverb-1",
            "verbco",
            PluginRiskTier::VerifiedThirdParty,
            256,
            None,
        ),
        1_000,
    );

    let hb_ok = sup.record_heartbeat(
        "reverb-1",
        HeartbeatSample {
            timestamp_ms: 1_100,
            roundtrip_latency_us: 320,
            audio_callback_us: 2_100,
            rss_memory_mb: 120,
        },
    );
    assert_eq!(hb_ok, Ok(WatchdogVerdict::Healthy));

    let v_soft = match sup.evaluate_watchdog(1_400) {
        Ok(map) => map,
        Err(e) => {
            assert!(false, "看门狗评估失败：{}", e);
            return;
        }
    };
    assert_eq!(
        v_soft.get("reverb-1"),
        Some(&WatchdogVerdict::SoftWarning {
            elapsed_ms: 300,
            consecutive_misses: 1,
        })
    );

    let v_hard = match sup.evaluate_watchdog(1_750) {
        Ok(map) => map,
        Err(e) => {
            assert!(false, "看门狗硬超时评估失败：{}", e);
            return;
        }
    };
    match v_hard.get("reverb-1") {
        Some(WatchdogVerdict::FaultDetected { category, detail }) => {
            assert_eq!(*category, FaultCategory::HeartbeatTimeout);
            assert!(detail.contains("硬超时"));
        }
        other => assert!(false, "未检测到硬超时：{:?}", other),
    }

    let mut ts = 1_800;
    for idx in 0..4u32 {
        ts += 50;
        let res = sup.record_heartbeat(
            "reverb-1",
            HeartbeatSample {
                timestamp_ms: ts,
                roundtrip_latency_us: 400 + idx * 10,
                audio_callback_us: 5_200,
                rss_memory_mb: 140,
            },
        );
        if idx < 3 {
            assert_eq!(res, Ok(WatchdogVerdict::Healthy));
        } else {
            match res {
                Ok(WatchdogVerdict::FaultDetected { category, detail }) => {
                    assert_eq!(category, FaultCategory::AudioDeadlineOverrun);
                    assert!(detail.contains("音频回调连续"));
                }
                other => assert!(false, "第 4 次超限应触发故障：{:?}", other),
            }
        }
    }

    let oom_res = sup.record_heartbeat(
        "reverb-1",
        HeartbeatSample {
            timestamp_ms: ts + 50,
            roundtrip_latency_us: 420,
            audio_callback_us: 1_000,
            rss_memory_mb: 300,
        },
    );
    match oom_res {
        Ok(WatchdogVerdict::FaultDetected { category, detail }) => {
            assert_eq!(category, FaultCategory::OutOfMemory);
            assert!(detail.contains("超过配额"));
        }
        other => assert!(false, "内存超配额应触发故障：{:?}", other),
    }
}

#[test]
fn test_crash_escalation_snapshot_rollback_and_clickless_recovery() {
    let mut sup = make_supervisor();
    let _ = sup.register_plugin(
        sample_reg(
            "comp-1",
            "dynlab",
            PluginRiskTier::VerifiedThirdParty,
            256,
            None,
        ),
        1_000,
    );
    let _ = sup.register_plugin(
        sample_reg(
            "comp-2",
            "dynlab",
            PluginRiskTier::VerifiedThirdParty,
            256,
            None,
        ),
        1_010,
    );

    let mut params_v1 = BTreeMap::new();
    params_v1.insert(1, -1800);
    params_v1.insert(2, 400);
    let v1 = match sup.capture_snapshot("comp-1", params_v1, "人声稳定预设".to_string(), 1_100)
    {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "捕获快照 1 失败：{}", e);
            return;
        }
    };
    assert_eq!(v1, 1);

    let mut params_v2 = BTreeMap::new();
    params_v2.insert(1, -600);
    params_v2.insert(2, 9900);
    let v2 = match sup.capture_snapshot("comp-1", params_v2, "极端压缩预设".to_string(), 1_200)
    {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "捕获快照 2 失败：{}", e);
            return;
        }
    };
    assert_eq!(v2, 2);

    let d1 = match sup.report_fault(
        "comp-1",
        FaultCategory::ProcessCrashSignal(11),
        "段错误崩溃".to_string(),
        2_000,
    ) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "首次故障汇报失败：{}", e);
            return;
        }
    };

    let exec_at_1 = match d1 {
        RestartDecision::ScheduleRestart {
            attempt,
            execute_at_ms,
            escalate_to_dedicated,
            target_snapshot_version,
            ..
        } => {
            assert_eq!(attempt, 1);
            assert!(escalate_to_dedicated);
            assert_eq!(target_snapshot_version, Some(2));
            execute_at_ms
        }
        other => {
            assert!(false, "首次崩溃应排程重启：{:?}", other);
            return;
        }
    };

    if let Some(rec) = sup.plugin("comp-1") {
        assert_eq!(rec.isolation_strategy, IsolationStrategy::DedicatedProcess);
        assert_eq!(rec.pool_id, "pool-dedicated-comp-1");
    } else {
        assert!(false, "找不到插件 comp-1");
    }

    let premature = sup.execute_scheduled_restart("comp-1", exec_at_1);
    assert!(matches!(
        premature,
        Err(SandboxError::UnsafeAudioRecovery(_))
    ));

    let phase_a = sup.advance_audio_bypass("comp-1", 128);
    assert_eq!(
        phase_a,
        Ok(AudioBypassPhase::HardBypassSilent {
            remaining_hold_frames: 64
        })
    );
    let phase_b = sup.advance_audio_bypass("comp-1", 64);
    assert_eq!(
        phase_b,
        Ok(AudioBypassPhase::HardBypassSilent {
            remaining_hold_frames: 0
        })
    );

    let restored = match sup.execute_scheduled_restart("comp-1", exec_at_1) {
        Ok(Some(s)) => s,
        other => {
            assert!(false, "应回放第 2 版快照：{:?}", other);
            return;
        }
    };
    assert_eq!(restored.version, 2);
    assert!(restored.verify_integrity());

    let bad_probe = AudioRecoveryProbe {
        dc_offset_milli: 12,
        ..safe_probe()
    };
    assert!(matches!(
        sup.complete_audio_recovery("comp-1", bad_probe, exec_at_1 + 10),
        Err(SandboxError::UnsafeAudioRecovery(_))
    ));

    let recovered = sup.complete_audio_recovery("comp-1", safe_probe(), exec_at_1 + 20);
    assert_eq!(recovered, Ok(PluginLifecycleState::Running));

    let fade_done = sup.advance_audio_bypass("comp-1", 128);
    assert_eq!(fade_done, Ok(AudioBypassPhase::ActiveProcessing));

    let d2 = match sup.report_fault(
        "comp-1",
        FaultCategory::SnapshotRestoreFailure,
        "第 2 版快照触发二次崩溃".to_string(),
        exec_at_1 + 200,
    ) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "二次故障汇报失败：{}", e);
            return;
        }
    };
    match d2 {
        RestartDecision::ScheduleRestart {
            attempt,
            target_snapshot_version,
            ..
        } => {
            assert_eq!(attempt, 2);
            assert_eq!(target_snapshot_version, Some(1));
        }
        other => assert!(false, "二次崩溃应回退到第 1 版快照：{:?}", other),
    }
}

#[test]
fn test_circuit_breaker_open_cooldown_half_open_and_quarantine_reset() {
    let mut sup = make_supervisor();
    let _ = sup.register_plugin(
        sample_reg(
            "delay-x",
            "echolab",
            PluginRiskTier::LegacyBridged,
            256,
            None,
        ),
        1_000,
    );

    let mut now = 2_000u64;
    let mut prev_delay = 0u64;
    for round in 1..=3u32 {
        let dec = match sup.report_fault(
            "delay-x",
            FaultCategory::ProcessCrashSignal(6),
            format!("第 {} 次异常退出", round),
            now,
        ) {
            Ok(d) => d,
            Err(e) => {
                assert!(false, "第 {} 次崩溃处理失败：{}", round, e);
                return;
            }
        };
        match dec {
            RestartDecision::ScheduleRestart {
                attempt, delay_ms, ..
            } => {
                assert_eq!(attempt, round);
                assert!(delay_ms >= prev_delay);
                prev_delay = delay_ms;
            }
            other => assert!(false, "第 {} 次应排程退避重启：{:?}", round, other),
        }
        now += 500;
    }

    let tripped = match sup.report_fault(
        "delay-x",
        FaultCategory::ProcessCrashSignal(6),
        "窗口内第 4 次崩溃触发熔断".to_string(),
        now,
    ) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "熔断触发失败：{}", e);
            return;
        }
    };
    let cooldown_until = match tripped {
        RestartDecision::TripCircuitOpen {
            cooldown_until_ms,
            reason,
        } => {
            assert!(reason.contains("熔断"));
            cooldown_until_ms
        }
        other => {
            assert!(false, "应触发熔断断开：{:?}", other);
            return;
        }
    };

    assert!(matches!(
        sup.execute_scheduled_restart("delay-x", now + 100),
        Err(SandboxError::CircuitOpen { .. })
    ));

    let _ = sup.evaluate_watchdog(cooldown_until);
    if let Some(rec) = sup.plugin("delay-x") {
        assert_eq!(
            rec.circuit,
            CircuitState::HalfOpen {
                remaining_probes: 2
            }
        );
    }

    let _ = sup.advance_audio_bypass("delay-x", 64);
    let _ = sup.execute_scheduled_restart("delay-x", cooldown_until + 10);
    let _ = sup.complete_audio_recovery("delay-x", safe_probe(), cooldown_until + 20);

    let _ = sup.record_heartbeat(
        "delay-x",
        HeartbeatSample {
            timestamp_ms: cooldown_until + 120,
            roundtrip_latency_us: 250,
            audio_callback_us: 1_500,
            rss_memory_mb: 100,
        },
    );
    let _ = sup.record_heartbeat(
        "delay-x",
        HeartbeatSample {
            timestamp_ms: cooldown_until + 220,
            roundtrip_latency_us: 280,
            audio_callback_us: 1_600,
            rss_memory_mb: 102,
        },
    );
    if let Some(rec) = sup.plugin("delay-x") {
        assert_eq!(rec.circuit, CircuitState::Closed);
    }

    let _ = sup.report_fault(
        "delay-x",
        FaultCategory::ProcessCrashSignal(11),
        "第 5 次崩溃".to_string(),
        cooldown_until + 1_000,
    );
    let q_dec = sup.report_fault(
        "delay-x",
        FaultCategory::ProcessCrashSignal(11),
        "第 6 次崩溃触发永久隔离".to_string(),
        cooldown_until + 2_000,
    );
    assert!(matches!(
        q_dec,
        Ok(RestartDecision::PermanentQuarantine { .. })
    ));

    let report = sup.generate_audit_report(cooldown_until + 2_100);
    assert_eq!(report.overall_risk, OverallRiskLevel::Critical);
    assert_eq!(report.quarantined_plugins, 1);
    let text = report.format_chinese_summary();
    assert!(text.contains("沙箱看门狗审计报告"));
    assert!(text.contains("严重告警"));
    assert!(text.contains("永久隔离旁通"));

    assert_eq!(
        sup.manual_reset_plugin("delay-x", cooldown_until + 3_000),
        Ok(())
    );
    if let Some(rec) = sup.plugin("delay-x") {
        assert_eq!(rec.total_crash_count, 0);
        assert!(matches!(rec.circuit, CircuitState::HalfOpen { .. }));
    }
    assert!(!sup.audit_events().is_empty());
}

#[test]
fn test_error_display_and_monotonic_clock_guards() {
    let mut sup = make_supervisor();
    let _ = sup.register_plugin(
        sample_reg(
            "meter-1",
            "unbound",
            PluginRiskTier::BuiltinTrusted,
            128,
            None,
        ),
        500,
    );
    let dup = sup.register_plugin(
        sample_reg(
            "meter-1",
            "unbound",
            PluginRiskTier::BuiltinTrusted,
            128,
            None,
        ),
        510,
    );
    assert!(matches!(dup, Err(SandboxError::DuplicatePluginInstance(_))));

    let back_ts = sup.evaluate_watchdog(400);
    assert!(matches!(
        back_ts,
        Err(SandboxError::NonMonotonicTimestamp {
            previous_ms: 510,
            current_ms: 400
        })
    ));

    let report = sup.generate_audit_report(600);
    assert_eq!(report.overall_risk, OverallRiskLevel::Nominal);
    assert!(
        report
            .format_chinese_summary()
            .contains("全部插件沙箱运行稳定")
    );
}

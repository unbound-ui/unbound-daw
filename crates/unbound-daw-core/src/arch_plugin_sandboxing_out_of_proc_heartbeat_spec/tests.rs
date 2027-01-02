use super::{
    BypassMode, CrashReason, HeartbeatSample, IsolationPolicy, OutOfProcSandboxSupervisor,
    PluginDescriptor, PluginFormat, PluginHealthStatus, SandboxLifecycleState, SandboxSpecError,
    SandboxSupervisorConfig, SupervisorAction,
};

fn sample_effect(id: &str, track: &str) -> PluginDescriptor {
    PluginDescriptor {
        plugin_id: String::from(id),
        display_name: format!("均衡器 {}", id),
        vendor: String::from("UnboundAudio"),
        format: PluginFormat::Vst3,
        is_instrument: false,
        track_id: String::from(track),
        has_state_snapshot: true,
    }
}

fn sample_instrument(id: &str, track: &str) -> PluginDescriptor {
    PluginDescriptor {
        plugin_id: String::from(id),
        display_name: format!("合成器 {}", id),
        vendor: String::from("UnboundAudio"),
        format: PluginFormat::Clap,
        is_instrument: true,
        track_id: String::from(track),
        has_state_snapshot: true,
    }
}

fn to_err(err: SandboxSpecError) -> String {
    err.to_string()
}

#[test]
fn presets_and_config_validation_chinese_errors() -> Result<(), String> {
    SandboxSupervisorConfig::studio_realtime_default()
        .validate()
        .map_err(to_err)?;
    SandboxSupervisorConfig::live_performance_strict()
        .validate()
        .map_err(to_err)?;
    SandboxSupervisorConfig::batch_offline_tolerant()
        .validate()
        .map_err(to_err)?;

    let mut bad = SandboxSupervisorConfig::studio_realtime_default();
    bad.heartbeat.heartbeat_interval_ms = 0;
    let err = match OutOfProcSandboxSupervisor::new(bad) {
        Err(e) => e.to_string(),
        Ok(_) => return Err(String::from("应拒绝 0 毫秒心跳间隔")),
    };
    assert!(err.contains("心跳采样间隔"));

    let mut bad_restart = SandboxSupervisorConfig::studio_realtime_default();
    bad_restart.restart.max_backoff_ms = 100;
    bad_restart.restart.initial_backoff_ms = 500;
    let err2 = match bad_restart.validate() {
        Err(e) => e.to_string(),
        Ok(_) => return Err(String::from("应拒绝最大退避小于初始退避")),
    };
    assert!(err2.contains("最大重启退避时长"));
    Ok(())
}

#[test]
fn heartbeat_degradation_and_recovery_lifecycle() -> Result<(), String> {
    let mut cfg = SandboxSupervisorConfig::studio_realtime_default();
    cfg.heartbeat.degraded_rtt_threshold_ms = 40;
    cfg.heartbeat.healthy_recovery_beats = 2;
    let mut sup = OutOfProcSandboxSupervisor::new(cfg).map_err(to_err)?;

    sup.register_sandbox("sbx-1", IsolationPolicy::PerPluginProcess, 1001, 100)
        .map_err(to_err)?;
    sup.attach_plugin("sbx-1", sample_effect("fx-eq", "trk-1"), 110)
        .map_err(to_err)?;
    sup.mark_sandbox_ready("sbx-1", 1001, 120).map_err(to_err)?;

    let high_rtt = sup
        .record_heartbeat(HeartbeatSample {
            sandbox_id: String::from("sbx-1"),
            sequence: 1,
            sent_at_ms: 200,
            received_at_ms: 255,
            audio_callback_overruns: 0,
            cpu_load_permille: 680,
            memory_rss_kib: 120_000,
        })
        .map_err(to_err)?;
    assert_eq!(high_rtt.len(), 1);
    assert!(matches!(high_rtt[0], SupervisorAction::EmitWarning { .. }));
    let sbx = sup
        .sandbox("sbx-1")
        .ok_or_else(|| String::from("缺少沙箱记录"))?;
    assert_eq!(sbx.state, SandboxLifecycleState::Degraded);
    assert_eq!(sbx.telemetry.last_rtt_ms, 55);

    sup.record_heartbeat(HeartbeatSample {
        sandbox_id: String::from("sbx-1"),
        sequence: 2,
        sent_at_ms: 500,
        received_at_ms: 510,
        audio_callback_overruns: 0,
        cpu_load_permille: 300,
        memory_rss_kib: 121_000,
    })
    .map_err(to_err)?;
    assert_eq!(
        sup.sandbox("sbx-1")
            .ok_or_else(|| String::from("缺少沙箱记录"))?
            .state,
        SandboxLifecycleState::Degraded
    );

    sup.record_heartbeat(HeartbeatSample {
        sandbox_id: String::from("sbx-1"),
        sequence: 3,
        sent_at_ms: 750,
        received_at_ms: 758,
        audio_callback_overruns: 0,
        cpu_load_permille: 250,
        memory_rss_kib: 121_000,
    })
    .map_err(to_err)?;
    let sbx = sup
        .sandbox("sbx-1")
        .ok_or_else(|| String::from("缺少沙箱记录"))?;
    assert_eq!(sbx.state, SandboxLifecycleState::Healthy);
    assert_eq!(sbx.telemetry.max_rtt_ms, 55);
    assert!(sbx.telemetry.avg_rtt_ms > 0);
    Ok(())
}

#[test]
fn heartbeat_timeout_auto_bypass_and_crash_escalation() -> Result<(), String> {
    let mut cfg = SandboxSupervisorConfig::studio_realtime_default();
    cfg.heartbeat.heartbeat_timeout_ms = 500;
    cfg.heartbeat.max_missed_heartbeats = 3;
    let mut sup = OutOfProcSandboxSupervisor::new(cfg).map_err(to_err)?;

    sup.register_sandbox("sbx-timeout", IsolationPolicy::GroupedByVendor, 2001, 1_000)
        .map_err(to_err)?;
    sup.attach_plugin("sbx-timeout", sample_effect("fx-rev", "trk-vocal"), 1_010)
        .map_err(to_err)?;
    sup.attach_plugin(
        "sbx-timeout",
        sample_instrument("inst-pad", "trk-synth"),
        1_020,
    )
    .map_err(to_err)?;
    sup.mark_sandbox_ready("sbx-timeout", 2001, 1_050)
        .map_err(to_err)?;

    let acts1 = sup.tick(1_600).map_err(to_err)?;
    assert_eq!(acts1.len(), 2);
    let sbx = sup
        .sandbox("sbx-timeout")
        .ok_or_else(|| String::from("缺少沙箱记录"))?;
    assert_eq!(sbx.state, SandboxLifecycleState::Unresponsive);
    assert_eq!(sbx.telemetry.missed_heartbeats, 1);

    let fx = sbx
        .plugins
        .get("fx-rev")
        .ok_or_else(|| String::from("缺少效果器记录"))?;
    let inst = sbx
        .plugins
        .get("inst-pad")
        .ok_or_else(|| String::from("缺少乐器记录"))?;
    assert_eq!(fx.status, PluginHealthStatus::BypassedAuto);
    assert_eq!(
        fx.active_bypass_mode,
        Some(BypassMode::SoftCrossfadeBypass { fade_ms: 15 })
    );
    assert_eq!(inst.status, PluginHealthStatus::BypassedAuto);
    assert_eq!(inst.active_bypass_mode, Some(BypassMode::SilentMute));
    assert_eq!(sup.affected_tracks().len(), 2);

    let acts2 = sup.tick(2_600).map_err(to_err)?;
    assert!(
        acts2
            .iter()
            .any(|a| matches!(a, SupervisorAction::ScheduleRestart { next_epoch: 2, .. }))
    );
    let sbx = sup
        .sandbox("sbx-timeout")
        .ok_or_else(|| String::from("缺少沙箱记录"))?;
    assert_eq!(sbx.state, SandboxLifecycleState::Bypassed);
    assert_eq!(sbx.total_crashes, 1);
    Ok(())
}

#[test]
fn crash_rate_limit_backoff_quarantine_and_recovery() -> Result<(), String> {
    let mut cfg = SandboxSupervisorConfig::studio_realtime_default();
    cfg.restart.sliding_window_ms = 60_000;
    cfg.restart.max_restarts_in_window = 2;
    cfg.restart.initial_backoff_ms = 500;
    cfg.restart.max_backoff_ms = 4_000;
    cfg.restart.quarantine_cooldown_ms = 10_000;
    cfg.bypass.restore_stability_window_ms = 1_000;

    let mut sup = OutOfProcSandboxSupervisor::new(cfg).map_err(to_err)?;
    sup.register_sandbox("sbx-crash", IsolationPolicy::PerPluginProcess, 3001, 1_000)
        .map_err(to_err)?;
    sup.attach_plugin("sbx-crash", sample_effect("fx-comp", "trk-drum"), 1_000)
        .map_err(to_err)?;
    sup.mark_sandbox_ready("sbx-crash", 3001, 1_000)
        .map_err(to_err)?;

    let c1 = sup
        .report_crash(
            "sbx-crash",
            CrashReason::SignalTerminated { signal: 11 },
            2_000,
        )
        .map_err(to_err)?;
    assert!(c1.iter().any(|a| matches!(
        a,
        SupervisorAction::ScheduleRestart {
            backoff_ms: 500,
            earliest_at_ms: 2_500,
            ..
        }
    )));

    let t1 = sup.tick(2_500).map_err(to_err)?;
    assert!(
        t1.iter()
            .any(|a| matches!(a, SupervisorAction::LaunchRestart { new_epoch: 2, .. }))
    );
    sup.mark_sandbox_ready("sbx-crash", 3002, 2_600)
        .map_err(to_err)?;

    let c2 = sup
        .report_crash("sbx-crash", CrashReason::IpcPipeBroken, 3_000)
        .map_err(to_err)?;
    assert!(c2.iter().any(|a| matches!(
        a,
        SupervisorAction::ScheduleRestart {
            backoff_ms: 1_000,
            earliest_at_ms: 4_000,
            ..
        }
    )));

    sup.tick(4_000).map_err(to_err)?;
    sup.mark_sandbox_ready("sbx-crash", 3003, 4_100)
        .map_err(to_err)?;

    let c3 = sup
        .report_crash("sbx-crash", CrashReason::OomKilled, 5_000)
        .map_err(to_err)?;
    assert!(c3.iter().any(|a| matches!(
        a,
        SupervisorAction::EnterQuarantine {
            until_ms: 15_000,
            crashes_in_window: 3,
            ..
        }
    )));
    let quota = sup
        .restart_quota_snapshot("sbx-crash", 5_000)
        .map_err(to_err)?;
    assert_eq!(quota.remaining_quota, 0);
    assert_eq!(quota.quarantine_until_ms, Some(15_000));

    let t_release = sup.tick(15_000).map_err(to_err)?;
    assert!(
        t_release
            .iter()
            .any(|a| matches!(a, SupervisorAction::LaunchRestart { new_epoch: 4, .. }))
    );
    sup.mark_sandbox_ready("sbx-crash", 3004, 15_100)
        .map_err(to_err)?;
    sup.record_heartbeat(HeartbeatSample {
        sandbox_id: String::from("sbx-crash"),
        sequence: 1,
        sent_at_ms: 15_600,
        received_at_ms: 15_605,
        audio_callback_overruns: 0,
        cpu_load_permille: 120,
        memory_rss_kib: 64_000,
    })
    .map_err(to_err)?;

    let t_restore = sup.tick(16_100).map_err(to_err)?;
    assert!(t_restore.iter().any(|a| matches!(
        a,
        SupervisorAction::RestorePlugin {
            restore_snapshot: true,
            ..
        }
    )));
    let fx = sup
        .sandbox("sbx-crash")
        .ok_or_else(|| String::from("缺少沙箱记录"))?
        .plugins
        .get("fx-comp")
        .ok_or_else(|| String::from("缺少插件记录"))?;
    assert_eq!(fx.status, PluginHealthStatus::Active);
    Ok(())
}

#[test]
fn manual_bypass_preserved_across_auto_recovery_and_unquarantine() -> Result<(), String> {
    let mut cfg = SandboxSupervisorConfig::studio_realtime_default();
    cfg.restart.max_restarts_in_window = 1;
    cfg.bypass.restore_stability_window_ms = 500;
    let mut sup = OutOfProcSandboxSupervisor::new(cfg).map_err(to_err)?;

    sup.register_sandbox("sbx-man", IsolationPolicy::SharedPool, 4001, 100)
        .map_err(to_err)?;
    sup.attach_plugin("sbx-man", sample_effect("fx-auto", "trk-a"), 100)
        .map_err(to_err)?;
    sup.attach_plugin("sbx-man", sample_effect("fx-manual", "trk-b"), 100)
        .map_err(to_err)?;
    sup.mark_sandbox_ready("sbx-man", 4001, 100)
        .map_err(to_err)?;

    sup.manual_bypass_plugin(
        "sbx-man",
        "fx-manual",
        BypassMode::HardBypassDryPassThrough,
        150,
    )
    .map_err(to_err)?;

    sup.report_crash(
        "sbx-man",
        CrashReason::ProcessExitNonZero { exit_code: -1 },
        200,
    )
    .map_err(to_err)?;
    sup.report_crash("sbx-man", CrashReason::SharedMemoryCorrupted, 300)
        .map_err(to_err)?;
    assert_eq!(
        sup.sandbox("sbx-man")
            .ok_or_else(|| String::from("缺少沙箱记录"))?
            .state,
        SandboxLifecycleState::Quarantined
    );

    let unq = sup
        .manual_unquarantine_and_restart("sbx-man", 400)
        .map_err(to_err)?;
    assert!(
        unq.iter()
            .any(|a| matches!(a, SupervisorAction::LaunchRestart { new_epoch: 2, .. }))
    );

    sup.mark_sandbox_ready("sbx-man", 4002, 450)
        .map_err(to_err)?;
    let restored = sup.tick(1_000).map_err(to_err)?;
    assert_eq!(restored.len(), 1);
    let sbx = sup
        .sandbox("sbx-man")
        .ok_or_else(|| String::from("缺少沙箱记录"))?;
    assert_eq!(
        sbx.plugins
            .get("fx-auto")
            .ok_or_else(|| String::from("缺少 fx-auto"))?
            .status,
        PluginHealthStatus::Active
    );
    assert_eq!(
        sbx.plugins
            .get("fx-manual")
            .ok_or_else(|| String::from("缺少 fx-manual"))?
            .status,
        PluginHealthStatus::BypassedManual
    );

    let manual_res = sup
        .manual_restore_plugin("sbx-man", "fx-manual", 1_050)
        .map_err(to_err)?;
    assert!(matches!(manual_res, SupervisorAction::RestorePlugin { .. }));
    Ok(())
}

#[test]
fn global_concurrent_restart_limit_and_overrun_burst() -> Result<(), String> {
    let mut cfg = SandboxSupervisorConfig::studio_realtime_default();
    cfg.restart.max_global_concurrent_restarts = 1;
    cfg.restart.initial_backoff_ms = 100;
    cfg.heartbeat.max_consecutive_audio_overruns = 3;
    let mut sup = OutOfProcSandboxSupervisor::new(cfg).map_err(to_err)?;

    sup.register_sandbox("sbx-a", IsolationPolicy::PerPluginProcess, 5001, 100)
        .map_err(to_err)?;
    sup.register_sandbox("sbx-b", IsolationPolicy::PerPluginProcess, 5002, 100)
        .map_err(to_err)?;
    sup.mark_sandbox_ready("sbx-a", 5001, 100).map_err(to_err)?;
    sup.mark_sandbox_ready("sbx-b", 5002, 100).map_err(to_err)?;

    let overrun_actions = sup
        .record_heartbeat(HeartbeatSample {
            sandbox_id: String::from("sbx-a"),
            sequence: 1,
            sent_at_ms: 200,
            received_at_ms: 205,
            audio_callback_overruns: 3,
            cpu_load_permille: 990,
            memory_rss_kib: 80_000,
        })
        .map_err(to_err)?;
    assert!(
        overrun_actions
            .iter()
            .any(|a| matches!(a, SupervisorAction::ScheduleRestart { .. }))
    );

    sup.report_crash("sbx-b", CrashReason::IpcPipeBroken, 205)
        .map_err(to_err)?;

    let tick_actions = sup.tick(350).map_err(to_err)?;
    let launched = tick_actions
        .iter()
        .filter(|a| matches!(a, SupervisorAction::LaunchRestart { .. }))
        .count();
    let warned = tick_actions
        .iter()
        .filter(|a| matches!(a, SupervisorAction::EmitWarning { .. }))
        .count();
    assert_eq!(launched, 1);
    assert_eq!(warned, 1);

    sup.mark_sandbox_ready("sbx-a", 5011, 400).map_err(to_err)?;
    let tick2 = sup.tick(450).map_err(to_err)?;
    assert!(tick2.iter().any(|a| matches!(
        a,
        SupervisorAction::LaunchRestart {
            sandbox_id,
            new_epoch: 2
        } if sandbox_id == "sbx-b"
    )));
    Ok(())
}

#[test]
fn clock_regression_sequence_errors_and_deterministic_fingerprint() -> Result<(), String> {
    let cfg = SandboxSupervisorConfig::studio_realtime_default();
    let mut sup1 = OutOfProcSandboxSupervisor::new(cfg.clone()).map_err(to_err)?;
    let mut sup2 = OutOfProcSandboxSupervisor::new(cfg).map_err(to_err)?;

    for sup in [&mut sup1, &mut sup2] {
        sup.register_sandbox("sbx-det", IsolationPolicy::GroupedByFormat, 6001, 500)
            .map_err(to_err)?;
        sup.attach_plugin("sbx-det", sample_effect("fx-1", "trk-1"), 510)
            .map_err(to_err)?;
        sup.mark_sandbox_ready("sbx-det", 6001, 520)
            .map_err(to_err)?;
    }

    assert_eq!(sup1.state_fingerprint(), sup2.state_fingerprint());
    assert!(sup1.state_fingerprint().starts_with("oop-hb-v1:"));

    let time_err = sup1.tick(400);
    assert!(matches!(
        time_err,
        Err(SandboxSpecError::TimeRegression { .. })
    ));

    sup1.record_heartbeat(HeartbeatSample {
        sandbox_id: String::from("sbx-det"),
        sequence: 5,
        sent_at_ms: 530,
        received_at_ms: 535,
        audio_callback_overruns: 0,
        cpu_load_permille: 100,
        memory_rss_kib: 32_000,
    })
    .map_err(to_err)?;

    let seq_err = sup1.record_heartbeat(HeartbeatSample {
        sandbox_id: String::from("sbx-det"),
        sequence: 5,
        sent_at_ms: 540,
        received_at_ms: 545,
        audio_callback_overruns: 0,
        cpu_load_permille: 100,
        memory_rss_kib: 32_000,
    });
    assert!(matches!(
        seq_err,
        Err(SandboxSpecError::InvalidHeartbeatSequence { .. })
    ));

    sup1.detach_plugin("sbx-det", "fx-1", 600).map_err(to_err)?;
    sup1.terminate_sandbox("sbx-det", 650).map_err(to_err)?;
    let sum = sup1.summary();
    assert_eq!(sum.terminated_sandboxes, 1);
    assert_eq!(sum.active_plugins, 0);
    assert!(!sup1.audit_log().is_empty());
    Ok(())
}

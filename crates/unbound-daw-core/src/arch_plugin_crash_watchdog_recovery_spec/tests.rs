use std::collections::BTreeMap;

use super::{
    CrashFaultKind, FadeCurveKind, PluginCrashWatchdog, PluginDescriptor, PluginHealthState,
    WatchdogConfig, WatchdogError,
};

fn sample_descriptor(id: &str, name: &str) -> PluginDescriptor {
    PluginDescriptor {
        plugin_id: String::from(id),
        plugin_name: String::from(name),
        vendor: String::from("Unbound Audio Labs"),
        version: String::from("1.4.0"),
    }
}

fn require_some<T>(opt: Option<T>, label: &str) -> Result<T, String> {
    match opt {
        Some(v) => Ok(v),
        None => Err(format!("缺少预期值：{label}")),
    }
}

fn require_err<T, E: std::fmt::Display>(res: Result<T, E>, label: &str) -> Result<E, String> {
    match res {
        Ok(_) => Err(format!("本应返回错误却成功：{label}")),
        Err(err) => Ok(err),
    }
}

#[test]
fn test_dual_dimension_health_state_machine_transitions() -> Result<(), String> {
    let mut wd =
        PluginCrashWatchdog::new(WatchdogConfig::default_studio()).map_err(|e| e.to_string())?;
    wd.register_plugin(sample_descriptor("eq-pro", "母带均衡器"), 1_000)
        .map_err(|e| e.to_string())?;

    let s1 = wd
        .record_heartbeat("eq-pro", 1_100, 300)
        .map_err(|e| e.to_string())?;
    assert_eq!(s1, PluginHealthState::Degraded);

    let s2 = wd
        .record_heartbeat("eq-pro", 1_200, 1_100)
        .map_err(|e| e.to_string())?;
    assert_eq!(s2, PluginHealthState::Unresponsive);

    let s3 = wd
        .record_heartbeat("eq-pro", 1_300, 80)
        .map_err(|e| e.to_string())?;
    assert_eq!(s3, PluginHealthState::Healthy);

    let s4 = wd
        .record_process_block("eq-pro", 1_400, 5_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(s4, PluginHealthState::Degraded);

    let s5 = wd
        .record_process_block("eq-pro", 1_500, 15_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(s5, PluginHealthState::Unresponsive);

    let s6 = wd
        .record_process_block("eq-pro", 1_600, 16_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(s6, PluginHealthState::Unresponsive);

    let s7 = wd
        .record_process_block("eq-pro", 1_700, 18_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(s7, PluginHealthState::Crashed);

    let report = wd
        .build_diagnostic_report("eq-pro", 1_700)
        .map_err(|e| e.to_string())?;
    assert_eq!(report.max_observed_process_us, 18_000);
    assert_eq!(report.consecutive_process_timeouts, 3);
    assert_eq!(report.transition_history.len(), 6);
    Ok(())
}

#[test]
fn test_exponential_backoff_schedule_and_cap() -> Result<(), String> {
    let mut cfg = WatchdogConfig::default_studio();
    cfg.base_backoff_ms = 500;
    cfg.max_backoff_ms = 2_500;
    cfg.backoff_multiplier = 2;
    cfg.quarantine_crash_threshold = 6;
    cfg.max_restart_attempts = 5;

    let wd = PluginCrashWatchdog::new(cfg).map_err(|e| e.to_string())?;
    assert_eq!(wd.config().compute_backoff_delay_ms(1), 500);
    assert_eq!(wd.config().compute_backoff_delay_ms(2), 1_000);
    assert_eq!(wd.config().compute_backoff_delay_ms(3), 2_000);
    assert_eq!(wd.config().compute_backoff_delay_ms(4), 2_500);
    assert_eq!(wd.config().compute_backoff_delay_ms(8), 2_500);

    let mut wd = wd;
    wd.register_plugin(sample_descriptor("comp-1", "总线压缩器"), 10_000)
        .map_err(|e| e.to_string())?;
    let state = wd
        .report_crash(
            "comp-1",
            10_100,
            CrashFaultKind::SignalFault,
            String::from("段错误"),
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(state, PluginHealthState::Crashed);

    let err = require_err(
        wd.execute_scheduled_restart("comp-1", 10_599, false),
        "退避未到期",
    )?;
    match err {
        WatchdogError::RestartBackoffNotElapsed {
            now_ms,
            scheduled_at_ms,
            ..
        } => {
            assert_eq!(now_ms, 10_599);
            assert_eq!(scheduled_at_ms, 10_600);
        }
        other => return Err(format!("错误类型不匹配：{other}")),
    }

    let outcome = wd
        .execute_scheduled_restart("comp-1", 10_600, false)
        .map_err(|e| e.to_string())?;
    assert_eq!(outcome.attempt, 1);
    assert!(outcome.fade_in_armed);
    Ok(())
}

#[test]
fn test_sliding_window_crash_expiry_prevents_false_quarantine() -> Result<(), String> {
    let mut cfg = WatchdogConfig::default_studio();
    cfg.crash_window_ms = 10_000;
    cfg.quarantine_crash_threshold = 3;

    let mut wd = PluginCrashWatchdog::new(cfg).map_err(|e| e.to_string())?;
    wd.register_plugin(sample_descriptor("reverb-x", "卷积混响"), 0)
        .map_err(|e| e.to_string())?;

    let s1 = wd
        .report_crash(
            "reverb-x",
            1_000,
            CrashFaultKind::ProcessAbort,
            String::from("首次异常退出"),
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(s1, PluginHealthState::Crashed);
    wd.execute_scheduled_restart("reverb-x", 2_000, false)
        .map_err(|e| e.to_string())?;

    let s2 = wd
        .report_crash(
            "reverb-x",
            5_000,
            CrashFaultKind::InvalidAudioOutput,
            String::from("二次非法输出"),
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(s2, PluginHealthState::Crashed);
    wd.execute_scheduled_restart("reverb-x", 6_000, false)
        .map_err(|e| e.to_string())?;

    let s3 = wd
        .report_crash(
            "reverb-x",
            12_000,
            CrashFaultKind::ProcessAbort,
            String::from("窗口外第三次异常"),
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(s3, PluginHealthState::Crashed);
    assert!(!wd.is_blacklisted("reverb-x"));

    let report = wd
        .build_diagnostic_report("reverb-x", 12_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(report.crashes_in_window, 2);
    assert_eq!(report.total_crashes, 3);
    Ok(())
}

#[test]
fn test_consecutive_crashes_escalate_to_permanent_quarantine_blacklist() -> Result<(), String> {
    let mut cfg = WatchdogConfig::default_studio();
    cfg.crash_window_ms = 30_000;
    cfg.quarantine_crash_threshold = 3;

    let mut wd = PluginCrashWatchdog::new(cfg).map_err(|e| e.to_string())?;
    wd.register_plugin(sample_descriptor("synth-bad", "故障合成器"), 100)
        .map_err(|e| e.to_string())?;

    assert_eq!(
        wd.report_crash(
            "synth-bad",
            1_000,
            CrashFaultKind::SignalFault,
            String::from("第 1 次崩溃"),
        )
        .map_err(|e| e.to_string())?,
        PluginHealthState::Crashed
    );
    assert_eq!(
        wd.report_crash(
            "synth-bad",
            2_000,
            CrashFaultKind::SignalFault,
            String::from("第 2 次崩溃"),
        )
        .map_err(|e| e.to_string())?,
        PluginHealthState::Crashed
    );
    assert_eq!(
        wd.report_crash(
            "synth-bad",
            3_000,
            CrashFaultKind::SignalFault,
            String::from("第 3 次崩溃触发隔离"),
        )
        .map_err(|e| e.to_string())?,
        PluginHealthState::Quarantined
    );

    assert!(wd.is_blacklisted("synth-bad"));
    assert!(wd.quarantined_plugin_ids().contains("synth-bad"));
    let bl = require_some(wd.blacklist_entries().get("synth-bad"), "黑名单记录")?;
    assert_eq!(bl.crashes_in_window, 3);
    assert_eq!(bl.total_crashes, 3);

    let blocked_restart = require_err(
        wd.execute_scheduled_restart("synth-bad", 50_000, false),
        "黑名单禁止重启",
    )?;
    assert!(blocked_restart.to_string().contains("黑名单"));

    let blocked_reg = require_err(
        wd.register_plugin(sample_descriptor("synth-bad", "故障合成器"), 50_100),
        "黑名单禁止重注册",
    )?;
    assert!(blocked_reg.to_string().contains("黑名单"));

    wd.release_from_blacklist("synth-bad", 60_000, String::from("已升级插件至修复版本"))
        .map_err(|e| e.to_string())?;
    assert!(!wd.is_blacklisted("synth-bad"));
    let report = wd
        .build_diagnostic_report("synth-bad", 60_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(report.current_state, PluginHealthState::Healthy);
    assert_eq!(report.crashes_in_window, 0);
    Ok(())
}

#[test]
fn test_last_known_good_snapshot_restore_and_corruption_fallback() -> Result<(), String> {
    let mut wd =
        PluginCrashWatchdog::new(WatchdogConfig::default_studio()).map_err(|e| e.to_string())?;
    wd.register_plugin(sample_descriptor("delay-tape", "磁带延迟"), 1_000)
        .map_err(|e| e.to_string())?;

    let mut params_v1 = BTreeMap::new();
    params_v1.insert(String::from("feedback"), 0.42);
    params_v1.insert(String::from("mix"), 0.35);
    let snap1 = wd
        .capture_snapshot(
            "delay-tape",
            1_100,
            String::from("温暖短延迟"),
            params_v1,
            false,
        )
        .map_err(|e| e.to_string())?;

    let mut params_v2 = BTreeMap::new();
    params_v2.insert(String::from("feedback"), 0.78);
    params_v2.insert(String::from("mix"), 0.55);
    let snap2 = wd
        .capture_snapshot(
            "delay-tape",
            1_200,
            String::from("空间长回声"),
            params_v2,
            true,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(snap1, 1);
    assert_eq!(snap2, 2);

    let mut bad_params = BTreeMap::new();
    bad_params.insert(String::from("gain"), f64::NAN);
    let nan_err = require_err(
        wd.capture_snapshot("delay-tape", 1_250, String::from("非法"), bad_params, false),
        "拒绝 NaN 参数",
    )?;
    assert!(nan_err.to_string().contains("非有限浮点数"));

    if let Some(entry) = wd.plugins.get_mut("delay-tape") {
        if let Some(last_snap) = entry.snapshots.last_mut() {
            last_snap.checksum ^= 0x55AA;
        }
    }

    wd.report_crash(
        "delay-tape",
        1_300,
        CrashFaultKind::ProcessAbort,
        String::from("插件崩溃"),
    )
    .map_err(|e| e.to_string())?;

    let outcome = wd
        .execute_scheduled_restart("delay-tape", 2_000, true)
        .map_err(|e| e.to_string())?;
    assert_eq!(outcome.restored_snapshot_id, Some(snap1));
    assert_eq!(outcome.skipped_corrupted_snapshots, 1);
    assert!(!outcome.bypass);
    assert_eq!(outcome.restored_parameters.get("feedback"), Some(&0.42));
    assert_eq!(outcome.restored_parameters.get("mix"), Some(&0.35));
    Ok(())
}

#[test]
fn test_smooth_fade_in_anti_pop_protection_and_nan_sanitization() -> Result<(), String> {
    let mut cfg = WatchdogConfig::default_studio();
    cfg.fade_in_duration_ms = 10;
    cfg.sample_rate_hz = 1_000;
    cfg.fade_curve = FadeCurveKind::RaisedCosine;

    let mut wd = PluginCrashWatchdog::new(cfg).map_err(|e| e.to_string())?;
    wd.register_plugin(sample_descriptor("limiter-m", "母带限制器"), 0)
        .map_err(|e| e.to_string())?;
    wd.report_crash(
        "limiter-m",
        500,
        CrashFaultKind::ProcessAbort,
        String::from("母带限制器异常退出"),
    )
    .map_err(|e| e.to_string())?;
    wd.execute_scheduled_restart("limiter-m", 1_500, false)
        .map_err(|e| e.to_string())?;

    let mut first_block = [1.0f32, f32::NAN, 1.0, 1.0, f32::INFINITY];
    let r1 = wd
        .apply_fade_in("limiter-m", &mut first_block)
        .map_err(|e| e.to_string())?;
    assert_eq!(r1.start_gain, 0.0);
    assert_eq!(r1.samples_processed, 5);
    assert_eq!(r1.sanitized_non_finite, 2);
    assert!(!r1.fade_completed);
    assert_eq!(first_block[0], 0.0);
    assert_eq!(first_block[1], 0.0);
    assert_eq!(first_block[4], 0.0);
    assert!(first_block[3] > first_block[2]);

    let mut second_block = [1.0f32; 5];
    let r2 = wd
        .apply_fade_in("limiter-m", &mut second_block)
        .map_err(|e| e.to_string())?;
    assert!(r2.fade_completed);
    assert_eq!(r2.end_gain, 1.0);
    assert!(second_block[4] > second_block[0]);

    let mut steady_block = [0.75f32; 4];
    let r3 = wd
        .apply_fade_in("limiter-m", &mut steady_block)
        .map_err(|e| e.to_string())?;
    assert_eq!(r3.start_gain, 1.0);
    assert_eq!(r3.end_gain, 1.0);
    assert_eq!(steady_block, [0.75f32; 4]);

    let empty_err = require_err(wd.apply_fade_in("limiter-m", &mut []), "空缓冲报错")?;
    assert!(empty_err.to_string().contains("不能为空"));
    Ok(())
}

#[test]
fn test_invalid_config_and_error_messages_in_simplified_chinese() -> Result<(), String> {
    let cases: Vec<WatchdogConfig> = vec![
        {
            let mut c = WatchdogConfig::default_studio();
            c.degraded_heartbeat_ms = 0;
            c
        },
        {
            let mut c = WatchdogConfig::default_studio();
            c.heartbeat_timeout_ms = c.degraded_heartbeat_ms;
            c
        },
        {
            let mut c = WatchdogConfig::default_studio();
            c.process_timeout_us = c.degraded_process_us;
            c
        },
        {
            let mut c = WatchdogConfig::default_studio();
            c.max_backoff_ms = 100;
            c.base_backoff_ms = 500;
            c
        },
        {
            let mut c = WatchdogConfig::default_studio();
            c.backoff_multiplier = 1;
            c
        },
        {
            let mut c = WatchdogConfig::default_studio();
            c.sample_rate_hz = 0;
            c
        },
    ];

    for (idx, cfg) in cases.into_iter().enumerate() {
        let err = require_err(PluginCrashWatchdog::new(cfg), &format!("非法配置 #{idx}"))?;
        let msg = err.to_string();
        assert!(msg.contains("看门狗配置非法"));
    }

    let mut wd =
        PluginCrashWatchdog::new(WatchdogConfig::default_studio()).map_err(|e| e.to_string())?;
    let empty_id_err = require_err(
        wd.register_plugin(sample_descriptor("   ", "空标识"), 0),
        "空标识报错",
    )?;
    assert!(empty_id_err.to_string().contains("不能为空"));

    wd.register_plugin(sample_descriptor("p1", "插件一"), 100)
        .map_err(|e| e.to_string())?;
    let reg_err = require_err(
        wd.register_plugin(sample_descriptor("p1", "插件一"), 100),
        "重复注册报错",
    )?;
    assert!(reg_err.to_string().contains("无法重复登记"));

    let ts_err = require_err(wd.record_heartbeat("p1", 50, 10), "时间戳回退报错")?;
    assert!(ts_err.to_string().contains("时间戳回退"));
    Ok(())
}

#[test]
fn test_timeout_evaluation_restart_exhaustion_and_diagnostic_reports() -> Result<(), String> {
    let mut cfg = WatchdogConfig::default_studio();
    cfg.quarantine_crash_threshold = 10;
    cfg.max_restart_attempts = 2;
    cfg.fade_curve = FadeCurveKind::Linear;

    let mut wd = PluginCrashWatchdog::new(cfg).map_err(|e| e.to_string())?;
    wd.register_plugin(sample_descriptor("a-synth", "主合成器"), 0)
        .map_err(|e| e.to_string())?;
    wd.register_plugin(sample_descriptor("b-fx", "效果器链"), 0)
        .map_err(|e| e.to_string())?;

    assert_eq!(
        wd.evaluate_timeouts("a-synth", 400)
            .map_err(|e| e.to_string())?,
        PluginHealthState::Degraded
    );
    assert_eq!(
        wd.evaluate_timeouts("a-synth", 1_200)
            .map_err(|e| e.to_string())?,
        PluginHealthState::Unresponsive
    );
    assert_eq!(
        wd.evaluate_timeouts("a-synth", 3_500)
            .map_err(|e| e.to_string())?,
        PluginHealthState::Crashed
    );

    let err1 = require_err(
        wd.execute_scheduled_restart("a-synth", 5_000, true),
        "无快照恢复失败 1",
    )?;
    assert!(err1.to_string().contains("状态快照"));

    let err2 = require_err(
        wd.execute_scheduled_restart("a-synth", 8_000, true),
        "无快照恢复失败 2 触发隔离",
    )?;
    assert!(err2.to_string().contains("状态快照"));
    assert!(wd.is_blacklisted("a-synth"));

    let all_reports = wd.build_all_diagnostic_reports(8_000);
    assert_eq!(all_reports.len(), 2);
    assert_eq!(all_reports[0].plugin_id, "a-synth");
    assert_eq!(all_reports[0].current_state, PluginHealthState::Quarantined);
    assert!(all_reports[0].is_blacklisted);
    assert!(all_reports[0].summary_zh.contains("永久隔离"));
    assert_eq!(all_reports[1].plugin_id, "b-fx");
    assert_eq!(all_reports[1].current_state, PluginHealthState::Healthy);
    Ok(())
}

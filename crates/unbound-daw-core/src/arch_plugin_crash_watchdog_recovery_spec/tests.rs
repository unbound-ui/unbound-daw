use std::collections::BTreeMap;

use super::{
    AntiClickBypassConfig, AntiClickBypassSmoother, BypassFallbackMode, BypassTarget,
    CircuitBreakerConfig, CircuitBreakerState, CrashKind, CrossfadeCurve, ExponentialBackoffConfig,
    ExponentialBackoffController, PluginHealthState, PluginStateSnapshot, PluginWatchdogPolicy,
    PluginWatchdogSupervisor, SlidingWindowCircuitBreaker, SnapshotVault, WatchdogConfig,
    WatchdogRecoveryError, compute_snapshot_checksum,
};

fn build_default_policy() -> PluginWatchdogPolicy {
    PluginWatchdogPolicy {
        watchdog: WatchdogConfig {
            slow_warning_threshold_us: 3_000,
            hard_timeout_us: 5_000,
            consecutive_slow_limit: 2,
            consecutive_timeout_limit: 2,
            heartbeat_grace_ms: 1_000,
            healthy_confirm_blocks: 3,
        },
        circuit_breaker: CircuitBreakerConfig {
            sliding_window_ms: 10_000,
            max_crashes_in_window: 3,
            quarantine_cooldown_ms: Some(5_000),
            half_open_probe_blocks: 3,
        },
        backoff: ExponentialBackoffConfig {
            initial_delay_ms: 200,
            max_delay_ms: 4_000,
            multiplier_num: 2,
            multiplier_den: 1,
            jitter_ratio_permille: 100,
            max_consecutive_restarts: 5,
            reset_after_healthy_ms: 2_000,
        },
        bypass: AntiClickBypassConfig {
            sample_rate_hz: 48_000,
            crossfade_ms: 2.0,
            curve: CrossfadeCurve::EqualPowerCosine,
            fallback_mode: BypassFallbackMode::DryPassthrough,
            dc_offset_clamp_limit: 2.0,
        },
    }
}

#[test]
fn test_config_validation_and_chinese_error_messages() {
    let mut bad_wd = WatchdogConfig::default();
    bad_wd.hard_timeout_us = bad_wd.slow_warning_threshold_us;
    let err_wd = bad_wd.validate();
    assert!(err_wd.is_err());
    if let Err(e) = err_wd {
        assert_eq!(e.error_code(), 7501);
        assert!(e.to_string().contains("硬超时阈值"));
    }

    let mut bad_cb = CircuitBreakerConfig::default();
    bad_cb.sliding_window_ms = 0;
    assert!(bad_cb.validate().is_err());

    let mut bad_cb_cd = CircuitBreakerConfig::default();
    bad_cb_cd.quarantine_cooldown_ms = Some(0);
    assert!(bad_cb_cd.validate().is_err());

    let mut bad_bo = ExponentialBackoffConfig::default();
    bad_bo.multiplier_num = 1;
    bad_bo.multiplier_den = 1;
    assert!(bad_bo.validate().is_err());

    let mut bad_bo_jit = ExponentialBackoffConfig::default();
    bad_bo_jit.jitter_ratio_permille = 600;
    assert!(bad_bo_jit.validate().is_err());

    let mut bad_bp = AntiClickBypassConfig::default();
    bad_bp.sample_rate_hz = 1_000;
    assert!(bad_bp.validate().is_err());

    let mut bad_bp_att = AntiClickBypassConfig::default();
    bad_bp_att.fallback_mode = BypassFallbackMode::AttenuatedDry { gain_linear: 1.5 };
    assert!(bad_bp_att.validate().is_err());

    let policy = PluginWatchdogPolicy::default();
    assert!(policy.validate().is_ok());
}

#[test]
fn test_health_state_machine_slow_timeout_escalation_and_heartbeat() -> Result<(), String> {
    let mut sup = PluginWatchdogSupervisor::new();
    let policy = build_default_policy();
    sup.register_plugin("vst3-reverb-1", 1, policy, 1_000)
        .map_err(|e| e.to_string())?;

    let dup = sup.register_plugin("vst3-reverb-1", 1, build_default_policy(), 1_000);
    assert!(matches!(
        dup,
        Err(WatchdogRecoveryError::PluginAlreadyRegistered { .. })
    ));

    let ev1 = sup
        .report_audio_callback("vst3-reverb-1", 3_500, 1_010)
        .map_err(|e| e.to_string())?;
    assert_eq!(ev1.state, PluginHealthState::Healthy);
    assert_eq!(ev1.bypass_target, BypassTarget::WetActive);

    let ev2 = sup
        .report_audio_callback("vst3-reverb-1", 3_600, 1_020)
        .map_err(|e| e.to_string())?;
    assert_eq!(ev2.state, PluginHealthState::SlowWarning);
    assert!(ev2.state.is_operational());
    assert!(!ev2.state.requires_bypass());

    let ev3 = sup
        .report_audio_callback("vst3-reverb-1", 5_500, 1_030)
        .map_err(|e| e.to_string())?;
    assert_eq!(ev3.state, PluginHealthState::TimedOut);
    assert_eq!(ev3.bypass_target, BypassTarget::Bypassed);
    assert!(!ev3.escalated_crash);

    let ev4 = sup
        .report_audio_callback("vst3-reverb-1", 6_000, 1_040)
        .map_err(|e| e.to_string())?;
    assert_eq!(ev4.state, PluginHealthState::Crashed);
    assert!(ev4.escalated_crash);

    let rec = sup
        .plugin_record("vst3-reverb-1")
        .map_err(|e| e.to_string())?;
    assert!(rec.transitions().len() >= 3);
    assert_eq!(rec.health_state().label_zh(), "进程崩溃");

    sup.register_plugin("clap-synth-2", 2, build_default_policy(), 1_000)
        .map_err(|e| e.to_string())?;
    let hb = sup
        .report_heartbeat("clap-synth-2", 1_500)
        .map_err(|e| e.to_string())?;
    assert_eq!(hb, PluginHealthState::Healthy);
    let timed_out = sup
        .poll_heartbeat_timeouts(2_600)
        .map_err(|e| e.to_string())?;
    assert!(timed_out.contains("clap-synth-2"));
    assert_eq!(
        sup.plugin_record("clap-synth-2")
            .map_err(|e| e.to_string())?
            .health_state(),
        PluginHealthState::TimedOut
    );

    let back_err = sup.report_heartbeat("clap-synth-2", 2_500);
    assert!(matches!(
        back_err,
        Err(WatchdogRecoveryError::NonMonotonicTimestamp { .. })
    ));
    Ok(())
}

#[test]
fn test_sliding_window_circuit_breaker_and_quarantine_cooldown() -> Result<(), String> {
    let cfg = CircuitBreakerConfig {
        sliding_window_ms: 5_000,
        max_crashes_in_window: 3,
        quarantine_cooldown_ms: Some(4_000),
        half_open_probe_blocks: 2,
    };
    let mut cb = SlidingWindowCircuitBreaker::new(cfg).map_err(|e| e.to_string())?;
    assert_eq!(cb.state(), CircuitBreakerState::Closed);

    let o1 = cb.record_crash(1_000, CrashKind::Segfault);
    assert!(!o1.tripped_quarantine);
    assert_eq!(o1.crashes_in_window, 1);

    let o2 = cb.record_crash(2_000, CrashKind::AbortSignal);
    assert!(!o2.tripped_quarantine);
    assert_eq!(o2.crashes_in_window, 2);

    assert_eq!(cb.crashes_in_window(7_500), 0);

    let o3 = cb.record_crash(8_000, CrashKind::IpcChannelBroken);
    assert!(!o3.tripped_quarantine);
    assert_eq!(o3.crashes_in_window, 1);

    let o4 = cb.record_crash(9_000, CrashKind::OutOfMemory);
    assert!(!o4.tripped_quarantine);
    assert_eq!(o4.crashes_in_window, 2);

    let o5 = cb.record_crash(10_000, CrashKind::UnexpectedExitCode(139));
    assert!(o5.tripped_quarantine);
    assert_eq!(cb.total_crashes(), 5);
    assert_eq!(cb.total_trips(), 1);
    assert!(matches!(
        cb.state(),
        CircuitBreakerState::Open {
            tripped_at_ms: 10_000,
            cooldown_until_ms: Some(14_000)
        }
    ));

    assert!(matches!(
        cb.evaluate_cooldown(13_999),
        CircuitBreakerState::Open { .. }
    ));
    assert!(matches!(
        cb.evaluate_cooldown(14_000),
        CircuitBreakerState::HalfOpen {
            probe_started_ms: 14_000,
            clean_blocks: 0
        }
    ));

    let s1 = cb.record_healthy_block(14_010);
    assert!(matches!(
        s1,
        CircuitBreakerState::HalfOpen {
            clean_blocks: 1,
            ..
        }
    ));
    let s2 = cb.record_healthy_block(14_020);
    assert_eq!(s2, CircuitBreakerState::Closed);

    assert!(CrashKind::Segfault.label_zh().contains("段错误"));
    assert!(CrashKind::UnexpectedExitCode(42).label_zh().contains("42"));
    Ok(())
}

#[test]
fn test_exponential_backoff_determinism_budget_and_healthy_reset() -> Result<(), String> {
    let cfg = ExponentialBackoffConfig {
        initial_delay_ms: 100,
        max_delay_ms: 1_000,
        multiplier_num: 2,
        multiplier_den: 1,
        jitter_ratio_permille: 100,
        max_consecutive_restarts: 4,
        reset_after_healthy_ms: 5_000,
    };
    let mut ctrl_a = ExponentialBackoffController::new(cfg.clone()).map_err(|e| e.to_string())?;
    let mut ctrl_b = ExponentialBackoffController::new(cfg).map_err(|e| e.to_string())?;

    assert_eq!(ctrl_a.compute_base_delay_ms(0), 100);
    assert_eq!(ctrl_a.compute_base_delay_ms(1), 200);
    assert_eq!(ctrl_a.compute_base_delay_ms(2), 400);
    assert_eq!(ctrl_a.compute_base_delay_ms(3), 800);
    assert_eq!(ctrl_a.compute_base_delay_ms(4), 1_000);

    let p0_a = ctrl_a
        .schedule_next_restart("plug-a", 1_000)
        .map_err(|e| e.to_string())?;
    let p0_b = ctrl_b
        .schedule_next_restart("plug-a", 1_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(p0_a, p0_b);
    assert!((100..=110).contains(&p0_a.effective_delay_ms));

    assert!(matches!(
        ctrl_a.verify_restart_allowed("plug-a", p0_a.earliest_restart_ms - 1),
        Err(WatchdogRecoveryError::RestartBackoffActive { .. })
    ));
    assert!(
        ctrl_a
            .verify_restart_allowed("plug-a", p0_a.earliest_restart_ms)
            .is_ok()
    );

    let _ = ctrl_a
        .schedule_next_restart("plug-a", 2_000)
        .map_err(|e| e.to_string())?;
    let _ = ctrl_a
        .schedule_next_restart("plug-a", 3_000)
        .map_err(|e| e.to_string())?;
    let _ = ctrl_a
        .schedule_next_restart("plug-a", 4_000)
        .map_err(|e| e.to_string())?;
    let exhausted = ctrl_a.schedule_next_restart("plug-a", 5_000);
    assert!(matches!(
        exhausted,
        Err(WatchdogRecoveryError::RestartBudgetExhausted {
            max_attempts: 4,
            ..
        })
    ));

    assert!(!ctrl_a.record_healthy_tick(6_000));
    assert!(!ctrl_a.record_healthy_tick(10_999));
    assert!(ctrl_a.record_healthy_tick(11_000));
    assert_eq!(ctrl_a.consecutive_attempts(), 0);
    assert_eq!(ctrl_a.next_allowed_restart_ms(), 0);
    Ok(())
}

#[test]
fn test_anti_click_bypass_smoothing_and_wet_sanitization() -> Result<(), String> {
    let cfg = AntiClickBypassConfig {
        sample_rate_hz: 48_000,
        crossfade_ms: 2.0,
        curve: CrossfadeCurve::EqualPowerCosine,
        fallback_mode: BypassFallbackMode::DryPassthrough,
        dc_offset_clamp_limit: 2.0,
    };
    let mut smoother = AntiClickBypassSmoother::new(cfg).map_err(|e| e.to_string())?;
    assert!(smoother.is_fully_wet());

    let dry = vec![0.5f32; 128];
    let mut wet = vec![0.5f32; 128];
    wet[10] = f32::NAN;
    wet[11] = f32::INFINITY;
    wet[12] = 99.0;
    let mut out = vec![0.0f32; 128];

    smoother.set_target(BypassTarget::Bypassed);
    let stats = smoother
        .process_block(&dry, Some(&wet), &mut out)
        .map_err(|e| e.to_string())?;
    assert_eq!(stats.frames_processed, 128);
    assert_eq!(stats.sanitized_wet_samples, 3);
    assert!(smoother.is_fully_bypassed());
    assert!(out.iter().all(|s| s.is_finite()));
    assert!((out[127] - 0.5).abs() < 1e-5);
    assert_eq!(smoother.total_sanitized_samples(), 3);

    let bad_len = smoother.process_block(&dry, None, &mut out[..64]);
    assert!(matches!(
        bad_len,
        Err(WatchdogRecoveryError::InvalidAudioBuffer { .. })
    ));

    let silent_cfg = AntiClickBypassConfig {
        sample_rate_hz: 48_000,
        crossfade_ms: 1.0,
        curve: CrossfadeCurve::SmoothStep,
        fallback_mode: BypassFallbackMode::SilentMute,
        dc_offset_clamp_limit: 2.0,
    };
    let mut silent = AntiClickBypassSmoother::new(silent_cfg).map_err(|e| e.to_string())?;
    silent.set_target(BypassTarget::Bypassed);
    let mut silent_out = vec![0.0f32; 64];
    let s_stats = silent
        .process_block(&dry[..64], Some(&dry[..64]), &mut silent_out)
        .map_err(|e| e.to_string())?;
    assert!(s_stats.max_sample_delta < 0.05);
    assert!(silent_out[63].abs() < 1e-6);

    let lin_cfg = AntiClickBypassConfig {
        sample_rate_hz: 48_000,
        crossfade_ms: 1.0,
        curve: CrossfadeCurve::Linear,
        fallback_mode: BypassFallbackMode::AttenuatedDry { gain_linear: 0.5 },
        dc_offset_clamp_limit: 2.0,
    };
    let lin = AntiClickBypassSmoother::new(lin_cfg).map_err(|e| e.to_string())?;
    let (w_mid, d_mid) = lin.compute_gains(0.5);
    assert!((w_mid - 0.5).abs() < 1e-9);
    assert!((d_mid - 0.25).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_snapshot_vault_checksum_fallback_and_schema_rejection() -> Result<(), String> {
    let mut vault = SnapshotVault::with_capacity(3).map_err(|e| e.to_string())?;

    let empty_err = vault.save_snapshot("eq-pro", 1, 100, BTreeMap::new(), Vec::new());
    assert!(matches!(
        empty_err,
        Err(WatchdogRecoveryError::SnapshotPayloadEmpty { .. })
    ));

    let mut params1 = BTreeMap::new();
    params1.insert(1, 0.25);
    params1.insert(2, -0.0);
    let s1 = vault
        .save_snapshot("eq-pro", 1, 1_000, params1.clone(), vec![10, 20, 30])
        .map_err(|e| e.to_string())?;
    assert_eq!(s1.revision, 1);

    let mut params1_pos_zero = BTreeMap::new();
    params1_pos_zero.insert(1, 0.25);
    params1_pos_zero.insert(2, 0.0);
    let c1 = compute_snapshot_checksum("eq-pro", 1, s1.revision, &params1, &[10, 20, 30]);
    let c2 = compute_snapshot_checksum("eq-pro", 1, s1.revision, &params1_pos_zero, &[10, 20, 30]);
    assert_eq!(c1, c2);

    let mut params2 = BTreeMap::new();
    params2.insert(1, 0.80);
    let s2 = vault
        .save_snapshot("eq-pro", 1, 2_000, params2, vec![40, 50, 60])
        .map_err(|e| e.to_string())?;
    assert_eq!(s2.revision, 2);
    assert_eq!(vault.snapshot_count("eq-pro"), 2);

    vault
        .corrupt_latest_for_verification("eq-pro", 0xFF)
        .map_err(|e| e.to_string())?;

    let (restored, report) = vault
        .restore_latest_valid("eq-pro", 1)
        .map_err(|e| e.to_string())?;
    assert_eq!(restored.revision, 1);
    assert_eq!(report.restored_revision, 1);
    assert_eq!(report.skipped_corrupted_count, 1);
    assert!(report.checksum_verified);
    assert!(report.summary_zh.contains("跳过损坏快照 1 份"));

    let schema_err = vault.restore_latest_valid("eq-pro", 2);
    assert!(matches!(
        schema_err,
        Err(WatchdogRecoveryError::SnapshotVersionIncompatible {
            snapshot_schema: 1,
            current_schema: 2,
            ..
        })
    ));

    let direct_snap = PluginStateSnapshot::build(
        "eq-pro".to_string(),
        1,
        99,
        3_000,
        params1_pos_zero,
        vec![1, 2, 3],
    )
    .map_err(|e| e.to_string())?;
    assert!(direct_snap.verify_integrity(1).is_ok());
    Ok(())
}

#[test]
fn test_end_to_end_crash_bypass_quarantine_and_recovery_lifecycle() -> Result<(), String> {
    let mut sup = PluginWatchdogSupervisor::with_snapshot_capacity(4).map_err(|e| e.to_string())?;
    sup.register_plugin("vst3-comp", 1, build_default_policy(), 1_000)
        .map_err(|e| e.to_string())?;

    let mut params = BTreeMap::new();
    params.insert(10, -12.0);
    params.insert(20, 4.0);
    let _snap = sup
        .save_plugin_snapshot("vst3-comp", params, vec![0xAA, 0xBB, 0xCC], 1_100)
        .map_err(|e| e.to_string())?;
    assert_eq!(sup.snapshot_vault().snapshot_count("vst3-comp"), 1);

    let c1 = sup
        .report_process_crash("vst3-comp", CrashKind::Segfault, 2_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(c1.state, PluginHealthState::Crashed);
    assert_eq!(c1.bypass_target, BypassTarget::Bypassed);
    let plan1 = c1
        .restart_plan
        .ok_or_else(|| "首次崩溃应生成重启退避计划".to_string())?;

    let dry = vec![0.4f32; 128];
    let mut out = vec![0.0f32; 128];
    let mix1 = sup
        .process_plugin_audio_block("vst3-comp", &dry, None, &mut out)
        .map_err(|e| e.to_string())?;
    assert_eq!(mix1.target, BypassTarget::Bypassed);
    assert!((out[127] - 0.4).abs() < 1e-5);

    let early = sup.attempt_restart_and_recover(
        "vst3-comp",
        1,
        true,
        plan1.earliest_restart_ms.saturating_sub(1),
    );
    assert!(matches!(
        early,
        Err(WatchdogRecoveryError::RestartBackoffActive { .. })
    ));

    let rec1 = sup
        .attempt_restart_and_recover("vst3-comp", 1, true, plan1.earliest_restart_ms)
        .map_err(|e| e.to_string())?;
    assert_eq!(rec1.state, PluginHealthState::Recovering);
    assert!(rec1.restored_snapshot.is_some());

    let c2_t = plan1.earliest_restart_ms + 100;
    let c2 = sup
        .report_process_crash("vst3-comp", CrashKind::IpcChannelBroken, c2_t)
        .map_err(|e| e.to_string())?;
    assert_eq!(c2.state, PluginHealthState::Crashed);

    let c3_t = c2_t + 100;
    let c3 = sup
        .report_process_crash("vst3-comp", CrashKind::AbortSignal, c3_t)
        .map_err(|e| e.to_string())?;
    assert_eq!(c3.state, PluginHealthState::Quarantined);
    assert!(c3.circuit_outcome.tripped_quarantine);

    let blocked = sup.attempt_restart_and_recover("vst3-comp", 1, true, c3_t + 1_000);
    assert!(matches!(
        blocked,
        Err(WatchdogRecoveryError::PluginQuarantined { .. })
    ));

    let released = sup
        .manual_release_quarantine("vst3-comp", c3_t + 2_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(released, PluginHealthState::Recovering);

    let mut t = c3_t + 2_010;
    for step in 0..3 {
        let cb_eval = sup
            .report_audio_callback("vst3-comp", 800, t)
            .map_err(|e| e.to_string())?;
        if step < 2 {
            assert_eq!(cb_eval.state, PluginHealthState::Recovering);
            assert_eq!(cb_eval.bypass_target, BypassTarget::Bypassed);
        } else {
            assert_eq!(cb_eval.state, PluginHealthState::Healthy);
            assert_eq!(cb_eval.bypass_target, BypassTarget::WetActive);
        }
        t += 10;
    }

    let wet = vec![0.8f32; 128];
    let mix2 = sup
        .process_plugin_audio_block("vst3-comp", &dry, Some(&wet), &mut out)
        .map_err(|e| e.to_string())?;
    assert_eq!(mix2.target, BypassTarget::WetActive);
    assert!((out[127] - 0.8).abs() < 1e-5);

    let rec = sup.plugin_record("vst3-comp").map_err(|e| e.to_string())?;
    assert_eq!(rec.schema_version(), 1);
    assert_eq!(rec.breaker_state(), CircuitBreakerState::Closed);
    assert!(rec.bypass_smoother().bypass_progress().abs() < 1e-6);
    assert_eq!(rec.backoff_controller().total_restarts(), 1);
    let _ = sup.snapshot_vault_mut().snapshot_count("vst3-comp");

    let diag1 = sup.diagnostic_report(t + 100);
    let diag2 = sup.diagnostic_report(t + 100);
    assert_eq!(
        diag1.state_fingerprint_fnv1a64,
        diag2.state_fingerprint_fnv1a64
    );
    assert_eq!(diag1.total_plugins, 1);
    assert_eq!(diag1.total_crashes, 3);
    assert_eq!(diag1.total_restarts, 1);
    assert!(diag1.quarantined_plugins.is_empty());
    assert!(diag1.summary_zh.contains("累计崩溃 3 次"));
    Ok(())
}

use super::{
    AudioEngineBudget, CallbackSample, GuardConfig, MuteRecoveryMode, OverloadMuteError,
    OverloadMuteGuard, ProtectionAction, ProtectionState, SpikeSlidingWindow, ThresholdConfig,
    TrackLoadProfile, TrackPriorityTier, TriggerReason, WindowRecord,
};

fn build_test_guard(
    recovery_mode: MuteRecoveryMode,
) -> Result<OverloadMuteGuard, OverloadMuteError> {
    let budget = AudioEngineBudget::new(48_000, 480)?;
    assert_eq!(budget.deadline_us(), 10_000);
    let thresholds = ThresholdConfig {
        recover_load_bps: 5_000,
        warn_load_bps: 7_000,
        shed_load_bps: 8_500,
        mute_load_bps: 10_000,
        spike_threshold_bps: 8_800,
        catastrophic_load_bps: 15_000,
        window_spike_rate_bps: 5_000,
        consecutive_spikes_to_shed: 2,
        consecutive_underruns_to_mute: 3,
        cooldown_callbacks: 4,
        recovery_stable_callbacks: 3,
        fade_out_ms: 12,
        fade_in_ms: 35,
        tracks_restored_per_step: 1,
        max_shed_tracks_per_event: 2,
        recovery_mode,
    };
    let config = GuardConfig::new(budget, thresholds, 8, 64)?;
    OverloadMuteGuard::new(config)
}

fn register_sample_tracks(guard: &mut OverloadMuteGuard) -> Result<(), OverloadMuteError> {
    let master = TrackLoadProfile::new(1, "主总线".to_string(), TrackPriorityTier::MasterBus, 500)?;
    let monitor = TrackLoadProfile::new(
        2,
        "实时监听".to_string(),
        TrackPriorityTier::LiveInputMonitor,
        800,
    )?;
    let mut armed_pad = TrackLoadProfile::new(
        3,
        "录音和声".to_string(),
        TrackPriorityTier::HarmonicPad,
        2_000,
    )?;
    armed_pad.is_armed = true;
    let ambient = TrackLoadProfile::new(
        4,
        "环境铺底".to_string(),
        TrackPriorityTier::BackgroundAmbient,
        1_200,
    )?;
    let fx_return = TrackLoadProfile::new(
        5,
        "混响返回".to_string(),
        TrackPriorityTier::EffectReturn,
        1_800,
    )?;
    let bounce = TrackLoadProfile::new(
        6,
        "离线预渲染".to_string(),
        TrackPriorityTier::OfflineBounce,
        900,
    )?;
    let fx_return_light = TrackLoadProfile::new(
        7,
        "延迟返回".to_string(),
        TrackPriorityTier::EffectReturn,
        700,
    )?;
    guard.register_track(master)?;
    guard.register_track(monitor)?;
    guard.register_track(armed_pad)?;
    guard.register_track(ambient)?;
    guard.register_track(fx_return)?;
    guard.register_track(bounce)?;
    guard.register_track(fx_return_light)?;
    Ok(())
}

#[test]
fn budget_and_config_validation_rejects_invalid_values_in_zh() -> Result<(), OverloadMuteError> {
    let sr_err = AudioEngineBudget::new(4_000, 256);
    assert!(sr_err.is_err());
    if let Err(err) = sr_err {
        assert!(err.message_zh().contains("采样率无效"));
    }

    let buf_err = AudioEngineBudget::new(48_000, 8);
    assert!(buf_err.is_err());
    if let Err(err) = buf_err {
        assert!(err.message_zh().contains("缓冲区帧数无效"));
    }

    let mut bad_th = ThresholdConfig::studio_default();
    bad_th.recover_load_bps = 7_500;
    let order_err = bad_th.validate();
    assert!(order_err.is_err());
    if let Err(err) = order_err {
        assert!(err.message_zh().contains("阈值顺序无效"));
    }

    let live = GuardConfig::live_performance(48_000, 128)?;
    assert_eq!(
        live.thresholds.recovery_mode,
        MuteRecoveryMode::LatchUntilManualReset
    );
    let mix = GuardConfig::heavy_mixing(96_000, 512)?;
    assert_eq!(mix.window_size, 64);
    Ok(())
}

#[test]
fn sliding_window_computes_percentiles_and_evicts_oldest() -> Result<(), OverloadMuteError> {
    let mut win = SpikeSlidingWindow::new(5)?;
    let loads = [1_000_u32, 2_000, 3_000, 9_500, 10_500, 4_000];
    for (idx, load) in loads.into_iter().enumerate() {
        let is_timeout = load > 10_000;
        let is_spike = load >= 9_000;
        win.push(WindowRecord {
            seq: (idx + 1) as u64,
            elapsed_us: u64::from(load),
            load_bps: load,
            is_spike,
            is_timeout,
            is_underrun: is_timeout,
        });
    }
    assert_eq!(win.len(), 5);
    let stats = win.stats();
    assert_eq!(stats.avg_load_bps, 5_800);
    assert_eq!(stats.peak_load_bps, 10_500);
    assert_eq!(stats.p95_load_bps, 10_500);
    assert_eq!(stats.p99_load_bps, 10_500);
    assert_eq!(stats.spike_count, 2);
    assert_eq!(stats.timeout_count, 1);
    assert_eq!(stats.underrun_count, 1);
    assert_eq!(stats.spike_rate_bps, 4_000);
    assert_eq!(stats.underrun_rate_bps, 2_000);
    Ok(())
}

#[test]
fn track_shedding_priority_respects_protection_and_tier_order() -> Result<(), OverloadMuteError> {
    let mut guard = build_test_guard(MuteRecoveryMode::AutoAfterCooldown)?;
    register_sample_tracks(&mut guard)?;

    let plan = guard.plan_load_shed(3_500, 4);
    assert_eq!(plan.protected_skipped_count, 3);
    assert_eq!(plan.selected_track_ids, vec![6, 4, 5]);
    assert_eq!(plan.estimated_saved_bps, 3_900);

    guard.update_track_flags(6, false, false, true, false)?;
    let plan_after_pin = guard.plan_load_shed(2_500, 3);
    assert_eq!(plan_after_pin.protected_skipped_count, 4);
    assert_eq!(plan_after_pin.selected_track_ids, vec![4, 5]);
    assert_eq!(plan_after_pin.estimated_saved_bps, 3_000);
    Ok(())
}

#[test]
fn consecutive_underruns_trigger_cooldown_mute_and_hysteresis_recovery()
-> Result<(), OverloadMuteError> {
    let mut guard = build_test_guard(MuteRecoveryMode::AutoAfterCooldown)?;
    register_sample_tracks(&mut guard)?;

    let s1 = guard.ingest_callback(CallbackSample {
        seq: 1,
        elapsed_us: 10_500,
        underrun_reported: false,
    })?;
    assert_eq!(s1.current_state, ProtectionState::LoadShedding);
    assert_eq!(s1.action, ProtectionAction::BypassTracks);
    assert_eq!(s1.bypassed_now, vec![6, 4]);

    let s2 = guard.ingest_callback(CallbackSample {
        seq: 2,
        elapsed_us: 10_600,
        underrun_reported: false,
    })?;
    assert_eq!(s2.current_state, ProtectionState::LoadShedding);

    let s3 = guard.ingest_callback(CallbackSample {
        seq: 3,
        elapsed_us: 10_800,
        underrun_reported: false,
    })?;
    assert_eq!(s3.current_state, ProtectionState::MutedCooldown);
    assert_eq!(s3.action, ProtectionAction::EnterMuteFadeOut);
    assert_eq!(s3.reason, TriggerReason::ConsecutiveUnderrunsExceeded);
    assert_eq!(s3.fade_ms, Some(12));
    assert_eq!(s3.cooldown_remaining, 4);

    let s4 = guard.ingest_callback(CallbackSample {
        seq: 4,
        elapsed_us: 3_000,
        underrun_reported: false,
    })?;
    assert_eq!(s4.current_state, ProtectionState::MutedCooldown);
    assert_eq!(s4.cooldown_remaining, 3);

    let s5 = guard.ingest_callback(CallbackSample {
        seq: 5,
        elapsed_us: 7_500,
        underrun_reported: false,
    })?;
    assert_eq!(s5.current_state, ProtectionState::MutedCooldown);
    assert_eq!(s5.cooldown_remaining, 4);

    for seq in 6..=8 {
        let out = guard.ingest_callback(CallbackSample {
            seq,
            elapsed_us: 2_500,
            underrun_reported: false,
        })?;
        assert_eq!(out.current_state, ProtectionState::MutedCooldown);
    }

    let s9 = guard.ingest_callback(CallbackSample {
        seq: 9,
        elapsed_us: 2_500,
        underrun_reported: false,
    })?;
    assert_eq!(s9.current_state, ProtectionState::Recovering);
    assert_eq!(s9.reason, TriggerReason::CooldownElapsed);
    assert_eq!(s9.fade_ms, Some(35));
    assert_eq!(s9.restored_now.len(), 1);

    let mut seq = 10;
    while guard.state() != ProtectionState::Normal && seq < 40 {
        let _ = guard.ingest_callback(CallbackSample {
            seq,
            elapsed_us: 2_000,
            underrun_reported: false,
        })?;
        seq += 1;
    }
    assert_eq!(guard.state(), ProtectionState::Normal);
    assert!(guard.snapshot().auto_bypassed_track_ids.is_empty());
    Ok(())
}

#[test]
fn hysteresis_band_prevents_early_recovery_from_warning() -> Result<(), OverloadMuteError> {
    let mut guard = build_test_guard(MuteRecoveryMode::AutoAfterCooldown)?;
    let w1 = guard.ingest_callback(CallbackSample {
        seq: 1,
        elapsed_us: 7_200,
        underrun_reported: false,
    })?;
    assert_eq!(w1.current_state, ProtectionState::Warning);
    assert_eq!(w1.action, ProtectionAction::EmitWarning);

    for seq in 2..=6 {
        let out = guard.ingest_callback(CallbackSample {
            seq,
            elapsed_us: 6_000,
            underrun_reported: false,
        })?;
        assert_eq!(out.current_state, ProtectionState::Warning);
        assert_eq!(out.recovery_stable_progress, 0);
    }

    for seq in 7..=8 {
        let out = guard.ingest_callback(CallbackSample {
            seq,
            elapsed_us: 4_000,
            underrun_reported: false,
        })?;
        assert_eq!(out.current_state, ProtectionState::Warning);
    }
    let done = guard.ingest_callback(CallbackSample {
        seq: 9,
        elapsed_us: 4_000,
        underrun_reported: false,
    })?;
    assert_eq!(done.current_state, ProtectionState::Normal);
    assert_eq!(done.action, ProtectionAction::RestoreComplete);
    Ok(())
}

#[test]
fn latch_mode_requires_manual_reset_and_catastrophic_overrun_trips_immediately()
-> Result<(), OverloadMuteError> {
    let mut guard = build_test_guard(MuteRecoveryMode::LatchUntilManualReset)?;
    register_sample_tracks(&mut guard)?;

    let not_latched = guard.reset_latch(1);
    assert!(not_latched.is_err());
    if let Err(err) = not_latched {
        assert!(err.message_zh().contains("未处于锁定静音"));
    }

    let trip = guard.ingest_callback(CallbackSample {
        seq: 1,
        elapsed_us: 16_000,
        underrun_reported: false,
    })?;
    assert_eq!(trip.current_state, ProtectionState::MutedLatched);
    assert_eq!(trip.action, ProtectionAction::LatchMute);
    assert_eq!(trip.reason, TriggerReason::CatastrophicOverrun);

    let still_latched = guard.ingest_callback(CallbackSample {
        seq: 2,
        elapsed_us: 1_500,
        underrun_reported: false,
    })?;
    assert_eq!(still_latched.current_state, ProtectionState::MutedLatched);

    let released = guard.reset_latch(3)?;
    assert_eq!(released.previous_state, ProtectionState::MutedLatched);
    assert_eq!(released.current_state, ProtectionState::LoadShedding);
    assert_eq!(released.reason, TriggerReason::ManualReset);
    Ok(())
}

#[test]
fn callback_sequence_and_track_management_enforce_invariants() -> Result<(), OverloadMuteError> {
    let mut guard = build_test_guard(MuteRecoveryMode::AutoAfterCooldown)?;
    register_sample_tracks(&mut guard)?;

    let dup = TrackLoadProfile::new(4, "重复轨".to_string(), TrackPriorityTier::HarmonicPad, 100)?;
    let dup_err = guard.register_track(dup);
    assert!(dup_err.is_err());
    if let Err(err) = dup_err {
        assert!(err.message_zh().contains("音轨编号重复"));
    }

    let _ = guard.ingest_callback(CallbackSample {
        seq: 10,
        elapsed_us: 2_000,
        underrun_reported: false,
    })?;
    let order_err = guard.ingest_callback(CallbackSample {
        seq: 10,
        elapsed_us: 2_000,
        underrun_reported: false,
    });
    assert!(order_err.is_err());
    if let Err(err) = order_err {
        assert!(err.message_zh().contains("未严格递增"));
    }

    let manual = guard.manual_mute(11)?;
    assert_eq!(manual.current_state, ProtectionState::MutedLatched);
    assert!(guard.state().is_muted());
    assert!(guard.state().is_degraded());

    let summary = guard.render_status_summary_zh();
    assert!(summary.contains("状态：锁定静音"));
    assert!(summary.contains("窗口峰值"));
    assert!(!guard.audit_log().is_empty());
    Ok(())
}

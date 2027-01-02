use super::{
    ChannelRouteEntry, ClockProtectionState, ClockSourceMode, DualOpticalFailoverController,
    FailoverPolicyConfig, FailoverReason, MadiFrameMode, MadiSpecError, OpticalLinkRole,
    OpticalLinkTelemetry, OpticalSignalState, ProtectionAction,
};

#[test]
fn test_default_policy_and_64ch_routes() {
    let policy = FailoverPolicyConfig::default();
    assert!(policy.validate().is_ok());
    let mut ctrl = match DualOpticalFailoverController::new(policy) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!(ctrl.configure_default_routes().is_ok());
    assert_eq!(ctrl.channel_routes().len(), 64);
    assert_eq!(ctrl.active_link(), OpticalLinkRole::Primary);
    assert_eq!(ctrl.clock_source(), ClockSourceMode::MadiPrimary);
}

#[test]
fn test_invalid_policy_and_channel_errors_in_chinese() {
    let mut bad = FailoverPolicyConfig::default();
    bad.active_channels = 65;
    let err = bad.validate().err();
    assert!(matches!(
        err,
        Some(MadiSpecError::InvalidActiveChannels {
            active: 65,
            max_channels: 64
        })
    ));
    let msg = format!("{}", err.map(|e| e.to_string()).unwrap_or_default());
    assert!(msg.contains("启用通道数无效"));

    let mut bad_smux = FailoverPolicyConfig::default();
    bad_smux.frame_mode = MadiFrameMode::Ch32At96k;
    bad_smux.active_channels = 33;
    assert!(bad_smux.validate().is_err());

    let mut bad_rec = FailoverPolicyConfig::default();
    bad_rec.min_switch_holdoff_ms = 500;
    bad_rec.recovery_stable_ms = 100;
    assert!(bad_rec.validate().is_err());
}

#[test]
fn test_duplicate_physical_slot_rejected() {
    let mut ctrl = match DualOpticalFailoverController::new(FailoverPolicyConfig::default()) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!(ctrl.configure_default_routes().is_ok());
    let dup = ChannelRouteEntry {
        logical_channel: 2,
        physical_slot: 1,
        primary_enabled: true,
        secondary_enabled: true,
        mute_on_unlock: true,
    };
    let err = ctrl.upsert_channel_route(dup).err();
    assert_eq!(err, Some(MadiSpecError::DuplicatePhysicalSlot { slot: 1 }));
}

#[test]
fn test_failover_on_primary_loss_of_signal() {
    let mut ctrl = match DualOpticalFailoverController::new(FailoverPolicyConfig::default()) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!(ctrl.configure_default_routes().is_ok());

    let mut primary = OpticalLinkTelemetry::nominal(OpticalLinkRole::Primary, 48_000);
    primary.signal_state = OpticalSignalState::LossOfSignal;
    let secondary = OpticalLinkTelemetry::nominal(OpticalLinkRole::Secondary, 48_000);

    let decision = match ctrl.step(1000, &primary, &secondary) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "切换评估失败: {e}");
            return;
        }
    };
    assert!(decision.switched);
    assert_eq!(decision.action, ProtectionAction::SwitchToStandby);
    assert_eq!(decision.active_link, OpticalLinkRole::Secondary);
    assert_eq!(decision.clock_source, ClockSourceMode::MadiSecondary);
    assert_eq!(decision.reason, Some(FailoverReason::LossOfSignal));
    assert!(!decision.output_muted);
    assert_eq!(ctrl.switch_count(), 1);
    assert_eq!(ctrl.unlock_count(), 1);
}

#[test]
fn test_auto_revert_after_primary_stabilizes() {
    let mut policy = FailoverPolicyConfig::default();
    policy.min_switch_holdoff_ms = 100;
    policy.recovery_stable_ms = 2000;
    let mut ctrl = match DualOpticalFailoverController::new(policy) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let mut primary = OpticalLinkTelemetry::nominal(OpticalLinkRole::Primary, 48_000);
    primary.signal_state = OpticalSignalState::LossOfSignal;
    let secondary = OpticalLinkTelemetry::nominal(OpticalLinkRole::Secondary, 48_000);
    assert!(ctrl.step(100, &primary, &secondary).is_ok());
    assert_eq!(ctrl.active_link(), OpticalLinkRole::Secondary);

    primary.signal_state = OpticalSignalState::Locked;
    primary.consecutive_stable_ms = 500;
    let d1 = match ctrl.step(300, &primary, &secondary) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "回切等待阶段失败: {e}");
            return;
        }
    };
    assert_eq!(d1.active_link, OpticalLinkRole::Secondary);
    assert!(!d1.switched);

    primary.consecutive_stable_ms = 2500;
    let d2 = match ctrl.step(2600, &primary, &secondary) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "回切阶段失败: {e}");
            return;
        }
    };
    assert!(d2.switched);
    assert_eq!(d2.action, ProtectionAction::RecoverToPrimary);
    assert_eq!(d2.active_link, OpticalLinkRole::Primary);
    assert_eq!(d2.clock_source, ClockSourceMode::MadiPrimary);
    assert_eq!(ctrl.switch_count(), 2);
}

#[test]
fn test_dual_clock_unlock_holdover_then_internal_fallback() {
    let mut policy = FailoverPolicyConfig::default();
    policy.holdover_window_ms = 1000;
    let mut ctrl = match DualOpticalFailoverController::new(policy) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!(ctrl.configure_default_routes().is_ok());

    let mut primary = OpticalLinkTelemetry::nominal(OpticalLinkRole::Primary, 48_000);
    let mut secondary = OpticalLinkTelemetry::nominal(OpticalLinkRole::Secondary, 48_000);
    primary.signal_state = OpticalSignalState::ClockUnlocked;
    secondary.signal_state = OpticalSignalState::ClockUnlocked;

    let d1 = match ctrl.step(1000, &primary, &secondary) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "失锁进入保持失败: {e}");
            return;
        }
    };
    assert_eq!(d1.action, ProtectionAction::MuteAndHoldoff);
    assert_eq!(d1.clock_state, ClockProtectionState::Holdover);
    assert!(d1.output_muted);
    assert_eq!(ctrl.muted_channels().len(), 64);

    let d2 = match ctrl.step(2200, &primary, &secondary) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "失锁兜底内部时钟失败: {e}");
            return;
        }
    };
    assert_eq!(d2.action, ProtectionAction::LockInternalFallback);
    assert_eq!(d2.clock_state, ClockProtectionState::FallbackInternal);
    assert_eq!(d2.clock_source, ClockSourceMode::Internal);
    assert!(d2.output_muted);

    primary.signal_state = OpticalSignalState::Locked;
    secondary.signal_state = OpticalSignalState::Locked;
    let cleared = match ctrl.clear_unlock_mute(3000, &primary, &secondary) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "解除静音失败: {e}");
            return;
        }
    };
    assert!(cleared);
    assert!(!ctrl.is_output_muted());
    assert!(ctrl.muted_channels().is_empty());
}

#[test]
fn test_sample_rate_mismatch_mutes_safely() {
    let mut ctrl = match DualOpticalFailoverController::new(FailoverPolicyConfig::default()) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!(ctrl.configure_default_routes().is_ok());
    let primary = OpticalLinkTelemetry::nominal(OpticalLinkRole::Primary, 48_000);
    let secondary = OpticalLinkTelemetry::nominal(OpticalLinkRole::Secondary, 44_100);
    let d = match ctrl.step(500, &primary, &secondary) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "采样率不匹配评估失败: {e}");
            return;
        }
    };
    assert_eq!(d.reason, Some(FailoverReason::SampleRateMismatch));
    assert_eq!(d.clock_state, ClockProtectionState::MutedSafe);
    assert!(d.output_muted);
}

#[test]
fn test_ber_and_power_drop_triggers_failover() {
    let mut ctrl = match DualOpticalFailoverController::new(FailoverPolicyConfig::default()) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let mut primary = OpticalLinkTelemetry::nominal(OpticalLinkRole::Primary, 48_000);
    primary.ber_ppm = 25.0;
    primary.optical_power_dbm = -25.0;
    let secondary = OpticalLinkTelemetry::nominal(OpticalLinkRole::Secondary, 48_000);
    let d = match ctrl.step(100, &primary, &secondary) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "误码率切换失败: {e}");
            return;
        }
    };
    assert!(d.switched);
    assert_eq!(d.active_link, OpticalLinkRole::Secondary);
}

#[test]
fn test_force_failover_and_audit_report() {
    let mut ctrl = match DualOpticalFailoverController::new(FailoverPolicyConfig::default()) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!(ctrl.configure_default_routes().is_ok());
    assert_eq!(
        ctrl.force_failover(100, OpticalLinkRole::Secondary, "   ")
            .err(),
        Some(MadiSpecError::EmptyReasonDetail)
    );
    let ev = match ctrl.force_failover(200, OpticalLinkRole::Secondary, "例行巡检主光纤") {
        Ok(e) => e,
        Err(e) => {
            assert!(false, "强制切换失败: {e}");
            return;
        }
    };
    assert_eq!(ev.reason, FailoverReason::ManualOverride);
    assert_eq!(ctrl.active_link(), OpticalLinkRole::Secondary);
    let report = ctrl.build_audit_report(250);
    assert_eq!(report.mapped_channel_count, 64);
    assert_eq!(report.switch_count, 1);
    assert_eq!(report.recent_event_count, 1);
}

#[test]
fn test_channel_mute_toggle_and_bounds() {
    let mut ctrl = match DualOpticalFailoverController::new(FailoverPolicyConfig::default()) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!(ctrl.set_channel_muted(1, true).is_ok());
    assert!(ctrl.muted_channels().contains(&1));
    assert!(ctrl.set_channel_muted(1, false).is_ok());
    assert!(!ctrl.muted_channels().contains(&1));
    assert!(ctrl.set_channel_muted(0, true).is_err());
    assert!(ctrl.set_channel_muted(65, true).is_err());
}

#[test]
fn test_smux_96k_and_192k_validation() {
    let mut p96 = FailoverPolicyConfig::default();
    p96.frame_mode = MadiFrameMode::Ch32At96k;
    p96.active_channels = 32;
    let ctrl96 = match DualOpticalFailoverController::new(p96) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "96k初始化失败: {e}");
            return;
        }
    };
    let bad_rate = OpticalLinkTelemetry::nominal(OpticalLinkRole::Primary, 48_000);
    assert!(ctrl96.evaluate_link(&bad_rate).is_err());
    let ok_rate = OpticalLinkTelemetry::nominal(OpticalLinkRole::Primary, 96_000);
    assert!(ctrl96.evaluate_link(&ok_rate).is_ok());

    let mut p192 = FailoverPolicyConfig::default();
    p192.frame_mode = MadiFrameMode::Ch16At192k;
    p192.active_channels = 16;
    assert_eq!(MadiFrameMode::Ch16At192k.smux_factor(), 4);
    assert!(DualOpticalFailoverController::new(p192).is_ok());
}

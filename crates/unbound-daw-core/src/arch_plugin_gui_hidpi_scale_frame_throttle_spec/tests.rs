use super::{
    AudioLoadLevel, DisplayDescriptor, FrameScheduleOutcome, FrameThrottleConfig,
    FrameThrottleInput, GuiScaleThrottleError, LogicalSize, PhysicalSize, PluginGuiCapabilities,
    PluginGuiProtocol, PluginGuiScaleThrottleSpec, PowerMode, ScaleDecisionReason, ScaleFactorBps,
    ScaleNegotiationMode, ThermalPressureLevel, ThrottleReason, WindowVisibilityState,
    evaluate_throttle_policy, min_frame_interval_us, negotiate_plugin_scale, quantize_scale_step,
    snap_fps_to_display_divisor, snap_to_integer_scale,
};

fn sample_display_60hz_2x() -> DisplayDescriptor {
    DisplayDescriptor {
        display_id: 1,
        scale_bps: 20_000,
        refresh_millihz: 60_000,
        vrr_supported: false,
        hdr_enabled: false,
    }
}

fn sample_display_120hz_150() -> DisplayDescriptor {
    DisplayDescriptor {
        display_id: 2,
        scale_bps: 15_000,
        refresh_millihz: 120_000,
        vrr_supported: false,
        hdr_enabled: true,
    }
}

fn sample_caps(plugin_id: &str, supports_fractional: bool, dynamic: bool) -> PluginGuiCapabilities {
    PluginGuiCapabilities {
        plugin_id: plugin_id.to_owned(),
        protocol: PluginGuiProtocol::Clap,
        supports_fractional_scale: supports_fractional,
        supports_dynamic_rescale: dynamic,
        supports_transparent_backing: false,
        min_scale_bps: 10_000,
        max_scale_bps: 30_000,
        min_logical_size: LogicalSize {
            width: 320,
            height: 240,
        },
        max_logical_size: LogicalSize {
            width: 1920,
            height: 1080,
        },
        preferred_fps: 60,
        can_resize_while_hidden: false,
    }
}

#[test]
fn scale_factor_math_and_rounding() {
    let scale = match ScaleFactorBps::from_bps(15_000) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(scale.value(), 15_000);
    assert_eq!(scale.to_percent_rounded(), 150);
    assert!(!scale.is_integer_multiple());
    let physical = scale.apply_to_logical(LogicalSize {
        width: 801,
        height: 501,
    });
    assert_eq!(
        physical,
        PhysicalSize {
            width: 1202,
            height: 752
        }
    );
    assert!(matches!(
        ScaleFactorBps::from_bps(0),
        Err(GuiScaleThrottleError::InvalidScaleFactor { scale_bps: 0 })
    ));
    assert!(matches!(
        ScaleFactorBps::from_bps(50_000),
        Err(GuiScaleThrottleError::ScaleFactorOutOfRange { .. })
    ));
}

#[test]
fn quantize_and_integer_snap() {
    assert_eq!(quantize_scale_step(13_800, 2_500), Ok(15_000));
    assert_eq!(quantize_scale_step(11_200, 2_500), Ok(10_000));
    assert_eq!(
        quantize_scale_step(10_000, 0),
        Err(GuiScaleThrottleError::InvalidDprStep { step_bps: 0 })
    );
    assert_eq!(snap_to_integer_scale(14_999), 10_000);
    assert_eq!(snap_to_integer_scale(15_000), 20_000);
    assert_eq!(snap_to_integer_scale(8_000), 10_000);
}

#[test]
fn negotiate_fractional_fallback_and_clamping() {
    let display = sample_display_120hz_150();
    let caps = sample_caps("eq.pro", false, false);
    let decision = match negotiate_plugin_scale(
        &caps,
        display,
        ScaleNegotiationMode::SystemDpr,
        LogicalSize {
            width: 200,
            height: 2000,
        },
        Some(10_000),
        2_500,
    ) {
        Ok(d) => d,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(decision.effective_scale_bps, 20_000);
    assert_eq!(
        decision.logical_size,
        LogicalSize {
            width: 320,
            height: 1080
        }
    );
    assert_eq!(
        decision.backing_store_size,
        PhysicalSize {
            width: 640,
            height: 2160
        }
    );
    assert!(decision.quantized);
    assert!(decision.fallback_applied);
    assert!(decision.requires_recreate_surface);
    assert_eq!(
        decision.reason,
        ScaleDecisionReason::IntegerSnappedByCapability
    );
}

#[test]
fn negotiate_override_and_range_clamp() {
    let display = sample_display_60hz_2x();
    let caps = sample_caps("synth.wave", true, true);
    let decision = match negotiate_plugin_scale(
        &caps,
        display,
        ScaleNegotiationMode::FixedOverride { scale_bps: 40_000 },
        LogicalSize {
            width: 640,
            height: 480,
        },
        Some(20_000),
        2_500,
    ) {
        Ok(d) => d,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(decision.effective_scale_bps, 30_000);
    assert!(decision.fallback_applied);
    assert!(!decision.requires_recreate_surface);
    assert_eq!(decision.reason, ScaleDecisionReason::ClampedToPluginRange);
}

#[test]
fn display_divisor_and_interval_math() {
    let d120 = sample_display_120hz_150();
    assert_eq!(snap_fps_to_display_divisor(120, d120), (120, 1));
    assert_eq!(snap_fps_to_display_divisor(50, d120), (40, 3));
    assert_eq!(snap_fps_to_display_divisor(30, d120), (30, 4));

    let vrr = DisplayDescriptor {
        vrr_supported: true,
        ..d120
    };
    assert_eq!(snap_fps_to_display_divisor(50, vrr), (50, 1));
    assert_eq!(min_frame_interval_us(60), 16_666);
    assert_eq!(min_frame_interval_us(0), u64::MAX);
}

#[test]
fn throttle_policy_visibility_thermal_power_audio() {
    let cfg = FrameThrottleConfig::standard();
    let caps = sample_caps("meter.peak", true, true);
    let d120 = sample_display_120hz_150();

    let hidden = match evaluate_throttle_policy(
        &cfg,
        &caps,
        d120,
        FrameThrottleInput {
            visibility: WindowVisibilityState::Hidden,
            thermal: ThermalPressureLevel::Nominal,
            power: PowerMode::HighPerformance,
            audio_load: AudioLoadLevel::Low,
            has_pending_user_input: false,
        },
        0,
        false,
    ) {
        Ok(d) => d,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(hidden.suspended);
    assert_eq!(hidden.target_fps, 0);
    assert_eq!(hidden.primary_reason, ThrottleReason::VisibilitySuspended);

    let overloaded = match evaluate_throttle_policy(
        &cfg,
        &caps,
        d120,
        FrameThrottleInput {
            visibility: WindowVisibilityState::VisibleFocused,
            thermal: ThermalPressureLevel::Serious,
            power: PowerMode::Balanced,
            audio_load: AudioLoadLevel::OverloadRisk,
            has_pending_user_input: false,
        },
        0,
        false,
    ) {
        Ok(d) => d,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(!overloaded.suspended);
    assert_eq!(overloaded.target_fps, 15);
    assert_eq!(
        overloaded.primary_reason,
        ThrottleReason::AudioProtectionThrottled
    );
}

#[test]
fn coordinator_display_hysteresis_and_backpressure_recovery() {
    let mut cfg = FrameThrottleConfig::standard();
    cfg.display_switch_hysteresis_frames = 3;
    cfg.backpressure_drop_threshold = 2;
    cfg.recovery_stable_frames = 3;
    cfg.target_frame_budget_us = 10_000;

    let mut spec = match PluginGuiScaleThrottleSpec::new(cfg) {
        Ok(s) => s,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(spec.register_display(sample_display_60hz_2x()).is_ok());
    assert!(spec.register_display(sample_display_120hz_150()).is_ok());
    assert_eq!(spec.total_active_displays(), 2);

    let caps = sample_caps("comp.bus", true, true);
    assert!(
        spec.register_plugin_window(
            caps,
            1,
            ScaleNegotiationMode::SystemDpr,
            LogicalSize {
                width: 800,
                height: 600
            }
        )
        .is_ok()
    );
    assert_eq!(spec.total_registered_windows(), 1);

    let sw1 = match spec.evaluate_display_switch("comp.bus", 2) {
        Ok(d) => d,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(!sw1.switched);
    assert_eq!(sw1.pending_frames, 1);

    let sw2 = match spec.evaluate_display_switch("comp.bus", 2) {
        Ok(d) => d,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(!sw2.switched);
    assert_eq!(sw2.pending_frames, 2);

    let sw3 = match spec.evaluate_display_switch("comp.bus", 2) {
        Ok(d) => d,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(sw3.switched);
    assert_eq!(sw3.active_display_id, 2);

    assert!(
        spec.record_frame_timing("comp.bus", 1_000, 15_000, false)
            .is_ok()
    );
    assert!(
        spec.record_frame_timing("comp.bus", 18_000, 16_000, true)
            .is_ok()
    );
    let snap_bp = spec.build_telemetry_snapshot();
    let entry_bp = match snap_bp.get("comp.bus") {
        Some(v) => v,
        None => return assert!(false, "缺少插件遥测条目"),
    };
    assert_eq!(entry_bp.backpressure_level, 1);
    assert_eq!(entry_bp.dropped_frames, 1);

    assert!(
        spec.record_frame_timing("comp.bus", 40_000, 4_000, false)
            .is_ok()
    );
    assert!(
        spec.record_frame_timing("comp.bus", 60_000, 4_000, false)
            .is_ok()
    );
    assert!(
        spec.record_frame_timing("comp.bus", 80_000, 4_000, false)
            .is_ok()
    );
    let snap_rec = spec.build_telemetry_snapshot();
    let entry_rec = match snap_rec.get("comp.bus") {
        Some(v) => v,
        None => return assert!(false, "缺少插件遥测条目"),
    };
    assert_eq!(entry_rec.backpressure_level, 0);
}

#[test]
fn schedule_outcome_and_error_messages_chinese() {
    let mut spec = match PluginGuiScaleThrottleSpec::new(FrameThrottleConfig::standard()) {
        Ok(s) => s,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(spec.register_display(sample_display_60hz_2x()).is_ok());
    let caps = sample_caps("reverb.hall", true, true);
    assert!(
        spec.register_plugin_window(
            caps,
            1,
            ScaleNegotiationMode::SystemDpr,
            LogicalSize {
                width: 640,
                height: 400
            }
        )
        .is_ok()
    );
    assert!(spec.pin_high_priority("reverb.hall").is_ok());

    let first = match spec.should_render_frame(
        "reverb.hall",
        10_000,
        true,
        false,
        WindowVisibilityState::VisibleFocused,
    ) {
        Ok(o) => o,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(matches!(first, FrameScheduleOutcome::RenderNow { .. }));
    assert!(
        spec.record_frame_timing("reverb.hall", 10_000, 3_000, false)
            .is_ok()
    );

    let too_soon = match spec.should_render_frame(
        "reverb.hall",
        15_000,
        true,
        false,
        WindowVisibilityState::VisibleFocused,
    ) {
        Ok(o) => o,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(matches!(
        too_soon,
        FrameScheduleOutcome::SkipIntervalNotElapsed { .. }
    ));

    let clean = match spec.should_render_frame(
        "reverb.hall",
        30_000,
        false,
        false,
        WindowVisibilityState::VisibleFocused,
    ) {
        Ok(o) => o,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(matches!(clean, FrameScheduleOutcome::SkipCleanFrame { .. }));

    let mono_err = spec.record_frame_timing("reverb.hall", 5_000, 1_000, false);
    assert!(matches!(
        mono_err,
        Err(GuiScaleThrottleError::NonMonotonicTimestamp { .. })
    ));
    if let Err(err) = mono_err {
        let msg = err.to_string();
        assert!(msg.contains("单调递增"));
    }
}

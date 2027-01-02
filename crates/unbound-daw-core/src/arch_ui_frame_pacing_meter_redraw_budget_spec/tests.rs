use super::{
    CoalescePolicy, DamageLayer, DegradationTier, DirtyRect, EnvironmentContext, FrameBudgetPolicy,
    FramePacingController, FramePacingError, FrameTelemetrySample, MeterBallisticsSpec,
    MeterBallisticsState, PacingHealthState, PowerSourceState, RefreshProfile, ScheduleAction,
    SelfHealingPolicy, StageBudgetSharesBps, ThermalPressureLevel, ThrottlePolicy, ViewportBounds,
    VisualWidgetKind, VrrEnvelope, WidgetPriorityClass, WidgetRedrawRequest, WidgetVisibility,
    WindowFocusState, coalesce_dirty_regions, decode_policy_text, diff_pacing_plans,
    encode_policy_text, evaluate_meter_ballistics, evaluate_throttle_decision,
    render_canonical_report, schedule_frame_redraws,
};

fn make_rect(layer: DamageLayer, x: i32, y: i32, width: u32, height: u32) -> DirtyRect {
    DirtyRect {
        layer,
        x,
        y,
        width,
        height,
    }
}

fn make_widget(
    id: &str,
    kind: VisualWidgetKind,
    cost_us: u32,
    min_interval_us: u32,
    elapsed_us: u32,
    rect: DirtyRect,
) -> WidgetRedrawRequest {
    WidgetRedrawRequest {
        widget_id: String::from(id),
        kind,
        priority: kind.default_priority(),
        visibility: WidgetVisibility::Visible,
        estimated_cost_us: cost_us,
        min_interval_us,
        elapsed_since_last_draw_us: elapsed_us,
        starvation_frames: 0,
        max_starvation_frames: 4,
        visual_delta_score: 5_000,
        clip_active: false,
        force_redraw: false,
        dirty_rect: rect,
    }
}

#[test]
fn test_refresh_profiles_and_stage_budget_partition() -> Result<(), FramePacingError> {
    for profile in [
        RefreshProfile::Hz60,
        RefreshProfile::Hz120,
        RefreshProfile::Hz144,
        RefreshProfile::Hz240,
        RefreshProfile::CustomHz(90),
    ] {
        let policy = FrameBudgetPolicy::preset(profile)?;
        let interval = profile.frame_interval_us()?;
        assert_eq!(interval, 1_000_000 / u32::from(profile.target_hz()));
        assert!(!profile.label_zh().is_empty());

        let part = policy.allocate_for_hz(profile.target_hz())?;
        let sum = part.input_and_transport_us
            + part.meter_redraw_us
            + part.spectrum_and_waveform_us
            + part.layout_and_chrome_us
            + part.gpu_submit_and_present_us;
        assert_eq!(sum, part.usable_ui_us);
        assert!(
            part.usable_ui_us + part.vblank_safety_margin_us + part.audio_isolation_reserve_us
                <= part.frame_interval_us
        );
    }

    let bad_hz = RefreshProfile::CustomHz(10).validate();
    assert!(matches!(
        bad_hz,
        Err(FramePacingError::InvalidRefreshRate { hz: 10 })
    ));
    if let Err(err) = bad_hz {
        assert!(err.to_string().contains("刷新率配置非法"));
    }

    let bad_shares = StageBudgetSharesBps {
        input_and_transport_bps: 1_000,
        meter_redraw_bps: 2_000,
        spectrum_and_waveform_bps: 2_000,
        layout_and_chrome_bps: 2_000,
        gpu_submit_and_present_bps: 2_000,
    };
    assert!(matches!(
        bad_shares.validate(),
        Err(FramePacingError::InvalidBudgetShareSum {
            actual_bps: 9_000,
            expected_bps: 10_000
        })
    ));

    let bad_vrr = VrrEnvelope {
        enabled: true,
        min_hz: 144,
        max_hz: 60,
    };
    assert!(matches!(
        bad_vrr.validate(),
        Err(FramePacingError::InvalidVrrRange {
            min_hz: 144,
            max_hz: 60
        })
    ));
    Ok(())
}

#[test]
fn test_dirty_region_coalescing_and_full_redraw_promotion() -> Result<(), FramePacingError> {
    let bounds = ViewportBounds {
        width: 1920,
        height: 1080,
    };
    let policy = CoalescePolicy::standard();
    let rects = vec![
        make_rect(DamageLayer::MeterStrip, 10, 20, 40, 200),
        make_rect(DamageLayer::MeterStrip, 54, 20, 40, 200),
        make_rect(DamageLayer::SpectrumCanvas, 400, 100, 300, 200),
        make_rect(DamageLayer::TransportOverlay, -20, -10, 10, 10),
        make_rect(DamageLayer::FloatingPluginUi, 1900, 1060, 100, 100),
    ];
    let plan = coalesce_dirty_regions(bounds, policy, &rects)?;
    assert_eq!(plan.input_rect_count, 5);
    assert_eq!(plan.clipped_rect_count, 4);
    assert!(!plan.promoted_full_redraw);
    assert_eq!(plan.merge_operations, 1);
    assert_eq!(plan.merged_rects.len(), 3);
    assert!(plan.saved_pixels > 1_500_000);

    let big_rects = vec![
        make_rect(DamageLayer::TimelineArrangement, 0, 0, 1600, 900),
        make_rect(DamageLayer::MixerChrome, 0, 800, 1920, 280),
    ];
    let full_plan = coalesce_dirty_regions(bounds, policy, &big_rects)?;
    assert!(full_plan.promoted_full_redraw);
    assert_eq!(full_plan.merged_rects.len(), 1);
    assert_eq!(full_plan.dirty_coverage_bps, 10_000);
    assert_eq!(full_plan.saved_pixels, 0);

    let mut tight_limit = CoalescePolicy::standard();
    tight_limit.max_rect_count = 2;
    let many_rects = vec![
        make_rect(DamageLayer::MeterStrip, 0, 0, 30, 100),
        make_rect(DamageLayer::MeterStrip, 200, 0, 30, 100),
        make_rect(DamageLayer::MeterStrip, 400, 0, 30, 100),
        make_rect(DamageLayer::MeterStrip, 600, 0, 30, 100),
    ];
    let capped_plan = coalesce_dirty_regions(bounds, tight_limit, &many_rects)?;
    assert!(capped_plan.merged_rects.len() <= 2);
    Ok(())
}

#[test]
fn test_meter_ballistics_deadband_hold_and_clip_latch() -> Result<(), FramePacingError> {
    let spec = MeterBallisticsSpec::broadcast_standard();
    let initial = MeterBallisticsState {
        displayed_peak_db_milli: -12_000,
        held_peak_db_milli: -12_000,
        hold_remaining_ms: 0,
        displayed_rms_db_milli: -18_000,
        clip_latched: false,
    };

    let tiny = evaluate_meter_ballistics(spec, initial, -11_950, -17_950, 16)?;
    assert!(!tiny.redraw_required);

    let transient = evaluate_meter_ballistics(spec, initial, -50, -8_000, 16)?;
    assert!(transient.redraw_required);
    assert!(transient.next_state.clip_latched);
    assert_eq!(transient.next_state.held_peak_db_milli, -50);
    assert_eq!(transient.next_state.hold_remaining_ms, spec.peak_hold_ms);
    assert_eq!(transient.visual_delta_score, 10_000);

    let release = evaluate_meter_ballistics(spec, transient.next_state, -40_000, -30_000, 100)?;
    assert!(
        release.next_state.displayed_peak_db_milli < transient.next_state.displayed_peak_db_milli
    );
    assert_eq!(release.next_state.held_peak_db_milli, -50);
    assert_eq!(
        release.next_state.hold_remaining_ms,
        spec.peak_hold_ms - 100
    );
    assert!(release.next_state.clip_latched);
    Ok(())
}

#[test]
fn test_priority_scheduling_starvation_boost_and_critical_borrow() -> Result<(), FramePacingError> {
    let budget = FrameBudgetPolicy::preset(RefreshProfile::Hz144)?;
    let throttle = ThrottlePolicy::balanced();
    let coalesce = CoalescePolicy::standard();
    let bounds = ViewportBounds {
        width: 2560,
        height: 1440,
    };
    let env = EnvironmentContext {
        focus: WindowFocusState::ForegroundActive,
        power: PowerSourceState::AcMains,
        thermal: ThermalPressureLevel::Nominal,
        transport_playing: true,
        transport_recording: true,
        idle_elapsed_ms: 0,
    };

    let mut master = make_widget(
        "master_peak",
        VisualWidgetKind::MasterPeakClipMeter,
        1_800,
        6_000,
        7_000,
        make_rect(DamageLayer::MeterStrip, 2400, 80, 60, 400),
    );
    master.clip_active = true;

    let ch1 = make_widget(
        "ch1_peak",
        VisualWidgetKind::ChannelPeakMeter,
        900,
        6_000,
        7_000,
        make_rect(DamageLayer::MeterStrip, 100, 80, 40, 400),
    );

    let mut rms = make_widget(
        "ch1_rms",
        VisualWidgetKind::ChannelRmsMeter,
        400,
        16_000,
        5_000,
        make_rect(DamageLayer::MeterStrip, 145, 80, 40, 400),
    );
    rms.visual_delta_score = 4_000;

    let mut lufs = make_widget(
        "master_lufs",
        VisualWidgetKind::LoudnessLufsMeter,
        350,
        16_000,
        20_000,
        make_rect(DamageLayer::MeterStrip, 2320, 80, 70, 200),
    );
    lufs.starvation_frames = 5;

    let mut spectrum = make_widget(
        "fft_main",
        VisualWidgetKind::RealTimeSpectrumAnalyzer,
        700,
        16_000,
        20_000,
        make_rect(DamageLayer::SpectrumCanvas, 300, 100, 600, 300),
    );
    spectrum.starvation_frames = 6;

    let mut osc = make_widget(
        "osc_aux",
        VisualWidgetKind::OscilloscopeView,
        600,
        16_000,
        20_000,
        make_rect(DamageLayer::SpectrumCanvas, 950, 100, 400, 300),
    );
    osc.visibility = WidgetVisibility::Occluded;

    let wave = make_widget(
        "wave_scroll",
        VisualWidgetKind::WaveformScrollView,
        600,
        6_000,
        7_000,
        make_rect(DamageLayer::TimelineArrangement, 200, 500, 1200, 300),
    );

    let mut phase = make_widget(
        "phase_corr",
        VisualWidgetKind::PhaseCorrelationMeter,
        200,
        16_000,
        20_000,
        make_rect(DamageLayer::MeterStrip, 2240, 80, 60, 120),
    );
    phase.priority = WidgetPriorityClass::Background;

    let auto_overlay = make_widget(
        "automation_lane",
        VisualWidgetKind::AutomationOverlay,
        400,
        16_000,
        20_000,
        make_rect(DamageLayer::TimelineArrangement, 200, 820, 1200, 120),
    );

    let reqs = vec![
        master,
        ch1,
        rms,
        lufs,
        spectrum,
        osc,
        wave,
        phase,
        auto_overlay,
    ];
    let plan = schedule_frame_redraws(
        &budget,
        throttle,
        coalesce,
        bounds,
        env,
        DegradationTier::Tier0FullNative,
        &reqs,
    )?;

    assert_eq!(plan.skipped_count, 1);
    assert_eq!(plan.throttled_count, 1);
    assert!(plan.drawn_count >= 3);

    let master_dec = plan.decisions.iter().find(|d| d.widget_id == "master_peak");
    assert!(matches!(
        master_dec.map(|d| d.action),
        Some(ScheduleAction::DrawNormalBudget | ScheduleAction::DrawBorrowedBudget)
    ));
    assert!(plan.borrowed_budget_used_us > 0);

    let fft_dec = plan.decisions.iter().find(|d| d.widget_id == "fft_main");
    assert!(matches!(fft_dec.map(|d| d.starvation_boosted), Some(true)));
    assert!(matches!(
        fft_dec.map(|d| d.effective_priority),
        Some(WidgetPriorityClass::Normal)
    ));
    assert!(VisualWidgetKind::MasterPeakClipMeter.is_meter_family());
    assert!(VisualWidgetKind::RealTimeSpectrumAnalyzer.is_spectrum_family());
    Ok(())
}

#[test]
fn test_background_power_thermal_throttle_and_recording_guard() -> Result<(), FramePacingError> {
    let policy = ThrottlePolicy::balanced();

    let bg_env = EnvironmentContext {
        focus: WindowFocusState::BackgroundVisible,
        power: PowerSourceState::BatterySaver,
        thermal: ThermalPressureLevel::Fair,
        transport_playing: false,
        transport_recording: false,
        idle_elapsed_ms: 0,
    };
    let bg_dec = evaluate_throttle_decision(
        RefreshProfile::Hz144,
        policy,
        bg_env,
        DegradationTier::Tier0FullNative,
    )?;
    assert_eq!(bg_dec.effective_hz, 30);
    assert!(bg_dec.suspend_background_widgets);
    assert!(bg_dec.meter_cadence_divisor >= 2);
    assert!(bg_dec.spectrum_cadence_divisor >= 4);

    let min_env = EnvironmentContext {
        focus: WindowFocusState::MinimizedOrHidden,
        power: PowerSourceState::BatteryNormal,
        thermal: ThermalPressureLevel::Nominal,
        transport_playing: false,
        transport_recording: false,
        idle_elapsed_ms: 0,
    };
    let min_dec = evaluate_throttle_decision(
        RefreshProfile::Hz120,
        policy,
        min_env,
        DegradationTier::Tier0FullNative,
    )?;
    assert_eq!(min_dec.effective_hz, 15);
    assert!(min_dec.suspend_spectrum_widgets);

    let rec_env = EnvironmentContext {
        focus: WindowFocusState::ForegroundActive,
        power: PowerSourceState::BatterySaver,
        thermal: ThermalPressureLevel::Serious,
        transport_playing: true,
        transport_recording: true,
        idle_elapsed_ms: 0,
    };
    let rec_dec = evaluate_throttle_decision(
        RefreshProfile::Hz144,
        policy,
        rec_env,
        DegradationTier::Tier2HalfRateMeters,
    )?;
    assert!(rec_dec.recording_meter_guard_active);
    assert_eq!(rec_dec.meter_cadence_divisor, 1);
    assert_eq!(rec_dec.effective_hz, 60);
    assert!(rec_dec.summary_zh.contains("录音武装关键电平表护航"));

    let idle_env = EnvironmentContext {
        focus: WindowFocusState::ForegroundIdle,
        power: PowerSourceState::AcMains,
        thermal: ThermalPressureLevel::Critical,
        transport_playing: false,
        transport_recording: false,
        idle_elapsed_ms: 12_000,
    };
    let idle_dec = evaluate_throttle_decision(
        RefreshProfile::Hz144,
        policy,
        idle_env,
        DegradationTier::Tier4EmergencyMinimal,
    )?;
    assert_eq!(idle_dec.effective_hz, 30);
    assert!(idle_dec.suspend_spectrum_widgets);
    Ok(())
}

#[test]
fn test_frame_drop_degradation_and_hysteresis_self_healing() -> Result<(), FramePacingError> {
    let mut healing = SelfHealingPolicy::standard();
    healing.window_size = 10;
    healing.escalate_consecutive_drops = 3;
    healing.recover_stable_frames = 6;
    healing.cooldown_frames = 2;

    let mut ctrl = FramePacingController::new(healing)?;
    let target = 6_944u32;

    for i in 1..=3u64 {
        let out = ctrl.ingest_sample(FrameTelemetrySample {
            frame_index: i,
            target_interval_us: target,
            cpu_draw_us: 7_800,
            gpu_present_us: 7_200,
            actual_frame_us: 8_500,
        })?;
        if i == 3 {
            assert!(out.tier_changed);
            assert_eq!(out.current_tier, DegradationTier::Tier1ThrottleSpectrum);
            assert!(out.transition_reason_zh.is_some());
        }
    }

    let fp_degraded = ctrl.compute_state_fingerprint();
    assert_ne!(fp_degraded, 0);
    assert_eq!(ctrl.audit_log().len(), 1);

    let mut recovered = false;
    for i in 4..=20u64 {
        let out = ctrl.ingest_sample(FrameTelemetrySample {
            frame_index: i,
            target_interval_us: target,
            cpu_draw_us: 3_200,
            gpu_present_us: 2_900,
            actual_frame_us: 4_100,
        })?;
        if out.current_tier == DegradationTier::Tier0FullNative {
            recovered = true;
            assert!(matches!(
                out.health,
                PacingHealthState::Healthy | PacingHealthState::Pressured
            ));
            if out.health == PacingHealthState::Healthy {
                break;
            }
        }
    }
    assert!(recovered);
    assert_eq!(ctrl.audit_log().len(), 2);

    let non_monotonic = ctrl.ingest_sample(FrameTelemetrySample {
        frame_index: 1,
        target_interval_us: target,
        cpu_draw_us: 2_000,
        gpu_present_us: 2_000,
        actual_frame_us: 3_000,
    });
    assert!(matches!(
        non_monotonic,
        Err(FramePacingError::InvalidTelemetrySample { frame_index: 1, .. })
    ));
    Ok(())
}

#[test]
fn test_codec_roundtrip_tamper_detection_report_and_diff() -> Result<(), FramePacingError> {
    let budget = FrameBudgetPolicy::preset(RefreshProfile::Hz120)?;
    let throttle = ThrottlePolicy::balanced();
    let coalesce = CoalescePolicy::standard();
    let healing = SelfHealingPolicy::standard();

    let encoded = encode_policy_text(&budget, &throttle, &coalesce, &healing)?;
    let decoded = decode_policy_text(&encoded)?;
    assert_eq!(decoded.budget, budget);
    assert_eq!(decoded.throttle, throttle);
    assert_eq!(decoded.coalesce, coalesce);
    assert_eq!(decoded.healing, healing);

    let tampered = encoded.replace("profile_hz=120", "profile_hz=144");
    let tamper_err = decode_policy_text(&tampered);
    assert!(matches!(
        tamper_err,
        Err(FramePacingError::CodecChecksumMismatch { .. })
    ));
    if let Err(err) = tamper_err {
        assert!(err.to_string().contains("完整性校验失败"));
    }

    let bounds = ViewportBounds {
        width: 1920,
        height: 1080,
    };
    let active_env = EnvironmentContext {
        focus: WindowFocusState::ForegroundActive,
        power: PowerSourceState::AcMains,
        thermal: ThermalPressureLevel::Nominal,
        transport_playing: true,
        transport_recording: false,
        idle_elapsed_ms: 0,
    };
    let bg_env = EnvironmentContext {
        focus: WindowFocusState::BackgroundVisible,
        power: PowerSourceState::BatterySaver,
        thermal: ThermalPressureLevel::Serious,
        transport_playing: false,
        transport_recording: false,
        idle_elapsed_ms: 10_000,
    };
    let reqs = vec![
        make_widget(
            "master_peak",
            VisualWidgetKind::MasterPeakClipMeter,
            400,
            6_000,
            10_000,
            make_rect(DamageLayer::MeterStrip, 1800, 100, 50, 400),
        ),
        make_widget(
            "fft_main",
            VisualWidgetKind::RealTimeSpectrumAnalyzer,
            500,
            16_000,
            20_000,
            make_rect(DamageLayer::SpectrumCanvas, 200, 100, 600, 300),
        ),
    ];

    let plan_active = schedule_frame_redraws(
        &budget,
        throttle,
        coalesce,
        bounds,
        active_env,
        DegradationTier::Tier0FullNative,
        &reqs,
    )?;
    let plan_bg = schedule_frame_redraws(
        &budget,
        throttle,
        coalesce,
        bounds,
        bg_env,
        DegradationTier::Tier3Conservative60Hz,
        &reqs,
    )?;

    let diff = diff_pacing_plans(&plan_active, &plan_bg);
    assert!(diff.hz_delta < 0);
    assert!(diff.drawn_count_delta <= 0);

    let ctrl = FramePacingController::new(healing)?;
    let report = render_canonical_report(&budget, &plan_active, &ctrl);
    assert!(report.contains("界面帧步调与电平表重绘预算报告"));
    assert!(report.contains("生效刷新率：120Hz"));
    assert!(report.contains("状态指纹"));
    Ok(())
}

#[test]
fn test_error_validation_paths_all_chinese() {
    let cases: Vec<FramePacingError> = vec![
        FramePacingError::InvalidRefreshRate { hz: 5 },
        FramePacingError::InvalidVrrRange {
            min_hz: 120,
            max_hz: 60,
        },
        FramePacingError::InsufficientUsableBudget {
            frame_interval_us: 4_000,
            safety_margin_us: 3_900,
        },
        FramePacingError::InvalidBudgetShareSum {
            actual_bps: 9_500,
            expected_bps: 10_000,
        },
        FramePacingError::StageBudgetBelowFloor {
            stage: "电平表重绘",
            allocated_us: 50,
            floor_us: 100,
        },
        FramePacingError::InvalidBpsValue {
            field: "max_waste_bps",
            value: 12_000,
        },
        FramePacingError::InvalidViewportBounds {
            width: 0,
            height: 1080,
        },
        FramePacingError::InvalidCoalesceLimit { max_rect_count: 0 },
        FramePacingError::InvalidWidgetIdentifier {
            widget_id: String::new(),
        },
        FramePacingError::DuplicateWidgetIdentifier {
            widget_id: String::from("dup"),
        },
        FramePacingError::InvalidWidgetCost {
            widget_id: String::from("m1"),
            cost_us: 0,
        },
        FramePacingError::InvalidWidgetInterval {
            widget_id: String::from("m1"),
            interval_us: 0,
        },
        FramePacingError::InvalidBallisticsParam {
            field: "rms_window_ms",
            detail: String::from("必须大于零"),
        },
        FramePacingError::InvalidTelemetrySample {
            frame_index: 7,
            detail: String::from("采样无效"),
        },
        FramePacingError::InvalidSelfHealingPolicy {
            field: "window_size",
            detail: String::from("窗口过小"),
        },
        FramePacingError::InvalidCodecFormat {
            line: 2,
            detail: String::from("缺少字段"),
        },
        FramePacingError::CodecChecksumMismatch {
            expected: 1,
            actual: 2,
        },
    ];

    for err in cases {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

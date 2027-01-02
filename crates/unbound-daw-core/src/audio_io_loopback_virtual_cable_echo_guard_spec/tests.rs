use super::*;

fn sample_endpoint(
    id: &str,
    app: &str,
    role: VirtualEndpointRole,
    channels: u16,
    rate: u32,
    domain: &str,
) -> VirtualCableEndpoint {
    VirtualCableEndpoint {
        endpoint_id: id.to_string(),
        app_name: app.to_string(),
        role,
        channel_count: channels,
        sample_rate_hz: rate,
        clock_domain: domain.to_string(),
    }
}

fn sample_thresholds() -> EchoGuardThresholds {
    EchoGuardThresholds {
        loop_gain_warn_db: -6.0,
        loop_gain_trip_db: -1.0,
        peak_trip_dbfs: -0.3,
        rms_warn_dbfs: -12.0,
        correlation_trip_threshold: 0.85,
        spectral_crest_trip_db: 12.0,
        attenuation_step_db: 6.0,
        release_step_db: 3.0,
        trip_hold_frames: 256,
        cooldown_frames: 512,
    }
}

fn pair_map(pairs: &[(u16, u16)]) -> BTreeMap<u16, u16> {
    pairs.iter().copied().collect()
}

#[test]
fn validate_endpoint_accepts_valid_and_rejects_invalid() {
    let valid = sample_endpoint(
        "ep_daw_out",
        "UnboundDAW",
        VirtualEndpointRole::ApplicationOutput,
        8,
        48_000,
        "core_audio_a",
    );
    assert!(validate_endpoint(&valid).is_ok());

    let mut bad_id = valid.clone();
    bad_id.endpoint_id = "   ".to_string();
    assert_eq!(
        validate_endpoint(&bad_id),
        Err(LoopbackSpecError::EmptyIdentifier(
            "endpoint_id".to_string()
        ))
    );

    let mut bad_app = valid.clone();
    bad_app.app_name.clear();
    assert_eq!(
        validate_endpoint(&bad_app),
        Err(LoopbackSpecError::EmptyIdentifier("app_name".to_string()))
    );

    let mut bad_domain = valid.clone();
    bad_domain.clock_domain.clear();
    assert_eq!(
        validate_endpoint(&bad_domain),
        Err(LoopbackSpecError::EmptyIdentifier(
            "clock_domain".to_string()
        ))
    );

    let mut bad_ch = valid.clone();
    bad_ch.channel_count = 0;
    assert_eq!(
        validate_endpoint(&bad_ch),
        Err(LoopbackSpecError::InvalidChannelCount {
            endpoint_id: "ep_daw_out".to_string(),
            channel_count: 0,
        })
    );

    let mut bad_rate = valid;
    bad_rate.sample_rate_hz = 4_000;
    assert_eq!(
        validate_endpoint(&bad_rate),
        Err(LoopbackSpecError::InvalidSampleRate {
            endpoint_id: "ep_daw_out".to_string(),
            sample_rate_hz: 4_000,
        })
    );
}

#[test]
fn validate_channel_mappings_detects_collision_and_bounds() {
    let mut endpoints = BTreeMap::new();
    endpoints.insert(
        "a".to_string(),
        sample_endpoint(
            "a",
            "DAW",
            VirtualEndpointRole::ApplicationOutput,
            2,
            48_000,
            "clk_a",
        ),
    );
    endpoints.insert(
        "b".to_string(),
        sample_endpoint(
            "b",
            "OBS",
            VirtualEndpointRole::ApplicationInput,
            2,
            48_000,
            "clk_a",
        ),
    );

    let collision_rules = vec![
        ChannelMappingRule {
            rule_id: "r1".to_string(),
            source_endpoint_id: "a".to_string(),
            target_endpoint_id: "b".to_string(),
            channel_pairs: pair_map(&[(0, 0)]),
            trim_db: -3.0,
            invert_phase: false,
            mute: false,
        },
        ChannelMappingRule {
            rule_id: "r2".to_string(),
            source_endpoint_id: "a".to_string(),
            target_endpoint_id: "b".to_string(),
            channel_pairs: pair_map(&[(1, 0)]),
            trim_db: -3.0,
            invert_phase: false,
            mute: false,
        },
    ];
    let err = validate_channel_mappings(&endpoints, &collision_rules);
    assert_eq!(
        err,
        Err(LoopbackSpecError::ChannelCollision {
            target_endpoint_id: "b".to_string(),
            target_channel: 0,
            existing_rule_id: "r1".to_string(),
            incoming_rule_id: "r2".to_string(),
        })
    );

    let range_rules = vec![ChannelMappingRule {
        rule_id: "r_oob".to_string(),
        source_endpoint_id: "a".to_string(),
        target_endpoint_id: "b".to_string(),
        channel_pairs: pair_map(&[(2, 0)]),
        trim_db: 0.0,
        invert_phase: false,
        mute: false,
    }];
    assert_eq!(
        validate_channel_mappings(&endpoints, &range_rules),
        Err(LoopbackSpecError::ChannelOutOfRange {
            rule_id: "r_oob".to_string(),
            endpoint_id: "a".to_string(),
            channel: 2,
            limit: 2,
        })
    );
}

#[test]
fn clock_bridge_plan_selects_correct_mode_and_sizing() -> Result<(), LoopbackSpecError> {
    let transparent = plan_clock_bridge(&ClockBridgeSpec {
        source_rate_hz: 48_000,
        target_rate_hz: 48_000,
        source_domain: "master".to_string(),
        target_domain: "master".to_string(),
        drift_ppm: 0.0,
        base_buffer_frames: 128,
        safety_headroom_frames: 64,
        mode: ClockBridgeMode::BitTransparent,
    })?;
    assert_eq!(transparent.mode, ClockBridgeMode::BitTransparent);
    assert!(!transparent.requires_asrc);

    let sync_ratio = plan_clock_bridge(&ClockBridgeSpec {
        source_rate_hz: 48_000,
        target_rate_hz: 96_000,
        source_domain: "master".to_string(),
        target_domain: "master".to_string(),
        drift_ppm: 0.0,
        base_buffer_frames: 128,
        safety_headroom_frames: 64,
        mode: ClockBridgeMode::SynchronousRatio,
    })?;
    assert_eq!(sync_ratio.mode, ClockBridgeMode::SynchronousRatio);

    let async_drift = plan_clock_bridge(&ClockBridgeSpec {
        source_rate_hz: 44_100,
        target_rate_hz: 48_000,
        source_domain: "usb_mic".to_string(),
        target_domain: "virtual_bus".to_string(),
        drift_ppm: 35.0,
        base_buffer_frames: 256,
        safety_headroom_frames: 64,
        mode: ClockBridgeMode::AsynchronousDriftCompensated,
    })?;
    assert_eq!(
        async_drift.mode,
        ClockBridgeMode::AsynchronousDriftCompensated
    );
    assert!(async_drift.requires_asrc);
    assert!(async_drift.added_latency_ms > 0.0);

    let bad_drift = plan_clock_bridge(&ClockBridgeSpec {
        source_rate_hz: 48_000,
        target_rate_hz: 48_000,
        source_domain: "a".to_string(),
        target_domain: "b".to_string(),
        drift_ppm: 900.0,
        base_buffer_frames: 128,
        safety_headroom_frames: 32,
        mode: ClockBridgeMode::AsynchronousDriftCompensated,
    });
    assert!(matches!(
        bad_drift,
        Err(LoopbackSpecError::InvalidClockBridge { .. })
    ));
    Ok(())
}

#[test]
fn topology_audit_breaks_cycles_and_marks_isolated_endpoints() {
    let mut endpoints = BTreeMap::new();
    endpoints.insert(
        "app_a".to_string(),
        sample_endpoint(
            "app_a",
            "DAW",
            VirtualEndpointRole::ApplicationOutput,
            2,
            48_000,
            "clk_a",
        ),
    );
    endpoints.insert(
        "bridge_1".to_string(),
        sample_endpoint(
            "bridge_1",
            "LoopbackBus",
            VirtualEndpointRole::LoopbackBridge,
            2,
            48_000,
            "clk_a",
        ),
    );
    endpoints.insert(
        "app_b".to_string(),
        sample_endpoint(
            "app_b",
            "ChatApp",
            VirtualEndpointRole::ApplicationInput,
            2,
            48_000,
            "clk_b",
        ),
    );
    endpoints.insert(
        "monitor_idle".to_string(),
        sample_endpoint(
            "monitor_idle",
            "Monitor",
            VirtualEndpointRole::HardwareMonitor,
            2,
            48_000,
            "clk_a",
        ),
    );

    let rules = vec![
        ChannelMappingRule {
            rule_id: "r_a_to_bridge".to_string(),
            source_endpoint_id: "app_a".to_string(),
            target_endpoint_id: "bridge_1".to_string(),
            channel_pairs: pair_map(&[(0, 0), (1, 1)]),
            trim_db: -3.0,
            invert_phase: false,
            mute: false,
        },
        ChannelMappingRule {
            rule_id: "r_bridge_to_b".to_string(),
            source_endpoint_id: "bridge_1".to_string(),
            target_endpoint_id: "app_b".to_string(),
            channel_pairs: pair_map(&[(0, 0), (1, 1)]),
            trim_db: -3.0,
            invert_phase: false,
            mute: false,
        },
        ChannelMappingRule {
            rule_id: "r_b_to_a_cycle".to_string(),
            source_endpoint_id: "app_b".to_string(),
            target_endpoint_id: "app_a".to_string(),
            channel_pairs: pair_map(&[(0, 0), (1, 1)]),
            trim_db: -3.0,
            invert_phase: false,
            mute: false,
        },
    ];

    let report = audit_and_break_loops(&endpoints, &rules);
    assert_eq!(report.detected_cycles.len(), 1);
    assert!(report.disconnected_rule_ids.contains("r_b_to_a_cycle"));
    assert!(report.active_rule_ids.contains("r_a_to_bridge"));
    assert!(report.active_rule_ids.contains("r_bridge_to_b"));
    assert!(report.isolated_endpoints.contains("monitor_idle"));
}

#[test]
fn echo_guard_controller_handles_warn_trip_hold_cooldown_and_restore()
-> Result<(), LoopbackSpecError> {
    let mut ctrl = EchoGuardController::new(sample_thresholds())?;
    assert_eq!(ctrl.current_state(), EchoGuardState::Armed);
    assert_eq!(ctrl.trip_count(), 0);

    let safe_frame = EchoTelemetryFrame {
        frame_index: 1,
        sample_rate_hz: 48_000,
        frame_count: 128,
        estimated_loop_gain_db: -18.0,
        peak_dbfs: -12.0,
        rms_dbfs: -24.0,
        feedback_correlation: 0.2,
        spectral_crest_db: 4.0,
    };
    let d1 = ctrl.process_frame(&safe_frame)?;
    assert_eq!(d1.action, BreakerAction::PassThrough);

    let warn_frame = EchoTelemetryFrame {
        frame_index: 2,
        rms_dbfs: -9.0,
        ..safe_frame
    };
    let d2 = ctrl.process_frame(&warn_frame)?;
    assert_eq!(d2.state, EchoGuardState::Attenuating);
    assert_eq!(d2.action, BreakerAction::ApplyAttenuation);
    assert_eq!(ctrl.applied_attenuation_db(), -6.0);

    let howl_frame = EchoTelemetryFrame {
        frame_index: 3,
        feedback_correlation: 0.94,
        spectral_crest_db: 18.0,
        ..safe_frame
    };
    let d3 = ctrl.process_frame(&howl_frame)?;
    assert_eq!(d3.state, EchoGuardState::Tripped);
    assert_eq!(d3.action, BreakerAction::EmergencyMute);
    assert_eq!(ctrl.trip_count(), 1);
    assert_eq!(ctrl.applied_attenuation_db(), MIN_ATTENUATION_DB);

    let d4 = ctrl.process_frame(&EchoTelemetryFrame {
        frame_index: 4,
        ..safe_frame
    })?;
    assert_eq!(d4.action, BreakerAction::HoldMuted);

    let d5 = ctrl.process_frame(&EchoTelemetryFrame {
        frame_index: 5,
        ..safe_frame
    })?;
    assert_eq!(d5.state, EchoGuardState::Cooldown);
    assert_eq!(d5.action, BreakerAction::GradualRestore);
    Ok(())
}

#[test]
fn evaluate_full_spec_and_display_errors_in_chinese() -> Result<(), LoopbackSpecError> {
    let mut endpoints = BTreeMap::new();
    endpoints.insert(
        "src".to_string(),
        sample_endpoint(
            "src",
            "UnboundDAW",
            VirtualEndpointRole::ApplicationOutput,
            2,
            44_100,
            "clk_daw",
        ),
    );
    endpoints.insert(
        "dst".to_string(),
        sample_endpoint(
            "dst",
            "StreamEncoder",
            VirtualEndpointRole::ApplicationInput,
            2,
            48_000,
            "clk_stream",
        ),
    );

    let spec = LoopbackGuardSpec {
        endpoints,
        rules: vec![ChannelMappingRule {
            rule_id: "bridge_main".to_string(),
            source_endpoint_id: "src".to_string(),
            target_endpoint_id: "dst".to_string(),
            channel_pairs: pair_map(&[(0, 0), (1, 1)]),
            trim_db: 0.0,
            invert_phase: true,
            mute: false,
        }],
        thresholds: sample_thresholds(),
        base_buffer_frames: 256,
        drift_ppm_overrides: BTreeMap::new(),
    };

    let eval = evaluate_loopback_virtual_cable_guard(&spec)?;
    assert!(eval.overall_safe);
    assert_eq!(eval.bridge_plans.len(), 1);
    assert!(!eval.warnings.is_empty());

    let msg = LoopbackSpecError::UnknownEndpoint {
        rule_id: "r1".to_string(),
        endpoint_id: "missing".to_string(),
    }
    .to_string();
    assert!(msg.contains("未知端点"));

    let display_cases = [
        LoopbackSpecError::EmptyIdentifier("id".to_string()).to_string(),
        LoopbackSpecError::InvalidChannelCount {
            endpoint_id: "e".to_string(),
            channel_count: 0,
        }
        .to_string(),
        LoopbackSpecError::InvalidSampleRate {
            endpoint_id: "e".to_string(),
            sample_rate_hz: 1,
        }
        .to_string(),
        LoopbackSpecError::EmptyChannelMapping {
            rule_id: "r".to_string(),
        }
        .to_string(),
        LoopbackSpecError::ChannelOutOfRange {
            rule_id: "r".to_string(),
            endpoint_id: "e".to_string(),
            channel: 9,
            limit: 2,
        }
        .to_string(),
        LoopbackSpecError::ChannelCollision {
            target_endpoint_id: "e".to_string(),
            target_channel: 0,
            existing_rule_id: "r1".to_string(),
            incoming_rule_id: "r2".to_string(),
        }
        .to_string(),
        LoopbackSpecError::InvalidGainValue {
            rule_id: "r".to_string(),
            trim_db: "NaN".to_string(),
        }
        .to_string(),
        LoopbackSpecError::InvalidClockBridge {
            reason: "错误".to_string(),
        }
        .to_string(),
        LoopbackSpecError::InvalidThresholds {
            reason: "错误".to_string(),
        }
        .to_string(),
        LoopbackSpecError::InvalidTelemetry {
            reason: "错误".to_string(),
        }
        .to_string(),
    ];
    for text in display_cases {
        assert!(!text.is_empty());
    }
    Ok(())
}

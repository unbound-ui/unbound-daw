use super::*;

fn make_sub(
    uid: &str,
    name: &str,
    transport: SubDeviceTransport,
    domain: u32,
    ch: (u16, u16),
    lat: (u32, u32),
    safe: (u32, u32),
    drift_comp: bool,
    priority: u16,
) -> SubDeviceSpec {
    SubDeviceSpec {
        uid: SubDeviceUid::new(uid),
        display_name: name.to_string(),
        transport,
        clock_domain: ClockDomainId(domain),
        input_channels: ch.0,
        output_channels: ch.1,
        input_latency_frames: lat.0,
        output_latency_frames: lat.1,
        input_safety_offset_frames: safe.0,
        output_safety_offset_frames: safe.1,
        nominal_sample_rate_hz: 48_000,
        drift_compensation_enabled: drift_comp,
        priority_order: priority,
    }
}

fn make_studio_config() -> AggregateDeviceConfig {
    AggregateDeviceConfig {
        aggregate_uid: "agg-studio-main".to_string(),
        aggregate_name: "录音棚主聚合声卡".to_string(),
        target_sample_rate_hz: 48_000,
        buffer_size_frames: 128,
        master_clock_uid: SubDeviceUid::new("tb-apollo-1"),
        auto_align_safety_offsets: true,
        max_total_channels: AggregateDeviceConfig::default_max_channels(),
        drift_controller: DriftPiConfig::default(),
        hotplug_policy: HotplugProtectionPolicy::default(),
        sub_devices: vec![
            make_sub(
                "usb-synth-2",
                "USB 合成器接口",
                SubDeviceTransport::Usb,
                200,
                (4, 2),
                (64, 96),
                (24, 32),
                true,
                20,
            ),
            make_sub(
                "tb-apollo-1",
                "雷雳主接口",
                SubDeviceTransport::Thunderbolt,
                100,
                (8, 8),
                (32, 48),
                (16, 20),
                false,
                10,
            ),
            make_sub(
                "builtin-aux-3",
                "内置辅助监听",
                SubDeviceTransport::BuiltIn,
                100,
                (1, 2),
                (40, 60),
                (12, 18),
                true,
                30,
            ),
        ],
    }
}

fn assert_has_chinese(text: &str) {
    assert!(
        text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
        "文案必须包含简体中文: {}",
        text
    );
}

#[test]
fn test_splicing_plan_concatenates_channels_and_normalizes_latency() {
    let Ok(plan) = ChannelSplicingPlan::build(&make_studio_config()) else {
        assert!(false);
        return;
    };
    assert_eq!(
        (plan.total_input_channels, plan.total_output_channels),
        (13, 12)
    );
    assert_eq!(
        (
            plan.max_common_input_latency_frames,
            plan.max_common_output_latency_frames
        ),
        (64, 96)
    );
    assert_eq!(
        (
            plan.aligned_input_safety_offset_frames,
            plan.aligned_output_safety_offset_frames
        ),
        (24, 32)
    );
    for (idx, e) in plan.input_table.iter().enumerate() {
        assert_eq!(usize::from(e.aggregate_channel_index), idx);
        assert_eq!(e.effective_safety_offset_frames, 24);
    }
    assert_eq!(
        plan.sub_device_channel_range(&SubDeviceUid::new("tb-apollo-1"), StreamDirection::Input),
        Some((0, 8))
    );
    assert_eq!(
        plan.sub_device_channel_range(&SubDeviceUid::new("usb-synth-2"), StreamDirection::Input),
        Some((8, 4))
    );
    let Some(tb_ch0) = plan.lookup_channel(StreamDirection::Input, 0) else {
        assert!(false);
        return;
    };
    assert_eq!(tb_ch0.alignment_padding_frames, 32);
    let Some(mono_in) = plan.lookup_channel(StreamDirection::Input, 12) else {
        assert!(false);
        return;
    };
    assert_eq!(mono_in.sub_device_uid, SubDeviceUid::new("builtin-aux-3"));
}

#[test]
fn test_splicing_plan_unaligned_safety_offsets_mode() {
    let mut cfg = make_studio_config();
    cfg.auto_align_safety_offsets = false;
    let Ok(plan) = ChannelSplicingPlan::build(&cfg) else {
        assert!(false);
        return;
    };
    assert_eq!(
        plan.lookup_channel(StreamDirection::Input, 0)
            .map(|c| c.effective_safety_offset_frames),
        Some(16)
    );
    assert_eq!(
        plan.lookup_channel(StreamDirection::Input, 8)
            .map(|c| c.effective_safety_offset_frames),
        Some(24)
    );
}

#[test]
fn test_config_validation_rejects_invalid_inputs_with_chinese_errors() {
    let mut c1 = make_studio_config();
    c1.aggregate_uid = " ".to_string();
    if let Err(err) = c1.validate() {
        assert_eq!(err, AggregateSpecError::EmptyIdentifier("聚合设备标识"));
        assert_has_chinese(&err.to_string());
    } else {
        assert!(false);
    }

    let mut c2 = make_studio_config();
    c2.buffer_size_frames = 192;
    assert_eq!(
        c2.validate().err(),
        Some(AggregateSpecError::InvalidBufferSize(192))
    );

    let mut c3 = make_studio_config();
    c3.sub_devices[0].nominal_sample_rate_hz = 44_100;
    assert!(matches!(
        c3.validate(),
        Err(AggregateSpecError::SubDeviceSampleRateMismatch { .. })
    ));

    let mut c4 = make_studio_config();
    c4.master_clock_uid = SubDeviceUid::new("missing-master");
    assert!(matches!(
        c4.validate(),
        Err(AggregateSpecError::MasterClockNotFound(_))
    ));

    let mut c5 = make_studio_config();
    c5.max_total_channels = 8;
    assert!(matches!(
        c5.validate(),
        Err(AggregateSpecError::TotalChannelsExceedLimit {
            direction: StreamDirection::Input,
            ..
        })
    ));

    let mut c6 = make_studio_config();
    c6.drift_controller.smoothing_alpha = 1.5;
    assert!(matches!(
        c6.validate(),
        Err(AggregateSpecError::InvalidDriftPiParameter(_))
    ));
}

#[test]
fn test_master_clock_and_same_domain_skip_resampling() {
    let Ok(mut session) = AggregateSession::new(make_studio_config()) else {
        assert!(false);
        return;
    };
    let sample = DriftTelemetrySample {
        ring_buffer_fill_frames: 90.0,
        measured_phase_error_frames: Some(12.0),
        dt_sec: 0.01,
    };
    let Ok(m) = session.step_sub_device_drift(&SubDeviceUid::new("tb-apollo-1"), sample.clone())
    else {
        assert!(false);
        return;
    };
    let Ok(s) = session.step_sub_device_drift(&SubDeviceUid::new("builtin-aux-3"), sample) else {
        assert!(false);
        return;
    };
    assert!(!m.compensation_active && m.resampling_ratio == 1.0);
    assert!(!s.compensation_active && s.resampling_ratio == 1.0);
}

#[test]
fn test_drift_pi_controller_tracks_positive_and_negative_drift() {
    let Ok(mut session) = AggregateSession::new(make_studio_config()) else {
        assert!(false);
        return;
    };
    let usb = SubDeviceUid::new("usb-synth-2");
    let mut ratio = 1.0;
    for _ in 0..8 {
        let Ok(st) = session.step_sub_device_drift(
            &usb,
            DriftTelemetrySample {
                ring_buffer_fill_frames: 74.0,
                measured_phase_error_frames: None,
                dt_sec: 0.02,
            },
        ) else {
            assert!(false);
            return;
        };
        assert!(st.compensation_active && st.resampling_ratio > 1.0 && !st.saturated);
        ratio = st.resampling_ratio;
    }
    assert!(ratio > 1.000025);
    for _ in 0..20 {
        let Ok(st) = session.step_sub_device_drift(
            &usb,
            DriftTelemetrySample {
                ring_buffer_fill_frames: 54.0,
                measured_phase_error_frames: None,
                dt_sec: 0.02,
            },
        ) else {
            assert!(false);
            return;
        };
        ratio = st.resampling_ratio;
    }
    assert!(ratio < 1.0);
}

#[test]
fn test_drift_pi_deadband_and_invalid_telemetry() {
    let Ok(mut session) = AggregateSession::new(make_studio_config()) else {
        assert!(false);
        return;
    };
    let usb = SubDeviceUid::new("usb-synth-2");
    let Ok(st) = session.step_sub_device_drift(
        &usb,
        DriftTelemetrySample {
            ring_buffer_fill_frames: 64.02,
            measured_phase_error_frames: None,
            dt_sec: 0.01,
        },
    ) else {
        assert!(false);
        return;
    };
    assert_eq!(
        (st.proportional_ppm, st.integral_ppm, st.resampling_ratio),
        (0.0, 0.0, 1.0)
    );
    assert!(matches!(
        session.step_sub_device_drift(
            &usb,
            DriftTelemetrySample {
                ring_buffer_fill_frames: f64::NAN,
                measured_phase_error_frames: None,
                dt_sec: 0.01
            }
        ),
        Err(AggregateSpecError::NonFiniteTelemetry { .. })
    ));
    assert!(matches!(
        session.step_sub_device_drift(
            &usb,
            DriftTelemetrySample {
                ring_buffer_fill_frames: 64.0,
                measured_phase_error_frames: None,
                dt_sec: 0.0
            }
        ),
        Err(AggregateSpecError::InvalidDeltaTime { .. })
    ));
}

#[test]
fn test_drift_pi_anti_windup_and_saturation_clamping() {
    let mut cfg = make_studio_config();
    cfg.drift_controller.max_integral_ppm = 120.0;
    cfg.drift_controller.max_ratio_deviation_ppm = 300.0;
    cfg.drift_controller.kp_ppm_per_frame = 50.0;
    cfg.drift_controller.ki_ppm_per_frame_sec = 40.0;
    let Ok(mut session) = AggregateSession::new(cfg) else {
        assert!(false);
        return;
    };
    let usb = SubDeviceUid::new("usb-synth-2");
    let mut last = None;
    for _ in 0..10 {
        last = session
            .step_sub_device_drift(
                &usb,
                DriftTelemetrySample {
                    ring_buffer_fill_frames: 164.0,
                    measured_phase_error_frames: None,
                    dt_sec: 0.1,
                },
            )
            .ok();
    }
    let Some(st) = last else {
        assert!(false);
        return;
    };
    assert!(
        st.saturated
            && (st.integral_ppm - 120.0).abs() < 1.0e-6
            && (st.applied_drift_ppm - 300.0).abs() < 1.0e-6
    );
    assert_eq!(
        session.drift_state(&usb).map(|c| c.saturated_steps),
        Some(10)
    );
}

#[test]
fn test_hotplug_slave_disconnect_mutes_channels_and_preserves_indices() {
    let Ok(mut session) = AggregateSession::new(make_studio_config()) else {
        assert!(false);
        return;
    };
    let Ok(r) = session.apply_hotplug_event(HotplugEvent::Disconnected {
        uid: SubDeviceUid::new("usb-synth-2"),
        timestamp_ms: 1_000,
    }) else {
        assert!(false);
        return;
    };
    assert_eq!(
        (r.new_state, r.muted_input_channels, r.muted_output_channels),
        (SubDeviceState::Disconnected, 4, 2)
    );
    assert!(r.channel_indices_preserved && r.master_clock_switched_to.is_none());
    assert_has_chinese(&r.summary_zh);

    let mut usb_buf = [0.5_f32, -0.4, 0.25, 0.8];
    assert_eq!(
        session.render_audio_block_protection(StreamDirection::Input, 8, &mut usb_buf),
        ChannelProtectionOutcome::MutedZeroFilled
    );
    assert_eq!(usb_buf, [0.0; 4]);

    let mut tb_buf = [0.5_f32, -0.4];
    assert_eq!(
        session.render_audio_block_protection(StreamDirection::Input, 0, &mut tb_buf),
        ChannelProtectionOutcome::PassedThrough
    );
    assert_eq!(tb_buf, [0.5, -0.4]);

    let mut oor = [1.0_f32];
    assert_eq!(
        session.render_audio_block_protection(StreamDirection::Input, 99, &mut oor),
        ChannelProtectionOutcome::OutOfRangeMuted
    );
    assert_eq!(oor, [0.0]);
}

#[test]
fn test_hotplug_master_disconnect_triggers_deterministic_failover() {
    let Ok(mut session) = AggregateSession::new(make_studio_config()) else {
        assert!(false);
        return;
    };
    let Ok(r) = session.apply_hotplug_event(HotplugEvent::Disconnected {
        uid: SubDeviceUid::new("tb-apollo-1"),
        timestamp_ms: 2_000,
    }) else {
        assert!(false);
        return;
    };
    let new_master = SubDeviceUid::new("builtin-aux-3");
    assert_eq!(r.master_clock_switched_to, Some(new_master.clone()));
    assert_eq!(
        (session.active_master_uid(), session.failover_count()),
        (&new_master, 1)
    );
    assert_eq!(
        session
            .drift_state(&new_master)
            .map(|c| (c.is_clock_master, c.current_ratio)),
        Some((true, 1.0))
    );
}

#[test]
fn test_hotplug_reconnect_rate_mismatch_then_recovery() {
    let Ok(mut session) = AggregateSession::new(make_studio_config()) else {
        assert!(false);
        return;
    };
    let usb = SubDeviceUid::new("usb-synth-2");
    assert!(
        session
            .apply_hotplug_event(HotplugEvent::Disconnected {
                uid: usb.clone(),
                timestamp_ms: 3_000
            })
            .is_ok()
    );

    let Ok(bad) = session.apply_hotplug_event(HotplugEvent::Reconnected {
        uid: usb.clone(),
        timestamp_ms: 3_500,
        sample_rate_hz: 44_100,
    }) else {
        assert!(false);
        return;
    };
    assert_eq!(
        (bad.new_state, bad.muted_input_channels),
        (SubDeviceState::DegradedMuted, 4)
    );

    let Ok(ok) = session.apply_hotplug_event(HotplugEvent::Reconnected {
        uid: usb.clone(),
        timestamp_ms: 4_000,
        sample_rate_hz: 48_000,
    }) else {
        assert!(false);
        return;
    };
    assert_eq!(ok.new_state, SubDeviceState::Online);
    let mut buf = [0.75_f32];
    assert_eq!(
        session.render_audio_block_protection(StreamDirection::Input, 8, &mut buf),
        ChannelProtectionOutcome::PassedThrough
    );
    assert_eq!(buf, [0.75]);
}

#[test]
fn test_hotplug_xrun_burst_and_clock_lock_lost() {
    let Ok(mut session) = AggregateSession::new(make_studio_config()) else {
        assert!(false);
        return;
    };
    let usb = SubDeviceUid::new("usb-synth-2");
    let Ok(r1) = session.apply_hotplug_event(HotplugEvent::XrunBurst {
        uid: usb.clone(),
        count: 2,
        timestamp_ms: 5_000,
    }) else {
        assert!(false);
        return;
    };
    assert_eq!(r1.new_state, SubDeviceState::Online);
    let Ok(r2) = session.apply_hotplug_event(HotplugEvent::XrunBurst {
        uid: usb,
        count: 2,
        timestamp_ms: 5_200,
    }) else {
        assert!(false);
        return;
    };
    assert_eq!(
        (r2.new_state, r2.muted_input_channels),
        (SubDeviceState::DegradedMuted, 4)
    );
    let Ok(lock) = session.apply_hotplug_event(HotplugEvent::ClockLockLost {
        uid: SubDeviceUid::new("tb-apollo-1"),
        timestamp_ms: 5_400,
    }) else {
        assert!(false);
        return;
    };
    assert_eq!(
        lock.master_clock_switched_to,
        Some(SubDeviceUid::new("builtin-aux-3"))
    );
    assert_eq!(session.event_log().len(), 3);
}

#[test]
fn test_aggregate_latency_summary_and_chinese_health_report() {
    let mut cfg = make_studio_config();
    cfg.drift_controller.warning_drift_ppm = 40.0;
    cfg.drift_controller.critical_drift_ppm = 90.0;
    cfg.drift_controller.kp_ppm_per_frame = 10.0;
    let Ok(mut session) = AggregateSession::new(cfg) else {
        assert!(false);
        return;
    };
    let lat_with = session.compute_latency_summary();
    assert_eq!(
        (
            lat_with.resampler_lookahead_frames,
            lat_with.total_roundtrip_frames
        ),
        (32, 504)
    );
    assert!((lat_with.total_roundtrip_ms - 10.5).abs() < 1.0e-6);

    let healthy = session.build_health_report();
    assert_eq!(healthy.overall_level, DriftHealthLevel::Healthy);
    let text_ok = healthy.format_chinese_report();
    assert!(text_ok.contains("聚合音频设备诊断报告") && text_ok.contains("健康稳定"));

    assert!(
        session
            .step_sub_device_drift(
                &SubDeviceUid::new("usb-synth-2"),
                DriftTelemetrySample {
                    ring_buffer_fill_frames: 76.0,
                    measured_phase_error_frames: None,
                    dt_sec: 0.05
                }
            )
            .is_ok()
    );
    let crit = session.build_health_report();
    assert_eq!(crit.overall_level, DriftHealthLevel::Critical);
    let text_crit = crit.format_chinese_report();
    assert!(text_crit.contains("严重漂移风险") && text_crit.contains("处理建议"));

    assert!(
        session
            .apply_hotplug_event(HotplugEvent::Disconnected {
                uid: SubDeviceUid::new("usb-synth-2"),
                timestamp_ms: 6_000
            })
            .is_ok()
    );
    assert_eq!(
        session.compute_latency_summary().total_roundtrip_frames,
        472
    );
}

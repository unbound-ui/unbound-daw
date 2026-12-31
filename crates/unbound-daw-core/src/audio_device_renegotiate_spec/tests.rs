use super::*;

fn make_device(
    id: &str,
    name: &str,
    in_ch: u16,
    out_ch: u16,
    rates: Vec<u32>,
    blocks: Vec<u32>,
    priority: u16,
) -> AudioDeviceProfile {
    AudioDeviceProfile {
        device_id: id.to_owned(),
        display_name: name.to_owned(),
        input_channels: in_ch,
        output_channels: out_ch,
        supported_sample_rates: rates,
        supported_block_sizes: blocks,
        driver_input_latency_frames: 24,
        driver_output_latency_frames: 32,
        safety_offset_frames: 16,
        adc_latency_frames: 12,
        dac_latency_frames: 12,
        priority,
        available: true,
    }
}

fn make_route(dir: ChannelDirection, bus: &str, physical_channel: u16) -> RouteEndpoint {
    RouteEndpoint {
        direction: dir,
        logical_bus: bus.to_owned(),
        physical_channel,
        gain_db_millibell: 0,
        muted: false,
    }
}

#[test]
fn hotplug_attach_and_detach_fallback_preserves_routes_and_position() -> Result<(), String> {
    let cfg = AudioStreamConfig::new(48_000, 128).map_err(|e| e.to_string())?;
    let pos = TransportPosition::new(480_000, 48_000, true).map_err(|e| e.to_string())?;
    let mut coord =
        AudioDeviceRenegotiationCoordinator::new(cfg, pos, 20_000).map_err(|e| e.to_string())?;

    assert_eq!(coord.lifecycle_state(), DeviceLifecycleState::Disconnected);

    let main_dev = make_device(
        "iface_main",
        "主多通道声卡",
        8,
        8,
        vec![44_100, 48_000, 96_000],
        vec![64, 128, 256],
        100,
    );
    let backup_dev = make_device(
        "iface_backup",
        "备用立体声接口",
        2,
        2,
        vec![44_100, 48_000],
        vec![128, 256],
        50,
    );

    coord.register_device(main_dev).map_err(|e| e.to_string())?;
    coord
        .register_device(backup_dev)
        .map_err(|e| e.to_string())?;
    assert_eq!(coord.lifecycle_state(), DeviceLifecycleState::Active);
    assert_eq!(coord.active_device_id(), Some("iface_main"));

    coord
        .set_route(make_route(ChannelDirection::Output, "main_l", 0))
        .map_err(|e| e.to_string())?;
    coord
        .set_route(make_route(ChannelDirection::Output, "main_r", 1))
        .map_err(|e| e.to_string())?;
    coord
        .set_route(make_route(ChannelDirection::Output, "cue_7", 6))
        .map_err(|e| e.to_string())?;
    assert_eq!(coord.active_routes().len(), 3);
    assert_eq!(coord.parked_routes().len(), 0);

    let switched = coord
        .detach_device("iface_main")
        .map_err(|e| e.to_string())?;
    assert_eq!(switched.as_deref(), Some("iface_backup"));
    assert_eq!(coord.lifecycle_state(), DeviceLifecycleState::Active);
    assert_eq!(coord.active_routes().len(), 2);
    assert_eq!(coord.parked_routes().len(), 1);
    assert_eq!(coord.total_route_count(), 3);
    assert!(coord.parked_routes().contains_key("cue_7"));
    assert_eq!(coord.transport().sample_frame, 480_000);
    assert!(coord.transport().is_playing);

    let detached_last = coord
        .detach_device("iface_backup")
        .map_err(|e| e.to_string())?;
    assert!(detached_last.is_none());
    assert_eq!(coord.lifecycle_state(), DeviceLifecycleState::Disconnected);
    assert_eq!(coord.active_routes().len(), 0);
    assert_eq!(coord.parked_routes().len(), 3);
    Ok(())
}

#[test]
fn renegotiation_transaction_commit_preserves_timeline_and_routes() -> Result<(), String> {
    let cfg = AudioStreamConfig::new(48_000, 128).map_err(|e| e.to_string())?;
    let pos = TransportPosition::new(48_000 * 12, 48_000, true).map_err(|e| e.to_string())?;
    let mut coord =
        AudioDeviceRenegotiationCoordinator::new(cfg, pos, 20_000).map_err(|e| e.to_string())?;

    let dev = make_device(
        "pro_io",
        "专业音频接口",
        16,
        16,
        vec![44_100, 48_000, 96_000],
        vec![64, 128, 256],
        100,
    );
    coord.register_device(dev).map_err(|e| e.to_string())?;
    coord.set_plugin_pdc_frames(64);
    coord
        .set_route(make_route(ChannelDirection::Input, "vocal_in", 3))
        .map_err(|e| e.to_string())?;
    coord
        .set_route(make_route(ChannelDirection::Output, "master_l", 0))
        .map_err(|e| e.to_string())?;

    let target_cfg = AudioStreamConfig::new(96_000, 256).map_err(|e| e.to_string())?;
    let tx_id = coord
        .begin_renegotiation("pro_io", target_cfg, true)
        .map_err(|e| e.to_string())?;
    assert_eq!(
        coord.lifecycle_state(),
        DeviceLifecycleState::DrainingFadeOut
    );

    coord
        .mark_fade_out_completed(tx_id)
        .map_err(|e| e.to_string())?;
    assert_eq!(coord.lifecycle_state(), DeviceLifecycleState::Renegotiating);

    let budget = coord
        .commit_renegotiation(tx_id)
        .map_err(|e| e.to_string())?;
    assert!(budget.within_budget);
    assert_eq!(coord.lifecycle_state(), DeviceLifecycleState::Active);
    assert_eq!(coord.stream_config().sample_rate_hz, 96_000);
    assert_eq!(coord.stream_config().block_size_frames, 256);
    assert_eq!(coord.transport().sample_frame, 96_000 * 12);
    assert_eq!(coord.transport().sample_rate_hz, 96_000);
    assert_eq!(coord.active_routes().len(), 2);
    assert_eq!(coord.parked_routes().len(), 0);
    Ok(())
}

#[test]
fn renegotiation_transaction_rollback_restores_exact_digest() -> Result<(), String> {
    let cfg = AudioStreamConfig::new(48_000, 128).map_err(|e| e.to_string())?;
    let pos = TransportPosition::new(123_456, 48_000, false).map_err(|e| e.to_string())?;
    let mut coord =
        AudioDeviceRenegotiationCoordinator::new(cfg, pos, 20_000).map_err(|e| e.to_string())?;

    let dev = make_device(
        "studio_a",
        "录音棚主接口",
        8,
        8,
        vec![48_000, 96_000],
        vec![64, 128],
        90,
    );
    coord.register_device(dev).map_err(|e| e.to_string())?;
    coord
        .set_route(make_route(ChannelDirection::Output, "monitor_l", 0))
        .map_err(|e| e.to_string())?;

    let before_digest = coord.state_digest_hex();
    let target_cfg = AudioStreamConfig::new(96_000, 64).map_err(|e| e.to_string())?;
    let tx_id = coord
        .begin_renegotiation("studio_a", target_cfg, true)
        .map_err(|e| e.to_string())?;

    let snap = coord
        .rollback_renegotiation(tx_id, "时钟锁定超时")
        .map_err(|e| e.to_string())?;
    assert_eq!(snap.digest_hex, before_digest);
    assert_eq!(coord.state_digest_hex(), before_digest);
    assert_eq!(coord.lifecycle_state(), DeviceLifecycleState::Active);
    assert_eq!(coord.stream_config().sample_rate_hz, 48_000);
    assert_eq!(coord.transport().sample_frame, 123_456);
    Ok(())
}

#[test]
fn rtl_budget_calculation_and_commercial_deadlines() -> Result<(), String> {
    assert_eq!(commercial_callback_deadline_us(44_100, 128), 2_902);
    assert_eq!(commercial_callback_deadline_us(48_000, 128), 2_667);
    assert_eq!(commercial_callback_deadline_us(48_000, 64), 1_333);
    assert_eq!(commercial_callback_deadline_us(96_000, 256), 2_667);
    assert_eq!(commercial_callback_deadline_us(96_000, 128), 1_333);
    assert_eq!(commercial_callback_deadline_us(96_000, 64), 667);

    let dev = make_device("rtl_dev", "低延迟接口", 4, 4, vec![48_000], vec![128], 10);
    let cfg = AudioStreamConfig::new(48_000, 128).map_err(|e| e.to_string())?;
    let budget = calculate_rtl_budget(&dev, &cfg, 64, 10_000).map_err(|e| e.to_string())?;
    assert_eq!(budget.total_frames, 128 + 24 + 12 + 128 + 32 + 16 + 12 + 64);
    assert!(budget.within_budget);
    assert!(budget.headroom_us > 0);

    let tight_err = calculate_rtl_budget(&dev, &cfg, 64, 1_000).map_err(|e| e.to_string());
    assert!(tight_err.is_ok());
    if let Ok(tight) = tight_err {
        assert!(!tight.within_budget);
        assert!(tight.headroom_us < 0);
    }
    Ok(())
}

#[test]
fn silence_fade_guard_protects_and_flushes_non_finite_samples() -> Result<(), String> {
    let plan = SilenceFadePlan::from_millis(48_000, 1.0, 1.0, FadeCurve::RaisedCosine)
        .map_err(|e| e.to_string())?;
    assert_eq!(plan.fade_out_frames, 48);
    assert_eq!(plan.fade_in_frames, 48);

    let mut guard = SilenceFadeGuard::new(plan);
    guard.begin_fade_out();
    let mut block = vec![1.0; 64];
    block[5] = f64::NAN;
    let muted = guard.apply_fade_out_block(&mut block);
    assert!(muted);
    assert_eq!(block[5], 0.0);
    assert_eq!(block[63], 0.0);

    guard.begin_fade_in();
    let mut in_block = vec![1.0; 64];
    let done = guard.apply_fade_in_block(&mut in_block);
    assert!(done);
    assert!(in_block[0] < in_block[24]);
    assert_eq!(in_block[63], 1.0);
    Ok(())
}

#[test]
fn deterministic_btreemap_and_fnv1a_digest() -> Result<(), String> {
    let cfg = AudioStreamConfig::new(48_000, 128).map_err(|e| e.to_string())?;
    let pos = TransportPosition::new(1024, 48_000, false).map_err(|e| e.to_string())?;

    let mut c1 = AudioDeviceRenegotiationCoordinator::new(cfg.clone(), pos.clone(), 15_000)
        .map_err(|e| e.to_string())?;
    let mut c2 =
        AudioDeviceRenegotiationCoordinator::new(cfg, pos, 15_000).map_err(|e| e.to_string())?;

    let d_a = make_device("dev_a", "接口甲", 4, 4, vec![48_000], vec![128], 10);
    let d_b = make_device("dev_b", "接口乙", 4, 4, vec![48_000], vec![128], 10);

    c1.register_device(d_a.clone()).map_err(|e| e.to_string())?;
    c1.register_device(d_b.clone()).map_err(|e| e.to_string())?;
    c2.register_device(d_b).map_err(|e| e.to_string())?;
    c2.register_device(d_a).map_err(|e| e.to_string())?;

    c1.set_route(make_route(ChannelDirection::Output, "bus_2", 1))
        .map_err(|e| e.to_string())?;
    c1.set_route(make_route(ChannelDirection::Output, "bus_1", 0))
        .map_err(|e| e.to_string())?;
    c2.set_route(make_route(ChannelDirection::Output, "bus_1", 0))
        .map_err(|e| e.to_string())?;
    c2.set_route(make_route(ChannelDirection::Output, "bus_2", 1))
        .map_err(|e| e.to_string())?;

    assert_ne!(c1.active_device_id(), c2.active_device_id());
    assert_eq!(c1.active_routes().len(), c2.active_routes().len());

    let mut h1 = Fnv1a64Hasher::new();
    h1.write_str_len_prefixed("unbound-daw");
    let mut h2 = Fnv1a64Hasher::new();
    h2.write_str_len_prefixed("unbound-daw");
    assert_eq!(h1.finish(), h2.finish());
    assert_eq!(h1.finish_hex().len(), 16);
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_accurate() {
    let err = AudioRenegotiateError::UnsupportedSampleRate {
        device_id: "dev_x".to_owned(),
        sample_rate_hz: 192_000,
    };
    let msg = err.to_string();
    assert!(msg.contains("不支持采样率"));
    assert!(msg.contains("192000"));
}

use std::collections::{BTreeMap, BTreeSet};

use super::{
    ArbitrationPolicy, AudioDeviceDescriptor, BusBinding, ChannelMismatchPolicy, ChannelRole,
    DeviceDriverKind, DeviceHealthState, DeviceId, DevicePortDescriptor, FallbackSelectionMode,
    HotplugArbitrator, HotplugError, HotplugEvent, HotplugEventKind, MappingStrategy,
    PortDirection, PortId, PortRemapPolicy, ReclaimPolicy, SampleRateNegotiationPolicy,
    SessionBusId, SwitchAction, build_port_remap_plan, format_audit_summary,
    negotiate_stream_format,
};

fn build_device(
    id: &str,
    name: &str,
    driver: DeviceDriverKind,
    weight: u32,
    rates: &[u32],
    default_rate: u32,
    buffers: &[u32],
    default_buffer: u32,
    is_built_in: bool,
    ports: Vec<DevicePortDescriptor>,
) -> Result<AudioDeviceDescriptor, String> {
    let mut rate_set = BTreeSet::new();
    for &r in rates {
        rate_set.insert(r);
    }
    let mut buffer_set = BTreeSet::new();
    for &b in buffers {
        buffer_set.insert(b);
    }
    let dev = AudioDeviceDescriptor {
        device_id: DeviceId::new(id).map_err(|e| e.to_string())?,
        display_name: name.to_string(),
        vendor: "TestVendor".to_string(),
        driver,
        health: DeviceHealthState::Online,
        priority_weight: weight,
        supported_sample_rates: rate_set,
        default_sample_rate: default_rate,
        supported_buffer_sizes: buffer_set,
        default_buffer_size: default_buffer,
        ports,
        is_built_in,
        is_hotpluggable: !is_built_in,
        xrun_count: 0,
        last_event_seq: 0,
    };
    dev.validate().map_err(|e| e.to_string())?;
    Ok(dev)
}

fn make_port(
    id: &str,
    direction: PortDirection,
    index: u32,
    role: ChannelRole,
    label: &str,
) -> Result<DevicePortDescriptor, String> {
    DevicePortDescriptor::new(
        PortId::new(id).map_err(|e| e.to_string())?,
        direction,
        index,
        role,
        false,
        label,
    )
    .map_err(|e| e.to_string())
}

fn stereo_out_ports(prefix: &str) -> Result<Vec<DevicePortDescriptor>, String> {
    Ok(vec![
        make_port(
            &format!("{prefix}.out.l"),
            PortDirection::Output,
            0,
            ChannelRole::FrontLeft,
            "左输出",
        )?,
        make_port(
            &format!("{prefix}.out.r"),
            PortDirection::Output,
            1,
            ChannelRole::FrontRight,
            "右输出",
        )?,
    ])
}

#[test]
fn hotplug_remove_and_immediate_reclaim_switches_correctly() -> Result<(), String> {
    let policy = ArbitrationPolicy {
        reclaim_policy: ReclaimPolicy::ImmediateReclaim,
        crossfade_frames: 128,
        ..ArbitrationPolicy::default()
    };
    let mut arb = HotplugArbitrator::new(policy, 48_000, 256).map_err(|e| e.to_string())?;

    let main_bus = BusBinding {
        bus_id: SessionBusId::new("bus.main").map_err(|e| e.to_string())?,
        bus_name: "主输出总线".to_string(),
        direction: PortDirection::Output,
        required_roles: vec![ChannelRole::FrontLeft, ChannelRole::FrontRight],
        preferred_device_id: Some(DeviceId::new("usb.interface").map_err(|e| e.to_string())?),
        preferred_port_ids: vec![
            PortId::new("usb.out.l").map_err(|e| e.to_string())?,
            PortId::new("usb.out.r").map_err(|e| e.to_string())?,
        ],
        is_critical_monitor: true,
        allow_silence_fallback: false,
    };
    arb.register_bus_binding(main_bus)
        .map_err(|e| e.to_string())?;

    let usb = build_device(
        "usb.interface",
        "USB 专业声卡",
        DeviceDriverKind::Asio,
        90,
        &[44_100, 48_000, 96_000],
        48_000,
        &[128, 256, 512],
        256,
        false,
        stereo_out_ports("usb")?,
    )?;
    let builtin = build_device(
        "builtin.audio",
        "板载声卡",
        DeviceDriverKind::Wasapi,
        40,
        &[48_000],
        48_000,
        &[256, 512],
        512,
        true,
        stereo_out_ports("builtin")?,
    )?;

    let d1 = arb
        .apply_event(HotplugEvent {
            seq: 1,
            kind: HotplugEventKind::DeviceArrived(usb.clone()),
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(d1.active_device_id.as_str(), "usb.interface");
    assert_eq!(d1.action, SwitchAction::ReclaimedPreferred);
    assert_eq!(d1.remap_plan.total_mapped_channels, 2);

    let d2 = arb
        .apply_event(HotplugEvent {
            seq: 2,
            kind: HotplugEventKind::DeviceArrived(builtin),
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(d2.active_device_id.as_str(), "usb.interface");
    assert_eq!(d2.action, SwitchAction::NoChange);

    let d3 = arb
        .apply_event(HotplugEvent {
            seq: 3,
            kind: HotplugEventKind::DeviceRemoved {
                device_id: DeviceId::new("usb.interface").map_err(|e| e.to_string())?,
                reason: "USB 线缆断开".to_string(),
            },
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(d3.active_device_id.as_str(), "builtin.audio");
    assert_eq!(d3.action, SwitchAction::SwitchedToFallback);
    assert_eq!(d3.crossfade_frames, 128);
    assert_eq!(d3.remap_plan.total_mapped_channels, 2);

    let d4 = arb
        .apply_event(HotplugEvent {
            seq: 4,
            kind: HotplugEventKind::DeviceArrived(usb),
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(d4.active_device_id.as_str(), "usb.interface");
    assert_eq!(d4.action, SwitchAction::ReclaimedPreferred);
    assert!(format_audit_summary(&d4).contains("已回收至首选设备"));

    let restored = arb.rollback_last_decision().map_err(|e| e.to_string())?;
    assert_eq!(
        restored.map(|id| id.as_str().to_string()),
        Some("builtin.audio".to_string())
    );
    Ok(())
}

#[test]
fn stable_reclaim_policy_waits_for_required_events() -> Result<(), String> {
    let policy = ArbitrationPolicy {
        reclaim_policy: ReclaimPolicy::StableAfterEvents(2),
        ..ArbitrationPolicy::default()
    };
    let mut arb = HotplugArbitrator::new(policy, 48_000, 256).map_err(|e| e.to_string())?;

    let pref = build_device(
        "dev.pref",
        "首选设备",
        DeviceDriverKind::CoreAudio,
        100,
        &[48_000],
        48_000,
        &[256],
        256,
        false,
        stereo_out_ports("pref")?,
    )?;
    let fb = build_device(
        "dev.fb",
        "回退设备",
        DeviceDriverKind::CoreAudio,
        50,
        &[48_000],
        48_000,
        &[256],
        256,
        true,
        stereo_out_ports("fb")?,
    )?;

    arb.apply_event(HotplugEvent {
        seq: 1,
        kind: HotplugEventKind::DeviceArrived(pref.clone()),
    })
    .map_err(|e| e.to_string())?;
    arb.apply_event(HotplugEvent {
        seq: 2,
        kind: HotplugEventKind::DeviceArrived(fb),
    })
    .map_err(|e| e.to_string())?;
    arb.apply_event(HotplugEvent {
        seq: 3,
        kind: HotplugEventKind::DeviceRemoved {
            device_id: DeviceId::new("dev.pref").map_err(|e| e.to_string())?,
            reason: "瞬时掉线".to_string(),
        },
    })
    .map_err(|e| e.to_string())?;

    let d4 = arb
        .apply_event(HotplugEvent {
            seq: 4,
            kind: HotplugEventKind::DeviceArrived(pref),
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(d4.action, SwitchAction::DeferredForStability);
    assert_eq!(d4.active_device_id.as_str(), "dev.fb");

    let d5 = arb
        .apply_event(HotplugEvent {
            seq: 5,
            kind: HotplugEventKind::DeviceRecovered {
                device_id: DeviceId::new("dev.pref").map_err(|e| e.to_string())?,
            },
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(d5.action, SwitchAction::ReclaimedPreferred);
    assert_eq!(d5.active_device_id.as_str(), "dev.pref");
    Ok(())
}

#[test]
fn xrun_quarantine_and_null_fallback_work_end_to_end() -> Result<(), String> {
    let policy = ArbitrationPolicy {
        xrun_degrade_threshold: 5,
        allow_null_fallback: true,
        ..ArbitrationPolicy::default()
    };
    let mut arb = HotplugArbitrator::new(policy, 48_000, 256).map_err(|e| e.to_string())?;

    let only_dev = build_device(
        "only.usb",
        "唯一外置声卡",
        DeviceDriverKind::Alsa,
        70,
        &[48_000],
        48_000,
        &[256],
        256,
        false,
        stereo_out_ports("only")?,
    )?;
    arb.apply_event(HotplugEvent {
        seq: 1,
        kind: HotplugEventKind::DeviceArrived(only_dev),
    })
    .map_err(|e| e.to_string())?;

    let d2 = arb
        .apply_event(HotplugEvent {
            seq: 2,
            kind: HotplugEventKind::DeviceDegraded {
                device_id: DeviceId::new("only.usb").map_err(|e| e.to_string())?,
                xrun_count: 3,
                reason: "偶发抖动".to_string(),
            },
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(d2.active_device_id.as_str(), "only.usb");

    let d3 = arb
        .apply_event(HotplugEvent {
            seq: 3,
            kind: HotplugEventKind::DeviceDegraded {
                device_id: DeviceId::new("only.usb").map_err(|e| e.to_string())?,
                xrun_count: 4,
                reason: "持续爆音".to_string(),
            },
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(d3.action, SwitchAction::SwitchedToNullFallback);
    assert_eq!(d3.active_device_id.as_str(), "virtual.null.fallback");

    let manifest = arb.export_arbitration_manifest();
    HotplugArbitrator::verify_manifest_integrity(&manifest).map_err(|e| e.to_string())?;
    let tampered = manifest.replace("48000", "96000");
    assert!(matches!(
        HotplugArbitrator::verify_manifest_integrity(&tampered),
        Err(HotplugError::ManifestIntegrityMismatch { .. })
    ));
    Ok(())
}

#[test]
fn port_remap_supports_compatible_roles_and_silence_padding() -> Result<(), String> {
    let device = build_device(
        "phones.dev",
        "耳机接口",
        DeviceDriverKind::Wasapi,
        60,
        &[48_000],
        48_000,
        &[256],
        256,
        true,
        vec![
            make_port(
                "hp.0",
                PortDirection::Output,
                0,
                ChannelRole::HeadphoneLeft,
                "耳机左",
            )?,
            make_port(
                "hp.1",
                PortDirection::Output,
                1,
                ChannelRole::HeadphoneRight,
                "耳机右",
            )?,
        ],
    )?;

    let mut bindings = BTreeMap::new();
    let bus_id = SessionBusId::new("bus.surround").map_err(|e| e.to_string())?;
    bindings.insert(
        bus_id.clone(),
        BusBinding {
            bus_id: bus_id.clone(),
            bus_name: "监听环绕总线".to_string(),
            direction: PortDirection::Output,
            required_roles: vec![
                ChannelRole::FrontLeft,
                ChannelRole::FrontRight,
                ChannelRole::Center,
            ],
            preferred_device_id: None,
            preferred_port_ids: Vec::new(),
            is_critical_monitor: true,
            allow_silence_fallback: true,
        },
    );

    let policy = ArbitrationPolicy {
        port_remap_policy: PortRemapPolicy::SemanticRoleThenIndex,
        channel_mismatch_policy: ChannelMismatchPolicy::PadSilenceForMissing,
        ..ArbitrationPolicy::default()
    };

    let plan = build_port_remap_plan(&device, &bindings, &policy).map_err(|e| e.to_string())?;
    assert_eq!(plan.total_mapped_channels, 2);
    assert_eq!(plan.total_silence_channels, 1);
    let outcome = plan
        .bus_outcomes
        .get(&bus_id)
        .ok_or_else(|| "缺少总线映射结果".to_string())?;
    assert_eq!(
        outcome.mappings[0].strategy,
        MappingStrategy::CompatibleRole
    );
    assert_eq!(
        outcome.mappings[1].strategy,
        MappingStrategy::CompatibleRole
    );
    assert_eq!(
        outcome.mappings[2].strategy,
        MappingStrategy::VirtualSilence
    );
    assert!(!outcome.fully_mapped);

    let strict_policy = ArbitrationPolicy {
        channel_mismatch_policy: ChannelMismatchPolicy::RejectOnShortage,
        ..policy
    };
    let mut strict_bindings = bindings;
    if let Some(b) = strict_bindings.get_mut(&bus_id) {
        b.allow_silence_fallback = false;
    }
    assert!(matches!(
        build_port_remap_plan(&device, &strict_bindings, &strict_policy),
        Err(HotplugError::ChannelShortage { .. })
    ));
    Ok(())
}

#[test]
fn sample_rate_negotiation_and_selection_modes_are_deterministic() -> Result<(), String> {
    let device = build_device(
        "rate.dev",
        "高采样率设备",
        DeviceDriverKind::Jack,
        80,
        &[44_100, 96_000],
        44_100,
        &[128, 512],
        512,
        false,
        stereo_out_ports("rate")?,
    )?;

    let policy = ArbitrationPolicy {
        rate_policy: SampleRateNegotiationPolicy::KeepSessionRate,
        selection_mode: FallbackSelectionMode::LowestLatency,
        ..ArbitrationPolicy::default()
    };
    let fmt = negotiate_stream_format(&device, 48_000, 256, &policy).map_err(|e| e.to_string())?;
    assert_eq!(fmt.sample_rate_hz, 44_100);
    assert!(fmt.resampling_required);
    assert_eq!(fmt.buffer_frames, 128);

    let high_policy = ArbitrationPolicy {
        rate_policy: SampleRateNegotiationPolicy::PreferCommonHighest,
        ..policy
    };
    let high_fmt =
        negotiate_stream_format(&device, 48_000, 256, &high_policy).map_err(|e| e.to_string())?;
    assert_eq!(high_fmt.sample_rate_hz, 96_000);
    assert!(high_fmt.resampling_required);
    Ok(())
}

#[test]
fn rejects_non_monotonic_sequence_and_invalid_inputs() -> Result<(), String> {
    let mut arb = HotplugArbitrator::new(ArbitrationPolicy::default(), 48_000, 256)
        .map_err(|e| e.to_string())?;
    let dev = build_device(
        "seq.dev",
        "序号测试设备",
        DeviceDriverKind::PipeWire,
        50,
        &[48_000],
        48_000,
        &[256],
        256,
        true,
        stereo_out_ports("seq")?,
    )?;
    arb.apply_event(HotplugEvent {
        seq: 10,
        kind: HotplugEventKind::DeviceArrived(dev),
    })
    .map_err(|e| e.to_string())?;

    let err = arb.apply_event(HotplugEvent {
        seq: 10,
        kind: HotplugEventKind::ManualSwitchRequested {
            device_id: DeviceId::new("seq.dev").map_err(|e| e.to_string())?,
        },
    });
    assert!(matches!(
        err,
        Err(HotplugError::NonMonotonicEventSequence {
            previous_seq: 10,
            incoming_seq: 10
        })
    ));

    let bad_id = DeviceId::new("非法 设备");
    assert!(matches!(
        bad_id,
        Err(HotplugError::InvalidIdentifier { .. })
    ));
    Ok(())
}

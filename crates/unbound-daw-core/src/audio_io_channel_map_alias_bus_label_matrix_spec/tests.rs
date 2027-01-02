use super::*;

fn make_port(
    device_id: &str,
    port_id: &str,
    port_index: u16,
    label: &str,
    direction: IoDirection,
    role_hint: Option<ChannelRole>,
) -> PhysicalPortSpec {
    let dev = match DeviceId::new(device_id) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            DeviceId(String::new())
        }
    };
    let pid = match PortId::new(port_id) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            PortId(String::new())
        }
    };
    PhysicalPortSpec {
        device_id: dev,
        port_id: pid,
        port_index,
        hardware_label: label.to_string(),
        direction,
        role_hint,
        supported_sample_rates_hz: vec![44_100, 48_000, 96_000],
        max_gain_db: 12.0,
        is_virtual: false,
        connected: true,
    }
}

fn build_device(
    id: &str,
    name: &str,
    driver: DriverKind,
    in_count: u16,
    out_count: u16,
) -> AudioDeviceProfile {
    let dev_id = match DeviceId::new(id) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            DeviceId(String::new())
        }
    };
    let mut profile =
        match AudioDeviceProfile::new(dev_id, name, "UnboundAudio", driver, 48_000, true) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "{e}");
                return AudioDeviceProfile {
                    device_id: DeviceId(String::new()),
                    display_name: String::new(),
                    manufacturer: String::new(),
                    driver_kind: driver,
                    default_sample_rate_hz: 48_000,
                    supports_hot_swap: true,
                    input_ports: BTreeMap::new(),
                    output_ports: BTreeMap::new(),
                };
            }
        };
    for i in 1..=in_count {
        let role = match i {
            1 => Some(ChannelRole::Left),
            2 => Some(ChannelRole::Right),
            _ => Some(ChannelRole::Custom(i)),
        };
        let res = profile.add_port(make_port(
            id,
            &format!("in-{i}"),
            i,
            &format!("Input {i}"),
            IoDirection::Input,
            role,
        ));
        assert!(res.is_ok());
    }
    for i in 1..=out_count {
        let role = match i {
            1 => Some(ChannelRole::Left),
            2 => Some(ChannelRole::Right),
            3 => Some(ChannelRole::Center),
            4 => Some(ChannelRole::Lfe),
            5 => Some(ChannelRole::LeftSurround),
            6 => Some(ChannelRole::RightSurround),
            7 => Some(ChannelRole::LeftRear),
            8 => Some(ChannelRole::RightRear),
            _ => Some(ChannelRole::Custom(i)),
        };
        let res = profile.add_port(make_port(
            id,
            &format!("out-{i}"),
            i,
            &format!("Output {i}"),
            IoDirection::Output,
            role,
        ));
        assert!(res.is_ok());
    }
    profile
}

#[test]
fn alias_binding_lookup_and_unbind_work() {
    let mut matrix = ChannelMapMatrix::new();
    let dev = build_device("rme-ufx", "RME UFX", DriverKind::Asio, 4, 8);
    assert!(matrix.register_device(dev).is_ok());

    let dev_id = DeviceId("rme-ufx".to_string());
    let alias = PhysicalPortAlias {
        device_id: dev_id.clone(),
        direction: IoDirection::Output,
        alias_name: "主监听左".to_string(),
        port_id: PortId("out-1".to_string()),
        preferred_role: Some(ChannelRole::Left),
        color_hex: Some("#11AAFF".to_string()),
        note: "近场主箱".to_string(),
        updated_at_epoch_ms: 1_700_000_000_000,
    };
    assert!(matrix.bind_alias(alias).is_ok());

    let found = matrix.lookup_alias(&dev_id, IoDirection::Output, " 主监听左 ");
    assert!(found.is_some());
    assert_eq!(found.map(|a| a.port_id.as_str()), Some("out-1"));

    let by_port = matrix.alias_for_port(&dev_id, IoDirection::Output, &PortId("out-1".to_string()));
    assert_eq!(by_port.map(|a| a.alias_name.as_str()), Some("主监听左"));

    let dup = PhysicalPortAlias {
        device_id: dev_id.clone(),
        direction: IoDirection::Output,
        alias_name: "主监听左".to_string(),
        port_id: PortId("out-2".to_string()),
        preferred_role: Some(ChannelRole::Right),
        color_hex: None,
        note: String::new(),
        updated_at_epoch_ms: 1_700_000_000_001,
    };
    let err = matrix.bind_alias(dup);
    assert!(matches!(
        err,
        Err(ChannelMapError::DuplicateAliasName { .. })
    ));

    let removed = matrix.unbind_alias(&dev_id, IoDirection::Output, "主监听左");
    assert!(removed.is_ok());
    assert!(
        matrix
            .lookup_alias(&dev_id, IoDirection::Output, "主监听左")
            .is_none()
    );
}

#[test]
fn alias_and_color_validation_errors_are_simplified_chinese() {
    let mut matrix = ChannelMapMatrix::new();
    let dev = build_device("d1", "测试声卡", DriverKind::Wasapi, 2, 2);
    assert!(matrix.register_device(dev).is_ok());

    let bad_color = PhysicalPortAlias {
        device_id: DeviceId("d1".to_string()),
        direction: IoDirection::Input,
        alias_name: "人声话筒".to_string(),
        port_id: PortId("in-1".to_string()),
        preferred_role: Some(ChannelRole::Mono),
        color_hex: Some("123456".to_string()),
        note: String::new(),
        updated_at_epoch_ms: 0,
    };
    let err = matrix.bind_alias(bad_color);
    assert!(matches!(err, Err(ChannelMapError::InvalidColorHex { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("颜色值"));
    }

    let empty_id = DeviceId::new("   ");
    assert!(matches!(
        empty_id,
        Err(ChannelMapError::EmptyIdentifier { .. })
    ));
    if let Err(e) = empty_id {
        assert!(e.to_string().contains("不能为空"));
    }

    let bad_rate = AudioDeviceProfile::new(
        DeviceId("d2".to_string()),
        "无效采样率设备",
        "Test",
        DriverKind::CoreAudio,
        0,
        false,
    );
    assert!(matches!(
        bad_rate,
        Err(ChannelMapError::InvalidSampleRate { rate_hz: 0 })
    ));
}

#[test]
fn mono_stereo_and_surround_bus_matrix_builds_deterministically() {
    let mut matrix = ChannelMapMatrix::new();
    let dev = build_device("studio-8", "Studio 8x8", DriverKind::CoreAudio, 4, 8);
    assert!(matrix.register_device(dev).is_ok());
    let dev_id = DeviceId("studio-8".to_string());

    for (idx, name) in [(1, "主话筒"), (2, "乐器DI")] {
        assert!(
            matrix
                .bind_alias(PhysicalPortAlias {
                    device_id: dev_id.clone(),
                    direction: IoDirection::Input,
                    alias_name: name.to_string(),
                    port_id: PortId(format!("in-{idx}")),
                    preferred_role: Some(ChannelRole::Mono),
                    color_hex: Some("#22CC88".to_string()),
                    note: String::new(),
                    updated_at_epoch_ms: 10,
                })
                .is_ok()
        );
    }

    let mut mono_in = match LogicalBusMapping::new(
        BusId("bus-in-vocal".to_string()),
        "主唱输入",
        IoDirection::Input,
        BusLayout::Mono,
    ) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    mono_in.is_default = true;
    assert!(matrix.register_bus(mono_in).is_ok());
    assert!(
        matrix
            .bind_bus_slot_by_alias(&BusId("bus-in-vocal".to_string()), 0, &dev_id, "主话筒")
            .is_ok()
    );

    let mut stereo_out = match LogicalBusMapping::new(
        BusId("bus-out-main".to_string()),
        "主输出",
        IoDirection::Output,
        BusLayout::Stereo,
    ) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    stereo_out.is_main_bus = true;
    stereo_out.is_default = true;
    assert!(
        stereo_out
            .bind_slot(0, dev_id.clone(), PortId("out-1".to_string()), None)
            .is_ok()
    );
    assert!(
        stereo_out
            .bind_slot(1, dev_id.clone(), PortId("out-2".to_string()), None)
            .is_ok()
    );
    assert!(matrix.register_bus(stereo_out).is_ok());

    let mut surround_out = match LogicalBusMapping::new(
        BusId("bus-out-51".to_string()),
        "环绕监听",
        IoDirection::Output,
        BusLayout::Surround51,
    ) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    surround_out.allow_shared_ports = false;
    for slot_idx in 0..6 {
        assert!(
            surround_out
                .bind_slot(
                    slot_idx,
                    dev_id.clone(),
                    PortId(format!("out-{}", slot_idx + 3)),
                    None,
                )
                .is_ok()
        );
    }
    assert!(matrix.register_bus(surround_out).is_ok());

    let snap_a = matrix.build_label_matrix();
    let snap_b = matrix.build_label_matrix();
    assert_eq!(snap_a.rows.len(), 9);
    assert_eq!(snap_a.fingerprint, snap_b.fingerprint);
    assert!(snap_a.fingerprint.starts_with("label-matrix:"));
}

#[test]
fn conflict_detection_catches_double_assign_direction_mismatch_and_stale_alias() {
    let mut matrix = ChannelMapMatrix::new();
    let dev = build_device("dev-a", "声卡A", DriverKind::Alsa, 2, 4);
    assert!(matrix.register_device(dev).is_ok());
    let dev_id = DeviceId("dev-a".to_string());

    assert!(
        matrix
            .bind_alias(PhysicalPortAlias {
                device_id: dev_id.clone(),
                direction: IoDirection::Output,
                alias_name: "主输出L".to_string(),
                port_id: PortId("out-1".to_string()),
                preferred_role: Some(ChannelRole::Left),
                color_hex: None,
                note: String::new(),
                updated_at_epoch_ms: 1,
            })
            .is_ok()
    );

    let mut bus1 = match LogicalBusMapping::new(
        BusId("b1".to_string()),
        "母线一",
        IoDirection::Output,
        BusLayout::Stereo,
    ) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    bus1.is_main_bus = true;
    bus1.is_default = true;
    assert!(
        bus1.bind_slot(
            0,
            dev_id.clone(),
            PortId("out-1".to_string()),
            Some("已失效别名".to_string())
        )
        .is_ok()
    );
    assert!(
        bus1.bind_slot(1, dev_id.clone(), PortId("in-1".to_string()), None)
            .is_ok()
    );
    assert!(matrix.register_bus(bus1).is_ok());

    let mut bus2 = match LogicalBusMapping::new(
        BusId("b2".to_string()),
        "母线二",
        IoDirection::Output,
        BusLayout::Mono,
    ) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    bus2.is_default = true;
    assert!(
        bus2.bind_slot(0, dev_id, PortId("out-1".to_string()), None)
            .is_ok()
    );
    assert!(matrix.register_bus(bus2).is_ok());

    let audit = matrix.detect_conflicts();
    assert!(!audit.is_valid);
    assert!(audit.error_count >= 2);
    assert!(audit.warning_count >= 2);
    assert!(
        audit
            .conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::PortDoubleAssigned)
    );
    assert!(
        audit
            .conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::DirectionMismatch)
    );
    assert!(
        audit
            .conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::AliasTargetStale)
    );
    assert!(
        audit
            .conflicts
            .iter()
            .any(|c| c.kind == ConflictKind::MultipleDefaultBuses)
    );
}

#[test]
fn cross_device_switch_fallback_and_rollback_work() {
    let mut matrix = ChannelMapMatrix::new();
    let studio = build_device("studio", "桌面大声卡", DriverKind::Asio, 4, 8);
    let laptop = build_device("laptop", "笔记本声卡", DriverKind::CoreAudio, 2, 2);
    assert!(matrix.register_device(studio).is_ok());
    assert!(matrix.register_device(laptop).is_ok());

    let studio_id = DeviceId("studio".to_string());
    let laptop_id = DeviceId("laptop".to_string());

    assert!(
        matrix
            .bind_alias(PhysicalPortAlias {
                device_id: studio_id.clone(),
                direction: IoDirection::Output,
                alias_name: "主L".to_string(),
                port_id: PortId("out-1".to_string()),
                preferred_role: Some(ChannelRole::Left),
                color_hex: None,
                note: String::new(),
                updated_at_epoch_ms: 1,
            })
            .is_ok()
    );
    assert!(
        matrix
            .bind_alias(PhysicalPortAlias {
                device_id: laptop_id.clone(),
                direction: IoDirection::Output,
                alias_name: "主L".to_string(),
                port_id: PortId("out-1".to_string()),
                preferred_role: Some(ChannelRole::Left),
                color_hex: None,
                note: String::new(),
                updated_at_epoch_ms: 2,
            })
            .is_ok()
    );

    let mut quad = match LogicalBusMapping::new(
        BusId("quad-out".to_string()),
        "四声道输出",
        IoDirection::Output,
        BusLayout::Quad,
    ) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    quad.is_main_bus = true;
    assert!(
        quad.bind_slot(
            0,
            studio_id.clone(),
            PortId("out-1".to_string()),
            Some("主L".to_string())
        )
        .is_ok()
    );
    assert!(
        quad.bind_slot(1, studio_id.clone(), PortId("out-2".to_string()), None)
            .is_ok()
    );
    assert!(
        quad.bind_slot(2, studio_id.clone(), PortId("out-5".to_string()), None)
            .is_ok()
    );
    assert!(
        quad.bind_slot(3, studio_id.clone(), PortId("out-6".to_string()), None)
            .is_ok()
    );
    if let Some(slot) = quad.slots.get_mut(0) {
        slot.trim_db = -3.0;
        slot.invert_polarity = true;
    }
    assert!(matrix.register_bus(quad).is_ok());

    let strict_policy = FallbackPolicy {
        allow_partial_mapping: false,
        ..FallbackPolicy::default()
    };
    let rejected = matrix.apply_device_switch(&laptop_id, &strict_policy);
    assert!(matches!(
        rejected,
        Err(ChannelMapError::SwitchPolicyRejected {
            unmapped_slots: 2,
            ..
        })
    ));

    let policy = FallbackPolicy::default();
    let plan = match matrix.apply_device_switch(&laptop_id, &policy) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(!plan.fully_resolved);
    assert_eq!(plan.bus_summaries[0].direct_mapped, 1);
    assert_eq!(plan.bus_summaries[0].fallback_mapped, 1);
    assert_eq!(plan.bus_summaries[0].unmapped, 2);
    assert_eq!(matrix.active_device_id(), Some(&laptop_id));

    let switched_bus = matrix.bus(&BusId("quad-out".to_string()));
    assert_eq!(switched_bus.map(|b| b.mapped_count()), Some(2));
    assert_eq!(switched_bus.map(|b| b.slots[0].trim_db), Some(-3.0));
    assert_eq!(switched_bus.map(|b| b.slots[0].invert_polarity), Some(true));

    assert!(matrix.rollback_snapshot(&plan.rollback_snapshot_id).is_ok());
    assert_eq!(matrix.active_device_id(), Some(&studio_id));
    assert_eq!(
        matrix
            .bus(&BusId("quad-out".to_string()))
            .map(|b| b.mapped_count()),
        Some(4)
    );
}

#[test]
fn custom_layout_validation_and_duplicate_bus_name_rejection() {
    let empty_layout = BusLayout::Custom { roles: Vec::new() };
    assert!(matches!(
        empty_layout.validate(),
        Err(ChannelMapError::InvalidLayout { .. })
    ));

    let dup_role_layout = BusLayout::Custom {
        roles: vec![ChannelRole::Left, ChannelRole::Left],
    };
    assert!(matches!(
        dup_role_layout.validate(),
        Err(ChannelMapError::DuplicateSlotRole { .. })
    ));

    let mut matrix = ChannelMapMatrix::new();
    let b1 = LogicalBusMapping::new(
        BusId("bus-1".to_string()),
        "监听总线",
        IoDirection::Output,
        BusLayout::Stereo,
    );
    let b2 = LogicalBusMapping::new(
        BusId("bus-2".to_string()),
        "监听总线",
        IoDirection::Output,
        BusLayout::Stereo,
    );
    assert!(b1.is_ok());
    assert!(b2.is_ok());
    if let Ok(bus) = b1 {
        assert!(matrix.register_bus(bus).is_ok());
    }
    if let Ok(bus) = b2 {
        assert!(matches!(
            matrix.register_bus(bus),
            Err(ChannelMapError::DuplicateBusName { .. })
        ));
    }
}

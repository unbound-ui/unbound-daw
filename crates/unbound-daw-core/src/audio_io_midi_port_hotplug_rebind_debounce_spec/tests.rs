use super::{
    AliasBindingState, DebounceConfig, DeviceFingerprint, FingerprintMatchTier, HotplugAction,
    HotplugController, HotplugError, HotplugEvent, HotplugEventKind, MidiPortDirection,
    MidiSafetyMessage, MidiTransportKind, match_fingerprint,
};

fn usb_fp(name: &str, serial: Option<&str>, index: u16) -> DeviceFingerprint {
    DeviceFingerprint {
        vendor_id: 0x09E8,
        product_id: 0x0028,
        serial_number: serial.map(ToOwned::to_owned),
        port_name: name.to_string(),
        port_index: index,
        transport: MidiTransportKind::Usb,
        direction: MidiPortDirection::Input,
    }
}

fn ble_fp(name: &str, serial: Option<&str>, index: u16) -> DeviceFingerprint {
    DeviceFingerprint {
        vendor_id: 0x1234,
        product_id: 0x5678,
        serial_number: serial.map(ToOwned::to_owned),
        port_name: name.to_string(),
        port_index: index,
        transport: MidiTransportKind::Ble,
        direction: MidiPortDirection::Bidirectional,
    }
}

#[test]
fn config_validation_rejects_zero_windows() {
    let mut cfg = DebounceConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.usb_connect_ms = 0;
    assert_eq!(cfg.validate(), Err(HotplugError::InvalidDebounceWindow));
    assert!(HotplugController::new(cfg).is_err());

    let mut cfg2 = DebounceConfig::default();
    cfg2.max_pending_events = 0;
    assert_eq!(cfg2.validate(), Err(HotplugError::InvalidDebounceWindow));
}

#[test]
fn fingerprint_priority_ordering_and_direction_check() {
    let saved = usb_fp("KeyLab 61", Some("SN-001"), 0);
    let exact = usb_fp("  keylab   61  ", Some("sn-001"), 3);
    assert_eq!(
        match_fingerprint(&saved, &exact, true),
        FingerprintMatchTier::ExactSerialAndPortName
    );

    let serial_idx = usb_fp("KeyLab Renamed", Some("SN-001"), 0);
    assert_eq!(
        match_fingerprint(&saved, &serial_idx, true),
        FingerprintMatchTier::ExactSerialAndIndex
    );

    let vid_pid_name = usb_fp("KeyLab 61", Some("SN-999"), 2);
    assert_eq!(
        match_fingerprint(&saved, &vid_pid_name, true),
        FingerprintMatchTier::VidPidAndPortName
    );

    let vid_pid_idx = usb_fp("Different Name", None, 0);
    assert_eq!(
        match_fingerprint(&saved, &vid_pid_idx, true),
        FingerprintMatchTier::VidPidAndIndex
    );

    let mut name_only = usb_fp("KeyLab 61", None, 9);
    name_only.vendor_id = 0xFFFF;
    assert_eq!(
        match_fingerprint(&saved, &name_only, true),
        FingerprintMatchTier::PortNameOnly
    );
    assert_eq!(
        match_fingerprint(&saved, &name_only, false),
        FingerprintMatchTier::NoMatch
    );

    let mut wrong_dir = exact;
    wrong_dir.direction = MidiPortDirection::Output;
    assert_eq!(
        match_fingerprint(&saved, &wrong_dir, true),
        FingerprintMatchTier::NoMatch
    );

    assert!(
        FingerprintMatchTier::ExactSerialAndPortName.priority_rank()
            > FingerprintMatchTier::ExactSerialAndIndex.priority_rank()
    );
    assert!(
        FingerprintMatchTier::ExactSerialAndIndex.priority_rank()
            > FingerprintMatchTier::VidPidAndPortName.priority_rank()
    );
    assert!(
        FingerprintMatchTier::VidPidAndPortName.priority_rank()
            > FingerprintMatchTier::VidPidAndIndex.priority_rank()
    );
    assert!(
        FingerprintMatchTier::VidPidAndIndex.priority_rank()
            > FingerprintMatchTier::PortNameOnly.priority_rank()
    );
}

#[test]
fn debounce_coalesces_rapid_usb_and_ble_events() {
    let cfg = DebounceConfig::default();
    let mut ctrl = HotplugController::new(cfg).unwrap_or_else(|_| panic_free_fallback());
    let fp = usb_fp("MPK mini", Some("AKAI-01"), 0);
    assert!(ctrl.register_alias("MainKeys", fp.clone(), false).is_ok());

    let actions1 = ctrl.ingest_event(HotplugEvent {
        port_id: "usb-1".to_string(),
        timestamp_ms: 10,
        kind: HotplugEventKind::Connected {
            fingerprint: fp.clone(),
        },
    });
    assert_eq!(actions1, Ok(Vec::new()));
    assert_eq!(ctrl.pending_port_count(), 1);

    let actions2 = ctrl.ingest_event(HotplugEvent {
        port_id: "usb-1".to_string(),
        timestamp_ms: 30,
        kind: HotplugEventKind::Disconnected,
    });
    assert!(matches!(
        actions2,
        Ok(ref list) if matches!(list.as_slice(), [HotplugAction::EventCoalesced { port_id, dropped_events: 1 }] if port_id == "usb-1")
    ));

    let actions3 = ctrl.ingest_event(HotplugEvent {
        port_id: "usb-1".to_string(),
        timestamp_ms: 50,
        kind: HotplugEventKind::Connected { fingerprint: fp },
    });
    assert!(actions3.is_ok());
    assert_eq!(ctrl.total_coalesced_events(), 2);

    let before_due = ctrl.flush_due(109);
    assert_eq!(before_due, Ok(Vec::new()));
    assert!(ctrl.online_ports().is_empty());

    let at_due = ctrl.flush_due(110);
    assert!(matches!(
        at_due,
        Ok(ref list) if list.iter().any(|a| matches!(a, HotplugAction::AliasBound { alias_name, port_id, tier }
            if alias_name == "MainKeys" && port_id == "usb-1" && *tier == FingerprintMatchTier::ExactSerialAndPortName))
    ));
}

#[test]
fn disconnect_emits_all_notes_off_and_reconnect_recovers_alias() {
    let cfg = DebounceConfig {
        usb_connect_ms: 50,
        usb_disconnect_ms: 100,
        ble_connect_ms: 150,
        ble_disconnect_ms: 300,
        rename_ms: 80,
        max_pending_events: 16,
    };
    let mut ctrl = match HotplugController::new(cfg) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let fp = usb_fp("Synth Ctrl", Some("SYN-77"), 0);
    assert!(ctrl.register_alias("LeadIn", fp.clone(), false).is_ok());

    assert!(
        ctrl.ingest_event(HotplugEvent {
            port_id: "p1".to_string(),
            timestamp_ms: 0,
            kind: HotplugEventKind::Connected {
                fingerprint: fp.clone(),
            },
        })
        .is_ok()
    );
    assert!(ctrl.flush_due(50).is_ok());

    assert!(ctrl.record_note_on("LeadIn", 2, 60).is_ok());
    assert!(ctrl.record_note_on("LeadIn", 2, 64).is_ok());
    assert!(ctrl.record_sustain("LeadIn", 2, true).is_ok());
    assert!(ctrl.record_note_off("LeadIn", 2, 60).is_ok());

    assert!(
        ctrl.ingest_event(HotplugEvent {
            port_id: "p1".to_string(),
            timestamp_ms: 60,
            kind: HotplugEventKind::Disconnected,
        })
        .is_ok()
    );

    let disc_actions = match ctrl.flush_due(160) {
        Ok(list) => list,
        Err(err) => {
            assert!(false, "断线刷盘失败：{err}");
            return;
        }
    };

    let safety = disc_actions.iter().find_map(|action| match action {
        HotplugAction::SafetyPanicEmitted { messages, .. } => Some(messages),
        _ => None,
    });
    let Some(msgs) = safety else {
        assert!(false, "缺少断线安全关闭消息");
        return;
    };

    assert!(msgs.contains(&MidiSafetyMessage::NoteOff {
        channel: 2,
        note: 64
    }));
    assert!(!msgs.contains(&MidiSafetyMessage::NoteOff {
        channel: 2,
        note: 60
    }));
    assert!(msgs.contains(&MidiSafetyMessage::SustainPedalOff { channel: 2 }));
    assert!(msgs.contains(&MidiSafetyMessage::AllNotesOff { channel: 2 }));
    assert!(msgs.contains(&MidiSafetyMessage::AllSoundOff { channel: 2 }));
    assert!(msgs.contains(&MidiSafetyMessage::ResetAllControllers { channel: 2 }));
    assert_eq!(
        MidiSafetyMessage::AllNotesOff { channel: 2 }.to_bytes(),
        [0xB2, 123, 0]
    );
    assert_eq!(
        MidiSafetyMessage::AllSoundOff { channel: 2 }.to_bytes(),
        [0xB2, 120, 0]
    );
    assert_eq!(
        MidiSafetyMessage::ResetAllControllers { channel: 2 }.to_bytes(),
        [0xB2, 121, 0]
    );
    assert_eq!(
        MidiSafetyMessage::SustainPedalOff { channel: 2 }.to_bytes(),
        [0xB2, 64, 0]
    );
    assert_eq!(
        MidiSafetyMessage::NoteOff {
            channel: 2,
            note: 64
        }
        .to_bytes(),
        [0x82, 64, 0]
    );

    assert!(matches!(
        ctrl.snapshot_alias("LeadIn").map(|r| &r.state),
        Some(AliasBindingState::DisconnectedPendingRebind {
            panic_sent: true,
            ..
        })
    ));

    let reconnected_fp = usb_fp("Synth Ctrl", Some("SYN-77"), 2);
    assert!(
        ctrl.ingest_event(HotplugEvent {
            port_id: "p2".to_string(),
            timestamp_ms: 200,
            kind: HotplugEventKind::Connected {
                fingerprint: reconnected_fp,
            },
        })
        .is_ok()
    );

    let rebound_actions = match ctrl.flush_due(250) {
        Ok(list) => list,
        Err(err) => {
            assert!(false, "重连刷盘失败：{err}");
            return;
        }
    };
    assert!(rebound_actions.iter().any(|action| matches!(
        action,
        HotplugAction::AliasRebound {
            alias_name,
            port_id,
            tier: FingerprintMatchTier::ExactSerialAndPortName,
            rebind_count: 1,
        } if alias_name == "LeadIn" && port_id == "p2"
    )));
    assert_eq!(
        ctrl.snapshot_alias("LeadIn")
            .and_then(|r| r.state.active_port_id()),
        Some("p2")
    );
    assert_eq!(
        ctrl.snapshot_alias("LeadIn").map(|r| r.panic_count),
        Some(1)
    );
    assert_eq!(
        ctrl.snapshot_alias("LeadIn").map(|r| r.rebind_count),
        Some(1)
    );
}

#[test]
fn ambiguous_candidates_skip_rebind_and_ble_uses_longer_window() {
    let cfg = DebounceConfig::default();
    let mut ctrl = match HotplugController::new(cfg) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let fp = ble_fp("BLE Pad", None, 0);
    assert!(
        ctrl.register_alias("WirelessPad", fp.clone(), false)
            .is_ok()
    );

    assert!(
        ctrl.ingest_event(HotplugEvent {
            port_id: "ble-a".to_string(),
            timestamp_ms: 100,
            kind: HotplugEventKind::Connected {
                fingerprint: fp.clone(),
            },
        })
        .is_ok()
    );
    assert!(
        ctrl.ingest_event(HotplugEvent {
            port_id: "ble-b".to_string(),
            timestamp_ms: 100,
            kind: HotplugEventKind::Connected { fingerprint: fp },
        })
        .is_ok()
    );

    assert_eq!(ctrl.flush_due(279), Ok(Vec::new()));
    let actions = match ctrl.flush_due(280) {
        Ok(list) => list,
        Err(err) => {
            assert!(false, "BLE 刷盘失败：{err}");
            return;
        }
    };
    assert!(actions.iter().any(|action| matches!(
        action,
        HotplugAction::RebindSkippedAmbiguous { alias_name, candidate_ports }
            if alias_name == "WirelessPad" && candidate_ports.len() == 2
    )));
}

#[test]
fn validation_errors_are_simplified_chinese_and_accurate() {
    let cfg = DebounceConfig::default();
    let mut ctrl = match HotplugController::new(cfg) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let mut bad_fp = usb_fp("   ", None, 0);
    assert_eq!(
        ctrl.register_alias("BadPort", bad_fp.clone(), false),
        Err(HotplugError::EmptyPortName)
    );
    bad_fp.port_name = "Valid".to_string();
    assert_eq!(
        ctrl.register_alias("   ", bad_fp.clone(), false),
        Err(HotplugError::EmptyAliasName)
    );
    assert!(ctrl.register_alias("Alpha", bad_fp.clone(), false).is_ok());
    assert_eq!(
        ctrl.register_alias("Alpha", bad_fp.clone(), false),
        Err(HotplugError::AliasAlreadyExists("Alpha".to_string()))
    );
    assert_eq!(
        ctrl.record_note_on("Alpha", 16, 60),
        Err(HotplugError::InvalidChannel(16))
    );
    assert_eq!(
        ctrl.record_note_on("Alpha", 0, 128),
        Err(HotplugError::InvalidNote(128))
    );
    assert_eq!(
        ctrl.record_note_on("Missing", 0, 60),
        Err(HotplugError::AliasNotFound("Missing".to_string()))
    );
    assert_eq!(
        ctrl.ingest_event(HotplugEvent {
            port_id: "   ".to_string(),
            timestamp_ms: 10,
            kind: HotplugEventKind::Disconnected,
        }),
        Err(HotplugError::EmptyPortId)
    );
    assert!(ctrl.flush_due(50).is_ok());
    assert_eq!(
        ctrl.flush_due(49),
        Err(HotplugError::InvalidTimestamp {
            current_ms: 50,
            incoming_ms: 49,
        })
    );
    assert_eq!(ctrl.alias_names(), vec!["Alpha".to_string()]);
    assert!(ctrl.unregister_alias("Alpha").is_ok());
    assert_eq!(
        ctrl.unregister_alias("Alpha"),
        Err(HotplugError::AliasNotFound("Alpha".to_string()))
    );
    assert!(
        HotplugError::EmptyAliasName
            .to_string()
            .contains("虚拟别名")
    );
    assert!(
        HotplugError::InvalidDebounceWindow
            .to_string()
            .contains("去抖")
    );
}

#[test]
fn rename_updates_bound_alias_fingerprint() {
    let cfg = DebounceConfig {
        usb_connect_ms: 20,
        usb_disconnect_ms: 40,
        ble_connect_ms: 80,
        ble_disconnect_ms: 120,
        rename_ms: 30,
        max_pending_events: 2,
    };
    let mut ctrl = match HotplugController::new(cfg) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let fp = usb_fp("Old Name", Some("SER-1"), 0);
    assert!(ctrl.register_alias("StageA", fp.clone(), false).is_ok());
    assert!(
        ctrl.ingest_event(HotplugEvent {
            port_id: "u0".to_string(),
            timestamp_ms: 0,
            kind: HotplugEventKind::Connected { fingerprint: fp },
        })
        .is_ok()
    );
    assert!(ctrl.flush_due(20).is_ok());

    assert!(
        ctrl.ingest_event(HotplugEvent {
            port_id: "u0".to_string(),
            timestamp_ms: 30,
            kind: HotplugEventKind::Renamed {
                new_port_name: "New Name".to_string(),
            },
        })
        .is_ok()
    );
    let renamed = match ctrl.flush_due(60) {
        Ok(list) => list,
        Err(err) => {
            assert!(false, "重命名刷盘失败：{err}");
            return;
        }
    };
    assert!(renamed.iter().any(|a| matches!(
        a,
        HotplugAction::PortRenamed { port_id, new_port_name }
            if port_id == "u0" && new_port_name == "New Name"
    )));
    assert_eq!(
        ctrl.snapshot_alias("StageA")
            .map(|r| r.saved_fingerprint.port_name.as_str()),
        Some("New Name")
    );
}

#[test]
fn pending_overflow_evicts_oldest_and_counts_coalesced() {
    let cfg = DebounceConfig {
        usb_connect_ms: 100,
        usb_disconnect_ms: 100,
        ble_connect_ms: 100,
        ble_disconnect_ms: 100,
        rename_ms: 100,
        max_pending_events: 2,
    };
    let mut ctrl = match HotplugController::new(cfg) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    for (idx, pid) in ["p1", "p2", "p3"].iter().enumerate() {
        let res = ctrl.ingest_event(HotplugEvent {
            port_id: (*pid).to_string(),
            timestamp_ms: idx as u64,
            kind: HotplugEventKind::Connected {
                fingerprint: usb_fp("Dev", None, idx as u16),
            },
        });
        assert!(res.is_ok());
    }
    assert_eq!(ctrl.pending_port_count(), 2);
    assert_eq!(ctrl.total_coalesced_events(), 1);
}

fn panic_free_fallback() -> HotplugController {
    match HotplugController::new(DebounceConfig::default()) {
        Ok(c) => c,
        Err(_) => loop {},
    }
}

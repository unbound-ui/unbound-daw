use super::{
    ActiveSensingError, ActiveSensingWatchdogRegistry, AuditEventKind, MidiResetCommand,
    ResetCommandKind, ResetMode, WatchdogConfig, WatchdogState, active_sensing_status_byte,
    all_notes_off_cc, all_sound_off_cc, default_expected_interval_us, default_timeout_us,
    is_active_sensing_byte, is_system_realtime_byte, is_timed_out, remaining_deadline_us,
    reset_all_controllers_cc,
};

#[test]
fn midi_constants_match_spec() {
    assert_eq!(active_sensing_status_byte(), 0xFE);
    assert_eq!(default_timeout_us(), 300_000);
    assert_eq!(default_expected_interval_us(), 200_000);
    assert_eq!(all_notes_off_cc(), 123);
    assert_eq!(all_sound_off_cc(), 120);
    assert_eq!(reset_all_controllers_cc(), 121);
    assert!(is_active_sensing_byte(0xFE));
    assert!(!is_active_sensing_byte(0xF8));
    assert!(is_system_realtime_byte(0xF8));
    assert!(is_system_realtime_byte(0xFE));
    assert!(!is_system_realtime_byte(0xF7));
}

#[test]
fn deadline_and_timeout_helpers_behave_accurately() {
    assert!(!is_timed_out(1_000, 300_999, 300_000));
    assert!(is_timed_out(1_000, 301_000, 300_000));
    assert_eq!(remaining_deadline_us(1_000, 101_000, 300_000), 200_000);
    assert_eq!(remaining_deadline_us(1_000, 400_000, 300_000), 0);
}

#[test]
fn config_validation_rejects_out_of_range_values() {
    let mut cfg = WatchdogConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.timeout_us = 50_000;
    assert_eq!(
        cfg.validate(),
        Err(ActiveSensingError::InvalidTimeout {
            timeout_us: 50_000,
            min_us: 100_000,
            max_us: 1_000_000,
        })
    );

    cfg.timeout_us = 300_000;
    cfg.expected_interval_us = 300_000;
    assert_eq!(
        cfg.validate(),
        Err(ActiveSensingError::InvalidInterval {
            interval_us: 300_000,
            timeout_us: 300_000,
        })
    );

    cfg.expected_interval_us = 150_000;
    cfg.audit_capacity = 0;
    assert_eq!(
        cfg.validate(),
        Err(ActiveSensingError::InvalidAuditCapacity { capacity: 0 })
    );
}

#[test]
fn dormant_port_does_not_timeout_without_initial_fe() {
    let mut reg = match ActiveSensingWatchdogRegistry::new(WatchdogConfig::default()) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(reg.register_port(1, "主键盘").is_ok());
    assert!(reg.record_note_on(1, 0, 60, 100, 10_000).is_ok());
    let report = reg.poll_timeouts(1_000_000);
    assert!(report.timed_out_ports.is_empty());
    assert!(report.commands.is_empty());
    assert_eq!(reg.snapshot(1).map(|s| s.state), Ok(WatchdogState::Dormant));
}

#[test]
fn armed_port_triggers_reset_at_300ms_and_recovers_on_new_fe() {
    let mut reg = match ActiveSensingWatchdogRegistry::new(WatchdogConfig::default()) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(reg.register_port(7, "合成器A").is_ok());
    assert_eq!(reg.ingest_raw_status(7, 0xF8, 1_000), Ok(false));
    assert_eq!(reg.ingest_raw_status(7, 0xFE, 1_000), Ok(true));
    assert!(reg.record_note_on(7, 0, 60, 100, 2_000).is_ok());
    assert!(reg.record_note_on(7, 1, 64, 90, 3_000).is_ok());
    assert!(reg.record_control_change(7, 0, 64, 127, 4_000).is_ok());
    assert!(reg.record_control_change(7, 1, 66, 100, 4_500).is_ok());
    assert!(reg.record_pitch_bend(7, 0, 12_000, 5_000).is_ok());

    let early = reg.poll_timeouts(300_999);
    assert!(early.timed_out_ports.is_empty());

    let report = reg.poll_timeouts(301_000);
    assert_eq!(report.timed_out_ports, vec![7]);
    assert!(report.commands.contains(&MidiResetCommand {
        port_id: 7,
        channel: 0,
        kind: ResetCommandKind::NoteOff { note: 60 },
    }));
    assert!(report.commands.contains(&MidiResetCommand {
        port_id: 7,
        channel: 1,
        kind: ResetCommandKind::NoteOff { note: 64 },
    }));
    assert!(report.commands.contains(&MidiResetCommand {
        port_id: 7,
        channel: 0,
        kind: ResetCommandKind::ControlChange {
            controller: 64,
            value: 0,
        },
    }));
    assert!(report.commands.contains(&MidiResetCommand {
        port_id: 7,
        channel: 1,
        kind: ResetCommandKind::ControlChange {
            controller: 66,
            value: 0,
        },
    }));
    assert!(report.commands.contains(&MidiResetCommand {
        port_id: 7,
        channel: 0,
        kind: ResetCommandKind::PitchBendCenter,
    }));
    assert!(report.commands.contains(&MidiResetCommand {
        port_id: 7,
        channel: 0,
        kind: ResetCommandKind::ControlChange {
            controller: 123,
            value: 0,
        },
    }));
    assert!(report.commands.contains(&MidiResetCommand {
        port_id: 7,
        channel: 1,
        kind: ResetCommandKind::ControlChange {
            controller: 123,
            value: 0,
        },
    }));

    let snap = match reg.snapshot(7) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(snap.state, WatchdogState::TimedOut);
    assert_eq!(snap.active_note_count, 0);
    assert_eq!(snap.sustain_channel_count, 0);
    assert_eq!(snap.sostenuto_channel_count, 0);
    assert_eq!(snap.dirty_pitch_bend_count, 0);
    assert_eq!(snap.timeout_count, 1);

    let repeat = reg.poll_timeouts(600_000);
    assert!(repeat.timed_out_ports.is_empty());

    assert_eq!(reg.ingest_raw_status(7, 0xFE, 650_000), Ok(true));
    assert_eq!(
        reg.snapshot(7).map(|s| s.state),
        Ok(WatchdogState::Recovered)
    );
    assert!(
        reg.audit_entries()
            .iter()
            .any(|e| e.kind == AuditEventKind::Recovered)
    );
}

#[test]
fn velocity_zero_and_note_off_clear_tracked_notes() {
    let mut reg = match ActiveSensingWatchdogRegistry::new(WatchdogConfig::default()) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(reg.register_port(2, "电钢琴").is_ok());
    assert!(reg.record_note_on(2, 0, 60, 100, 1_000).is_ok());
    assert!(reg.record_note_on(2, 0, 64, 100, 2_000).is_ok());
    assert!(reg.record_note_on(2, 0, 60, 0, 3_000).is_ok());
    assert!(reg.record_note_off(2, 0, 64, 4_000).is_ok());
    assert_eq!(reg.snapshot(2).map(|s| s.active_note_count), Ok(0));
}

#[test]
fn hard_emergency_manual_panic_resets_all_16_channels() {
    let cfg = WatchdogConfig {
        reset_mode: ResetMode::HardEmergency,
        ..WatchdogConfig::default()
    };
    let mut reg = match ActiveSensingWatchdogRegistry::new(cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(reg.register_port(3, "音源机架").is_ok());
    assert!(reg.record_note_on(3, 5, 48, 120, 100).is_ok());

    let cmds = reg.manual_panic_all(500);
    assert!(!cmds.is_empty());
    let all_sound_off_count = cmds
        .iter()
        .filter(|c| {
            c.kind
                == ResetCommandKind::ControlChange {
                    controller: 120,
                    value: 0,
                }
        })
        .count();
    assert_eq!(all_sound_off_count, 16);
    assert!(
        reg.audit_entries()
            .iter()
            .any(|e| e.kind == AuditEventKind::ManualPanic)
    );
}

#[test]
fn all_notes_off_only_mode_omits_per_note_off_and_pedals() {
    let cfg = WatchdogConfig {
        reset_mode: ResetMode::AllNotesOffOnly,
        ..WatchdogConfig::default()
    };
    let mut reg = match ActiveSensingWatchdogRegistry::new(cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(reg.register_port(4, "鼓机").is_ok());
    assert!(reg.ingest_raw_status(4, 0xFE, 0).is_ok());
    assert!(reg.record_note_on(4, 9, 36, 110, 100).is_ok());
    assert!(reg.record_control_change(4, 9, 64, 127, 200).is_ok());

    let report = reg.poll_timeouts(300_000);
    assert_eq!(
        report.commands,
        vec![MidiResetCommand {
            port_id: 4,
            channel: 9,
            kind: ResetCommandKind::ControlChange {
                controller: 123,
                value: 0,
            },
        }]
    );
}

#[test]
fn audit_log_respects_bounded_capacity() {
    let cfg = WatchdogConfig {
        audit_capacity: 3,
        ..WatchdogConfig::default()
    };
    let mut reg = match ActiveSensingWatchdogRegistry::new(cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(reg.register_port(10, "控制器").is_ok());
    assert!(reg.ingest_raw_status(10, 0xFE, 100).is_ok());
    assert!(reg.ingest_raw_status(10, 0xFE, 200).is_ok());
    assert!(reg.ingest_raw_status(10, 0xFE, 300).is_ok());
    assert!(reg.ingest_raw_status(10, 0xFE, 400).is_ok());
    assert_eq!(reg.audit_entries().len(), 3);
    assert_eq!(
        reg.audit_entries().back().map(|e| e.timestamp_us),
        Some(400)
    );
}

#[test]
fn errors_display_in_simplified_chinese_and_enforce_invariants() {
    let mut reg = match ActiveSensingWatchdogRegistry::new(WatchdogConfig::default()) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let err_port = reg.register_port(0, "无效端口");
    assert_eq!(err_port, Err(ActiveSensingError::InvalidPortId));
    assert!(
        err_port
            .err()
            .is_some_and(|e| e.to_string().contains("端口标识"))
    );

    let err_label = reg.register_port(1, "   ");
    assert_eq!(err_label, Err(ActiveSensingError::EmptyPortLabel));
    assert!(reg.register_port(1, "主控").is_ok());
    assert_eq!(
        reg.register_port(1, "重复"),
        Err(ActiveSensingError::PortAlreadyRegistered { port_id: 1 })
    );
    assert_eq!(
        reg.record_note_on(1, 16, 60, 100, 10),
        Err(ActiveSensingError::InvalidChannel { channel: 16 })
    );
    assert_eq!(
        reg.record_note_on(1, 0, 128, 100, 10),
        Err(ActiveSensingError::InvalidNote { note: 128 })
    );
    assert!(reg.ingest_raw_status(1, 0xFE, 500).is_ok());
    assert_eq!(
        reg.ingest_raw_status(1, 0xFE, 400),
        Err(ActiveSensingError::InvalidTimestamp {
            timestamp_us: 400,
            last_timestamp_us: 500,
        })
    );
    assert!(reg.unregister_port(1, 600).is_ok());
    assert_eq!(
        reg.snapshot(1),
        Err(ActiveSensingError::PortNotFound { port_id: 1 })
    );
}

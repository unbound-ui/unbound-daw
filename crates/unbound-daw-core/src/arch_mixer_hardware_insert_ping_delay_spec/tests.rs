use super::{
    ChannelId, HardwareInsertConfig, HardwareInsertRegistry, InsertSlotId, ManualDelayOffset,
    PingAuditKind, PingError, PingRoundSample, PingSampleConfig, PingState, PortPairId,
    RoutingMode, frames_to_microseconds,
};

fn default_config(channel: u64, slot: u32, send: u32, ret: u32) -> HardwareInsertConfig {
    HardwareInsertConfig {
        channel_id: ChannelId(channel),
        slot_id: InsertSlotId(slot),
        send_port: PortPairId(send),
        return_port: PortPairId(ret),
        routing_mode: RoutingMode::Stereo,
        sample_rate_hz: 48_000,
        buffer_size_frames: 128,
        dry_wet_ratio_bps: 10_000,
        send_gain_millidb: 0,
        return_gain_millidb: 0,
        bypass: false,
    }
}

#[test]
fn register_and_unregister_manage_ports() {
    let mut reg = HardwareInsertRegistry::new(4096, 96_000);
    assert!(reg.register_insert(default_config(1, 0, 1, 2)).is_ok());
    assert_eq!(reg.active_port_count(), 2);

    let conflict = reg.register_insert(default_config(2, 0, 2, 3));
    assert_eq!(conflict, Err(PingError::PortConflict { port_id: 2 }));

    let loopback = reg.register_insert(default_config(2, 0, 5, 5));
    assert_eq!(
        loopback,
        Err(PingError::FeedbackLoopDetected { port_id: 5 })
    );

    assert!(reg.unregister_insert(ChannelId(1), InsertSlotId(0)).is_ok());
    assert_eq!(reg.active_port_count(), 0);
}

#[test]
fn ping_measurement_median_and_delay_compensation() {
    let mut reg = HardwareInsertRegistry::new(2048, 96_000);
    let mut cfg = default_config(10, 1, 3, 4);
    cfg.dry_wet_ratio_bps = 5_000;
    assert!(reg.register_insert(cfg).is_ok());

    let ping_cfg = PingSampleConfig {
        pulse_amplitude_dbfs_hundredths: -600,
        max_window_frames: 8_192,
        min_snr_db_tenths: 200,
        averaging_rounds: 3,
    };
    assert!(
        reg.begin_ping(ChannelId(10), InsertSlotId(1), ping_cfg)
            .is_ok()
    );

    for frames in [516_u64, 512, 514] {
        assert!(
            reg.record_ping_round(
                ChannelId(10),
                InsertSlotId(1),
                PingRoundSample {
                    detected_frames: frames,
                    peak_ppm: 500_000,
                    noise_floor_ppm: 5_000,
                },
            )
            .is_ok()
        );
    }

    let measured = reg.finalize_ping(ChannelId(10), InsertSlotId(1));
    assert!(measured.is_ok());
    let Ok(m) = measured else {
        return;
    };
    assert_eq!(m.measured_round_trip_frames, 514);
    assert_eq!(m.snr_db_tenths, 400);
    assert!(m.confidence_bps > 6_000);

    assert!(
        reg.set_manual_offset(
            ChannelId(10),
            InsertSlotId(1),
            ManualDelayOffset { frames: -14 },
        )
        .is_ok()
    );

    let plan = reg.compute_delay_compensation(ChannelId(10), InsertSlotId(1));
    assert!(plan.is_ok());
    let Ok(p) = plan else {
        return;
    };
    assert_eq!(p.raw_ping_frames, 514);
    assert_eq!(p.manual_offset_frames, -14);
    assert_eq!(p.effective_wet_delay_frames, 500);
    assert_eq!(p.dry_path_compensation_frames, 500);
    assert_eq!(p.pdc_contribution_frames, 500);
    assert!(!p.clamped);
}

#[test]
fn ping_rejects_low_snr_and_out_of_window() {
    let mut reg = HardwareInsertRegistry::new(512, 48_000);
    assert!(reg.register_insert(default_config(1, 0, 1, 2)).is_ok());

    let ping_cfg = PingSampleConfig {
        pulse_amplitude_dbfs_hundredths: -600,
        max_window_frames: 1_000,
        min_snr_db_tenths: 300,
        averaging_rounds: 1,
    };
    assert!(
        reg.begin_ping(ChannelId(1), InsertSlotId(0), ping_cfg)
            .is_ok()
    );
    assert!(
        reg.record_ping_round(
            ChannelId(1),
            InsertSlotId(0),
            PingRoundSample {
                detected_frames: 200,
                peak_ppm: 10_000,
                noise_floor_ppm: 2_000,
            },
        )
        .is_ok()
    );
    let err = reg.finalize_ping(ChannelId(1), InsertSlotId(0));
    assert!(matches!(err, Err(PingError::SnrTooLow { .. })));
    let state = reg.entry(ChannelId(1), InsertSlotId(0)).map(|e| e.state);
    assert_eq!(state, Some(PingState::Failed));

    assert!(
        reg.begin_ping(ChannelId(1), InsertSlotId(0), ping_cfg)
            .is_ok()
    );
    assert!(
        reg.record_ping_round(
            ChannelId(1),
            InsertSlotId(0),
            PingRoundSample {
                detected_frames: 1_200,
                peak_ppm: 500_000,
                noise_floor_ppm: 1_000,
            },
        )
        .is_ok()
    );
    let err2 = reg.finalize_ping(ChannelId(1), InsertSlotId(0));
    assert_eq!(
        err2,
        Err(PingError::OutOfWindow {
            detected_frames: 1_200,
            max_window_frames: 1_000,
        })
    );
}

#[test]
fn audio_format_change_marks_measured_slot_stale() {
    let mut reg = HardwareInsertRegistry::new(1024, 96_000);
    assert!(reg.register_insert(default_config(3, 2, 7, 8)).is_ok());

    let ping_cfg = PingSampleConfig {
        averaging_rounds: 1,
        ..PingSampleConfig::default()
    };
    assert!(
        reg.begin_ping(ChannelId(3), InsertSlotId(2), ping_cfg)
            .is_ok()
    );
    assert!(
        reg.record_ping_round(
            ChannelId(3),
            InsertSlotId(2),
            PingRoundSample {
                detected_frames: 256,
                peak_ppm: 600_000,
                noise_floor_ppm: 1_000,
            },
        )
        .is_ok()
    );
    assert!(reg.finalize_ping(ChannelId(3), InsertSlotId(2)).is_ok());

    let stale = reg.notify_audio_format_changed(96_000, 128);
    assert_eq!(stale, Ok(vec![(ChannelId(3), InsertSlotId(2))]));
    assert_eq!(
        reg.compute_delay_compensation(ChannelId(3), InsertSlotId(2)),
        Err(PingError::MeasurementStale {
            channel_id: 3,
            slot_id: 2,
        })
    );
}

#[test]
fn bypass_and_negative_offset_and_clamping() {
    let mut reg = HardwareInsertRegistry::new(1_000, 400);
    assert!(reg.register_insert(default_config(7, 0, 11, 12)).is_ok());

    let ping_cfg = PingSampleConfig {
        averaging_rounds: 1,
        ..PingSampleConfig::default()
    };
    assert!(
        reg.begin_ping(ChannelId(7), InsertSlotId(0), ping_cfg)
            .is_ok()
    );
    assert!(
        reg.record_ping_round(
            ChannelId(7),
            InsertSlotId(0),
            PingRoundSample {
                detected_frames: 300,
                peak_ppm: 400_000,
                noise_floor_ppm: 1_000,
            },
        )
        .is_ok()
    );
    assert!(reg.finalize_ping(ChannelId(7), InsertSlotId(0)).is_ok());

    assert!(
        reg.set_manual_offset(
            ChannelId(7),
            InsertSlotId(0),
            ManualDelayOffset { frames: -400 },
        )
        .is_ok()
    );
    assert_eq!(
        reg.compute_delay_compensation(ChannelId(7), InsertSlotId(0)),
        Err(PingError::NegativeEffectiveDelay {
            raw_frames: 300,
            offset_frames: -400,
        })
    );

    assert!(
        reg.set_manual_offset(
            ChannelId(7),
            InsertSlotId(0),
            ManualDelayOffset { frames: 250 },
        )
        .is_ok()
    );
    let clamped_plan = reg.compute_delay_compensation(ChannelId(7), InsertSlotId(0));
    assert!(clamped_plan.is_ok());
    let Ok(p) = clamped_plan else {
        return;
    };
    assert_eq!(p.effective_wet_delay_frames, 400);
    assert!(p.clamped);

    assert!(reg.set_bypass(ChannelId(7), InsertSlotId(0), true).is_ok());
    assert_eq!(reg.compute_channel_pdc_frames(ChannelId(7)), 0);
}

#[test]
fn drift_warning_microseconds_and_audit_trail() {
    let mut reg = HardwareInsertRegistry::new(1024, 96_000);
    assert!(reg.register_insert(default_config(4, 1, 9, 10)).is_ok());
    let ping_cfg = PingSampleConfig {
        averaging_rounds: 1,
        ..PingSampleConfig::default()
    };
    assert!(
        reg.begin_ping(ChannelId(4), InsertSlotId(1), ping_cfg)
            .is_ok()
    );
    assert!(
        reg.record_ping_round(
            ChannelId(4),
            InsertSlotId(1),
            PingRoundSample {
                detected_frames: 480,
                peak_ppm: 500_000,
                noise_floor_ppm: 1_000,
            },
        )
        .is_ok()
    );
    assert!(reg.finalize_ping(ChannelId(4), InsertSlotId(1)).is_ok());

    assert_eq!(
        reg.evaluate_drift_warning(ChannelId(4), InsertSlotId(1), 482, 4),
        Ok(false)
    );
    assert_eq!(
        reg.evaluate_drift_warning(ChannelId(4), InsertSlotId(1), 490, 4),
        Ok(true)
    );
    assert_eq!(frames_to_microseconds(480, 48_000), Some(10_000));
    assert_eq!(frames_to_microseconds(480, 0), None);

    let last_kind = reg.audit_trail().last().map(|e| e.kind);
    assert_eq!(last_kind, Some(PingAuditKind::PingMeasured));

    let msg = PingError::FeedbackLoopDetected { port_id: 9 }.to_string();
    assert!(msg.contains("回环冲突"));
}

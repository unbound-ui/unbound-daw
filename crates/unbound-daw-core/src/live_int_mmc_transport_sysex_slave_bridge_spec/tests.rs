use super::{
    MmcBridgeError, MmcCommand, MmcDeviceAddress, MmcFrame, MmcFrameRate, MmcResponseStatus,
    MmcSlaveBridge, MmcSlaveBridgeHub, MmcTimecode, SlaveBridgeConfig, SlaveSyncMode,
    SlaveTransportIntent, SlaveTransportState,
};
use std::collections::BTreeSet;

fn new_tc(
    rate: MmcFrameRate,
    h: u8,
    m: u8,
    s: u8,
    f: u8,
    sf: u8,
) -> Result<MmcTimecode, MmcBridgeError> {
    MmcTimecode::new(rate, h, m, s, f, sf)
}

#[test]
fn sysex_roundtrip_for_core_transport_commands() {
    let commands = vec![
        MmcCommand::Stop,
        MmcCommand::Play,
        MmcCommand::DeferredPlay,
        MmcCommand::FastForward,
        MmcCommand::Rewind,
        MmcCommand::RecordStrobe,
        MmcCommand::RecordExit,
        MmcCommand::RecordPause,
        MmcCommand::Pause,
        MmcCommand::Eject,
        MmcCommand::Chase,
        MmcCommand::CommandErrorReset,
        MmcCommand::MmcReset,
    ];
    for command in commands {
        let frame = MmcFrame {
            device_id: MmcDeviceAddress::AllCall,
            command,
        };
        let encoded = frame.encode_sysex();
        assert!(encoded.is_ok());
        if let Ok(bytes) = encoded {
            let decoded = MmcFrame::decode_sysex(&bytes);
            assert_eq!(decoded, Ok(frame));
        }
    }
}

#[test]
fn sysex_roundtrip_for_locate_and_timecode_conversion() {
    let tc = new_tc(MmcFrameRate::Fps25, 0, 1, 2, 10, 50);
    assert!(tc.is_ok());
    if let Ok(target) = tc {
        let frame = MmcFrame {
            device_id: MmcDeviceAddress::Device(0x05),
            command: MmcCommand::LocateTarget(target),
        };
        let encoded = frame.encode_sysex();
        assert!(encoded.is_ok());
        if let Ok(bytes) = encoded {
            assert_eq!(bytes[0], 0xF0);
            assert_eq!(bytes[1], 0x7F);
            assert_eq!(bytes[3], 0x06);
            assert_eq!(bytes[4], 0x44);
            assert_eq!(bytes[bytes.len() - 1], 0xF7);
            assert_eq!(MmcFrame::decode_sysex(&bytes), Ok(frame));
        }
        assert_eq!(target.to_total_frames(), 1_560);
        assert_eq!(target.to_samples(48_000), 2_996_160);
    }
}

#[test]
fn drop_frame_timecode_rejects_dropped_frames_and_counts_accurately() {
    let invalid = new_tc(MmcFrameRate::Fps30DropFrame, 0, 1, 0, 0, 0);
    assert!(matches!(invalid, Err(MmcBridgeError::InvalidTimecode(_))));

    let valid_ten_min = new_tc(MmcFrameRate::Fps30DropFrame, 0, 10, 0, 0, 0);
    assert!(valid_ten_min.is_ok());
    if let Ok(tc) = valid_ten_min {
        assert_eq!(tc.to_total_frames(), 17_982);
    }
}

#[test]
fn sysex_roundtrip_for_record_ready_mask_and_shuttle_and_step() {
    let mut tracks = BTreeSet::new();
    tracks.insert(0);
    tracks.insert(6);
    tracks.insert(7);
    tracks.insert(15);
    let mask_frame = MmcFrame {
        device_id: MmcDeviceAddress::Device(0x10),
        command: MmcCommand::RecordReadyMask {
            track_indices: tracks,
        },
    };
    let mask_bytes = mask_frame.encode_sysex();
    assert!(mask_bytes.is_ok());
    if let Ok(bytes) = mask_bytes {
        assert_eq!(MmcFrame::decode_sysex(&bytes), Ok(mask_frame));
    }

    let shuttle = MmcFrame {
        device_id: MmcDeviceAddress::Device(0x10),
        command: MmcCommand::Shuttle {
            forward: false,
            speed_steps: 42,
        },
    };
    let shuttle_bytes = shuttle.encode_sysex();
    assert!(shuttle_bytes.is_ok());
    if let Ok(bytes) = shuttle_bytes {
        assert_eq!(MmcFrame::decode_sysex(&bytes), Ok(shuttle));
    }

    let step = MmcFrame {
        device_id: MmcDeviceAddress::Device(0x10),
        command: MmcCommand::Step {
            forward: true,
            count: 12,
        },
    };
    let step_bytes = step.encode_sysex();
    assert!(step_bytes.is_ok());
    if let Ok(bytes) = step_bytes {
        assert_eq!(MmcFrame::decode_sysex(&bytes), Ok(step));
    }
}

#[test]
fn decode_rejects_malformed_frames_with_chinese_errors() {
    assert_eq!(MmcFrame::decode_sysex(&[]), Err(MmcBridgeError::EmptyFrame));
    assert_eq!(
        MmcFrame::decode_sysex(&[0xF0, 0x7F, 0x00, 0x06, 0x01, 0x00]),
        Err(MmcBridgeError::InvalidFraming)
    );
    assert_eq!(
        MmcFrame::decode_sysex(&[0xF0, 0x7E, 0x00, 0x06, 0x01, 0xF7]),
        Err(MmcBridgeError::NotUniversalRealTime)
    );
    assert_eq!(
        MmcFrame::decode_sysex(&[0xF0, 0x7F, 0x00, 0x07, 0x01, 0xF7]),
        Err(MmcBridgeError::UnsupportedSubId(0x07))
    );
    let err = MmcFrame::decode_sysex(&[0xF0, 0x7F, 0x00, 0x06, 0x55, 0xF7]);
    assert!(matches!(err, Err(MmcBridgeError::UnsupportedCommand(0x55))));
    if let Err(e) = err {
        assert!(e.to_string().contains("不支持的 MMC 命令操作码"));
    }
}

#[test]
fn bridge_enforces_arm_before_record_and_blocks_eject_while_recording() {
    let bridge = MmcSlaveBridge::new(SlaveBridgeConfig {
        local_device_id: 0x10,
        accept_all_call: true,
        sync_mode: SlaveSyncMode::ChaseMaster,
        sample_rate_hz: 48_000,
        max_locate_jump_frames: 108_000,
        auto_arm_tracks_allowed: true,
        max_audit_entries: 8,
    });
    assert!(bridge.is_ok());
    if let Ok(mut b) = bridge {
        let rec_no_arm = b.process_frame(&MmcFrame {
            device_id: MmcDeviceAddress::Device(0x10),
            command: MmcCommand::RecordStrobe,
        });
        assert!(matches!(
            rec_no_arm.status,
            MmcResponseStatus::Rejected { .. }
        ));
        assert!(rec_no_arm.snapshot.error_latched);

        let reset_err = b.process_frame(&MmcFrame {
            device_id: MmcDeviceAddress::Device(0x10),
            command: MmcCommand::CommandErrorReset,
        });
        assert_eq!(reset_err.status, MmcResponseStatus::Acknowledge);
        assert!(!reset_err.snapshot.error_latched);

        let mut tracks = BTreeSet::new();
        tracks.insert(2);
        tracks.insert(4);
        let arm = b.process_frame(&MmcFrame {
            device_id: MmcDeviceAddress::AllCall,
            command: MmcCommand::RecordReadyMask {
                track_indices: tracks.clone(),
            },
        });
        assert_eq!(arm.status, MmcResponseStatus::Acknowledge);
        assert_eq!(arm.snapshot.armed_tracks, tracks);

        let rec_ok = b.process_frame(&MmcFrame {
            device_id: MmcDeviceAddress::Device(0x10),
            command: MmcCommand::RecordStrobe,
        });
        assert_eq!(rec_ok.status, MmcResponseStatus::Acknowledge);
        assert_eq!(rec_ok.snapshot.state, SlaveTransportState::Recording);
        assert_eq!(
            rec_ok.intent,
            SlaveTransportIntent::EngageRecord {
                armed_tracks: tracks
            }
        );

        let eject_blocked = b.process_frame(&MmcFrame {
            device_id: MmcDeviceAddress::Device(0x10),
            command: MmcCommand::Eject,
        });
        assert!(matches!(
            eject_blocked.status,
            MmcResponseStatus::Rejected { .. }
        ));
        assert_eq!(eject_blocked.snapshot.state, SlaveTransportState::Recording);

        let exit_rec = b.process_frame(&MmcFrame {
            device_id: MmcDeviceAddress::Device(0x10),
            command: MmcCommand::RecordExit,
        });
        assert_eq!(exit_rec.snapshot.state, SlaveTransportState::Playing);
        assert_eq!(exit_rec.intent, SlaveTransportIntent::ExitRecord);
    }
}

#[test]
fn bridge_ignores_other_device_ids_and_enforces_audit_ring_cap() {
    let bridge = MmcSlaveBridge::new(SlaveBridgeConfig {
        local_device_id: 0x10,
        accept_all_call: false,
        sync_mode: SlaveSyncMode::StrictSlave,
        sample_rate_hz: 48_000,
        max_locate_jump_frames: 5_000,
        auto_arm_tracks_allowed: true,
        max_audit_entries: 3,
    });
    assert!(bridge.is_ok());
    if let Ok(mut b) = bridge {
        let ignored = b.process_frame(&MmcFrame {
            device_id: MmcDeviceAddress::AllCall,
            command: MmcCommand::Play,
        });
        assert_eq!(ignored.status, MmcResponseStatus::Ignored);
        assert_eq!(ignored.snapshot.ignored_count, 1);

        let _ = b.process_frame(&MmcFrame {
            device_id: MmcDeviceAddress::Device(0x09),
            command: MmcCommand::Play,
        });
        let _ = b.process_frame(&MmcFrame {
            device_id: MmcDeviceAddress::Device(0x10),
            command: MmcCommand::Play,
        });
        let _ = b.process_frame(&MmcFrame {
            device_id: MmcDeviceAddress::Device(0x10),
            command: MmcCommand::Pause,
        });
        let log = b.audit_log();
        assert_eq!(log.len(), 3);
        assert_eq!(log[0].seq, 2);
        assert_eq!(log[2].seq, 4);
        assert_eq!(log[2].to_state, SlaveTransportState::Paused);
    }
}

#[test]
fn bridge_rejects_locate_in_free_run_or_excessive_jump() {
    let free_run = MmcSlaveBridge::new(SlaveBridgeConfig {
        local_device_id: 0x01,
        accept_all_call: true,
        sync_mode: SlaveSyncMode::FreeRun,
        sample_rate_hz: 48_000,
        max_locate_jump_frames: 100,
        auto_arm_tracks_allowed: false,
        max_audit_entries: 16,
    });
    assert!(free_run.is_ok());
    if let Ok(mut b) = free_run {
        if let Ok(target) = new_tc(MmcFrameRate::Fps30NonDrop, 0, 0, 1, 0, 0) {
            let outcome = b.process_frame(&MmcFrame {
                device_id: MmcDeviceAddress::Device(0x01),
                command: MmcCommand::LocateTarget(target),
            });
            assert!(matches!(outcome.status, MmcResponseStatus::Rejected { .. }));
        }
    }

    let chased = MmcSlaveBridge::new(SlaveBridgeConfig {
        local_device_id: 0x01,
        accept_all_call: true,
        sync_mode: SlaveSyncMode::ChaseMaster,
        sample_rate_hz: 48_000,
        max_locate_jump_frames: 100,
        auto_arm_tracks_allowed: true,
        max_audit_entries: 16,
    });
    assert!(chased.is_ok());
    if let Ok(mut b) = chased {
        if let Ok(far) = new_tc(MmcFrameRate::Fps30NonDrop, 0, 0, 10, 0, 0) {
            let rejected = b.process_frame(&MmcFrame {
                device_id: MmcDeviceAddress::Device(0x01),
                command: MmcCommand::LocateTarget(far),
            });
            assert!(matches!(
                rejected.status,
                MmcResponseStatus::Rejected { .. }
            ));
        }
        if let Ok(near) = new_tc(MmcFrameRate::Fps30NonDrop, 0, 0, 2, 0, 0) {
            let accepted = b.process_frame(&MmcFrame {
                device_id: MmcDeviceAddress::Device(0x01),
                command: MmcCommand::LocateTarget(near),
            });
            assert_eq!(accepted.status, MmcResponseStatus::Acknowledge);
            assert!(accepted.response_frame.is_some());
            if let Some(resp) = accepted.response_frame {
                let encoded = resp.encode_sysex();
                assert!(encoded.is_ok());
            }
            let summary = b.session_summary();
            assert_eq!(summary.get("accepted_count"), Some(&String::from("1")));
        }
    }
}

#[test]
fn hub_routes_broadcast_and_single_session_sysex() {
    let mut hub = MmcSlaveBridgeHub::new();
    let reg_a = hub.register_session(
        String::from("main"),
        SlaveBridgeConfig {
            local_device_id: 0x01,
            accept_all_call: true,
            sync_mode: SlaveSyncMode::ChaseMaster,
            sample_rate_hz: 48_000,
            max_locate_jump_frames: 10_000,
            auto_arm_tracks_allowed: true,
            max_audit_entries: 16,
        },
    );
    let reg_b = hub.register_session(
        String::from("backup"),
        SlaveBridgeConfig {
            local_device_id: 0x02,
            accept_all_call: true,
            sync_mode: SlaveSyncMode::StrictSlave,
            sample_rate_hz: 48_000,
            max_locate_jump_frames: 10_000,
            auto_arm_tracks_allowed: true,
            max_audit_entries: 16,
        },
    );
    assert!(reg_a.is_ok());
    assert!(reg_b.is_ok());

    let play_all = [0xF0, 0x7F, 0x7F, 0x06, 0x02, 0xF7];
    let all_res = hub.route_sysex_all(&play_all);
    assert!(all_res.is_ok());
    if let Ok(map) = all_res {
        assert_eq!(map.len(), 2);
        assert_eq!(
            map.get("main").map(|v| v.snapshot.state),
            Some(SlaveTransportState::Playing)
        );
        assert_eq!(
            map.get("backup").map(|v| v.snapshot.state),
            Some(SlaveTransportState::Playing)
        );
    }

    let stop_backup = [0xF0, 0x7F, 0x02, 0x06, 0x01, 0xF7];
    let single_res = hub.route_sysex_to("backup", &stop_backup);
    assert!(single_res.is_ok());
    let snaps = hub.snapshot_all();
    assert_eq!(
        snaps.get("main").map(|v| v.state),
        Some(SlaveTransportState::Playing)
    );
    assert_eq!(
        snaps.get("backup").map(|v| v.state),
        Some(SlaveTransportState::Stopped)
    );

    let missing = hub.route_sysex_to("unknown", &stop_backup);
    assert!(matches!(missing, Err(MmcBridgeError::UnknownSession(_))));
}

#[test]
fn bridge_covers_shuttle_step_chase_deferred_and_update_position() {
    let default_cfg = SlaveBridgeConfig::default();
    let bridge = MmcSlaveBridge::new(default_cfg);
    assert!(bridge.is_ok());
    if let Ok(mut b) = bridge {
        let _ = b.process_frame(&MmcFrame {
            device_id: MmcDeviceAddress::AllCall,
            command: MmcCommand::DeferredPlay,
        });
        assert_eq!(b.snapshot().state, SlaveTransportState::DeferredPlaying);

        let shuttle = b.process_frame(&MmcFrame {
            device_id: MmcDeviceAddress::AllCall,
            command: MmcCommand::Shuttle {
                forward: false,
                speed_steps: 18,
            },
        });
        assert_eq!(
            shuttle.intent,
            SlaveTransportIntent::SetShuttle { signed_speed: -18 }
        );
        assert_eq!(b.snapshot().state, SlaveTransportState::Rewinding);

        let step = b.process_frame(&MmcFrame {
            device_id: MmcDeviceAddress::AllCall,
            command: MmcCommand::Step {
                forward: false,
                count: 5,
            },
        });
        assert_eq!(
            step.intent,
            SlaveTransportIntent::StepFrames { signed_frames: -5 }
        );

        let chase = b.process_frame(&MmcFrame {
            device_id: MmcDeviceAddress::AllCall,
            command: MmcCommand::Chase,
        });
        assert_eq!(
            chase.intent,
            SlaveTransportIntent::SetChase { enabled: true }
        );
        assert_eq!(b.snapshot().state, SlaveTransportState::Chasing);

        if let Ok(pos) = new_tc(MmcFrameRate::Fps24, 1, 2, 3, 4, 5) {
            assert!(b.update_position(pos).is_ok());
            assert_eq!(b.snapshot().position, pos);
        }

        let reset = b.process_frame(&MmcFrame {
            device_id: MmcDeviceAddress::AllCall,
            command: MmcCommand::MmcReset,
        });
        assert_eq!(reset.intent, SlaveTransportIntent::ResetTransport);
        assert_eq!(b.snapshot().state, SlaveTransportState::Stopped);
    }
}

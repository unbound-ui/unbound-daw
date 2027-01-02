use super::{
    AppleMidiChannelKind, AppleMidiClockSyncPacket, AppleMidiCommandCode, AppleMidiHandshakePacket,
    AppleMidiReceiverFeedbackPacket, AppleMidiSessionMachine, AppleMidiSessionState,
    ChannelRecoveryJournal, ChapterCEntry, ChapterCJournal, ChapterNJournal, ChapterNNoteEntry,
    ChapterPJournal, ChapterTJournal, ChapterWJournal, MidiVoiceMessage, PacketProcessStatus,
    ReceiverConfig, RecoveryJournalHeader, RecoveryJournalSnapshot, RtpMidiCommandHeader,
    RtpMidiJournalReceiver, RtpMidiJournalSender, RtpMidiSpecError, TimedMidiCommand,
    is_seq_at_or_after, is_seq_newer, seq_delta_i32, seq_distance_forward,
};
use std::collections::BTreeMap;

fn to_test_err(err: RtpMidiSpecError) -> String {
    format!("{err}")
}

#[test]
fn applemidi_command_code_roundtrip_and_invalid() -> Result<(), String> {
    let all = [
        (AppleMidiCommandCode::Invitation, 0x494E, "IN"),
        (AppleMidiCommandCode::InvitationAccepted, 0x4F4B, "OK"),
        (AppleMidiCommandCode::InvitationRejected, 0x4E4F, "NO"),
        (AppleMidiCommandCode::ClockSync, 0x434B, "CK"),
        (AppleMidiCommandCode::ReceiverFeedback, 0x5253, "RS"),
        (AppleMidiCommandCode::EndSession, 0x4259, "BY"),
    ];
    for (cmd, raw, label) in all {
        assert_eq!(cmd.to_u16(), raw);
        assert_eq!(cmd.label(), label);
        let decoded = AppleMidiCommandCode::from_u16(raw).map_err(to_test_err)?;
        assert_eq!(decoded, cmd);
    }
    let bad = AppleMidiCommandCode::from_u16(0x1234);
    assert!(matches!(
        bad,
        Err(RtpMidiSpecError::InvalidCommandCode(0x1234))
    ));
    Ok(())
}

#[test]
fn applemidi_handshake_control_and_data_and_bye() -> Result<(), String> {
    let mut client =
        AppleMidiSessionMachine::new(0x1111_2222, 0xAABB_CCDD, "主控台".to_string(), 8)
            .map_err(to_test_err)?;
    let mut server =
        AppleMidiSessionMachine::new(0x3333_4444, 0x9999_8888, "舞台合成器".to_string(), 8)
            .map_err(to_test_err)?;

    let in_ctrl = client
        .start_invitation(AppleMidiChannelKind::Control)
        .map_err(to_test_err)?;
    assert_eq!(client.state(), AppleMidiSessionState::InvitingControl);

    let ok_ctrl = match server.handle_handshake(&in_ctrl).map_err(to_test_err)? {
        Some(pkt) => pkt,
        None => return Err("服务端未返回控制端口 OK 响应".to_string()),
    };
    assert_eq!(ok_ctrl.command, AppleMidiCommandCode::InvitationAccepted);
    assert_eq!(server.state(), AppleMidiSessionState::InvitingData);

    let in_data = match client.handle_handshake(&ok_ctrl).map_err(to_test_err)? {
        Some(pkt) => pkt,
        None => return Err("客户端未自动发起数据端口 IN 握手".to_string()),
    };
    assert_eq!(in_data.channel, AppleMidiChannelKind::Data);
    assert_eq!(client.state(), AppleMidiSessionState::InvitingData);

    let ok_data = match server.handle_handshake(&in_data).map_err(to_test_err)? {
        Some(pkt) => pkt,
        None => return Err("服务端未返回数据端口 OK 响应".to_string()),
    };
    assert_eq!(server.state(), AppleMidiSessionState::Established);

    let done = client.handle_handshake(&ok_data).map_err(to_test_err)?;
    assert!(done.is_none());
    assert_eq!(client.state(), AppleMidiSessionState::Established);
    assert_eq!(client.remote_ssrc(), Some(0x3333_4444));
    assert_eq!(client.remote_name(), Some("舞台合成器"));

    let bye = client.close_session().map_err(to_test_err)?;
    assert_eq!(client.state(), AppleMidiSessionState::Closed);
    let bye_res = server.handle_handshake(&bye).map_err(to_test_err)?;
    assert!(bye_res.is_none());
    assert_eq!(server.state(), AppleMidiSessionState::Closed);
    Ok(())
}

#[test]
fn applemidi_invitation_rejected_and_invalid_signature() -> Result<(), String> {
    let mut client = AppleMidiSessionMachine::new(0x1001, 0x2002, "客户端".to_string(), 4)
        .map_err(to_test_err)?;
    let _in_pkt = client
        .start_invitation(AppleMidiChannelKind::Control)
        .map_err(to_test_err)?;

    let bad_sig = AppleMidiHandshakePacket {
        signature: 0x1234,
        command: AppleMidiCommandCode::InvitationRejected,
        protocol_version: 2,
        initiator_token: 0x2002,
        ssrc: 0x3003,
        peer_name: "远端".to_string(),
        channel: AppleMidiChannelKind::Control,
    };
    assert!(matches!(
        client.handle_handshake(&bad_sig),
        Err(RtpMidiSpecError::InvalidSignature(0x1234))
    ));

    let no_pkt = AppleMidiHandshakePacket {
        signature: 0xFFFF,
        command: AppleMidiCommandCode::InvitationRejected,
        protocol_version: 2,
        initiator_token: 0x2002,
        ssrc: 0x3003,
        peer_name: "远端".to_string(),
        channel: AppleMidiChannelKind::Control,
    };
    let res = client.handle_handshake(&no_pkt).map_err(to_test_err)?;
    assert!(res.is_none());
    assert_eq!(client.state(), AppleMidiSessionState::Rejected);
    Ok(())
}

#[test]
fn applemidi_clock_sync_three_way_rtt_and_offset() -> Result<(), String> {
    let mut client = AppleMidiSessionMachine::new(0xAAAA_0001, 0x5555, "主机".to_string(), 4)
        .map_err(to_test_err)?;
    let mut server = AppleMidiSessionMachine::new(0xBBBB_0002, 0x6666, "从机".to_string(), 4)
        .map_err(to_test_err)?;

    let in1 = client
        .start_invitation(AppleMidiChannelKind::Control)
        .map_err(to_test_err)?;
    let ok1 = match server.handle_handshake(&in1).map_err(to_test_err)? {
        Some(p) => p,
        None => return Err("缺少控制端口握手回复".to_string()),
    };
    let in2 = match client.handle_handshake(&ok1).map_err(to_test_err)? {
        Some(p) => p,
        None => return Err("缺少数据端口握手请求".to_string()),
    };
    let ok2 = match server.handle_handshake(&in2).map_err(to_test_err)? {
        Some(p) => p,
        None => return Err("缺少数据端口握手回复".to_string()),
    };
    client.handle_handshake(&ok2).map_err(to_test_err)?;

    let ck0 = client.start_clock_sync(10_000).map_err(to_test_err)?;
    assert_eq!(ck0.count, 0);
    let ck1 = match server
        .handle_clock_sync(&ck0, 20_050)
        .map_err(to_test_err)?
    {
        Some(p) => p,
        None => return Err("服务端未回复 CK count=1".to_string()),
    };
    assert_eq!(ck1.count, 1);
    let ck2 = match client
        .handle_clock_sync(&ck1, 10_100)
        .map_err(to_test_err)?
    {
        Some(p) => p,
        None => return Err("客户端未回复 CK count=2".to_string()),
    };
    assert_eq!(ck2.count, 2);
    let finish = server
        .handle_clock_sync(&ck2, 20_100)
        .map_err(to_test_err)?;
    assert!(finish.is_none());

    let client_est = match client.clock_sync_estimate() {
        Some(e) => e,
        None => return Err("客户端缺少时钟同步估算结果".to_string()),
    };
    assert_eq!(client_est.rtt_100us, 100);
    assert_eq!(client_est.clock_offset_100us, -10_000);
    assert_eq!(client_est.sample_count, 1);

    let server_est = match server.clock_sync_estimate() {
        Some(e) => e,
        None => return Err("服务端缺少时钟同步估算结果".to_string()),
    };
    assert_eq!(server_est.rtt_100us, 100);
    assert_eq!(server_est.clock_offset_100us, -10_000);

    let bad_ck = AppleMidiClockSyncPacket {
        signature: 0xFFFF,
        ssrc: 0xBBBB_0002,
        count: 1,
        timestamp1_100us: 50_000,
        timestamp2_100us: 60_000,
        timestamp3_100us: 0,
    };
    assert!(matches!(
        client.handle_clock_sync(&bad_ck, 49_999),
        Err(RtpMidiSpecError::InvalidClockTimestampOrder)
    ));
    Ok(())
}

#[test]
fn rtp_midi_command_header_short_and_long_roundtrip() -> Result<(), String> {
    let short_hdr = RtpMidiCommandHeader {
        long_header: false,
        has_journal: true,
        has_initial_delta: true,
        phantom_status: false,
        command_length: 9,
    };
    short_hdr.validate(9).map_err(to_test_err)?;
    let encoded_short = short_hdr.encode_header_bytes().map_err(to_test_err)?;
    assert_eq!(encoded_short.len(), 1);
    let (decoded_short, consumed_short) =
        RtpMidiCommandHeader::decode_header_bytes(&encoded_short).map_err(to_test_err)?;
    assert_eq!(consumed_short, 1);
    assert_eq!(decoded_short, short_hdr);

    let long_hdr = RtpMidiCommandHeader {
        long_header: true,
        has_journal: true,
        has_initial_delta: false,
        phantom_status: true,
        command_length: 1029,
    };
    long_hdr.validate(1029).map_err(to_test_err)?;
    let encoded_long = long_hdr.encode_header_bytes().map_err(to_test_err)?;
    assert_eq!(encoded_long.len(), 2);
    let (decoded_long, consumed_long) =
        RtpMidiCommandHeader::decode_header_bytes(&encoded_long).map_err(to_test_err)?;
    assert_eq!(consumed_long, 2);
    assert_eq!(decoded_long, long_hdr);

    let invalid_empty = RtpMidiCommandHeader {
        long_header: false,
        has_journal: false,
        has_initial_delta: true,
        phantom_status: false,
        command_length: 0,
    };
    assert!(matches!(
        invalid_empty.validate(0),
        Err(RtpMidiSpecError::InvalidHeaderFlag(_))
    ));
    Ok(())
}

#[test]
fn sequence_number_wraparound_arithmetic() {
    assert_eq!(seq_delta_i32(65535, 0), 1);
    assert_eq!(seq_delta_i32(65534, 1), 3);
    assert_eq!(seq_delta_i32(0, 65535), -1);
    assert_eq!(seq_delta_i32(100, 100), 0);
    assert!(is_seq_newer(0, 65535));
    assert!(!is_seq_newer(65535, 0));
    assert!(is_seq_at_or_after(0, 0));
    assert_eq!(seq_distance_forward(65530, 5), Some(11));
    assert_eq!(seq_distance_forward(5, 65530), None);
}

#[test]
fn recovery_journal_chapters_c_p_n_w_t_reconstruction_and_idempotency() -> Result<(), String> {
    let ssrc = 0xDEAD_BEEF;
    let mut sender = RtpMidiJournalSender::new(ssrc, 10).map_err(to_test_err)?;
    let mut receiver = RtpMidiJournalReceiver::new(ReceiverConfig {
        expected_ssrc: ssrc,
        max_jitter_us: 20_000,
        max_reorder_window: 32,
        replay_window_size: 64,
        enforce_jitter_limit: true,
    })
    .map_err(to_test_err)?;

    let pkt10 = sender
        .build_packet(
            1_000,
            100_000,
            vec![TimedMidiCommand {
                delta_ticks: 0,
                message: MidiVoiceMessage::NoteOn {
                    channel: 0,
                    pitch: 60,
                    velocity: 100,
                },
            }],
            false,
        )
        .map_err(to_test_err)?;
    let rep10 = receiver.process_packet(&pkt10).map_err(to_test_err)?;
    assert_eq!(rep10.status, PacketProcessStatus::InOrder);

    let _lost_pkt11 = sender
        .build_packet(
            1_100,
            110_000,
            vec![
                TimedMidiCommand {
                    delta_ticks: 0,
                    message: MidiVoiceMessage::ControlChange {
                        channel: 0,
                        controller: 0,
                        value: 3,
                    },
                },
                TimedMidiCommand {
                    delta_ticks: 1,
                    message: MidiVoiceMessage::ControlChange {
                        channel: 0,
                        controller: 32,
                        value: 7,
                    },
                },
                TimedMidiCommand {
                    delta_ticks: 2,
                    message: MidiVoiceMessage::ProgramChange {
                        channel: 0,
                        program: 42,
                    },
                },
                TimedMidiCommand {
                    delta_ticks: 3,
                    message: MidiVoiceMessage::ControlChange {
                        channel: 0,
                        controller: 64,
                        value: 127,
                    },
                },
                TimedMidiCommand {
                    delta_ticks: 4,
                    message: MidiVoiceMessage::PitchBend {
                        channel: 0,
                        value: 12_000,
                    },
                },
                TimedMidiCommand {
                    delta_ticks: 5,
                    message: MidiVoiceMessage::ChannelPressure {
                        channel: 0,
                        pressure: 88,
                    },
                },
                TimedMidiCommand {
                    delta_ticks: 6,
                    message: MidiVoiceMessage::NoteOff {
                        channel: 0,
                        pitch: 60,
                        velocity: 0,
                    },
                },
                TimedMidiCommand {
                    delta_ticks: 7,
                    message: MidiVoiceMessage::NoteOn {
                        channel: 0,
                        pitch: 64,
                        velocity: 110,
                    },
                },
            ],
            true,
        )
        .map_err(to_test_err)?;

    let pkt12 = sender
        .build_packet(
            1_200,
            120_000,
            vec![TimedMidiCommand {
                delta_ticks: 0,
                message: MidiVoiceMessage::ControlChange {
                    channel: 0,
                    controller: 7,
                    value: 95,
                },
            }],
            true,
        )
        .map_err(to_test_err)?;

    let rep12 = receiver.process_packet(&pkt12).map_err(to_test_err)?;
    match &rep12.status {
        PacketProcessStatus::RecoveredFromLoss {
            lost_count,
            recovered_commands,
        } => {
            assert_eq!(*lost_count, 1);
            assert!(
                recovered_commands.contains(&MidiVoiceMessage::ProgramChange {
                    channel: 0,
                    program: 42
                })
            );
            assert!(
                recovered_commands.contains(&MidiVoiceMessage::ControlChange {
                    channel: 0,
                    controller: 64,
                    value: 127
                })
            );
            assert!(recovered_commands.contains(&MidiVoiceMessage::PitchBend {
                channel: 0,
                value: 12_000
            }));
            assert!(
                recovered_commands.contains(&MidiVoiceMessage::ChannelPressure {
                    channel: 0,
                    pressure: 88
                })
            );
            assert!(recovered_commands.contains(&MidiVoiceMessage::NoteOff {
                channel: 0,
                pitch: 60,
                velocity: 0
            }));
            assert!(recovered_commands.contains(&MidiVoiceMessage::NoteOn {
                channel: 0,
                pitch: 64,
                velocity: 110
            }));
        }
        other => return Err(format!("期望触发丢包恢复，实际状态为 {other:?}")),
    }

    let ch0 = match receiver.channel_state(0) {
        Some(s) => s,
        None => return Err("通道 0 状态缺失".to_string()),
    };
    assert_eq!(ch0.program, Some(42));
    assert_eq!(ch0.bank_msb, Some(3));
    assert_eq!(ch0.bank_lsb, Some(7));
    assert_eq!(ch0.pitch_bend, 12_000);
    assert_eq!(ch0.channel_pressure, 88);
    assert_eq!(ch0.controllers.get(&64), Some(&127));
    assert_eq!(ch0.controllers.get(&7), Some(&95));
    assert!(!ch0.active_notes.contains_key(&60));
    assert_eq!(ch0.active_notes.get(&64), Some(&110));

    let dup_rep12 = receiver.process_packet(&pkt12).map_err(to_test_err)?;
    assert_eq!(dup_rep12.status, PacketProcessStatus::DuplicateIgnored);
    assert!(dup_rep12.emitted_commands.is_empty());
    assert_eq!(receiver.metrics().duplicates_ignored, 1);

    if let Some(journal) = &pkt12.recovery_journal {
        let second_pass = receiver
            .reconcile_journal_idempotent(journal)
            .map_err(to_test_err)?;
        assert!(second_pass.is_empty());
    }
    Ok(())
}

#[test]
fn receiver_wraparound_tracking_and_sender_feedback_pruning() -> Result<(), String> {
    let ssrc = 0x7777_8888;
    let mut sender = RtpMidiJournalSender::new(ssrc, 65534).map_err(to_test_err)?;
    let mut receiver = RtpMidiJournalReceiver::new(ReceiverConfig {
        expected_ssrc: ssrc,
        max_jitter_us: 10_000,
        max_reorder_window: 16,
        replay_window_size: 32,
        enforce_jitter_limit: true,
    })
    .map_err(to_test_err)?;

    let p0 = sender
        .build_packet(
            100,
            10_000,
            vec![TimedMidiCommand {
                delta_ticks: 0,
                message: MidiVoiceMessage::NoteOn {
                    channel: 1,
                    pitch: 72,
                    velocity: 90,
                },
            }],
            false,
        )
        .map_err(to_test_err)?;
    let p1 = sender
        .build_packet(
            200,
            20_000,
            vec![TimedMidiCommand {
                delta_ticks: 0,
                message: MidiVoiceMessage::PitchBend {
                    channel: 1,
                    value: 9_000,
                },
            }],
            true,
        )
        .map_err(to_test_err)?;
    let p2 = sender
        .build_packet(
            300,
            30_000,
            vec![TimedMidiCommand {
                delta_ticks: 0,
                message: MidiVoiceMessage::ChannelPressure {
                    channel: 1,
                    pressure: 55,
                },
            }],
            true,
        )
        .map_err(to_test_err)?;

    assert_eq!(p0.sequence_number, 65534);
    assert_eq!(p1.sequence_number, 65535);
    assert_eq!(p2.sequence_number, 0);

    receiver.process_packet(&p0).map_err(to_test_err)?;
    receiver.process_packet(&p1).map_err(to_test_err)?;
    let rep2 = receiver.process_packet(&p2).map_err(to_test_err)?;
    assert_eq!(rep2.status, PacketProcessStatus::InOrder);
    assert_eq!(rep2.next_checkpoint_seq, 0);
    assert_eq!(receiver.metrics().wraparound_count, 1);

    let feedback = AppleMidiReceiverFeedbackPacket {
        signature: 0xFFFF,
        ssrc,
        checkpoint_seq: 0,
    };
    let pruned = sender
        .apply_receiver_feedback(&feedback)
        .map_err(to_test_err)?;
    assert_eq!(pruned, 3);
    assert_eq!(sender.checkpoint_seq(), 0);
    Ok(())
}

#[test]
fn jitter_window_and_reorder_window_enforcement() -> Result<(), String> {
    let ssrc = 0x5151_6262;
    let mut sender = RtpMidiJournalSender::new(ssrc, 100).map_err(to_test_err)?;
    let mut receiver = RtpMidiJournalReceiver::new(ReceiverConfig {
        expected_ssrc: ssrc,
        max_jitter_us: 5_000,
        max_reorder_window: 4,
        replay_window_size: 32,
        enforce_jitter_limit: true,
    })
    .map_err(to_test_err)?;

    let p100 = sender
        .build_packet(1_000, 100_000, Vec::new(), false)
        .map_err(to_test_err)?;
    receiver.process_packet(&p100).map_err(to_test_err)?;

    let p101_jittery = sender
        .build_packet(1_100, 130_000, Vec::new(), false)
        .map_err(to_test_err)?;
    assert!(matches!(
        receiver.process_packet(&p101_jittery),
        Err(RtpMidiSpecError::JitterWindowExceeded { .. })
    ));
    assert_eq!(receiver.highest_seq(), Some(100));

    let p102 = sender
        .build_packet(1_200, 121_000, Vec::new(), false)
        .map_err(to_test_err)?;
    let p103 = sender
        .build_packet(1_300, 131_000, Vec::new(), false)
        .map_err(to_test_err)?;
    let _ = p102;
    let _ = p103;
    let p104 = sender
        .build_packet(1_400, 140_500, Vec::new(), false)
        .map_err(to_test_err)?;
    let p105 = sender
        .build_packet(1_500, 150_500, Vec::new(), false)
        .map_err(to_test_err)?;
    let p106 = sender
        .build_packet(1_600, 160_500, Vec::new(), false)
        .map_err(to_test_err)?;
    receiver.process_packet(&p106).map_err(to_test_err)?;

    let rep104 = receiver.process_packet(&p104).map_err(to_test_err)?;
    assert_eq!(
        rep104.status,
        PacketProcessStatus::ReorderedAccepted { delta: -2 }
    );
    let _ = p105;

    let mut old_pkt = p100.clone();
    old_pkt.sequence_number = 95;
    old_pkt.rtp_timestamp_100us = 1_610;
    old_pkt.arrival_time_us = 161_500;
    assert!(matches!(
        receiver.process_packet(&old_pkt),
        Err(RtpMidiSpecError::ReorderWindowExceeded { .. })
    ));
    Ok(())
}

#[test]
fn recovery_journal_validation_and_pruning_rules() -> Result<(), String> {
    let mut channels = BTreeMap::new();
    let mut ch_c = ChapterCJournal::default();
    ch_c.controllers.insert(
        1,
        ChapterCEntry {
            controller: 1,
            value: 64,
            is_toggle: false,
            toggle_count: 0,
            last_seq: 20,
        },
    );
    let mut ch_n = ChapterNJournal::default();
    ch_n.notes.insert(
        60,
        ChapterNNoteEntry {
            pitch: 60,
            velocity: 100,
            is_active: true,
            last_seq: 22,
        },
    );
    channels.insert(
        2,
        ChannelRecoveryJournal {
            channel: 2,
            chapter_c: Some(ch_c),
            chapter_p: Some(ChapterPJournal {
                program: 5,
                bank_msb: Some(1),
                bank_lsb: Some(2),
                last_seq: 19,
            }),
            chapter_n: Some(ch_n),
            chapter_w: Some(ChapterWJournal {
                pitch_bend: 8192,
                last_seq: 21,
            }),
            chapter_t: Some(ChapterTJournal {
                pressure: 40,
                last_seq: 18,
            }),
        },
    );

    let mut snapshot = RecoveryJournalSnapshot {
        header: RecoveryJournalHeader {
            single_packet_loss: true,
            has_system_journal: false,
            has_channel_journal: true,
            enhanced_encoding: false,
            total_channels: 1,
            checkpoint_seq: 15,
        },
        channels,
    };
    snapshot.validate().map_err(to_test_err)?;

    let pruned = snapshot.prune_before(20);
    assert_eq!(pruned, 3);
    assert_eq!(snapshot.header.checkpoint_seq, 20);
    assert_eq!(snapshot.header.total_channels, 1);

    let pruned_rest = snapshot.prune_before(22);
    assert_eq!(pruned_rest, 2);
    assert!(!snapshot.header.has_channel_journal);
    assert_eq!(snapshot.header.total_channels, 0);
    Ok(())
}

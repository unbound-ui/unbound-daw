use super::*;

fn assert_approx(actual: f64, expected: f64, eps: f64) {
    assert!(
        (actual - expected).abs() <= eps,
        "expected {} +/- {}, got {}",
        expected,
        eps,
        actual
    );
}

#[test]
fn test_mcm_single_and_dual_zone_configuration_and_overlap_shrink() -> Result<(), String> {
    let mut engine = MpeRouterEngine::new();

    let lower_msgs = encode_mcm_messages(MpeZoneId::Lower, 10).map_err(|e| e.to_string())?;
    let mut configured = 0usize;
    for (idx, msg) in lower_msgs.into_iter().enumerate() {
        let events = engine
            .process_message(msg, idx as u64)
            .map_err(|e| e.to_string())?;
        for ev in events {
            if let FoldedNoteEvent::ZoneConfigured { resolution, .. } = ev {
                assert_eq!(resolution.configured_zone, MpeZoneId::Lower);
                assert_eq!(resolution.requested_member_count, 10);
                assert_eq!(resolution.adjusted_other_zone, None);
                configured += 1;
            }
        }
    }
    assert_eq!(configured, 1);
    assert_eq!(
        engine.layout().zone(MpeZoneId::Lower).member_channels(),
        vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
    );
    assert_eq!(
        engine.layout().channel_role(0).map_err(|e| e.to_string())?,
        ChannelRole::Master(MpeZoneId::Lower)
    );
    assert_eq!(
        engine
            .layout()
            .channel_role(10)
            .map_err(|e| e.to_string())?,
        ChannelRole::Member(MpeZoneId::Lower)
    );
    assert_eq!(
        engine
            .layout()
            .channel_role(11)
            .map_err(|e| e.to_string())?,
        ChannelRole::Unassigned
    );

    let upper_msgs = encode_mcm_messages(MpeZoneId::Upper, 8).map_err(|e| e.to_string())?;
    let mut overlap_resolution = None;
    for (idx, msg) in upper_msgs.into_iter().enumerate() {
        let events = engine
            .process_message(msg, 100 + idx as u64)
            .map_err(|e| e.to_string())?;
        for ev in events {
            if let FoldedNoteEvent::ZoneConfigured { resolution, .. } = ev {
                overlap_resolution = Some(resolution);
            }
        }
    }
    let res = match overlap_resolution {
        Some(r) => r,
        None => return Err("未收到上区配置事件".to_string()),
    };
    assert_eq!(res.configured_zone, MpeZoneId::Upper);
    assert_eq!(res.adjusted_other_zone, Some(MpeZoneId::Lower));
    assert_eq!(res.previous_other_member_count, 10);
    assert_eq!(res.new_other_member_count, 6);
    assert_eq!(res.evicted_channels, vec![7, 8, 9, 10]);
    assert!(engine.layout().is_dual_zone_active());
    assert_eq!(
        engine.layout().total_member_channels(),
        max_dual_zone_member_channels()
    );
    assert_eq!(
        engine.layout().zone(MpeZoneId::Lower).member_channels(),
        vec![1, 2, 3, 4, 5, 6]
    );
    assert_eq!(
        engine.layout().zone(MpeZoneId::Upper).member_channels(),
        vec![7, 8, 9, 10, 11, 12, 13, 14]
    );

    let full_lower = engine
        .configure_zone_mcm(MpeZoneId::Lower, 15)
        .map_err(|e| e.to_string())?;
    assert_eq!(full_lower.adjusted_other_zone, Some(MpeZoneId::Upper));
    assert_eq!(full_lower.new_other_member_count, 0);
    assert!(!engine.layout().zone(MpeZoneId::Upper).is_enabled());
    assert_eq!(
        engine
            .layout()
            .zone(MpeZoneId::Lower)
            .member_channels()
            .len(),
        15
    );

    let disable_lower = engine
        .configure_zone_mcm(MpeZoneId::Lower, 0)
        .map_err(|e| e.to_string())?;
    assert_eq!(disable_lower.requested_member_count, 0);
    assert!(!engine.layout().zone(MpeZoneId::Lower).is_enabled());
    Ok(())
}

#[test]
fn test_member_channel_allocation_release_and_voice_stealing_policies() -> Result<(), String> {
    let mut engine = MpeRouterEngine::new();
    engine
        .configure_zone_mcm(MpeZoneId::Lower, 3)
        .map_err(|e| e.to_string())?;

    let a1 = engine
        .allocate_member_channel(
            MpeZoneId::Lower,
            60,
            100,
            10,
            VoiceStealingPolicy::OldestActive,
        )
        .map_err(|e| e.to_string())?;
    let a2 = engine
        .allocate_member_channel(
            MpeZoneId::Lower,
            64,
            50,
            20,
            VoiceStealingPolicy::OldestActive,
        )
        .map_err(|e| e.to_string())?;
    let a3 = engine
        .allocate_member_channel(
            MpeZoneId::Lower,
            67,
            90,
            30,
            VoiceStealingPolicy::OldestActive,
        )
        .map_err(|e| e.to_string())?;

    assert_eq!(a1.member_channel, 1);
    assert_eq!(a2.member_channel, 2);
    assert_eq!(a3.member_channel, 3);
    assert_eq!(a1.stolen_note_id, None);

    engine
        .process_message(
            MidiChannelMessage::PitchBend {
                channel: 2,
                value_14bit: 16383,
            },
            35,
        )
        .map_err(|e| e.to_string())?;
    engine
        .process_message(
            MidiChannelMessage::ControlChange {
                channel: 2,
                controller: 74,
                value: 120,
            },
            36,
        )
        .map_err(|e| e.to_string())?;

    let stolen_lowest = engine
        .allocate_member_channel(
            MpeZoneId::Lower,
            72,
            110,
            40,
            VoiceStealingPolicy::LowestVelocity,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(stolen_lowest.member_channel, 2);
    assert_eq!(stolen_lowest.stolen_note_id, Some(a2.note_id));
    assert!(stolen_lowest.expression_reset);

    let snap_after_steal = engine
        .voice_snapshot(stolen_lowest.note_id)
        .map_err(|e| e.to_string())?;
    assert_approx(snap_after_steal.member_pitch_bend_semitones, 0.0, 1e-9);
    assert_approx(snap_after_steal.member_timbre, 0.0, 1e-9);
    assert_approx(snap_after_steal.member_pressure, 0.0, 1e-9);

    let stolen_oldest = engine
        .allocate_member_channel(
            MpeZoneId::Lower,
            74,
            105,
            50,
            VoiceStealingPolicy::OldestActive,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(stolen_oldest.member_channel, 1);
    assert_eq!(stolen_oldest.stolen_note_id, Some(a1.note_id));

    let same_pitch = engine
        .allocate_member_channel(
            MpeZoneId::Lower,
            67,
            88,
            60,
            VoiceStealingPolicy::SamePitchReuse,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(same_pitch.member_channel, 3);
    assert_eq!(same_pitch.stolen_note_id, Some(a3.note_id));

    engine
        .release_note(stolen_lowest.note_id, 70)
        .map_err(|e| e.to_string())?;
    engine
        .release_note(stolen_oldest.note_id, 80)
        .map_err(|e| e.to_string())?;

    let reused = engine
        .allocate_member_channel(
            MpeZoneId::Lower,
            76,
            95,
            90,
            VoiceStealingPolicy::OldestActive,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(reused.member_channel, 2);
    assert!(reused.reused_released_channel);
    assert_eq!(reused.stolen_note_id, None);
    Ok(())
}

#[test]
fn test_xyz_per_note_expression_and_master_broadcast_composition() -> Result<(), String> {
    let mut engine = MpeRouterEngine::new();
    engine
        .configure_zone_mcm(MpeZoneId::Lower, 4)
        .map_err(|e| e.to_string())?;
    engine
        .set_timbre_smoothing_alpha(0.5)
        .map_err(|e| e.to_string())?;

    let n1_events = engine
        .process_message(
            MidiChannelMessage::NoteOn {
                channel: 1,
                pitch: 60,
                velocity: 100,
            },
            10,
        )
        .map_err(|e| e.to_string())?;
    let note1_id = match n1_events.first() {
        Some(FoldedNoteEvent::NoteOn { note_id, .. }) => *note_id,
        _ => return Err("预期产生音符 1 开启事件".to_string()),
    };

    let n2_events = engine
        .process_message(
            MidiChannelMessage::NoteOn {
                channel: 2,
                pitch: 64,
                velocity: 90,
            },
            11,
        )
        .map_err(|e| e.to_string())?;
    let note2_id = match n2_events.first() {
        Some(FoldedNoteEvent::NoteOn { note_id, .. }) => *note_id,
        _ => return Err("预期产生音符 2 开启事件".to_string()),
    };

    engine
        .process_message(
            MidiChannelMessage::PitchBend {
                channel: 1,
                value_14bit: 16383,
            },
            20,
        )
        .map_err(|e| e.to_string())?;
    engine
        .process_message(
            MidiChannelMessage::PitchBend {
                channel: 0,
                value_14bit: 0,
            },
            21,
        )
        .map_err(|e| e.to_string())?;

    engine
        .process_message(
            MidiChannelMessage::ControlChange {
                channel: 1,
                controller: 74,
                value: 127,
            },
            22,
        )
        .map_err(|e| e.to_string())?;
    engine
        .process_message(
            MidiChannelMessage::ControlChange {
                channel: 0,
                controller: 74,
                value: 127,
            },
            23,
        )
        .map_err(|e| e.to_string())?;

    engine
        .process_message(
            MidiChannelMessage::ChannelPressure {
                channel: 1,
                pressure: 64,
            },
            24,
        )
        .map_err(|e| e.to_string())?;
    engine
        .process_message(
            MidiChannelMessage::ChannelPressure {
                channel: 0,
                pressure: 32,
            },
            25,
        )
        .map_err(|e| e.to_string())?;

    let s1 = engine.voice_snapshot(note1_id).map_err(|e| e.to_string())?;
    assert_approx(s1.member_pitch_bend_semitones, 48.0, 1e-6);
    assert_approx(s1.master_pitch_bend_semitones, -2.0, 1e-6);
    assert_approx(s1.combined_pitch_bend_semitones, 46.0, 1e-6);
    assert_approx(s1.member_timbre, 0.5, 1e-6);
    assert_approx(s1.master_timbre, 0.5, 1e-6);
    assert_approx(s1.combined_timbre, 1.0, 1e-6);
    assert_approx(s1.member_pressure, 64.0 / 127.0, 1e-6);
    assert_approx(s1.master_pressure, 32.0 / 127.0, 1e-6);
    assert_approx(s1.combined_pressure, 96.0 / 127.0, 1e-6);

    let s2 = engine.voice_snapshot(note2_id).map_err(|e| e.to_string())?;
    assert_approx(s2.member_pitch_bend_semitones, 0.0, 1e-6);
    assert_approx(s2.master_pitch_bend_semitones, -2.0, 1e-6);
    assert_approx(s2.combined_pitch_bend_semitones, -2.0, 1e-6);
    assert_approx(s2.member_timbre, 0.0, 1e-6);
    assert_approx(s2.combined_timbre, 0.5, 1e-6);

    engine
        .process_message(
            MidiChannelMessage::ControlChange {
                channel: 0,
                controller: 64,
                value: 127,
            },
            30,
        )
        .map_err(|e| e.to_string())?;
    let off_held = engine
        .process_message(
            MidiChannelMessage::NoteOff {
                channel: 1,
                pitch: 60,
                velocity: 0,
            },
            31,
        )
        .map_err(|e| e.to_string())?;
    match off_held.first() {
        Some(FoldedNoteEvent::NoteOff {
            held_by_sustain, ..
        }) => assert!(*held_by_sustain),
        _ => return Err("预期延音保持状态".to_string()),
    }
    assert_eq!(
        engine.slot(1).map_err(|e| e.to_string())?.state,
        ChannelLifecycleState::Active
    );

    let sustain_up = engine
        .process_message(
            MidiChannelMessage::ControlChange {
                channel: 0,
                controller: 64,
                value: 0,
            },
            40,
        )
        .map_err(|e| e.to_string())?;
    let released_by_pedal = sustain_up.iter().any(|ev| {
        matches!(
            ev,
            FoldedNoteEvent::NoteOff {
                note_id,
                held_by_sustain: false,
                ..
            } if *note_id == note1_id
        )
    });
    assert!(released_by_pedal);
    assert_eq!(
        engine.slot(1).map_err(|e| e.to_string())?.state,
        ChannelLifecycleState::Released
    );
    Ok(())
}

#[test]
fn test_rpn_pitch_bend_range_and_14bit_timbre_updates() -> Result<(), String> {
    let mut engine = MpeRouterEngine::new();
    engine
        .configure_zone_mcm(MpeZoneId::Upper, 4)
        .map_err(|e| e.to_string())?;

    let master_pb_range = PitchBendRange::new(12, 50).map_err(|e| e.to_string())?;
    for (i, msg) in encode_pitch_bend_range_messages(upper_master_channel(), master_pb_range)
        .map_err(|e| e.to_string())?
        .into_iter()
        .enumerate()
    {
        engine
            .process_message(msg, i as u64)
            .map_err(|e| e.to_string())?;
    }

    let member_pb_range = PitchBendRange::new(24, 0).map_err(|e| e.to_string())?;
    for (i, msg) in encode_pitch_bend_range_messages(14, member_pb_range)
        .map_err(|e| e.to_string())?
        .into_iter()
        .enumerate()
    {
        engine
            .process_message(msg, 20 + i as u64)
            .map_err(|e| e.to_string())?;
    }

    assert_eq!(
        engine
            .layout()
            .zone(MpeZoneId::Upper)
            .master_pitch_bend_range,
        master_pb_range
    );
    assert_eq!(
        engine
            .layout()
            .zone(MpeZoneId::Upper)
            .member_pitch_bend_range,
        member_pb_range
    );

    let on_ev = engine
        .process_raw_bytes(&[0x9E, 72, 110], 50)
        .map_err(|e| e.to_string())?;
    let note_id = match on_ev.first() {
        Some(FoldedNoteEvent::NoteOn { note_id, .. }) => *note_id,
        _ => return Err("预期上区成员通道 14 开启音符".to_string()),
    };

    engine
        .process_raw_bytes(&[0xEE, 0x7F, 0x7F], 51)
        .map_err(|e| e.to_string())?;
    engine
        .process_raw_bytes(&[0xEF, 0x7F, 0x7F], 52)
        .map_err(|e| e.to_string())?;
    engine
        .process_message(
            MidiChannelMessage::ControlChange {
                channel: 14,
                controller: 74,
                value: 64,
            },
            53,
        )
        .map_err(|e| e.to_string())?;
    engine
        .process_message(
            MidiChannelMessage::ControlChange {
                channel: 14,
                controller: 106,
                value: 64,
            },
            54,
        )
        .map_err(|e| e.to_string())?;

    let snap = engine.voice_snapshot(note_id).map_err(|e| e.to_string())?;
    assert_approx(snap.member_pitch_bend_semitones, 24.0, 1e-6);
    assert_approx(snap.master_pitch_bend_semitones, 12.5, 1e-6);
    assert_approx(snap.combined_pitch_bend_semitones, 36.5, 1e-6);
    let expected_14bit = f64::from((64u16 << 7) | 64u16) / 16383.0;
    assert_approx(snap.member_timbre, expected_14bit, 1e-6);
    Ok(())
}

#[test]
fn test_single_channel_folding_audit_and_chinese_errors() -> Result<(), String> {
    let mut engine = MpeRouterEngine::new();
    engine
        .configure_zone_mcm(MpeZoneId::Lower, 2)
        .map_err(|e| e.to_string())?;

    let stream = vec![
        (
            1,
            MidiChannelMessage::ControlChange {
                channel: 1,
                controller: 101,
                value: 0,
            },
        ),
        (
            2,
            MidiChannelMessage::ControlChange {
                channel: 1,
                controller: 100,
                value: 6,
            },
        ),
        (
            3,
            MidiChannelMessage::ControlChange {
                channel: 1,
                controller: 6,
                value: 4,
            },
        ),
        (
            4,
            MidiChannelMessage::NoteOn {
                channel: 1,
                pitch: 60,
                velocity: 100,
            },
        ),
        (
            5,
            MidiChannelMessage::NoteOn {
                channel: 1,
                pitch: 62,
                velocity: 110,
            },
        ),
    ];

    let folded = engine
        .fold_stream_to_single_channel(&stream, 0)
        .map_err(|e| e.to_string())?;
    assert!(folded.iter().all(|e| e.target_channel == 0));

    let report = engine.audit_report();
    assert_eq!(report.lower_member_count, 2);
    assert_eq!(report.total_notes_allocated, 2);
    assert_eq!(report.total_voice_steals, 1);
    assert_eq!(report.active_voice_count, 1);
    assert_approx(report.lower_zone_utilization, 0.5, 1e-9);
    assert_eq!(
        report
            .violation_counts
            .get(&ProtocolViolationKind::MemberChannelMcm),
        Some(&1)
    );
    assert!(
        report
            .violations
            .iter()
            .any(|v| v.detail_zh.contains("误发 MPE 配置消息"))
    );

    let err_ch = MpeSpecError::InvalidMidiChannel { channel: 16 }.to_string();
    assert!(err_ch.contains("通道编号无效"));
    let err_data = MpeSpecError::InvalidDataByte { value: 200 }.to_string();
    assert!(err_data.contains("数据字节越界"));
    let err_pb = MpeSpecError::InvalidPitchBend14Bit { value: 20000 }.to_string();
    assert!(err_pb.contains("弯音值越界"));
    let err_cnt = MpeSpecError::InvalidMemberChannelCount { count: 16 }.to_string();
    assert!(err_cnt.contains("成员通道数量无效"));
    let err_rng = MpeSpecError::InvalidPitchBendRange {
        semitones: 97,
        cents: 0,
    }
    .to_string();
    assert!(err_rng.contains("弯音范围参数无效"));
    let err_alpha = MpeSpecError::InvalidSmoothingFactor { alpha: 0.0 }.to_string();
    assert!(err_alpha.contains("音色平滑系数无效"));
    let err_disabled = MpeSpecError::ZoneDisabled {
        zone: MpeZoneId::Upper,
    }
    .to_string();
    assert!(err_disabled.contains("分区未启用"));
    let err_note = MpeSpecError::NoteNotFound { note_id: 999 }.to_string();
    assert!(err_note.contains("未找到指定的音符标识"));
    let err_len = MpeSpecError::MalformedMidiBytes { len: 1 }.to_string();
    assert!(err_len.contains("字节长度无效"));
    let err_status = MpeSpecError::UnsupportedMidiStatus { status: 0xF0 }.to_string();
    assert!(err_status.contains("不支持的 MIDI 状态字节"));
    let err_mcm = MpeSpecError::MemberChannelMcmForbidden { channel: 3 }.to_string();
    assert!(err_mcm.contains("禁止发送 MPE 配置消息"));

    let raw_roundtrip = MidiChannelMessage::PitchBend {
        channel: lower_master_channel(),
        value_14bit: 12345,
    }
    .to_raw_bytes()
    .map_err(|e| e.to_string())?;
    let parsed = MidiChannelMessage::from_raw_bytes(&raw_roundtrip).map_err(|e| e.to_string())?;
    assert_eq!(
        parsed,
        MidiChannelMessage::PitchBend {
            channel: 0,
            value_14bit: 12345
        }
    );
    Ok(())
}

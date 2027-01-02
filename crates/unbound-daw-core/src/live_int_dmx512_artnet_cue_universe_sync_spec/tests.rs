use super::*;

fn sample_rgbw_specs() -> Vec<FixtureChannelSpec> {
    vec![
        FixtureChannelSpec {
            offset: 0,
            role: ChannelRole::Dimmer,
            default_value: 0,
            htp_preferred: true,
            fine_channel: false,
        },
        FixtureChannelSpec {
            offset: 1,
            role: ChannelRole::Red,
            default_value: 0,
            htp_preferred: false,
            fine_channel: false,
        },
        FixtureChannelSpec {
            offset: 2,
            role: ChannelRole::Green,
            default_value: 0,
            htp_preferred: false,
            fine_channel: false,
        },
        FixtureChannelSpec {
            offset: 3,
            role: ChannelRole::Blue,
            default_value: 0,
            htp_preferred: false,
            fine_channel: false,
        },
    ]
}

#[test]
fn artnet_address_and_channel_range_validation() {
    let Ok(addr) = ArtNetAddress::new(2, 5, 11) else {
        panic!("地址应有效");
    };
    assert_eq!(addr.net(), 2);
    assert_eq!(addr.subnet(), 5);
    assert_eq!(addr.universe(), 11);
    assert_eq!(addr.port_address(), (2 << 8) | (5 << 4) | 11);
    let Ok(decoded) = ArtNetAddress::from_port_address(addr.port_address()) else {
        panic!("端口地址应可解码");
    };
    assert_eq!(decoded, addr);
    assert_eq!(
        ArtNetAddress::new(128, 0, 0),
        Err(DmxSyncError::InvalidArtNetNet { value: 128 })
    );
    assert_eq!(
        ArtNetAddress::new(0, 16, 0),
        Err(DmxSyncError::InvalidArtNetSubnet { value: 16 })
    );
    assert_eq!(
        ArtNetAddress::new(0, 0, 16),
        Err(DmxSyncError::InvalidArtNetUniverse { value: 16 })
    );
    assert_eq!(
        DmxChannel::new(0),
        Err(DmxSyncError::InvalidDmxChannel { value: 0 })
    );
    assert_eq!(
        DmxChannel::new(513),
        Err(DmxSyncError::InvalidDmxChannel { value: 513 })
    );
    let Ok(ch_500) = DmxChannel::new(500) else {
        panic!("500 通道应有效");
    };
    assert!(ChannelRange::new(ch_500, 13).is_ok());
    assert_eq!(
        ChannelRange::new(ch_500, 14),
        Err(DmxSyncError::ChannelSpanOverflow {
            start: 500,
            length: 14,
        })
    );
    let Ok(r1) = ChannelRange::new(ch_500, 5) else {
        panic!("区间 r1 应有效");
    };
    let Ok(ch_504) = DmxChannel::new(504) else {
        panic!("504 通道应有效");
    };
    let Ok(r2) = ChannelRange::new(ch_504, 4) else {
        panic!("区间 r2 应有效");
    };
    assert!(r1.overlaps(&r2));
    assert!(r1.contains(ch_504));
}

#[test]
fn art_dmx_codec_roundtrip_and_error_guards() {
    let Ok(mut frame) = DmxUniverseFrame::new_blackout(0x0123, 7, 1000) else {
        panic!("黑场帧构造失败");
    };
    let Ok(ch1) = DmxChannel::new(1) else {
        panic!("通道 1 应有效");
    };
    assert!(frame.apply_range(ch1, &[255, 128, 64, 32]).is_ok());
    assert_eq!(frame.active_channel_count(), 4);
    assert!(!frame.is_blackout());
    assert_eq!(frame.get(ch1), 255);

    let Ok(packet) = ArtDmxPacket::from_frame(&frame, 1) else {
        panic!("ArtDmx 数据包构建失败");
    };
    let Ok(wire) = encode_art_dmx(&packet) else {
        panic!("编码失败");
    };
    assert_eq!(wire.len(), 18 + 512);
    let Ok(decoded) = decode_art_dmx(&wire) else {
        panic!("解码失败");
    };
    assert_eq!(decoded, packet);

    let mut bad_header = wire.clone();
    bad_header[0] = b'X';
    assert_eq!(
        decode_art_dmx(&bad_header),
        Err(DmxSyncError::InvalidArtDmxHeader)
    );
    let mut bad_op = wire.clone();
    bad_op[8] = 0x99;
    assert!(matches!(
        decode_art_dmx(&bad_op),
        Err(DmxSyncError::InvalidArtDmxOpcode { .. })
    ));
    let mut odd_pkt = packet;
    odd_pkt.data = vec![1, 2, 3];
    assert_eq!(
        encode_art_dmx(&odd_pkt),
        Err(DmxSyncError::InvalidArtDmxLength { length: 3 })
    );
    assert!(matches!(
        decode_art_dmx(&wire[..10]),
        Err(DmxSyncError::ArtDmxPacketTruncated { .. })
    ));
}

#[test]
fn cue_fade_interpolation_and_musical_sync() {
    let pos = MusicalPosition {
        bar: 2,
        beat: 1,
        tick: 0,
    };
    let Ok(us) = pos.to_microseconds(4, 12000, 480) else {
        panic!("乐理时间转换失败");
    };
    assert_eq!(us, 2_000_000);
    assert_eq!(eval_fade_permille(FadeCurve::Linear, 500), 500);
    assert_eq!(eval_fade_permille(FadeCurve::EaseIn, 500), 250);
    assert_eq!(eval_fade_permille(FadeCurve::EaseOut, 500), 750);
    assert_eq!(eval_fade_permille(FadeCurve::SCurve, 500), 500);
    assert_eq!(eval_fade_permille(FadeCurve::SnapStart, 1), 1000);
    assert_eq!(eval_fade_permille(FadeCurve::SnapEnd, 999), 0);

    let mut engine = DmxUniverseSyncEngine::new(8, 5_000_000);
    let Ok(u0) = ArtNetAddress::new(0, 0, 0) else {
        panic!("宇宙地址应有效");
    };
    assert!(
        engine
            .register_universe(u0, "主舞台", MergeMode::Htp)
            .is_ok()
    );
    let Ok(ch1) = DmxChannel::new(1) else {
        panic!("通道 1 应有效");
    };
    let Ok(patch) = FixturePatch::new("fix-a", "前光灯", 0, ch1, sample_rgbw_specs(), None)
    else {
        panic!("灯具配接失败");
    };
    assert!(engine.patch_fixture(patch).is_ok());

    let Ok(cue1) = LightingCue::new(
        "cue-1",
        1,
        "开场暖光",
        CueTriggerMode::ManualGo,
        1000,
        FadeCurve::Linear,
        vec![
            ChannelValueTarget {
                fixture_id: "fix-a".to_string(),
                offset: 0,
                value: 200,
            },
            ChannelValueTarget {
                fixture_id: "fix-a".to_string(),
                offset: 1,
                value: 255,
            },
        ],
    ) else {
        panic!("场景构建失败");
    };
    assert!(engine.add_cue(cue1).is_ok());
    let Ok(started_id) = engine.go_next_cue() else {
        panic!("场景触发失败");
    };
    assert_eq!(started_id, "cue-1");
    assert_eq!(engine.active_fade_count(), 2);

    let Ok(done_mid) = engine.advance_clock_us(500_000) else {
        panic!("时钟推进失败");
    };
    assert_eq!(done_mid, 0);
    let Ok(mid_frame) = engine.resolve_universe_frame(0) else {
        panic!("帧解析失败");
    };
    assert_eq!(mid_frame.get(ch1), 100);

    let Ok(done_end) = engine.advance_clock_us(1_000_000) else {
        panic!("时钟推进失败");
    };
    assert_eq!(done_end, 2);
    assert_eq!(engine.active_fade_count(), 0);
    let Ok(end_frame) = engine.resolve_universe_frame(0) else {
        panic!("帧解析失败");
    };
    assert_eq!(end_frame.get(ch1), 200);
    let Ok(ch2) = DmxChannel::new(2) else {
        panic!("通道 2 应有效");
    };
    assert_eq!(end_frame.get(ch2), 255);
}

#[test]
fn merge_modes_grand_master_park_and_blackout() {
    let mut engine = DmxUniverseSyncEngine::new(4, 2_000_000);
    let Ok(u0) = ArtNetAddress::new(0, 0, 0) else {
        panic!("宇宙地址应有效");
    };
    assert!(engine.register_universe(u0, "控台", MergeMode::Htp).is_ok());
    let Ok(ch1) = DmxChannel::new(1) else {
        panic!("通道 1 应有效");
    };
    let Ok(ch2) = DmxChannel::new(2) else {
        panic!("通道 2 应有效");
    };
    let Ok(patch) = FixturePatch::new("wash-1", "染色灯", 0, ch1, sample_rgbw_specs(), None)
    else {
        panic!("灯具配接失败");
    };
    assert!(engine.patch_fixture(patch).is_ok());

    let Ok(mut s1) = DmxUniverseFrame::new_blackout(0, 1, 100) else {
        panic!("源帧 1 失败");
    };
    s1.set(ch1, 120);
    s1.set(ch2, 200);
    assert!(
        engine
            .submit_source_frame("console-a", 10, MergeMode::Htp, s1)
            .is_ok()
    );

    let Ok(mut s2) = DmxUniverseFrame::new_blackout(0, 2, 200) else {
        panic!("源帧 2 失败");
    };
    s2.set(ch1, 200);
    s2.set(ch2, 50);
    assert!(
        engine
            .submit_source_frame("console-b", 20, MergeMode::Htp, s2)
            .is_ok()
    );

    let Ok(htp) = engine.resolve_universe_frame(0) else {
        panic!("HTP 解析失败");
    };
    assert_eq!(htp.get(ch1), 200);
    assert_eq!(htp.get(ch2), 200);

    engine.set_grand_master(128);
    let Ok(dimmed) = engine.resolve_universe_frame(0) else {
        panic!("总控亮度解析失败");
    };
    assert_eq!(dimmed.get(ch1), 100);
    assert_eq!(dimmed.get(ch2), 200);

    let Some(f) = engine.get_fixture_mut("wash-1") else {
        panic!("应找到灯具");
    };
    assert!(f.set_parked(true, Some(vec![77, 88, 99, 11])).is_ok());
    engine.set_blackout(true);
    let Ok(parked_blackout) = engine.resolve_universe_frame(0) else {
        panic!("黑场锁定解析失败");
    };
    assert_eq!(parked_blackout.get(ch1), 77);
    assert_eq!(parked_blackout.get(ch2), 88);

    engine.set_blackout(false);
    let Some(f2) = engine.get_fixture_mut("wash-1") else {
        panic!("应找到灯具");
    };
    assert!(f2.set_parked(false, None).is_ok());
    assert!(f2.set_inverted(1, true).is_ok());
    let Ok(inv) = engine.resolve_universe_frame(0) else {
        panic!("反转通道解析失败");
    };
    assert_eq!(inv.get(ch2), 55);

    let Ok(delta) = engine.export_art_dmx_bytes(0, 0) else {
        panic!("导出字节失败");
    };
    assert_eq!(delta.len(), 530);
    let changes = diff_frames(&htp, &inv);
    assert!(!changes.is_empty());
    assert!(engine.clear_source(0, "console-a").is_ok());
}

#[test]
fn conflict_audit_node_heartbeat_and_snapshot_integrity() {
    let mut engine = DmxUniverseSyncEngine::new(4, 1_000_000);
    let Ok(u0) = ArtNetAddress::new(0, 0, 0) else {
        panic!("宇宙地址应有效");
    };
    assert!(
        engine
            .register_universe(u0, "舞台左", MergeMode::Ltp)
            .is_ok()
    );
    let Ok(ch1) = DmxChannel::new(1) else {
        panic!("通道 1 应有效");
    };
    let Ok(patch) = FixturePatch::new("spot-1", "聚光灯", 0, ch1, sample_rgbw_specs(), None)
    else {
        panic!("灯具配接失败");
    };
    assert!(engine.patch_fixture(patch).is_ok());

    let Ok(overlap_patch) =
        FixturePatch::new("spot-2", "重叠灯", 0, ch1, sample_rgbw_specs(), None)
    else {
        panic!("重叠灯具构造失败");
    };
    assert_eq!(
        engine.patch_fixture(overlap_patch),
        Err(DmxSyncError::ChannelOverlap {
            port_address: 0,
            channel: 1,
        })
    );

    let mut ports = BTreeSet::new();
    ports.insert(0);
    let Ok(node) = ArtNetNode::new("node-1", "节点一", [10, 0, 0, 10], ports, 100, 40) else {
        panic!("节点构建失败");
    };
    assert!(engine.register_node(node).is_ok());
    assert!(engine.record_node_heartbeat("node-1", 100_000, 120).is_ok());

    let Ok(bad_cue) = LightingCue::new(
        "cue-bad",
        10,
        "缺失灯具场景",
        CueTriggerMode::TimecodeLocked,
        0,
        FadeCurve::Linear,
        vec![ChannelValueTarget {
            fixture_id: "missing".to_string(),
            offset: 0,
            value: 255,
        }],
    ) else {
        panic!("场景构建失败");
    };
    assert!(engine.add_cue(bad_cue).is_ok());
    assert!(engine.advance_clock_us(2_000_000).is_ok());

    let report = engine.audit_health();
    assert!(report.conflict_count >= 3);
    assert!(report.health_score_bps < 10000);
    assert!(report.render_summary_zh().contains("健康度="));

    let snap = engine.export_snapshot();
    assert!(DmxUniverseSyncEngine::verify_snapshot(&snap).is_ok());
    let mut tampered = snap;
    tampered.grand_master = 1;
    assert!(matches!(
        DmxUniverseSyncEngine::verify_snapshot(&tampered),
        Err(DmxSyncError::SnapshotChecksumMismatch { .. })
    ));

    engine.cue_stack_mut().set_locked(true);
    assert!(engine.cue_stack().is_locked());
    let Ok(locked_cue) = LightingCue::new(
        "cue-lock",
        99,
        "锁定测试",
        CueTriggerMode::ManualGo,
        0,
        FadeCurve::Linear,
        vec![],
    ) else {
        panic!("锁定测试场景构建失败");
    };
    assert!(matches!(
        engine.add_cue(locked_cue),
        Err(DmxSyncError::StackLocked { .. })
    ));
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errors = vec![
        DmxSyncError::EmptyIdentifier {
            field: "node_id".to_string(),
        },
        DmxSyncError::InvalidArtNetNet { value: 200 },
        DmxSyncError::InvalidDmxChannel { value: 999 },
        DmxSyncError::InvalidArtDmxHeader,
        DmxSyncError::EmptyCueStack,
        DmxSyncError::SnapshotChecksumMismatch {
            expected: 1,
            actual: 2,
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

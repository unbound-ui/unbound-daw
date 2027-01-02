use std::collections::BTreeMap;

use super::{
    BlackoutInterlock, CuePhase, DmxSacnError, DmxUniverseData, FadeCurve, LightingCue,
    LightingShowController, MergePolicy, PacketIngestOutcome, SacnMergeEngine, SacnPacket,
    SourceCid, Timecode, TimecodeCueEngine, default_priority, default_source_timeout_ms,
    dmx_slot_count, is_sequence_in_order, max_priority, max_universe, min_universe,
};

fn cid_with_tag(tag: u8) -> SourceCid {
    let mut bytes = [0u8; 16];
    bytes[0] = 0x5A;
    bytes[15] = tag;
    SourceCid::new(bytes)
}

fn frame_with_channels(pairs: &[(u16, u8)]) -> Result<DmxUniverseData, DmxSacnError> {
    let mut data = DmxUniverseData::zeroed();
    for &(ch, val) in pairs {
        data.set_channel(ch, val)?;
    }
    Ok(data)
}

#[test]
fn test_constants_and_validation_boundaries() -> Result<(), DmxSacnError> {
    assert_eq!(min_universe(), 1);
    assert_eq!(max_universe(), 63_999);
    assert_eq!(dmx_slot_count(), 512);
    assert_eq!(max_priority(), 200);
    assert_eq!(default_priority(), 100);
    assert_eq!(default_source_timeout_ms(), 2_500);

    let zero_u = SacnPacket::new(
        cid_with_tag(1),
        String::from("主控台"),
        0,
        100,
        1,
        1000,
        DmxUniverseData::zeroed(),
    );
    assert!(matches!(
        zero_u,
        Err(DmxSacnError::InvalidUniverse { universe: 0 })
    ));

    let over_u = SacnPacket::new(
        cid_with_tag(1),
        String::from("主控台"),
        64_000,
        100,
        1,
        1000,
        DmxUniverseData::zeroed(),
    );
    assert!(matches!(
        over_u,
        Err(DmxSacnError::InvalidUniverse { universe: 64_000 })
    ));

    let over_p = SacnPacket::new(
        cid_with_tag(1),
        String::from("主控台"),
        1,
        201,
        1,
        1000,
        DmxUniverseData::zeroed(),
    );
    assert!(matches!(
        over_p,
        Err(DmxSacnError::InvalidPriority { priority: 201 })
    ));

    let empty_name = SacnPacket::new(
        cid_with_tag(1),
        String::from("   "),
        1,
        100,
        1,
        1000,
        DmxUniverseData::zeroed(),
    );
    assert_eq!(empty_name, Err(DmxSacnError::EmptySourceName));

    let mut bad_start_code = SacnPacket::new(
        cid_with_tag(1),
        String::from("主控台"),
        63_999,
        200,
        1,
        1000,
        DmxUniverseData::zeroed(),
    )?;
    bad_start_code.start_code = 0xDD;
    assert_eq!(
        bad_start_code.validate(),
        Err(DmxSacnError::UnsupportedStartCode { start_code: 0xDD })
    );

    let mut frame = DmxUniverseData::zeroed();
    assert_eq!(
        frame.set_channel(0, 10),
        Err(DmxSacnError::InvalidChannel { channel: 0 })
    );
    assert_eq!(
        frame.set_channel(513, 10),
        Err(DmxSacnError::InvalidChannel { channel: 513 })
    );
    frame.set_channel(1, 255)?;
    frame.set_channel(512, 128)?;
    assert_eq!(frame.get_channel(1)?, 255);
    assert_eq!(frame.get_channel(512)?, 128);
    assert_eq!(frame.active_channel_count(), 2);
    assert_eq!(cid_with_tag(7).as_bytes()[15], 7);
    Ok(())
}

#[test]
fn test_chinese_error_display_messages() {
    let errors = [
        DmxSacnError::InvalidUniverse { universe: 0 },
        DmxSacnError::InvalidChannel { channel: 513 },
        DmxSacnError::InvalidPriority { priority: 250 },
        DmxSacnError::UnsupportedStartCode { start_code: 0x17 },
        DmxSacnError::EmptySourceName,
        DmxSacnError::InvalidFrameRate { fps: 60 },
        DmxSacnError::InvalidTimecodeComponent {
            field: "帧",
            value: 30,
            max: 29,
        },
        DmxSacnError::EmptyCueId,
        DmxSacnError::DuplicateCueId {
            cue_id: String::from("C1"),
        },
        DmxSacnError::CueNotFound {
            cue_id: String::from("C9"),
        },
        DmxSacnError::EmptyCueTargets {
            cue_id: String::from("C2"),
        },
        DmxSacnError::BlackoutInterlockLocked,
        DmxSacnError::InvalidInterlockKey,
        DmxSacnError::InterlockKeyMismatch,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

#[test]
fn test_sequence_out_of_order_window_and_wraparound() -> Result<(), DmxSacnError> {
    assert!(is_sequence_in_order(10, 11));
    assert!(!is_sequence_in_order(10, 10));
    assert!(!is_sequence_in_order(10, 9));
    assert!(!is_sequence_in_order(20, 1));
    assert!(is_sequence_in_order(20, 0));
    assert!(is_sequence_in_order(255, 0));
    assert!(is_sequence_in_order(254, 1));
    assert!(!is_sequence_in_order(1, 255));

    let mut engine = SacnMergeEngine::new(MergePolicy::Htp);
    let cid = cid_with_tag(1);
    let p1 = SacnPacket::new(
        cid,
        String::from("控台A"),
        1,
        100,
        50,
        1000,
        frame_with_channels(&[(1, 120)])?,
    )?;
    assert_eq!(engine.ingest_packet(p1)?, PacketIngestOutcome::Accepted);

    let p_old = SacnPacket::new(
        cid,
        String::from("控台A"),
        1,
        100,
        45,
        1010,
        frame_with_channels(&[(1, 255)])?,
    )?;
    assert_eq!(
        engine.ingest_packet(p_old)?,
        PacketIngestOutcome::DroppedOutOfOrder
    );
    assert_eq!(engine.dropped_out_of_order_count(), 1);
    assert_eq!(engine.merge_universe(1)?.output.get_channel(1)?, 120);

    let p_jump = SacnPacket::new(
        cid,
        String::from("控台A"),
        1,
        100,
        30,
        1020,
        frame_with_channels(&[(1, 200)])?,
    )?;
    assert_eq!(engine.ingest_packet(p_jump)?, PacketIngestOutcome::Accepted);
    assert_eq!(engine.merge_universe(1)?.output.get_channel(1)?, 200);
    Ok(())
}

#[test]
fn test_priority_arbitration_and_htp_ltp_per_channel_merge() -> Result<(), DmxSacnError> {
    let mut engine = SacnMergeEngine::new(MergePolicy::Htp);
    engine.set_universe_policy(2, MergePolicy::Htp)?;
    engine.set_channel_policy(2, 2, MergePolicy::Ltp)?;

    let cid_a = cid_with_tag(1);
    let cid_b = cid_with_tag(2);
    let cid_low = cid_with_tag(3);

    engine.ingest_packet(SacnPacket::new(
        cid_a,
        String::from("主控台A"),
        2,
        150,
        1,
        1000,
        frame_with_channels(&[(1, 210), (2, 180)])?,
    )?)?;

    engine.ingest_packet(SacnPacket::new(
        cid_b,
        String::from("副控台B"),
        2,
        150,
        1,
        1050,
        frame_with_channels(&[(1, 90), (2, 40)])?,
    )?)?;

    engine.ingest_packet(SacnPacket::new(
        cid_low,
        String::from("低优先级源"),
        2,
        100,
        1,
        1100,
        frame_with_channels(&[(1, 255), (2, 255)])?,
    )?)?;

    let merged = engine.merge_universe(2)?;
    assert_eq!(merged.winning_priority, Some(150));
    assert_eq!(merged.active_source_count, 3);
    assert_eq!(merged.participating_source_count, 2);
    assert_eq!(merged.output.get_channel(1)?, 210);
    assert_eq!(merged.output.get_channel(2)?, 40);

    let all = engine.merge_all_universes();
    assert_eq!(all.len(), 1);
    assert!(engine.active_universes().contains(&2));
    Ok(())
}

#[test]
fn test_preview_filter_termination_and_timeout_pruning() -> Result<(), DmxSacnError> {
    let mut engine = SacnMergeEngine::new(MergePolicy::Htp);
    engine.set_source_timeout_ms(2_500);

    let cid = cid_with_tag(9);
    let mut preview_pkt = SacnPacket::new(
        cid,
        String::from("预览源"),
        3,
        100,
        1,
        1000,
        frame_with_channels(&[(5, 250)])?,
    )?;
    preview_pkt.preview_data = true;
    assert_eq!(
        engine.ingest_packet(preview_pkt.clone())?,
        PacketIngestOutcome::IgnoredPreview
    );
    assert_eq!(engine.merge_universe(3)?.active_source_count, 0);

    engine.set_ignore_preview_data(false);
    assert_eq!(
        engine.ingest_packet(preview_pkt)?,
        PacketIngestOutcome::Accepted
    );
    assert_eq!(engine.merge_universe(3)?.output.get_channel(5)?, 250);

    assert_eq!(engine.prune_expired_sources(3_500), 0);
    assert_eq!(engine.prune_expired_sources(3_501), 1);
    assert_eq!(engine.merge_universe(3)?.active_source_count, 0);

    engine.ingest_packet(SacnPacket::new(
        cid,
        String::from("正常源"),
        3,
        100,
        2,
        4_000,
        frame_with_channels(&[(5, 190)])?,
    )?)?;
    let mut term_pkt = SacnPacket::new(
        cid,
        String::from("正常源"),
        3,
        100,
        3,
        4_100,
        DmxUniverseData::zeroed(),
    )?;
    term_pkt.stream_terminated = true;
    assert_eq!(
        engine.ingest_packet(term_pkt)?,
        PacketIngestOutcome::StreamTerminated
    );
    assert_eq!(engine.merge_universe(3)?.active_source_count, 0);
    Ok(())
}

#[test]
fn test_timecode_and_fade_curves_linear_vs_s_curve() -> Result<(), DmxSacnError> {
    let tc = Timecode::new(0, 1, 2, 15, 30)?;
    assert_eq!(tc.to_total_frames(), 1875);
    assert_eq!(tc.to_millis(), 62_500);

    assert_eq!(
        Timecode::new(0, 0, 0, 0, 60),
        Err(DmxSacnError::InvalidFrameRate { fps: 60 })
    );
    assert!(matches!(
        Timecode::new(24, 0, 0, 0, 25),
        Err(DmxSacnError::InvalidTimecodeComponent {
            field: "小时", ..
        })
    ));
    assert!(matches!(
        Timecode::new(0, 0, 0, 25, 25),
        Err(DmxSacnError::InvalidTimecodeComponent { field: "帧", .. })
    ));

    assert_eq!(FadeCurve::Linear.interpolate_u8(0, 200, 0.25), 50);
    assert_eq!(FadeCurve::Linear.interpolate_u8(0, 200, 0.5), 100);
    assert_eq!(FadeCurve::SCurve.interpolate_u8(0, 200, 0.0), 0);
    assert_eq!(FadeCurve::SCurve.interpolate_u8(0, 200, 0.25), 31);
    assert_eq!(FadeCurve::SCurve.interpolate_u8(0, 200, 0.5), 100);
    assert_eq!(FadeCurve::SCurve.interpolate_u8(0, 200, 0.75), 169);
    assert_eq!(FadeCurve::SCurve.interpolate_u8(0, 200, 1.0), 200);
    Ok(())
}

#[test]
fn test_timecode_cue_lifecycle_and_htp_ltp_composition() -> Result<(), DmxSacnError> {
    let mut engine = TimecodeCueEngine::new();
    let mut targets_1 = BTreeMap::new();
    let mut ch_map_1 = BTreeMap::new();
    ch_map_1.insert(1, 200);
    targets_1.insert(1, ch_map_1);

    let cue_1 = LightingCue::new(
        String::from("CUE-01"),
        1_000,
        1_000,
        Some(1_000),
        1_000,
        FadeCurve::Linear,
        100,
        MergePolicy::Htp,
        targets_1,
    )?;
    engine.add_cue(cue_1.clone())?;
    assert_eq!(engine.cue_count(), 1);
    assert_eq!(
        engine.add_cue(cue_1),
        Err(DmxSacnError::DuplicateCueId {
            cue_id: String::from("CUE-01")
        })
    );

    let s_idle = engine.evaluate_at_ms(500);
    assert_eq!(s_idle.cue_phases.get("CUE-01"), Some(&CuePhase::Idle));
    assert!(!s_idle.universe_frames.contains_key(&1));

    let s_in = engine.evaluate_at_ms(1_500);
    assert_eq!(s_in.cue_phases.get("CUE-01"), Some(&CuePhase::FadingIn));
    if let Some(frame) = s_in.universe_frames.get(&1) {
        assert_eq!(frame.get_channel(1)?, 100);
    } else {
        return Err(DmxSacnError::CueNotFound {
            cue_id: String::from("CUE-01"),
        });
    }

    let s_hold = engine.evaluate_at_ms(2_500);
    assert_eq!(s_hold.cue_phases.get("CUE-01"), Some(&CuePhase::Holding));
    if let Some(frame) = s_hold.universe_frames.get(&1) {
        assert_eq!(frame.get_channel(1)?, 200);
    } else {
        return Err(DmxSacnError::CueNotFound {
            cue_id: String::from("CUE-01"),
        });
    }

    let s_out = engine.evaluate_at_ms(3_500);
    assert_eq!(s_out.cue_phases.get("CUE-01"), Some(&CuePhase::FadingOut));
    if let Some(frame) = s_out.universe_frames.get(&1) {
        assert_eq!(frame.get_channel(1)?, 100);
    } else {
        return Err(DmxSacnError::CueNotFound {
            cue_id: String::from("CUE-01"),
        });
    }

    let tc_done = Timecode::new(0, 0, 4, 0, 25)?;
    let s_done = engine.evaluate_at_timecode(tc_done);
    assert_eq!(s_done.cue_phases.get("CUE-01"), Some(&CuePhase::Completed));
    assert!(!s_done.universe_frames.contains_key(&1));

    let removed = engine.remove_cue("CUE-01")?;
    assert_eq!(removed.cue_id, "CUE-01");
    assert_eq!(engine.cue_count(), 0);
    assert_eq!(
        engine.remove_cue("CUE-01"),
        Err(DmxSacnError::CueNotFound {
            cue_id: String::from("CUE-01")
        })
    );
    Ok(())
}

#[test]
fn test_blackout_interlock_and_show_controller_end_to_end() -> Result<(), DmxSacnError> {
    let mut controller = LightingShowController::new(MergePolicy::Htp);
    controller.sacn_mut().ingest_packet(SacnPacket::new(
        cid_with_tag(10),
        String::from("舞台主控"),
        1,
        100,
        1,
        2_000,
        frame_with_channels(&[(1, 150), (10, 220)])?,
    )?)?;

    let mut targets = BTreeMap::new();
    let mut ch_map = BTreeMap::new();
    ch_map.insert(1, 240);
    ch_map.insert(2, 180);
    targets.insert(1, ch_map);

    let cue = LightingCue::new(
        String::from("OPENING"),
        1_000,
        1_000,
        None,
        500,
        FadeCurve::SCurve,
        100,
        MergePolicy::Htp,
        targets,
    )?;
    controller.cues_mut().add_cue(cue)?;

    let live = controller.render_universe_at_ms(1, 2_000)?;
    assert_eq!(live.get_channel(1)?, 240);
    assert_eq!(live.get_channel(2)?, 180);
    assert_eq!(live.get_channel(10)?, 220);

    controller.blackout_mut().set_grand_master(128);
    assert_eq!(controller.blackout().grand_master(), 128);
    let dimmed = controller.render_universe_at_ms(1, 2_000)?;
    assert_eq!(dimmed.get_channel(1)?, 120);

    controller.blackout_mut().set_grand_master(255);
    controller.blackout_mut().add_exempt_channel(1, 10)?;
    controller
        .blackout_mut()
        .engage(Some(String::from("换景安全黑场")));
    assert!(controller.blackout().is_engaged());
    assert_eq!(controller.blackout().reason(), Some("换景安全黑场"));

    let blacked_out = controller.render_universe_at_ms(1, 2_000)?;
    assert_eq!(blacked_out.get_channel(1)?, 0);
    assert_eq!(blacked_out.get_channel(2)?, 0);
    assert_eq!(blacked_out.get_channel(10)?, 220);

    assert_eq!(
        controller.blackout_mut().lock(String::from("   ")),
        Err(DmxSacnError::InvalidInterlockKey)
    );
    controller
        .blackout_mut()
        .lock(String::from("STAGE-KEY-62"))?;
    assert!(controller.blackout().is_locked());
    assert_eq!(
        controller.blackout_mut().release(),
        Err(DmxSacnError::BlackoutInterlockLocked)
    );
    assert_eq!(
        controller.blackout_mut().unlock("WRONG-KEY"),
        Err(DmxSacnError::InterlockKeyMismatch)
    );

    controller.blackout_mut().unlock("STAGE-KEY-62")?;
    assert!(!controller.blackout().is_locked());
    controller.blackout_mut().release()?;
    assert!(!controller.blackout().is_engaged());

    controller.blackout_mut().remove_exempt_channel(1, 10)?;
    let restored = controller.render_universe_at_ms(1, 2_000)?;
    assert_eq!(restored.get_channel(1)?, 240);
    assert_eq!(restored.get_channel(2)?, 180);
    assert_eq!(restored.get_channel(10)?, 220);

    let _ = controller.sacn().active_universes();
    assert_eq!(controller.cues().cue_count(), 1);
    let mut standalone_bo = BlackoutInterlock::default();
    standalone_bo.unlock("NOOP")?;
    Ok(())
}

#[test]
fn test_cue_validation_and_multi_cue_ltp_controller() -> Result<(), DmxSacnError> {
    assert_eq!(
        LightingCue::new(
            String::from("  "),
            0,
            100,
            None,
            100,
            FadeCurve::Linear,
            100,
            MergePolicy::Htp,
            BTreeMap::new(),
        ),
        Err(DmxSacnError::EmptyCueId)
    );
    assert_eq!(
        LightingCue::new(
            String::from("EMPTY"),
            0,
            100,
            None,
            100,
            FadeCurve::Linear,
            100,
            MergePolicy::Htp,
            BTreeMap::new(),
        ),
        Err(DmxSacnError::EmptyCueTargets {
            cue_id: String::from("EMPTY"),
        })
    );
    assert!(matches!(
        Timecode::new(0, 60, 0, 0, 24),
        Err(DmxSacnError::InvalidTimecodeComponent {
            field: "分钟", ..
        })
    ));
    assert!(matches!(
        Timecode::new(0, 0, 60, 0, 24),
        Err(DmxSacnError::InvalidTimecodeComponent { field: "秒", .. })
    ));

    let mut controller = LightingShowController::new(MergePolicy::Ltp);
    controller.sacn_mut().ingest_packet(SacnPacket::new(
        cid_with_tag(21),
        String::from("外部控台"),
        4,
        100,
        1,
        1_000,
        frame_with_channels(&[(1, 230), (2, 175)])?,
    )?)?;

    let mut t1 = BTreeMap::new();
    let mut c1 = BTreeMap::new();
    c1.insert(1, 180);
    t1.insert(4, c1);
    controller.cues_mut().add_cue(LightingCue::new(
        String::from("LTP-EARLY"),
        500,
        0,
        None,
        0,
        FadeCurve::Linear,
        120,
        MergePolicy::Ltp,
        t1,
    )?)?;

    let mut t2 = BTreeMap::new();
    let mut c2 = BTreeMap::new();
    c2.insert(1, 95);
    t2.insert(4, c2);
    controller.cues_mut().add_cue(LightingCue::new(
        String::from("LTP-LATE"),
        900,
        0,
        None,
        0,
        FadeCurve::Linear,
        120,
        MergePolicy::Ltp,
        t2,
    )?)?;

    let rendered = controller.render_universe_at_ms(4, 1_000)?;
    assert_eq!(rendered.get_channel(1)?, 95);
    assert_eq!(rendered.get_channel(2)?, 175);
    Ok(())
}

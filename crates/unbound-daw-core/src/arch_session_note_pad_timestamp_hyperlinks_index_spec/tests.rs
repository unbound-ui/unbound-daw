use super::*;
use std::collections::BTreeSet;

fn tags(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

#[test]
fn parse_timecodes_bbt_and_entity_refs_in_chinese_prose() {
    let clock = TimelineClock::standard_default();
    let body = "副歌入口 01:23.450 需要检查 #track:vox_lead 的齿音，区间 01:25-01:30 参考 @marker:chorus_1 与 @5.2.480 以及 #region:take_03。";
    let parsed = parse_note_hyperlinks(body, &clock);
    assert!(parsed.diagnostics.is_empty());
    assert_eq!(parsed.links.len(), 6);

    assert_eq!(parsed.links[0].raw_text, "01:23.450");
    assert_eq!(
        &body[parsed.links[0].span.start..parsed.links[0].span.end],
        "01:23.450"
    );
    assert_eq!(parsed.links[0].target.primary_micros(), Some(83_450_000));

    assert_eq!(parsed.links[1].raw_text, "#track:vox_lead");
    assert_eq!(parsed.links[2].raw_text, "01:25-01:30");
    assert_eq!(parsed.links[2].target.primary_micros(), Some(85_000_000));
    assert_eq!(parsed.links[2].target.end_micros(), Some(90_000_000));

    assert_eq!(parsed.links[3].raw_text, "@marker:chorus_1");
    assert_eq!(parsed.links[4].raw_text, "@5.2.480");
    assert_eq!(parsed.links[5].raw_text, "#region:take_03");
}

#[test]
fn smpte_drop_frame_validation_and_diagnostics() -> Result<(), NotePadError> {
    let clock = TimelineClock::new(960, 48_000, FrameRate::Fps2997Drop, 120_000, 4, 4)?;
    let body = "合法丢帧 00:01:00:02 与整十分 00:10:00:00，非法丢帧 00:01:00:01，越界帧 00:00:05:30，倒置区间 02:00-01:00";
    let parsed = parse_note_hyperlinks(body, &clock);
    assert_eq!(parsed.links.len(), 2);
    assert_eq!(parsed.diagnostics.len(), 3);
    assert!(parsed.diagnostics[0].message.contains("丢帧"));
    assert!(parsed.diagnostics[1].message.contains("帧号超出"));
    assert!(parsed.diagnostics[2].message.contains("终点早于起点"));
    Ok(())
}

#[test]
fn piecewise_tempo_and_time_signature_conversion_roundtrip() -> Result<(), NotePadError> {
    let mut clock = TimelineClock::new(960, 48_000, FrameRate::Fps30, 120_000, 4, 4)?;
    clock.add_tempo_change(TempoSegment {
        start_bar: 5,
        bpm_milli: 90_000,
        numerator: 3,
        denominator: 4,
    })?;

    let bbt_bar5 = BarBeatTick {
        bar: 5,
        beat: 1,
        tick: 0,
        has_tick_field: false,
        has_at_prefix: true,
    };
    let ticks_bar5 = clock.bbt_to_ticks(bbt_bar5)?;
    assert_eq!(ticks_bar5, 4 * 4 * 960);
    assert_eq!(clock.ticks_to_micros(ticks_bar5), 8_000_000);

    let bbt_bar6_b2 = BarBeatTick {
        bar: 6,
        beat: 2,
        tick: 480,
        has_tick_field: true,
        has_at_prefix: true,
    };
    let ticks_b6 = clock.bbt_to_ticks(bbt_bar6_b2)?;
    assert_eq!(ticks_b6, 15_360 + 3 * 960 + 960 + 480);
    let roundtrip_bbt = clock.ticks_to_bbt(ticks_b6, true, true);
    assert_eq!(roundtrip_bbt, bbt_bar6_b2);

    let us = clock.ticks_to_micros(ticks_b6);
    assert_eq!(clock.micros_to_ticks(us), ticks_b6);
    assert_eq!(clock.micros_to_samples(1_000_000), 48_000);

    let invalid_beat = BarBeatTick {
        bar: 5,
        beat: 4,
        tick: 0,
        has_tick_field: false,
        has_at_prefix: true,
    };
    let err = clock.bbt_to_ticks(invalid_beat);
    assert!(matches!(
        err,
        Err(NotePadError::InvalidBeatNumber {
            bar: 5,
            beat: 4,
            max_beats: 3
        })
    ));
    Ok(())
}

#[test]
fn ripple_insert_and_delete_updates_body_and_search_time_index() -> Result<(), NotePadError> {
    let mut pad = SessionNotePad::new(TimelineClock::standard_default());
    pad.add_note(
        1,
        "主唱修订",
        "起始 00:10 检查呼吸，高潮 01:00.500 与区间 01:10-01:20 需要压缩。",
        tags(&["mix", "vocal"]),
        AnchorBinding::GlobalTimeline,
    )?;

    let insert_report = pad.apply_ripple_edit(&RippleEditOp::InsertTime {
        at_micros: 30_000_000,
        delta_micros: 15_000_000,
        scope: RippleScope::AllTracks,
    })?;
    assert_eq!(insert_report.shifted_anchors, 2);
    assert_eq!(insert_report.orphaned_anchors, 0);
    assert!(insert_report.affected_notes.contains(&1));

    let note_after_insert = match pad.note(1) {
        Some(n) => n,
        None => return Err(NotePadError::NoteNotFound(1)),
    };
    assert_eq!(
        note_after_insert.body,
        "起始 00:10 检查呼吸，高潮 01:15.500 与区间 01:25-01:35 需要压缩。"
    );
    assert_eq!(note_after_insert.revision, 2);

    let old_range_hits = pad.index().notes_in_time_range(59_000_000, 61_000_000);
    assert!(old_range_hits.is_empty());
    let new_range_hits = pad.index().notes_in_time_range(75_000_000, 76_000_000);
    assert!(new_range_hits.contains(&1));

    let del_report = pad.apply_ripple_edit(&RippleEditOp::DeleteRange {
        start_micros: 70_000_000,
        end_micros: 80_000_000,
        scope: RippleScope::AllTracks,
        policy: DeletedRangePolicy::MarkOrphaned,
    })?;
    assert_eq!(del_report.orphaned_anchors, 1);
    assert_eq!(del_report.shifted_anchors, 1);

    let note_after_del = match pad.note(1) {
        Some(n) => n,
        None => return Err(NotePadError::NoteNotFound(1)),
    };
    assert_eq!(
        note_after_del.links[1].target.status(),
        AnchorStatus::OrphanedByRipple
    );
    assert_eq!(note_after_del.links[2].raw_text, "01:15-01:25");
    Ok(())
}

#[test]
fn ripple_selected_tracks_and_move_range_and_musical_ticks() -> Result<(), NotePadError> {
    let mut pad = SessionNotePad::new(TimelineClock::standard_default());
    pad.add_note(
        10,
        "鼓组编排",
        "加花在 @3.1.000 到 @4.1.000 区间 @3.1.000-4.1.000",
        tags(&["drums"]),
        AnchorBinding::TrackScoped("drums_main".to_string()),
    )?;
    pad.add_note(
        20,
        "贝斯备忘",
        "切分点 00:20 移位测试",
        tags(&["bass"]),
        AnchorBinding::TrackScoped("bass_di".to_string()),
    )?;

    let mut only_drums = BTreeSet::new();
    only_drums.insert("drums_main".to_string());
    let rep_ticks = pad.apply_ripple_edit(&RippleEditOp::InsertMusicalTicks {
        at_tick: 4 * 960,
        delta_ticks: 4 * 960,
        scope: RippleScope::SelectedTracks(only_drums),
    })?;
    assert!(rep_ticks.affected_notes.contains(&10));
    assert!(!rep_ticks.affected_notes.contains(&20));

    let drum_note = match pad.note(10) {
        Some(n) => n,
        None => return Err(NotePadError::NoteNotFound(10)),
    };
    assert!(drum_note.body.contains("@4.1.000"));
    assert!(drum_note.body.contains("@5.1.000"));
    assert!(drum_note.body.contains("@4.1.000-5.1.000"));

    let move_rep = pad.apply_ripple_edit(&RippleEditOp::MoveRange {
        src_start_micros: 15_000_000,
        src_end_micros: 25_000_000,
        dst_start_micros: 45_000_000,
        scope: RippleScope::AllTracks,
    })?;
    assert!(move_rep.affected_notes.contains(&20));
    let bass_note = match pad.note(20) {
        Some(n) => n,
        None => return Err(NotePadError::NoteNotFound(20)),
    };
    assert_eq!(bass_note.body, "切分点 00:50 移位测试");
    Ok(())
}

#[test]
fn ripple_delete_clamp_policy_clamps_to_cut_point() -> Result<(), NotePadError> {
    let mut pad = SessionNotePad::new(TimelineClock::standard_default());
    pad.add_note(
        3,
        "截断夹紧",
        "节点 00:15 位于待删区间内",
        tags(&["edit"]),
        AnchorBinding::GlobalTimeline,
    )?;

    let rep = pad.apply_ripple_edit(&RippleEditOp::DeleteRange {
        start_micros: 10_000_000,
        end_micros: 20_000_000,
        scope: RippleScope::AllTracks,
        policy: DeletedRangePolicy::ClampToCutPoint,
    })?;
    assert_eq!(rep.clamped_anchors, 1);
    let note = match pad.note(3) {
        Some(n) => n,
        None => return Err(NotePadError::NoteNotFound(3)),
    };
    assert_eq!(note.body, "节点 00:10 位于待删区间内");
    assert_eq!(note.links[0].target.status(), AnchorStatus::ClampedAtCut);
    Ok(())
}

#[test]
fn dangling_reference_detection_auto_relink_and_marker_sync() -> Result<(), NotePadError> {
    let mut pad = SessionNotePad::new(TimelineClock::standard_default());
    pad.add_note(
        101,
        "主唱轨注释",
        "检查 #track:vox_old 在 #marker:intro_old 和 #region:clip_gone 的 05:00 位置",
        tags(&["audit"]),
        AnchorBinding::TrackScoped("vox_old".to_string()),
    )?;
    pad.add_note(
        102,
        "副歌标记锚定",
        "进入副歌后提升混响",
        tags(&["marker"]),
        AnchorBinding::MarkerBound {
            marker_id: "chorus_a".to_string(),
            recorded_micros: 40_000_000,
        },
    )?;

    let mut topo = SessionTopology::new(180_000_000);
    topo.register_track("vox_new", "主唱新轨");
    topo.register_marker("intro_new", "前奏新标记", 5_000_000);
    topo.register_marker("chorus_a", "副歌 A", 48_000_000);
    topo.record_rename(EntityRefKind::Track, "vox_old", "vox_new");
    topo.record_rename(EntityRefKind::Marker, "intro_old", "intro_new");

    let report_before = pad.detect_dangling_references(&topo);
    assert!(!report_before.is_clean());
    assert_eq!(report_before.affected_notes.len(), 2);
    assert_eq!(report_before.issues.len(), 6);
    assert!(report_before.issues.iter().any(|i| matches!(
        &i.kind,
        DanglingIssueKind::MissingTrack { track_id } if track_id == "vox_old"
    )));
    assert!(report_before.issues.iter().any(|i| matches!(
        &i.kind,
        DanglingIssueKind::OutOfBoundsTimestamp {
            anchor_micros: 300_000_000,
            session_duration_micros: 180_000_000
        }
    )));
    assert!(report_before.issues.iter().any(|i| matches!(
        &i.kind,
        DanglingIssueKind::MarkerPositionDrift {
            marker_id,
            recorded_micros: 40_000_000,
            current_marker_micros: 48_000_000
        } if marker_id == "chorus_a"
    )));

    let relink = pad.auto_relink_renamed(&topo);
    assert_eq!(relink.relinked_bindings, 1);
    assert_eq!(relink.relinked_references, 2);
    assert!(relink.affected_notes.contains(&101));

    let synced = pad.sync_marker_bindings(&topo);
    assert_eq!(synced, 1);

    let note101 = match pad.note(101) {
        Some(n) => n,
        None => return Err(NotePadError::NoteNotFound(101)),
    };
    assert!(note101.body.contains("#track:vox_new"));
    assert!(note101.body.contains("#marker:intro_new"));

    let mut q_new = SearchQuery::empty_filter();
    q_new.track_filter = Some("vox_new".to_string());
    let hits_new = pad.search(&q_new)?;
    assert_eq!(hits_new.len(), 1);
    assert_eq!(hits_new[0].note_id, 101);

    let mut q_old = SearchQuery::empty_filter();
    q_old.track_filter = Some("vox_old".to_string());
    assert!(pad.search(&q_old)?.is_empty());

    let report_after = pad.detect_dangling_references(&topo);
    assert_eq!(report_after.issues.len(), 2);
    Ok(())
}

#[test]
fn inverted_index_cjk_english_hybrid_search_and_incremental_cleanup() -> Result<(), NotePadError> {
    let mut pad = SessionNotePad::new(TimelineClock::standard_default());
    pad.add_note(
        1,
        "主唱齿音处理",
        "在 00:45 处对 #track:vox_lead 使用 DeEsser 压制齿音。",
        tags(&["Mix", "Vocal"]),
        AnchorBinding::GlobalTimeline,
    )?;
    pad.add_note(
        2,
        "吉他混响设置",
        "在 01:30 处对 #track:gtr_l 添加板式混响，注意避免掩蔽主唱。",
        tags(&["Mix", "Guitar"]),
        AnchorBinding::GlobalTimeline,
    )?;
    pad.add_note(
        3,
        "母带响度备忘",
        "在 02:15 检查 LUFS 目标值与齿音瞬态。",
        tags(&["Master"]),
        AnchorBinding::GlobalTimeline,
    )?;

    let hits_sibilance = pad.search(&SearchQuery::text_all("齿音"))?;
    assert_eq!(hits_sibilance.len(), 2);
    assert_eq!(hits_sibilance[0].note_id, 1);
    assert_eq!(hits_sibilance[1].note_id, 3);
    assert!(hits_sibilance[0].score_millis > hits_sibilance[1].score_millis);

    let mut hybrid = SearchQuery::text_all("deesser 主唱");
    hybrid.track_filter = Some("vox_lead".to_string());
    hybrid.tag_filter = Some("vocal".to_string());
    hybrid.time_range_micros = Some((40_000_000, 50_000_000));
    let hybrid_hits = pad.search(&hybrid)?;
    assert_eq!(hybrid_hits.len(), 1);
    assert_eq!(hybrid_hits[0].note_id, 1);

    let mut any_q = SearchQuery::text_all("板式混响 LUFS");
    any_q.match_mode = MatchMode::AnyTerm;
    let any_hits = pad.search(&any_q)?;
    assert_eq!(any_hits.len(), 2);

    pad.update_note_body(1, "在 00:45 处对 #track:vox_lead 仅做低切滤波。")?;
    let stale_hits = pad.search(&SearchQuery::text_all("deesser"))?;
    assert!(stale_hits.is_empty());

    pad.remove_note(3)?;
    assert_eq!(pad.note_count(), 2);
    assert_eq!(pad.index().document_count(), 2);
    assert!(pad.search(&SearchQuery::text_all("LUFS"))?.is_empty());
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese_and_validated() {
    let mut pad = SessionNotePad::new(TimelineClock::standard_default());
    let e_empty = pad.add_note(1, "   ", "正文", tags(&[]), AnchorBinding::GlobalTimeline);
    assert!(matches!(e_empty, Err(NotePadError::EmptyNoteTitle)));
    if let Err(err) = e_empty {
        assert!(err.to_string().contains("标题不能为空"));
    }

    let mut q = SearchQuery::empty_filter();
    q.limit = 0;
    let e_limit = pad.search(&q);
    assert!(matches!(e_limit, Err(NotePadError::QueryLimitZero)));
    if let Err(err) = e_limit {
        assert!(err.to_string().contains("上限必须大于零"));
    }

    let e_ripple = pad.apply_ripple_edit(&RippleEditOp::InsertTime {
        at_micros: 0,
        delta_micros: 0,
        scope: RippleScope::AllTracks,
    });
    assert!(matches!(
        e_ripple,
        Err(NotePadError::InvalidRippleOperation(_))
    ));
    if let Err(err) = e_ripple {
        assert!(err.to_string().contains("波纹编辑参数无效"));
    }
}

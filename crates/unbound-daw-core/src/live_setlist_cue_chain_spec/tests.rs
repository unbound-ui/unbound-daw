use super::*;

fn sample_setlist() -> SetlistSpec {
    SetlistSpec {
        setlist_id: "tour_2026_sh".to_string(),
        title: "上海巡演主曲目单".to_string(),
        lock_policy: LockPolicy::default(),
        auto_page: AutoPageConfig::default(),
        songs: vec![
            SetlistSongSpec {
                song_id: "song_01".to_string(),
                title: "序曲".to_string(),
                bpm_x100: 12_000,
                duration_ms: 180_000,
                total_pages: 4,
                default_transition: TransitionPolicy::Crossfade { duration_ms: 2_000 },
                cues: vec![
                    SongCueNode {
                        cue_id: "s1_intro".to_string(),
                        label: "前奏".to_string(),
                        bar: 1,
                        offset_ms: 0,
                        page_index: 0,
                        trigger: CueTriggerKind::Manual,
                        transition: TransitionPolicy::EndOfBar,
                        next_cue_id: Some("s1_verse".to_string()),
                        preload_lead_ms: 3_000,
                        auto_page_enabled: true,
                    },
                    SongCueNode {
                        cue_id: "s1_verse".to_string(),
                        label: "主歌".to_string(),
                        bar: 9,
                        offset_ms: 16_000,
                        page_index: 1,
                        trigger: CueTriggerKind::FollowNext,
                        transition: TransitionPolicy::Crossfade { duration_ms: 1_500 },
                        next_cue_id: Some("s1_chorus".to_string()),
                        preload_lead_ms: 2_000,
                        auto_page_enabled: true,
                    },
                    SongCueNode {
                        cue_id: "s1_chorus".to_string(),
                        label: "副歌".to_string(),
                        bar: 17,
                        offset_ms: 32_000,
                        page_index: 2,
                        trigger: CueTriggerKind::BarQuantized,
                        transition: TransitionPolicy::EndOfSection,
                        next_cue_id: Some("s2_open".to_string()),
                        preload_lead_ms: 4_000,
                        auto_page_enabled: true,
                    },
                ],
            },
            SetlistSongSpec {
                song_id: "song_02".to_string(),
                title: "夜行".to_string(),
                bpm_x100: 12_800,
                duration_ms: 210_000,
                total_pages: 3,
                default_transition: TransitionPolicy::Immediate,
                cues: vec![SongCueNode {
                    cue_id: "s2_open".to_string(),
                    label: "开场鼓点".to_string(),
                    bar: 1,
                    offset_ms: 0,
                    page_index: 0,
                    trigger: CueTriggerKind::FollowNext,
                    transition: TransitionPolicy::Immediate,
                    next_cue_id: None,
                    preload_lead_ms: 1_000,
                    auto_page_enabled: true,
                }],
            },
        ],
    }
}

#[test]
fn validate_sample_setlist_reports_expected_counts() {
    let spec = sample_setlist();
    let report = validate_setlist(&spec).expect("示例曲目单校验应通过");
    assert_eq!(report.song_count, 2);
    assert_eq!(report.cue_count, 4);
    assert_eq!(report.edge_count, 3);
    assert_eq!(report.auto_follow_count, 2);
    assert_eq!(report.max_chain_depth, 4);
}

#[test]
fn validate_rejects_empty_setlist_and_invalid_bpm() {
    let mut spec = sample_setlist();
    spec.songs.clear();
    let err = validate_setlist(&spec).expect_err("空曲目单应被拒绝");
    assert_eq!(err, CueChainSpecError::EmptySetlist);
    assert!(err.to_string().contains("曲目单"));

    let mut bad_bpm = sample_setlist();
    bad_bpm.songs[0].bpm_x100 = 500;
    let err = validate_setlist(&bad_bpm).expect_err("过低速度应被拒绝");
    assert_eq!(err, CueChainSpecError::InvalidBpm { bpm_x100: 500 });
}

#[test]
fn validate_detects_cue_cycle_and_unknown_target() {
    let mut cyclic = sample_setlist();
    cyclic.songs[1].cues[0].next_cue_id = Some("s1_intro".to_string());
    let err = validate_setlist(&cyclic).expect_err("环路应被检测");
    assert!(matches!(err, CueChainSpecError::CycleDetected { .. }));

    let mut dangling = sample_setlist();
    dangling.songs[1].cues[0].next_cue_id = Some("missing_cue".to_string());
    let err = validate_setlist(&dangling).expect_err("未知目标提示点应被拒绝");
    assert_eq!(
        err,
        CueChainSpecError::UnknownCue {
            id: "missing_cue".to_string()
        }
    );
}

#[test]
fn resolve_chain_follows_cross_song_links() {
    let spec = sample_setlist();
    let edges = resolve_cue_chain(&spec, "s1_intro").expect("应成功解析完整串联链");
    assert_eq!(edges.len(), 3);
    assert_eq!(edges[0].from_cue_id, "s1_intro");
    assert_eq!(edges[0].to_cue_id, "s1_verse");
    assert_eq!(edges[1].crossfade_ms, 1_500);
    assert_eq!(edges[2].to_cue_id, "s2_open");
}

#[test]
fn stage_lock_blocks_actions_until_hold_completes() {
    let policy = LockPolicy::default();
    let mut state = SetlistRuntimeState::default();
    engage_stage_lock(&mut state, 1_000);

    let err =
        evaluate_guard(&state, &policy, GuardAction::NextCue, 300).expect_err("锁定时短按应被拒绝");
    assert!(matches!(
        err,
        CueChainSpecError::LockedActionRejected { .. }
    ));
    assert!(err.to_string().contains("防误触锁"));

    let panic_ok = evaluate_guard(&state, &policy, GuardAction::ResetPanic, 0)
        .expect("锁定时仍应允许紧急静音复位");
    assert!(panic_ok);

    assert_eq!(step_unlock_hold(&policy, 0), UnlockProgress::NotStarted);
    assert_eq!(
        step_unlock_hold(&policy, 400),
        UnlockProgress::Holding {
            elapsed_ms: 400,
            required_ms: 800
        }
    );
    assert_eq!(step_unlock_hold(&policy, 800), UnlockProgress::Completed);

    assert!(release_stage_lock(&mut state, &policy, 500).is_err());
    release_stage_lock(&mut state, &policy, 800).expect("长按达标后应解锁");
    assert_eq!(state.lock_state, LockState::Unlocked);
}

#[test]
fn playing_state_blocks_editing_and_detects_double_tap() {
    let policy = LockPolicy::default();
    let mut state = SetlistRuntimeState {
        playing: true,
        ..SetlistRuntimeState::default()
    };

    let err = evaluate_guard(&state, &policy, GuardAction::EditSetlist, 0)
        .expect_err("播放中应禁止编辑曲目单");
    assert!(err.to_string().contains("禁止编辑"));

    assert!(!register_tap_and_check_double_tap(
        &mut state, &policy, 1_000
    ));
    assert!(register_tap_and_check_double_tap(
        &mut state, &policy, 1_250
    ));
    assert!(!register_tap_and_check_double_tap(
        &mut state, &policy, 2_000
    ));
}

#[test]
fn auto_page_turns_by_time_lead_and_respects_cooldown() {
    let spec = sample_setlist();
    let mut state = SetlistRuntimeState::default();

    let none_yet =
        evaluate_auto_page(&spec, &mut state, 14_000, 8, 14_000).expect("未到提前量不应报错");
    assert!(none_yet.is_none());

    let turned = evaluate_auto_page(&spec, &mut state, 14_600, 8, 14_600)
        .expect("达到提前量应触发翻页")
        .expect("应产出翻页事件");
    assert_eq!(turned.from_page, 0);
    assert_eq!(turned.to_page, 1);
    assert_eq!(state.preloaded_page, Some(2));

    let cooled =
        evaluate_auto_page(&spec, &mut state, 31_000, 16, 14_800).expect("冷却窗口内不应报错");
    assert!(cooled.is_none());
}

#[test]
fn auto_page_turns_by_bar_lead() {
    let mut spec = sample_setlist();
    spec.auto_page.mode = AutoPageMode::ByBarLead;
    spec.auto_page.lead_bars = 2;
    let mut state = SetlistRuntimeState::default();

    let turned = evaluate_auto_page(&spec, &mut state, 10_000, 7, 10_000)
        .expect("按小节提前量翻页不应报错")
        .expect("第 7 小节加 2 应命中第 9 小节提示点");
    assert_eq!(turned.to_page, 1);
    assert_eq!(turned.reason_label, "小节提前自动翻页");
}

#[test]
fn advance_next_cue_and_jump_to_song_update_runtime_state() {
    let spec = sample_setlist();
    let mut state = SetlistRuntimeState::default();

    let d1 = advance_next_cue(&spec, &mut state, 500, 0).expect("应推进至 s1_verse");
    assert_eq!(d1.target_cue_id, "s1_verse");
    assert_eq!(state.current_page, 1);
    assert_eq!(d1.preload_page, Some(2));

    let d2 = advance_next_cue(&spec, &mut state, 1_500, 0).expect("应推进至 s1_chorus");
    assert_eq!(d2.target_cue_id, "s1_chorus");
    assert_eq!(state.current_page, 2);

    let d3 = advance_next_cue(&spec, &mut state, 2_500, 0).expect("应跨曲目推进至 s2_open");
    assert_eq!(d3.target_song_id, "song_02");
    assert_eq!(d3.target_cue_id, "s2_open");
    assert_eq!(state.active_song_index, 1);
    assert_eq!(state.current_page, 0);

    let d4 = jump_to_song(&spec, &mut state, "song_01", 3_500, 800).expect("应成功跳转回第一首");
    assert_eq!(d4.target_song_id, "song_01");
    assert_eq!(state.active_song_index, 0);
}

#[test]
fn encode_and_decode_roundtrip_preserves_spec() {
    let spec = sample_setlist();
    let encoded = encode_spec_lines(&spec).expect("编码应成功");
    let decoded = decode_spec_lines(&encoded).expect("解码应成功");
    assert_eq!(decoded, spec);

    let bad = decode_spec_lines("INVALID_HEADER").expect_err("非法头部应被拒绝");
    assert!(matches!(bad, CueChainSpecError::InvalidCodecInput { .. }));
    assert!(bad.to_string().contains("版本标识"));
}

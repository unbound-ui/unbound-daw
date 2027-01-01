use super::{
    ExecutedTransition, JumpAuditKind, JumpQuantizeMode, JumpQueueOutcome, JumpReentryPolicy,
    JumpSpecError, SetlistQuantizedJumpController, SetlistSongSpec, SongPreloadState,
    SongSectionSpec, TimeSignature, compute_quantized_trigger_tick, ppq, ticks_to_micros,
};

fn build_song(
    song_id: u32,
    title: &str,
    bpm_hundredths: u32,
    numerator: u8,
    denominator: u8,
    total_ticks: u64,
    sections: Vec<(u32, &str, u64, u64)>,
    preload_state: SongPreloadState,
) -> SetlistSongSpec {
    let ts = match TimeSignature::new(numerator, denominator) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "unexpected time signature error: {err}");
            TimeSignature {
                numerator: 4,
                denominator: 4,
            }
        }
    };
    let mut built_sections = Vec::with_capacity(sections.len());
    for (sid, name, start, end) in sections {
        match SongSectionSpec::new(sid, name, start, end) {
            Ok(sec) => built_sections.push(sec),
            Err(err) => assert!(false, "unexpected section error: {err}"),
        }
    }
    SetlistSongSpec {
        song_id,
        title: title.to_string(),
        bpm_hundredths,
        time_signature: ts,
        total_ticks,
        sections: built_sections,
        preload_state,
    }
}

fn build_default_songs() -> Vec<SetlistSongSpec> {
    vec![
        build_song(
            1,
            "开场序曲",
            12000,
            4,
            4,
            15360,
            vec![
                (10, "前奏", 0, 3840),
                (11, "主歌", 3840, 11520),
                (12, "尾声", 11520, 15360),
            ],
            SongPreloadState::Ready,
        ),
        build_song(
            2,
            "高潮串烧",
            12800,
            6,
            8,
            11520,
            vec![(20, "引入", 0, 5760), (21, "副歌", 5760, 11520)],
            SongPreloadState::Ready,
        ),
        build_song(
            3,
            "安可压轴",
            9600,
            3,
            4,
            8640,
            vec![(30, "全曲", 0, 8640)],
            SongPreloadState::Loading,
        ),
    ]
}

fn make_controller(
    policy: JumpReentryPolicy,
    audit_capacity: usize,
) -> SetlistQuantizedJumpController {
    match SetlistQuantizedJumpController::new(build_default_songs(), 1, policy, audit_capacity) {
        Ok(ctrl) => ctrl,
        Err(err) => {
            assert!(false, "controller init failed: {err}");
            loop {}
        }
    }
}

#[test]
fn five_quantize_boundaries_in_four_four_and_compound_meters() {
    assert_eq!(ppq(), 960);
    let songs = build_default_songs();
    let song_4_4 = &songs[0];
    let song_6_8 = &songs[1];
    let song_3_4 = &songs[2];

    assert_eq!(
        compute_quantized_trigger_tick(1234, JumpQuantizeMode::Immediate, song_4_4),
        Ok(1234)
    );
    assert_eq!(
        compute_quantized_trigger_tick(1234, JumpQuantizeMode::NextBeat, song_4_4),
        Ok(1920)
    );
    assert_eq!(
        compute_quantized_trigger_tick(960, JumpQuantizeMode::NextBeat, song_4_4),
        Ok(1920)
    );
    assert_eq!(
        compute_quantized_trigger_tick(1234, JumpQuantizeMode::NextBar, song_4_4),
        Ok(3840)
    );
    assert_eq!(
        compute_quantized_trigger_tick(3840, JumpQuantizeMode::NextBar, song_4_4),
        Ok(7680)
    );
    assert_eq!(
        compute_quantized_trigger_tick(4000, JumpQuantizeMode::EndOfSection, song_4_4),
        Ok(11520)
    );
    assert_eq!(
        compute_quantized_trigger_tick(4000, JumpQuantizeMode::EndOfSong, song_4_4),
        Ok(15360)
    );

    assert_eq!(
        compute_quantized_trigger_tick(100, JumpQuantizeMode::NextBeat, song_6_8),
        Ok(480)
    );
    assert_eq!(
        compute_quantized_trigger_tick(100, JumpQuantizeMode::NextBar, song_6_8),
        Ok(2880)
    );
    assert_eq!(
        compute_quantized_trigger_tick(100, JumpQuantizeMode::NextBar, song_3_4),
        Ok(2880)
    );
    assert_eq!(ticks_to_micros(960, 12000), Ok(500_000));
}

#[test]
fn reentry_policy_replace_pending_overrides_previous_target() {
    let mut ctrl = make_controller(JumpReentryPolicy::ReplacePending, 16);
    assert_eq!(
        ctrl.set_song_preload_state(3, SongPreloadState::Ready),
        Ok(())
    );

    let first = ctrl.request_jump(500, 2, 0, JumpQuantizeMode::NextBar);
    let first_req = match first {
        Ok(JumpQueueOutcome::Armed(req)) => req,
        other => {
            assert!(false, "expected Armed, got {other:?}");
            return;
        }
    };
    assert_eq!(first_req.trigger_tick, 3840);

    let second = ctrl.request_jump(1200, 3, 960, JumpQuantizeMode::NextBeat);
    match second {
        Ok(JumpQueueOutcome::Replaced { previous, current }) => {
            assert_eq!(previous.request_id, first_req.request_id);
            assert_eq!(current.target_song_id, 3);
            assert_eq!(current.target_entry_tick, 960);
            assert_eq!(current.trigger_tick, 1920);
        }
        other => assert!(false, "expected Replaced, got {other:?}"),
    }

    assert_eq!(ctrl.poll_transition(1919), Ok(None));
    assert_eq!(ctrl.active_song_id(), 1);

    let fired = ctrl.poll_transition(1920);
    assert_eq!(
        fired,
        Ok(Some(ExecutedTransition {
            request_id: 2,
            from_song_id: 1,
            to_song_id: 3,
            target_entry_tick: 960,
            quantize_mode: JumpQuantizeMode::NextBeat,
            scheduled_trigger_tick: 1920,
            executed_at_tick: 1920,
        }))
    );
    assert_eq!(ctrl.active_song_id(), 3);
    assert_eq!(ctrl.last_polled_tick(), 960);
    assert_eq!(ctrl.pending_jump(), None);
}

#[test]
fn reentry_policy_keep_first_preserves_initial_request() {
    let mut ctrl = make_controller(JumpReentryPolicy::KeepFirst, 16);
    assert_eq!(
        ctrl.set_song_preload_state(3, SongPreloadState::Ready),
        Ok(())
    );

    let first_req = match ctrl.request_jump(400, 2, 0, JumpQuantizeMode::NextBeat) {
        Ok(JumpQueueOutcome::Armed(req)) => req,
        other => {
            assert!(false, "expected Armed, got {other:?}");
            return;
        }
    };

    let second = ctrl.request_jump(600, 3, 0, JumpQuantizeMode::Immediate);
    assert_eq!(second, Ok(JumpQueueOutcome::KeptExisting(first_req)));
    assert_eq!(ctrl.pending_jump(), Some(first_req));

    let last_audit = ctrl.audit_events().back().copied();
    assert_eq!(
        last_audit.map(|e| e.kind),
        Some(JumpAuditKind::IgnoredKeepFirst)
    );
}

#[test]
fn reentry_policy_reject_busy_returns_chinese_error() {
    let mut ctrl = make_controller(JumpReentryPolicy::RejectBusy, 16);
    assert_eq!(
        ctrl.set_song_preload_state(3, SongPreloadState::Ready),
        Ok(())
    );

    assert!(
        ctrl.request_jump(100, 2, 0, JumpQuantizeMode::NextBar)
            .is_ok()
    );
    let err = ctrl.request_jump(200, 3, 0, JumpQuantizeMode::NextBeat);
    assert_eq!(
        err,
        Err(JumpSpecError::TransitionAlreadyPending {
            existing_target_song_id: 2,
            trigger_tick: 3840,
        })
    );
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("已有挂起的跳转目标曲目"));
        assert!(msg.contains("拒绝重复入队"));
    }
    let last_audit = ctrl.audit_events().back().copied();
    assert_eq!(
        last_audit.map(|e| e.kind),
        Some(JumpAuditKind::RejectedBusy)
    );
}

#[test]
fn preload_not_ready_blocks_both_request_and_degraded_poll() {
    let mut ctrl = make_controller(JumpReentryPolicy::ReplacePending, 16);

    let blocked = ctrl.request_jump(100, 3, 0, JumpQuantizeMode::NextBeat);
    assert_eq!(
        blocked,
        Err(JumpSpecError::TargetSongNotReady {
            song_id: 3,
            state: SongPreloadState::Loading,
        })
    );
    if let Err(e) = blocked {
        let msg = e.to_string();
        assert!(msg.contains("尚未预加载就绪"));
        assert!(msg.contains("加载中"));
        assert!(msg.contains("已阻止硬切跳转"));
    }
    assert_eq!(ctrl.pending_jump(), None);

    assert!(
        ctrl.request_jump(100, 2, 0, JumpQuantizeMode::NextBeat)
            .is_ok()
    );
    assert_eq!(
        ctrl.set_song_preload_state(2, SongPreloadState::Failed),
        Ok(())
    );

    let poll_res = ctrl.poll_transition(960);
    assert_eq!(
        poll_res,
        Err(JumpSpecError::TargetSongNotReady {
            song_id: 2,
            state: SongPreloadState::Failed,
        })
    );
    assert_eq!(ctrl.active_song_id(), 1);
    assert_eq!(ctrl.pending_jump(), None);
}

#[test]
fn cancel_pending_jump_and_recover_for_subsequent_transition() {
    let mut ctrl = make_controller(JumpReentryPolicy::RejectBusy, 16);

    let none_err = ctrl.cancel_pending_jump(50);
    assert_eq!(none_err, Err(JumpSpecError::NoPendingTransition));
    if let Err(e) = none_err {
        assert!(e.to_string().contains("没有待执行的挂起跳转"));
    }

    let armed = match ctrl.request_jump(200, 2, 480, JumpQuantizeMode::EndOfSection) {
        Ok(JumpQueueOutcome::Armed(req)) => req,
        other => {
            assert!(false, "expected Armed, got {other:?}");
            return;
        }
    };
    assert_eq!(armed.trigger_tick, 3840);

    let cancelled = ctrl.cancel_pending_jump(1000);
    assert_eq!(cancelled, Ok(armed));
    assert_eq!(ctrl.pending_jump(), None);
    assert_eq!(ctrl.poll_transition(3840), Ok(None));
    assert_eq!(ctrl.active_song_id(), 1);

    let rearmed = ctrl.request_jump(4000, 2, 0, JumpQuantizeMode::Immediate);
    assert!(matches!(rearmed, Ok(JumpQueueOutcome::Armed(_))));
    let fired = ctrl.poll_transition(4000);
    assert!(matches!(
        fired,
        Ok(Some(ExecutedTransition { to_song_id: 2, .. }))
    ));
    assert_eq!(ctrl.active_song_id(), 2);
}

#[test]
fn audit_queue_evicts_oldest_deterministically_at_capacity() {
    let mut ctrl = make_controller(JumpReentryPolicy::ReplacePending, 3);
    assert_eq!(ctrl.audit_capacity(), 3);

    let _ = ctrl.request_jump(100, 3, 0, JumpQuantizeMode::Immediate);
    let _ = ctrl.request_jump(200, 2, 0, JumpQuantizeMode::NextBar);
    let _ = ctrl.cancel_pending_jump(300);
    let _ = ctrl.request_jump(400, 2, 0, JumpQuantizeMode::NextBeat);
    let _ = ctrl.poll_transition(960);

    assert_eq!(ctrl.audit_events().len(), 3);
    let seqs: Vec<u64> = ctrl.audit_events().iter().map(|e| e.seq).collect();
    let kinds: Vec<JumpAuditKind> = ctrl.audit_events().iter().map(|e| e.kind).collect();
    assert_eq!(seqs, vec![3, 4, 5]);
    assert_eq!(
        kinds,
        vec![
            JumpAuditKind::Cancelled,
            JumpAuditKind::Armed,
            JumpAuditKind::Executed,
        ]
    );
}

#[test]
fn validation_errors_and_chinese_display_messages() {
    assert!(matches!(
        TimeSignature::new(0, 4),
        Err(JumpSpecError::InvalidTimeSignature {
            numerator: 0,
            denominator: 4
        })
    ));
    assert!(matches!(
        TimeSignature::new(4, 3),
        Err(JumpSpecError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3
        })
    ));
    assert_eq!(
        SetlistQuantizedJumpController::new(Vec::new(), 1, JumpReentryPolicy::KeepFirst, 4).err(),
        Some(JumpSpecError::EmptySetlist)
    );
    assert_eq!(
        SetlistQuantizedJumpController::new(
            build_default_songs(),
            1,
            JumpReentryPolicy::KeepFirst,
            0
        )
        .err(),
        Some(JumpSpecError::InvalidAuditCapacity)
    );

    let no_sections_song = build_song(
        9,
        "无段落曲目",
        12000,
        4,
        4,
        3840,
        Vec::new(),
        SongPreloadState::Ready,
    );
    let sec_err =
        compute_quantized_trigger_tick(100, JumpQuantizeMode::EndOfSection, &no_sections_song);
    assert_eq!(
        sec_err,
        Err(JumpSpecError::SectionBoundaryNotFound {
            song_id: 9,
            current_tick: 100,
        })
    );

    let all_errors = [
        JumpSpecError::EmptySetlist,
        JumpSpecError::InvalidAuditCapacity,
        JumpSpecError::DuplicateSongId { song_id: 1 },
        JumpSpecError::UnknownSong { song_id: 99 },
        JumpSpecError::InvalidTimeSignature {
            numerator: 0,
            denominator: 3,
        },
        JumpSpecError::InvalidBpm {
            song_id: 1,
            bpm_hundredths: 100,
        },
        JumpSpecError::InvalidSongLength {
            song_id: 1,
            total_ticks: 0,
        },
        JumpSpecError::InvalidSectionRange {
            section_id: 1,
            start_tick: 100,
            end_tick: 50,
        },
        JumpSpecError::OverlappingSections {
            song_id: 1,
            section_id: 2,
        },
        JumpSpecError::InvalidTargetEntryTick {
            song_id: 2,
            entry_tick: 99999,
            total_ticks: 1000,
        },
        JumpSpecError::SectionBoundaryNotFound {
            song_id: 9,
            current_tick: 100,
        },
        JumpSpecError::TargetSongNotReady {
            song_id: 3,
            state: SongPreloadState::Unloaded,
        },
        JumpSpecError::TransitionAlreadyPending {
            existing_target_song_id: 2,
            trigger_tick: 3840,
        },
        JumpSpecError::NoPendingTransition,
        JumpSpecError::TickOverflow,
    ];
    for err in all_errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

use super::{
    CaptureInsertError, CaptureInsertPolicy, CaptureScope, CaptureWarning, ClipId, ClipSlotKind,
    ClipSlotSnapshot, FollowActionKind, FollowActionSpec, InsertPosition, RgbColor,
    SceneFollowBehavior, SceneId, SceneRow, SessionSnapshotState, SlotCaptureDisposition,
    TimeSignature, TrackId, TrackPlaybackState, TrackSessionState, apply_capture_insert_scene,
    diff_scene_snapshots, plan_capture_insert_scene, rollback_capture_insert, summarize_plan_zh,
};
use std::collections::{BTreeMap, BTreeSet};

fn sample_clip(
    clip_id: u64,
    name: &str,
    source_scene_index: usize,
    tempo_bpm_milli: Option<u32>,
    time_sig: Option<TimeSignature>,
) -> ClipSlotSnapshot {
    ClipSlotSnapshot {
        clip_id: ClipId(clip_id),
        clip_name: name.to_string(),
        source_scene_index,
        kind: ClipSlotKind::Audio,
        length_beats_milli: 16_000,
        playhead_beats_milli: 4_500,
        loop_enabled: true,
        tempo_bpm_milli,
        time_sig,
        gain_db_milli: -300,
        color: RgbColor {
            red: 64,
            green: 192,
            blue: 128,
        },
        follow_action: FollowActionSpec {
            kind: FollowActionKind::None,
            wait_beats_milli: 0,
            probability_permille: 1000,
        },
    }
}

fn sample_scene(scene_id: u64, name: &str) -> SceneRow {
    SceneRow {
        scene_id: SceneId(scene_id),
        name: name.to_string(),
        tempo_bpm_milli: Some(120_000),
        time_sig: Some(TimeSignature {
            numerator: 4,
            denominator: 4,
        }),
        slots: BTreeMap::new(),
    }
}

fn base_session() -> SessionSnapshotState {
    let mut tracks = BTreeMap::new();
    tracks.insert(
        TrackId(1),
        TrackSessionState {
            track_id: TrackId(1),
            track_name: "鼓组".to_string(),
            muted: false,
            playback_state: TrackPlaybackState::Playing,
            active_slot: Some(sample_clip(101, "鼓循环 A", 0, Some(124_000), None)),
            queued_slot: None,
        },
    );
    tracks.insert(
        TrackId(2),
        TrackSessionState {
            track_id: TrackId(2),
            track_name: "贝斯".to_string(),
            muted: false,
            playback_state: TrackPlaybackState::Playing,
            active_slot: Some(sample_clip(
                202,
                "贝斯 B",
                2,
                Some(124_000),
                Some(TimeSignature {
                    numerator: 4,
                    denominator: 4,
                }),
            )),
            queued_slot: None,
        },
    );
    tracks.insert(
        TrackId(3),
        TrackSessionState {
            track_id: TrackId(3),
            track_name: "铺底".to_string(),
            muted: false,
            playback_state: TrackPlaybackState::Stopped,
            active_slot: None,
            queued_slot: None,
        },
    );

    SessionSnapshotState {
        tracks,
        scenes: vec![
            sample_scene(1, "引子"),
            sample_scene(2, "主歌"),
            sample_scene(3, "副歌"),
        ],
        selected_scene_index: Some(1),
        next_scene_id: 4,
        global_tempo_bpm_milli: 120_000,
        global_time_sig: TimeSignature {
            numerator: 4,
            denominator: 4,
        },
    }
}

#[test]
fn capture_playing_clips_after_selected_and_shift_scenes() -> Result<(), CaptureInsertError> {
    let session = base_session();
    let policy = CaptureInsertPolicy::default();
    let plan = plan_capture_insert_scene(&session, &policy)?;

    assert_eq!(plan.new_scene_id, SceneId(4));
    assert_eq!(plan.inserted_at_index, 2);
    assert_eq!(plan.captured_count, 2);
    assert_eq!(plan.empty_count, 1);
    assert_eq!(plan.skipped_count, 0);
    assert_eq!(plan.derived_tempo_bpm_milli, Some(124_000));
    assert_eq!(plan.shifted_scene_indices.get(&2), Some(&3));
    assert!(!summarize_plan_zh(&plan).is_empty());

    let applied = apply_capture_insert_scene(&session, &plan)?;
    assert_eq!(applied.state.scenes.len(), 4);
    assert_eq!(applied.state.scenes[2].scene_id, SceneId(4));
    assert_eq!(applied.state.scenes[3].scene_id, SceneId(3));
    assert_eq!(applied.state.selected_scene_index, Some(2));
    assert!(applied.retriggered_tracks.is_empty());

    let track2_active = applied
        .state
        .tracks
        .get(&TrackId(2))
        .and_then(|t| t.active_slot.as_ref());
    assert_eq!(track2_active.map(|s| s.source_scene_index), Some(2));

    let select_only_plan = plan_capture_insert_scene(
        &session,
        &CaptureInsertPolicy {
            follow_behavior: SceneFollowBehavior::SelectOnly,
            ..CaptureInsertPolicy::default()
        },
    )?;
    let select_only_applied = apply_capture_insert_scene(&session, &select_only_plan)?;
    let track2_select_only = select_only_applied
        .state
        .tracks
        .get(&TrackId(2))
        .and_then(|t| t.active_slot.as_ref());
    assert_eq!(track2_select_only.map(|s| s.source_scene_index), Some(3));

    let diff = diff_scene_snapshots(&session, &applied.state);
    assert_eq!(diff.added_scene_indices, vec![2]);
    assert_eq!(diff.shifted_scene_ids.get(&SceneId(3)), Some(&(2, 3)));
    assert_eq!(diff.captured_track_ids, vec![TrackId(1), TrackId(2)]);

    let restored = rollback_capture_insert(&applied.state, &applied.undo_token)?;
    assert_eq!(restored, session);
    Ok(())
}

#[test]
fn empty_capture_rejected_by_default_and_allowed_when_configured() -> Result<(), CaptureInsertError>
{
    let mut session = base_session();
    for track in session.tracks.values_mut() {
        track.playback_state = TrackPlaybackState::Stopped;
        track.active_slot = None;
    }

    let err = plan_capture_insert_scene(&session, &CaptureInsertPolicy::default());
    assert_eq!(err, Err(CaptureInsertError::EmptyCaptureDisallowed));

    let policy = CaptureInsertPolicy {
        allow_empty_scene: true,
        ..CaptureInsertPolicy::default()
    };
    let plan = plan_capture_insert_scene(&session, &policy)?;
    assert_eq!(plan.captured_count, 0);
    assert!(plan.warnings.contains(&CaptureWarning::EmptySceneCaptured));
    Ok(())
}

#[test]
fn insert_position_variants_and_bounds_check() -> Result<(), CaptureInsertError> {
    let session = base_session();

    let before_plan = plan_capture_insert_scene(
        &session,
        &CaptureInsertPolicy {
            insert_position: InsertPosition::BeforeSelected,
            ..CaptureInsertPolicy::default()
        },
    )?;
    assert_eq!(before_plan.inserted_at_index, 1);

    let end_plan = plan_capture_insert_scene(
        &session,
        &CaptureInsertPolicy {
            insert_position: InsertPosition::AppendEnd,
            ..CaptureInsertPolicy::default()
        },
    )?;
    assert_eq!(end_plan.inserted_at_index, 3);
    assert!(end_plan.shifted_scene_indices.is_empty());

    let explicit_plan = plan_capture_insert_scene(
        &session,
        &CaptureInsertPolicy {
            insert_position: InsertPosition::AtIndex(0),
            ..CaptureInsertPolicy::default()
        },
    )?;
    assert_eq!(explicit_plan.inserted_at_index, 0);
    assert_eq!(explicit_plan.shifted_scene_indices.len(), 3);

    let oob_err = plan_capture_insert_scene(
        &session,
        &CaptureInsertPolicy {
            insert_position: InsertPosition::AtIndex(9),
            ..CaptureInsertPolicy::default()
        },
    );
    assert_eq!(
        oob_err,
        Err(CaptureInsertError::InvalidInsertIndex {
            index: 9,
            scene_count: 3,
        })
    );
    Ok(())
}

#[test]
fn capture_scope_queued_and_recording_tracks() -> Result<(), CaptureInsertError> {
    let mut session = base_session();
    if let Some(track3) = session.tracks.get_mut(&TrackId(3)) {
        track3.playback_state = TrackPlaybackState::Queued;
        track3.queued_slot = Some(sample_clip(303, "预备铺底", 1, Some(124_000), None));
    }
    session.tracks.insert(
        TrackId(4),
        TrackSessionState {
            track_id: TrackId(4),
            track_name: "人声".to_string(),
            muted: false,
            playback_state: TrackPlaybackState::Recording,
            active_slot: Some(sample_clip(404, "主唱录音", 0, Some(124_000), None)),
            queued_slot: None,
        },
    );

    let queued_plan = plan_capture_insert_scene(
        &session,
        &CaptureInsertPolicy {
            scope: CaptureScope::PlayingAndQueued,
            ..CaptureInsertPolicy::default()
        },
    )?;
    assert_eq!(queued_plan.captured_count, 3);
    assert!(matches!(
        queued_plan.slot_dispositions.get(&TrackId(3)),
        Some(SlotCaptureDisposition::Captured(s)) if s.promoted_from_queued
    ));
    assert_eq!(
        queued_plan.slot_dispositions.get(&TrackId(4)),
        Some(&SlotCaptureDisposition::SkippedOutOfScope)
    );

    let rec_plan = plan_capture_insert_scene(
        &session,
        &CaptureInsertPolicy {
            scope: CaptureScope::PlayingAndRecording,
            ..CaptureInsertPolicy::default()
        },
    )?;
    assert_eq!(rec_plan.captured_count, 3);
    assert!(matches!(
        rec_plan.slot_dispositions.get(&TrackId(4)),
        Some(SlotCaptureDisposition::Captured(s)) if s.captured_while_recording
    ));
    Ok(())
}

#[test]
fn muted_bypassed_and_excluded_tracks_follow_policy() -> Result<(), CaptureInsertError> {
    let mut session = base_session();
    if let Some(t1) = session.tracks.get_mut(&TrackId(1)) {
        t1.muted = true;
    }
    if let Some(t3) = session.tracks.get_mut(&TrackId(3)) {
        t3.playback_state = TrackPlaybackState::Bypassed;
    }

    let mut excluded = BTreeSet::new();
    excluded.insert(TrackId(2));

    let plan = plan_capture_insert_scene(
        &session,
        &CaptureInsertPolicy {
            allow_empty_scene: true,
            include_muted_tracks: false,
            skip_bypassed_tracks: true,
            excluded_tracks: excluded,
            ..CaptureInsertPolicy::default()
        },
    )?;
    assert_eq!(plan.captured_count, 0);
    assert_eq!(plan.skipped_count, 3);
    assert_eq!(
        plan.slot_dispositions.get(&TrackId(1)),
        Some(&SlotCaptureDisposition::SkippedMuted)
    );
    assert_eq!(
        plan.slot_dispositions.get(&TrackId(2)),
        Some(&SlotCaptureDisposition::SkippedExcluded)
    );
    assert_eq!(
        plan.slot_dispositions.get(&TrackId(3)),
        Some(&SlotCaptureDisposition::SkippedBypassed)
    );
    assert!(
        plan.warnings
            .contains(&CaptureWarning::ExcludedTracksOmitted { count: 1 })
    );

    let include_muted = plan_capture_insert_scene(
        &session,
        &CaptureInsertPolicy {
            include_muted_tracks: true,
            skip_bypassed_tracks: true,
            ..CaptureInsertPolicy::default()
        },
    )?;
    assert_eq!(include_muted.captured_count, 2);
    Ok(())
}

#[test]
fn mixed_tempo_and_time_sig_emit_warnings_with_majority_pick() -> Result<(), CaptureInsertError> {
    let mut session = base_session();
    session.tracks.insert(
        TrackId(4),
        TrackSessionState {
            track_id: TrackId(4),
            track_name: "吉他".to_string(),
            muted: false,
            playback_state: TrackPlaybackState::Playing,
            active_slot: Some(sample_clip(
                404,
                "吉他 Riff",
                1,
                Some(128_000),
                Some(TimeSignature {
                    numerator: 6,
                    denominator: 8,
                }),
            )),
            queued_slot: None,
        },
    );

    let plan = plan_capture_insert_scene(&session, &CaptureInsertPolicy::default())?;
    assert_eq!(plan.derived_tempo_bpm_milli, Some(124_000));
    assert_eq!(
        plan.derived_time_sig,
        Some(TimeSignature {
            numerator: 4,
            denominator: 4,
        })
    );
    assert!(plan.warnings.iter().any(|w| matches!(
        w,
        CaptureWarning::MixedTempo {
            selected_bpm_milli: 124_000,
            ..
        }
    )));
    assert!(plan.warnings.iter().any(|w| matches!(
        w,
        CaptureWarning::MixedTimeSignature {
            selected: TimeSignature {
                numerator: 4,
                denominator: 4
            },
            ..
        }
    )));
    Ok(())
}

#[test]
fn duplicate_scene_name_renamed_and_invalid_override_rejected() -> Result<(), CaptureInsertError> {
    let session = base_session();

    let renamed = plan_capture_insert_scene(
        &session,
        &CaptureInsertPolicy {
            scene_name_override: Some("主歌".to_string()),
            ..CaptureInsertPolicy::default()
        },
    )?;
    assert_eq!(renamed.new_scene_name, "主歌 (2)");
    assert!(renamed.warnings.iter().any(|w| matches!(
        w,
        CaptureWarning::DuplicateSceneNameRenamed { requested, resolved }
            if requested == "主歌" && resolved == "主歌 (2)"
    )));

    let empty_err = plan_capture_insert_scene(
        &session,
        &CaptureInsertPolicy {
            scene_name_override: Some("   ".to_string()),
            ..CaptureInsertPolicy::default()
        },
    );
    assert_eq!(empty_err, Err(CaptureInsertError::EmptySceneName));

    let too_long = "场".repeat(65);
    let long_err = plan_capture_insert_scene(
        &session,
        &CaptureInsertPolicy {
            scene_name_override: Some(too_long),
            ..CaptureInsertPolicy::default()
        },
    );
    assert_eq!(
        long_err,
        Err(CaptureInsertError::SceneNameTooLong {
            char_count: 65,
            max_chars: 64,
        })
    );
    Ok(())
}

#[test]
fn retrigger_follow_behavior_resets_playhead_and_tracks_retriggered()
-> Result<(), CaptureInsertError> {
    let session = base_session();
    let policy = CaptureInsertPolicy {
        follow_behavior: SceneFollowBehavior::RetriggerNewScene,
        ..CaptureInsertPolicy::default()
    };
    let plan = plan_capture_insert_scene(&session, &policy)?;
    let applied = apply_capture_insert_scene(&session, &plan)?;

    assert_eq!(applied.retriggered_tracks, vec![TrackId(1), TrackId(2)]);
    let t1_active = applied
        .state
        .tracks
        .get(&TrackId(1))
        .and_then(|t| t.active_slot.as_ref());
    assert_eq!(t1_active.map(|s| s.playhead_beats_milli), Some(0));
    assert_eq!(t1_active.map(|s| s.source_scene_index), Some(2));
    Ok(())
}

#[test]
fn validation_guards_capacity_playhead_and_error_text() -> Result<(), CaptureInsertError> {
    let mut session = base_session();
    if let Some(t1) = session.tracks.get_mut(&TrackId(1))
        && let Some(active) = &mut t1.active_slot
    {
        active.playhead_beats_milli = 20_000;
    }
    let err = plan_capture_insert_scene(&session, &CaptureInsertPolicy::default());
    assert_eq!(
        err,
        Err(CaptureInsertError::PlayheadOutOfBounds {
            track_id: TrackId(1),
            clip_id: ClipId(101),
            playhead_beats_milli: 20_000,
            length_beats_milli: 16_000,
        })
    );
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("播放头越界"));
    }

    let clean = base_session();
    let cap_err = plan_capture_insert_scene(
        &clean,
        &CaptureInsertPolicy {
            max_scenes: 3,
            ..CaptureInsertPolicy::default()
        },
    );
    assert_eq!(
        cap_err,
        Err(CaptureInsertError::SceneCapacityExceeded {
            current: 3,
            max_scenes: 3,
        })
    );
    Ok(())
}

#[test]
fn digest_is_deterministic_and_rollback_rejects_mismatch() -> Result<(), CaptureInsertError> {
    let session = base_session();
    let policy = CaptureInsertPolicy::default();
    let plan_a = plan_capture_insert_scene(&session, &policy)?;
    let plan_b = plan_capture_insert_scene(&session, &policy)?;
    assert_eq!(plan_a.digest, plan_b.digest);

    let applied = apply_capture_insert_scene(&session, &plan_a)?;
    let wrong_rollback = rollback_capture_insert(&session, &applied.undo_token);
    assert!(matches!(
        wrong_rollback,
        Err(CaptureInsertError::UndoTokenMismatch { .. })
    ));
    Ok(())
}

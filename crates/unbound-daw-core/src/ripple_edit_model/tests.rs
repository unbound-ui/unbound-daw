use std::collections::BTreeMap;

use super::error::RippleEditError;
use super::types::{
    MAX_UNDO_JOURNAL_ENTRIES, RIPPLE_MODEL_SCHEMA_KEY, RippleClipId, RippleClipRecord,
    RippleEditCommand, RippleGroupId, RippleModelState, RippleScope, RippleTrackId,
    RippleTrackState, SampleSpan,
};

fn make_clip(
    clip_id: u64,
    track_id: u64,
    start_samples: u64,
    len_samples: u64,
    locked: bool,
) -> RippleClipRecord {
    RippleClipRecord {
        clip_id: RippleClipId(clip_id),
        track_id: RippleTrackId(track_id),
        span: SampleSpan {
            start_samples,
            len_samples,
        },
        fade_in_samples: 100,
        fade_out_samples: 100,
        locked,
        label: format!("片段-{clip_id}"),
    }
}

fn make_track(
    track_id: u64,
    group_id: Option<u32>,
    ripple_protected: bool,
    clips: Vec<RippleClipRecord>,
) -> RippleTrackState {
    let mut map = BTreeMap::new();
    for clip in clips {
        map.insert(clip.clip_id, clip);
    }
    RippleTrackState {
        track_id: RippleTrackId(track_id),
        group_id: group_id.map(RippleGroupId),
        ripple_protected,
        clips: map,
    }
}

fn base_three_track_state(scope: RippleScope) -> RippleModelState {
    let mut state = RippleModelState::new(scope);
    state.upsert_track(make_track(
        1,
        Some(10),
        false,
        vec![
            make_clip(101, 1, 0, 1000, false),
            make_clip(102, 1, 2000, 1000, false),
        ],
    ));
    state.upsert_track(make_track(
        2,
        Some(10),
        false,
        vec![
            make_clip(201, 2, 0, 1000, false),
            make_clip(202, 2, 2000, 1000, false),
        ],
    ));
    state.upsert_track(make_track(
        3,
        Some(20),
        false,
        vec![make_clip(301, 3, 2000, 1000, false)],
    ));
    state
}

fn clip_start(
    state: &RippleModelState,
    track_id: u64,
    clip_id: u64,
) -> Result<u64, RippleEditError> {
    state
        .tracks
        .get(&RippleTrackId(track_id))
        .ok_or(RippleEditError::TrackNotFound(RippleTrackId(track_id)))?
        .clips
        .get(&RippleClipId(clip_id))
        .ok_or(RippleEditError::ClipNotFound(RippleClipId(clip_id)))
        .map(|c| c.span.start_samples)
}

fn clip_len(state: &RippleModelState, track_id: u64, clip_id: u64) -> Result<u64, RippleEditError> {
    state
        .tracks
        .get(&RippleTrackId(track_id))
        .ok_or(RippleEditError::TrackNotFound(RippleTrackId(track_id)))?
        .clips
        .get(&RippleClipId(clip_id))
        .ok_or(RippleEditError::ClipNotFound(RippleClipId(clip_id)))
        .map(|c| c.span.len_samples)
}

#[test]
fn scope_off_does_not_ripple_shift() -> Result<(), RippleEditError> {
    let mut state = base_three_track_state(RippleScope::Off);
    let tx = state.apply_command(RippleEditCommand::InsertGap {
        anchor_track: RippleTrackId(1),
        at_samples: 1500,
        gap_samples: 500,
    })?;
    assert!(tx.deltas.is_empty());
    assert_eq!(clip_start(&state, 1, 102)?, 2000);
    assert_eq!(clip_start(&state, 2, 202)?, 2000);
    assert_eq!(clip_start(&state, 3, 301)?, 2000);
    Ok(())
}

#[test]
fn scope_single_track_shifts_only_anchor() -> Result<(), RippleEditError> {
    let mut state = base_three_track_state(RippleScope::SingleTrack);
    let tx = state.apply_command(RippleEditCommand::InsertGap {
        anchor_track: RippleTrackId(1),
        at_samples: 1500,
        gap_samples: 500,
    })?;
    assert_eq!(tx.affected_tracks.len(), 1);
    assert_eq!(clip_start(&state, 1, 101)?, 0);
    assert_eq!(clip_start(&state, 1, 102)?, 2500);
    assert_eq!(clip_start(&state, 2, 202)?, 2000);
    assert_eq!(clip_start(&state, 3, 301)?, 2000);
    Ok(())
}

#[test]
fn scope_locked_group_shifts_matching_unlocked_tracks() -> Result<(), RippleEditError> {
    let mut state = base_three_track_state(RippleScope::LockedGroup(RippleGroupId(10)));
    let tx = state.apply_command(RippleEditCommand::InsertGap {
        anchor_track: RippleTrackId(1),
        at_samples: 1500,
        gap_samples: 600,
    })?;
    assert_eq!(tx.affected_tracks.len(), 2);
    assert_eq!(clip_start(&state, 1, 102)?, 2600);
    assert_eq!(clip_start(&state, 2, 202)?, 2600);
    assert_eq!(clip_start(&state, 3, 301)?, 2000);
    Ok(())
}

#[test]
fn scope_all_unlocked_tracks_skips_protected() -> Result<(), RippleEditError> {
    let mut state = base_three_track_state(RippleScope::AllUnlockedTracks);
    state.upsert_track(make_track(
        4,
        Some(10),
        true,
        vec![make_clip(401, 4, 2000, 1000, false)],
    ));
    let tx = state.apply_command(RippleEditCommand::InsertGap {
        anchor_track: RippleTrackId(1),
        at_samples: 1500,
        gap_samples: 400,
    })?;
    assert_eq!(tx.affected_tracks.len(), 3);
    assert_eq!(clip_start(&state, 1, 102)?, 2400);
    assert_eq!(clip_start(&state, 2, 202)?, 2400);
    assert_eq!(clip_start(&state, 3, 301)?, 2400);
    assert_eq!(clip_start(&state, 4, 401)?, 2000);
    Ok(())
}

#[test]
fn insert_gap_rejects_zero_len_and_missing_track() {
    let mut state = base_three_track_state(RippleScope::SingleTrack);
    let err_zero = state.apply_command(RippleEditCommand::InsertGap {
        anchor_track: RippleTrackId(1),
        at_samples: 0,
        gap_samples: 0,
    });
    assert_eq!(
        err_zero,
        Err(RippleEditError::InvalidRange { start: 0, len: 0 })
    );
    let err_track = state.apply_command(RippleEditCommand::InsertGap {
        anchor_track: RippleTrackId(99),
        at_samples: 0,
        gap_samples: 100,
    });
    assert_eq!(
        err_track,
        Err(RippleEditError::TrackNotFound(RippleTrackId(99)))
    );
}

#[test]
fn delete_range_removes_inside_trims_partial_and_shifts_after() -> Result<(), RippleEditError> {
    let mut state = RippleModelState::new(RippleScope::SingleTrack);
    state.upsert_track(make_track(
        1,
        None,
        false,
        vec![
            make_clip(1, 1, 0, 1000, false),
            make_clip(2, 1, 1200, 300, false),
            make_clip(3, 1, 1800, 700, false),
            make_clip(4, 1, 3000, 500, false),
        ],
    ));
    state.apply_command(RippleEditCommand::DeleteRange {
        anchor_track: RippleTrackId(1),
        range: SampleSpan {
            start_samples: 800,
            len_samples: 1200,
        },
    })?;
    assert_eq!(clip_start(&state, 1, 1)?, 0);
    assert_eq!(clip_len(&state, 1, 1)?, 800);
    assert_eq!(
        clip_start(&state, 1, 2),
        Err(RippleEditError::ClipNotFound(RippleClipId(2)))
    );
    assert_eq!(clip_start(&state, 1, 3)?, 800);
    assert_eq!(clip_len(&state, 1, 3)?, 500);
    assert_eq!(clip_start(&state, 1, 4)?, 1800);
    state.validate_no_overlaps()?;
    Ok(())
}

#[test]
fn delete_range_cuts_middle_of_spanning_clip() -> Result<(), RippleEditError> {
    let mut state = RippleModelState::new(RippleScope::SingleTrack);
    state.upsert_track(make_track(
        1,
        None,
        false,
        vec![make_clip(1, 1, 100, 1000, false)],
    ));
    state.apply_command(RippleEditCommand::DeleteRange {
        anchor_track: RippleTrackId(1),
        range: SampleSpan {
            start_samples: 300,
            len_samples: 400,
        },
    })?;
    assert_eq!(clip_start(&state, 1, 1)?, 100);
    assert_eq!(clip_len(&state, 1, 1)?, 600);
    Ok(())
}

#[test]
fn slip_trim_end_updates_length_fades_and_downstream() -> Result<(), RippleEditError> {
    let mut state = base_three_track_state(RippleScope::SingleTrack);
    state.apply_command(RippleEditCommand::SlipTrimEnd {
        track_id: RippleTrackId(1),
        clip_id: RippleClipId(101),
        delta_samples: 300,
    })?;
    assert_eq!(clip_len(&state, 1, 101)?, 1300);
    assert_eq!(clip_start(&state, 1, 102)?, 2300);
    state.apply_command(RippleEditCommand::SlipTrimEnd {
        track_id: RippleTrackId(1),
        clip_id: RippleClipId(101),
        delta_samples: -1250,
    })?;
    let trimmed = state
        .tracks
        .get(&RippleTrackId(1))
        .ok_or(RippleEditError::TrackNotFound(RippleTrackId(1)))?
        .clips
        .get(&RippleClipId(101))
        .ok_or(RippleEditError::ClipNotFound(RippleClipId(101)))?;
    assert_eq!(trimmed.span.len_samples, 50);
    assert_eq!(trimmed.fade_in_samples, 50);
    assert_eq!(trimmed.fade_out_samples, 50);
    assert_eq!(clip_start(&state, 1, 102)?, 1050);
    Ok(())
}

#[test]
fn move_clip_with_ripple_and_off_modes() -> Result<(), RippleEditError> {
    let mut state = base_three_track_state(RippleScope::Off);
    state.apply_command(RippleEditCommand::MoveClip {
        track_id: RippleTrackId(1),
        clip_id: RippleClipId(101),
        new_start_samples: 500,
    })?;
    assert_eq!(clip_start(&state, 1, 101)?, 500);
    assert_eq!(clip_start(&state, 1, 102)?, 2000);

    state.set_scope(RippleScope::SingleTrack);
    state.apply_command(RippleEditCommand::MoveClip {
        track_id: RippleTrackId(1),
        clip_id: RippleClipId(101),
        new_start_samples: 800,
    })?;
    assert_eq!(clip_start(&state, 1, 101)?, 800);
    assert_eq!(clip_start(&state, 1, 102)?, 2300);
    Ok(())
}

#[test]
fn split_clip_at_creates_right_clip_and_undoes_cleanly() -> Result<(), RippleEditError> {
    let mut state = base_three_track_state(RippleScope::SingleTrack);
    let before_json = state.to_json_value()?;
    state.apply_command(RippleEditCommand::SplitClipAt {
        track_id: RippleTrackId(1),
        clip_id: RippleClipId(101),
        split_at_samples: 400,
        right_clip_id: RippleClipId(103),
    })?;
    assert_eq!(clip_start(&state, 1, 101)?, 0);
    assert_eq!(clip_len(&state, 1, 101)?, 400);
    assert_eq!(clip_start(&state, 1, 103)?, 400);
    assert_eq!(clip_len(&state, 1, 103)?, 600);
    state.validate_no_overlaps()?;

    state.undo_last()?;
    let after_json = state.to_json_value()?;
    assert_eq!(before_json, after_json);
    Ok(())
}

#[test]
fn locked_clip_rejects_edit_atomically() -> Result<(), RippleEditError> {
    let mut state = RippleModelState::new(RippleScope::AllUnlockedTracks);
    state.upsert_track(make_track(
        1,
        None,
        false,
        vec![make_clip(1, 1, 2000, 500, false)],
    ));
    state.upsert_track(make_track(
        2,
        None,
        false,
        vec![make_clip(2, 2, 2000, 500, true)],
    ));
    let before = state.clone();
    let res = state.apply_command(RippleEditCommand::InsertGap {
        anchor_track: RippleTrackId(1),
        at_samples: 1000,
        gap_samples: 500,
    });
    assert_eq!(res, Err(RippleEditError::ClipLocked(RippleClipId(2))));
    assert_eq!(state, before);
    Ok(())
}

#[test]
fn split_validation_and_duplicate_clip_id_errors() {
    let mut state = base_three_track_state(RippleScope::SingleTrack);
    let err_left = state.apply_command(RippleEditCommand::SplitClipAt {
        track_id: RippleTrackId(1),
        clip_id: RippleClipId(101),
        split_at_samples: 0,
        right_clip_id: RippleClipId(999),
    });
    assert_eq!(err_left, Err(RippleEditError::SplitOutOfBounds(0)));

    let err_right = state.apply_command(RippleEditCommand::SplitClipAt {
        track_id: RippleTrackId(1),
        clip_id: RippleClipId(101),
        split_at_samples: 1000,
        right_clip_id: RippleClipId(999),
    });
    assert_eq!(err_right, Err(RippleEditError::SplitOutOfBounds(1000)));

    let err_dup = state.apply_command(RippleEditCommand::SplitClipAt {
        track_id: RippleTrackId(1),
        clip_id: RippleClipId(101),
        split_at_samples: 500,
        right_clip_id: RippleClipId(201),
    });
    assert_eq!(
        err_dup,
        Err(RippleEditError::DuplicateClipId(RippleClipId(201)))
    );
}

#[test]
fn journal_eviction_respects_max_undo_entries() -> Result<(), RippleEditError> {
    let mut state = base_three_track_state(RippleScope::SingleTrack);
    for _ in 0..(MAX_UNDO_JOURNAL_ENTRIES + 10) {
        state.apply_command(RippleEditCommand::InsertGap {
            anchor_track: RippleTrackId(1),
            at_samples: 1500,
            gap_samples: 10,
        })?;
    }
    assert_eq!(state.journal.len(), MAX_UNDO_JOURNAL_ENTRIES);
    Ok(())
}

#[test]
fn fifty_edits_and_fifty_undos_match_initial_bytes() -> Result<(), RippleEditError> {
    let mut state = base_three_track_state(RippleScope::LockedGroup(RippleGroupId(10)));
    let initial_bytes = serde_json::to_vec(&state.to_json_value()?)
        .map_err(|err| RippleEditError::Codec(err.to_string()))?;

    for idx in 0_u64..50 {
        let cmd = match idx % 5 {
            0 => RippleEditCommand::InsertGap {
                anchor_track: RippleTrackId(1),
                at_samples: 1500,
                gap_samples: 20,
            },
            1 => RippleEditCommand::SlipTrimEnd {
                track_id: RippleTrackId(1),
                clip_id: RippleClipId(101),
                delta_samples: 15,
            },
            2 => RippleEditCommand::MoveClip {
                track_id: RippleTrackId(1),
                clip_id: RippleClipId(101),
                new_start_samples: 10 + (idx % 4) * 5,
            },
            3 => RippleEditCommand::SplitClipAt {
                track_id: RippleTrackId(2),
                clip_id: RippleClipId(201),
                split_at_samples: 1000 - (idx + 1) * 10,
                right_clip_id: RippleClipId(10_000 + idx),
            },
            _ => RippleEditCommand::DeleteRange {
                anchor_track: RippleTrackId(1),
                range: SampleSpan {
                    start_samples: 1200,
                    len_samples: 10,
                },
            },
        };
        state.apply_command(cmd)?;
    }
    assert_eq!(state.journal.len(), 50);

    for _ in 0..50 {
        state.undo_last()?;
    }
    assert!(state.journal.is_empty());
    assert_eq!(state.undo_last(), Err(RippleEditError::EmptyJournal));

    let restored_bytes = serde_json::to_vec(&state.to_json_value()?)
        .map_err(|err| RippleEditError::Codec(err.to_string()))?;
    assert_eq!(initial_bytes, restored_bytes);
    Ok(())
}

#[test]
fn json_roundtrip_and_schema_mismatch_error() -> Result<(), RippleEditError> {
    let mut state = base_three_track_state(RippleScope::AllUnlockedTracks);
    state.apply_command(RippleEditCommand::InsertGap {
        anchor_track: RippleTrackId(1),
        at_samples: 1500,
        gap_samples: 128,
    })?;
    let json = state.to_json_value()?;
    assert_eq!(
        json.get("schema").and_then(serde_json::Value::as_str),
        Some(RIPPLE_MODEL_SCHEMA_KEY)
    );
    let decoded = RippleModelState::from_json_value(&json)?;
    assert_eq!(decoded, state);

    let mut wrong_schema = json;
    if let Some(obj) = wrong_schema.as_object_mut() {
        obj.insert(
            "schema".to_string(),
            serde_json::Value::String("unknown_schema".to_string()),
        );
    }
    let err = RippleModelState::from_json_value(&wrong_schema);
    assert!(matches!(err, Err(RippleEditError::Codec(_))));
    Ok(())
}

#[test]
fn overlap_detection_and_sample_overflow_protection() {
    let mut overlap_state = RippleModelState::new(RippleScope::SingleTrack);
    overlap_state.upsert_track(make_track(
        1,
        None,
        false,
        vec![
            make_clip(1, 1, 0, 1000, false),
            make_clip(2, 1, 900, 500, false),
        ],
    ));
    assert_eq!(
        overlap_state.validate_no_overlaps(),
        Err(RippleEditError::InvalidRange {
            start: 900,
            len: 100
        })
    );

    let mut overflow_state = RippleModelState::new(RippleScope::SingleTrack);
    overflow_state.upsert_track(make_track(
        1,
        None,
        false,
        vec![make_clip(1, 1, u64::MAX - 50, 40, false)],
    ));
    let err = overflow_state.apply_command(RippleEditCommand::InsertGap {
        anchor_track: RippleTrackId(1),
        at_samples: 0,
        gap_samples: 100,
    });
    assert_eq!(err, Err(RippleEditError::SampleOverflow));
}

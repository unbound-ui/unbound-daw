use std::collections::BTreeMap;

use crate::id::TrackId;

use super::{
    DEFAULT_BREATH_GAIN_DB, DEFAULT_CROSSFADE_MS, DEFAULT_SIBILANCE_GAIN_DB,
    VOCAL_ALIGN_COMPING_EXT_KEY, VocalAlignCompGroup, VocalAlignTrackConfig, VocalAuditionMode,
    VocalCleanSegmentOverride, VocalGroupId, VocalSegmentId, VocalSegmentKind,
    VocalWorkbenchCommand, VocalWorkbenchError, VocalWorkbenchHistory, VocalWorkbenchState,
    WarpAnchorPoint, crossfade_ms_to_frames, decode_vocal_workbench_json,
    effective_clean_gain_linear, encode_vocal_workbench_json, load_from_extra_fields,
    remove_from_extra_fields, store_in_extra_fields, summarize_clean_segment_counts,
    upsert_clean_segment, validate_swipe_regions, validate_workbench_state,
};

fn build_fixture_state() -> Result<VocalWorkbenchState, VocalWorkbenchError> {
    let group_id = VocalGroupId(10);
    let guide_track = TrackId::new(1);
    let dub_track_a = TrackId::new(2);
    let dub_track_b = TrackId::new(3);

    let mut group =
        VocalAlignCompGroup::new(group_id, "主唱与叠唱组".to_owned(), 48_000, guide_track)?;

    let mut cfg_a = VocalAlignTrackConfig::new(dub_track_a);
    cfg_a.upsert_anchor(WarpAnchorPoint {
        guide_frame: 0,
        dub_frame: 0,
        is_transient_locked: true,
    })?;
    cfg_a.upsert_anchor(WarpAnchorPoint {
        guide_frame: 24_000,
        dub_frame: 24_480,
        is_transient_locked: false,
    })?;
    cfg_a.upsert_anchor(WarpAnchorPoint {
        guide_frame: 48_000,
        dub_frame: 47_520,
        is_transient_locked: true,
    })?;
    group.add_align_track(cfg_a)?;

    let cfg_b = VocalAlignTrackConfig::new(dub_track_b);
    group.add_align_track(cfg_b)?;

    for lane_idx in 0..4usize {
        let mut take_ids = BTreeMap::new();
        take_ids.insert(guide_track, (lane_idx as u64) * 10 + 1);
        take_ids.insert(dub_track_a, (lane_idx as u64) * 10 + 2);
        take_ids.insert(dub_track_b, (lane_idx as u64) * 10 + 3);
        let label = format!("录制轨 {}", lane_idx + 1);
        group.add_take_lane(label, 0, 240_000, take_ids)?;
    }

    let mut segs_a = Vec::new();
    upsert_clean_segment(
        &mut segs_a,
        VocalCleanSegmentOverride {
            segment_id: VocalSegmentId(101),
            kind: VocalSegmentKind::Breath,
            start_frame: 1_000,
            end_frame: 4_000,
            gain_db: DEFAULT_BREATH_GAIN_DB,
            bypassed: false,
        },
    )?;
    upsert_clean_segment(
        &mut segs_a,
        VocalCleanSegmentOverride {
            segment_id: VocalSegmentId(102),
            kind: VocalSegmentKind::Vowel,
            start_frame: 4_000,
            end_frame: 18_000,
            gain_db: 0.0,
            bypassed: false,
        },
    )?;
    upsert_clean_segment(
        &mut segs_a,
        VocalCleanSegmentOverride {
            segment_id: VocalSegmentId(103),
            kind: VocalSegmentKind::Sibilance,
            start_frame: 18_000,
            end_frame: 20_500,
            gain_db: DEFAULT_SIBILANCE_GAIN_DB,
            bypassed: false,
        },
    )?;
    group.clean_segments.insert(dub_track_a, segs_a);

    let mut state = VocalWorkbenchState::new();
    state.insert_group(group)?;
    Ok(state)
}

#[test]
fn test_200_mixed_commands_invariants_and_full_undo_redo_exact() -> Result<(), VocalWorkbenchError>
{
    let mut state = build_fixture_state()?;
    let initial_state = state.clone();
    let mut history = VocalWorkbenchHistory::with_capacity(256);

    let group_id = VocalGroupId(10);
    let dub_track_a = TrackId::new(2);
    let dub_track_b = TrackId::new(3);

    let modes = [
        VocalAuditionMode::CompResult,
        VocalAuditionMode::RawUnaligned,
        VocalAuditionMode::GuideSolo,
        VocalAuditionMode::SelectedTakeSolo,
        VocalAuditionMode::BypassClean,
    ];

    for step in 0u64..200u64 {
        let cmd = match step % 6 {
            0 => {
                let start = (step * 7919) % 180_000;
                let span = 200 + ((step * 3571) % 24_000);
                let lane = (step as usize) % 4;
                VocalWorkbenchCommand::QuickSwipeSelect {
                    group_id,
                    take_lane_index: lane,
                    start_frame: start,
                    end_frame: start + span,
                    linked_all_tracks: step % 12 == 0,
                }
            }
            1 => {
                let candidate = state.groups.get(&group_id).and_then(|g| {
                    g.swipe_regions.iter().enumerate().find_map(|(i, r)| {
                        if r.frame_len() >= 100 && i + 1 < g.swipe_regions.len() {
                            Some((r.region_id, r.start_frame + r.frame_len() / 2))
                        } else {
                            None
                        }
                    })
                });
                if let Some((region_id, new_boundary_frame)) = candidate {
                    VocalWorkbenchCommand::MoveSwipeBoundary {
                        group_id,
                        region_id,
                        new_boundary_frame,
                        is_right_edge: true,
                    }
                } else {
                    VocalWorkbenchCommand::QuickSwipeSelect {
                        group_id,
                        take_lane_index: ((step + 1) as usize) % 4,
                        start_frame: 10_000 + (step % 50) * 500,
                        end_frame: 25_000 + (step % 50) * 500,
                        linked_all_tracks: true,
                    }
                }
            }
            2 => {
                let ratio = ((step % 11) as f32) / 10.0;
                VocalWorkbenchCommand::SetAlignParams {
                    group_id,
                    track_id: if step % 2 == 0 {
                        dub_track_a
                    } else {
                        dub_track_b
                    },
                    time_tightness: ratio,
                    pitch_tightness: 1.0 - ratio,
                    formant_preserve: 0.5 + ratio * 0.5,
                }
            }
            3 => {
                let gain_db = -36.0 + ((step % 42) as f32);
                VocalWorkbenchCommand::SetSegmentGain {
                    group_id,
                    track_id: dub_track_a,
                    segment_id: if step % 2 == 0 {
                        VocalSegmentId(101)
                    } else {
                        VocalSegmentId(103)
                    },
                    gain_db,
                    bypassed: step % 4 == 0,
                }
            }
            4 => VocalWorkbenchCommand::SetAuditionMode {
                mode: modes[(step as usize) % modes.len()],
            },
            _ => {
                let start = (step * 1009) % 150_000;
                VocalWorkbenchCommand::BatchTransaction {
                    label: "批量对齐与划选".to_owned(),
                    commands: vec![
                        VocalWorkbenchCommand::QuickSwipeSelect {
                            group_id,
                            take_lane_index: ((step + 2) as usize) % 4,
                            start_frame: start,
                            end_frame: start + 12_000,
                            linked_all_tracks: true,
                        },
                        VocalWorkbenchCommand::SetAlignParams {
                            group_id,
                            track_id: dub_track_a,
                            time_tightness: 0.9,
                            pitch_tightness: 0.25,
                            formant_preserve: 0.95,
                        },
                        VocalWorkbenchCommand::SetAuditionMode {
                            mode: VocalAuditionMode::CompResult,
                        },
                    ],
                }
            }
        };

        let rev = history.apply(&mut state, cmd)?;
        assert_eq!(rev, step + 1);
        assert_eq!(state.revision, step + 1);
        validate_workbench_state(&state)?;

        let Some(group) = state.groups.get(&group_id) else {
            return Err(VocalWorkbenchError::GroupNotFound(group_id));
        };
        validate_swipe_regions(group_id, &group.swipe_regions, group.take_lanes.len())?;
        for (idx, region) in group.swipe_regions.iter().enumerate() {
            let len = region.frame_len();
            assert!(len > 0);
            assert!(u64::from(region.left_fade_frames) * 2 <= len);
            assert!(u64::from(region.right_fade_frames) * 2 <= len);
            if idx + 1 < group.swipe_regions.len() {
                let next = &group.swipe_regions[idx + 1];
                assert_eq!(region.end_frame, next.start_frame);
                assert_eq!(region.right_fade_frames, next.left_fade_frames);
            }
        }
    }

    let final_state = state.clone();
    assert_eq!(history.undo_len(), 200);
    assert_eq!(history.redo_len(), 0);

    for _ in 0..200 {
        let undone = history.undo(&mut state)?;
        assert!(undone);
    }
    assert!(!history.undo(&mut state)?);
    assert_eq!(state, initial_state);
    assert_eq!(history.undo_len(), 0);
    assert_eq!(history.redo_len(), 200);

    for _ in 0..200 {
        let redone = history.redo(&mut state)?;
        assert!(redone);
    }
    assert!(!history.redo(&mut state)?);
    assert_eq!(state, final_state);
    Ok(())
}

#[test]
fn test_crossfade_clamping_for_short_regions_and_boundary_moves() -> Result<(), VocalWorkbenchError>
{
    let mut state = build_fixture_state()?;
    let mut history = VocalWorkbenchHistory::new();
    let group_id = VocalGroupId(10);

    assert_eq!(crossfade_ms_to_frames(48_000, DEFAULT_CROSSFADE_MS), 480);

    history.apply(
        &mut state,
        VocalWorkbenchCommand::QuickSwipeSelect {
            group_id,
            take_lane_index: 0,
            start_frame: 0,
            end_frame: 10_000,
            linked_all_tracks: true,
        },
    )?;

    history.apply(
        &mut state,
        VocalWorkbenchCommand::QuickSwipeSelect {
            group_id,
            take_lane_index: 1,
            start_frame: 5_000,
            end_frame: 5_010,
            linked_all_tracks: true,
        },
    )?;

    let Some(group) = state.groups.get(&group_id) else {
        return Err(VocalWorkbenchError::GroupNotFound(group_id));
    };
    assert_eq!(group.swipe_regions.len(), 3);
    assert_eq!(group.swipe_regions[0].start_frame, 0);
    assert_eq!(group.swipe_regions[0].end_frame, 5_000);
    assert_eq!(group.swipe_regions[1].start_frame, 5_000);
    assert_eq!(group.swipe_regions[1].end_frame, 5_010);
    assert_eq!(group.swipe_regions[2].start_frame, 5_010);
    assert_eq!(group.swipe_regions[2].end_frame, 10_000);

    assert_eq!(group.swipe_regions[1].left_fade_frames, 5);
    assert_eq!(group.swipe_regions[1].right_fade_frames, 5);
    assert_eq!(group.swipe_regions[0].right_fade_frames, 5);
    assert_eq!(group.swipe_regions[2].left_fade_frames, 5);

    let mid_id = group.swipe_regions[1].region_id;
    history.apply(
        &mut state,
        VocalWorkbenchCommand::MoveSwipeBoundary {
            group_id,
            region_id: mid_id,
            new_boundary_frame: 5_002,
            is_right_edge: true,
        },
    )?;

    let Some(group_after) = state.groups.get(&group_id) else {
        return Err(VocalWorkbenchError::GroupNotFound(group_id));
    };
    assert_eq!(group_after.swipe_regions[1].frame_len(), 2);
    assert_eq!(group_after.swipe_regions[1].left_fade_frames, 1);
    assert_eq!(group_after.swipe_regions[1].right_fade_frames, 1);

    let err = history.apply(
        &mut state,
        VocalWorkbenchCommand::MoveSwipeBoundary {
            group_id,
            region_id: mid_id,
            new_boundary_frame: 5_000,
            is_right_edge: true,
        },
    );
    assert!(matches!(
        err,
        Err(VocalWorkbenchError::BoundaryOutOfBounds { .. })
    ));
    Ok(())
}

#[test]
fn test_atomic_batch_transaction_rollback_on_failure() -> Result<(), VocalWorkbenchError> {
    let mut state = build_fixture_state()?;
    let snapshot = state.clone();
    let mut history = VocalWorkbenchHistory::new();
    let group_id = VocalGroupId(10);
    let dub_track_a = TrackId::new(2);

    let err = history.apply(
        &mut state,
        VocalWorkbenchCommand::BatchTransaction {
            label: "应整体回滚的事务".to_owned(),
            commands: vec![
                VocalWorkbenchCommand::SetAuditionMode {
                    mode: VocalAuditionMode::GuideSolo,
                },
                VocalWorkbenchCommand::QuickSwipeSelect {
                    group_id,
                    take_lane_index: 2,
                    start_frame: 1_000,
                    end_frame: 9_000,
                    linked_all_tracks: true,
                },
                VocalWorkbenchCommand::SetAlignParams {
                    group_id,
                    track_id: dub_track_a,
                    time_tightness: 1.5,
                    pitch_tightness: 0.0,
                    formant_preserve: 1.0,
                },
            ],
        },
    );

    assert!(matches!(
        err,
        Err(VocalWorkbenchError::InvalidParameter {
            field: "time_tightness",
            ..
        })
    ));
    assert_eq!(state, snapshot);
    assert!(!history.can_undo());
    Ok(())
}

#[test]
fn test_align_anchors_monotonic_and_interpolation() -> Result<(), VocalWorkbenchError> {
    let mut cfg = VocalAlignTrackConfig::new(TrackId::new(9));
    cfg.set_params(0.5, 0.25, 1.0)?;
    cfg.upsert_anchor(WarpAnchorPoint {
        guide_frame: 1_000,
        dub_frame: 1_200,
        is_transient_locked: true,
    })?;
    cfg.upsert_anchor(WarpAnchorPoint {
        guide_frame: 2_000,
        dub_frame: 2_400,
        is_transient_locked: false,
    })?;

    assert_eq!(cfg.transient_locked_anchor_count(), 1);
    let mapped = cfg.evaluate_dub_frame(1_500);
    assert!((mapped - 1_650.0).abs() <= 1e-6);

    let non_mono = cfg.upsert_anchor(WarpAnchorPoint {
        guide_frame: 1_500,
        dub_frame: 1_100,
        is_transient_locked: false,
    });
    assert!(matches!(
        non_mono,
        Err(VocalWorkbenchError::NonMonotonicAnchors { .. })
    ));

    assert!(cfg.remove_anchor(1_000));
    assert!(!cfg.remove_anchor(9_999));

    let nan_err = cfg.set_params(f32::NAN, 0.0, 1.0);
    assert!(matches!(
        nan_err,
        Err(VocalWorkbenchError::InvalidParameter { .. })
    ));
    Ok(())
}

#[test]
fn test_clean_segments_overlap_gain_and_summary() -> Result<(), VocalWorkbenchError> {
    let mut segments = Vec::new();
    let breath = VocalCleanSegmentOverride {
        segment_id: VocalSegmentId(1),
        kind: VocalSegmentKind::Breath,
        start_frame: 100,
        end_frame: 500,
        gain_db: -12.0,
        bypassed: false,
    };
    let sibilance = VocalCleanSegmentOverride {
        segment_id: VocalSegmentId(2),
        kind: VocalSegmentKind::Sibilance,
        start_frame: 600,
        end_frame: 900,
        gain_db: -6.0,
        bypassed: true,
    };
    upsert_clean_segment(&mut segments, sibilance.clone())?;
    upsert_clean_segment(&mut segments, breath.clone())?;

    assert_eq!(segments[0].segment_id, VocalSegmentId(1));
    assert_eq!(segments[1].segment_id, VocalSegmentId(2));

    let overlap_err = upsert_clean_segment(
        &mut segments,
        VocalCleanSegmentOverride {
            segment_id: VocalSegmentId(3),
            kind: VocalSegmentKind::Vowel,
            start_frame: 400,
            end_frame: 700,
            gain_db: 0.0,
            bypassed: false,
        },
    );
    assert!(matches!(
        overlap_err,
        Err(VocalWorkbenchError::OverlappingCleanSegments { .. })
    ));

    let breath_lin = effective_clean_gain_linear(&breath);
    assert!((breath_lin - 10.0_f32.powf(-12.0 / 20.0)).abs() <= 1e-6);
    assert!((effective_clean_gain_linear(&sibilance) - 1.0).abs() <= 1e-6);

    let counts = summarize_clean_segment_counts(&segments);
    assert_eq!(counts.get(&VocalSegmentKind::Breath), Some(&1));
    assert_eq!(counts.get(&VocalSegmentKind::Sibilance), Some(&1));
    assert_eq!(VocalSegmentKind::Breath.display_label_zh(), "呼吸音");
    assert_eq!(VocalAuditionMode::CompResult.display_label_zh(), "拼接结果");
    Ok(())
}

#[test]
fn test_deterministic_json_and_extra_fields_roundtrip() -> Result<(), VocalWorkbenchError> {
    assert_eq!(VOCAL_ALIGN_COMPING_EXT_KEY, "vocal_align_comping_v1");

    let mut state = build_fixture_state()?;
    let mut history = VocalWorkbenchHistory::new();
    history.apply(
        &mut state,
        VocalWorkbenchCommand::QuickSwipeSelect {
            group_id: VocalGroupId(10),
            take_lane_index: 1,
            start_frame: 0,
            end_frame: 48_000,
            linked_all_tracks: true,
        },
    )?;

    let json_a = encode_vocal_workbench_json(&state)?;
    let json_b = encode_vocal_workbench_json(&state)?;
    assert_eq!(json_a, json_b);

    let decoded = decode_vocal_workbench_json(&json_a)?;
    assert_eq!(decoded, state);

    let mut extra_fields = BTreeMap::new();
    assert_eq!(load_from_extra_fields(&extra_fields)?, None);

    store_in_extra_fields(&mut extra_fields, &state)?;
    assert!(extra_fields.contains_key(VOCAL_ALIGN_COMPING_EXT_KEY));

    let loaded = load_from_extra_fields(&extra_fields)?;
    assert_eq!(loaded, Some(state));

    assert!(remove_from_extra_fields(&mut extra_fields));
    assert_eq!(load_from_extra_fields(&extra_fields)?, None);
    Ok(())
}

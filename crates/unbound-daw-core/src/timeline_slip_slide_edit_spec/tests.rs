use super::*;

fn sample_clip(
    clip_id: u64,
    timeline_start_samples: i64,
    duration_samples: i64,
    source_offset_samples: i64,
    source_total_samples: i64,
) -> TimelineClip {
    TimelineClip {
        clip_id,
        source_id: clip_id,
        timeline_start_samples,
        duration_samples,
        source_offset_samples,
        source_total_samples,
        fade_in_samples: 0,
        fade_out_samples: 0,
        locked: false,
        loop_enabled: false,
        sync_point_offset_samples: None,
    }
}

#[test]
fn slip_within_handles_updates_source_offset_only() -> Result<(), SlipSlideError> {
    let config = SlipSlideConfig::default();
    let clip = sample_clip(1, 2_000, 1_000, 500, 3_000);
    let res = evaluate_slip_edit(&clip, 400, &config)?;
    assert_eq!(res.applied_delta_samples, 400);
    assert_eq!(res.old_source_offset_samples, 500);
    assert_eq!(res.new_source_offset_samples, 900);
    assert_eq!(res.remaining_left_handle_samples, 900);
    assert_eq!(res.remaining_right_handle_samples, 1_100);
    assert_eq!(res.updated_clip.timeline_start_samples, 2_000);
    assert_eq!(res.updated_clip.duration_samples, 1_000);
    assert!(!res.clamped);
    assert!(!res.wrapped);
    Ok(())
}

#[test]
fn slip_clamps_to_left_and_right_source_bounds() -> Result<(), SlipSlideError> {
    let config = SlipSlideConfig::default();
    let clip = sample_clip(1, 0, 1_000, 300, 2_000);
    let left = evaluate_slip_edit(&clip, -900, &config)?;
    assert_eq!(left.applied_delta_samples, -300);
    assert_eq!(left.new_source_offset_samples, 0);
    assert!(left.clamped);
    assert_eq!(left.clamp_reason, Some(SlipClampReason::LeftSourceBoundary));

    let right = evaluate_slip_edit(&clip, 1_500, &config)?;
    assert_eq!(right.applied_delta_samples, 700);
    assert_eq!(right.new_source_offset_samples, 1_000);
    assert!(right.clamped);
    assert_eq!(
        right.clamp_reason,
        Some(SlipClampReason::RightSourceBoundary)
    );
    Ok(())
}

#[test]
fn slip_rejects_out_of_bounds_when_clamping_disabled() {
    let config = SlipSlideConfig {
        clamp_to_bounds: false,
        ..SlipSlideConfig::default()
    };
    let clip = sample_clip(2, 0, 1_000, 200, 1_500);
    let err = evaluate_slip_edit(&clip, 500, &config);
    assert_eq!(
        err,
        Err(SlipSlideError::SlipExceedsSourceBounds {
            clip_id: 2,
            requested_delta_samples: 500,
            min_delta_samples: -200,
            max_delta_samples: 300,
        })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("源媒体边界"));
    }
}

#[test]
fn slip_wraps_for_looped_clip() -> Result<(), SlipSlideError> {
    let config = SlipSlideConfig::default();
    let mut clip = sample_clip(3, 0, 1_000, 100, 1_000);
    clip.loop_enabled = true;
    let res = evaluate_slip_edit(&clip, -250, &config)?;
    assert!(res.wrapped);
    assert_eq!(res.new_source_offset_samples, 850);
    Ok(())
}

#[test]
fn slip_rejects_locked_clip() {
    let config = SlipSlideConfig::default();
    let mut clip = sample_clip(4, 0, 500, 100, 2_000);
    clip.locked = true;
    let err = evaluate_slip_edit(&clip, 50, &config);
    assert_eq!(err, Err(SlipSlideError::ClipLocked { clip_id: 4 }));
}

#[test]
fn slide_trim_and_extend_abutting_left_and_right() -> Result<(), SlipSlideError> {
    let config = SlipSlideConfig::default();
    let left = sample_clip(1, 0, 1_000, 200, 3_000);
    let mid = sample_clip(2, 1_000, 1_000, 500, 3_000);
    let right = sample_clip(3, 2_000, 1_000, 600, 3_000);
    let track = vec![left, mid, right];

    let (after_left, res_left) = apply_slide_edit_to_track(
        &track,
        2,
        -300,
        SlideNeighborMode::TrimAndExtendAbutting,
        &config,
    )?;
    assert_eq!(res_left.applied_delta_samples, -300);
    assert_eq!(after_left[0].duration_samples, 700);
    assert_eq!(after_left[1].timeline_start_samples, 700);
    assert_eq!(after_left[2].timeline_start_samples, 1_700);
    assert_eq!(after_left[2].duration_samples, 1_300);
    assert_eq!(after_left[2].source_offset_samples, 300);

    let (after_right, res_right) = apply_slide_edit_to_track(
        &track,
        2,
        400,
        SlideNeighborMode::TrimAndExtendAbutting,
        &config,
    )?;
    assert_eq!(res_right.applied_delta_samples, 400);
    assert_eq!(after_right[0].duration_samples, 1_400);
    assert_eq!(after_right[1].timeline_start_samples, 1_400);
    assert_eq!(after_right[2].timeline_start_samples, 2_400);
    assert_eq!(after_right[2].duration_samples, 600);
    assert_eq!(after_right[2].source_offset_samples, 1_000);
    Ok(())
}

#[test]
fn slide_bounded_by_neighbor_media_handle() -> Result<(), SlipSlideError> {
    let config = SlipSlideConfig::default();
    let left = sample_clip(1, 0, 1_000, 0, 1_150);
    let mid = sample_clip(2, 1_000, 1_000, 500, 3_000);
    let right = sample_clip(3, 2_000, 1_000, 120, 3_000);
    let track = vec![left, mid, right];

    let bounds =
        compute_slide_bounds(&track, 2, SlideNeighborMode::TrimAndExtendAbutting, &config)?;
    assert_eq!(bounds.min_delta_samples, -120);
    assert_eq!(bounds.left_cause, SlideBoundCause::NeighborLeftMediaHandle);
    assert_eq!(bounds.max_delta_samples, 150);
    assert_eq!(
        bounds.right_cause,
        SlideBoundCause::NeighborRightMediaHandle
    );
    Ok(())
}

#[test]
fn slide_clamps_neighbor_fade_on_trim_and_emits_crossfade() -> Result<(), SlipSlideError> {
    let config = SlipSlideConfig {
        default_crossfade_samples: 128,
        ..SlipSlideConfig::default()
    };
    let mut left = sample_clip(1, 0, 1_000, 0, 2_000);
    left.fade_in_samples = 400;
    left.fade_out_samples = 500;
    let mid = sample_clip(2, 1_000, 1_000, 500, 3_000);
    let track = vec![left, mid];

    let (updated, res) =
        apply_slide_edit_to_track(&track, 2, -500, SlideNeighborMode::TrimOnly, &config)?;
    assert_eq!(updated[0].duration_samples, 500);
    assert!(updated[0].fade_in_samples + updated[0].fade_out_samples <= 500);
    assert!(
        res.warnings
            .iter()
            .any(|w| matches!(w, SlipSlideWarning::FadeClamped { clip_id: 1, .. }))
    );
    assert!(res.warnings.iter().any(|w| matches!(
        w,
        SlipSlideWarning::CrossfadeAdjusted {
            left_clip_id: 1,
            right_clip_id: 2,
            crossfade_samples: 128,
        }
    )));
    Ok(())
}

#[test]
fn slide_rejects_when_blocked_and_clamping_disabled() {
    let config = SlipSlideConfig {
        clamp_to_bounds: false,
        ..SlipSlideConfig::default()
    };
    let mut left = sample_clip(1, 0, 1_000, 0, 2_000);
    left.locked = true;
    let mid = sample_clip(2, 1_000, 1_000, 0, 2_000);
    let err = evaluate_slide_edit(&[left, mid], 2, -100, SlideNeighborMode::TrimOnly, &config);
    assert_eq!(
        err,
        Err(SlipSlideError::SlideBlocked {
            clip_id: 2,
            requested_delta_samples: -100,
            min_delta_samples: 0,
            max_delta_samples: config.max_timeline_samples - 2_000,
            cause: SlideBoundCause::NeighborLocked,
        })
    );
}

#[test]
fn slide_no_neighbor_adjust_allows_overlap_when_configured() -> Result<(), SlipSlideError> {
    let config = SlipSlideConfig {
        allow_overlap_on_slide: true,
        ..SlipSlideConfig::default()
    };
    let left = sample_clip(1, 0, 1_000, 0, 2_000);
    let mid = sample_clip(2, 1_000, 1_000, 0, 2_000);
    let res = evaluate_slide_edit(
        &[left, mid],
        2,
        -200,
        SlideNeighborMode::NoNeighborAdjust,
        &config,
    )?;
    assert_eq!(res.applied_delta_samples, -200);
    assert!(res.left_adjustment.is_none());
    assert!(res.warnings.iter().any(|w| matches!(
        w,
        SlipSlideWarning::OverlapCreated {
            target_clip_id: 2,
            neighbor_clip_id: 1,
            overlap_samples: 200,
        }
    )));
    Ok(())
}

#[test]
fn track_validation_detects_overlap_and_duplicate_id() {
    let config = SlipSlideConfig::default();
    let a = sample_clip(1, 0, 1_000, 0, 2_000);
    let b = sample_clip(2, 900, 500, 0, 2_000);
    assert_eq!(
        validate_and_sort_track(&[a.clone(), b], &config),
        Err(SlipSlideError::OverlappingTrackClips {
            left_clip_id: 1,
            right_clip_id: 2,
        })
    );
    let dup = sample_clip(1, 2_000, 500, 0, 2_000);
    assert_eq!(
        validate_and_sort_track(&[a, dup], &config),
        Err(SlipSlideError::DuplicateClipId { clip_id: 1 })
    );
}

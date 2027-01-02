use super::{
    SlipBoundaryMode, SlipClampReason, SlipClipState, SlipEditEngine, SlipEditError,
    SlipEditRequest, SlipLoopWindow, SlipSourceBounds, evaluate_slip_edit,
};

fn sample_clip(clip_id: u64, track_id: u64) -> SlipClipState {
    SlipClipState {
        clip_id,
        track_id,
        timeline_start_frame: 48_000,
        timeline_duration_frames: 2_000,
        source_offset_frames: 3_000,
        bounds: SlipSourceBounds {
            source_start_frame: 0,
            source_end_frame: 10_000,
            min_trim_margin_frames: 500,
        },
        loop_window: SlipLoopWindow {
            enabled: true,
            loop_start_frame: 2_000,
            loop_end_frame: 6_000,
            sync_phase_on_slip: true,
        },
        locked: false,
    }
}

#[test]
fn slip_within_bounds_shifts_offset_and_syncs_loop_start() {
    let clip = sample_clip(1, 10);
    let req = SlipEditRequest {
        clip_id: 1,
        delta_frames: 500,
        boundary_mode: SlipBoundaryMode::ClampToSourceBounds,
        preserve_loop_length: true,
    };
    let outcome = match evaluate_slip_edit(&clip, &req) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err, SlipEditError::Overflow);
            return;
        }
    };
    assert_eq!(outcome.previous_offset_frames, 3_000);
    assert_eq!(outcome.applied_offset_frames, 3_500);
    assert_eq!(outcome.applied_delta_frames, 500);
    assert_eq!(outcome.synced_loop_start_frame, 2_500);
    assert_eq!(outcome.synced_loop_end_frame, 6_500);
    assert_eq!(outcome.clamp_reason, SlipClampReason::WithinBounds);
    assert!(!outcome.was_clamped);
    assert!(outcome.timeline_start_unchanged);
    assert!(outcome.timeline_duration_unchanged);
}

#[test]
fn slip_clamps_to_source_start_and_end_with_trim_margins() {
    let clip = sample_clip(2, 10);
    let left = SlipEditRequest {
        clip_id: 2,
        delta_frames: -9_000,
        boundary_mode: SlipBoundaryMode::ClampToSourceBounds,
        preserve_loop_length: true,
    };
    let left_out = match evaluate_slip_edit(&clip, &left) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(left_out.applied_offset_frames, 500);
    assert_eq!(left_out.applied_delta_frames, -2_500);
    assert_eq!(left_out.clamp_reason, SlipClampReason::ClampedToSourceStart);
    assert_eq!(left_out.synced_loop_start_frame, 500);
    assert_eq!(left_out.synced_loop_end_frame, 4_500);
    assert!(left_out.was_clamped);

    let right = SlipEditRequest {
        clip_id: 2,
        delta_frames: 9_000,
        boundary_mode: SlipBoundaryMode::ClampToSourceBounds,
        preserve_loop_length: true,
    };
    let right_out = match evaluate_slip_edit(&clip, &right) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(right_out.applied_offset_frames, 7_500);
    assert_eq!(right_out.applied_delta_frames, 4_500);
    assert_eq!(right_out.clamp_reason, SlipClampReason::ClampedToSourceEnd);
    assert_eq!(right_out.synced_loop_start_frame, 5_500);
    assert_eq!(right_out.synced_loop_end_frame, 9_500);
    assert!(right_out.was_clamped);
}

#[test]
fn slip_reject_mode_returns_chinese_error_on_out_of_bounds() {
    let clip = sample_clip(3, 11);
    let req = SlipEditRequest {
        clip_id: 3,
        delta_frames: 10_000,
        boundary_mode: SlipBoundaryMode::RejectOutOfBounds,
        preserve_loop_length: true,
    };
    let err = match evaluate_slip_edit(&clip, &req) {
        Ok(_) => {
            assert!(false);
            return;
        }
        Err(e) => e,
    };
    assert_eq!(err, SlipEditError::OffsetOutOfBounds);
    assert!(err.to_string().contains("超出素材源起止边界"));
}

#[test]
fn slip_wrap_around_loop_keeps_offset_inside_loop_window() {
    let clip = sample_clip(4, 12);
    let req = SlipEditRequest {
        clip_id: 4,
        delta_frames: 4_500,
        boundary_mode: SlipBoundaryMode::WrapAroundLoop,
        preserve_loop_length: true,
    };
    let out = match evaluate_slip_edit(&clip, &req) {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(out.applied_offset_frames, 3_500);
    assert_eq!(out.clamp_reason, SlipClampReason::WrappedWithinLoop);
    assert_eq!(out.synced_loop_start_frame, 2_000);
    assert_eq!(out.synced_loop_end_frame, 6_000);
    assert!(out.was_clamped);
}

#[test]
fn engine_batch_undo_and_headroom_queries() {
    let mut engine = SlipEditEngine::new();
    let clip_a = sample_clip(10, 1);
    let mut clip_b = sample_clip(11, 2);
    clip_b.locked = true;
    assert_eq!(engine.register_clip(clip_a), Ok(()));
    assert_eq!(engine.register_clip(clip_b), Ok(()));
    assert_eq!(engine.clip_count(), 2);
    assert_eq!(engine.compute_max_left_slip(10), Ok(2_500));
    assert_eq!(engine.compute_max_right_slip(10), Ok(4_500));

    let requests = [
        SlipEditRequest {
            clip_id: 10,
            delta_frames: 1_000,
            boundary_mode: SlipBoundaryMode::ClampToSourceBounds,
            preserve_loop_length: false,
        },
        SlipEditRequest {
            clip_id: 11,
            delta_frames: 100,
            boundary_mode: SlipBoundaryMode::ClampToSourceBounds,
            preserve_loop_length: true,
        },
        SlipEditRequest {
            clip_id: 99,
            delta_frames: 50,
            boundary_mode: SlipBoundaryMode::ClampToSourceBounds,
            preserve_loop_length: true,
        },
    ];
    let report = engine.apply_batch(&requests);
    assert_eq!(report.applied_count, 1);
    assert_eq!(report.rejected_count, 2);
    assert_eq!(report.clamped_count, 0);
    assert_eq!(report.wrapped_count, 0);
    assert!(report.touched_tracks.contains(&1));
    assert_eq!(report.rejected.get(&11), Some(&SlipEditError::ClipLocked));
    assert_eq!(report.rejected.get(&99), Some(&SlipEditError::ClipNotFound));
    assert_eq!(engine.history_len(), 1);

    let updated = match engine.get_clip(10) {
        Some(value) => value,
        None => {
            assert!(false);
            return;
        }
    };
    assert_eq!(updated.source_offset_frames, 4_000);
    assert_eq!(updated.loop_window.loop_start_frame, 3_000);
    assert_eq!(updated.loop_window.loop_end_frame, 6_000);

    let undone = match engine.undo_last() {
        Ok(value) => value,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(undone.before_offset_frames, 3_000);
    assert_eq!(undone.after_offset_frames, 4_000);
    assert_eq!(engine.history_len(), 0);
    assert_eq!(engine.undo_last(), Err(SlipEditError::EmptyHistory));
}

#[test]
fn validation_rejects_invalid_bounds_and_loop_outside_range() {
    let bad_bounds = SlipSourceBounds::new(100, 100, 0);
    assert_eq!(bad_bounds, Err(SlipEditError::InvalidSourceBounds));

    let bad_margin = SlipSourceBounds::new(0, 100, 50);
    assert_eq!(bad_margin, Err(SlipEditError::TrimMarginExceedsSpan));

    let mut clip = sample_clip(20, 3);
    clip.loop_window = SlipLoopWindow {
        enabled: true,
        loop_start_frame: 200,
        loop_end_frame: 6_000,
        sync_phase_on_slip: true,
    };
    assert_eq!(clip.validate(), Err(SlipEditError::LoopOutsideSourceBounds));

    let mut disabled_clip = sample_clip(21, 3);
    disabled_clip.loop_window = SlipLoopWindow::disabled();
    assert_eq!(disabled_clip.validate(), Ok(()));
    assert_eq!(disabled_clip.loop_window.loop_length_frames(), 0);
}

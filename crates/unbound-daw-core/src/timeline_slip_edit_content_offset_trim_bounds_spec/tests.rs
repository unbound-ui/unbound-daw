use std::collections::BTreeSet;

use super::{
    EditGroupId, FadePreservePolicy, LinkedSlipPolicy, SlipBatchRequest, SlipClampReason,
    SlipClipSpec, SlipEditEngine, SlipEditError, SlipUndoPlan, SourceAssetId, SourceBoundaryMode,
    TimelineClipId, TimelineTrackId,
};

fn sample_clip(clip_id: u64, track_id: u64, offset: u64, duration: u64) -> SlipClipSpec {
    SlipClipSpec {
        clip_id: TimelineClipId(clip_id),
        track_id: TimelineTrackId(track_id),
        source_id: SourceAssetId(100),
        group_id: None,
        timeline_start_frames: 4800,
        timeline_duration_frames: duration,
        source_offset_frames: offset,
        source_total_frames: 48_000,
        loop_start_frames: 0,
        loop_end_frames: 0,
        pre_handle_min_frames: 0,
        post_handle_reserve_frames: 0,
        fade_in_frames: 240,
        fade_out_frames: 240,
        loop_enabled: false,
        track_locked: false,
        track_frozen: false,
        slip_locked: false,
    }
}

fn looping_clip(clip_id: u64, offset: u64, loop_start: u64, loop_end: u64) -> SlipClipSpec {
    SlipClipSpec {
        clip_id: TimelineClipId(clip_id),
        track_id: TimelineTrackId(1),
        source_id: SourceAssetId(200),
        group_id: None,
        timeline_start_frames: 0,
        timeline_duration_frames: 2400,
        source_offset_frames: offset,
        source_total_frames: 20_000,
        loop_start_frames: loop_start,
        loop_end_frames: loop_end,
        pre_handle_min_frames: 0,
        post_handle_reserve_frames: 0,
        fade_in_frames: 120,
        fade_out_frames: 120,
        loop_enabled: true,
        track_locked: false,
        track_frozen: false,
        slip_locked: false,
    }
}

#[test]
fn clamp_bounds_forward_and_backward() {
    let mut clip = sample_clip(1, 1, 1000, 10_000);
    clip.pre_handle_min_frames = 500;
    clip.post_handle_reserve_frames = 1000;

    let bounds = match SlipEditEngine::compute_trim_bounds(&clip) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(bounds.min_offset_frames, 500);
    assert_eq!(bounds.max_offset_frames, 37_000);
    assert_eq!(bounds.available_pre_handle, 500);
    assert_eq!(bounds.available_post_handle, 36_000);

    let low = match SlipEditEngine::plan_single_slip(
        &clip,
        -5000,
        SourceBoundaryMode::Clamp,
        FadePreservePolicy::PreserveDuration,
        100,
    ) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(low.after_offset_frames, 500);
    assert_eq!(low.applied_delta_frames, -500);
    assert!(low.reasons.contains(&SlipClampReason::HitLowerBound));

    let high = match SlipEditEngine::plan_single_slip(
        &clip,
        100_000,
        SourceBoundaryMode::Clamp,
        FadePreservePolicy::PreserveDuration,
        100,
    ) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(high.after_offset_frames, 37_000);
    assert_eq!(high.applied_delta_frames, 36_000);
    assert!(high.reasons.contains(&SlipClampReason::HitUpperBound));
}

#[test]
fn reject_out_of_bounds_reports_chinese_error() {
    let clip = sample_clip(7, 2, 1000, 10_000);
    let err = SlipEditEngine::plan_single_slip(
        &clip,
        -2000,
        SourceBoundaryMode::RejectOutOfBounds,
        FadePreservePolicy::PreserveDuration,
        100,
    );
    match err {
        Err(SlipEditError::OffsetOutOfBounds {
            clip_id,
            requested,
            min_offset,
            max_offset,
        }) => {
            assert_eq!(clip_id, TimelineClipId(7));
            assert_eq!(requested, -1000);
            assert_eq!(min_offset, 0);
            assert_eq!(max_offset, 38_000);
            let msg = format!(
                "{}",
                SlipEditError::OffsetOutOfBounds {
                    clip_id,
                    requested,
                    min_offset,
                    max_offset,
                }
            );
            assert!(msg.contains("超出允许区间"));
        }
        other => {
            assert!(false, "预期越界错误，实际: {other:?}");
        }
    }
}

#[test]
fn looping_source_wrap_modulo_forward_and_backward() {
    let clip = looping_clip(2, 1000, 1000, 5000);

    let forward = match SlipEditEngine::plan_single_slip(
        &clip,
        9500,
        SourceBoundaryMode::WrapModulo,
        FadePreservePolicy::PreserveDuration,
        100,
    ) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(forward.after_offset_frames, 2500);
    assert_eq!(forward.wrapped_cycles, 2);
    assert!(forward.reasons.contains(&SlipClampReason::WrappedForward));

    let backward = match SlipEditEngine::plan_single_slip(
        &clip,
        -500,
        SourceBoundaryMode::WrapModulo,
        FadePreservePolicy::ClearOnBoundaryWrap,
        100,
    ) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(backward.after_offset_frames, 4500);
    assert_eq!(backward.wrapped_cycles, -1);
    assert!(backward.reasons.contains(&SlipClampReason::WrappedBackward));
    assert!(
        backward
            .reasons
            .contains(&SlipClampReason::FadeClearedOnWrap)
    );
    assert!(backward.fade_outcome.was_cleared);
    assert_eq!(backward.fade_outcome.fade_in_frames, 0);
    assert_eq!(backward.fade_outcome.fade_out_frames, 0);
}

#[test]
fn fade_preserve_proportional_and_handle_clamp() {
    let mut clip = sample_clip(3, 1, 1000, 1000);
    clip.fade_in_frames = 400;
    clip.fade_out_frames = 600;

    let proportional = match SlipEditEngine::plan_single_slip(
        &clip,
        100,
        SourceBoundaryMode::Clamp,
        FadePreservePolicy::KeepProportional,
        50,
    ) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(proportional.fade_outcome.fade_in_frames, 200);
    assert_eq!(proportional.fade_outcome.fade_out_frames, 300);
    assert!(proportional.fade_outcome.was_clamped);
    assert!(
        proportional
            .reasons
            .contains(&SlipClampReason::FadeClampedToClip)
    );

    let mut handle_clip = sample_clip(4, 1, 500, 10_000);
    handle_clip.fade_in_frames = 300;
    handle_clip.fade_out_frames = 300;
    let clamped_handle = match SlipEditEngine::plan_single_slip(
        &handle_clip,
        -400,
        SourceBoundaryMode::Clamp,
        FadePreservePolicy::ClampToHandle,
        100,
    ) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(clamped_handle.fade_outcome.fade_in_frames, 100);
    assert_eq!(clamped_handle.fade_outcome.fade_out_frames, 300);
    assert!(
        clamped_handle
            .reasons
            .contains(&SlipClampReason::FadeClampedToHandle)
    );
}

#[test]
fn linked_group_atomic_skip_and_clamp_policies() {
    let mut engine = match SlipEditEngine::new(16) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };

    let mut c1 = sample_clip(10, 1, 1000, 10_000);
    c1.group_id = Some(EditGroupId(5));
    let mut c2 = sample_clip(11, 2, 300, 10_000);
    c2.group_id = Some(EditGroupId(5));
    let mut c3 = sample_clip(12, 3, 2000, 10_000);
    c3.group_id = Some(EditGroupId(5));
    c3.track_locked = true;

    assert!(engine.insert_clip(c1).is_ok());
    assert!(engine.insert_clip(c2).is_ok());
    assert!(engine.insert_clip(c3).is_ok());

    let atomic_req = SlipBatchRequest {
        label_zh: String::from("组滑动测试"),
        target_clips: BTreeSet::new(),
        group_filter: Some(EditGroupId(5)),
        delta_frames: -500,
        boundary_mode: SourceBoundaryMode::Clamp,
        fade_policy: FadePreservePolicy::PreserveDuration,
        linked_policy: LinkedSlipPolicy::AtomicAllOrNothing,
        max_fade_ratio_percent: 100,
    };
    assert_eq!(
        engine.plan_batch_slip(&atomic_req),
        Err(SlipEditError::TrackProtected(TimelineTrackId(3)))
    );

    let skip_req = SlipBatchRequest {
        linked_policy: LinkedSlipPolicy::SkipLockedTracks,
        ..atomic_req.clone()
    };
    let skip_plan = match engine.plan_batch_slip(&skip_req) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(skip_plan.skipped_tracks.contains(&TimelineTrackId(3)));
    assert!(skip_plan.affected_tracks.contains(&TimelineTrackId(1)));
    assert!(skip_plan.affected_tracks.contains(&TimelineTrackId(2)));
    assert_eq!(
        skip_plan
            .outcomes
            .get(&TimelineClipId(10))
            .map(|o| o.after_offset_frames),
        Some(500)
    );
    assert_eq!(
        skip_plan
            .outcomes
            .get(&TimelineClipId(11))
            .map(|o| o.after_offset_frames),
        Some(0)
    );

    let clamp_req = SlipBatchRequest {
        linked_policy: LinkedSlipPolicy::ClampGroupDelta,
        ..atomic_req
    };
    let clamp_plan = match engine.apply_batch_slip(&clamp_req) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(clamp_plan.effective_delta_frames, -300);
    assert_eq!(
        engine
            .get_clip(TimelineClipId(10))
            .map(|c| c.source_offset_frames),
        Some(700)
    );
    assert_eq!(
        engine
            .get_clip(TimelineClipId(11))
            .map(|c| c.source_offset_frames),
        Some(0)
    );
    assert_eq!(
        engine
            .get_clip(TimelineClipId(12))
            .map(|c| c.source_offset_frames),
        Some(2000)
    );
    assert!(
        clamp_plan
            .outcomes
            .get(&TimelineClipId(10))
            .is_some_and(|o| o.reasons.contains(&SlipClampReason::GroupDeltaClamped))
    );
}

#[test]
fn undo_redo_round_trip_and_history_capacity() {
    let mut engine = match SlipEditEngine::new(2) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let clip = sample_clip(20, 1, 5000, 10_000);
    assert!(engine.insert_clip(clip).is_ok());

    let mut targets = BTreeSet::new();
    targets.insert(TimelineClipId(20));

    for step in [1000_i64, 500_i64, -200_i64] {
        let req = SlipBatchRequest {
            label_zh: format!("滑动步进 {step}"),
            target_clips: targets.clone(),
            group_filter: None,
            delta_frames: step,
            boundary_mode: SourceBoundaryMode::Clamp,
            fade_policy: FadePreservePolicy::PreserveDuration,
            linked_policy: LinkedSlipPolicy::AtomicAllOrNothing,
            max_fade_ratio_percent: 100,
        };
        assert!(engine.apply_batch_slip(&req).is_ok());
    }

    assert_eq!(engine.revision(), 3);
    assert_eq!(engine.undo_depth(), 2);
    assert_eq!(engine.redo_depth(), 0);
    assert_eq!(
        engine
            .get_clip(TimelineClipId(20))
            .map(|c| c.source_offset_frames),
        Some(6300)
    );

    assert!(engine.undo_last().is_ok());
    assert_eq!(
        engine
            .get_clip(TimelineClipId(20))
            .map(|c| c.source_offset_frames),
        Some(6500)
    );
    assert_eq!(engine.redo_depth(), 1);

    assert!(engine.undo_last().is_ok());
    assert_eq!(
        engine
            .get_clip(TimelineClipId(20))
            .map(|c| c.source_offset_frames),
        Some(6000)
    );
    assert_eq!(engine.undo_last(), Err(SlipEditError::EmptyHistory));

    assert!(engine.redo_last().is_ok());
    assert!(engine.redo_last().is_ok());
    assert_eq!(
        engine
            .get_clip(TimelineClipId(20))
            .map(|c| c.source_offset_frames),
        Some(6300)
    );
    assert_eq!(engine.redo_last(), Err(SlipEditError::EmptyRedoStack));
    assert!(engine.verify_timeline_invariants().is_ok());
}

#[test]
fn validation_and_error_display_paths() {
    assert_eq!(
        SlipUndoPlan::new(0),
        Err(SlipEditError::InvalidHistoryCapacity)
    );

    let mut bad_dur = sample_clip(30, 1, 0, 0);
    assert_eq!(
        SlipEditEngine::validate_clip(&bad_dur),
        Err(SlipEditError::EmptyClipDuration(TimelineClipId(30)))
    );

    bad_dur.timeline_duration_frames = 60_000;
    assert_eq!(
        SlipEditEngine::validate_clip(&bad_dur),
        Err(SlipEditError::ClipExceedsSource {
            clip_id: TimelineClipId(30),
            duration: 60_000,
            available: 48_000,
        })
    );

    let mut bad_loop = looping_clip(31, 0, 5000, 3000);
    assert_eq!(
        SlipEditEngine::compute_trim_bounds(&bad_loop),
        Err(SlipEditError::InvalidLoopRange {
            clip_id: TimelineClipId(31),
            loop_start: 5000,
            loop_end: 3000,
            source_total: 20_000,
        })
    );
    bad_loop.loop_start_frames = 1000;
    bad_loop.loop_end_frames = 30_000;
    assert!(matches!(
        SlipEditEngine::compute_trim_bounds(&bad_loop),
        Err(SlipEditError::InvalidLoopRange { .. })
    ));

    let mut bad_fade = sample_clip(32, 1, 0, 500);
    bad_fade.fade_in_frames = 300;
    bad_fade.fade_out_frames = 300;
    assert_eq!(
        SlipEditEngine::validate_clip(&bad_fade),
        Err(SlipEditError::InvalidFadeBudget {
            clip_id: TimelineClipId(32),
            fade_in: 300,
            fade_out: 300,
            duration: 500,
        })
    );

    let mut slip_locked = sample_clip(33, 1, 500, 10_000);
    slip_locked.slip_locked = true;
    assert_eq!(
        SlipEditEngine::plan_single_slip(
            &slip_locked,
            100,
            SourceBoundaryMode::Clamp,
            FadePreservePolicy::PreserveDuration,
            100,
        ),
        Err(SlipEditError::ClipSlipLocked(TimelineClipId(33)))
    );

    let mut frozen = sample_clip(34, 9, 500, 10_000);
    frozen.track_frozen = true;
    assert_eq!(
        SlipEditEngine::plan_single_slip(
            &frozen,
            100,
            SourceBoundaryMode::Clamp,
            FadePreservePolicy::PreserveDuration,
            100,
        ),
        Err(SlipEditError::TrackProtected(TimelineTrackId(9)))
    );

    let mut engine = match SlipEditEngine::new(4) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let ok_clip = sample_clip(35, 1, 500, 10_000);
    assert!(engine.insert_clip(ok_clip.clone()).is_ok());
    assert_eq!(
        engine.insert_clip(ok_clip),
        Err(SlipEditError::DuplicateClipId(TimelineClipId(35)))
    );
    assert_eq!(engine.clip_count(), 1);

    let empty_req = SlipBatchRequest {
        label_zh: String::from("空选区"),
        target_clips: BTreeSet::new(),
        group_filter: None,
        delta_frames: 100,
        boundary_mode: SourceBoundaryMode::Clamp,
        fade_policy: FadePreservePolicy::PreserveDuration,
        linked_policy: LinkedSlipPolicy::AtomicAllOrNothing,
        max_fade_ratio_percent: 100,
    };
    assert_eq!(
        engine.plan_batch_slip(&empty_req),
        Err(SlipEditError::EmptyTargetSelection)
    );

    let bad_ratio = SlipBatchRequest {
        max_fade_ratio_percent: 0,
        ..empty_req.clone()
    };
    assert_eq!(
        engine.plan_batch_slip(&bad_ratio),
        Err(SlipEditError::InvalidFadeRatioPercent(0))
    );

    let missing_group = SlipBatchRequest {
        group_filter: Some(EditGroupId(99)),
        ..empty_req
    };
    assert_eq!(
        engine.plan_batch_slip(&missing_group),
        Err(SlipEditError::NoEligibleClipsInGroup(EditGroupId(99)))
    );

    assert!(format!("{}", SlipEditError::ArithmeticOverflow(TimelineClipId(1))).contains("溢出"));
    assert!(format!("{}", SlipEditError::ClipNotFound(TimelineClipId(1))).contains("找不到"));
}

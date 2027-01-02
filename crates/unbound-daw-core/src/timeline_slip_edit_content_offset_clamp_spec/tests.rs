use super::*;

fn sample_clip(id: u64) -> SlipEditClipSpec {
    SlipEditClipSpec {
        clip_id: SlipEditClipId(id),
        timeline_start_frame: 1_000,
        timeline_end_frame: 1_500,
        source: SlipEditSourceRange {
            source_total_frames: 2_000,
            window_start_frame: 400,
            window_length_frames: 500,
            pre_handle_min_frames: 0,
            post_handle_min_frames: 0,
        },
        loop_region: SlipLoopRegion::disabled(),
        fade_in_frames: 32,
        fade_out_frames: 32,
        locked: false,
    }
}

#[test]
fn slip_within_source_bounds_unclamped() {
    let mut clip = sample_clip(1);
    let before = clip;
    let outcome = apply_slip_edit(&mut clip, 150).ok();
    assert!(outcome.is_some());
    if let Some(res) = outcome {
        assert_eq!(res.applied_start_frame, 550);
        assert_eq!(res.applied_end_frame, 1_050);
        assert_eq!(res.effective_delta_frames, 150);
        assert_eq!(res.clamp_reason, SlipClampReason::Unclamped);
        assert!(!res.was_clamped());
        assert!(res.fade_safe);
        assert!(verify_slip_invariants(&before, &clip, &res).is_ok());
    }
}

#[test]
fn slip_clamps_to_source_start_and_end() {
    let mut clip = sample_clip(2);
    let left = apply_slip_edit(&mut clip, -9_000).ok();
    assert!(left.is_some());
    if let Some(res) = left {
        assert_eq!(res.applied_start_frame, 0);
        assert_eq!(res.applied_end_frame, 500);
        assert_eq!(res.clamp_reason, SlipClampReason::ClampedToSourceStart);
        assert!(res.was_clamped());
    }

    let right = apply_slip_edit(&mut clip, 5_000).ok();
    assert!(right.is_some());
    if let Some(res) = right {
        assert_eq!(res.applied_start_frame, 1_500);
        assert_eq!(res.applied_end_frame, 2_000);
        assert_eq!(res.available_post_handle_frames, 0);
        assert_eq!(res.clamp_reason, SlipClampReason::ClampedToSourceEnd);
    }
}

#[test]
fn slip_respects_pre_and_post_handle_reservations() {
    let mut clip = sample_clip(3);
    clip.source.pre_handle_min_frames = 120;
    clip.source.post_handle_min_frames = 180;
    let before = clip;

    let left = apply_slip_edit(&mut clip, -800).ok();
    assert!(left.is_some());
    if let Some(res) = left {
        assert_eq!(res.applied_start_frame, 120);
        assert_eq!(res.available_pre_handle_frames, 120);
        assert_eq!(res.clamp_reason, SlipClampReason::ClampedToPreHandle);
        assert!(verify_slip_invariants(&before, &clip, &res).is_ok());
    }

    let right = apply_slip_edit(&mut clip, 5_000).ok();
    assert!(right.is_some());
    if let Some(res) = right {
        assert_eq!(res.applied_start_frame, 1_320);
        assert_eq!(res.applied_end_frame, 1_820);
        assert_eq!(res.available_post_handle_frames, 180);
        assert_eq!(res.clamp_reason, SlipClampReason::ClampedToPostHandle);
        assert!(verify_slip_invariants(&before, &clip, &res).is_ok());
    }
}

#[test]
fn slip_clamp_to_loop_bounds() {
    let mut clip = sample_clip(4);
    clip.source.window_start_frame = 500;
    clip.loop_region = SlipLoopRegion {
        loop_start_frame: 300,
        loop_end_frame: 1_200,
        mode: LoopBoundaryMode::ClampToLoop,
    };
    let before = clip;

    let left = apply_slip_edit(&mut clip, -500).ok();
    assert!(left.is_some());
    if let Some(res) = left {
        assert_eq!(res.applied_start_frame, 300);
        assert_eq!(res.clamp_reason, SlipClampReason::ClampedToLoopStart);
        assert!(verify_slip_invariants(&before, &clip, &res).is_ok());
    }

    let right = apply_slip_edit(&mut clip, 900).ok();
    assert!(right.is_some());
    if let Some(res) = right {
        assert_eq!(res.applied_start_frame, 700);
        assert_eq!(res.applied_end_frame, 1_200);
        assert_eq!(res.clamp_reason, SlipClampReason::ClampedToLoopEnd);
        assert!(verify_slip_invariants(&before, &clip, &res).is_ok());
    }
}

#[test]
fn slip_wrap_within_loop_region() {
    let mut clip = sample_clip(5);
    clip.source.window_start_frame = 300;
    clip.loop_region = SlipLoopRegion {
        loop_start_frame: 200,
        loop_end_frame: 900,
        mode: LoopBoundaryMode::WrapWithinLoop,
    };
    let before = clip;

    let forward = apply_slip_edit(&mut clip, 250).ok();
    assert!(forward.is_some());
    if let Some(res) = forward {
        assert_eq!(res.applied_start_frame, 349);
        assert_eq!(res.clamp_reason, SlipClampReason::WrappedWithinLoop);
        assert!(!res.was_clamped());
        assert!(verify_slip_invariants(&before, &clip, &res).is_ok());
    }

    let backward = apply_slip_edit(&mut clip, -200).ok();
    assert!(backward.is_some());
    if let Some(res) = backward {
        assert_eq!(res.applied_start_frame, 350);
        assert_eq!(res.clamp_reason, SlipClampReason::WrappedWithinLoop);
    }
}

#[test]
fn batch_slip_edit_is_atomic_and_records_ledger() {
    let mut locked_clip = sample_clip(11);
    locked_clip.locked = true;
    let mut clips_with_locked = vec![sample_clip(10), locked_clip];
    let err = apply_slip_edit_batch(&mut clips_with_locked, 100);
    assert_eq!(err, Err(SlipEditError::ClipLocked(SlipEditClipId(11))));
    assert_eq!(clips_with_locked[0].source.window_start_frame, 400);

    let mut dup_clips = vec![sample_clip(12), sample_clip(12)];
    assert_eq!(
        apply_slip_edit_batch(&mut dup_clips, 50),
        Err(SlipEditError::DuplicateClipId(SlipEditClipId(12)))
    );

    let mut valid_batch = vec![sample_clip(20), sample_clip(21)];
    valid_batch[1].source.window_start_frame = 1_450;
    let report = apply_slip_edit_batch(&mut valid_batch, 100).ok();
    assert!(report.is_some());
    if let Some(rep) = report {
        assert_eq!(rep.unclamped_count, 1);
        assert_eq!(rep.clamped_count, 1);
        assert_eq!(rep.wrapped_count, 0);
        assert_eq!(
            rep.clamp_reason_histogram
                .get(&SlipClampReason::ClampedToSourceEnd),
            Some(&1)
        );
        let mut ledger = SlipEditClampLedger::new();
        for outcome in rep.outcomes.values() {
            ledger.record(*outcome);
        }
        assert_eq!(ledger.total_recorded(), 2);
        assert!(ledger.clamped_clips().contains(&SlipEditClipId(21)));
        assert!(!ledger.clamped_clips().contains(&SlipEditClipId(20)));
    }
}

#[test]
fn rejects_invalid_specs_with_zh_errors() {
    let mut bad = sample_clip(30);
    bad.source.window_length_frames = 0;
    assert_eq!(
        validate_clip_spec(&bad),
        Err(SlipEditError::ZeroWindowLength(SlipEditClipId(30)))
    );
    assert!(
        SlipEditError::ZeroWindowLength(SlipEditClipId(30))
            .to_string()
            .contains("大于零")
    );

    let mut bad_loop = sample_clip(31);
    bad_loop.loop_region = SlipLoopRegion {
        loop_start_frame: 300,
        loop_end_frame: 600,
        mode: LoopBoundaryMode::ClampToLoop,
    };
    assert_eq!(
        validate_clip_spec(&bad_loop),
        Err(SlipEditError::LoopWindowTooShort(SlipEditClipId(31)))
    );

    let mut bad_fade = sample_clip(32);
    bad_fade.fade_in_frames = 300;
    bad_fade.fade_out_frames = 250;
    assert_eq!(
        validate_clip_spec(&bad_fade),
        Err(SlipEditError::FadeExceedsWindow(SlipEditClipId(32)))
    );
}

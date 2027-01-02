use super::*;

fn sample_clip(clip_id: u64, offset: u64, fade_in: u64, fade_out: u64) -> SlipClipSnapshot {
    SlipClipSnapshot {
        clip_id: ClipId(clip_id),
        track_id: TrackId(1),
        group_id: None,
        timeline_start_frames: 1000,
        timeline_end_frames: 2000,
        source_offset_frames: offset,
        sync_point_offset_frames: Some(250),
        fade_in: ClipFadeState::new(fade_in, FadeCurveKind::EqualPower, true),
        fade_out: ClipFadeState::new(fade_out, FadeCurveKind::SCurve, true),
        lock_state: SlipLockState::Unlocked,
    }
}

fn sample_media(total: u64) -> SourceMediaWindow {
    SourceMediaWindow {
        asset_id: SourceAssetId(99),
        total_frames: total,
        sample_rate_hz: 48_000,
        usable_start_frame: 0,
        usable_end_frame: total,
    }
}

#[test]
fn slip_within_handles_preserves_timeline_bounds_and_fades() {
    let clip = sample_clip(1, 500, 120, 80);
    let media = sample_media(3000);
    let policy = SlipEditPolicy::default();

    let res = apply_slip_edit_single(&clip, &media, 200, &policy);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.snapshot.timeline_start_frames, 1000);
        assert_eq!(r.snapshot.timeline_end_frames, 2000);
        assert_eq!(r.snapshot.source_offset_frames, 700);
        assert_eq!(r.delta.applied_delta_frames, 200);
        assert_eq!(r.delta.clamp_direction, ClampDirection::None);
        assert!(!r.was_clamped);
        assert!(!r.fades_adjusted);
        assert_eq!(r.snapshot.fade_in.duration_frames, 120);
        assert_eq!(r.snapshot.fade_out.duration_frames, 80);
        assert_eq!(r.snapshot.fade_in.curve, FadeCurveKind::EqualPower);
        assert_eq!(r.snapshot.fade_out.curve, FadeCurveKind::SCurve);
        assert_eq!(r.delta.pre_handle_frames, 700);
        assert_eq!(r.delta.post_handle_frames, 1300);
    }
}

#[test]
fn slip_clamps_to_start_floor_and_end_ceiling() {
    let clip = sample_clip(2, 500, 100, 100);
    let media = sample_media(3000);
    let policy = SlipEditPolicy {
        clamp_mode: BoundaryClampMode::ClampAndNotify,
        ..SlipEditPolicy::default()
    };

    let low = apply_slip_edit_single(&clip, &media, -999, &policy);
    assert!(low.is_ok());
    if let Ok(r) = low {
        assert_eq!(r.snapshot.source_offset_frames, 0);
        assert_eq!(r.delta.applied_delta_frames, -500);
        assert_eq!(r.delta.clamp_direction, ClampDirection::StartFloor);
        assert!(r.was_clamped);
        assert_eq!(r.delta.pre_handle_frames, 0);
        assert_eq!(r.delta.post_handle_frames, 2000);
    }

    let high = apply_slip_edit_single(&clip, &media, 5000, &policy);
    assert!(high.is_ok());
    if let Ok(r) = high {
        assert_eq!(r.snapshot.source_offset_frames, 2000);
        assert_eq!(r.delta.applied_delta_frames, 1500);
        assert_eq!(r.delta.clamp_direction, ClampDirection::EndCeiling);
        assert!(r.was_clamped);
        assert_eq!(r.delta.pre_handle_frames, 2000);
        assert_eq!(r.delta.post_handle_frames, 0);
    }
}

#[test]
fn strict_reject_mode_returns_chinese_error() {
    let clip = sample_clip(3, 100, 50, 50);
    let media = sample_media(1500);
    let policy = SlipEditPolicy {
        clamp_mode: BoundaryClampMode::StrictReject,
        ..SlipEditPolicy::default()
    };

    let err = apply_slip_edit_single(&clip, &media, -200, &policy);
    assert_eq!(err, Err(SlipEditError::SourceOffsetOutOfBounds));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("超出源素材"));
    }
}

#[test]
fn sub_window_source_media_restricts_handles() {
    let media_res = SourceMediaWindow::sub_window(SourceAssetId(7), 5000, 48_000, 1000, 2600);
    assert!(media_res.is_ok());
    if let Ok(media) = media_res {
        let clip = sample_clip(4, 200, 50, 50);
        let handles = compute_available_handles(&clip, &media);
        assert!(handles.is_ok());
        if let Ok(h) = handles {
            assert_eq!(h.pre_handle_frames, 200);
            assert_eq!(h.post_handle_frames, 400);
            assert_eq!(h.min_delta_frames, -200);
            assert_eq!(h.max_delta_frames, 400);
        }
    }
}

#[test]
fn zero_handle_clip_stays_pinned_to_offset_zero() {
    let clip = sample_clip(5, 0, 50, 50);
    let media = sample_media(1000);
    let policy = SlipEditPolicy::default();

    let res = apply_slip_edit_single(&clip, &media, 123, &policy);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.snapshot.source_offset_frames, 0);
        assert_eq!(r.delta.applied_delta_frames, 0);
        assert_eq!(r.delta.clamp_direction, ClampDirection::EndCeiling);
    }
}

#[test]
fn clear_on_zero_offset_fade_policy_clears_fade_in() {
    let clip = sample_clip(6, 200, 150, 90);
    let media = sample_media(2500);
    let policy = SlipEditPolicy {
        fade_policy: SlipFadePolicy::ClearOnZeroOffset,
        ..SlipEditPolicy::default()
    };

    let res = apply_slip_edit_single(&clip, &media, -500, &policy);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.snapshot.source_offset_frames, 0);
        assert_eq!(r.snapshot.fade_in.duration_frames, 0);
        assert_eq!(r.snapshot.fade_out.duration_frames, 90);
        assert!(r.fades_adjusted);
    }
}

#[test]
fn scale_and_half_clip_fade_policies_clamp_excessive_fades() {
    let clip = sample_clip(7, 300, 600, 400);
    let media = sample_media(3000);
    let half_policy = SlipEditPolicy {
        fade_policy: SlipFadePolicy::ClampToHalfClip,
        ..SlipEditPolicy::default()
    };
    let res = apply_slip_edit_single(&clip, &media, 50, &half_policy);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.snapshot.fade_in.duration_frames, 500);
        assert_eq!(r.snapshot.fade_out.duration_frames, 400);
        assert!(r.fades_adjusted);
    }

    let ratio_policy = SlipEditPolicy {
        fade_policy: SlipFadePolicy::ScaleWithVisibleRange,
        max_fade_ratio_percent: 30,
        ..SlipEditPolicy::default()
    };
    let res2 = apply_slip_edit_single(&clip, &media, 50, &ratio_policy);
    assert!(res2.is_ok());
    if let Ok(r) = res2 {
        assert_eq!(r.snapshot.fade_in.duration_frames, 300);
        assert_eq!(r.snapshot.fade_out.duration_frames, 300);
        assert!(r.fades_adjusted);
    }
}

#[test]
fn quantize_delta_rounds_symmetric_positive_and_negative() {
    assert_eq!(quantize_delta(14, Some(10)), Ok(10));
    assert_eq!(quantize_delta(15, Some(10)), Ok(20));
    assert_eq!(quantize_delta(-14, Some(10)), Ok(-10));
    assert_eq!(quantize_delta(-15, Some(10)), Ok(-20));
    assert_eq!(quantize_delta(7, None), Ok(7));
    assert_eq!(
        quantize_delta(7, Some(0)),
        Err(SlipEditError::InvalidStepSize)
    );
}

#[test]
fn protected_clip_cannot_be_slipped() {
    let media = sample_media(3000);
    let policy = SlipEditPolicy::default();
    for state in [
        SlipLockState::TrackLocked,
        SlipLockState::ClipLocked,
        SlipLockState::Frozen,
    ] {
        let mut clip = sample_clip(8, 500, 50, 50);
        clip.lock_state = state;
        let err = apply_slip_edit_single(&clip, &media, 100, &policy);
        assert_eq!(err, Err(SlipEditError::ClipProtected(ClipId(8), state)));
    }
}

#[test]
fn group_slip_keeps_relative_sync_when_shared_clamp_enabled() {
    let session_res = SlipEditSession::new(SlipEditPolicy::default(), 16);
    assert!(session_res.is_ok());
    if let Ok(mut session) = session_res {
        let mut c1 = sample_clip(10, 150, 40, 40);
        c1.group_id = Some(42);
        let mut c2 = sample_clip(11, 500, 60, 60);
        c2.group_id = Some(42);
        let mut c3 = sample_clip(12, 300, 20, 20);
        c3.group_id = Some(42);
        c3.lock_state = SlipLockState::ClipLocked;

        assert!(session.register_clip(c1, sample_media(3000)).is_ok());
        assert!(session.register_clip(c2, sample_media(3000)).is_ok());
        assert!(session.register_clip(c3, sample_media(3000)).is_ok());

        let report_res = session.slip_group(42, -400);
        assert!(report_res.is_ok());
        if let Ok(report) = report_res {
            assert_eq!(report.shared_applied_delta_frames, Some(-150));
            assert_eq!(report.affected_clips.len(), 2);
            assert_eq!(report.skipped_protected_clips.len(), 1);
            assert!(report.skipped_protected_clips.contains(&ClipId(12)));
            assert_eq!(
                session.get_clip(ClipId(10)).map(|c| c.source_offset_frames),
                Some(0)
            );
            assert_eq!(
                session.get_clip(ClipId(11)).map(|c| c.source_offset_frames),
                Some(350)
            );
            assert_eq!(
                session.get_clip(ClipId(12)).map(|c| c.source_offset_frames),
                Some(300)
            );
        }
    }
}

#[test]
fn session_undo_redo_roundtrip_restores_exact_state() {
    let policy = SlipEditPolicy {
        fade_policy: SlipFadePolicy::ClearOnZeroOffset,
        ..SlipEditPolicy::default()
    };
    let session_res = SlipEditSession::new(policy, 2);
    assert!(session_res.is_ok());
    if let Ok(mut session) = session_res {
        assert!(
            session
                .register_clip(sample_clip(20, 400, 120, 80), sample_media(3000))
                .is_ok()
        );
        let initial_map = session.status_map();

        assert!(session.slip_clip(ClipId(20), -600).is_ok());
        assert_eq!(
            session.get_clip(ClipId(20)).map(|c| c.source_offset_frames),
            Some(0)
        );
        assert_eq!(
            session
                .get_clip(ClipId(20))
                .map(|c| c.fade_in.duration_frames),
            Some(0)
        );

        assert!(session.slip_to_offset(ClipId(20), 900).is_ok());
        assert_eq!(
            session.get_clip(ClipId(20)).map(|c| c.source_offset_frames),
            Some(900)
        );

        assert!(session.undo().is_ok());
        assert_eq!(
            session.get_clip(ClipId(20)).map(|c| c.source_offset_frames),
            Some(0)
        );
        assert!(session.undo().is_ok());
        assert_eq!(session.status_map(), initial_map);
        assert_eq!(session.undo(), Err(SlipEditError::NoPendingHistory));

        assert!(session.redo().is_ok());
        assert_eq!(
            session.get_clip(ClipId(20)).map(|c| c.source_offset_frames),
            Some(0)
        );
        assert!(session.redo().is_ok());
        assert_eq!(
            session.get_clip(ClipId(20)).map(|c| c.source_offset_frames),
            Some(900)
        );
        assert_eq!(session.redo(), Err(SlipEditError::NoPendingHistory));
        assert!(session.verify_all_invariants().is_ok());
        assert!(session.summary_zh().contains("滑移会话修订"));
    }
}

#[test]
fn overflow_deltas_clamp_safely_without_panicking() {
    let clip = sample_clip(30, 500, 50, 50);
    let media = sample_media(3000);
    let policy = SlipEditPolicy::default();

    let min_res = apply_slip_edit_single(&clip, &media, i64::MIN, &policy);
    assert!(min_res.is_ok());
    if let Ok(r) = min_res {
        assert_eq!(r.snapshot.source_offset_frames, 0);
        assert_eq!(r.delta.clamp_direction, ClampDirection::StartFloor);
    }

    let max_res = apply_slip_edit_single(&clip, &media, i64::MAX, &policy);
    assert!(max_res.is_ok());
    if let Ok(r) = max_res {
        assert_eq!(r.snapshot.source_offset_frames, 2000);
        assert_eq!(r.delta.clamp_direction, ClampDirection::EndCeiling);
    }
}

#[test]
fn validation_rejects_invalid_policy_and_clip_states() {
    let bad_policy = SlipEditPolicy {
        max_fade_ratio_percent: 60,
        ..SlipEditPolicy::default()
    };
    assert_eq!(
        bad_policy.validate(),
        Err(SlipEditError::InvalidFadeRatioPercent(60))
    );
    assert_eq!(
        SlipEditSession::new(SlipEditPolicy::default(), 0).err(),
        Some(SlipEditError::InvalidHistoryCapacity)
    );
    assert_eq!(
        SourceMediaWindow::full(SourceAssetId(1), 0, 48_000),
        Err(SlipEditError::ZeroSourceDuration)
    );
    assert_eq!(
        SourceMediaWindow::sub_window(SourceAssetId(1), 1000, 48_000, 800, 500),
        Err(SlipEditError::InvalidSourceWindow)
    );

    let mut bad_clip = sample_clip(40, 0, 600, 500);
    assert_eq!(
        bad_clip.validate_against(&sample_media(2000)),
        Err(SlipEditError::FadeExceedsClipDuration)
    );
    bad_clip.fade_in.duration_frames = 100;
    bad_clip.fade_out.duration_frames = 100;
    bad_clip.sync_point_offset_frames = Some(1500);
    assert_eq!(
        bad_clip.validate_against(&sample_media(2000)),
        Err(SlipEditError::SyncPointOutOfRange)
    );
}

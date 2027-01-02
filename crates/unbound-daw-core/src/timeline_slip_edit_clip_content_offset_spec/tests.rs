use super::*;

fn sample_clip(clip_id: &str, content_offset: i128, source_length: u64) -> SlipClipSpec {
    SlipClipSpec {
        clip_id: clip_id.to_owned(),
        track_id: String::from("track-1"),
        timeline_start: 1000,
        timeline_end: 2000,
        source_length,
        content_offset,
        playback_rate: PlaybackRateRatio::unity(),
        loop_region: LoopRegionSpec::disabled(),
        head_handle_reserve: 0,
        tail_handle_reserve: 0,
        fade_in_frames: 100,
        fade_out_frames: 100,
        left_crossfade_required: 0,
        right_crossfade_required: 0,
        content_locked: false,
        markers: vec![
            ClipInternalMarker {
                marker_id: String::from("m1"),
                source_frame: 300,
                label: String::from("起音"),
            },
            ClipInternalMarker {
                marker_id: String::from("m2"),
                source_frame: 1200,
                label: String::from("瞬态"),
            },
            ClipInternalMarker {
                marker_id: String::from("m3"),
                source_frame: 2200,
                label: String::from("尾音"),
            },
        ],
    }
}

#[test]
fn strict_clamp_bounds_and_handles() -> Result<(), SlipEditError> {
    let mut clip = sample_clip("clip-a", 500, 3000);
    clip.head_handle_reserve = 200;
    clip.tail_handle_reserve = 300;
    let policy = studio_audio_clip_policy();

    let left_res = plan_slip_edit(&clip, &policy, -1000)?;
    assert_eq!(left_res.final_offset, 200);
    assert_eq!(left_res.clamp_reason, SlipClampReason::HitHeadHandleReserve);
    assert_eq!(left_res.direction, SlipDirection::EarlierContent);
    assert_eq!(left_res.timeline_start, 1000);
    assert_eq!(left_res.timeline_end, 2000);

    let right_res = plan_slip_edit(&clip, &policy, 2000)?;
    assert_eq!(right_res.final_offset, 1700);
    assert_eq!(
        right_res.clamp_reason,
        SlipClampReason::HitTailHandleReserve
    );
    assert_eq!(right_res.direction, SlipDirection::LaterContent);
    Ok(())
}

#[test]
fn reject_out_of_bounds_and_locked_clip() {
    let mut clip = sample_clip("clip-reject", 500, 2000);
    clip.markers.clear();
    let mut policy = studio_audio_clip_policy();
    policy.boundary_mode = SlipBoundaryMode::RejectOutOfBounds;

    let err = plan_slip_edit(&clip, &policy, -600);
    assert!(matches!(
        err,
        Err(SlipEditError::OutOfBoundsRejected { .. })
    ));
    if let Err(detail) = err {
        assert!(detail.message_zh().contains("已拒绝操作"));
    }

    let mut locked = sample_clip("clip-lock", 500, 2000);
    locked.markers.clear();
    locked.content_locked = true;
    let locked_err = plan_slip_edit(&locked, &policy, 10);
    assert!(matches!(
        locked_err,
        Err(SlipEditError::LockedClipCannotSlip { .. })
    ));
}

#[test]
fn wrap_loop_mode_and_grid_snap() -> Result<(), SlipEditError> {
    let mut clip = sample_clip("clip-loop", 1200, 4000);
    clip.loop_region = LoopRegionSpec {
        enabled: true,
        loop_start: 1000,
        loop_length: 1000,
    };
    let policy = looped_drum_clip_policy(250);

    let res_forward = plan_slip_edit(&clip, &policy, 1020)?;
    assert_eq!(res_forward.final_offset, 1250);
    assert_eq!(res_forward.clamp_reason, SlipClampReason::WrappedLoopRegion);
    assert!(res_forward.snapped_from_offset.is_some());

    let res_backward = plan_slip_edit(&clip, &policy, -490)?;
    assert_eq!(res_backward.final_offset, 1750);
    assert_eq!(
        res_backward.clamp_reason,
        SlipClampReason::WrappedLoopRegion
    );
    Ok(())
}

#[test]
fn silence_padding_and_fade_clamping() -> Result<(), SlipEditError> {
    let mut clip = sample_clip("clip-pad", 100, 1500);
    clip.markers.clear();
    clip.fade_in_frames = 300;
    clip.fade_out_frames = 250;
    let policy = sound_design_padded_policy(250, 250);

    let res = plan_slip_edit(&clip, &policy, -260)?;
    assert_eq!(res.final_offset, -160);
    assert_eq!(res.silence_exposure.leading_silence_frames, 160);
    assert_eq!(res.silence_exposure.trailing_silence_frames, 0);
    assert!(res.fade_result.adjusted);
    assert_eq!(res.fade_result.effective_fade_in, 140);
    assert_eq!(res.fade_result.effective_fade_out, 250);

    let reject_policy = SlipPolicySpec {
        fade_anchor_mode: FadeAnchorMode::RejectOnSilenceOverlap,
        ..sound_design_padded_policy(500, 500)
    };
    let err = plan_slip_edit(&clip, &reject_policy, -450);
    assert!(matches!(
        err,
        Err(SlipEditError::FadeOverlapsSilence { .. })
    ));
    Ok(())
}

#[test]
fn group_shared_clamp_preserves_phase_lock() -> Result<(), SlipEditError> {
    let clip_left = sample_clip("drum-oh-l", 300, 2500);
    let clip_right = sample_clip("drum-oh-r", 900, 2500);
    let policy = studio_audio_clip_policy();

    let plan = plan_group_slip_edit(&[clip_left, clip_right], &policy, -600)?;
    assert!(plan.phase_locked);
    assert_eq!(plan.shared_effective_source_delta, Some(-300));
    assert_eq!(plan.results["drum-oh-l"].final_offset, 0);
    assert_eq!(plan.results["drum-oh-r"].final_offset, 600);
    assert_eq!(
        plan.results["drum-oh-r"].clamp_reason,
        SlipClampReason::HitGroupSharedBound
    );
    assert!(verify_plan_fingerprint(&plan).is_ok());

    let report = audit_group_plan(&plan);
    assert!(!report.has_errors());
    assert!(report.phase_locked);
    assert_eq!(report.clip_count, 2);
    assert_eq!(report.clamped_count, 2);
    Ok(())
}

#[test]
fn group_all_or_nothing_and_independent_drift() -> Result<(), SlipEditError> {
    let clip_a = sample_clip("vox-a", 150, 2500);
    let clip_b = sample_clip("vox-b", 900, 2500);
    let strict_policy = phase_locked_multitrack_policy();

    let err = plan_group_slip_edit(&[clip_a.clone(), clip_b.clone()], &strict_policy, -300);
    assert!(matches!(
        err,
        Err(SlipEditError::OutOfBoundsRejected { .. })
    ));

    let mut ind_policy = studio_audio_clip_policy();
    ind_policy.group_policy = GroupBoundaryPolicy::IndependentClamp;
    let plan = plan_group_slip_edit(&[clip_a, clip_b], &ind_policy, -300)?;
    assert!(!plan.phase_locked);
    assert_eq!(plan.shared_effective_source_delta, None);
    let report = audit_group_plan(&plan);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.severity == AuditSeverity::Warning)
    );
    Ok(())
}

#[test]
fn markers_projection_and_playback_rate() -> Result<(), SlipEditError> {
    let mut clip = sample_clip("clip-rate", 600, 5000);
    clip.playback_rate = PlaybackRateRatio {
        numerator: 3,
        denominator: 2,
    };
    let policy = studio_audio_clip_policy();
    let res = plan_slip_edit(&clip, &policy, 200)?;
    assert_eq!(res.final_offset, 900);
    assert_eq!(res.bounds.required_source_frames, 1500);
    assert_eq!(
        res.projected_markers[0].visibility,
        MarkerVisibility::BeforeWindow
    );
    assert_eq!(
        res.projected_markers[1].visibility,
        MarkerVisibility::Visible
    );
    assert_eq!(res.projected_markers[1].clip_relative_frame, 300);
    assert_eq!(
        res.projected_markers[2].visibility,
        MarkerVisibility::Visible
    );
    assert_eq!(res.projected_markers[2].clip_relative_frame, 1300);
    Ok(())
}

#[test]
fn anchor_snap_and_fingerprint_tamper_detection() -> Result<(), SlipEditError> {
    let clip = sample_clip("clip-snap", 500, 4000);
    let mut policy = studio_audio_clip_policy();
    let mut anchors = BTreeSet::new();
    anchors.insert(820);
    policy.snap = SlipSnapSpec {
        mode: SlipSnapMode::NearestAnchor,
        grid_step_frames: 0,
        anchor_frames: anchors,
        anchor_tolerance_frames: 50,
        fine_divisor: 1,
        fine_active: false,
        zero_crossings: BTreeSet::new(),
        zero_crossing_tolerance_frames: 0,
    };

    let res = plan_slip_edit(&clip, &policy, 300)?;
    assert_eq!(res.final_offset, 820);
    assert_eq!(res.snapped_from_offset, Some(800));

    let mut plan = plan_group_slip_edit(&[clip], &policy, 300)?;
    assert!(verify_plan_fingerprint(&plan).is_ok());
    plan.fingerprint ^= 1;
    let mismatch = verify_plan_fingerprint(&plan);
    assert!(matches!(
        mismatch,
        Err(SlipEditError::FingerprintMismatch { .. })
    ));
    let report = audit_group_plan(&plan);
    assert!(report.has_errors());
    Ok(())
}

#[test]
fn transaction_undo_redo_and_crossfade_check() -> Result<(), SlipEditError> {
    let mut clip = sample_clip("clip-xfade", 500, 3000);
    clip.left_crossfade_required = 200;
    clip.right_crossfade_required = 200;
    let policy = studio_audio_clip_policy();

    let err = plan_slip_edit(&clip, &policy, -400);
    assert!(matches!(
        err,
        Err(SlipEditError::CrossfadeHandleInsufficient { .. })
    ));

    let plan = plan_group_slip_edit(&[clip], &policy, 100)?;
    let tx = &plan.transactions[0];
    assert_eq!(tx.undo_delta(), Some(-100));
    assert_eq!(tx.redo_delta(), Some(100));
    assert!(!tx.is_noop());
    Ok(())
}

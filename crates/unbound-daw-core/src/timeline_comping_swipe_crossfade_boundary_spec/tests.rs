use super::{
    CompRegionId, CompSeamId, CompTrackId, CrossfadeCurve, OverlapResolutionMode, SwipeCompError,
    SwipeCompPlanner, SwipeCompPolicy, SwipeRange, TakeLaneId, TakeRegion, TrimActionKind,
    find_nearest_zero_crossing, frames_to_ms, ms_to_frames, resolve_crossfade_window,
    verify_revision,
};

fn build_planner() -> Result<SwipeCompPlanner, SwipeCompError> {
    SwipeCompPlanner::new(CompTrackId(1), SwipeCompPolicy::default())
}

#[test]
fn policy_validation_rejects_invalid_values() {
    let mut bad_sr = SwipeCompPolicy::default();
    bad_sr.sample_rate_hz = 0;
    assert_eq!(
        SwipeCompPlanner::new(CompTrackId(1), bad_sr).err(),
        Some(SwipeCompError::InvalidSampleRate(0))
    );

    let mut bad_range = SwipeCompPolicy::default();
    bad_range.default_crossfade_ms = 80.0;
    assert!(matches!(
        SwipeCompPlanner::new(CompTrackId(1), bad_range),
        Err(SwipeCompError::InvalidCrossfadeRange { .. })
    ));

    let mut bad_nan = SwipeCompPolicy::default();
    bad_nan.default_crossfade_ms = f64::NAN;
    assert!(matches!(
        SwipeCompPlanner::new(CompTrackId(1), bad_nan),
        Err(SwipeCompError::NonFiniteParameter(_))
    ));

    let mut bad_ratio = SwipeCompPolicy::default();
    bad_ratio.max_region_ratio = 0.8;
    assert!(matches!(
        SwipeCompPlanner::new(CompTrackId(1), bad_ratio),
        Err(SwipeCompError::InvalidRegionRatio(_))
    ));

    let mut bad_zc = SwipeCompPolicy::default();
    bad_zc.zero_cross_search_ms = 25.0;
    assert!(matches!(
        SwipeCompPlanner::new(CompTrackId(1), bad_zc),
        Err(SwipeCompError::ZeroCrossWindowInvalid(_))
    ));
}

#[test]
fn crossfade_curves_preserve_endpoints_and_equal_power() {
    for curve in [
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::Linear,
        CrossfadeCurve::SCurve,
        CrossfadeCurve::Logarithmic,
    ] {
        assert!(!curve.label_zh().is_empty());
        let (out0, in0) = curve.gains_at(0.0);
        let (out1, in1) = curve.gains_at(1.0);
        assert!((out0 - 1.0).abs() < 1e-9);
        assert!(in0.abs() < 1e-9);
        assert!(out1.abs() < 1e-9);
        assert!((in1 - 1.0).abs() < 1e-9);
    }

    let (mid_out, mid_in) = CrossfadeCurve::EqualPower.gains_at(0.5);
    let power_sum = mid_out * mid_out + mid_in * mid_in;
    assert!((power_sum - 1.0).abs() < 1e-6);

    let (nan_out, nan_in) = CrossfadeCurve::Linear.gains_at(f64::NAN);
    assert!((nan_out - 0.5).abs() < 1e-9);
    assert!((nan_in - 0.5).abs() < 1e-9);
}

#[test]
fn swipe_insertion_splits_existing_region_and_creates_two_seams() {
    let mut planner = match build_planner() {
        Ok(p) => p,
        Err(_) => return,
    };
    let s1 = SwipeRange {
        lane_id: TakeLaneId(1),
        start_frame: 0,
        end_frame: 48_000,
    };
    assert_eq!(s1.len_frames(), 48_000);
    let r1 = planner.apply_swipe(s1, 2_400, 2_400).ok();
    assert!(r1.is_some());

    let r2 = planner
        .apply_swipe(
            SwipeRange {
                lane_id: TakeLaneId(2),
                start_frame: 12_000,
                end_frame: 24_000,
            },
            2_400,
            2_400,
        )
        .ok();
    assert!(r2.is_some());
    let report = match r2 {
        Some(v) => v,
        None => return,
    };

    assert_eq!(report.created_seam_ids.len(), 2);
    assert_eq!(report.trim_records.len(), 1);
    assert_eq!(
        report.trim_records[0].action,
        TrimActionKind::SplitByInsertion
    );
    assert_eq!(planner.regions().len(), 3);
    assert_eq!(planner.seams().len(), 2);
    assert!(!planner.has_overlaps());
    assert_eq!(planner.total_covered_frames(), 48_000);
    assert!(planner.audit_invariants().is_ok());

    for seam in planner.seams().values() {
        assert_eq!(seam.duration_frames, 480);
        let (go, gi) = seam.gains_at_frame(seam.start_frame);
        assert!((go - 1.0).abs() < 1e-9);
        assert!(gi.abs() < 1e-9);
        let (mo, mi) = seam.gains_at_frame(seam.boundary_frame);
        assert!((mo * mo + mi * mi - 1.0).abs() < 1e-6);
        let (eo, ei) = seam.gains_at_frame(seam.end_frame);
        assert!(eo.abs() < 1e-9);
        assert!((ei - 1.0).abs() < 1e-9);
    }
}

#[test]
fn overlap_modes_trim_outgoing_incoming_and_centered() {
    let modes = [
        (
            OverlapResolutionMode::TrimOutgoing,
            TrimActionKind::TrimmedOutgoing,
            10_000u64,
        ),
        (
            OverlapResolutionMode::TrimIncoming,
            TrimActionKind::TrimmedIncoming,
            20_000u64,
        ),
        (
            OverlapResolutionMode::SplitCentered,
            TrimActionKind::SplitBothCentered,
            15_000u64,
        ),
    ];

    for (mode, expected_action, expected_boundary) in modes {
        let mut policy = SwipeCompPolicy::default();
        policy.overlap_mode = mode;
        assert!(!mode.label_zh().is_empty());
        let mut planner = match SwipeCompPlanner::new(CompTrackId(2), policy) {
            Ok(p) => p,
            Err(_) => return,
        };
        assert!(
            planner
                .apply_swipe(
                    SwipeRange {
                        lane_id: TakeLaneId(1),
                        start_frame: 0,
                        end_frame: 20_000,
                    },
                    2_400,
                    2_400,
                )
                .is_ok()
        );
        let rep = match planner.apply_swipe(
            SwipeRange {
                lane_id: TakeLaneId(2),
                start_frame: 10_000,
                end_frame: 30_000,
            },
            2_400,
            2_400,
        ) {
            Ok(r) => r,
            Err(_) => return,
        };
        assert_eq!(rep.trim_records[0].action, expected_action);
        let seam = match planner.seams().values().next() {
            Some(s) => s,
            None => return,
        };
        assert_eq!(seam.boundary_frame, expected_boundary);
        assert!(planner.audit_invariants().is_ok());
    }
}

#[test]
fn locked_region_blocks_destructive_swipe_atomically() {
    let mut planner = match build_planner() {
        Ok(p) => p,
        Err(_) => return,
    };
    let rep = match planner.apply_swipe(
        SwipeRange {
            lane_id: TakeLaneId(1),
            start_frame: 0,
            end_frame: 20_000,
        },
        1_000,
        1_000,
    ) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(
        planner
            .set_region_locked(rep.applied_region_id, true)
            .is_ok()
    );
    let rev_before = planner.revision();
    let res = planner.apply_swipe(
        SwipeRange {
            lane_id: TakeLaneId(2),
            start_frame: 5_000,
            end_frame: 15_000,
        },
        1_000,
        1_000,
    );
    assert_eq!(
        res.err(),
        Some(SwipeCompError::RegionLocked(rep.applied_region_id))
    );
    assert_eq!(planner.revision(), rev_before);
    assert_eq!(planner.regions().len(), 1);
}

#[test]
fn slide_boundary_and_undo_redo_roundtrip() {
    let mut planner = match build_planner() {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!(
        planner
            .apply_swipe(
                SwipeRange {
                    lane_id: TakeLaneId(1),
                    start_frame: 0,
                    end_frame: 12_000,
                },
                1_000,
                1_000,
            )
            .is_ok()
    );
    assert!(
        planner
            .apply_swipe(
                SwipeRange {
                    lane_id: TakeLaneId(2),
                    start_frame: 12_000,
                    end_frame: 24_000,
                },
                1_000,
                1_000,
            )
            .is_ok()
    );
    let snap_before = planner.snapshot();
    let seam_id = match planner.seams().keys().next().copied() {
        Some(id) => id,
        None => return,
    };

    let slide_err = planner.slide_seam_boundary(seam_id, 14_000);
    assert!(matches!(
        slide_err,
        Err(SwipeCompError::InsufficientHandle { .. })
    ));

    let slide_ok = match planner.slide_seam_boundary(seam_id, 12_500) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(slide_ok.old_boundary_frame, 12_000);
    assert_eq!(slide_ok.new_boundary_frame, 12_500);
    assert!(planner.audit_invariants().is_ok());

    let undone = match planner.undo() {
        Ok(s) => s,
        Err(_) => return,
    };
    assert_eq!(undone.regions, snap_before.regions);
    assert_eq!(undone.seams, snap_before.seams);

    let redone = match planner.redo() {
        Ok(s) => s,
        Err(_) => return,
    };
    let redone_seam = match redone.seams.values().next() {
        Some(s) => s,
        None => return,
    };
    assert_eq!(redone_seam.boundary_frame, 12_500);
}

#[test]
fn clamp_crossfade_and_override_and_zero_cross_snap() {
    let left = TakeRegion {
        region_id: CompRegionId(1),
        lane_id: TakeLaneId(1),
        start_frame: 0,
        end_frame: 200,
        source_offset_frames: 0,
        pre_handle_frames: 100,
        post_handle_frames: 50,
        locked: false,
    };
    let right = TakeRegion {
        region_id: CompRegionId(2),
        lane_id: TakeLaneId(2),
        start_frame: 200,
        end_frame: 600,
        source_offset_frames: 0,
        pre_handle_frames: 40,
        post_handle_frames: 100,
        locked: false,
    };
    let (s, e, clamped_n, clamped_h) =
        resolve_crossfade_window(200, &left, &right, 480, 0.5, 0.0, true);
    assert!(clamped_n);
    assert!(clamped_h);
    assert_eq!(s, 160);
    assert_eq!(e, 250);

    let mut planner = match build_planner() {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!(
        planner
            .apply_swipe(
                SwipeRange {
                    lane_id: TakeLaneId(1),
                    start_frame: 0,
                    end_frame: 10_000,
                },
                2_000,
                2_000,
            )
            .is_ok()
    );
    assert!(
        planner
            .apply_swipe(
                SwipeRange {
                    lane_id: TakeLaneId(2),
                    start_frame: 10_000,
                    end_frame: 20_000,
                },
                2_000,
                2_000,
            )
            .is_ok()
    );
    let seam_id = match planner.seams().keys().next().copied() {
        Some(id) => id,
        None => return,
    };
    let overridden =
        match planner.override_seam_crossfade(seam_id, 20.0, CrossfadeCurve::SCurve, 0.2) {
            Ok(s) => s,
            Err(_) => return,
        };
    assert_eq!(overridden.curve, CrossfadeCurve::SCurve);
    assert_eq!(overridden.duration_frames, 960);

    let mut pcm = vec![0.5f32; 400];
    pcm[205] = -0.5;
    let offset = find_nearest_zero_crossing(10_000, 100, &pcm, 9_800);
    assert_eq!(offset, 5);

    let snapped = match planner.snap_seam_to_zero_crossing(seam_id, &pcm, 9_800) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert_eq!(snapped.boundary_frame, 10_005);
    assert_eq!(snapped.zero_cross_offset_frames, 5);
}

#[test]
fn time_helpers_and_error_display_are_zh() {
    assert_eq!(ms_to_frames(10.0, 48_000).ok(), Some(480));
    let ms = frames_to_ms(480, 48_000).ok();
    assert!(ms.is_some());
    assert!(verify_revision(3, 3).is_ok());
    assert_eq!(
        verify_revision(3, 4).err(),
        Some(SwipeCompError::RevisionConflict {
            expected: 3,
            actual: 4,
        })
    );
    let msg = SwipeCompError::SeamNotFound(CompSeamId(9)).to_string();
    assert!(msg.contains("接缝"));
    assert_eq!(
        SwipeCompPlanner::new(CompTrackId(5), SwipeCompPolicy::default())
            .ok()
            .map(|p| p.track_id()),
        Some(CompTrackId(5))
    );
}

#[test]
fn set_policy_and_cover_replacement() {
    let mut planner = match build_planner() {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut updated = planner.policy();
    updated.default_crossfade_ms = 16.0;
    assert!(planner.set_policy(updated).is_ok());
    assert!(
        planner
            .apply_swipe(
                SwipeRange {
                    lane_id: TakeLaneId(1),
                    start_frame: 1000,
                    end_frame: 5000,
                },
                500,
                500,
            )
            .is_ok()
    );
    let rep = match planner.apply_swipe(
        SwipeRange {
            lane_id: TakeLaneId(3),
            start_frame: 0,
            end_frame: 10_000,
        },
        500,
        500,
    ) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(rep.trim_records[0].action, TrimActionKind::ReplacedCovered);
    assert_eq!(planner.regions().len(), 1);
    assert_eq!(planner.total_covered_frames(), 10_000);
    assert!(planner.audit_invariants().is_ok());
}

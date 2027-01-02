use super::*;

fn sample_region(
    region_id: u64,
    take_lane_id: u64,
    start_frame: u64,
    end_frame: u64,
    pre_handle_frames: u64,
    post_handle_frames: u64,
) -> SwipeRegion {
    SwipeRegion {
        region_id,
        take_lane_id,
        start_frame,
        end_frame,
        source_offset_frames: start_frame + 1000,
        pre_handle_frames,
        post_handle_frames,
    }
}

#[test]
fn equal_power_curve_preserves_unity_energy() -> Result<(), CompingBoundaryError> {
    let steps = 20;
    for i in 0..=steps {
        let pos = i as f64 / steps as f64;
        let (out_g, in_g) = BoundaryCurveKind::EqualPower.eval_gains(pos)?;
        let energy = out_g * out_g + in_g * in_g;
        assert!((energy - 1.0).abs() <= 1e-5);
    }
    Ok(())
}

#[test]
fn all_curves_endpoints_and_labels_zh() -> Result<(), CompingBoundaryError> {
    let kinds = [
        BoundaryCurveKind::EqualPower,
        BoundaryCurveKind::Linear,
        BoundaryCurveKind::SCurve,
        BoundaryCurveKind::Logarithmic,
    ];
    for kind in kinds {
        let (o0, i0) = kind.eval_gains(0.0)?;
        let (o1, i1) = kind.eval_gains(1.0)?;
        assert!((o0 - 1.0).abs() <= 1e-6);
        assert!(i0.abs() <= 1e-6);
        assert!(o1.abs() <= 1e-6);
        assert!((i1 - 1.0).abs() <= 1e-6);
        assert!(!kind.label_zh().is_empty());
    }
    assert_eq!(
        BoundaryCurveKind::Linear.eval_gains(1.5),
        Err(CompingBoundaryError::InvalidPosition)
    );
    Ok(())
}

#[test]
fn crossfade_duration_clamps_to_bounds_and_half_clip() -> Result<(), CompingBoundaryError> {
    let req_over = CrossfadeRequest {
        duration_ms: 120.0,
        ..CrossfadeRequest::default()
    };
    let (frames, by_len, by_bounds) =
        compute_clamped_crossfade_frames(&req_over, 48_000, 10_000, 10_000)?;
    assert_eq!(frames, 2_400);
    assert!(!by_len);
    assert!(by_bounds);

    let req_default = CrossfadeRequest::default();
    let (short_frames, short_by_len, short_by_bounds) =
        compute_clamped_crossfade_frames(&req_default, 48_000, 400, 4_000)?;
    assert_eq!(short_frames, 200);
    assert!(short_by_len);
    assert!(!short_by_bounds);
    Ok(())
}

#[test]
fn default_bounds_match_spec() {
    assert!((default_crossfade_ms() - 10.0).abs() <= f64::EPSILON);
    assert!((min_crossfade_ms() - 2.0).abs() <= f64::EPSILON);
    assert!((max_crossfade_ms() - 50.0).abs() <= f64::EPSILON);
    assert_eq!(OverlapTrimPolicy::AutoCrossfade.label_zh(), "自动交叉淡化");
    assert_eq!(OverlapTrimPolicy::TrimOutgoing.label_zh(), "裁剪前一片段");
    assert_eq!(OverlapTrimPolicy::TrimIncoming.label_zh(), "裁剪后一片段");
    assert_eq!(OverlapTrimPolicy::RejectOverlap.label_zh(), "拒绝重叠");
}

#[test]
fn zero_crossing_snap_respects_radius() {
    let candidates = [9_500, 9_920, 10_040, 10_600];
    assert_eq!(snap_to_zero_crossing(10_000, &candidates, 240), 10_040);
    assert_eq!(snap_to_zero_crossing(10_000, &candidates, 20), 10_000);
}

#[test]
fn overlap_policies_trim_or_reject() -> Result<(), CompingBoundaryError> {
    let regions = [
        sample_region(1, 1, 0, 5_000, 500, 500),
        sample_region(2, 2, 4_200, 9_000, 500, 500),
    ];

    let (out_regions, out_trims) =
        resolve_swipe_overlap(&regions, OverlapTrimPolicy::TrimOutgoing)?;
    assert_eq!(out_regions[0].end_frame, 4_200);
    assert_eq!(out_regions[0].post_handle_frames, 1_300);
    assert_eq!(out_trims.len(), 1);
    assert_eq!(out_trims[0].source_offset_delta, 0);

    let (in_regions, in_trims) = resolve_swipe_overlap(&regions, OverlapTrimPolicy::TrimIncoming)?;
    assert_eq!(in_regions[1].start_frame, 5_000);
    assert_eq!(in_regions[1].pre_handle_frames, 1_300);
    assert_eq!(in_trims[0].source_offset_delta, 800);

    let err = resolve_swipe_overlap(&regions, OverlapTrimPolicy::RejectOverlap);
    assert_eq!(
        err,
        Err(CompingBoundaryError::OverlapRejected {
            left_region_id: 1,
            right_region_id: 2,
        })
    );
    Ok(())
}

#[test]
fn build_plan_creates_seam_for_different_lanes_only() -> Result<(), CompingBoundaryError> {
    let regions = [
        sample_region(1, 10, 0, 10_000, 500, 500),
        sample_region(2, 10, 10_000, 20_000, 500, 500),
        sample_region(3, 20, 20_000, 30_000, 500, 500),
    ];
    let plan = build_comp_boundary_plan(
        &regions,
        48_000,
        &CrossfadeRequest::default(),
        OverlapTrimPolicy::AutoCrossfade,
        &[19_980],
    )?;
    assert_eq!(plan.active_take_lanes.len(), 2);
    assert_eq!(plan.seams.len(), 1);
    let seam = plan
        .seams
        .get(&2)
        .ok_or(CompingBoundaryError::RegionNotFound(2))?;
    assert_eq!(seam.left_take_lane_id, 10);
    assert_eq!(seam.right_take_lane_id, 20);
    assert_eq!(seam.snapped_frame, 19_980);
    assert_eq!(seam.duration_frames, 480);
    assert!((seam.duration_ms - 10.0).abs() <= 1e-4);
    Ok(())
}

#[test]
fn slide_seam_boundary_updates_handles_and_offsets() -> Result<(), CompingBoundaryError> {
    let mut map = BTreeMap::new();
    map.insert(1, sample_region(1, 1, 0, 10_000, 1_000, 1_000));
    map.insert(2, sample_region(2, 2, 10_000, 20_000, 1_000, 1_000));

    let (lt, rt) = slide_seam_boundary(&mut map, 1, 2, 10_400)?;
    assert_eq!(lt.new_end_frame, 10_400);
    assert_eq!(rt.new_start_frame, 10_400);
    assert_eq!(rt.source_offset_delta, 400);

    let left = map.get(&1).ok_or(CompingBoundaryError::RegionNotFound(1))?;
    let right = map.get(&2).ok_or(CompingBoundaryError::RegionNotFound(2))?;
    assert_eq!(left.post_handle_frames, 600);
    assert_eq!(right.pre_handle_frames, 1_400);

    let over = slide_seam_boundary(&mut map, 1, 2, 12_000);
    assert_eq!(
        over,
        Err(CompingBoundaryError::InsufficientHandle {
            region_id: 1,
            required: 1_600,
            available: 600,
        })
    );
    Ok(())
}

#[test]
fn error_messages_are_chinese_and_no_invalid_params() {
    let samples = [
        CompingBoundaryError::InvalidSampleRate,
        CompingBoundaryError::InvalidRegionRange { region_id: 3 },
        CompingBoundaryError::DuplicateRegionId(4),
        CompingBoundaryError::OverlapRejected {
            left_region_id: 1,
            right_region_id: 2,
        },
        CompingBoundaryError::InsufficientHandle {
            region_id: 5,
            required: 100,
            available: 50,
        },
        CompingBoundaryError::NonFiniteParameter,
        CompingBoundaryError::InvalidDurationBounds,
        CompingBoundaryError::InvalidCenterBias,
        CompingBoundaryError::InvalidPosition,
        CompingBoundaryError::RegionNotFound(9),
        CompingBoundaryError::InvalidSlideTarget,
        CompingBoundaryError::FrameOverflow,
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
    assert_eq!(
        ms_to_frames(f64::NAN, 48_000),
        Err(CompingBoundaryError::NonFiniteParameter)
    );
    assert_eq!(
        frames_to_ms(480, 0),
        Err(CompingBoundaryError::InvalidSampleRate)
    );
}

use super::{
    CompBoundaryPolicy, CompLanePlan, CompLaneSpecError, CompSliceId, SeamCrossfadeSpec,
    SeamCurveKind, TakeLaneId, TakeLaneRecord, TrackId, make_seam_key,
};

fn sample_lane(id: u64, pass_index: u32, start: u64, end: u64, handle: u64) -> TakeLaneRecord {
    TakeLaneRecord {
        lane_id: TakeLaneId(id),
        pass_index,
        label_zh: format!("第 {pass_index} 遍"),
        start_tick: start,
        end_tick: end,
        pre_handle_frames: handle,
        post_handle_frames: handle,
        muted: false,
    }
}

fn new_plan() -> CompLanePlan {
    CompLanePlan::new(TrackId(1), CompBoundaryPolicy::default()).unwrap_or_else(|err| {
        unreachable_free_panic(&err);
    })
}

fn unreachable_free_panic(err: &CompLaneSpecError) -> ! {
    assert_eq!(err.to_string(), "");
    loop {}
}

#[test]
fn equal_power_curve_preserves_unity_power() {
    for step in 0..=20 {
        let progress = (step as f64) / 20.0;
        let gains = SeamCurveKind::EqualPower.evaluate_gains(progress);
        assert!(gains.is_ok());
        if let Ok((fade_out, fade_in)) = gains {
            let energy = fade_out * fade_out + fade_in * fade_in;
            assert!((energy - 1.0).abs() <= 1e-5);
        }
    }
    assert_eq!(SeamCurveKind::EqualPower.label_zh(), "等功率");
    assert_eq!(SeamCurveKind::Linear.label_zh(), "线性");
    assert_eq!(SeamCurveKind::SCurve.label_zh(), "S 型曲线");
    assert_eq!(SeamCurveKind::Logarithmic.label_zh(), "对数曲线");
}

#[test]
fn curve_rejects_invalid_progress() {
    assert_eq!(
        SeamCurveKind::Linear.evaluate_gains(-0.01),
        Err(CompLaneSpecError::ProgressOutOfRange)
    );
    assert_eq!(
        SeamCurveKind::SCurve.evaluate_gains(1.01),
        Err(CompLaneSpecError::ProgressOutOfRange)
    );
    assert_eq!(
        SeamCurveKind::Logarithmic.evaluate_gains(f64::NAN),
        Err(CompLaneSpecError::ProgressOutOfRange)
    );
}

#[test]
fn policy_validation_and_frame_clamping() {
    let policy = CompBoundaryPolicy::default();
    assert_eq!(policy.validate(), Ok(()));
    assert_eq!(policy.ms_to_frames(10.0), Ok(480));
    assert_eq!(policy.ticks_to_frames(960), Ok(24_000));

    let clamped = policy.clamp_crossfade_frames(1_000, 600, 800);
    assert_eq!(clamped, Ok((300, true)));

    let normal = policy.clamp_crossfade_frames(480, 10_000, 10_000);
    assert_eq!(normal, Ok((480, false)));

    let bad_rate = CompBoundaryPolicy {
        sample_rate_hz: 0,
        ..policy
    };
    assert!(matches!(
        bad_rate.validate(),
        Err(CompLaneSpecError::InvalidSampleRate { sample_rate_hz: 0 })
    ));

    let bad_xfade = CompBoundaryPolicy {
        min_crossfade_ms: 1.0,
        ..policy
    };
    assert_eq!(
        bad_xfade.validate(),
        Err(CompLaneSpecError::CrossfadeDurationOutOfRange)
    );
}

#[test]
fn quick_swipe_splits_existing_region_and_resolves_seams() {
    let mut plan = new_plan();
    assert!(
        plan.register_take_lane(sample_lane(1, 1, 0, 4_000, 20_000))
            .is_ok()
    );
    assert!(
        plan.register_take_lane(sample_lane(2, 2, 0, 4_000, 20_000))
            .is_ok()
    );

    let mut next_id = 10_u64;
    let mut alloc = || {
        let id = CompSliceId(next_id);
        next_id += 1;
        id
    };

    assert!(
        plan.quick_swipe_assign(TakeLaneId(1), 0, 4_000, &mut alloc)
            .is_ok()
    );
    let updated = plan.quick_swipe_assign(TakeLaneId(2), 1_000, 2_000, &mut alloc);
    assert!(updated.is_ok());
    assert_eq!(plan.slices().len(), 3);
    assert_eq!(plan.slices()[0].take_lane_id, TakeLaneId(1));
    assert_eq!(plan.slices()[0].start_tick, 0);
    assert_eq!(plan.slices()[0].end_tick, 1_000);
    assert_eq!(plan.slices()[1].take_lane_id, TakeLaneId(2));
    assert_eq!(plan.slices()[1].start_tick, 1_000);
    assert_eq!(plan.slices()[1].end_tick, 2_000);
    assert_eq!(plan.slices()[2].take_lane_id, TakeLaneId(1));
    assert_eq!(plan.slices()[2].start_tick, 2_000);
    assert_eq!(plan.slices()[2].end_tick, 4_000);
    assert_eq!(plan.slices()[2].source_offset_frames, 50_000);

    let seams = plan.resolve_seams();
    assert!(seams.is_ok());
    if let Ok(list) = seams {
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].boundary_tick, 1_000);
        assert_eq!(list[0].fade_frames, 480);
        assert_eq!(list[0].left_fade_out_frames, 240);
        assert_eq!(list[0].right_fade_in_frames, 240);
        assert_eq!(list[0].zero_cross_radius_frames, 240);
        assert_eq!(list[1].boundary_tick, 2_000);
    }
}

#[test]
fn split_and_slide_seam_preserve_source_offset_and_check_handles() {
    let mut plan = new_plan();
    assert!(
        plan.register_take_lane(sample_lane(1, 1, 0, 4_000, 10_000))
            .is_ok()
    );
    assert!(
        plan.register_take_lane(sample_lane(2, 2, 0, 4_000, 10_000))
            .is_ok()
    );

    let mut next_id = 1_u64;
    let mut alloc = || {
        let id = CompSliceId(next_id);
        next_id += 1;
        id
    };

    assert!(
        plan.quick_swipe_assign(TakeLaneId(1), 0, 2_000, &mut alloc)
            .is_ok()
    );
    assert!(
        plan.quick_swipe_assign(TakeLaneId(2), 2_000, 4_000, &mut alloc)
            .is_ok()
    );

    let split_res = plan.split_slice_at(CompSliceId(1), CompSliceId(3), 1_000);
    assert!(split_res.is_ok());
    if let Ok((left, right)) = split_res {
        assert_eq!(left.end_tick, 1_000);
        assert_eq!(right.start_tick, 1_000);
        assert_eq!(right.source_offset_frames, 25_000);
    }

    let slide_ok = plan.slide_seam(CompSliceId(3), CompSliceId(2), 2_200);
    assert!(slide_ok.is_ok());
    if let Ok((left, right)) = slide_ok {
        assert_eq!(left.end_tick, 2_200);
        assert_eq!(right.start_tick, 2_200);
        assert_eq!(right.source_offset_frames, 55_000);
    }

    let slide_too_far = plan.slide_seam(CompSliceId(3), CompSliceId(2), 3_000);
    assert_eq!(
        slide_too_far,
        Err(CompLaneSpecError::HandleExhausted {
            required_frames: 20_000,
            available_frames: 10_000,
        })
    );
}

#[test]
fn custom_seam_crossfade_and_protected_track_error_messages() {
    let mut plan = new_plan();
    assert!(
        plan.register_take_lane(sample_lane(1, 1, 0, 2_000, 20_000))
            .is_ok()
    );
    assert!(
        plan.register_take_lane(sample_lane(2, 2, 0, 2_000, 20_000))
            .is_ok()
    );

    let mut next_id = 1_u64;
    let mut alloc = || {
        let id = CompSliceId(next_id);
        next_id += 1;
        id
    };

    assert!(
        plan.quick_swipe_assign(TakeLaneId(1), 0, 1_000, &mut alloc)
            .is_ok()
    );
    assert!(
        plan.quick_swipe_assign(TakeLaneId(2), 1_000, 2_000, &mut alloc)
            .is_ok()
    );

    let key = make_seam_key(CompSliceId(1), CompSliceId(2));
    let spec = SeamCrossfadeSpec {
        duration_ms: 20.0,
        center_bias: 0.5,
        curve: SeamCurveKind::SCurve,
        zero_cross_snap: false,
    };
    assert_eq!(plan.set_seam_crossfade(key, spec), Ok(()));
    if let Ok(seams) = plan.resolve_seams() {
        assert_eq!(seams.len(), 1);
        assert_eq!(seams[0].fade_frames, 960);
        assert_eq!(seams[0].left_fade_out_frames, 240);
        assert_eq!(seams[0].right_fade_in_frames, 720);
        assert_eq!(seams[0].curve, SeamCurveKind::SCurve);
        assert_eq!(seams[0].zero_cross_radius_frames, 0);
    }

    plan.set_protected(true);
    let err = plan.set_seam_crossfade(key, spec);
    assert_eq!(err, Err(CompLaneSpecError::TrackProtected { track_id: 1 }));
    if let Err(e) = err {
        assert!(e.to_string().contains("已锁定或已冻结"));
    }
}

use super::*;

fn make_sine_wave(
    take_lane_id: u64,
    sample_rate_hz: u32,
    freq_hz: f64,
    frames: usize,
    phase: f64,
) -> TakeWaveformBuffer {
    let mut samples = Vec::with_capacity(frames);
    for idx in 0..frames {
        let t = idx as f64 / f64::from(sample_rate_hz);
        let val = (2.0 * PI * freq_hz * t + phase).sin() as f32;
        samples.push(val);
    }
    TakeWaveformBuffer {
        take_lane_id: TakeLaneId(take_lane_id),
        sample_rate_hz,
        samples,
    }
}

fn make_slice(
    id: u64,
    take_id: u64,
    start_frame: u64,
    end_frame: u64,
    source_offset_frames: u64,
) -> CompSliceRecord {
    CompSliceRecord {
        slice_id: CompSliceId(id),
        take_lane_id: TakeLaneId(take_id),
        start_frame,
        end_frame,
        source_offset_frames,
        pre_handle_frames: 4800,
        post_handle_frames: 4800,
        gain_linear: 1.0,
        muted: false,
        fade_in_frames: 0,
        fade_out_frames: 0,
    }
}

#[test]
fn equal_power_and_equal_gain_curve_invariants() -> Result<(), CompCrossfadeError> {
    for step in 0..=100 {
        let t = step as f64 / 100.0;
        let (ep_out, ep_in) = evaluate_crossfade_gains(SeamCurveKind::EqualPower, t)?;
        let power_sum = ep_out * ep_out + ep_in * ep_in;
        assert!((power_sum - 1.0).abs() <= 1e-12);

        let (eg_out, eg_in) = evaluate_crossfade_gains(SeamCurveKind::EqualGain, t)?;
        let gain_sum = eg_out + eg_in;
        assert!((gain_sum - 1.0).abs() <= 1e-12);

        let (sc_out, sc_in) = evaluate_crossfade_gains(SeamCurveKind::SCurve, t)?;
        let s_sum = sc_out + sc_in;
        assert!((s_sum - 1.0).abs() <= 1e-12);

        let (lg_out, lg_in) = evaluate_crossfade_gains(SeamCurveKind::Logarithmic, t)?;
        assert!((0.0..=1.0).contains(&lg_out));
        assert!((0.0..=1.0).contains(&lg_in));
    }
    Ok(())
}

#[test]
fn split_and_quick_swipe_preserve_offsets_and_handles() -> Result<(), CompCrossfadeError> {
    let mut planner =
        CompCrossfadePlanner::new(TimelineTrackId(7), 48_000, SeamCrossfadeSpec::default())?;
    planner.insert_slice(make_slice(1, 10, 0, 24_000, 1000), "插入主唱 Take 1")?;
    planner.split_slice_at(CompSliceId(1), 10_000, CompSliceId(2))?;

    let after_split = planner.sorted_slices();
    assert_eq!(after_split.len(), 2);
    assert_eq!(after_split[0].end_frame, 10_000);
    assert_eq!(after_split[0].post_handle_frames, 4800 + 14_000);
    assert_eq!(after_split[1].start_frame, 10_000);
    assert_eq!(after_split[1].source_offset_frames, 11_000);
    assert_eq!(after_split[1].pre_handle_frames, 4800 + 10_000);

    let mut next_id = 100;
    planner.quick_swipe_assign(TakeLaneId(20), 6_000, 16_000, &mut next_id, 500, 2400)?;
    let swiped = planner.sorted_slices();
    assert_eq!(swiped.len(), 3);
    assert_eq!(swiped[0].take_lane_id, TakeLaneId(10));
    assert_eq!(swiped[0].start_frame, 0);
    assert_eq!(swiped[0].end_frame, 6_000);
    assert_eq!(swiped[1].take_lane_id, TakeLaneId(20));
    assert_eq!(swiped[1].start_frame, 6_000);
    assert_eq!(swiped[1].end_frame, 16_000);
    assert_eq!(swiped[2].take_lane_id, TakeLaneId(10));
    assert_eq!(swiped[2].start_frame, 16_000);
    assert_eq!(swiped[2].end_frame, 24_000);
    assert_eq!(swiped[2].source_offset_frames, 17_000);
    Ok(())
}

#[test]
fn crossfade_duration_is_clamped_to_half_shorter_slice() -> Result<(), CompCrossfadeError> {
    let spec = SeamCrossfadeSpec {
        duration_ms: 40.0,
        center_bias: 0.0,
        curve: SeamCurveKind::EqualPower,
        zero_cross_snap: false,
        snap_radius_ms: 0.0,
    };
    let mut planner = CompCrossfadePlanner::new(TimelineTrackId(1), 48_000, spec)?;
    planner.insert_slice(make_slice(1, 1, 0, 1000, 0), "短片段左")?;
    planner.insert_slice(make_slice(2, 2, 1000, 5000, 0), "长片段右")?;

    let plan = planner.build_plan()?;
    assert_eq!(plan.seams.len(), 1);
    assert_eq!(plan.seams[0].fade_frames, 500);
    assert!(plan.seams[0].power_sum_max_error <= 1e-12);
    assert!(verify_plan_digest(&plan));
    Ok(())
}

#[test]
fn zero_cross_snap_avoids_discontinuity_clicks() -> Result<(), CompCrossfadeError> {
    let sample_rate_hz = 48_000;
    let spec = SeamCrossfadeSpec {
        duration_ms: 10.0,
        center_bias: 0.0,
        curve: SeamCurveKind::EqualPower,
        zero_cross_snap: true,
        snap_radius_ms: 5.0,
    };
    let mut planner = CompCrossfadePlanner::new(TimelineTrackId(3), sample_rate_hz, spec)?;
    planner.register_take_waveform(make_sine_wave(1, sample_rate_hz, 220.0, 48_000, 0.4))?;
    planner.register_take_waveform(make_sine_wave(2, sample_rate_hz, 220.0, 48_000, 1.9))?;
    planner.insert_slice(make_slice(1, 1, 0, 12_000, 0), "插入 Take 1")?;
    planner.insert_slice(make_slice(2, 2, 12_000, 24_000, 12_000), "插入 Take 2")?;

    let plan = planner.build_plan()?;
    assert_eq!(plan.seams.len(), 1);
    let seam = &plan.seams[0];
    assert!(seam.zero_cross_adjusted);
    assert!(seam.snap_shift_frames.abs() <= 240);

    let block = planner.render_comp_block(&plan, 11_000, 2000)?;
    let mut max_step = 0.0_f32;
    for pair in block.windows(2) {
        let diff = (pair[1] - pair[0]).abs();
        if diff > max_step {
            max_step = diff;
        }
    }
    assert!(max_step < 0.08);
    Ok(())
}

#[test]
fn undo_redo_roundtrip_and_snapshot_digest_verification() -> Result<(), CompCrossfadeError> {
    let mut planner =
        CompCrossfadePlanner::new(TimelineTrackId(9), 48_000, SeamCrossfadeSpec::default())?;
    planner.insert_slice(make_slice(1, 1, 0, 20_000, 0), "初始片段")?;
    let initial_snapshot = planner.capture_snapshot();
    assert!(verify_snapshot_digest(&initial_snapshot));

    let mut next_id = 10;
    planner.quick_swipe_assign(TakeLaneId(2), 4_000, 12_000, &mut next_id, 0, 1000)?;
    let seam_key = {
        let plan = planner.build_plan()?;
        assert_eq!(plan.seams.len(), 2);
        plan.seams[0].seam_key
    };
    planner.set_seam_crossfade(
        seam_key,
        SeamCrossfadeSpec {
            duration_ms: 20.0,
            center_bias: 0.25,
            curve: SeamCurveKind::EqualGain,
            zero_cross_snap: true,
            snap_radius_ms: 4.0,
        },
    )?;
    planner.slide_seam(CompSliceId(1), CompSliceId(11), 5_000)?;

    let final_digest = planner.deterministic_digest();
    assert_eq!(planner.undo_depth(), 4);

    for _ in 0..3 {
        planner.undo()?;
    }
    assert_eq!(planner.deterministic_digest(), initial_snapshot.digest);
    assert_eq!(planner.revision(), initial_snapshot.revision);

    for _ in 0..3 {
        planner.redo()?;
    }
    assert_eq!(planner.deterministic_digest(), final_digest);

    let mut tampered = initial_snapshot.clone();
    tampered.revision = tampered.revision.wrapping_add(1);
    assert!(!verify_snapshot_digest(&tampered));
    assert_eq!(
        planner.restore_snapshot(&tampered),
        Err(CompCrossfadeError::SnapshotCorrupted)
    );
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese_and_bounds_checked() -> Result<(), CompCrossfadeError> {
    let bad_rate = CompCrossfadePlanner::new(TimelineTrackId(1), 0, SeamCrossfadeSpec::default());
    assert_eq!(bad_rate.err(), Some(CompCrossfadeError::InvalidSampleRate));

    let bad_spec = SeamCrossfadeSpec {
        duration_ms: 1.0,
        ..SeamCrossfadeSpec::default()
    };
    assert_eq!(
        validate_crossfade_spec(bad_spec),
        Err(CompCrossfadeError::InvalidCrossfadeDuration)
    );

    let err = CompCrossfadeError::InvalidCrossfadeDuration;
    assert_eq!(err.to_string(), "交叉淡化时长超出允许范围（2 至 50 毫秒）");

    let mut planner =
        CompCrossfadePlanner::new(TimelineTrackId(1), 48_000, SeamCrossfadeSpec::default())?;
    assert_eq!(planner.undo(), Err(CompCrossfadeError::NothingToUndo));
    assert_eq!(planner.redo(), Err(CompCrossfadeError::NothingToRedo));
    Ok(())
}

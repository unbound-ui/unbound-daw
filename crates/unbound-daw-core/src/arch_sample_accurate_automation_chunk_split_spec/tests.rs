use super::{
    AutomationCurveKind, AutomationPoint, ChannelId, ChunkSplitConfig, ChunkSplitError,
    MidiEventKind, MidiTriggerEvent, ParameterId, ParameterInitialState, SimdAlignmentPolicy,
    SimdLaneBreakdown, SplitDiagnosticKind, build_chunk_split_plan, evaluate_curve_value,
    verify_split_plan_invariants,
};

fn default_config() -> ChunkSplitConfig {
    ChunkSplitConfig {
        block_frames: 256,
        min_slice_samples: 16,
        simd_alignment: 8,
        max_slices_per_block: 16,
        allow_tail_unaligned: false,
        alignment_policy: SimdAlignmentPolicy::ExactEventBoundary,
    }
}

fn assert_close(actual: f64, target: f64, eps: f64) {
    assert!(
        (actual - target).abs() <= eps,
        "浮点采样值偏差过大：实际={}，目标={}，容差={}",
        actual,
        target,
        eps
    );
}

#[test]
fn test_empty_events_produces_single_full_block_slice() -> Result<(), ChunkSplitError> {
    let config = default_config();
    let initials = [ParameterInitialState {
        channel: ChannelId(1),
        parameter: ParameterId(100),
        initial_value: 0.75,
    }];
    let plan = build_chunk_split_plan(&config, &initials, &[], &[])?;
    assert_eq!(plan.slices.len(), 1);
    assert_eq!(plan.slices[0].start_frame, 0);
    assert_eq!(plan.slices[0].end_frame, 256);
    assert_eq!(plan.slices[0].frame_count, 256);
    assert!(plan.slices[0].simd.is_start_aligned);
    assert!(plan.slices[0].simd.is_length_aligned);
    assert_eq!(plan.slices[0].simd.aligned_frames, 256);
    assert_eq!(plan.slices[0].simd.scalar_tail_frames, 0);
    assert_eq!(plan.metrics.full_simd_aligned_slices, 1);

    let seg = plan.slices[0].parameter_segments.get(&ParameterId(100));
    assert!(seg.is_some());
    if let Some(seg) = seg {
        assert_close(seg.start_value, 0.75, 1e-9);
        assert_close(seg.end_value, 0.75, 1e-9);
        assert!(!seg.has_ramp);
        assert!(!seg.has_step_jump_at_start);
        assert_close(seg.delta_per_sample, 0.0, 1e-12);
    }
    Ok(())
}

#[test]
fn test_multi_channel_automation_and_midi_joint_sort_merge() -> Result<(), ChunkSplitError> {
    let config = default_config();
    let initials = [
        ParameterInitialState {
            channel: ChannelId(1),
            parameter: ParameterId(10),
            initial_value: 0.0,
        },
        ParameterInitialState {
            channel: ChannelId(2),
            parameter: ParameterId(20),
            initial_value: 1.0,
        },
    ];
    let automation = [
        AutomationPoint {
            channel: ChannelId(2),
            parameter: ParameterId(20),
            sample_offset: 128,
            value: 0.2,
            curve: AutomationCurveKind::Step,
            sequence: 2,
        },
        AutomationPoint {
            channel: ChannelId(1),
            parameter: ParameterId(10),
            sample_offset: 64,
            value: 1.0,
            curve: AutomationCurveKind::LinearRamp,
            sequence: 1,
        },
    ];
    let midi = [
        MidiTriggerEvent {
            channel: ChannelId(2),
            sample_offset: 192,
            kind: MidiEventKind::NoteOff {
                note: 60,
                velocity: 0,
            },
            sequence: 3,
            hard_split: true,
        },
        MidiTriggerEvent {
            channel: ChannelId(1),
            sample_offset: 64,
            kind: MidiEventKind::NoteOn {
                note: 60,
                velocity: 100,
            },
            sequence: 1,
            hard_split: true,
        },
    ];

    let plan = build_chunk_split_plan(&config, &initials, &automation, &midi)?;
    assert_eq!(plan.slices.len(), 4);
    assert_eq!(
        plan.slices
            .iter()
            .map(|s| (s.start_frame, s.end_frame))
            .collect::<Vec<_>>(),
        vec![(0, 64), (64, 128), (128, 192), (192, 256)]
    );
    assert_eq!(plan.slices[1].midi_events.len(), 1);
    assert_eq!(plan.slices[1].relative_offset(64), Some(0));
    assert_eq!(plan.slices[1].relative_offset(128), None);
    assert_eq!(plan.slices[3].midi_events.len(), 1);
    assert_eq!(plan.slices[3].relative_offset(192), Some(0));

    if let Some(seg0) = plan.slices[0].parameter_segments.get(&ParameterId(10)) {
        assert_close(seg0.start_value, 0.0, 1e-9);
        assert_close(seg0.end_value, 1.0, 1e-9);
        assert!(seg0.has_ramp);
        assert_close(seg0.delta_per_sample, 1.0 / 64.0, 1e-9);
    }
    if let Some(seg_before_step) = plan.slices[1].parameter_segments.get(&ParameterId(20)) {
        assert_close(seg_before_step.start_value, 1.0, 1e-9);
        assert_close(seg_before_step.end_value, 1.0, 1e-9);
        assert!(!seg_before_step.has_step_jump_at_start);
    }
    if let Some(seg_after_step) = plan.slices[2].parameter_segments.get(&ParameterId(20)) {
        assert_close(seg_after_step.start_value, 0.2, 1e-9);
        assert_close(seg_after_step.end_value, 0.2, 1e-9);
        assert!(seg_after_step.has_step_jump_at_start);
    }
    Ok(())
}

#[test]
fn test_min_slice_anti_fragmentation_and_tail_protection() -> Result<(), ChunkSplitError> {
    let config = ChunkSplitConfig {
        block_frames: 128,
        min_slice_samples: 32,
        simd_alignment: 8,
        max_slices_per_block: 16,
        allow_tail_unaligned: false,
        alignment_policy: SimdAlignmentPolicy::ExactEventBoundary,
    };
    let midi = [
        MidiTriggerEvent {
            channel: ChannelId(1),
            sample_offset: 10,
            kind: MidiEventKind::ControlChange {
                controller: 1,
                value: 40,
            },
            sequence: 1,
            hard_split: false,
        },
        MidiTriggerEvent {
            channel: ChannelId(1),
            sample_offset: 40,
            kind: MidiEventKind::ControlChange {
                controller: 1,
                value: 80,
            },
            sequence: 2,
            hard_split: false,
        },
        MidiTriggerEvent {
            channel: ChannelId(1),
            sample_offset: 55,
            kind: MidiEventKind::ControlChange {
                controller: 1,
                value: 90,
            },
            sequence: 3,
            hard_split: false,
        },
        MidiTriggerEvent {
            channel: ChannelId(1),
            sample_offset: 112,
            kind: MidiEventKind::ControlChange {
                controller: 1,
                value: 120,
            },
            sequence: 4,
            hard_split: false,
        },
    ];

    let plan = build_chunk_split_plan(&config, &[], &[], &midi)?;
    assert_eq!(plan.slices.len(), 2);
    assert_eq!(plan.slices[0].start_frame, 0);
    assert_eq!(plan.slices[0].end_frame, 40);
    assert_eq!(plan.slices[1].start_frame, 40);
    assert_eq!(plan.slices[1].end_frame, 128);
    assert!(plan.metrics.min_actual_slice_frames >= 32);
    assert_eq!(plan.metrics.merged_boundary_count, 3);
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.kind == SplitDiagnosticKind::MergedFragmentedBoundary)
    );
    Ok(())
}

#[test]
fn test_simd_snap_floor_and_snap_nearest_alignment() -> Result<(), ChunkSplitError> {
    let floor_cfg = ChunkSplitConfig {
        block_frames: 128,
        min_slice_samples: 16,
        simd_alignment: 16,
        max_slices_per_block: 16,
        allow_tail_unaligned: false,
        alignment_policy: SimdAlignmentPolicy::SnapFloor,
    };
    let automation = [AutomationPoint {
        channel: ChannelId(1),
        parameter: ParameterId(7),
        sample_offset: 39,
        value: 0.5,
        curve: AutomationCurveKind::LinearRamp,
        sequence: 1,
    }];
    let floor_plan = build_chunk_split_plan(&floor_cfg, &[], &automation, &[])?;
    assert_eq!(floor_plan.slices.len(), 2);
    assert_eq!(floor_plan.slices[0].end_frame, 32);
    assert_eq!(floor_plan.slices[1].start_frame, 32);
    assert_eq!(floor_plan.metrics.simd_snapped_count, 1);
    assert_eq!(floor_plan.metrics.full_simd_aligned_slices, 2);

    let nearest_cfg = ChunkSplitConfig {
        alignment_policy: SimdAlignmentPolicy::SnapNearest,
        ..floor_cfg
    };
    let automation_near = [AutomationPoint {
        channel: ChannelId(1),
        parameter: ParameterId(7),
        sample_offset: 45,
        value: 0.5,
        curve: AutomationCurveKind::LinearRamp,
        sequence: 1,
    }];
    let nearest_plan = build_chunk_split_plan(&nearest_cfg, &[], &automation_near, &[])?;
    assert_eq!(nearest_plan.slices.len(), 2);
    assert_eq!(nearest_plan.slices[0].end_frame, 48);
    assert!(
        nearest_plan
            .diagnostics
            .iter()
            .any(|d| d.kind == SplitDiagnosticKind::SnappedToSimdBoundary)
    );
    Ok(())
}

#[test]
fn test_step_linear_and_exponential_curve_endpoint_sampling() -> Result<(), ChunkSplitError> {
    let config = ChunkSplitConfig {
        block_frames: 100,
        min_slice_samples: 10,
        simd_alignment: 4,
        max_slices_per_block: 16,
        allow_tail_unaligned: false,
        alignment_policy: SimdAlignmentPolicy::ExactEventBoundary,
    };
    let initials = [
        ParameterInitialState {
            channel: ChannelId(1),
            parameter: ParameterId(1),
            initial_value: 0.0,
        },
        ParameterInitialState {
            channel: ChannelId(1),
            parameter: ParameterId(2),
            initial_value: 0.0,
        },
        ParameterInitialState {
            channel: ChannelId(1),
            parameter: ParameterId(3),
            initial_value: 0.25,
        },
    ];
    let automation = [
        AutomationPoint {
            channel: ChannelId(1),
            parameter: ParameterId(1),
            sample_offset: 100,
            value: 10.0,
            curve: AutomationCurveKind::LinearRamp,
            sequence: 1,
        },
        AutomationPoint {
            channel: ChannelId(1),
            parameter: ParameterId(2),
            sample_offset: 100,
            value: 1.0,
            curve: AutomationCurveKind::ExponentialRamp { curvature: 2.0 },
            sequence: 2,
        },
        AutomationPoint {
            channel: ChannelId(1),
            parameter: ParameterId(3),
            sample_offset: 100,
            value: 0.9,
            curve: AutomationCurveKind::Step,
            sequence: 3,
        },
    ];
    let midi = [MidiTriggerEvent {
        channel: ChannelId(1),
        sample_offset: 50,
        kind: MidiEventKind::PitchBend { value: 1024 },
        sequence: 1,
        hard_split: true,
    }];

    let plan = build_chunk_split_plan(&config, &initials, &automation, &midi)?;
    assert_eq!(plan.slices.len(), 2);

    if let Some(lin0) = plan.slices[0].parameter_segments.get(&ParameterId(1)) {
        assert_close(lin0.start_value, 0.0, 1e-9);
        assert_close(lin0.end_value, 5.0, 1e-9);
    }
    if let Some(lin1) = plan.slices[1].parameter_segments.get(&ParameterId(1)) {
        assert_close(lin1.start_value, 5.0, 1e-9);
        assert_close(lin1.end_value, 10.0, 1e-9);
    }

    let mid_exp = evaluate_curve_value(
        0.0,
        1.0,
        0.5,
        AutomationCurveKind::ExponentialRamp { curvature: 2.0 },
    );
    if let Some(exp0) = plan.slices[0].parameter_segments.get(&ParameterId(2)) {
        assert_close(exp0.end_value, mid_exp, 1e-9);
        assert!(exp0.end_value > 0.0 && exp0.end_value < 0.5);
    }
    if let Some(exp1) = plan.slices[1].parameter_segments.get(&ParameterId(2)) {
        assert_close(exp1.start_value, mid_exp, 1e-9);
        assert_close(exp1.end_value, 1.0, 1e-9);
    }

    if let Some(step1) = plan.slices[1].parameter_segments.get(&ParameterId(3)) {
        assert_close(step1.end_value, 0.25, 1e-9);
    }
    if let Some(final_step) = plan.final_parameter_values.get(&ParameterId(3)) {
        assert_close(*final_step, 0.9, 1e-9);
    }

    assert_close(
        evaluate_curve_value(2.0, 8.0, 0.0, AutomationCurveKind::Step),
        2.0,
        1e-9,
    );
    assert_close(
        evaluate_curve_value(2.0, 8.0, 1.0, AutomationCurveKind::Step),
        8.0,
        1e-9,
    );
    assert_close(
        evaluate_curve_value(
            0.0,
            4.0,
            0.5,
            AutomationCurveKind::ExponentialRamp { curvature: 0.0 },
        ),
        2.0,
        1e-9,
    );
    Ok(())
}

#[test]
fn test_deduplication_and_max_slices_truncation() -> Result<(), ChunkSplitError> {
    let config = ChunkSplitConfig {
        block_frames: 256,
        min_slice_samples: 16,
        simd_alignment: 8,
        max_slices_per_block: 3,
        allow_tail_unaligned: false,
        alignment_policy: SimdAlignmentPolicy::ExactEventBoundary,
    };
    let automation = [
        AutomationPoint {
            channel: ChannelId(1),
            parameter: ParameterId(5),
            sample_offset: 64,
            value: 0.1,
            curve: AutomationCurveKind::Step,
            sequence: 1,
        },
        AutomationPoint {
            channel: ChannelId(1),
            parameter: ParameterId(5),
            sample_offset: 64,
            value: 0.8,
            curve: AutomationCurveKind::Step,
            sequence: 2,
        },
    ];
    let midi = [
        MidiTriggerEvent {
            channel: ChannelId(1),
            sample_offset: 32,
            kind: MidiEventKind::ControlChange {
                controller: 7,
                value: 64,
            },
            sequence: 1,
            hard_split: false,
        },
        MidiTriggerEvent {
            channel: ChannelId(1),
            sample_offset: 128,
            kind: MidiEventKind::NoteOn {
                note: 64,
                velocity: 110,
            },
            sequence: 2,
            hard_split: true,
        },
        MidiTriggerEvent {
            channel: ChannelId(1),
            sample_offset: 192,
            kind: MidiEventKind::ProgramChange { program: 12 },
            sequence: 3,
            hard_split: false,
        },
    ];

    let plan = build_chunk_split_plan(&config, &[], &automation, &midi)?;
    assert_eq!(plan.slices.len(), 3);
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.kind == SplitDiagnosticKind::DeduplicatedSameOffsetParameter)
    );
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.kind == SplitDiagnosticKind::TruncatedToMaxSlices)
    );
    if let Some(final_val) = plan.final_parameter_values.get(&ParameterId(5)) {
        assert_close(*final_val, 0.8, 1e-9);
    }
    Ok(())
}

#[test]
fn test_validation_errors_are_simplified_chinese() {
    let invalid_zero = ChunkSplitConfig {
        block_frames: 0,
        ..default_config()
    };
    let err = build_chunk_split_plan(&invalid_zero, &[], &[], &[]);
    assert!(matches!(
        err,
        Err(ChunkSplitError::InvalidBlockFrames { block_frames: 0 })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("音频块帧数无效"));
    }

    let invalid_min = ChunkSplitConfig {
        min_slice_samples: 512,
        ..default_config()
    };
    assert!(matches!(
        build_chunk_split_plan(&invalid_min, &[], &[], &[]),
        Err(ChunkSplitError::InvalidMinSliceSamples { .. })
    ));

    let invalid_simd = ChunkSplitConfig {
        simd_alignment: 6,
        ..default_config()
    };
    assert!(matches!(
        build_chunk_split_plan(&invalid_simd, &[], &[], &[]),
        Err(ChunkSplitError::InvalidSimdAlignment { simd_alignment: 6 })
    ));

    let unaligned_block = ChunkSplitConfig {
        block_frames: 130,
        simd_alignment: 8,
        allow_tail_unaligned: false,
        ..default_config()
    };
    assert!(matches!(
        build_chunk_split_plan(&unaligned_block, &[], &[], &[]),
        Err(ChunkSplitError::BlockNotSimdAligned { .. })
    ));

    let zero_max = ChunkSplitConfig {
        max_slices_per_block: 0,
        ..default_config()
    };
    assert!(matches!(
        build_chunk_split_plan(&zero_max, &[], &[], &[]),
        Err(ChunkSplitError::InvalidMaxSlices { .. })
    ));

    let bad_offset_auto = [AutomationPoint {
        channel: ChannelId(1),
        parameter: ParameterId(1),
        sample_offset: 300,
        value: 0.5,
        curve: AutomationCurveKind::Step,
        sequence: 1,
    }];
    assert!(matches!(
        build_chunk_split_plan(&default_config(), &[], &bad_offset_auto, &[]),
        Err(ChunkSplitError::AutomationOffsetOutOfRange { .. })
    ));

    let bad_nan_auto = [AutomationPoint {
        channel: ChannelId(1),
        parameter: ParameterId(1),
        sample_offset: 16,
        value: f64::NAN,
        curve: AutomationCurveKind::Step,
        sequence: 1,
    }];
    assert!(matches!(
        build_chunk_split_plan(&default_config(), &[], &bad_nan_auto, &[]),
        Err(ChunkSplitError::NonFiniteParameterValue { .. })
    ));

    let bad_curvature = [AutomationPoint {
        channel: ChannelId(1),
        parameter: ParameterId(1),
        sample_offset: 16,
        value: 0.5,
        curve: AutomationCurveKind::ExponentialRamp { curvature: 99.0 },
        sequence: 1,
    }];
    assert!(matches!(
        build_chunk_split_plan(&default_config(), &[], &bad_curvature, &[]),
        Err(ChunkSplitError::InvalidCurveCurvature { .. })
    ));

    let bad_midi_offset = [MidiTriggerEvent {
        channel: ChannelId(1),
        sample_offset: 256,
        kind: MidiEventKind::NoteOn {
            note: 60,
            velocity: 100,
        },
        sequence: 1,
        hard_split: true,
    }];
    assert!(matches!(
        build_chunk_split_plan(&default_config(), &[], &[], &bad_midi_offset),
        Err(ChunkSplitError::MidiOffsetOutOfRange { .. })
    ));

    let bad_midi_note = [MidiTriggerEvent {
        channel: ChannelId(1),
        sample_offset: 16,
        kind: MidiEventKind::NoteOn {
            note: 128,
            velocity: 100,
        },
        sequence: 1,
        hard_split: true,
    }];
    assert!(matches!(
        build_chunk_split_plan(&default_config(), &[], &[], &bad_midi_note),
        Err(ChunkSplitError::InvalidMidiData { .. })
    ));
}

#[test]
fn test_invariant_checker_catches_overlap_gap_and_tail_unaligned() -> Result<(), ChunkSplitError> {
    let tail_cfg = ChunkSplitConfig {
        block_frames: 130,
        min_slice_samples: 16,
        simd_alignment: 8,
        max_slices_per_block: 8,
        allow_tail_unaligned: true,
        alignment_policy: SimdAlignmentPolicy::ExactEventBoundary,
    };
    let midi = [MidiTriggerEvent {
        channel: ChannelId(1),
        sample_offset: 64,
        kind: MidiEventKind::NoteOn {
            note: 60,
            velocity: 90,
        },
        sequence: 1,
        hard_split: true,
    }];
    let base_plan = build_chunk_split_plan(&tail_cfg, &[], &[], &midi)?;
    assert_eq!(base_plan.slices[1].simd.aligned_frames, 64);
    assert_eq!(base_plan.slices[1].simd.scalar_tail_frames, 2);

    let mut overlap_plan = base_plan.clone();
    overlap_plan.slices[1].start_frame = 60;
    overlap_plan.slices[1].frame_count = 70;
    overlap_plan.slices[1].simd = SimdLaneBreakdown::compute(60, 70, 8);
    let overlap_res = verify_split_plan_invariants(&overlap_plan, 1);
    assert!(matches!(
        overlap_res,
        Err(ChunkSplitError::InvariantViolation { .. })
    ));
    if let Err(e) = overlap_res {
        assert!(e.to_string().contains("重叠"));
    }

    let mut gap_plan = base_plan.clone();
    gap_plan.slices[1].start_frame = 68;
    gap_plan.slices[1].frame_count = 62;
    gap_plan.slices[1].simd = SimdLaneBreakdown::compute(68, 62, 8);
    let gap_res = verify_split_plan_invariants(&gap_plan, 1);
    assert!(matches!(
        gap_res,
        Err(ChunkSplitError::InvariantViolation { .. })
    ));
    if let Err(e) = gap_res {
        assert!(e.to_string().contains("空洞"));
    }

    let missing_midi_res = verify_split_plan_invariants(&base_plan, 2);
    assert!(matches!(
        missing_midi_res,
        Err(ChunkSplitError::InvariantViolation { .. })
    ));

    Ok(())
}

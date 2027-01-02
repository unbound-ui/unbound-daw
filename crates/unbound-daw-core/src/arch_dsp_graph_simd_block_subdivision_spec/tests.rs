use std::collections::BTreeMap;

use super::{
    CoalesceMode, DiagnosticCode, DiagnosticSeverity, DspSubBlockSubdivider, EventCategory,
    EventPayload, HostBlockSize, ParameterRamp, RampCurveKind, ScheduledEvent, SimdAlignmentPolicy,
    SimdLaneAlignment, SliceExecutionPath, SubBlockSchedulePlan, SubdivisionError,
    SubdivisionSpecConfig,
};

fn build_ok(config: SubdivisionSpecConfig) -> DspSubBlockSubdivider {
    match DspSubBlockSubdivider::new(config) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "构建调度器失败：{err}");
            loop {}
        }
    }
}

fn plan_ok(
    subdivider: &DspSubBlockSubdivider,
    events: &[ScheduledEvent],
    ramps: &[ParameterRamp],
    bypass: &BTreeMap<u32, bool>,
) -> SubBlockSchedulePlan {
    match subdivider.plan_block(events, ramps, bypass) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "规划子块调度失败：{err}");
            loop {}
        }
    }
}

fn ev(id: u64, node: u32, offset: u32, seq: u64, payload: EventPayload) -> ScheduledEvent {
    ScheduledEvent {
        event_id: id,
        node_id: node,
        sample_offset: offset,
        ingress_sequence: seq,
        payload,
    }
}

fn note_on(id: u64, node: u32, offset: u32, seq: u64, note: u8) -> ScheduledEvent {
    ev(
        id,
        node,
        offset,
        seq,
        EventPayload::MidiNoteOn {
            channel: 0,
            note,
            velocity: 108,
        },
    )
}

fn note_off(id: u64, node: u32, offset: u32, seq: u64, note: u8) -> ScheduledEvent {
    ev(
        id,
        node,
        offset,
        seq,
        EventPayload::MidiNoteOff {
            channel: 0,
            note,
            velocity: 64,
        },
    )
}

fn cc(id: u64, node: u32, offset: u32, seq: u64, controller: u8, value: u8) -> ScheduledEvent {
    ev(
        id,
        node,
        offset,
        seq,
        EventPayload::MidiControlChange {
            channel: 1,
            controller,
            value,
        },
    )
}

fn auto_bp(id: u64, node: u32, offset: u32, seq: u64, param_id: u32, v: f64) -> ScheduledEvent {
    ev(
        id,
        node,
        offset,
        seq,
        EventPayload::AutomationBreakpoint {
            param_id,
            target_value: v,
            curve: RampCurveKind::Linear,
        },
    )
}

fn bypass_ev(
    id: u64,
    node: u32,
    offset: u32,
    seq: u64,
    bypassed: bool,
    xfade: u32,
) -> ScheduledEvent {
    ev(
        id,
        node,
        offset,
        seq,
        EventPayload::BypassToggle {
            bypassed,
            crossfade_samples: xfade,
        },
    )
}

fn ramp(
    param_id: u32,
    node_id: u32,
    start_sample: u32,
    end_sample: u32,
    start_value: f64,
    end_value: f64,
    curve: RampCurveKind,
) -> ParameterRamp {
    ParameterRamp {
        param_id,
        node_id,
        start_sample,
        end_sample,
        start_value,
        end_value,
        curve,
    }
}

#[test]
fn test_empty_block_produces_single_aligned_simd_slice() {
    let sub = build_ok(SubdivisionSpecConfig::default());
    let plan = plan_ok(&sub, &[], &[], &BTreeMap::new());
    assert_eq!((plan.host_block_frames, plan.slices.len()), (256, 1));
    let s = &plan.slices[0];
    assert_eq!(
        (
            s.start_sample,
            s.end_sample,
            s.frame_count,
            s.simd_vector_frames,
            s.scalar_tail_frames
        ),
        (0, 256, 256, 256, 0)
    );
    assert_eq!(s.simd_vector_iterations(), 32);
    assert!(s.is_start_simd_aligned() && s.is_full_simd_aligned());
    assert_eq!(s.execution_path, SliceExecutionPath::PureSimd);
    assert_eq!(s.execution_path.label_zh(), "纯向量化执行");
    assert!(plan.overhead_stats.within_budget);
    assert!(sub.summarize_plan_zh(&plan).contains("符合预算"));
}

#[test]
fn test_standard_host_block_sizes_64_128_256_512_partition_integrity() {
    let cases = [
        (HostBlockSize::Frames64, 64_u32, 16_u32, 48_u32),
        (HostBlockSize::Frames128, 128_u32, 32_u32, 96_u32),
        (HostBlockSize::Frames256, 256_u32, 64_u32, 192_u32),
        (HostBlockSize::Frames512, 512_u32, 128_u32, 384_u32),
    ];
    for (size, total, p1, p2) in cases {
        let sub = build_ok(SubdivisionSpecConfig {
            host_block_size: size,
            ..Default::default()
        });
        let events = [note_on(1, 10, p1, 1, 60), auto_bp(2, 10, p2, 2, 7, 0.75)];
        let plan = plan_ok(&sub, &events, &[], &BTreeMap::new());
        assert_eq!((plan.host_block_frames, plan.slices.len()), (total, 3));
        assert!(sub.verify_plan_invariants(&plan, &events, &[]).is_ok());
    }
}

#[test]
fn test_simd_lane_widths_4_8_16_and_scalar_tail_fallback() {
    let events = [note_on(1, 1, 19, 1, 64), note_off(2, 1, 50, 2, 64)];
    for (align, width, v0, t0) in [
        (SimdLaneAlignment::Lanes4, 4_u32, 16_u32, 3_u32),
        (SimdLaneAlignment::Lanes8, 8_u32, 16_u32, 3_u32),
        (SimdLaneAlignment::Lanes16, 16_u32, 16_u32, 3_u32),
    ] {
        let sub = build_ok(SubdivisionSpecConfig {
            host_block_size: HostBlockSize::Frames128,
            simd_alignment: align,
            coalesce_mode: CoalesceMode::Disabled,
            ..Default::default()
        });
        let plan = plan_ok(&sub, &events, &[], &BTreeMap::new());
        assert_eq!(plan.slices.len(), 3);
        let s0 = &plan.slices[0];
        assert_eq!(
            (
                s0.simd_lane_width,
                s0.simd_vector_frames,
                s0.scalar_tail_frames
            ),
            (width, v0, t0)
        );
        assert_eq!(s0.execution_path, SliceExecutionPath::SimdWithScalarTail);
        assert!(
            plan.diagnostics
                .iter()
                .any(|d| d.code == DiagnosticCode::ScalarTailFallbackTriggered)
        );
        assert!(sub.verify_plan_invariants(&plan, &events, &[]).is_ok());
    }
}

#[test]
fn test_hybrid_alignment_snaps_soft_events_and_keeps_hard_events_exact() {
    let sub = build_ok(SubdivisionSpecConfig {
        host_block_size: HostBlockSize::Frames128,
        simd_alignment: SimdLaneAlignment::Lanes8,
        alignment_policy: SimdAlignmentPolicy::HybridBoundarySnapAndTail {
            snap_tolerance_samples: 2,
        },
        coalesce_mode: CoalesceMode::Disabled,
        ..Default::default()
    });
    let events = [
        note_on(1, 2, 17, 1, 60),
        auto_bp(2, 2, 34, 2, 3, 0.5),
        cc(3, 2, 62, 3, 74, 100),
    ];
    let plan = plan_ok(&sub, &events, &[], &BTreeMap::new());
    let starts: Vec<u32> = plan.slices.iter().map(|s| s.start_sample).collect();
    assert_eq!(starts, vec![0, 17, 32, 64]);
    assert_eq!(plan.overhead_stats.snapped_event_count, 2);
    assert!(sub.verify_plan_invariants(&plan, &events, &[]).is_ok());
}

#[test]
fn test_strict_snap_floor_alignment_eliminates_scalar_tails() {
    let sub = build_ok(SubdivisionSpecConfig {
        host_block_size: HostBlockSize::Frames128,
        simd_alignment: SimdLaneAlignment::Lanes16,
        alignment_policy: SimdAlignmentPolicy::StrictSnapFloor,
        coalesce_mode: CoalesceMode::Disabled,
        ..Default::default()
    });
    let events = [note_on(1, 5, 21, 1, 60), bypass_ev(2, 5, 79, 2, true, 8)];
    let plan = plan_ok(&sub, &events, &[], &BTreeMap::new());
    assert_eq!(plan.overhead_stats.total_scalar_tail_frames, 0);
    assert_eq!(plan.overhead_stats.pure_simd_slice_count, plan.slices.len());
    assert!(
        plan.slices
            .iter()
            .all(|s| s.is_start_simd_aligned() && s.is_full_simd_aligned())
    );
}

#[test]
fn test_coalesce_window_merges_soft_jitter_while_protecting_hard_events() {
    let sub = build_ok(SubdivisionSpecConfig {
        host_block_size: HostBlockSize::Frames128,
        min_sub_block_frames: 8,
        coalesce_mode: CoalesceMode::NeverCoalesceHardEvents,
        ..Default::default()
    });
    let events = [
        note_on(1, 3, 16, 1, 60),
        cc(2, 3, 19, 2, 1, 80),
        auto_bp(3, 3, 21, 3, 10, 0.4),
        note_off(4, 3, 22, 4, 60),
    ];
    let plan = plan_ok(&sub, &events, &[], &BTreeMap::new());
    let starts: Vec<u32> = plan.slices.iter().map(|s| s.start_sample).collect();
    assert_eq!(starts, vec![0, 16, 22]);
    assert_eq!(plan.overhead_stats.coalesced_event_count, 2);
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::EventCoalesced)
    );
    assert!(sub.verify_plan_invariants(&plan, &events, &[]).is_ok());
}

#[test]
fn test_max_sub_block_cap_forces_deterministic_merge_with_warning() {
    let sub = build_ok(SubdivisionSpecConfig {
        host_block_size: HostBlockSize::Frames256,
        coalesce_mode: CoalesceMode::Disabled,
        max_sub_blocks_per_host_block: 4,
        ..Default::default()
    });
    let events = [
        note_on(1, 1, 16, 1, 60),
        note_on(2, 1, 32, 2, 62),
        note_on(3, 1, 64, 3, 64),
        note_on(4, 1, 96, 4, 65),
        note_on(5, 1, 160, 5, 67),
    ];
    let plan = plan_ok(&sub, &events, &[], &BTreeMap::new());
    assert_eq!(plan.slices.len(), 4);
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::MaxSubBlockLimitReached
                && d.severity == DiagnosticSeverity::Warning)
    );
    assert!(sub.verify_plan_invariants(&plan, &events, &[]).is_ok());
}

#[test]
fn test_event_ordering_stability_by_category_and_ingress_sequence() {
    let sub = build_ok(SubdivisionSpecConfig {
        host_block_size: HostBlockSize::Frames128,
        coalesce_mode: CoalesceMode::Disabled,
        ..Default::default()
    });
    let events = [
        auto_bp(10, 4, 32, 9, 1, 0.9),
        note_on(11, 4, 32, 5, 64),
        note_on(12, 4, 32, 2, 60),
        note_off(13, 4, 32, 7, 58),
        bypass_ev(14, 4, 32, 8, false, 4),
        ev(
            15,
            4,
            32,
            6,
            EventPayload::MidiPitchBend {
                channel: 0,
                value: 1200,
            },
        ),
        cc(16, 4, 32, 3, 7, 110),
    ];
    let plan = plan_ok(&sub, &events, &[], &BTreeMap::new());
    let ids: Vec<u64> = plan.slices[1]
        .boundary_events
        .iter()
        .map(|e| e.event_id)
        .collect();
    assert_eq!(ids, vec![14, 13, 12, 11, 16, 15, 10]);
    assert_eq!(
        plan.slices[1].boundary_events[0].category,
        EventCategory::BypassToggle
    );
    assert!(
        plan.ordering_receipt.stable_order_verified && plan.ordering_receipt.tie_group_count >= 1
    );
}

#[test]
fn test_parameter_ramp_split_interpolation_across_all_curve_kinds() {
    let sub = build_ok(SubdivisionSpecConfig {
        host_block_size: HostBlockSize::Frames256,
        coalesce_mode: CoalesceMode::Disabled,
        ..Default::default()
    });
    let events = [note_on(1, 7, 48, 1, 60), note_off(2, 7, 160, 2, 60)];
    let ramps = [
        ramp(1, 7, 0, 256, 0.0, 1.0, RampCurveKind::Linear),
        ramp(
            2,
            7,
            16,
            200,
            0.2,
            0.8,
            RampCurveKind::Exponential { tension: 2.0 },
        ),
        ramp(3, 7, 32, 224, -1.0, 1.0, RampCurveKind::SCurve),
        ramp(4, 7, 0, 128, 0.0, 1.0, RampCurveKind::Step),
    ];
    let plan = plan_ok(&sub, &events, &ramps, &BTreeMap::new());
    assert_eq!(plan.ramp_verifications.len(), 4);
    for v in &plan.ramp_verifications {
        assert!(v.continuity_verified && v.boundary_fidelity_verified && v.segment_count >= 2);
        assert!(v.max_abs_error <= 1.0e-6 && v.rms_error <= 1.0e-6 && v.probe_sample_count > 0);
    }
    assert!(sub.verify_plan_invariants(&plan, &events, &ramps).is_ok());
}

#[test]
fn test_bypass_state_propagation_and_crossfade_clamping_diagnostic() {
    let sub = build_ok(SubdivisionSpecConfig {
        host_block_size: HostBlockSize::Frames128,
        coalesce_mode: CoalesceMode::Disabled,
        ..Default::default()
    });
    let initial = BTreeMap::from([(9_u32, false)]);
    let events = [
        bypass_ev(1, 9, 32, 1, true, 64),
        bypass_ev(2, 9, 48, 2, false, 8),
    ];
    let plan = plan_ok(&sub, &events, &[], &initial);
    assert_eq!(plan.slices[0].bypass_states.get(&9), Some(&false));
    assert_eq!(plan.slices[1].bypass_states.get(&9), Some(&true));
    assert_eq!(plan.slices[2].bypass_states.get(&9), Some(&false));
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::BypassCrossfadeClamped
                && d.severity == DiagnosticSeverity::Warning)
    );
}

#[test]
fn test_overhead_budget_exceeded_emits_warning_and_accurate_ratios() {
    let sub = build_ok(SubdivisionSpecConfig {
        host_block_size: HostBlockSize::Frames64,
        simd_alignment: SimdLaneAlignment::Lanes16,
        coalesce_mode: CoalesceMode::Disabled,
        per_slice_dispatch_cycles: 120,
        max_overhead_ratio: 0.25,
        ..Default::default()
    });
    let events = [
        note_on(1, 1, 5, 1, 60),
        note_on(2, 1, 13, 2, 62),
        note_on(3, 1, 29, 3, 64),
        note_on(4, 1, 43, 4, 65),
    ];
    let plan = plan_ok(&sub, &events, &[], &BTreeMap::new());
    let st = &plan.overhead_stats;
    assert!(!st.within_budget && st.overhead_ratio > 0.25 && st.overhead_cycles() > 0.0);
    assert!((st.simd_utilization_ratio + st.scalar_fallback_ratio - 1.0).abs() < 1.0e-12);
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::OverheadBudgetExceeded
                && d.severity == DiagnosticSeverity::Warning)
    );
}

#[test]
fn test_validation_errors_are_100_percent_simplified_chinese() {
    let bad_cfgs = [
        (
            SubdivisionSpecConfig {
                host_block_size: HostBlockSize::Custom(10),
                ..Default::default()
            },
            "宿主主缓冲块长度",
        ),
        (
            SubdivisionSpecConfig {
                sample_rate_hz: 1_000,
                ..Default::default()
            },
            "采样率",
        ),
    ];
    for (cfg, kw) in bad_cfgs {
        match DspSubBlockSubdivider::new(cfg) {
            Err(err) => assert!(err.to_string().contains(kw)),
            Ok(_) => assert!(false, "非法配置应当返回错误"),
        }
    }

    let sub = build_ok(SubdivisionSpecConfig::default());
    let empty = BTreeMap::new();
    let dup = [note_on(42, 1, 8, 1, 60), note_off(42, 1, 16, 2, 60)];
    assert!(matches!(
        sub.plan_block(&dup, &[], &empty),
        Err(SubdivisionError::DuplicateEventId(42))
    ));
    assert!(matches!(
        sub.plan_block(&[note_on(1, 1, 256, 1, 60)], &[], &empty),
        Err(SubdivisionError::EventOffsetOutOfRange { .. })
    ));
    let bad_midi = [ev(
        9,
        1,
        8,
        1,
        EventPayload::MidiNoteOn {
            channel: 18,
            note: 60,
            velocity: 100,
        },
    )];
    assert!(matches!(
        sub.plan_block(&bad_midi, &[], &empty),
        Err(SubdivisionError::InvalidMidiValue { .. })
    ));
    assert!(matches!(
        sub.plan_block(&[auto_bp(10, 1, 16, 1, 7, f64::NAN)], &[], &empty),
        Err(SubdivisionError::NonFiniteParameterValue(..))
    ));
    let overlap = [
        ramp(3, 1, 0, 80, 0.0, 1.0, RampCurveKind::Linear),
        ramp(3, 1, 64, 128, 1.0, 0.0, RampCurveKind::Linear),
    ];
    assert!(matches!(
        sub.plan_block(&[], &overlap, &empty),
        Err(SubdivisionError::OverlappingParamRamp { .. })
    ));
}

#[test]
fn test_deterministic_repeatability_and_config_accessor() {
    let config = SubdivisionSpecConfig {
        sample_rate_hz: 96_000,
        alignment_policy: SimdAlignmentPolicy::HybridBoundarySnapAndTail {
            snap_tolerance_samples: 3,
        },
        coalesce_mode: CoalesceMode::MergeIntoPrecedingBoundary,
        max_sub_blocks_per_host_block: 16,
        ..Default::default()
    };
    let sub = build_ok(config.clone());
    assert_eq!(sub.config(), &config);
    let events = vec![
        auto_bp(3, 12, 65, 3, 2, 0.7),
        note_on(1, 12, 16, 1, 64),
        cc(2, 12, 20, 2, 1, 90),
        bypass_ev(4, 12, 130, 4, true, 16),
    ];
    let ramps = [ramp(2, 12, 0, 256, 0.1, 0.9, RampCurveKind::Linear)];
    let plan_a = plan_ok(&sub, &events, &ramps, &BTreeMap::new());
    assert_eq!(plan_a, plan_ok(&sub, &events, &ramps, &BTreeMap::new()));
    if let Ok(r) = sub.verify_plan_invariants(&plan_a, &events, &ramps) {
        assert!(
            r.partition_contiguous
                && r.event_conservation_ok
                && r.ordering_stability_ok
                && r.ramp_continuity_ok
                && r.simd_accounting_ok
        );
        assert!(r.audit_summary_zh.contains("全部通过"));
    } else {
        assert!(false, "不变量审计应当通过");
    }
}

use super::{
    BoundViolationCode, LoopPunchSpec, LoopRegionSpec, OverlapPolicy, OverrunPolicy,
    PunchRegionSpec, SpanBound, TimelineLimits, TrackPunchOverride, TransportMode, TransportState,
    audit_track_punch_overrides, export_manifest, normalize_loop_punch_spec, step_transport_window,
    validate_loop_punch_spec, verify_manifest,
};

fn sample_spec() -> LoopPunchSpec {
    LoopPunchSpec {
        limits: TimelineLimits::default_samples(100_000, 48_000),
        loop_region: LoopRegionSpec {
            enabled: true,
            span: SpanBound::new(10_000, 50_000),
            skip_mode: false,
            repeat_limit: None,
        },
        punch_region: PunchRegionSpec {
            enabled: true,
            span: SpanBound::new(20_000, 40_000),
            auto_record: true,
            pre_roll_len: 4_000,
            post_roll_len: 6_000,
            link_to_loop: false,
        },
        overlap_policy: OverlapPolicy::RequireContainedInLoop,
        overrun_policy: OverrunPolicy::Reject,
    }
}

#[test]
fn valid_spec_passes_and_manifest_roundtrips() {
    let spec = sample_spec();
    assert!(validate_loop_punch_spec(&spec).is_ok());
    let Ok(normalized) = normalize_loop_punch_spec(&spec) else {
        assert!(false, "合法规范应通过规范化");
        return;
    };
    assert_eq!(normalized.adjusted_fields, 0);
    let manifest = export_manifest(&normalized);
    assert!(verify_manifest(&normalized, &manifest).is_ok());
    let tampered = manifest.replace("40000", "40001");
    let Err(err) = verify_manifest(&normalized, &tampered) else {
        assert!(false, "篡改后的清单必须被拒绝");
        return;
    };
    assert_eq!(err.code, BoundViolationCode::ManifestMismatch);
}

#[test]
fn rejects_inverted_empty_and_out_of_bounds_spans() {
    let mut spec = sample_spec();
    spec.loop_region.span = SpanBound::new(30_000, 20_000);
    spec.punch_region.span = SpanBound::new(90_000, 120_000);
    spec.punch_region.pre_roll_len = 95_000;
    spec.punch_region.post_roll_len = 10_000;
    let Err(violations) = validate_loop_punch_spec(&spec) else {
        assert!(false, "非法区间应返回违规列表");
        return;
    };
    let codes: Vec<BoundViolationCode> = violations.iter().map(|v| v.code).collect();
    assert!(codes.contains(&BoundViolationCode::LoopInverted));
    assert!(codes.contains(&BoundViolationCode::PunchOutOfTimeline));
    assert!(codes.contains(&BoundViolationCode::PunchPreRollUnderflow));
    assert!(codes.contains(&BoundViolationCode::PunchPostRollOverflow));
}

#[test]
fn rejects_linked_mismatch_and_skip_mode_conflict() {
    let mut spec = sample_spec();
    spec.loop_region.skip_mode = true;
    spec.punch_region.link_to_loop = true;
    let Err(violations) = validate_loop_punch_spec(&spec) else {
        assert!(false, "联动不一致与跳过模式冲突必须报错");
        return;
    };
    let codes: Vec<BoundViolationCode> = violations.iter().map(|v| v.code).collect();
    assert!(codes.contains(&BoundViolationCode::PunchLinkedMismatch));
    assert!(codes.contains(&BoundViolationCode::SkipModeWithAutoPunchConflict));
}

#[test]
fn normalizes_clamp_to_loop_and_rolls() {
    let mut spec = sample_spec();
    spec.punch_region.span = SpanBound::new(5_000, 60_000);
    spec.punch_region.pre_roll_len = 20_000;
    spec.punch_region.post_roll_len = 80_000;
    spec.overrun_policy = OverrunPolicy::ClampToLoop;
    let Ok(normalized) = normalize_loop_punch_spec(&spec) else {
        assert!(false, "ClampToLoop 策略应成功收敛区间");
        return;
    };
    assert_eq!(normalized.punch_region.span, SpanBound::new(10_000, 50_000));
    assert_eq!(normalized.punch_region.pre_roll_len, 10_000);
    assert_eq!(normalized.punch_region.post_roll_len, 50_000);
    assert!(normalized.adjusted_fields >= 3);
}

#[test]
fn normalizes_disable_punch_when_outside_loop() {
    let mut spec = sample_spec();
    spec.punch_region.span = SpanBound::new(60_000, 70_000);
    spec.overrun_policy = OverrunPolicy::DisablePunch;
    let Ok(normalized) = normalize_loop_punch_spec(&spec) else {
        assert!(false, "DisablePunch 策略应禁用越界穿入穿出");
        return;
    };
    assert!(!normalized.punch_region.enabled);
}

#[test]
fn transport_steps_across_loop_wrap_and_records_punch_segments() {
    let spec = sample_spec();
    let Ok(normalized) = normalize_loop_punch_spec(&spec) else {
        assert!(false, "合法规范应通过规范化");
        return;
    };
    let state = TransportState::at(15_000);
    let outcome = step_transport_window(&normalized, state, TransportMode::Record, 60_000);
    assert_eq!(outcome.wrapped_count, 1);
    assert_eq!(outcome.next_state.pass_index, 1);
    assert_eq!(outcome.next_state.playhead, 35_000);
    assert_eq!(outcome.segments.len(), 2);
    assert_eq!(outcome.segments[0].start, 20_000);
    assert_eq!(outcome.segments[0].end, 40_000);
    assert_eq!(outcome.segments[0].pass_index, 0);
    assert_eq!(outcome.segments[1].start, 20_000);
    assert_eq!(outcome.segments[1].end, 35_000);
    assert_eq!(outcome.segments[1].pass_index, 1);
    assert!(outcome.entered_punch);
    assert!(outcome.exited_punch);
}

#[test]
fn audit_summarizes_valid_and_invalid_track_overrides() {
    let base = sample_spec();
    let overrides = vec![
        TrackPunchOverride {
            track_id: "vocal".to_string(),
            punch: SpanBound::new(12_000, 28_000).pipe_into_punch(),
        },
        TrackPunchOverride {
            track_id: "guitar".to_string(),
            punch: SpanBound::new(5_000, 25_000).pipe_into_punch(),
        },
    ];
    let summary = audit_track_punch_overrides(&base, &overrides);
    assert_eq!(summary.track_count, 2);
    assert_eq!(summary.valid_tracks, 1);
    assert_eq!(summary.invalid_tracks, 1);
    assert!(summary.has_blocking_issues);
    assert!(summary.invalid_track_ids.contains("guitar"));
    assert_eq!(
        summary
            .violation_counts
            .get(&BoundViolationCode::PunchNotContainedInLoop),
        Some(&1)
    );
}

trait PunchHelper {
    fn pipe_into_punch(self) -> PunchRegionSpec;
}

impl PunchHelper for SpanBound {
    fn pipe_into_punch(self) -> PunchRegionSpec {
        PunchRegionSpec {
            enabled: true,
            span: self,
            auto_record: true,
            pre_roll_len: 0,
            post_roll_len: 0,
            link_to_loop: false,
        }
    }
}

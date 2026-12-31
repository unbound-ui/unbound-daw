use super::{
    AutomationBreakpoint, DEFAULT_JUMP_THRESHOLD, DEFAULT_MAX_VALUE_ERROR,
    DEFAULT_MIN_COMPRESSION_RATIO, DEFAULT_PPQ, DEFAULT_SAME_TICK_JUMP_EPSILON, FNV1A_OFFSET_BASIS,
    FNV1A_PRIME, LaneReductionConfig, LaneReductionError, MAX_LANE_POINTS,
    MIN_POINTS_FOR_REDUCTION, ProtectionReason, ReductionCurveShape, SUBNORMAL_FLUSH_THRESHOLD,
    compute_lane_digest, detect_protected_indices, flush_subnormal, ppq_ticks_to_seconds,
    reduce_automation_lane, restore_from_snapshot, validate_breakpoints, vertical_error_on_ppq,
};

fn assert_approx(actual: f64, expected: f64, tolerance: f64) {
    let diff = (actual - expected).abs();
    assert!(
        diff <= tolerance,
        "数值偏差超出容差: actual={actual}, expected={expected}, diff={diff}, tolerance={tolerance}"
    );
}

#[test]
fn test_constants_and_shape_tags() {
    assert_eq!(DEFAULT_PPQ, 960);
    assert_approx(DEFAULT_MAX_VALUE_ERROR, 0.01, 1.0e-12);
    assert_approx(DEFAULT_JUMP_THRESHOLD, 0.15, 1.0e-12);
    assert_approx(DEFAULT_MIN_COMPRESSION_RATIO, 0.70, 1.0e-12);
    assert_approx(DEFAULT_SAME_TICK_JUMP_EPSILON, 1.0e-6, 1.0e-12);
    assert_eq!(MIN_POINTS_FOR_REDUCTION, 2);
    assert_eq!(MAX_LANE_POINTS, 65_536);
    assert_eq!(SUBNORMAL_FLUSH_THRESHOLD, 1.0e-24);
    assert_eq!(FNV1A_OFFSET_BASIS, 0xcbf2_9ce4_8422_2325);
    assert_eq!(FNV1A_PRIME, 0x0100_0000_01b3);

    assert_eq!(ReductionCurveShape::Linear.tag(), 1);
    assert_eq!(ReductionCurveShape::Step.tag(), 2);
    assert_eq!(ReductionCurveShape::Exponential.tag(), 3);
    assert_eq!(ReductionCurveShape::Smooth.tag(), 4);

    assert_eq!(ProtectionReason::StartEndpoint.label_zh(), "起始端点");
    assert_eq!(ProtectionReason::EndEndpoint.label_zh(), "结束端点");
    assert_eq!(ProtectionReason::StepCurve.label_zh(), "阶跃曲线断点");
    assert_eq!(ProtectionReason::JumpDiscontinuity.label_zh(), "大幅跳变点");
    assert_eq!(ProtectionReason::LockedBreakpoint.label_zh(), "锁定断点");
    assert_eq!(
        ProtectionReason::SameTickBoundary.label_zh(),
        "同刻跳变边界"
    );
}

#[test]
fn test_dense_linear_ramp_achieves_target_compression_and_error_bound() {
    let mut points = Vec::new();
    for i in 0..240_u64 {
        let ratio = i as f64 / 239.0;
        let ripple = ((i as f64) * 0.35).sin() * 0.004;
        let value = (ratio + ripple).clamp(0.0, 1.0);
        points.push(AutomationBreakpoint::linear(i * 40, value));
    }

    let config = LaneReductionConfig::standard();
    let result = match reduce_automation_lane("track-1-volume", &points, &config) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    assert!(result.audit.meets_error_bound);
    assert!(result.audit.meets_compression_target);
    assert!(result.audit.compression_ratio >= 0.70);
    assert!(result.audit.max_vertical_error <= config.max_value_error);
    assert_eq!(result.audit.input_count, 240);
    assert_eq!(result.audit.output_count, result.points.len());
    assert_eq!(
        result.audit.removed_count,
        result.audit.input_count - result.audit.output_count
    );
    assert_eq!(result.points[0].tick_ppq, points[0].tick_ppq);
    assert_eq!(
        result.points[result.points.len() - 1].tick_ppq,
        points[points.len() - 1].tick_ppq
    );
    assert_eq!(result.audit.protected_count, result.protected.len());
    assert_eq!(
        result
            .audit
            .protected_reasons
            .get(&ProtectionReason::StartEndpoint)
            .copied(),
        Some(1)
    );
    assert_eq!(
        result
            .audit
            .protected_reasons
            .get(&ProtectionReason::EndEndpoint)
            .copied(),
        Some(1)
    );
}

#[test]
fn test_lossless_linear_removes_only_collinear_points() {
    let points = vec![
        AutomationBreakpoint::linear(0, 0.0),
        AutomationBreakpoint::linear(240, 0.25),
        AutomationBreakpoint::linear(480, 0.5),
        AutomationBreakpoint::linear(720, 0.75),
        AutomationBreakpoint::linear(960, 1.0),
    ];
    let mut config = LaneReductionConfig::lossless_linear();
    config.jump_threshold = 0.5;
    config.min_compression_ratio = 0.5;

    let result = match reduce_automation_lane("collinear", &points, &config) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(result.points.len(), 2);
    assert_approx(result.audit.max_vertical_error, 0.0, 1.0e-12);
    assert!(result.audit.worst_error_tick_ppq.is_none());
    assert!(result.audit.meets_error_bound);
    assert!(result.audit.meets_compression_target);
}

#[test]
fn test_protects_step_curve_locked_and_discontinuity_points() {
    let points = vec![
        AutomationBreakpoint::linear(0, 0.1),
        AutomationBreakpoint::linear(120, 0.1),
        AutomationBreakpoint::step(240, 0.1),
        AutomationBreakpoint::linear(240, 0.8),
        AutomationBreakpoint::linear(360, 0.8),
        AutomationBreakpoint::new(480, 0.8, ReductionCurveShape::Smooth, true),
        AutomationBreakpoint::linear(600, 0.8),
        AutomationBreakpoint::new(720, 0.5, ReductionCurveShape::Exponential, false),
        AutomationBreakpoint::linear(840, 0.5),
        AutomationBreakpoint::linear(960, 0.5),
    ];
    let config = LaneReductionConfig::standard();
    let protected_map = detect_protected_indices(&points, &config);

    assert_eq!(
        protected_map.get(&0),
        Some(&ProtectionReason::StartEndpoint)
    );
    assert_eq!(protected_map.get(&9), Some(&ProtectionReason::EndEndpoint));
    assert_eq!(protected_map.get(&2), Some(&ProtectionReason::StepCurve));
    assert_eq!(protected_map.get(&3), Some(&ProtectionReason::StepCurve));
    assert_eq!(
        protected_map.get(&5),
        Some(&ProtectionReason::LockedBreakpoint)
    );
    assert_eq!(
        protected_map.get(&6),
        Some(&ProtectionReason::JumpDiscontinuity)
    );
    assert_eq!(
        protected_map.get(&7),
        Some(&ProtectionReason::JumpDiscontinuity)
    );

    let result = match reduce_automation_lane("protected-lane", &points, &config) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(result.points.iter().any(|p| p.locked));
    assert!(
        result
            .points
            .iter()
            .any(|p| p.curve_shape == ReductionCurveShape::Step)
    );
    assert!(
        result
            .points
            .iter()
            .any(|p| p.tick_ppq == 240 && (p.value - 0.8).abs() < 1.0e-12)
    );
}

#[test]
fn test_same_tick_boundary_protection() {
    let points = vec![
        AutomationBreakpoint::linear(0, 0.2),
        AutomationBreakpoint::linear(480, 0.2),
        AutomationBreakpoint::linear(480, 0.9),
        AutomationBreakpoint::linear(960, 0.9),
    ];
    let mut config = LaneReductionConfig::standard();
    config.jump_threshold = 2.0;

    let protected_map = detect_protected_indices(&points, &config);
    assert_eq!(
        protected_map.get(&1),
        Some(&ProtectionReason::SameTickBoundary)
    );
    assert_eq!(
        protected_map.get(&2),
        Some(&ProtectionReason::SameTickBoundary)
    );

    let result = match reduce_automation_lane("same-tick", &points, &config) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(result.points.len(), 4);
}

#[test]
fn test_undo_snapshot_restore_and_tamper_detection() {
    let points = vec![
        AutomationBreakpoint::linear(0, 0.0),
        AutomationBreakpoint::linear(120, 0.002),
        AutomationBreakpoint::linear(240, 0.001),
        AutomationBreakpoint::linear(480, 0.0),
    ];
    let config = LaneReductionConfig::standard();
    let result = match reduce_automation_lane("snapshot-lane", &points, &config) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    assert_eq!(result.undo_snapshot.lane_id, "snapshot-lane");
    assert_eq!(result.undo_snapshot.ppq, DEFAULT_PPQ);
    assert_eq!(
        result.undo_snapshot.original_digest,
        compute_lane_digest(DEFAULT_PPQ, &points)
    );
    assert_eq!(
        result.undo_snapshot.reduced_digest,
        compute_lane_digest(DEFAULT_PPQ, &result.points)
    );

    let restored = match result.undo_snapshot.restore() {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(restored, points);

    let mut tampered = result.undo_snapshot.clone();
    tampered.original_points[1].value = 0.5;
    let err = match restore_from_snapshot(&tampered) {
        Ok(_) => return,
        Err(error) => error,
    };
    assert!(matches!(err, LaneReductionError::SnapshotMismatch { .. }));
    assert!(err.to_string().contains("撤回快照校验失败"));

    let mut empty = result.undo_snapshot;
    empty.original_points.clear();
    let empty_err = match empty.restore() {
        Ok(_) => return,
        Err(error) => error,
    };
    assert_eq!(empty_err, LaneReductionError::SnapshotEmpty);
    assert_eq!(empty_err.to_string(), "撤回快照为空，无法恢复自动化断点");
}

#[test]
fn test_empty_and_single_point_lanes() {
    let config = LaneReductionConfig::standard();

    let empty_result = match reduce_automation_lane("empty", &[], &config) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert!(empty_result.points.is_empty());
    assert_eq!(empty_result.audit.input_count, 0);
    assert_eq!(empty_result.audit.output_count, 0);
    assert!(empty_result.audit.meets_error_bound);
    assert!(!empty_result.audit.meets_compression_target);

    let single = vec![AutomationBreakpoint::linear(960, 0.5)];
    let single_result = match reduce_automation_lane("single", &single, &config) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(single_result.points, single);
    assert_eq!(single_result.audit.removed_count, 0);
}

#[test]
fn test_vertical_error_and_ppq_time_conversion_and_subnormal_flush() {
    let start = AutomationBreakpoint::linear(0, 0.0);
    let end = AutomationBreakpoint::linear(1000, 1.0);
    let mid = AutomationBreakpoint::linear(500, 0.6);
    assert_approx(vertical_error_on_ppq(mid, start, end), 0.1, 1.0e-12);
    assert_approx(
        vertical_error_on_ppq(
            AutomationBreakpoint::linear(0, 0.7),
            AutomationBreakpoint::linear(0, 0.2),
            AutomationBreakpoint::linear(0, 0.5),
        ),
        0.5,
        1.0e-12,
    );

    assert_eq!(flush_subnormal(1.0e-30), 0.0);
    assert_eq!(flush_subnormal(-0.0), 0.0);
    assert_approx(flush_subnormal(0.25), 0.25, 1.0e-12);

    let sec = match ppq_ticks_to_seconds(960, 960, 120.0) {
        Ok(value) => value,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_approx(sec, 0.5, 1.0e-12);

    let bad_ppq = ppq_ticks_to_seconds(960, 0, 120.0);
    assert_eq!(bad_ppq, Err(LaneReductionError::InvalidPpq { ppq: 0 }));

    let bad_bpm = ppq_ticks_to_seconds(960, 960, f64::NAN);
    assert!(matches!(
        bad_bpm,
        Err(LaneReductionError::InvalidTempoBpm { .. })
    ));
}

#[test]
fn test_error_messages_are_chinese_and_exhaustive() {
    let mut cfg = LaneReductionConfig::standard();
    cfg.ppq = 0;
    assert!(
        cfg.validate()
            .err()
            .is_some_and(|e| e.to_string().contains("PPQ"))
    );

    let mut cfg = LaneReductionConfig::standard();
    cfg.max_value_error = -0.1;
    assert!(
        cfg.validate()
            .err()
            .is_some_and(|e| e.to_string().contains("最大允许误差界"))
    );

    let mut cfg = LaneReductionConfig::standard();
    cfg.jump_threshold = f64::INFINITY;
    assert!(
        cfg.validate()
            .err()
            .is_some_and(|e| e.to_string().contains("跳变保护阈值"))
    );

    let mut cfg = LaneReductionConfig::standard();
    cfg.min_value = 1.0;
    cfg.max_value = 0.0;
    assert!(
        cfg.validate()
            .err()
            .is_some_and(|e| e.to_string().contains("参数值域无效"))
    );

    let mut cfg = LaneReductionConfig::standard();
    cfg.min_compression_ratio = 1.2;
    assert!(
        cfg.validate()
            .err()
            .is_some_and(|e| e.to_string().contains("目标压缩率"))
    );

    let mut cfg = LaneReductionConfig::standard();
    cfg.same_tick_jump_epsilon = -1.0;
    assert!(
        cfg.validate()
            .err()
            .is_some_and(|e| e.to_string().contains("同刻跳变容差"))
    );

    let config = LaneReductionConfig::standard();
    let non_finite = vec![AutomationBreakpoint::linear(0, f64::NAN)];
    assert!(
        validate_breakpoints(&non_finite, &config)
            .err()
            .is_some_and(|e| e.to_string().contains("不是有限数值"))
    );

    let out_of_range = vec![AutomationBreakpoint::linear(0, 1.5)];
    assert!(
        validate_breakpoints(&out_of_range, &config)
            .err()
            .is_some_and(|e| e.to_string().contains("超出允许值域"))
    );

    let unsorted = vec![
        AutomationBreakpoint::linear(480, 0.2),
        AutomationBreakpoint::linear(240, 0.4),
    ];
    assert!(
        validate_breakpoints(&unsorted, &config)
            .err()
            .is_some_and(|e| e.to_string().contains("未按非递减排序"))
    );

    let too_many: Vec<AutomationBreakpoint> = (0..=MAX_LANE_POINTS)
        .map(|i| AutomationBreakpoint::linear(i as u64, 0.5))
        .collect();
    assert!(
        validate_breakpoints(&too_many, &config)
            .err()
            .is_some_and(|e| e.to_string().contains("超过上限"))
    );

    let bpm_err = LaneReductionError::InvalidTempoBpm { bpm: 0.0 };
    assert!(bpm_err.to_string().contains("曲速（BPM）"));
}

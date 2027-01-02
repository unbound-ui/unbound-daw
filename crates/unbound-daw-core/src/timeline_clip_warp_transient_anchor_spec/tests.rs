use super::{
    AnchorViolationCode, WarpAnchor, WarpRatioPolicy, format_errors_zh, validate_warp_anchors,
};

fn standard_policy() -> WarpRatioPolicy {
    WarpRatioPolicy::standard_default()
}

#[test]
fn valid_uniform_map_passes_and_computes_unit_ratio() {
    let policy = standard_policy();
    let anchors = vec![
        WarpAnchor::new("a0", 0, 0.0).with_locked(true),
        WarpAnchor::new("a1", 24_000, 1.0).with_confidence(0.95),
        WarpAnchor::new("a2", 48_000, 2.0).with_label("重拍"),
        WarpAnchor::new("a3", 96_000, 4.0).with_locked(true),
    ];

    let map = validate_warp_anchors(&anchors, &policy).err().is_none();
    assert!(map);

    let Ok(validated) = validate_warp_anchors(&anchors, &policy) else {
        return;
    };
    assert_eq!(validated.segments().len(), 3);
    assert_eq!(validated.locked_anchor_ids().len(), 2);
    for seg in validated.segments() {
        assert!((seg.local_speed_ratio - 1.0).abs() < 1e-9);
        assert!((seg.stretch_factor - 1.0).abs() < 1e-9);
    }
    let summary = validated.summarize();
    assert_eq!(summary.total_source_frames, 96_000);
    assert!((summary.total_target_beats - 4.0).abs() < 1e-9);
    assert!(validated.render_summary_zh().contains("锚点 4 个"));
}

#[test]
fn rejects_non_monotonic_source_frames() {
    let policy = standard_policy();
    let anchors = vec![
        WarpAnchor::new("a0", 0, 0.0),
        WarpAnchor::new("a1", 24_000, 1.0),
        WarpAnchor::new("a2", 24_000, 2.0),
        WarpAnchor::new("a3", 12_000, 3.0),
    ];

    let Err(errors) = validate_warp_anchors(&anchors, &policy) else {
        assert!(false, "预期源采样帧非严格递增应校验失败");
        return;
    };
    let codes: Vec<AnchorViolationCode> = errors.iter().map(|e| e.code).collect();
    assert!(codes.contains(&AnchorViolationCode::SourceFrameNotStrictlyIncreasing));
    let text = format_errors_zh(&errors);
    assert!(text.contains("源采样帧未严格递增"));
}

#[test]
fn rejects_non_monotonic_target_beats() {
    let policy = standard_policy();
    let anchors = vec![
        WarpAnchor::new("a0", 0, 0.0),
        WarpAnchor::new("a1", 24_000, 2.0),
        WarpAnchor::new("a2", 48_000, 2.0),
        WarpAnchor::new("a3", 72_000, 1.5),
    ];

    let Err(errors) = validate_warp_anchors(&anchors, &policy) else {
        assert!(false, "预期目标拍点非严格递增应校验失败");
        return;
    };
    let codes: Vec<AnchorViolationCode> = errors.iter().map(|e| e.code).collect();
    assert!(codes.contains(&AnchorViolationCode::TargetBeatNotStrictlyIncreasing));
    let text = format_errors_zh(&errors);
    assert!(text.contains("目标拍点未严格递增"));
}

#[test]
fn rejects_local_ratio_below_min_and_above_max() {
    let policy = WarpRatioPolicy {
        min_ratio: 0.5,
        max_ratio: 2.0,
        ..standard_policy()
    };
    let anchors = vec![
        WarpAnchor::new("a0", 0, 0.0),
        WarpAnchor::new("a1", 6_000, 1.0),
        WarpAnchor::new("a2", 102_000, 2.0),
    ];

    let Err(errors) = validate_warp_anchors(&anchors, &policy) else {
        assert!(false, "预期超出变速比上下限应校验失败");
        return;
    };
    let codes: Vec<AnchorViolationCode> = errors.iter().map(|e| e.code).collect();
    assert!(codes.contains(&AnchorViolationCode::LocalRatioBelowMin));
    assert!(codes.contains(&AnchorViolationCode::LocalRatioAboveMax));
}

#[test]
fn rejects_excessive_adjacent_ratio_jump() {
    let policy = WarpRatioPolicy {
        min_ratio: 0.25,
        max_ratio: 4.0,
        max_adjacent_ratio_jump: Some(1.5),
        ..standard_policy()
    };
    let anchors = vec![
        WarpAnchor::new("a0", 0, 0.0),
        WarpAnchor::new("a1", 24_000, 1.0),
        WarpAnchor::new("a2", 72_000, 2.0),
    ];

    let Err(errors) = validate_warp_anchors(&anchors, &policy) else {
        assert!(false, "预期相邻区间变速比跳变超限应校验失败");
        return;
    };
    let codes: Vec<AnchorViolationCode> = errors.iter().map(|e| e.code).collect();
    assert!(codes.contains(&AnchorViolationCode::AdjacentRatioJumpExceeded));
    assert!(format_errors_zh(&errors).contains("跳变倍率"));
}

#[test]
fn bidirectional_mapping_and_round_trip_are_accurate() {
    let policy = WarpRatioPolicy {
        sample_rate_hz: 48_000,
        bpm: 120.0,
        min_ratio: 0.25,
        max_ratio: 4.0,
        ..standard_policy()
    };
    let anchors = vec![
        WarpAnchor::new("a0", 0, 0.0),
        WarpAnchor::new("a1", 24_000, 1.0),
        WarpAnchor::new("a2", 72_000, 2.0),
        WarpAnchor::new("a3", 84_000, 3.0),
    ];

    let Ok(validated) = validate_warp_anchors(&anchors, &policy) else {
        assert!(false, "预期合法锚点表校验通过");
        return;
    };

    let Ok(mid_seg1) = validated.map_source_frame_to_beat(48_000.0) else {
        assert!(false, "正向映射应成功");
        return;
    };
    assert_eq!(mid_seg1.segment_index, 1);
    assert!((mid_seg1.value - 1.5).abs() < 1e-9);
    assert!((mid_seg1.local_speed_ratio - 2.0).abs() < 1e-9);

    let Ok(inv_seg1) = validated.map_target_beat_to_source_frame(1.5) else {
        assert!(false, "反向映射应成功");
        return;
    };
    assert_eq!(inv_seg1.segment_index, 1);
    assert!((inv_seg1.value - 48_000.0).abs() < 1e-6);

    for probe in [
        0.0, 12_000.0, 24_000.0, 36_000.0, 72_000.0, 78_500.0, 84_000.0,
    ] {
        let Ok(err) = validated.verify_round_trip(probe, 1e-6) else {
            assert!(false, "往返映射误差应控制在容差内");
            return;
        };
        assert!(err <= 1e-6);
    }
}

#[test]
fn clamped_mapping_and_out_of_range_errors_behave_as_expected() {
    let policy = standard_policy();
    let anchors = vec![
        WarpAnchor::new("a0", 10_000, 1.0),
        WarpAnchor::new("a1", 34_000, 2.0),
    ];
    let Ok(validated) = validate_warp_anchors(&anchors, &policy) else {
        assert!(false, "预期合法锚点表校验通过");
        return;
    };

    assert_eq!(
        validated
            .map_source_frame_to_beat(5_000.0)
            .err()
            .map(|e| e.code),
        Some(AnchorViolationCode::MappingOutOfRange)
    );
    assert_eq!(
        validated
            .map_target_beat_to_source_frame(3.0)
            .err()
            .map(|e| e.code),
        Some(AnchorViolationCode::MappingOutOfRange)
    );
    assert_eq!(
        validated
            .map_source_frame_to_beat(f64::NAN)
            .err()
            .map(|e| e.code),
        Some(AnchorViolationCode::MappingInputInvalid)
    );

    let Ok(clamped_lo) = validated.map_source_frame_to_beat_clamped(-100.0) else {
        assert!(false, "夹紧正向映射应成功");
        return;
    };
    assert!((clamped_lo.value - 1.0).abs() < 1e-9);

    let Ok(clamped_hi) = validated.map_target_beat_to_source_frame_clamped(9.0) else {
        assert!(false, "夹紧反向映射应成功");
        return;
    };
    assert!((clamped_hi.value - 34_000.0).abs() < 1e-6);
}

#[test]
fn validates_policy_origin_bounds_and_anchor_metadata() {
    let bad_policy = WarpRatioPolicy {
        sample_rate_hz: 0,
        bpm: -1.0,
        ..standard_policy()
    };
    assert_eq!(
        validate_warp_anchors(&[], &bad_policy)
            .err()
            .map(|e| e[0].code),
        Some(AnchorViolationCode::InvalidPolicy)
    );

    let strict_policy = WarpRatioPolicy {
        require_origin_anchor: true,
        clip_length_frames: Some(50_000),
        ..standard_policy()
    };
    let anchors = vec![
        WarpAnchor::new("", 1_000, 0.0).with_confidence(1.5),
        WarpAnchor::new("dup", 25_000, 1.0),
        WarpAnchor::new("dup", 60_000, 2.0),
    ];

    let Err(errors) = validate_warp_anchors(&anchors, &strict_policy) else {
        assert!(false, "预期元数据与边界违规应被检出");
        return;
    };
    let codes: Vec<AnchorViolationCode> = errors.iter().map(|e| e.code).collect();
    assert!(codes.contains(&AnchorViolationCode::EmptyAnchorId));
    assert!(codes.contains(&AnchorViolationCode::DuplicateAnchorId));
    assert!(codes.contains(&AnchorViolationCode::InvalidConfidence));
    assert!(codes.contains(&AnchorViolationCode::SourceFrameOutOfBounds));
    assert!(codes.contains(&AnchorViolationCode::MissingOriginAnchor));
}

#[test]
fn rejects_insufficient_anchors_and_non_finite_beats() {
    let policy = standard_policy();
    let single = vec![WarpAnchor::new("a0", 0, 0.0)];
    let Err(errs_single) = validate_warp_anchors(&single, &policy) else {
        assert!(false, "预期单锚点应校验失败");
        return;
    };
    assert!(
        errs_single
            .iter()
            .any(|e| e.code == AnchorViolationCode::InsufficientAnchors)
    );

    let bad_beat = vec![
        WarpAnchor::new("a0", 0, f64::INFINITY),
        WarpAnchor::new("a1", 24_000, -1.0),
    ];
    let Err(errs_beat) = validate_warp_anchors(&bad_beat, &policy) else {
        assert!(false, "预期非有限或负目标拍点应校验失败");
        return;
    };
    assert!(
        errs_beat
            .iter()
            .any(|e| e.code == AnchorViolationCode::NonFiniteTargetBeat)
    );
    assert!(
        errs_beat
            .iter()
            .any(|e| e.code == AnchorViolationCode::NegativeTargetBeat)
    );
}

use super::{
    ContinuityMode, IntegrationMethod, SampleRoundingMode, TempoMap, TempoRampError,
    TempoRampShape, TempoSegment, archival_strict_policy, beats_to_ticks, diff_tempo_maps,
    eval_segment_bpm_at_normalized, film_score_precision_policy, live_electronic_policy,
    sample_frame_to_seconds, seconds_to_sample_frame, segment_integral_seconds,
    segment_invert_seconds, studio_default_policy, ticks_to_beats,
};

fn must_ok<T>(res: Result<T, TempoRampError>, context: &str) -> T {
    match res {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{context}: {}", err.message_zh());
            loop {}
        }
    }
}

fn assert_close(actual: f64, reference: f64, tol: f64, label: &str) {
    let diff = (actual - reference).abs();
    assert!(
        diff <= tol,
        "{label}: actual={actual:.12}, reference={reference:.12}, diff={diff:.3e}, tol={tol:.3e}"
    );
}

#[test]
fn step_segment_exact_integral_and_inversion() {
    let policy = studio_default_policy();
    let seg = TempoSegment::new(
        1,
        0.0,
        16.0,
        120.0,
        180.0,
        TempoRampShape::Step,
        "恒速测试段".to_string(),
    );
    let map = must_ok(TempoMap::build(policy, vec![seg]), "构建恒速速度图失败");
    assert_close(
        map.total_duration_seconds(),
        8.0,
        1.0e-12,
        "16拍@120BPM总时长",
    );
    let mid = must_ok(map.beat_to_time(4.0), "正向积分失败");
    assert_eq!(mid.method, IntegrationMethod::ClosedFormStep);
    assert_close(mid.seconds, 2.0, 1.0e-12, "4拍@120BPM时长");
    assert_close(mid.instantaneous_bpm, 120.0, 1.0e-12, "瞬时速度");

    let inv = must_ok(map.time_to_beat(5.5), "反向反演失败");
    assert_close(inv.beat, 11.0, 1.0e-12, "5.5秒反演拍数");
    assert_eq!(inv.tick, 11 * 960);
}

#[test]
fn linear_bpm_closed_form_matches_numerical_quadrature() {
    let policy = studio_default_policy();
    let seg = TempoSegment::new(
        2,
        0.0,
        8.0,
        60.0,
        120.0,
        TempoRampShape::LinearBpm,
        "线性加速".to_string(),
    );
    let closed = must_ok(segment_integral_seconds(&seg, 1.0, &policy), "解析积分失败");
    assert_eq!(closed.method, IntegrationMethod::ClosedFormLinearBpm);
    let reference = 8.0 * 2.0_f64.ln();
    assert_close(closed.seconds, reference, 1.0e-12, "线性BPM解析积分");

    let mid = must_ok(
        segment_integral_seconds(&seg, 0.5, &policy),
        "半程解析积分失败",
    );
    let inv = must_ok(
        segment_invert_seconds(&seg, mid.seconds, closed.seconds, &policy),
        "线性BPM反演失败",
    );
    assert_close(inv.normalized_s, 0.5, 1.0e-11, "线性BPM反演归一化位置");
}

#[test]
fn linear_bpm_near_constant_uses_taylor_expansion() {
    let policy = studio_default_policy();
    let seg = TempoSegment::new(
        3,
        0.0,
        4.0,
        120.0,
        120.00001,
        TempoRampShape::LinearBpm,
        "近恒速".to_string(),
    );
    let val = must_ok(
        segment_integral_seconds(&seg, 1.0, &policy),
        "近恒速积分失败",
    );
    assert_eq!(val.method, IntegrationMethod::TaylorNearConstant);
    assert_close(val.seconds, 2.0, 1.0e-6, "近恒速时长近似2秒");
}

#[test]
fn linear_period_and_exponential_closed_form_roundtrip() {
    let policy = studio_default_policy();
    let seg_period = TempoSegment::new(
        10,
        0.0,
        8.0,
        80.0,
        160.0,
        TempoRampShape::LinearPeriod,
        "线性拍周期".to_string(),
    );
    let seg_exp = TempoSegment::new(
        11,
        8.0,
        16.0,
        160.0,
        80.0,
        TempoRampShape::ExponentialBpm,
        "指数减速".to_string(),
    );
    let map = must_ok(
        TempoMap::build(policy, vec![seg_period, seg_exp]),
        "构建双段解析曲线失败",
    );
    let reference_first = 8.0 * 0.5 * (60.0 / 80.0 + 60.0 / 160.0);
    let t_mid = must_ok(map.beat_to_time(4.0), "中点正向积分失败");
    assert_eq!(t_mid.method, IntegrationMethod::ClosedFormLinearPeriod);
    let t_boundary = must_ok(map.beat_to_time(8.0), "边界正向积分失败");
    assert_close(
        t_boundary.seconds,
        reference_first,
        1.0e-12,
        "线性拍周期总时长",
    );

    for probe in [0.0, 1.3, 4.0, 7.9, 8.0, 10.5, 13.7, 16.0] {
        let fwd = must_ok(map.beat_to_time(probe), "正向往返失败");
        let inv = must_ok(map.time_to_beat(fwd.seconds), "反向往返失败");
        assert_close(inv.beat, probe, 1.0e-10, "拍时往返误差");
    }
}

#[test]
fn numerical_shapes_roundtrip_with_high_precision() {
    let policy = film_score_precision_policy();
    let shapes = [
        TempoRampShape::LogarithmicBpm { curvature: 9.0 },
        TempoRampShape::PowerEase { exponent: 2.5 },
        TempoRampShape::SmoothStep,
        TempoRampShape::SCurve,
        TempoRampShape::CubicBezier {
            x1: 0.25,
            y1: 0.1,
            x2: 0.75,
            y2: 0.9,
        },
    ];
    let mut segments = Vec::new();
    for (idx, shape) in shapes.iter().enumerate() {
        let start_beat = (idx as f64) * 8.0;
        let end_beat = start_beat + 4.0;
        segments.push(TempoSegment::new(
            (idx + 1) as u64,
            start_beat,
            end_beat,
            90.0,
            150.0,
            *shape,
            format!("数值段{}", idx + 1),
        ));
        segments.push(TempoSegment::new(
            (idx + 101) as u64,
            end_beat,
            end_beat + 4.0,
            150.0,
            90.0,
            TempoRampShape::Step,
            format!("过渡段{}", idx + 1),
        ));
    }
    let mut relaxed = policy;
    relaxed.continuity_mode = ContinuityMode::AllowTempoSteps;
    let map = must_ok(TempoMap::build(relaxed, segments), "构建数值曲线图失败");
    let report = must_ok(map.audit(8), "审计数值曲线图失败");
    assert!(
        report.max_roundtrip_error_beats < 1.0e-9,
        "往返拍误差超标: {:.3e}",
        report.max_roundtrip_error_beats
    );
    assert!(
        report.max_roundtrip_error_seconds < 1.0e-10,
        "往返秒误差超标: {:.3e}",
        report.max_roundtrip_error_seconds
    );
}

#[test]
fn continuity_validation_rejects_gaps_overlaps_and_steps() {
    let strict = archival_strict_policy();
    let seg_a = TempoSegment::new(
        1,
        0.0,
        4.0,
        120.0,
        120.0,
        TempoRampShape::Step,
        "A".to_string(),
    );
    let seg_gap = TempoSegment::new(
        2,
        5.0,
        8.0,
        120.0,
        120.0,
        TempoRampShape::Step,
        "B".to_string(),
    );
    match TempoMap::build(strict.clone(), vec![seg_a.clone(), seg_gap]) {
        Err(TempoRampError::DiscontinuousSegments { .. }) => {}
        other => assert!(false, "预期不连续错误，实际: {other:?}"),
    }

    let seg_overlap = TempoSegment::new(
        3,
        3.0,
        6.0,
        120.0,
        120.0,
        TempoRampShape::Step,
        "C".to_string(),
    );
    match TempoMap::build(strict.clone(), vec![seg_a.clone(), seg_overlap]) {
        Err(TempoRampError::OverlappingSegments { .. }) => {}
        other => assert!(false, "预期重叠错误，实际: {other:?}"),
    }

    let seg_jump = TempoSegment::new(
        4,
        4.0,
        8.0,
        140.0,
        140.0,
        TempoRampShape::Step,
        "D".to_string(),
    );
    match TempoMap::build(strict, vec![seg_a, seg_jump]) {
        Err(TempoRampError::TempoStepDiscontinuity { .. }) => {}
        other => assert!(false, "预期速度跳变错误，实际: {other:?}"),
    }
}

#[test]
fn ticks_and_sample_frame_conversions_and_bounds() {
    let policy = live_electronic_policy();
    let seg = TempoSegment::new(
        1,
        0.0,
        4.0,
        120.0,
        120.0,
        TempoRampShape::Step,
        "采样测试".to_string(),
    );
    let map = must_ok(TempoMap::build(policy, vec![seg]), "构建采样测试图失败");

    let ticks = must_ok(beats_to_ticks(2.5, 960), "拍转刻度失败");
    assert_eq!(ticks, 2400);
    let beats = must_ok(ticks_to_beats(ticks, 960), "刻度转拍失败");
    assert_close(beats, 2.5, 1.0e-12, "刻度往返拍数");

    let frame = must_ok(
        map.beat_to_sample_frame(2.0, SampleRoundingMode::Nearest),
        "拍转采样帧失败",
    );
    assert_eq!(frame, 44_100);
    let back = must_ok(map.sample_frame_to_beat(frame as u64), "采样帧反演拍数失败");
    assert_close(back.beat, 2.0, 1.0e-9, "采样帧往返拍数");

    assert_eq!(
        must_ok(
            seconds_to_sample_frame(1.0001, 1000, SampleRoundingMode::Floor),
            "向下取整"
        ),
        1000
    );
    assert_eq!(
        must_ok(
            seconds_to_sample_frame(1.0001, 1000, SampleRoundingMode::Ceil),
            "向上取整"
        ),
        1001
    );
    assert_close(
        must_ok(sample_frame_to_seconds(48_000, 48_000), "帧转秒"),
        1.0,
        1.0e-12,
        "1秒采样帧",
    );

    match map.beat_to_time(9.0) {
        Err(TempoRampError::OutOfRangeBeat { .. }) => {}
        other => assert!(false, "预期超界拍错误，实际: {other:?}"),
    }
    match map.time_to_beat(99.0) {
        Err(TempoRampError::OutOfRangeTime { .. }) => {}
        other => assert!(false, "预期超界时间错误，实际: {other:?}"),
    }
}

#[test]
fn fingerprint_audit_resample_and_diff_work_deterministically() {
    let policy = studio_default_policy();
    let s1 = TempoSegment::new(
        1,
        0.0,
        4.0,
        100.0,
        140.0,
        TempoRampShape::LinearBpm,
        "前奏".to_string(),
    );
    let s2 = TempoSegment::new(
        2,
        4.0,
        8.0,
        140.0,
        140.0,
        TempoRampShape::Step,
        "主歌".to_string(),
    );
    let before = must_ok(
        TempoMap::build(policy.clone(), vec![s1.clone(), s2]),
        "构建基准图失败",
    );

    assert!(before.verify_fingerprint(before.fingerprint()).is_ok());
    match before.verify_fingerprint(before.fingerprint() ^ 1) {
        Err(TempoRampError::FingerprintMismatch { .. }) => {}
        other => assert!(false, "预期指纹不匹配错误，实际: {other:?}"),
    }

    let avg = must_ok(
        before.average_bpm_between_beats(0.0, 8.0),
        "平均速度计算失败",
    );
    assert!(avg > 100.0 && avg < 140.0);

    let by_beat = must_ok(before.resample_by_beat(9), "按拍重采样失败");
    let by_time = must_ok(before.resample_by_time(9), "按时间重采样失败");
    assert_eq!(by_beat.len(), 9);
    assert_eq!(by_time.len(), 9);
    assert_close(
        eval_segment_bpm_at_normalized(&s1, 0.5),
        120.0,
        1.0e-12,
        "线性中点BPM",
    );

    let s2_mod = TempoSegment::new(
        2,
        4.0,
        8.0,
        140.0,
        160.0,
        TempoRampShape::ExponentialBpm,
        "主歌加速".to_string(),
    );
    let s3_new = TempoSegment::new(
        3,
        8.0,
        12.0,
        160.0,
        160.0,
        TempoRampShape::Step,
        "副歌".to_string(),
    );
    let after = must_ok(
        TempoMap::build(policy, vec![s1, s2_mod, s3_new]),
        "构建新图失败",
    );
    let diff = diff_tempo_maps(&before, &after);
    assert!(diff.added_segment_ids.contains(&3));
    assert!(diff.modified_segment_ids.contains(&2));
    assert!(diff.removed_segment_ids.is_empty());
    assert!(diff.fingerprint_before != diff.fingerprint_after);
}

#[test]
fn error_messages_are_chinese_and_validation_catches_bad_inputs() {
    let policy = studio_default_policy();
    let bad_seg = TempoSegment::new(
        99,
        0.0,
        4.0,
        120.0,
        120.0,
        TempoRampShape::PowerEase { exponent: 20.0 },
        "非法参数".to_string(),
    );
    let err = match TempoMap::build(policy, vec![bad_seg]) {
        Err(e) => e,
        Ok(_) => {
            assert!(false, "预期非法幂指数报错");
            return;
        }
    };
    let msg = err.message_zh();
    assert!(msg.contains("参数无效"));
    assert!(
        msg.chars()
            .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
    );
}

use super::{
    AUDIO_DRIVER_BUFFER_SPEC_SCHEMA_VERSION, ClockConflictKind, ClockDiagnosticSeverity,
    ClockSelectionReport, ClockSelectionRequest, ClockSourceKind, DriverBackendKind,
    DriverBufferSpecError, DriverCapabilityMatrix, FallbackLadderPlan, FallbackPolicy,
    FallbackReason, SampleRateBufferCapability, SignedDriverBufferSpecEnvelope, fnv1a_64_bytes,
    fnv1a_64_hex,
};

fn sample_matrix() -> DriverCapabilityMatrix {
    DriverCapabilityMatrix {
        device_id: "usb-interface-01".to_string(),
        driver_name: "Unbound Pro \"ASIO\" v2".to_string(),
        backend: DriverBackendKind::Asio,
        input_channels: 8,
        output_channels: 8,
        capabilities: vec![
            SampleRateBufferCapability {
                rate_hz: 96_000,
                buffer_frames: vec![512, 128, 256, 256],
                hardware_roundtrip_extra_frames: 48,
                exclusive_mode_capable: true,
            },
            SampleRateBufferCapability {
                rate_hz: 48_000,
                buffer_frames: vec![256, 64, 192, 128, 512],
                hardware_roundtrip_extra_frames: 32,
                exclusive_mode_capable: true,
            },
            SampleRateBufferCapability {
                rate_hz: 44_100,
                buffer_frames: vec![128, 256, 512],
                hardware_roundtrip_extra_frames: 24,
                exclusive_mode_capable: false,
            },
        ],
        supported_clock_sources: vec![
            ClockSourceKind::WordClockBnc,
            ClockSourceKind::InternalOscillator,
            ClockSourceKind::WordClockBnc,
            ClockSourceKind::AdatOptical,
        ],
        max_clock_tolerance_ppm: 50,
    }
}

fn contains_han(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

#[test]
fn normalize_sorts_dedups_and_computes_latency() {
    let matrix = sample_matrix().normalized().expect("应当归一化成功");
    assert_eq!(
        matrix.supported_sample_rates(),
        vec![44_100, 48_000, 96_000]
    );
    assert!(matrix.supports(48_000, 64));
    assert!(!matrix.supports(48_000, 32));
    assert_eq!(
        matrix
            .capability_for_rate(96_000)
            .expect("96kHz 能力存在")
            .buffer_frames,
        vec![128, 256, 512]
    );
    assert_eq!(
        matrix.supported_clock_sources,
        vec![
            ClockSourceKind::InternalOscillator,
            ClockSourceKind::WordClockBnc,
            ClockSourceKind::AdatOptical,
        ]
    );

    let frames = matrix
        .roundtrip_latency_frames(48_000, 128)
        .expect("应当计算出往返帧数");
    assert_eq!(frames, 288);
    let latency_ms = matrix
        .estimate_nominal_latency_ms(48_000, 128)
        .expect("应当计算出延迟毫秒");
    assert!((latency_ms - 6.0).abs() < 1e-9);
}

#[test]
fn fallback_ladder_prefers_exact_then_safer_power_of_two() {
    let matrix = sample_matrix();
    let policy = FallbackPolicy {
        preferred_rate_hz: 48_000,
        preferred_buffer_frames: 128,
        max_acceptable_latency_ms: 25.0,
        prefer_power_of_two: true,
        require_exclusive_mode: true,
        max_steps: 5,
    };
    let plan = FallbackLadderPlan::build(&matrix, &policy).expect("应当生成降级阶梯");
    let primary = plan.primary().expect("首项存在");
    assert_eq!(primary.rate_hz, 48_000);
    assert_eq!(primary.buffer_frames, 128);
    assert_eq!(primary.reason, FallbackReason::ExactMatch);

    let safer = plan
        .next_safer_after(48_000, 128)
        .expect("应当存在更大的安全缓冲步");
    assert_eq!(safer.rate_hz, 48_000);
    assert_eq!(safer.buffer_frames, 256);
    assert_eq!(safer.reason, FallbackReason::BufferRaisedForSafety);
    assert!(plan.steps.iter().all(|s| s.nominal_latency_ms <= 25.0));
}

#[test]
fn fallback_ladder_snaps_rate_and_flags_exclusive_downgrade() {
    let matrix = sample_matrix();
    let policy = FallbackPolicy {
        preferred_rate_hz: 44_100,
        preferred_buffer_frames: 128,
        max_acceptable_latency_ms: 30.0,
        prefer_power_of_two: true,
        require_exclusive_mode: true,
        max_steps: 4,
    };
    let plan = FallbackLadderPlan::build(&matrix, &policy).expect("应当生成降级阶梯");
    let primary = plan.primary().expect("首项存在");
    assert_eq!(primary.rate_hz, 44_100);
    assert_eq!(primary.reason, FallbackReason::ExclusiveModeDowngraded);
    assert!(!primary.exclusive_mode);

    let snap_policy = FallbackPolicy {
        preferred_rate_hz: 88_200,
        preferred_buffer_frames: 256,
        max_acceptable_latency_ms: 0.0,
        prefer_power_of_two: true,
        require_exclusive_mode: false,
        max_steps: 3,
    };
    let snap_plan = FallbackLadderPlan::build(&matrix, &snap_policy).expect("应当对齐采样率");
    assert_eq!(snap_plan.primary().expect("首项存在").rate_hz, 96_000);
    assert_eq!(
        snap_plan.primary().expect("首项存在").reason,
        FallbackReason::SampleRateSnappedToNearest
    );
}

#[test]
fn fallback_ladder_rejects_impossible_latency_budget() {
    let matrix = sample_matrix();
    let policy = FallbackPolicy {
        preferred_rate_hz: 48_000,
        preferred_buffer_frames: 64,
        max_acceptable_latency_ms: 0.5,
        prefer_power_of_two: true,
        require_exclusive_mode: true,
        max_steps: 4,
    };
    let err = FallbackLadderPlan::build(&matrix, &policy).expect_err("应当因延迟过紧而失败");
    assert_eq!(err, DriverBufferSpecError::InvalidFallbackLadder);
    assert!(contains_han(&err.to_string()));
}

#[test]
fn clock_selection_handles_healthy_external_lock() {
    let matrix = sample_matrix();
    let request = ClockSelectionRequest {
        primary_clock: ClockSourceKind::WordClockBnc,
        fallback_clocks: vec![ClockSourceKind::InternalOscillator],
        target_rate_hz: 48_000,
        external_rate_hz: Some(48_000),
        observed_drift_ppm: 12,
        external_lock_acquired: true,
        dual_master_detected: false,
        word_clock_loop_detected: false,
    };
    let report = ClockSelectionReport::evaluate(&matrix, &request).expect("应当评估成功");
    assert_eq!(report.selected_clock, ClockSourceKind::WordClockBnc);
    assert!(!report.used_fallback);
    assert!(report.healthy);
    assert!(report.diagnostics.is_empty());
}

#[test]
fn clock_selection_reports_conflicts_and_engages_fallback() {
    let matrix = sample_matrix();
    let request = ClockSelectionRequest {
        primary_clock: ClockSourceKind::WordClockBnc,
        fallback_clocks: vec![ClockSourceKind::PtpV2, ClockSourceKind::InternalOscillator],
        target_rate_hz: 48_000,
        external_rate_hz: Some(44_100),
        observed_drift_ppm: -85,
        external_lock_acquired: true,
        dual_master_detected: true,
        word_clock_loop_detected: true,
    };
    let report = ClockSelectionReport::evaluate(&matrix, &request).expect("应当回退至内部晶振");
    assert_eq!(report.selected_clock, ClockSourceKind::InternalOscillator);
    assert!(report.used_fallback);
    assert!(!report.healthy);

    let kinds: Vec<ClockConflictKind> = report.diagnostics.iter().map(|d| d.kind).collect();
    assert!(kinds.contains(&ClockConflictKind::DualMasterConflict));
    assert!(kinds.contains(&ClockConflictKind::WordClockLoopDetected));
    assert!(kinds.contains(&ClockConflictKind::SampleRateMismatch));
    assert!(kinds.contains(&ClockConflictKind::RequestedSourceUnavailable));
    assert!(kinds.contains(&ClockConflictKind::FallbackEngaged));
    assert!(kinds.contains(&ClockConflictKind::DriftExceedsTolerance));
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.severity == ClockDiagnosticSeverity::Critical)
    );
    for item in &report.diagnostics {
        assert!(contains_han(&item.message_zh));
        assert!(contains_han(&item.recommendation_zh));
    }
}

#[test]
fn deterministic_json_roundtrip_and_fnv1a_envelope() {
    assert_eq!(fnv1a_64_bytes(b"foobar"), 0x8594_4171_f739_67e8);
    assert_eq!(fnv1a_64_hex(b"foobar"), "85944171f73967e8");

    let matrix_a = sample_matrix();
    let mut matrix_b = matrix_a.clone();
    matrix_b.capabilities.reverse();
    matrix_b.supported_clock_sources.reverse();

    let env_a = SignedDriverBufferSpecEnvelope::seal(matrix_a).expect("封签 A 应当成功");
    let env_b = SignedDriverBufferSpecEnvelope::seal(matrix_b).expect("封签 B 应当成功");
    assert_eq!(
        env_a.schema_version,
        AUDIO_DRIVER_BUFFER_SPEC_SCHEMA_VERSION
    );
    assert_eq!(env_a.fnv1a64_hex, env_b.fnv1a64_hex);

    let json_a = env_a.to_json().expect("序列化 A 应当成功");
    let json_b = env_b.to_json().expect("序列化 B 应当成功");
    assert_eq!(json_a, json_b);

    let parsed = SignedDriverBufferSpecEnvelope::from_json(&json_a).expect("反序列化应当成功");
    assert_eq!(parsed, env_a);

    let tampered = json_a.replace("usb-interface-01", "usb-interface-99");
    let err =
        SignedDriverBufferSpecEnvelope::from_json(&tampered).expect_err("篡改后的封签必须校验失败");
    assert!(matches!(
        err,
        DriverBufferSpecError::ChecksumMismatch { .. }
    ));
    assert!(contains_han(&err.to_string()));
}

#[test]
fn rejects_unsupported_schema_duplicate_keys_and_invalid_inputs() {
    let env = SignedDriverBufferSpecEnvelope::seal(sample_matrix()).expect("封签应当成功");
    let json = env.to_json().expect("序列化应当成功");
    let bad_version = json.replace("\"schema_version\":1", "\"schema_version\":2");
    let err = SignedDriverBufferSpecEnvelope::from_json(&bad_version)
        .expect_err("不支持的 schema 版本必须报错");
    assert_eq!(
        err,
        DriverBufferSpecError::UnsupportedSchemaVersion {
            expected: 1,
            actual: 2
        }
    );

    let dup_json = "{\"schema_version\":1,\"schema_version\":1}";
    let dup_err =
        SignedDriverBufferSpecEnvelope::from_json(dup_json).expect_err("重复键必须被拒绝");
    assert!(matches!(
        dup_err,
        DriverBufferSpecError::JsonSyntaxError { .. }
    ));

    let all_errors = vec![
        DriverBufferSpecError::EmptyDeviceId,
        DriverBufferSpecError::EmptyDriverName,
        DriverBufferSpecError::InvalidSampleRate { rate_hz: 100 },
        DriverBufferSpecError::InvalidBufferSize { frames: 4 },
        DriverBufferSpecError::EmptySampleRateList,
        DriverBufferSpecError::EmptyBufferSizeList { rate_hz: 48_000 },
        DriverBufferSpecError::UnsupportedConfiguration {
            rate_hz: 48_000,
            frames: 32,
        },
        DriverBufferSpecError::InvalidChannelCount {
            input_channels: 0,
            output_channels: 0,
        },
        DriverBufferSpecError::EmptyClockSourceList,
        DriverBufferSpecError::ClockSourceUnavailable {
            source: ClockSourceKind::PtpV2,
        },
        DriverBufferSpecError::InvalidClockTolerancePpm { ppm: 999 },
        DriverBufferSpecError::InvalidFallbackLatencyLimit,
        DriverBufferSpecError::InvalidFallbackLadder,
        DriverBufferSpecError::JsonSyntaxError {
            position: 0,
            detail: "语法错误".to_string(),
        },
        DriverBufferSpecError::JsonSchemaError {
            field: "matrix",
            detail: "字段无效".to_string(),
        },
        DriverBufferSpecError::UnsupportedSchemaVersion {
            expected: 1,
            actual: 9,
        },
        DriverBufferSpecError::ChecksumMismatch {
            expected: "0000000000000000".to_string(),
            actual: "1111111111111111".to_string(),
        },
    ];
    for e in all_errors {
        let msg = e.to_string();
        assert!(contains_han(&msg), "错误文案缺少简体中文: {msg}");
    }
}

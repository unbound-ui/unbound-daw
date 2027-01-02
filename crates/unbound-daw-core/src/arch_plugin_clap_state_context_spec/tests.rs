use super::*;

fn sample_request(
    plugin_id: &str,
    direction: StateOperationDirection,
    context: ClapStateContextKind,
    support: ClapStateExtensionSupport,
    bytes: u64,
) -> ClapStateContextRequest {
    let flags = match context {
        ClapStateContextKind::Preset => ClapStateContextFlags::preset_default(),
        ClapStateContextKind::Duplicate | ClapStateContextKind::Project => {
            ClapStateContextFlags::project_default()
        }
    };
    ClapStateContextRequest {
        plugin_id: plugin_id.to_string(),
        direction,
        requested_context: context,
        source_context: Some(context),
        plugin_support: support,
        schema_version: 2,
        declared_payload_bytes: bytes,
        actual_payload_bytes: bytes,
        flags,
        checksum_verified: Some(true),
    }
}

#[test]
fn context_codes_and_flags_round_trip() {
    for (code, kind) in [
        (1_u8, ClapStateContextKind::Preset),
        (2_u8, ClapStateContextKind::Duplicate),
        (3_u8, ClapStateContextKind::Project),
    ] {
        assert_eq!(ClapStateContextKind::from_code(code), Some(kind));
        assert_eq!(kind.code(), code);
    }
    assert_eq!(ClapStateContextKind::from_code(0), None);
    assert_eq!(ClapStateContextKind::from_code(4), None);

    let flags = ClapStateContextFlags {
        portable: true,
        has_project_relative_paths: true,
        has_embedded_blobs: false,
        host_fallback_used: true,
        checksum_present: true,
    };
    let bits = flags.to_bits();
    assert_eq!(ClapStateContextFlags::from_bits(bits), Ok(flags));
    assert!(matches!(
        ClapStateContextFlags::from_bits(0x8000),
        Err(ClapStateContextError::UnknownHeaderFlags { bits: 0x8000 })
    ));
}

#[test]
fn size_limit_validation_enforces_ordering_and_bounds() {
    let defaults = ClapStateSizeLimitSpec::default();
    assert_eq!(validate_size_limits(&defaults), Ok(()));

    let bad_order = ClapStateSizeLimitSpec {
        preset_max_bytes: 1024,
        duplicate_max_bytes: 512,
        project_max_bytes: 4096,
        min_payload_bytes: 1,
        max_header_bytes: 24,
        warning_ratio_bps: 8000,
    };
    assert!(matches!(
        validate_size_limits(&bad_order),
        Err(ClapStateContextError::LimitOrderingViolation { .. })
    ));

    let bad_ratio = ClapStateSizeLimitSpec {
        warning_ratio_bps: 10_001,
        ..ClapStateSizeLimitSpec::default()
    };
    assert!(matches!(
        validate_size_limits(&bad_ratio),
        Err(ClapStateContextError::InvalidWarningRatioBps { ratio_bps: 10_001 })
    ));

    let zero_preset = ClapStateSizeLimitSpec {
        preset_max_bytes: 0,
        ..ClapStateSizeLimitSpec::default()
    };
    assert!(matches!(
        validate_size_limits(&zero_preset),
        Err(ClapStateContextError::InvalidSizeLimit { .. })
    ));
}

#[test]
fn header_encode_decode_and_corruption_detection() {
    let payload = b"unbound-daw-clap-state";
    let envelope = match build_context_envelope(
        ClapStateContextKind::Preset,
        ClapStateContextFlags::preset_default(),
        2,
        payload,
        true,
    ) {
        Ok(buf) => buf,
        Err(err) => {
            assert!(false, "封包构造失败: {err}");
            return;
        }
    };
    let limits = ClapStateSizeLimitSpec::default();
    let policy = ClapStateFallbackPolicy::default();
    let report = match verify_context_envelope(
        "com.unbound.eq",
        &envelope,
        ClapStateContextKind::Preset,
        ClapStateExtensionSupport::StateContextV2,
        &limits,
        &policy,
    ) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "合法封包校验失败: {err}");
            return;
        }
    };
    assert_eq!(report.decision, FallbackDecisionKind::DirectContextApi);
    assert_eq!(report.payload_bytes, payload.len() as u64);
    assert!(!report.used_fallback);

    let mut corrupted = envelope.clone();
    if let Some(last) = corrupted.last_mut() {
        *last ^= 0x01;
    }
    assert!(matches!(
        verify_context_envelope(
            "com.unbound.eq",
            &corrupted,
            ClapStateContextKind::Preset,
            ClapStateExtensionSupport::StateContextV2,
            &limits,
            &policy,
        ),
        Err(ClapStateContextError::ChecksumVerificationFailed { .. })
    ));

    let mut bad_magic = envelope;
    bad_magic[0] = b'X';
    assert!(matches!(
        decode_context_header(&bad_magic),
        Err(ClapStateContextError::InvalidHeaderMagic { .. })
    ));
}

#[test]
fn preset_rejects_non_portable_and_project_only_flags() {
    let limits = ClapStateSizeLimitSpec::default();
    let policy = ClapStateFallbackPolicy::default();

    let mut non_portable = sample_request(
        "com.unbound.synth",
        StateOperationDirection::Save,
        ClapStateContextKind::Preset,
        ClapStateExtensionSupport::StateContextV2,
        512,
    );
    non_portable.flags.portable = false;
    assert!(matches!(
        validate_state_operation(&limits, &policy, &non_portable),
        Err(ClapStateContextError::PresetRequiresPortableFlag)
    ));

    let mut with_paths = sample_request(
        "com.unbound.sampler",
        StateOperationDirection::Save,
        ClapStateContextKind::Preset,
        ClapStateExtensionSupport::StateContextV2,
        512,
    );
    with_paths.flags.has_project_relative_paths = true;
    assert!(matches!(
        validate_state_operation(&limits, &policy, &with_paths),
        Err(ClapStateContextError::PresetForbidsProjectRelativePaths)
    ));

    let mut with_blobs = sample_request(
        "com.unbound.sampler",
        StateOperationDirection::Save,
        ClapStateContextKind::Preset,
        ClapStateExtensionSupport::StateContextV2,
        512,
    );
    with_blobs.flags.has_embedded_blobs = true;
    assert!(matches!(
        validate_state_operation(&limits, &policy, &with_blobs),
        Err(ClapStateContextError::PresetForbidsEmbeddedBlobs)
    ));
}

#[test]
fn fallback_and_cross_context_compatibility_matrix() {
    let limits = ClapStateSizeLimitSpec::default();
    let default_policy = ClapStateFallbackPolicy::default();
    let strict_policy = ClapStateFallbackPolicy::strict();

    let legacy_req = sample_request(
        "com.unbound.legacy",
        StateOperationDirection::Save,
        ClapStateContextKind::Duplicate,
        ClapStateExtensionSupport::StateOnly,
        1024,
    );
    let fallback_report = match validate_state_operation(&limits, &default_policy, &legacy_req) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "回退策略应允许基础接口回退: {err}");
            return;
        }
    };
    assert!(fallback_report.used_fallback);
    assert_eq!(
        fallback_report.decision,
        FallbackDecisionKind::FallbackToBaseState
    );
    assert_eq!(fallback_report.severity, DiagnosticSeverity::Warning);

    assert!(matches!(
        validate_state_operation(&limits, &strict_policy, &legacy_req),
        Err(ClapStateContextError::FallbackNotAllowed { .. })
    ));

    let mut cross_ok = sample_request(
        "com.unbound.reverb",
        StateOperationDirection::Load,
        ClapStateContextKind::Project,
        ClapStateExtensionSupport::StateContextV2,
        2048,
    );
    cross_ok.source_context = Some(ClapStateContextKind::Preset);
    let cross_report = match validate_state_operation(&limits, &default_policy, &cross_ok) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "预设加载至工程上下文应兼容适配: {err}");
            return;
        }
    };
    assert_eq!(
        cross_report.decision,
        FallbackDecisionKind::CrossContextAdapted
    );

    let mut cross_bad = sample_request(
        "com.unbound.reverb",
        StateOperationDirection::Load,
        ClapStateContextKind::Preset,
        ClapStateExtensionSupport::StateContextV2,
        2048,
    );
    cross_bad.flags = ClapStateContextFlags::preset_default();
    cross_bad.source_context = Some(ClapStateContextKind::Project);
    assert!(matches!(
        validate_state_operation(&limits, &default_policy, &cross_bad),
        Err(ClapStateContextError::CrossContextIncompatible { .. })
    ));
}

#[test]
fn payload_size_limit_and_near_capacity_warning() {
    let limits = ClapStateSizeLimitSpec {
        preset_max_bytes: 1000,
        duplicate_max_bytes: 2000,
        project_max_bytes: 4000,
        min_payload_bytes: 4,
        max_header_bytes: 24,
        warning_ratio_bps: 8000,
    };
    let policy = ClapStateFallbackPolicy::default();

    let near_limit = sample_request(
        "com.unbound.comp",
        StateOperationDirection::Save,
        ClapStateContextKind::Preset,
        ClapStateExtensionSupport::StateContextV1,
        850,
    );
    let report = match validate_state_operation(&limits, &policy, &near_limit) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "临界载荷应触发警告而非拒绝: {err}");
            return;
        }
    };
    assert_eq!(report.utilization_bps, 8500);
    assert_eq!(report.remaining_budget_bytes, 150);
    assert_eq!(report.severity, DiagnosticSeverity::Warning);

    let oversized = sample_request(
        "com.unbound.comp",
        StateOperationDirection::Save,
        ClapStateContextKind::Preset,
        ClapStateExtensionSupport::StateContextV1,
        1001,
    );
    assert!(matches!(
        validate_state_operation(&limits, &policy, &oversized),
        Err(ClapStateContextError::PayloadExceedsLimit {
            limit_bytes: 1000,
            actual_bytes: 1001,
            ..
        })
    ));
}

#[test]
fn registry_audit_summary_and_chinese_errors() {
    let mut registry = match ClapStateContextRegistry::new(
        ClapStateSizeLimitSpec::default(),
        ClapStateFallbackPolicy::default(),
    ) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "注册表创建失败: {err}");
            return;
        }
    };
    assert_eq!(
        registry.register_plugin(
            "com.unbound.alpha",
            ClapStateExtensionSupport::StateContextV2,
            ClapStateContextKind::Project,
        ),
        Ok(())
    );
    assert!(matches!(
        registry.register_plugin(
            "com.unbound.alpha",
            ClapStateExtensionSupport::StateContextV2,
            ClapStateContextKind::Project,
        ),
        Err(ClapStateContextError::DuplicatePluginId { .. })
    ));

    let req_alpha = sample_request(
        "com.unbound.alpha",
        StateOperationDirection::Save,
        ClapStateContextKind::Project,
        ClapStateExtensionSupport::StateContextV2,
        4096,
    );
    let req_beta = sample_request(
        "com.unbound.beta",
        StateOperationDirection::Save,
        ClapStateContextKind::Preset,
        ClapStateExtensionSupport::StateOnly,
        256,
    );
    assert!(registry.record_operation(&req_alpha).is_ok());
    assert!(registry.record_operation(&req_beta).is_ok());

    let summary = registry.audit_summary();
    assert_eq!(summary.total_plugins, 2);
    assert_eq!(summary.context_api_plugins, 1);
    assert_eq!(summary.state_only_plugins, 1);
    assert_eq!(summary.total_fallback_events, 1);
    assert_eq!(summary.total_warning_events, 1);
    assert_eq!(
        summary.count_by_context.get(&ClapStateContextKind::Project),
        Some(&1)
    );
    assert_eq!(
        summary.count_by_context.get(&ClapStateContextKind::Preset),
        Some(&1)
    );
    assert_ne!(summary.manifest_fingerprint_fnv64, 0);

    let err_msg = ClapStateContextError::EmptyPluginId.message_zh();
    assert!(err_msg.contains("插件标识"));
    assert!(
        ClapStateContextError::PresetRequiresPortableFlag
            .message_zh()
            .contains("可移植")
    );
}

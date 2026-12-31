use super::*;

fn sample_budget() -> SandboxBudget {
    SandboxBudget {
        max_memory_bytes: 8 * 1024 * 1024,
        max_cpu_percent: 12.5,
        max_audio_thread_alloc_bytes: 0,
        max_block_time_us: 1_500,
        allow_network: false,
        allow_filesystem: false,
        allow_subprocess: false,
        allow_dynamic_load: false,
    }
}

fn sample_parameters() -> Vec<ParameterDescriptor> {
    vec![
        ParameterDescriptor {
            id: String::from("mix_ratio"),
            name: String::from("干湿比"),
            unit: String::from("%"),
            curve: ParameterCurve::Linear,
            min: 0.0,
            max: 100.0,
            default: 50.0,
            step: Some(0.5),
            automatable: true,
        },
        ParameterDescriptor {
            id: String::from("cutoff_hz"),
            name: String::from("截止频率"),
            unit: String::from("Hz"),
            curve: ParameterCurve::Logarithmic,
            min: 20.0,
            max: 20_000.0,
            default: 1_000.0,
            step: None,
            automatable: true,
        },
        ParameterDescriptor {
            id: String::from("output_gain_db"),
            name: String::from("输出增益"),
            unit: String::from("dB"),
            curve: ParameterCurve::Decibel,
            min: -60.0,
            max: 12.0,
            default: 0.0,
            step: Some(0.1),
            automatable: true,
        },
        ParameterDescriptor {
            id: String::from("filter_mode"),
            name: String::from("滤波模式"),
            unit: String::from(""),
            curve: ParameterCurve::Enum {
                labels: vec![
                    String::from("低通"),
                    String::from("高通"),
                    String::from("带通"),
                ],
            },
            min: 0.0,
            max: 2.0,
            default: 0.0,
            step: Some(1.0),
            automatable: false,
        },
    ]
}

fn sample_manifest() -> WhiteboxPluginManifest {
    WhiteboxPluginManifest {
        id: String::from("org.unbound.eq.precision"),
        display_name: String::from("精密母带均衡器"),
        vendor: String::from("Unbound Audio"),
        version: SemVer::new(1, 2, 0),
        capabilities: AbiCapabilities::REALTIME_AUDIO
            .union(AbiCapabilities::PARAMETER_AUTOMATION)
            .union(AbiCapabilities::LATENCY_REPORTING)
            .union(AbiCapabilities::STATE_SNAPSHOT),
        channel_layout: ChannelLayout::Stereo,
        latency: LatencyReport {
            reported_samples: 64,
            max_samples: 512,
            sample_rate_hz: 48_000,
        },
        zero_alloc_realtime: true,
        linkage: LinkageKind::StaticWhiteboxRust,
        sandbox: sample_budget(),
        declared_tags: vec![String::from("eq"), String::from("mastering")],
        parameters: sample_parameters(),
    }
}

#[test]
fn valid_manifest_passes_and_produces_deterministic_digest() {
    let manifest_a = sample_manifest();
    let mut manifest_b = sample_manifest();
    manifest_b.parameters.reverse();
    manifest_b.declared_tags.reverse();

    let validated_a = match validate_contract(&manifest_a) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "预期合法清单校验通过：{err}");
            return;
        }
    };
    let validated_b = match validate_contract(&manifest_b) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "预期重排清单校验通过：{err}");
            return;
        }
    };

    assert_eq!(validated_a.total_input_channels, 2);
    assert_eq!(validated_a.total_output_channels, 2);
    assert_eq!(validated_a.digest_u64, validated_b.digest_u64);
    assert_eq!(validated_a.digest_hex, validated_b.digest_hex);
    assert_eq!(validated_a.digest_hex.len(), 16);
    assert!(verify_digest(validated_a.digest_u64, validated_b.digest_u64).is_ok());

    let err = verify_digest(validated_a.digest_u64, validated_a.digest_u64 ^ 1);
    assert!(matches!(err, Err(ContractError::DigestMismatch { .. })));
}

#[test]
fn semver_compatibility_rules() {
    let host = SemVer::new(1, 5, 0);
    assert!(SemVer::new(1, 2, 3).is_abi_compatible_with(host));
    assert!(!SemVer::new(1, 6, 0).is_abi_compatible_with(host));
    assert!(!SemVer::new(2, 0, 0).is_abi_compatible_with(host));

    let pre_host = SemVer::new(0, 4, 2);
    assert!(SemVer::new(0, 4, 1).is_abi_compatible_with(pre_host));
    assert!(!SemVer::new(0, 5, 0).is_abi_compatible_with(pre_host));
}

#[test]
fn rejects_zero_version_and_unknown_capability_bits() {
    let mut bad_ver = sample_manifest();
    bad_ver.version = SemVer::new(0, 0, 0);
    assert!(matches!(
        validate_contract(&bad_ver),
        Err(ContractError::InvalidVersion(_))
    ));

    let mut bad_caps = sample_manifest();
    bad_caps.capabilities = AbiCapabilities::from_bits(1 << 40);
    assert!(matches!(
        validate_contract(&bad_caps),
        Err(ContractError::InvalidCapabilities(_))
    ));
}

#[test]
fn rejects_missing_zero_alloc_declaration_for_realtime() {
    let mut manifest = sample_manifest();
    manifest.zero_alloc_realtime = false;
    assert!(matches!(
        validate_contract(&manifest),
        Err(ContractError::ZeroAllocationRequired(_))
    ));
}

#[test]
fn rejects_dynamic_library_linkage_and_ffi_markers() {
    let mut bad_linkage = sample_manifest();
    bad_linkage.linkage = LinkageKind::DynamicLibrary;
    assert!(matches!(
        validate_contract(&bad_linkage),
        Err(ContractError::ForbiddenLinkage(_))
    ));

    let mut bad_tag = sample_manifest();
    bad_tag.declared_tags.push(String::from("plugin.dll"));
    assert!(matches!(
        validate_contract(&bad_tag),
        Err(ContractError::ForbiddenFfiMarker { .. })
    ));

    let mut bad_vendor = sample_manifest();
    bad_vendor.vendor = String::from("LibLoading Studio");
    assert!(matches!(
        validate_contract(&bad_vendor),
        Err(ContractError::ForbiddenFfiMarker { .. })
    ));
}

#[test]
fn rejects_sandbox_budget_and_permission_violations() {
    let mut net = sample_manifest();
    net.sandbox.allow_network = true;
    assert!(matches!(
        validate_contract(&net),
        Err(ContractError::SandboxPermissionDenied(_))
    ));

    let mut mem = sample_manifest();
    mem.sandbox.max_memory_bytes = MAX_SANDBOX_MEMORY_BYTES + 1;
    assert!(matches!(
        validate_contract(&mem),
        Err(ContractError::SandboxBudgetExceeded(_))
    ));

    let mut cpu = sample_manifest();
    cpu.sandbox.max_cpu_percent = 50.0;
    assert!(matches!(
        validate_contract(&cpu),
        Err(ContractError::SandboxBudgetExceeded(_))
    ));

    let mut alloc = sample_manifest();
    alloc.sandbox.max_audio_thread_alloc_bytes = 64;
    assert!(matches!(
        validate_contract(&alloc),
        Err(ContractError::ZeroAllocationRequired(_))
    ));
}

#[test]
fn rejects_invalid_parameter_curves_and_duplicates() {
    let mut dup = sample_manifest();
    let cloned = dup.parameters[0].clone();
    dup.parameters.push(cloned);
    assert!(matches!(
        validate_contract(&dup),
        Err(ContractError::DuplicateParameterId(_))
    ));

    let mut bad_log = sample_manifest();
    bad_log.parameters[1].min = 0.0;
    assert!(matches!(
        validate_contract(&bad_log),
        Err(ContractError::InvalidParameterRange { .. })
    ));

    let mut bad_db = sample_manifest();
    bad_db.parameters[2].min = -200.0;
    assert!(matches!(
        validate_contract(&bad_db),
        Err(ContractError::InvalidParameterRange { .. })
    ));

    let mut bad_enum = sample_manifest();
    bad_enum.parameters[3].default = 0.5;
    assert!(matches!(
        validate_contract(&bad_enum),
        Err(ContractError::InvalidParameterRange { .. })
    ));

    let mut non_mono = sample_manifest();
    non_mono.parameters[0].min = 100.0;
    non_mono.parameters[0].max = 10.0;
    assert!(matches!(
        validate_contract(&non_mono),
        Err(ContractError::InvalidParameterRange { .. })
    ));
}

#[test]
fn parameter_normalize_denormalize_roundtrip() {
    let params = sample_parameters();
    let log_param = &params[1];
    let norm = match log_param.normalize(1_000.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "对数归一化失败：{err}");
            return;
        }
    };
    let roundtrip = match log_param.denormalize(norm) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "对数反归一化失败：{err}");
            return;
        }
    };
    assert!((roundtrip - 1_000.0).abs() < 1e-6);

    let enum_param = &params[3];
    let enum_norm = match enum_param.normalize(1.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "枚举归一化失败：{err}");
            return;
        }
    };
    assert!((enum_norm - 0.5).abs() < 1e-6);
    assert!(enum_param.normalize(1.25).is_err());
}

#[test]
fn rejects_latency_and_channel_layout_violations() {
    let mut bad_latency = sample_manifest();
    bad_latency.latency.reported_samples = 1024;
    bad_latency.latency.max_samples = 512;
    assert!(matches!(
        validate_contract(&bad_latency),
        Err(ContractError::InvalidLatencyReport(_))
    ));

    let mut bad_sr = sample_manifest();
    bad_sr.latency.sample_rate_hz = 12_345;
    assert!(matches!(
        validate_contract(&bad_sr),
        Err(ContractError::InvalidLatencyReport(_))
    ));

    let mut bad_ch = sample_manifest();
    bad_ch.channel_layout = ChannelLayout::Custom {
        inputs: 0,
        outputs: 0,
    };
    assert!(matches!(
        validate_contract(&bad_ch),
        Err(ContractError::InvalidChannelLayout(_))
    ));
}

#[test]
fn error_display_messages_are_chinese() {
    let err = ContractError::ForbiddenLinkage(String::from("仅允许静态白盒原生模块"));
    let text = err.to_string();
    assert!(text.contains("禁止的模块链接模式"));
    assert!(fnv1a_64(b"unbound-daw") != FNV1A_64_OFFSET_BASIS);
}

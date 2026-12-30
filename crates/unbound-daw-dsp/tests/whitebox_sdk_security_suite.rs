use assert_no_alloc::assert_no_alloc;
use unbound_daw_dsp::whitebox_extension_sdk::{
    ED25519_SIGNATURE_HEX_LEN, ExtensionManifest, ExtensionParamSpec, ExtensionSdkError,
    MAX_EXTENSION_PARAMS, MAX_RT_DEVIATION_EPS, ParamCurve, SHA256_HEX_LEN,
    WHITEBOX_SDK_API_VERSION, WhiteboxDspExtension, denormalize_param_value, is_hex_string_of_len,
    is_valid_extension_id, normalize_param_value, run_sandbox_certification,
    validate_extension_manifest, validate_param_specs,
};

fn make_param(id: u32, slug: &str) -> ExtensionParamSpec {
    ExtensionParamSpec {
        id,
        slug: slug.to_string(),
        label_zh_cn: "增益".to_string(),
        unit: "dB".to_string(),
        min_value: 0.0,
        max_value: 2.0,
        default_value: 1.0,
        curve: ParamCurve::Linear,
        automatable: true,
    }
}

fn make_manifest(param_count: u16) -> ExtensionManifest {
    ExtensionManifest {
        extension_id: "org.unbound-daw.whitebox.security_suite".to_string(),
        display_name_zh_cn: "白盒安全校验扩展".to_string(),
        version: "1.0.0".to_string(),
        sdk_api_version: WHITEBOX_SDK_API_VERSION,
        author: "Unbound DSP".to_string(),
        payload_sha256_hex: "0123456789abcdef0123456789ABCDEF0123456789abcdef0123456789ABCDEF"
            .to_string(),
        key_id: "key-2026-01".to_string(),
        signature_hex: "aAbBcCdDeEfF0123".repeat(8),
        param_count,
    }
}

fn sanitize_sample(value: f32) -> f32 {
    if !value.is_finite() || value.is_subnormal() || value.abs() < 1e-30 {
        0.0
    } else {
        value
    }
}

struct SafeGainFixture {
    manifest: ExtensionManifest,
    specs: Vec<ExtensionParamSpec>,
    gain: f32,
    sample_rate_hz: f32,
    reset_calls: usize,
    process_calls: usize,
}

impl SafeGainFixture {
    fn new(specs: Vec<ExtensionParamSpec>, manifest: ExtensionManifest) -> Self {
        Self {
            manifest,
            specs,
            gain: 1.0,
            sample_rate_hz: 48_000.0,
            reset_calls: 0,
            process_calls: 0,
        }
    }

    fn compliant() -> Self {
        let specs = vec![make_param(1, "gain")];
        let manifest = make_manifest(specs.len() as u16);
        Self::new(specs, manifest)
    }

    fn full_capacity() -> Self {
        let specs: Vec<ExtensionParamSpec> = (0..MAX_EXTENSION_PARAMS)
            .map(|idx| make_param(idx as u32, &format!("param_{idx}")))
            .collect();
        let manifest = make_manifest(specs.len() as u16);
        Self::new(specs, manifest)
    }
}

impl WhiteboxDspExtension for SafeGainFixture {
    fn manifest(&self) -> &ExtensionManifest {
        &self.manifest
    }

    fn param_specs(&self) -> &[ExtensionParamSpec] {
        &self.specs
    }

    fn reset(&mut self, sample_rate_hz: f32) {
        self.reset_calls = self.reset_calls.saturating_add(1);
        self.sample_rate_hz = sample_rate_hz;
        self.gain = 1.0;
    }

    fn set_param_normalized(&mut self, param_id: u32, normalized: f32) {
        if let Some(spec) = self.specs.iter().find(|item| item.id == param_id) {
            let value = denormalize_param_value(spec, normalized);
            if param_id == 1 || param_id == 0 {
                self.gain = sanitize_sample(value);
            }
        }
    }

    fn process_block(&mut self, input: &[f32], output: &mut [f32]) {
        self.process_calls = self.process_calls.saturating_add(1);
        let _sr = self.sample_rate_hz;
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            let safe_in = sanitize_sample(*src);
            *dst = sanitize_sample(safe_in * self.gain);
        }
    }
}

struct NanOnlyLeakFixture {
    manifest: ExtensionManifest,
    specs: Vec<ExtensionParamSpec>,
}

impl NanOnlyLeakFixture {
    fn new() -> Self {
        let specs = vec![make_param(1, "gain")];
        let manifest = make_manifest(specs.len() as u16);
        Self { manifest, specs }
    }
}

impl WhiteboxDspExtension for NanOnlyLeakFixture {
    fn manifest(&self) -> &ExtensionManifest {
        &self.manifest
    }

    fn param_specs(&self) -> &[ExtensionParamSpec] {
        &self.specs
    }

    fn reset(&mut self, _sample_rate_hz: f32) {}

    fn set_param_normalized(&mut self, _param_id: u32, _normalized: f32) {}

    fn process_block(&mut self, input: &[f32], output: &mut [f32]) {
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            if src.is_subnormal() || src.abs() < 1e-30 {
                *dst = 0.0;
            } else {
                *dst = *src;
            }
        }
    }
}

struct DenormalOnlyLeakFixture {
    manifest: ExtensionManifest,
    specs: Vec<ExtensionParamSpec>,
}

impl DenormalOnlyLeakFixture {
    fn new() -> Self {
        let specs = vec![make_param(1, "gain")];
        let manifest = make_manifest(specs.len() as u16);
        Self { manifest, specs }
    }
}

impl WhiteboxDspExtension for DenormalOnlyLeakFixture {
    fn manifest(&self) -> &ExtensionManifest {
        &self.manifest
    }

    fn param_specs(&self) -> &[ExtensionParamSpec] {
        &self.specs
    }

    fn reset(&mut self, _sample_rate_hz: f32) {}

    fn set_param_normalized(&mut self, _param_id: u32, _normalized: f32) {}

    fn process_block(&mut self, input: &[f32], output: &mut [f32]) {
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            if src.is_finite() {
                *dst = *src;
            } else {
                *dst = 0.0;
            }
        }
    }
}

struct CompoundFailureFixture {
    manifest: ExtensionManifest,
    specs: Vec<ExtensionParamSpec>,
    calls: u32,
}

impl CompoundFailureFixture {
    fn new() -> Self {
        let specs = vec![make_param(1, "gain")];
        let manifest = make_manifest(specs.len() as u16);
        Self {
            manifest,
            specs,
            calls: 0,
        }
    }
}

impl WhiteboxDspExtension for CompoundFailureFixture {
    fn manifest(&self) -> &ExtensionManifest {
        &self.manifest
    }

    fn param_specs(&self) -> &[ExtensionParamSpec] {
        &self.specs
    }

    fn reset(&mut self, _sample_rate_hz: f32) {
        self.calls = 0;
    }

    fn set_param_normalized(&mut self, _param_id: u32, _normalized: f32) {}

    fn process_block(&mut self, input: &[f32], output: &mut [f32]) {
        self.calls = self.calls.wrapping_add(1);
        let bias = if self.calls > 1 { 0.1 } else { 0.0 };
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            if !src.is_finite() || src.is_subnormal() {
                *dst = *src;
            } else {
                *dst = *src + bias;
            }
        }
    }
}

#[test]
fn hex_validation_accepts_exact_mixed_case_ascii_hex() {
    let lower_sha = "a".repeat(SHA256_HEX_LEN);
    let upper_sha = "F".repeat(SHA256_HEX_LEN);
    let mixed_sig = "09aAfF55".repeat(ED25519_SIGNATURE_HEX_LEN / 8);

    assert!(is_hex_string_of_len(&lower_sha, SHA256_HEX_LEN));
    assert!(is_hex_string_of_len(&upper_sha, SHA256_HEX_LEN));
    assert!(is_hex_string_of_len(&mixed_sig, ED25519_SIGNATURE_HEX_LEN));
    assert_eq!(validate_extension_manifest(&make_manifest(1), 1), Ok(()));
}

#[test]
fn signature_and_digest_reject_truncation_extension_non_hex_and_utf8() {
    let bad_digests = [
        String::new(),
        "a".repeat(SHA256_HEX_LEN - 1),
        "a".repeat(SHA256_HEX_LEN + 1),
        "g".repeat(SHA256_HEX_LEN),
        format!("{} ", "a".repeat(SHA256_HEX_LEN - 1)),
        "é".repeat(SHA256_HEX_LEN / 2),
    ];
    for digest in bad_digests {
        let mut manifest = make_manifest(1);
        manifest.payload_sha256_hex = digest;
        assert_eq!(
            validate_extension_manifest(&manifest, 1),
            Err(ExtensionSdkError::InvalidPayloadDigest)
        );
    }

    let bad_signatures = [
        String::new(),
        "b".repeat(ED25519_SIGNATURE_HEX_LEN - 1),
        "b".repeat(ED25519_SIGNATURE_HEX_LEN + 1),
        "z".repeat(ED25519_SIGNATURE_HEX_LEN),
        format!(" {}", "b".repeat(ED25519_SIGNATURE_HEX_LEN - 1)),
        "é".repeat(ED25519_SIGNATURE_HEX_LEN / 2),
    ];
    for sig in bad_signatures {
        let mut manifest = make_manifest(1);
        manifest.signature_hex = sig;
        assert_eq!(
            validate_extension_manifest(&manifest, 1),
            Err(ExtensionSdkError::InvalidSignatureHex)
        );
    }
}

#[test]
fn manifest_rejects_empty_and_whitespace_identity_fields() {
    let mut empty_id = make_manifest(1);
    empty_id.extension_id = "   ".to_string();
    assert_eq!(
        validate_extension_manifest(&empty_id, 1),
        Err(ExtensionSdkError::EmptyExtensionId)
    );

    let mut empty_name = make_manifest(1);
    empty_name.display_name_zh_cn = "\t\n".to_string();
    assert_eq!(
        validate_extension_manifest(&empty_name, 1),
        Err(ExtensionSdkError::EmptyDisplayName)
    );

    let mut empty_version = make_manifest(1);
    empty_version.version = String::new();
    assert_eq!(
        validate_extension_manifest(&empty_version, 1),
        Err(ExtensionSdkError::EmptyVersion)
    );

    let mut empty_author = make_manifest(1);
    empty_author.author = "  ".to_string();
    assert_eq!(
        validate_extension_manifest(&empty_author, 1),
        Err(ExtensionSdkError::EmptyAuthor)
    );

    let mut empty_key = make_manifest(1);
    empty_key.key_id = " ".to_string();
    assert_eq!(
        validate_extension_manifest(&empty_key, 1),
        Err(ExtensionSdkError::EmptyKeyId)
    );
}

#[test]
fn manifest_rejects_path_traversal_and_metacharacters_in_extension_id() {
    assert!(is_valid_extension_id("org.unbound-daw_ext.01"));
    let invalid_ids = [
        "",
        "..",
        "../evil",
        "org..bad",
        "org/bad",
        "org\\bad",
        "org bad",
        "org;bad",
        "org\0bad",
        "插件.扩展",
    ];
    for id in invalid_ids {
        assert!(!is_valid_extension_id(id));
        if !id.trim().is_empty() {
            let mut manifest = make_manifest(1);
            manifest.extension_id = id.to_string();
            assert_eq!(
                validate_extension_manifest(&manifest, 1),
                Err(ExtensionSdkError::InvalidExtensionId(id.to_string()))
            );
        }
    }
}

#[test]
fn manifest_rejects_unsupported_api_versions_and_param_count_mismatch() {
    for bad_version in [0_u32, WHITEBOX_SDK_API_VERSION + 1, u32::MAX] {
        let mut manifest = make_manifest(1);
        manifest.sdk_api_version = bad_version;
        assert_eq!(
            validate_extension_manifest(&manifest, 1),
            Err(ExtensionSdkError::UnsupportedApiVersion {
                found: bad_version,
                expected: WHITEBOX_SDK_API_VERSION,
            })
        );
    }

    for (manifest_count, actual_count) in
        [(0_u16, 1_usize), (2_u16, 1_usize), (u16::MAX, 128_usize)]
    {
        let manifest = make_manifest(manifest_count);
        assert_eq!(
            validate_extension_manifest(&manifest, actual_count),
            Err(ExtensionSdkError::ParamCountMismatch {
                manifest: usize::from(manifest_count),
                actual: actual_count,
            })
        );
    }
}

#[test]
fn sandbox_fails_closed_before_execution_on_invalid_manifest_or_specs() {
    let mut bad_sig = make_manifest(1);
    bad_sig.signature_hex = "deadbeef".to_string();
    let mut ext_sig = SafeGainFixture::new(vec![make_param(1, "gain")], bad_sig);
    assert_eq!(
        run_sandbox_certification(&mut ext_sig, 48_000.0, 128, 512),
        Err(ExtensionSdkError::InvalidSignatureHex)
    );
    assert_eq!(ext_sig.reset_calls, 0);
    assert_eq!(ext_sig.process_calls, 0);

    let mut bad_digest = make_manifest(1);
    bad_digest.payload_sha256_hex = "0".repeat(12);
    let mut ext_digest = SafeGainFixture::new(vec![make_param(1, "gain")], bad_digest);
    assert_eq!(
        run_sandbox_certification(&mut ext_digest, 48_000.0, 128, 512),
        Err(ExtensionSdkError::InvalidPayloadDigest)
    );
    assert_eq!(ext_digest.reset_calls, 0);
    assert_eq!(ext_digest.process_calls, 0);

    let dup_specs = vec![make_param(1, "gain"), make_param(1, "other")];
    let mut ext_specs = SafeGainFixture::new(dup_specs, make_manifest(2));
    assert_eq!(
        run_sandbox_certification(&mut ext_specs, 48_000.0, 128, 512),
        Err(ExtensionSdkError::DuplicateParamId(1))
    );
    assert_eq!(ext_specs.reset_calls, 0);
    assert_eq!(ext_specs.process_calls, 0);
}

#[test]
fn sandbox_fails_closed_on_invalid_harness_parameters_without_calling_dsp() {
    let mut ext = SafeGainFixture::compliant();
    for bad_sr in [
        0.0_f32,
        -48_000.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ] {
        assert_eq!(
            run_sandbox_certification(&mut ext, bad_sr, 128, 512),
            Err(ExtensionSdkError::InvalidSampleRate)
        );
    }
    assert_eq!(
        run_sandbox_certification(&mut ext, 48_000.0, 0, 512),
        Err(ExtensionSdkError::InvalidBlockSize)
    );
    assert_eq!(
        run_sandbox_certification(&mut ext, 48_000.0, 128, 0),
        Err(ExtensionSdkError::InvalidTotalFrames)
    );
    assert_eq!(ext.reset_calls, 0);
    assert_eq!(ext.process_calls, 0);
}

#[test]
fn sandbox_isolates_nan_denormal_and_compound_failure_penalties() {
    let mut nan_ext = NanOnlyLeakFixture::new();
    let nan_report = run_sandbox_certification(&mut nan_ext, 48_000.0, 128, 512);
    assert!(nan_report.is_ok());
    if let Ok(report) = nan_report {
        assert!(!report.zero_nan_inf);
        assert!(report.denormal_safe);
        assert!(!report.passed);
        assert!(report.cert_score <= 60);
    }

    let mut denorm_ext = DenormalOnlyLeakFixture::new();
    let denorm_report = run_sandbox_certification(&mut denorm_ext, 48_000.0, 128, 512);
    assert!(denorm_report.is_ok());
    if let Ok(report) = denorm_report {
        assert!(report.zero_nan_inf);
        assert!(!report.denormal_safe);
        assert!(!report.passed);
        assert_eq!(report.cert_score, 75);
    }

    let mut compound_ext = CompoundFailureFixture::new();
    let compound_report = run_sandbox_certification(&mut compound_ext, 48_000.0, 128, 512);
    assert!(compound_report.is_ok());
    if let Ok(report) = compound_report {
        assert!(!report.zero_nan_inf);
        assert!(!report.denormal_safe);
        assert!(report.rt_vs_offline_max_delta > MAX_RT_DEVIATION_EPS);
        assert!(!report.passed);
        assert!(report.cert_score <= 10);
    }
}

#[test]
fn sandbox_certifies_unaligned_tail_blocks_deterministically() {
    let mut ext = SafeGainFixture::compliant();
    let report = run_sandbox_certification(&mut ext, 48_000.0, 96, 500);
    assert!(report.is_ok());
    if let Ok(report) = report {
        assert!(report.zero_nan_inf);
        assert!(report.denormal_safe);
        assert!(report.rt_vs_offline_max_delta <= MAX_RT_DEVIATION_EPS);
        assert!(report.peak_block_budget_ratio <= 1.0);
        assert!(report.passed);
        assert_eq!(report.cert_score, 100);
    }
}

#[test]
fn param_spec_validation_rejects_trimmed_slug_collisions_and_bad_bounds() {
    let trimmed_collision = vec![make_param(1, " gain "), make_param(2, "gain")];
    assert_eq!(
        validate_param_specs(&trimmed_collision),
        Err(ExtensionSdkError::DuplicateParamSlug("gain".to_string()))
    );

    let mut eq_range = make_param(3, "eq");
    eq_range.min_value = 1.0;
    eq_range.max_value = 1.0;
    eq_range.default_value = 1.0;
    assert_eq!(
        validate_param_specs(&[eq_range]),
        Err(ExtensionSdkError::InvalidParamRange { param_id: 3 })
    );

    let mut nan_default = make_param(4, "nan_def");
    nan_default.default_value = f32::NAN;
    assert_eq!(
        validate_param_specs(&[nan_default]),
        Err(ExtensionSdkError::NonFiniteParamBound { param_id: 4 })
    );

    let mut neg_log = make_param(5, "neg_log");
    neg_log.curve = ParamCurve::Logarithmic;
    neg_log.min_value = -1.0;
    neg_log.max_value = 10.0;
    neg_log.default_value = 1.0;
    assert_eq!(
        validate_param_specs(&[neg_log]),
        Err(ExtensionSdkError::InvalidLogRange { param_id: 5 })
    );

    let too_many: Vec<ExtensionParamSpec> = (0..=MAX_EXTENSION_PARAMS)
        .map(|idx| make_param(idx as u32, &format!("p_{idx}")))
        .collect();
    assert_eq!(
        validate_param_specs(&too_many),
        Err(ExtensionSdkError::TooManyParams {
            count: MAX_EXTENSION_PARAMS + 1,
            max: MAX_EXTENSION_PARAMS,
        })
    );
}

#[test]
fn param_curve_normalization_clamps_non_finite_and_out_of_range_values() {
    let curves = [
        ExtensionParamSpec {
            id: 1,
            slug: "lin".to_string(),
            label_zh_cn: "线性".to_string(),
            unit: String::new(),
            min_value: 0.0,
            max_value: 10.0,
            default_value: 5.0,
            curve: ParamCurve::Linear,
            automatable: true,
        },
        ExtensionParamSpec {
            id: 2,
            slug: "log".to_string(),
            label_zh_cn: "对数".to_string(),
            unit: "Hz".to_string(),
            min_value: 20.0,
            max_value: 20_000.0,
            default_value: 1_000.0,
            curve: ParamCurve::Logarithmic,
            automatable: true,
        },
        ExtensionParamSpec {
            id: 3,
            slug: "step".to_string(),
            label_zh_cn: "步进".to_string(),
            unit: String::new(),
            min_value: 0.0,
            max_value: 4.0,
            default_value: 2.0,
            curve: ParamCurve::Stepped,
            automatable: false,
        },
        ExtensionParamSpec {
            id: 4,
            slug: "toggle".to_string(),
            label_zh_cn: "开关".to_string(),
            unit: String::new(),
            min_value: 0.0,
            max_value: 1.0,
            default_value: 0.0,
            curve: ParamCurve::Toggle,
            automatable: true,
        },
    ];

    for spec in &curves {
        assert_eq!(normalize_param_value(spec, f32::NAN), 0.0);
        assert_eq!(normalize_param_value(spec, f32::INFINITY), 0.0);
        assert_eq!(normalize_param_value(spec, f32::NEG_INFINITY), 0.0);
        assert_eq!(normalize_param_value(spec, -100.0), 0.0);
        assert_eq!(normalize_param_value(spec, 1_000_000.0), 1.0);

        let denorm_nan = denormalize_param_value(spec, f32::NAN);
        let denorm_low = denormalize_param_value(spec, -2.0);
        let denorm_high = denormalize_param_value(spec, 2.0);
        assert!(denorm_nan.is_finite());
        assert_eq!(denorm_low, spec.min_value);
        assert_eq!(denorm_high, spec.max_value);
    }
}

#[test]
fn rt_hot_path_is_zero_allocation_across_block_sizes_and_edge_signals() {
    let mut ext = SafeGainFixture::compliant();
    ext.reset(48_000.0);
    let mut input = [0.25_f32; 1024];
    input[0] = f32::NAN;
    input[1] = f32::INFINITY;
    input[2] = f32::NEG_INFINITY;
    input[3] = 1e-40_f32;
    let mut output = [0.0_f32; 1024];

    assert_no_alloc(|| {
        for block_len in [1_usize, 32, 64, 128, 256, 512, 1024] {
            ext.set_param_normalized(1, 0.75);
            ext.process_block(&input[..block_len], &mut output[..block_len]);
        }
        ext.process_block(&[], &mut []);
    });

    assert_eq!(output[0], 0.0);
    assert_eq!(output[1], 0.0);
    assert_eq!(output[2], 0.0);
    assert_eq!(output[3], 0.0);
    assert!((output[4] - 0.375).abs() < 1e-6);
}

#[test]
fn rt_full_capacity_param_updates_and_processing_are_zero_allocation() {
    let mut ext = SafeGainFixture::full_capacity();
    assert_eq!(validate_param_specs(ext.param_specs()), Ok(()));
    assert_eq!(
        validate_extension_manifest(ext.manifest(), ext.param_specs().len()),
        Ok(())
    );
    ext.reset(48_000.0);
    let input = [0.5_f32; 128];
    let mut output = [0.0_f32; 128];

    assert_no_alloc(|| {
        for id in 0..(MAX_EXTENSION_PARAMS as u32) {
            ext.set_param_normalized(id, 0.5);
        }
        ext.process_block(&input, &mut output);
    });

    assert!((output[0] - 0.5).abs() < 1e-6);
}

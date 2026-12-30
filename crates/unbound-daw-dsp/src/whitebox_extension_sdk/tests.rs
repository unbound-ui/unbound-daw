use assert_no_alloc::assert_no_alloc;

use super::error::ExtensionSdkError;
use super::extension_trait::WhiteboxDspExtension;
use super::manifest::{
    ED25519_SIGNATURE_HEX_LEN, ExtensionManifest, SHA256_HEX_LEN, WHITEBOX_SDK_API_VERSION,
    validate_extension_manifest,
};
use super::param_spec::{
    ExtensionParamSpec, MAX_EXTENSION_PARAMS, ParamCurve, denormalize_param_value,
    normalize_param_value, validate_param_specs,
};
use super::sandbox_harness::{MAX_RT_DEVIATION_EPS, run_sandbox_certification};

fn sample_param(id: u32, slug: &str) -> ExtensionParamSpec {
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

fn sample_manifest(param_count: u16) -> ExtensionManifest {
    ExtensionManifest {
        extension_id: "org.unbound.whitebox.gain".to_string(),
        display_name_zh_cn: "白盒纯净增益".to_string(),
        version: "1.0.0".to_string(),
        sdk_api_version: WHITEBOX_SDK_API_VERSION,
        author: "Unbound DSP".to_string(),
        payload_sha256_hex: "a".repeat(SHA256_HEX_LEN),
        key_id: "key-2026-01".to_string(),
        signature_hex: "b".repeat(ED25519_SIGNATURE_HEX_LEN),
        param_count,
    }
}

struct CompliantGainExtension {
    manifest: ExtensionManifest,
    specs: Vec<ExtensionParamSpec>,
    gain: f32,
    sample_rate_hz: f32,
}

impl CompliantGainExtension {
    fn new() -> Self {
        let specs = vec![sample_param(1, "gain")];
        let manifest = sample_manifest(specs.len() as u16);
        Self {
            manifest,
            specs,
            gain: 1.0,
            sample_rate_hz: 48_000.0,
        }
    }
}

impl WhiteboxDspExtension for CompliantGainExtension {
    fn manifest(&self) -> &ExtensionManifest {
        &self.manifest
    }

    fn param_specs(&self) -> &[ExtensionParamSpec] {
        &self.specs
    }

    fn reset(&mut self, sample_rate_hz: f32) {
        self.sample_rate_hz = sample_rate_hz;
        self.gain = 1.0;
    }

    fn set_param_normalized(&mut self, param_id: u32, normalized: f32) {
        if param_id == 1
            && let Some(spec) = self.specs.first()
        {
            self.gain = denormalize_param_value(spec, normalized);
        }
    }

    fn process_block(&mut self, input: &[f32], output: &mut [f32]) {
        let _sr = self.sample_rate_hz;
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            let value = if src.is_finite() {
                *src * self.gain
            } else {
                0.0
            };
            *dst = if value.abs() < 1e-30 { 0.0 } else { value };
        }
    }
}

struct LeakyNanExtension {
    manifest: ExtensionManifest,
    specs: Vec<ExtensionParamSpec>,
}

impl LeakyNanExtension {
    fn new() -> Self {
        let specs = vec![sample_param(1, "gain")];
        Self {
            manifest: sample_manifest(specs.len() as u16),
            specs,
        }
    }
}

impl WhiteboxDspExtension for LeakyNanExtension {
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
            *dst = *src;
        }
    }
}

struct NonDeterministicBlockExtension {
    manifest: ExtensionManifest,
    specs: Vec<ExtensionParamSpec>,
    block_calls: u32,
}

impl NonDeterministicBlockExtension {
    fn new() -> Self {
        let specs = vec![sample_param(1, "gain")];
        Self {
            manifest: sample_manifest(specs.len() as u16),
            specs,
            block_calls: 0,
        }
    }
}

impl WhiteboxDspExtension for NonDeterministicBlockExtension {
    fn manifest(&self) -> &ExtensionManifest {
        &self.manifest
    }

    fn param_specs(&self) -> &[ExtensionParamSpec] {
        &self.specs
    }

    fn reset(&mut self, _sample_rate_hz: f32) {
        self.block_calls = 0;
    }

    fn set_param_normalized(&mut self, _param_id: u32, _normalized: f32) {}

    fn process_block(&mut self, input: &[f32], output: &mut [f32]) {
        self.block_calls = self.block_calls.wrapping_add(1);
        let bias = if self.block_calls > 1 { 0.05 } else { 0.0 };
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            let safe = if src.is_finite() { *src } else { 0.0 };
            let out = safe + bias;
            *dst = if out.abs() < 1e-30 { 0.0 } else { out };
        }
    }
}

#[test]
fn valid_param_specs_pass() {
    let specs = vec![
        sample_param(1, "gain"),
        ExtensionParamSpec {
            id: 2,
            slug: "cutoff".to_string(),
            label_zh_cn: "截止频率".to_string(),
            unit: "Hz".to_string(),
            min_value: 20.0,
            max_value: 20_000.0,
            default_value: 1_000.0,
            curve: ParamCurve::Logarithmic,
            automatable: true,
        },
        ExtensionParamSpec {
            id: 3,
            slug: "bypass".to_string(),
            label_zh_cn: "旁路".to_string(),
            unit: String::new(),
            min_value: 0.0,
            max_value: 1.0,
            default_value: 0.0,
            curve: ParamCurve::Toggle,
            automatable: true,
        },
    ];
    assert_eq!(validate_param_specs(&specs), Ok(()));
}

#[test]
fn duplicate_param_id_is_rejected() {
    let specs = vec![sample_param(7, "gain_a"), sample_param(7, "gain_b")];
    assert_eq!(
        validate_param_specs(&specs),
        Err(ExtensionSdkError::DuplicateParamId(7))
    );
}

#[test]
fn duplicate_param_slug_is_rejected() {
    let specs = vec![sample_param(1, "gain"), sample_param(2, "gain")];
    assert_eq!(
        validate_param_specs(&specs),
        Err(ExtensionSdkError::DuplicateParamSlug("gain".to_string()))
    );
}

#[test]
fn empty_slug_and_label_are_rejected() {
    let mut bad_slug = sample_param(1, "   ");
    assert_eq!(
        validate_param_specs(std::slice::from_ref(&bad_slug)),
        Err(ExtensionSdkError::EmptyParamSlug(1))
    );
    bad_slug.slug = "gain".to_string();
    bad_slug.label_zh_cn = "  ".to_string();
    assert_eq!(
        validate_param_specs(&[bad_slug]),
        Err(ExtensionSdkError::EmptyParamLabel(1))
    );
}

#[test]
fn default_value_out_of_range_is_rejected() {
    let mut low = sample_param(1, "low");
    low.default_value = -0.1;
    assert_eq!(
        validate_param_specs(&[low]),
        Err(ExtensionSdkError::DefaultOutOfRange { param_id: 1 })
    );

    let mut high = sample_param(2, "high");
    high.default_value = 2.5;
    assert_eq!(
        validate_param_specs(&[high]),
        Err(ExtensionSdkError::DefaultOutOfRange { param_id: 2 })
    );
}

#[test]
fn invalid_range_and_non_finite_bounds_are_rejected() {
    let mut inverted = sample_param(3, "inv");
    inverted.min_value = 2.0;
    inverted.max_value = 1.0;
    inverted.default_value = 1.5;
    assert_eq!(
        validate_param_specs(&[inverted]),
        Err(ExtensionSdkError::InvalidParamRange { param_id: 3 })
    );

    let mut non_finite = sample_param(4, "nan");
    non_finite.max_value = f32::INFINITY;
    assert_eq!(
        validate_param_specs(&[non_finite]),
        Err(ExtensionSdkError::NonFiniteParamBound { param_id: 4 })
    );
}

#[test]
fn logarithmic_non_positive_min_is_rejected() {
    let mut spec = sample_param(5, "freq");
    spec.curve = ParamCurve::Logarithmic;
    spec.min_value = 0.0;
    assert_eq!(
        validate_param_specs(&[spec]),
        Err(ExtensionSdkError::InvalidLogRange { param_id: 5 })
    );
}

#[test]
fn max_extension_params_boundary_is_enforced() {
    let exact: Vec<ExtensionParamSpec> = (0..MAX_EXTENSION_PARAMS)
        .map(|i| sample_param(i as u32, &format!("p_{i}")))
        .collect();
    assert_eq!(validate_param_specs(&exact), Ok(()));

    let too_many: Vec<ExtensionParamSpec> = (0..=MAX_EXTENSION_PARAMS)
        .map(|i| sample_param(i as u32, &format!("p_{i}")))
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
fn param_curve_normalize_denormalize_roundtrip() {
    let lin = sample_param(1, "lin");
    let lin_norm = normalize_param_value(&lin, 1.5);
    assert!((denormalize_param_value(&lin, lin_norm) - 1.5).abs() < 1e-5);

    let log_spec = ExtensionParamSpec {
        id: 2,
        slug: "freq".to_string(),
        label_zh_cn: "频率".to_string(),
        unit: "Hz".to_string(),
        min_value: 20.0,
        max_value: 20_000.0,
        default_value: 200.0,
        curve: ParamCurve::Logarithmic,
        automatable: true,
    };
    let log_norm = normalize_param_value(&log_spec, 2_000.0);
    assert!((denormalize_param_value(&log_spec, log_norm) - 2_000.0).abs() < 0.1);

    let stepped = ExtensionParamSpec {
        id: 3,
        slug: "mode".to_string(),
        label_zh_cn: "模式".to_string(),
        unit: String::new(),
        min_value: 0.0,
        max_value: 4.0,
        default_value: 2.0,
        curve: ParamCurve::Stepped,
        automatable: false,
    };
    assert_eq!(denormalize_param_value(&stepped, 0.49), 2.0);

    let toggle = ExtensionParamSpec {
        id: 4,
        slug: "on".to_string(),
        label_zh_cn: "开关".to_string(),
        unit: String::new(),
        min_value: 0.0,
        max_value: 1.0,
        default_value: 0.0,
        curve: ParamCurve::Toggle,
        automatable: true,
    };
    assert_eq!(denormalize_param_value(&toggle, 0.7), 1.0);
    assert_eq!(normalize_param_value(&toggle, 0.2), 0.0);
}

#[test]
fn valid_manifest_passes() {
    let manifest = sample_manifest(3);
    assert_eq!(validate_extension_manifest(&manifest, 3), Ok(()));
}

#[test]
fn mismatched_sdk_api_version_is_rejected() {
    let mut manifest = sample_manifest(1);
    manifest.sdk_api_version = WHITEBOX_SDK_API_VERSION + 1;
    assert_eq!(
        validate_extension_manifest(&manifest, 1),
        Err(ExtensionSdkError::UnsupportedApiVersion {
            found: WHITEBOX_SDK_API_VERSION + 1,
            expected: WHITEBOX_SDK_API_VERSION,
        })
    );
}

#[test]
fn empty_or_invalid_digest_is_rejected() {
    let mut manifest = sample_manifest(1);
    manifest.payload_sha256_hex = String::new();
    assert_eq!(
        validate_extension_manifest(&manifest, 1),
        Err(ExtensionSdkError::InvalidPayloadDigest)
    );

    manifest.payload_sha256_hex = "z".repeat(SHA256_HEX_LEN);
    assert_eq!(
        validate_extension_manifest(&manifest, 1),
        Err(ExtensionSdkError::InvalidPayloadDigest)
    );
}

#[test]
fn empty_or_invalid_signature_is_rejected() {
    let mut manifest = sample_manifest(1);
    manifest.signature_hex = String::new();
    assert_eq!(
        validate_extension_manifest(&manifest, 1),
        Err(ExtensionSdkError::InvalidSignatureHex)
    );

    manifest.signature_hex = "1234".to_string();
    assert_eq!(
        validate_extension_manifest(&manifest, 1),
        Err(ExtensionSdkError::InvalidSignatureHex)
    );
}

#[test]
fn invalid_extension_id_and_param_count_mismatch_are_rejected() {
    let mut manifest = sample_manifest(1);
    manifest.extension_id = "org..bad".to_string();
    assert_eq!(
        validate_extension_manifest(&manifest, 1),
        Err(ExtensionSdkError::InvalidExtensionId(
            "org..bad".to_string()
        ))
    );

    let ok_manifest = sample_manifest(2);
    assert_eq!(
        validate_extension_manifest(&ok_manifest, 1),
        Err(ExtensionSdkError::ParamCountMismatch {
            manifest: 2,
            actual: 1,
        })
    );
}

#[test]
fn compliant_extension_passes_sandbox_certification() {
    let mut ext = CompliantGainExtension::new();
    let report = run_sandbox_certification(&mut ext, 48_000.0, 128, 1024);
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
fn sandbox_detects_nan_inf_and_denormal_leaks() {
    let mut ext = LeakyNanExtension::new();
    let report = run_sandbox_certification(&mut ext, 48_000.0, 128, 512);
    assert!(report.is_ok());
    if let Ok(report) = report {
        assert!(!report.zero_nan_inf);
        assert!(!report.denormal_safe);
        assert!(!report.passed);
        assert!(report.cert_score < 100);
    }
}

#[test]
fn sandbox_detects_rt_vs_offline_divergence() {
    let mut ext = NonDeterministicBlockExtension::new();
    let report = run_sandbox_certification(&mut ext, 48_000.0, 128, 512);
    assert!(report.is_ok());
    if let Ok(report) = report {
        assert!(report.rt_vs_offline_max_delta > MAX_RT_DEVIATION_EPS);
        assert!(!report.passed);
        assert!(report.cert_score <= 75);
    }
}

#[test]
fn sandbox_rejects_invalid_harness_parameters() {
    let mut ext = CompliantGainExtension::new();
    assert_eq!(
        run_sandbox_certification(&mut ext, 0.0, 128, 512),
        Err(ExtensionSdkError::InvalidSampleRate)
    );
    assert_eq!(
        run_sandbox_certification(&mut ext, f32::NAN, 128, 512),
        Err(ExtensionSdkError::InvalidSampleRate)
    );
    assert_eq!(
        run_sandbox_certification(&mut ext, 48_000.0, 0, 512),
        Err(ExtensionSdkError::InvalidBlockSize)
    );
    assert_eq!(
        run_sandbox_certification(&mut ext, 48_000.0, 128, 0),
        Err(ExtensionSdkError::InvalidTotalFrames)
    );
}

#[test]
fn process_block_is_zero_allocation() {
    let mut ext = CompliantGainExtension::new();
    ext.reset(48_000.0);
    let input = [0.25_f32; 128];
    let mut output = [0.0_f32; 128];
    assert_no_alloc(|| {
        ext.process_block(&input, &mut output);
    });
    assert!((output[0] - 0.25).abs() < 1e-6);
}

#[test]
fn sandbox_certification_is_deterministic_across_runs() {
    let mut ext_a = CompliantGainExtension::new();
    let mut ext_b = CompliantGainExtension::new();
    let report_a = run_sandbox_certification(&mut ext_a, 48_000.0, 128, 1024);
    let report_b = run_sandbox_certification(&mut ext_b, 48_000.0, 128, 1024);
    assert!(report_a.is_ok());
    assert!(report_b.is_ok());
    if let (Ok(a), Ok(b)) = (report_a, report_b) {
        assert_eq!(a.zero_nan_inf, b.zero_nan_inf);
        assert_eq!(a.denormal_safe, b.denormal_safe);
        assert_eq!(a.rt_vs_offline_max_delta, b.rt_vs_offline_max_delta);
        assert_eq!(a.passed, b.passed);
        assert_eq!(a.cert_score, b.cert_score);
    }
}

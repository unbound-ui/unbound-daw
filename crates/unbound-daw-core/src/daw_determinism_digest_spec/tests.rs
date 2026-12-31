use std::collections::BTreeMap;

use super::{
    COMMERCIAL_RT_BUDGET_TABLE, DEFAULT_CLEAN_MIX_TRUE_PEAK_CEILING_DBTP, DEFAULT_MAX_ABS_DIFF,
    DEFAULT_MAX_RMS_DIFF, DETERMINISM_DIGEST_SCHEMA_VERSION_V1, DeterminismDigestError,
    RegressionThresholds, RenderFingerprintConfig, RenderProfile, SampleEncoding, VerdictStatus,
    ViolationCode, canonicalize_f32, compute_diff_metrics, compute_render_fingerprint,
    evaluate_fingerprint_only, evaluate_regression, lookup_rt_budget, summarize_batch_verdicts,
    verify_digest_hex,
};

fn build_sine_stereo(frames: usize, sample_rate_hz: u32, freq_hz: f32, amp: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames.saturating_mul(2));
    let tau = core::f32::consts::TAU;
    let sr = sample_rate_hz as f32;
    for i in 0..frames {
        let phase = tau * freq_hz * (i as f32) / sr;
        let sample = amp * phase.sin();
        out.push(sample);
        out.push(sample);
    }
    out
}

#[test]
fn fingerprint_is_deterministic_and_normalizes_negative_zero() -> Result<(), String> {
    let config = RenderFingerprintConfig::default_offline_48k_stereo();
    let mut samples_a = build_sine_stereo(256, 48_000, 440.0, 0.25);
    let mut samples_b = samples_a.clone();
    samples_a[0] = 0.0_f32;
    samples_b[0] = -0.0_f32;

    let fp_a = compute_render_fingerprint(&samples_a, &config).map_err(|e| e.to_string())?;
    let fp_b = compute_render_fingerprint(&samples_b, &config).map_err(|e| e.to_string())?;

    assert_eq!(fp_a.digest_fnv1a64, fp_b.digest_fnv1a64);
    assert_eq!(fp_a.digest_hex, fp_b.digest_hex);
    assert_eq!(fp_a.digest_hex.len(), 16);
    assert!(fp_a.digest_matches(&fp_b));
    assert_eq!(canonicalize_f32(-0.0_f32, true, 0xffff_ffff).to_bits(), 0);
    verify_digest_hex(&fp_a, &fp_b.digest_hex).map_err(|e| e.to_string())?;
    Ok(())
}

#[test]
fn fingerprint_rejects_invalid_config_and_inputs() {
    let mut bad_version = RenderFingerprintConfig::default_offline_48k_stereo();
    bad_version.schema_version = 99;
    let samples = build_sine_stereo(16, 48_000, 440.0, 0.2);
    assert_eq!(
        compute_render_fingerprint(&samples, &bad_version),
        Err(DeterminismDigestError::UnsupportedSchemaVersion { version: 99 })
    );

    let mut bad_channels = RenderFingerprintConfig::default_offline_48k_stereo();
    bad_channels.channels = 0;
    assert_eq!(
        compute_render_fingerprint(&samples, &bad_channels),
        Err(DeterminismDigestError::InvalidChannelCount { channels: 0 })
    );

    let config = RenderFingerprintConfig::default_offline_48k_stereo();
    assert_eq!(
        compute_render_fingerprint(&[], &config),
        Err(DeterminismDigestError::EmptyInput { field: "samples" })
    );

    let odd_samples = vec![0.1_f32, 0.2_f32, 0.3_f32];
    assert!(matches!(
        compute_render_fingerprint(&odd_samples, &config),
        Err(DeterminismDigestError::OutOfRange {
            field: "samples",
            ..
        })
    ));
}

#[test]
fn regression_passes_within_commercial_thresholds() -> Result<(), String> {
    let config = RenderFingerprintConfig::default_offline_48k_stereo();
    let baseline = build_sine_stereo(512, 48_000, 1_000.0, 0.25);
    let mut candidate = baseline.clone();
    for (idx, sample) in candidate.iter_mut().enumerate() {
        if idx % 16 == 0 {
            *sample += 5e-8_f32;
        }
    }

    let fp_base = compute_render_fingerprint(&baseline, &config).map_err(|e| e.to_string())?;
    let fp_cand = compute_render_fingerprint(&candidate, &config).map_err(|e| e.to_string())?;
    let thresholds =
        RegressionThresholds::commercial_default(DEFAULT_CLEAN_MIX_TRUE_PEAK_CEILING_DBTP);

    let report = evaluate_regression(&fp_base, &fp_cand, &baseline, &candidate, &thresholds)
        .map_err(|e| e.to_string())?;
    assert!(report.is_pass());
    assert_eq!(report.status, VerdictStatus::Pass);
    assert!(!report.exact_digest_match);
    assert!(report.violations.is_empty());

    let strict = RegressionThresholds::strict_bit_exact(DEFAULT_CLEAN_MIX_TRUE_PEAK_CEILING_DBTP);
    let strict_report = evaluate_regression(&fp_base, &fp_cand, &baseline, &candidate, &strict)
        .map_err(|e| e.to_string())?;
    assert!(!strict_report.is_pass());
    assert!(
        strict_report
            .violations
            .iter()
            .any(|v| v.code == ViolationCode::DigestMismatch)
    );
    Ok(())
}

#[test]
fn regression_detects_diff_clip_dc_and_non_finite_violations() -> Result<(), String> {
    let config = RenderFingerprintConfig::default_offline_48k_stereo();
    let baseline = build_sine_stereo(256, 48_000, 440.0, 0.25);
    let mut candidate = baseline.clone();
    candidate[4] = 1.25_f32;
    candidate[5] = f32::NAN;
    for sample in &mut candidate[10..120] {
        *sample += 0.3_f32;
    }

    let fp_base = compute_render_fingerprint(&baseline, &config).map_err(|e| e.to_string())?;
    let fp_cand = compute_render_fingerprint(&candidate, &config).map_err(|e| e.to_string())?;
    let thresholds =
        RegressionThresholds::commercial_default(DEFAULT_CLEAN_MIX_TRUE_PEAK_CEILING_DBTP);

    let report = evaluate_regression(&fp_base, &fp_cand, &baseline, &candidate, &thresholds)
        .map_err(|e| e.to_string())?;
    assert!(!report.is_pass());
    let codes: Vec<ViolationCode> = report.violations.iter().map(|v| v.code).collect();
    assert!(codes.contains(&ViolationCode::NonFiniteDetected));
    assert!(codes.contains(&ViolationCode::ClipDetected));
    assert!(codes.contains(&ViolationCode::MaxAbsDiffExceeded));
    assert!(codes.contains(&ViolationCode::RmsDiffExceeded));
    assert!(codes.contains(&ViolationCode::TruePeakExceeded));
    Ok(())
}

#[test]
fn diff_metrics_and_length_mismatch_are_reported_accurately() -> Result<(), String> {
    let a = vec![0.0_f32, 0.1_f32, 0.2_f32, 0.3_f32];
    let b = vec![0.0_f32, 0.1_f32, 0.200_5_f32, 0.3_f32];
    let diff = compute_diff_metrics(&a, &b, DEFAULT_MAX_ABS_DIFF).map_err(|e| e.to_string())?;
    assert_eq!(diff.sample_count, 4);
    assert_eq!(diff.first_divergent_index, Some(2));
    assert_eq!(diff.divergent_sample_count, 1);
    assert!(diff.max_abs_diff > DEFAULT_MAX_ABS_DIFF);
    assert!(diff.rms_diff > DEFAULT_MAX_RMS_DIFF);

    let short = vec![0.0_f32, 0.1_f32];
    assert_eq!(
        compute_diff_metrics(&a, &short, DEFAULT_MAX_ABS_DIFF),
        Err(DeterminismDigestError::LengthMismatch {
            expected: 4,
            actual: 2
        })
    );
    Ok(())
}

#[test]
fn fingerprint_only_and_batch_summary_work_with_btreemap() -> Result<(), String> {
    let config_a = RenderFingerprintConfig::default_offline_48k_stereo();
    let mut config_b = config_a.clone();
    config_b.encoding = SampleEncoding::F64LeCanonical;
    config_b.profile = RenderProfile::DistPerfGate;

    let samples = build_sine_stereo(128, 48_000, 440.0, 0.25);
    let fp_a = compute_render_fingerprint(&samples, &config_a).map_err(|e| e.to_string())?;
    let fp_b = compute_render_fingerprint(&samples, &config_b).map_err(|e| e.to_string())?;
    let thresholds =
        RegressionThresholds::commercial_default(DEFAULT_CLEAN_MIX_TRUE_PEAK_CEILING_DBTP);

    let pass_report =
        evaluate_fingerprint_only(&fp_a, &fp_a, &thresholds).map_err(|e| e.to_string())?;
    let fail_report =
        evaluate_fingerprint_only(&fp_a, &fp_b, &thresholds).map_err(|e| e.to_string())?;
    assert!(pass_report.is_pass());
    assert!(!fail_report.is_pass());
    assert!(
        fail_report
            .violations
            .iter()
            .any(|v| v.code == ViolationCode::ConfigMismatch)
    );

    let mut batch = BTreeMap::new();
    batch.insert(String::from("case_pass"), pass_report);
    batch.insert(String::from("case_fail"), fail_report);
    let summary = summarize_batch_verdicts(&batch);
    assert_eq!(summary.total_cases, 2);
    assert_eq!(summary.passed_cases, 1);
    assert_eq!(summary.failed_cases, 1);
    assert_eq!(summary.failed_keys, vec![String::from("case_fail")]);
    assert!(!summary.all_passed());

    let manifest = fp_a.to_canonical_manifest();
    assert!(manifest.contains(&format!(
        "schema_version={DETERMINISM_DIGEST_SCHEMA_VERSION_V1}"
    )));
    assert!(manifest.contains(&format!("digest_hex={}", fp_a.digest_hex)));
    Ok(())
}

#[test]
fn rt_budget_table_matches_commercial_matrix() -> Result<(), String> {
    assert_eq!(COMMERCIAL_RT_BUDGET_TABLE.len(), 6);
    let tier = lookup_rt_budget(48_000, 128).ok_or_else(|| String::from("缺少 48kHz/128 档位"))?;
    assert_eq!(tier.allowed_xruns, 0);
    assert!((tier.period_limit_us - 2_667.0).abs() < 0.01);
    assert!((tier.rtf_limit_32_tracks - 0.28).abs() < 1e-6);
    assert!((tier.rtf_limit_64_tracks - 0.48).abs() < 1e-6);
    assert!(lookup_rt_budget(22_050, 64).is_none());
    Ok(())
}

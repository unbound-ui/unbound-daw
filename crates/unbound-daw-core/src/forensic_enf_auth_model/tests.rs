use super::{
    EnfSamplePoint, FORENSIC_ENF_SCHEMA_KEY, FORENSIC_ENF_SCHEMA_VERSION, ForensicAuthVerdict,
    ForensicEnfAuthError, ForensicEnfAuthPlan, PowerGridNominalStandard, TamperAnomalyKind,
    analyze_forensic_enf_authenticity, compute_enf_plan_checksum, default_enf_detection_thresholds,
    deserialize_enf_auth_plan, export_enf_auth_report_csv, match_enf_against_grid_reference,
    nominal_frequency_hz, serialize_enf_auth_plan, validate_enf_auth_plan,
};

fn build_simulated_grid_50hz(total_frames: usize) -> Vec<f64> {
    (0..total_frames)
        .map(|idx| {
            let t = idx as f64;
            50.0 + 0.035 * (t * 0.09).sin()
                + 0.018 * (t * 0.23 + 0.7).cos()
                + 0.009 * (t * 0.51 + 1.4).sin()
        })
        .collect()
}

fn build_authentic_plan(offset: usize, ext_len: usize) -> ForensicEnfAuthPlan {
    let reference = build_simulated_grid_50hz(600);
    let extracted: Vec<EnfSamplePoint> = (0..ext_len)
        .map(|idx| {
            let noise_hz = 0.0005 * ((idx as f64) * 1.37).sin();
            EnfSamplePoint {
                frame_index: idx as u32,
                time_sec: idx as f64,
                freq_hz: reference[offset + idx] + noise_hz,
                phase_rad: 0.1 * ((idx as f64) * 0.05).sin(),
                snr_db: 18.0,
                noise_floor_dbfs: -68.0 + 0.2 * ((idx as f64) * 0.3).cos(),
                dc_offset_linear: 0.001,
            }
        })
        .collect();

    let mut plan = ForensicEnfAuthPlan {
        schema_version: FORENSIC_ENF_SCHEMA_VERSION,
        exhibit_id: "EX-2026-001".to_string(),
        region_grid_label: "华东电网50赫兹基准".to_string(),
        nominal_standard: PowerGridNominalStandard::Grid50Hz,
        frame_hop_sec: 1.0,
        ref_start_epoch_s: 1_767_000_000,
        reference_grid_hz: reference,
        extracted_enf: extracted,
        thresholds: default_enf_detection_thresholds(),
        checksum_fnv1a_64: 0,
    };
    plan.checksum_fnv1a_64 = compute_enf_plan_checksum(&plan);
    plan
}

#[test]
fn nominal_frequencies_match_standards() {
    assert!((nominal_frequency_hz(PowerGridNominalStandard::Grid50Hz) - 50.0).abs() < 1e-12);
    assert!((nominal_frequency_hz(PowerGridNominalStandard::Grid60Hz) - 60.0).abs() < 1e-12);
    assert_eq!(FORENSIC_ENF_SCHEMA_KEY, "forensic_enf_auth_model_v1");
}

#[test]
fn ncc_grid_match_locks_exact_offset_180() -> Result<(), ForensicEnfAuthError> {
    let plan = build_authentic_plan(180, 60);
    let extracted_hz: Vec<f64> = plan.extracted_enf.iter().map(|p| p.freq_hz).collect();
    let matched = match_enf_against_grid_reference(
        &extracted_hz,
        &plan.reference_grid_hz,
        plan.ref_start_epoch_s,
        plan.frame_hop_sec,
        plan.thresholds.min_ncc_match,
    )?;

    assert_eq!(matched.matched_offset_frames, 180);
    assert_eq!(matched.estimated_start_epoch_s, 1_767_000_180);
    assert!(matched.normalized_cross_corr >= 0.95);
    assert!(matched.mean_abs_error_mhz <= 2.0);
    assert!(matched.correlation_confident);

    let report = analyze_forensic_enf_authenticity(&plan)?;
    assert_eq!(report.verdict, ForensicAuthVerdict::AuthenticGridMatched);
    assert!(report.anomalies.is_empty());
    Ok(())
}

#[test]
fn tamper_detector_recalls_all_four_anomaly_kinds() -> Result<(), ForensicEnfAuthError> {
    let mut plan = build_authentic_plan(120, 60);

    plan.extracted_enf[15].freq_hz += 0.08;
    plan.extracted_enf[25].phase_rad += 1.2;
    plan.extracted_enf[35].noise_floor_dbfs += 14.0;
    plan.extracted_enf[45].dc_offset_linear += 0.08;
    plan.checksum_fnv1a_64 = compute_enf_plan_checksum(&plan);

    let report = analyze_forensic_enf_authenticity(&plan)?;
    assert_eq!(report.verdict, ForensicAuthVerdict::SuspectedTampering);
    assert!(
        report
            .anomaly_counts
            .contains_key(&TamperAnomalyKind::EnfFrequencyStep)
    );
    assert!(
        report
            .anomaly_counts
            .contains_key(&TamperAnomalyKind::EnfPhaseDiscontinuity)
    );
    assert!(
        report
            .anomaly_counts
            .contains_key(&TamperAnomalyKind::NoiseFloorJump)
    );
    assert!(
        report
            .anomaly_counts
            .contains_key(&TamperAnomalyKind::DcOffsetShift)
    );

    let csv = export_enf_auth_report_csv(&plan)?;
    assert!(csv.contains("电网频率台阶"));
    assert!(csv.contains("电网相位断层"));
    assert!(csv.contains("本底噪声突变"));
    assert!(csv.contains("直流偏置台阶"));
    Ok(())
}

#[test]
fn weak_enf_returns_inconclusive_verdict() -> Result<(), ForensicEnfAuthError> {
    let mut plan = build_authentic_plan(90, 32);
    for point in &mut plan.extracted_enf {
        point.snr_db = 2.5;
    }
    let report = analyze_forensic_enf_authenticity(&plan)?;
    assert_eq!(report.verdict, ForensicAuthVerdict::InconclusiveWeakEnf);
    Ok(())
}

#[test]
fn validation_rejects_non_finite_and_invalid_lengths() {
    let mut plan = build_authentic_plan(10, 20);
    plan.extracted_enf[4].freq_hz = f64::NAN;
    assert_eq!(
        validate_enf_auth_plan(&plan),
        Err(ForensicEnfAuthError::NonFiniteSample { frame_index: 4 })
    );

    let mut short_plan = build_authentic_plan(10, 20);
    short_plan.extracted_enf.truncate(5);
    assert_eq!(
        validate_enf_auth_plan(&short_plan),
        Err(ForensicEnfAuthError::InvalidEnfLength)
    );

    let mut bad_ref = build_authentic_plan(10, 20);
    bad_ref.reference_grid_hz.truncate(10);
    assert_eq!(
        validate_enf_auth_plan(&bad_ref),
        Err(ForensicEnfAuthError::InvalidReferenceGridLength)
    );

    let mut bad_hop = build_authentic_plan(10, 20);
    bad_hop.frame_hop_sec = 0.0;
    assert_eq!(
        validate_enf_auth_plan(&bad_hop),
        Err(ForensicEnfAuthError::InvalidThresholdOrHop)
    );
}

#[test]
fn codec_roundtrip_and_checksum_tamper_detection() -> Result<(), ForensicEnfAuthError> {
    let plan = build_authentic_plan(180, 60);
    let raw = serialize_enf_auth_plan(&plan)?;
    let restored = deserialize_enf_auth_plan(&raw)?;
    assert_eq!(plan.schema_version, restored.schema_version);
    assert_eq!(plan.exhibit_id, restored.exhibit_id);
    assert_eq!(plan.region_grid_label, restored.region_grid_label);
    assert_eq!(plan.nominal_standard, restored.nominal_standard);
    assert_eq!(plan.ref_start_epoch_s, restored.ref_start_epoch_s);
    assert_eq!(plan.checksum_fnv1a_64, restored.checksum_fnv1a_64);
    assert_eq!(
        plan.reference_grid_hz.len(),
        restored.reference_grid_hz.len()
    );
    for (a, b) in plan
        .reference_grid_hz
        .iter()
        .zip(restored.reference_grid_hz.iter())
    {
        assert!((a - b).abs() < 1e-12);
    }
    assert_eq!(plan.extracted_enf.len(), restored.extracted_enf.len());
    for (a, b) in plan.extracted_enf.iter().zip(restored.extracted_enf.iter()) {
        assert_eq!(a.frame_index, b.frame_index);
        assert!((a.freq_hz - b.freq_hz).abs() < 1e-12);
        assert!((a.phase_rad - b.phase_rad).abs() < 1e-12);
        assert!((a.snr_db - b.snr_db).abs() < 1e-12);
        assert!((a.noise_floor_dbfs - b.noise_floor_dbfs).abs() < 1e-12);
        assert!((a.dc_offset_linear - b.dc_offset_linear).abs() < 1e-12);
    }

    let tampered = raw.replacen("EX-2026-001", "EX-2026-002", 1);
    assert!(matches!(
        deserialize_enf_auth_plan(&tampered),
        Err(ForensicEnfAuthError::ChecksumMismatch { .. })
    ));

    let bad_ver = raw.replacen("\"schema_version\": 1", "\"schema_version\": 9", 1);
    assert!(matches!(
        deserialize_enf_auth_plan(&bad_ver),
        Err(ForensicEnfAuthError::UnsupportedSchemaVersion {
            expected: 1,
            actual: 9
        })
    ));
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), std::io::Error> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("forensic_enf_auth_model");
    let slash_slash = format!("{}{}", '/', '/');
    let block_open = format!("{}{}", '/', '*');
    let block_close = format!("{}{}", '*', '/');
    let forbidden_tokens = [
        "unsafe",
        "extern ",
        "HashMap",
        "HashSet",
        "expect(",
        "panic!(",
        "todo!(",
        "unimplemented!(",
    ];
    let prod_only_forbidden = ["unwrap("];

    let mut checked_files = 0usize;
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let content = std::fs::read_to_string(&path)?;
        checked_files += 1;

        assert!(
            !content.contains(&slash_slash),
            "发现单行注释于 {}",
            file_name
        );
        assert!(
            !content.contains(&block_open),
            "发现块注释开头于 {}",
            file_name
        );
        assert!(
            !content.contains(&block_close),
            "发现块注释结尾于 {}",
            file_name
        );

        if file_name != "tests.rs" {
            for token in forbidden_tokens {
                assert!(
                    !content.contains(token),
                    "发现违禁词 {} 于 {}",
                    token,
                    file_name
                );
            }
            for token in prod_only_forbidden {
                assert!(
                    !content.contains(token),
                    "生产路径发现违禁调用 {} 于 {}",
                    token,
                    file_name
                );
            }
        }
    }

    assert!(checked_files >= 5);
    Ok(())
}

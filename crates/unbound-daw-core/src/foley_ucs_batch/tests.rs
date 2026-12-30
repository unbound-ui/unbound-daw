use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::foley_ucs_batch::{
    BatchNormalizeMode, ConsistencyVerdict, FoleyBatchError, FoleyBatchScheduleConfig,
    MAX_BATCH_EXPORT_VARIATIONS, MAX_UCS_FILENAME_BYTES, UCS_SPEC_VERSION, UcsNamingRequest,
    VariationAcousticMeasurement, build_foley_batch_schedule, builtin_ucs_catalog,
    evaluate_batch_loudness_consistency, export_ucs_manifest_csv, export_ucs_manifest_json,
    format_ucs_filename, lookup_ucs_category, search_ucs_catalog,
};

fn sample_request() -> UcsNamingRequest {
    UcsNamingRequest {
        cat_id: "WEAPGUN".to_string(),
        user_category: Some("AssaultRifle".to_string()),
        fx_name: "Heavy Rifle Shot".to_string(),
        creator_id: "UDW".to_string(),
        source_id: "FOLEY01".to_string(),
        user_data: Some("CloseMic".to_string()),
        description_zh: "重型步枪近场击发拟音".to_string(),
    }
}

fn sample_config(variation_count: u16) -> FoleyBatchScheduleConfig {
    FoleyBatchScheduleConfig {
        variation_count,
        sample_rate_hz: 48_000,
        bit_depth: 24,
        normalize_mode: BatchNormalizeMode::IntegratedLufsWithCeiling,
        target_lufs: -16.0,
        true_peak_ceiling_dbtp: -1.0,
        max_allowed_lufs_spread_lu: 1.5,
        tail_pad_ms: 250.0,
    }
}

#[test]
fn ucs_catalog_has_at_least_64_unique_uppercase_entries() {
    let catalog = builtin_ucs_catalog();
    assert!(catalog.len() >= 64);
    assert_eq!(UCS_SPEC_VERSION, "8.2");

    let mut seen = BTreeSet::new();
    for entry in catalog {
        assert!(!entry.cat_id.is_empty());
        assert!(
            entry
                .cat_id
                .chars()
                .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit())
        );
        assert!(seen.insert(entry.cat_id));
        assert!(!entry.category_en.is_empty());
        assert!(!entry.subcategory_en.is_empty());
        assert!(!entry.category_zh.is_empty());
        assert!(!entry.subcategory_zh.is_empty());
        assert!(!entry.synonyms_zh.is_empty());
    }
}

#[test]
fn ucs_lookup_supports_exact_and_case_insensitive_queries() {
    let exact = lookup_ucs_category("WEAPGUN");
    assert!(exact.is_some());
    assert_eq!(exact.map(|e| e.subcategory_zh), Some("枪械射击"));

    let lower = lookup_ucs_category("  weapgun  ");
    assert_eq!(lower, exact);

    assert!(lookup_ucs_category("").is_none());
    assert!(lookup_ucs_category("NONEXIST").is_none());
}

#[test]
fn ucs_search_matches_cat_id_english_chinese_and_synonyms() {
    let by_cat = search_ucs_catalog("DESTGLAS");
    assert_eq!(by_cat.len(), 1);
    assert_eq!(by_cat[0].cat_id, "DESTGLAS");

    let by_en = search_ucs_catalog("footsteps");
    assert!(by_en.len() >= 5);

    let by_zh = search_ucs_catalog("玻璃碎裂");
    assert!(by_zh.iter().any(|e| e.cat_id == "DESTGLAS"));

    let by_synonym = search_ucs_catalog("步枪");
    assert!(by_synonym.iter().any(|e| e.cat_id == "WEAPGUN"));

    let all = search_ucs_catalog("   ");
    assert_eq!(all.len(), builtin_ucs_catalog().len());

    let empty = search_ucs_catalog("不存在的分类关键词XYZ");
    assert!(empty.is_empty());
}

#[test]
fn format_ucs_filename_matches_spec_without_optional_fields() {
    let req = UcsNamingRequest {
        cat_id: "IMPTMETL".to_string(),
        user_category: None,
        fx_name: "Anvil Strike".to_string(),
        creator_id: "udw".to_string(),
        source_id: "lib09".to_string(),
        user_data: None,
        description_zh: "金属撞击".to_string(),
    };
    let name = format_ucs_filename(&req, 3);
    assert_eq!(
        name.as_deref(),
        Ok("IMPTMETL-Anvil Strike_UDW_LIB09_v03.wav")
    );
}

#[test]
fn format_ucs_filename_includes_user_category_and_user_data() {
    let req = sample_request();
    let name = format_ucs_filename(&req, 12);
    assert_eq!(
        name.as_deref(),
        Ok("WEAPGUN_AssaultRifle-Heavy Rifle Shot_UDW_FOLEY01_CloseMic_v12.wav")
    );
}

#[test]
fn format_ucs_filename_sanitizes_illegal_path_characters_and_delimiters() {
    let req = UcsNamingRequest {
        cat_id: "doorwood".to_string(),
        user_category: Some("Heavy/Oak\\Door".to_string()),
        fx_name: "../Slam:Hard*Loud?\"<>|_Test\t\n".to_string(),
        creator_id: "u-d_w!#1".to_string(),
        source_id: "src/02".to_string(),
        user_data: Some("Room_Mic..A".to_string()),
        description_zh: "木门重关".to_string(),
    };
    let name = format_ucs_filename(&req, 1);
    assert_eq!(
        name.as_deref(),
        Ok("DOORWOOD_Heavy Oak Door-Slam Hard Loud Test_UDW1_SRC02_Room Mic A_v01.wav")
    );
}

#[test]
fn format_ucs_filename_rejects_empty_and_unknown_cat_id() {
    let mut req = sample_request();
    req.cat_id = "   ".to_string();
    assert!(matches!(
        format_ucs_filename(&req, 1),
        Err(FoleyBatchError::InvalidField {
            field: "cat_id",
            ..
        })
    ));

    req.cat_id = "INVALID99".to_string();
    assert!(matches!(
        format_ucs_filename(&req, 1),
        Err(FoleyBatchError::UnknownUcsCatId { .. })
    ));

    req.cat_id = "WEAP/GUN".to_string();
    assert!(matches!(
        format_ucs_filename(&req, 1),
        Err(FoleyBatchError::UnknownUcsCatId { .. })
    ));
}

#[test]
fn format_ucs_filename_rejects_empty_required_fields_or_illegal_only_fields() {
    let mut req = sample_request();
    req.fx_name = concat!("/", "/", "/", ":::___").to_string();
    assert!(matches!(
        format_ucs_filename(&req, 1),
        Err(FoleyBatchError::InvalidField {
            field: "fx_name",
            ..
        })
    ));

    let mut req2 = sample_request();
    req2.creator_id = "中文无字母".to_string();
    assert!(matches!(
        format_ucs_filename(&req2, 1),
        Err(FoleyBatchError::InvalidField {
            field: "creator_id",
            ..
        })
    ));

    let mut req3 = sample_request();
    req3.source_id = "".to_string();
    assert!(matches!(
        format_ucs_filename(&req3, 1),
        Err(FoleyBatchError::InvalidField {
            field: "source_id",
            ..
        })
    ));
}

#[test]
fn format_ucs_filename_rejects_overlong_filenames() {
    let mut req = sample_request();
    req.fx_name = "A".repeat(MAX_UCS_FILENAME_BYTES);
    assert!(matches!(
        format_ucs_filename(&req, 1),
        Err(FoleyBatchError::FilenameTooLong {
            max: MAX_UCS_FILENAME_BYTES,
            ..
        })
    ));
}

#[test]
fn build_batch_schedule_supports_8_16_32_variations_with_zero_collisions() {
    let req = sample_request();
    for count in [8u16, 16u16, 32u16] {
        let cfg = sample_config(count);
        let jobs = build_foley_batch_schedule(&req, 0xCAFE_BABE_1234_5678, &cfg);
        assert!(jobs.is_ok());
        let jobs = match jobs {
            Ok(v) => v,
            Err(_) => return,
        };
        assert_eq!(jobs.len(), usize::from(count));

        let mut filenames = BTreeSet::new();
        let mut seeds = BTreeSet::new();
        for (idx, job) in jobs.iter().enumerate() {
            assert_eq!(job.variation_index, (idx + 1) as u16);
            assert_eq!(job.ucs_cat_id, "WEAPGUN");
            assert!(filenames.insert(job.output_filename.clone()));
            assert!(seeds.insert(job.derived_seed));
            assert!(job.bwf_description.contains("WEAPGUN"));
            assert!(job.ixml_keywords.contains("枪械射击"));
        }
    }
}

#[test]
fn build_batch_schedule_is_bit_deterministic_for_same_seed() {
    let req = sample_request();
    let cfg = sample_config(32);
    let run_a = build_foley_batch_schedule(&req, 42, &cfg);
    let run_b = build_foley_batch_schedule(&req, 42, &cfg);
    assert_eq!(run_a, run_b);

    let run_c = build_foley_batch_schedule(&req, 43, &cfg);
    assert_ne!(run_a, run_c);
}

#[test]
fn build_batch_schedule_rejects_invalid_configurations() {
    let req = sample_request();

    let mut cfg = sample_config(0);
    assert!(matches!(
        build_foley_batch_schedule(&req, 1, &cfg),
        Err(FoleyBatchError::InvalidConfig {
            field: "variation_count",
            ..
        })
    ));

    cfg = sample_config(MAX_BATCH_EXPORT_VARIATIONS + 1);
    assert!(matches!(
        build_foley_batch_schedule(&req, 1, &cfg),
        Err(FoleyBatchError::InvalidConfig {
            field: "variation_count",
            ..
        })
    ));

    cfg = sample_config(8);
    cfg.sample_rate_hz = 4000;
    assert!(matches!(
        build_foley_batch_schedule(&req, 1, &cfg),
        Err(FoleyBatchError::InvalidConfig {
            field: "sample_rate_hz",
            ..
        })
    ));

    cfg = sample_config(8);
    cfg.bit_depth = 8;
    assert!(matches!(
        build_foley_batch_schedule(&req, 1, &cfg),
        Err(FoleyBatchError::InvalidConfig {
            field: "bit_depth",
            ..
        })
    ));

    cfg = sample_config(8);
    cfg.target_lufs = f64::NAN;
    assert!(matches!(
        build_foley_batch_schedule(&req, 1, &cfg),
        Err(FoleyBatchError::InvalidConfig {
            field: "target_lufs",
            ..
        })
    ));

    cfg = sample_config(8);
    cfg.true_peak_ceiling_dbtp = f64::INFINITY;
    assert!(matches!(
        build_foley_batch_schedule(&req, 1, &cfg),
        Err(FoleyBatchError::InvalidConfig {
            field: "true_peak_ceiling_dbtp",
            ..
        })
    ));

    cfg = sample_config(8);
    cfg.max_allowed_lufs_spread_lu = -0.5;
    assert!(matches!(
        build_foley_batch_schedule(&req, 1, &cfg),
        Err(FoleyBatchError::InvalidConfig {
            field: "max_allowed_lufs_spread_lu",
            ..
        })
    ));

    cfg = sample_config(8);
    cfg.tail_pad_ms = -1.0;
    assert!(matches!(
        build_foley_batch_schedule(&req, 1, &cfg),
        Err(FoleyBatchError::InvalidConfig {
            field: "tail_pad_ms",
            ..
        })
    ));
}

#[test]
fn loudness_qc_integrated_lufs_without_clamping_passes_all() {
    let req = sample_request();
    let cfg = sample_config(8);
    let jobs = match build_foley_batch_schedule(&req, 777, &cfg) {
        Ok(v) => v,
        Err(err) => panic!("unexpected schedule error: {err}"),
    };
    let measurements: Vec<VariationAcousticMeasurement> = jobs
        .iter()
        .map(|job| VariationAcousticMeasurement {
            variation_index: job.variation_index,
            raw_sample_peak_dbfs: -8.0 - f64::from(job.variation_index) * 0.1,
            raw_true_peak_dbtp: -7.5 - f64::from(job.variation_index) * 0.1,
            raw_integrated_lufs: -20.0 + f64::from(job.variation_index) * 0.25,
            duration_ms: 820.0,
        })
        .collect();

    let report = match evaluate_batch_loudness_consistency(&jobs, &measurements, &cfg) {
        Ok(r) => r,
        Err(err) => panic!("unexpected qc error: {err}"),
    };

    assert_eq!(report.total_variations, 8);
    assert_eq!(report.passed_count, 8);
    assert_eq!(report.warned_count, 0);
    assert_eq!(report.failed_count, 0);
    assert_eq!(report.overall_verdict, ConsistencyVerdict::Pass);
    assert!(report.lufs_spread_lu <= 1e-9);
    assert!((report.mean_lufs - (-16.0)).abs() <= 1e-9);
    assert!(report.max_true_peak_dbtp <= cfg.true_peak_ceiling_dbtp + 1e-9);
    assert_eq!(report.manifest_sha256.len(), 64);
}

#[test]
fn loudness_qc_integrated_lufs_clamps_gain_to_protect_true_peak_ceiling() {
    let req = sample_request();
    let cfg = sample_config(8);
    let jobs = match build_foley_batch_schedule(&req, 9001, &cfg) {
        Ok(v) => v,
        Err(err) => panic!("unexpected schedule error: {err}"),
    };
    let measurements: Vec<VariationAcousticMeasurement> = jobs
        .iter()
        .map(|job| {
            if job.variation_index == 4 {
                VariationAcousticMeasurement {
                    variation_index: 4,
                    raw_sample_peak_dbfs: -2.0,
                    raw_true_peak_dbtp: -1.5,
                    raw_integrated_lufs: -21.0,
                    duration_ms: 650.0,
                }
            } else {
                VariationAcousticMeasurement {
                    variation_index: job.variation_index,
                    raw_sample_peak_dbfs: -9.0,
                    raw_true_peak_dbtp: -8.5,
                    raw_integrated_lufs: -18.0,
                    duration_ms: 650.0,
                }
            }
        })
        .collect();

    let report = match evaluate_batch_loudness_consistency(&jobs, &measurements, &cfg) {
        Ok(r) => r,
        Err(err) => panic!("unexpected qc error: {err}"),
    };

    for item in &report.items {
        assert!(item.final_true_peak_dbtp <= cfg.true_peak_ceiling_dbtp + 1e-9);
    }
    let clamped = &report.items[3];
    assert!(clamped.ceiling_clamped);
    assert!((clamped.applied_gain_db - 0.5).abs() <= 1e-9);
    assert!((clamped.final_true_peak_dbtp - (-1.0)).abs() <= 1e-9);
    assert!((clamped.final_integrated_lufs - (-20.5)).abs() <= 1e-9);
    assert_eq!(clamped.verdict, ConsistencyVerdict::Warn);
    assert!((report.lufs_spread_lu - 4.5).abs() <= 1e-9);
    assert_eq!(report.overall_verdict, ConsistencyVerdict::Fail);
}

#[test]
fn loudness_qc_clamped_within_spread_produces_warn_overall() {
    let req = sample_request();
    let cfg = sample_config(4);
    let jobs = match build_foley_batch_schedule(&req, 100, &cfg) {
        Ok(v) => v,
        Err(err) => panic!("unexpected schedule error: {err}"),
    };
    let measurements = vec![
        VariationAcousticMeasurement {
            variation_index: 1,
            raw_sample_peak_dbfs: -8.0,
            raw_true_peak_dbtp: -7.5,
            raw_integrated_lufs: -18.0,
            duration_ms: 500.0,
        },
        VariationAcousticMeasurement {
            variation_index: 2,
            raw_sample_peak_dbfs: -2.5,
            raw_true_peak_dbtp: -2.0,
            raw_integrated_lufs: -17.5,
            duration_ms: 500.0,
        },
        VariationAcousticMeasurement {
            variation_index: 3,
            raw_sample_peak_dbfs: -8.0,
            raw_true_peak_dbtp: -7.5,
            raw_integrated_lufs: -18.0,
            duration_ms: 500.0,
        },
        VariationAcousticMeasurement {
            variation_index: 4,
            raw_sample_peak_dbfs: -8.0,
            raw_true_peak_dbtp: -7.5,
            raw_integrated_lufs: -18.0,
            duration_ms: 500.0,
        },
    ];

    let report = match evaluate_batch_loudness_consistency(&jobs, &measurements, &cfg) {
        Ok(r) => r,
        Err(err) => panic!("unexpected qc error: {err}"),
    };

    assert_eq!(report.warned_count, 1);
    assert_eq!(report.failed_count, 0);
    assert!((report.lufs_spread_lu - 0.5).abs() <= 1e-9);
    assert_eq!(report.overall_verdict, ConsistencyVerdict::Warn);
}

#[test]
fn loudness_qc_true_peak_target_mode_normalizes_all_peaks_to_ceiling() {
    let req = sample_request();
    let mut cfg = sample_config(8);
    cfg.normalize_mode = BatchNormalizeMode::TruePeakTarget;
    cfg.true_peak_ceiling_dbtp = -1.5;
    cfg.max_allowed_lufs_spread_lu = 6.0;

    let jobs = match build_foley_batch_schedule(&req, 55, &cfg) {
        Ok(v) => v,
        Err(err) => panic!("unexpected schedule error: {err}"),
    };
    let measurements: Vec<VariationAcousticMeasurement> = jobs
        .iter()
        .map(|job| VariationAcousticMeasurement {
            variation_index: job.variation_index,
            raw_sample_peak_dbfs: -6.0,
            raw_true_peak_dbtp: -5.0 - f64::from(job.variation_index) * 0.2,
            raw_integrated_lufs: -19.0 - f64::from(job.variation_index) * 0.2,
            duration_ms: 400.0,
        })
        .collect();

    let report = match evaluate_batch_loudness_consistency(&jobs, &measurements, &cfg) {
        Ok(r) => r,
        Err(err) => panic!("unexpected qc error: {err}"),
    };

    for item in &report.items {
        assert!((item.final_true_peak_dbtp - (-1.5)).abs() <= 1e-9);
        assert!(!item.ceiling_clamped);
    }
    assert_eq!(report.overall_verdict, ConsistencyVerdict::Pass);
}

#[test]
fn loudness_qc_none_mode_fails_when_raw_peak_exceeds_ceiling() {
    let req = sample_request();
    let mut cfg = sample_config(2);
    cfg.normalize_mode = BatchNormalizeMode::None;
    cfg.true_peak_ceiling_dbtp = -1.0;

    let jobs = match build_foley_batch_schedule(&req, 11, &cfg) {
        Ok(v) => v,
        Err(err) => panic!("unexpected schedule error: {err}"),
    };
    let measurements = vec![
        VariationAcousticMeasurement {
            variation_index: 1,
            raw_sample_peak_dbfs: -2.0,
            raw_true_peak_dbtp: -1.5,
            raw_integrated_lufs: -16.0,
            duration_ms: 300.0,
        },
        VariationAcousticMeasurement {
            variation_index: 2,
            raw_sample_peak_dbfs: -0.2,
            raw_true_peak_dbtp: 0.3,
            raw_integrated_lufs: -15.8,
            duration_ms: 300.0,
        },
    ];

    let report = match evaluate_batch_loudness_consistency(&jobs, &measurements, &cfg) {
        Ok(r) => r,
        Err(err) => panic!("unexpected qc error: {err}"),
    };

    assert_eq!(report.failed_count, 1);
    assert_eq!(report.items[1].verdict, ConsistencyVerdict::Fail);
    assert_eq!(report.overall_verdict, ConsistencyVerdict::Fail);
}

#[test]
fn loudness_qc_rejects_mismatched_duplicate_or_non_finite_measurements() {
    let req = sample_request();
    let cfg = sample_config(2);
    let jobs = match build_foley_batch_schedule(&req, 12, &cfg) {
        Ok(v) => v,
        Err(err) => panic!("unexpected schedule error: {err}"),
    };

    assert!(matches!(
        evaluate_batch_loudness_consistency(&[], &[], &cfg),
        Err(FoleyBatchError::MeasurementMismatch { .. })
    ));

    let one = vec![VariationAcousticMeasurement {
        variation_index: 1,
        raw_sample_peak_dbfs: -6.0,
        raw_true_peak_dbtp: -5.5,
        raw_integrated_lufs: -18.0,
        duration_ms: 250.0,
    }];
    assert!(matches!(
        evaluate_batch_loudness_consistency(&jobs, &one, &cfg),
        Err(FoleyBatchError::MeasurementMismatch { .. })
    ));

    let dup = vec![one[0], one[0]];
    assert!(matches!(
        evaluate_batch_loudness_consistency(&jobs, &dup, &cfg),
        Err(FoleyBatchError::MeasurementMismatch { .. })
    ));

    let nan_m = vec![
        one[0],
        VariationAcousticMeasurement {
            variation_index: 2,
            raw_sample_peak_dbfs: f64::NAN,
            raw_true_peak_dbtp: -5.5,
            raw_integrated_lufs: -18.0,
            duration_ms: 250.0,
        },
    ];
    assert!(matches!(
        evaluate_batch_loudness_consistency(&jobs, &nan_m, &cfg),
        Err(FoleyBatchError::InvalidMeasurement {
            variation_index: 2,
            ..
        })
    ));

    let zero_dur = vec![
        one[0],
        VariationAcousticMeasurement {
            variation_index: 2,
            raw_sample_peak_dbfs: -6.0,
            raw_true_peak_dbtp: -5.5,
            raw_integrated_lufs: -18.0,
            duration_ms: 0.0,
        },
    ];
    assert!(matches!(
        evaluate_batch_loudness_consistency(&jobs, &zero_dur, &cfg),
        Err(FoleyBatchError::InvalidMeasurement {
            variation_index: 2,
            ..
        })
    ));
}

#[test]
fn manifest_sha256_is_deterministic_and_sensitive_to_changes() {
    let req = sample_request();
    let cfg = sample_config(4);
    let jobs = match build_foley_batch_schedule(&req, 31415, &cfg) {
        Ok(v) => v,
        Err(err) => panic!("unexpected schedule error: {err}"),
    };
    let measurements: Vec<VariationAcousticMeasurement> = jobs
        .iter()
        .map(|job| VariationAcousticMeasurement {
            variation_index: job.variation_index,
            raw_sample_peak_dbfs: -8.0,
            raw_true_peak_dbtp: -7.0,
            raw_integrated_lufs: -19.0,
            duration_ms: 500.0,
        })
        .collect();

    let r1 = match evaluate_batch_loudness_consistency(&jobs, &measurements, &cfg) {
        Ok(r) => r,
        Err(err) => panic!("unexpected qc error: {err}"),
    };
    let r2 = match evaluate_batch_loudness_consistency(&jobs, &measurements, &cfg) {
        Ok(r) => r,
        Err(err) => panic!("unexpected qc error: {err}"),
    };
    assert_eq!(r1.manifest_sha256, r2.manifest_sha256);

    let mut modified = measurements.clone();
    modified[0].raw_integrated_lufs = -18.5;
    let r3 = match evaluate_batch_loudness_consistency(&jobs, &modified, &cfg) {
        Ok(r) => r,
        Err(err) => panic!("unexpected qc error: {err}"),
    };
    assert_ne!(r1.manifest_sha256, r3.manifest_sha256);
}

#[test]
fn export_csv_applies_rfc4180_escaping_and_is_deterministic() {
    let mut req = sample_request();
    req.description_zh = "金属\"重击\", 带换行\n尾音".to_string();
    let cfg = sample_config(2);
    let jobs = match build_foley_batch_schedule(&req, 99, &cfg) {
        Ok(v) => v,
        Err(err) => panic!("unexpected schedule error: {err}"),
    };
    let measurements: Vec<VariationAcousticMeasurement> = jobs
        .iter()
        .map(|job| VariationAcousticMeasurement {
            variation_index: job.variation_index,
            raw_sample_peak_dbfs: -7.0,
            raw_true_peak_dbtp: -6.5,
            raw_integrated_lufs: -18.0,
            duration_ms: 420.0,
        })
        .collect();
    let report = match evaluate_batch_loudness_consistency(&jobs, &measurements, &cfg) {
        Ok(r) => r,
        Err(err) => panic!("unexpected qc error: {err}"),
    };

    let csv_a = export_ucs_manifest_csv(&jobs, &report);
    let csv_b = export_ucs_manifest_csv(&jobs, &report);
    assert_eq!(csv_a, csv_b);
    assert!(csv_a.starts_with("variation_index,output_filename,ucs_cat_id,"));
    assert!(csv_a.contains("\"\"重击\"\""));
    assert!(csv_a.contains("WEAPGUN_AssaultRifle-Heavy Rifle Shot_UDW_FOLEY01_CloseMic_v01.wav"));
    assert!(csv_a.contains("Pass"));
}

#[test]
fn export_json_is_valid_and_byte_deterministic() {
    let req = sample_request();
    let cfg = sample_config(8);
    let jobs = match build_foley_batch_schedule(&req, 2026, &cfg) {
        Ok(v) => v,
        Err(err) => panic!("unexpected schedule error: {err}"),
    };
    let measurements: Vec<VariationAcousticMeasurement> = jobs
        .iter()
        .map(|job| VariationAcousticMeasurement {
            variation_index: job.variation_index,
            raw_sample_peak_dbfs: -8.0,
            raw_true_peak_dbtp: -7.2,
            raw_integrated_lufs: -17.5,
            duration_ms: 600.0,
        })
        .collect();
    let report = match evaluate_batch_loudness_consistency(&jobs, &measurements, &cfg) {
        Ok(r) => r,
        Err(err) => panic!("unexpected qc error: {err}"),
    };

    let json_a = match export_ucs_manifest_json(&jobs, &report) {
        Ok(s) => s,
        Err(err) => panic!("unexpected json error: {err}"),
    };
    let json_b = match export_ucs_manifest_json(&jobs, &report) {
        Ok(s) => s,
        Err(err) => panic!("unexpected json error: {err}"),
    };
    assert_eq!(json_a, json_b);

    let parsed: serde_json::Value = match serde_json::from_str(&json_a) {
        Ok(v) => v,
        Err(err) => panic!("invalid json: {err}"),
    };
    assert_eq!(parsed["ucs_spec_version"], "8.2");
    assert_eq!(parsed["manifest_sha256"], report.manifest_sha256);
    assert_eq!(parsed["total_variations"], 8);
    assert_eq!(parsed["entries"].as_array().map(Vec::len), Some(8));
}

#[test]
fn end_to_end_32_variation_pipeline_succeeds() {
    let matches = search_ucs_catalog("碎石路");
    assert!(!matches.is_empty());
    let entry = matches[0];
    let req = UcsNamingRequest {
        cat_id: entry.cat_id.to_string(),
        user_category: Some("BootRun".to_string()),
        fx_name: "Gravel Sprint Step".to_string(),
        creator_id: "UDW".to_string(),
        source_id: "GAME26".to_string(),
        user_data: None,
        description_zh: "碎石路面奔跑脚步声".to_string(),
    };
    let cfg = sample_config(32);
    let jobs = match build_foley_batch_schedule(&req, 0x1234_5678_9ABC_DEF0, &cfg) {
        Ok(v) => v,
        Err(err) => panic!("unexpected schedule error: {err}"),
    };
    assert_eq!(jobs.len(), 32);

    let measurements: Vec<VariationAcousticMeasurement> = jobs
        .iter()
        .map(|job| VariationAcousticMeasurement {
            variation_index: job.variation_index,
            raw_sample_peak_dbfs: -9.5 + (f64::from(job.variation_index % 5) * 0.3),
            raw_true_peak_dbtp: -8.8 + (f64::from(job.variation_index % 5) * 0.3),
            raw_integrated_lufs: -21.0 + (f64::from(job.variation_index % 7) * 0.4),
            duration_ms: 350.0 + f64::from(job.variation_index) * 5.0,
        })
        .collect();

    let report = match evaluate_batch_loudness_consistency(&jobs, &measurements, &cfg) {
        Ok(r) => r,
        Err(err) => panic!("unexpected qc error: {err}"),
    };
    assert_eq!(report.total_variations, 32);
    assert_eq!(report.overall_verdict, ConsistencyVerdict::Pass);
    assert!(report.max_true_peak_dbtp <= cfg.true_peak_ceiling_dbtp + 1e-9);

    let csv = export_ucs_manifest_csv(&jobs, &report);
    assert_eq!(csv.lines().count(), 33);

    let json = export_ucs_manifest_json(&jobs, &report);
    assert!(json.is_ok());
}

#[test]
fn ucs_batch_source_files_obey_purity_and_zero_comment_gates() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("foley_ucs_batch");
    let prod_files = [
        "mod.rs",
        "error.rs",
        "ucs_catalog.rs",
        "naming.rs",
        "scheduler.rs",
        "loudness_qc.rs",
        "manifest_export.rs",
    ];
    let all_files = [
        "mod.rs",
        "error.rs",
        "ucs_catalog.rs",
        "naming.rs",
        "scheduler.rs",
        "loudness_qc.rs",
        "manifest_export.rs",
        "tests.rs",
    ];

    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_u = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let call_p = concat!("pa", "nic!(");

    for file in all_files {
        let content = match fs::read_to_string(dir.join(file)) {
            Ok(c) => c,
            Err(err) => panic!("failed reading {file}: {err}"),
        };
        for (line_idx, line) in content.lines().enumerate() {
            let trimmed = line.trim();
            assert!(
                !trimmed.starts_with(line_comment),
                "{file}:{} contains line comment",
                line_idx + 1
            );
            assert!(
                !line.contains(block_comment),
                "{file}:{} contains block comment",
                line_idx + 1
            );
            assert!(
                !line.contains(kw_u),
                "{file}:{} contains forbidden keyword",
                line_idx + 1
            );
            assert!(
                !line.contains(kw_e),
                "{file}:{} contains forbidden keyword",
                line_idx + 1
            );
            assert!(
                !line.contains(kw_hm),
                "{file}:{} contains forbidden collection",
                line_idx + 1
            );
            assert!(
                !line.contains(kw_hs),
                "{file}:{} contains forbidden collection",
                line_idx + 1
            );
        }
    }

    for file in prod_files {
        let content = match fs::read_to_string(dir.join(file)) {
            Ok(c) => c,
            Err(err) => panic!("failed reading {file}: {err}"),
        };
        assert!(
            !content.contains(line_comment),
            "{file} contains slash-slash"
        );
        assert!(
            !content.contains(call_u),
            "{file} contains forbidden call in production code"
        );
        assert!(
            !content.contains(call_ex),
            "{file} contains forbidden call in production code"
        );
        assert!(
            !content.contains(call_p),
            "{file} contains forbidden macro in production code"
        );
    }
}

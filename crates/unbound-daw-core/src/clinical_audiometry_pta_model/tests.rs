use super::{
    AUDIOMETRY_PTA_EXTRA_KEY, AUDIOMETRY_PTA_SCHEMA_VERSION, AudiometryPtaError,
    ClinicalAudiometryPtaModel, ConductionPath, EarAudiogram, EarSide, HearingLossType,
    MAX_HEARING_LEVEL_DB_HL, MIN_HEARING_LEVEL_DB_HL, PTA4_FREQS_HZ, RetsplOffsetEntry,
    STANDARD_TEST_FREQS_HZ, ThresholdPoint, TransducerKind, compute_ear_pta_summary,
    convert_db_hl_to_db_spl, fnv1a_64,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn make_ear_with_uniform(side: EarSide, air_db_hl: f64, bone_db_hl: f64) -> EarAudiogram {
    let mut air_thresholds = BTreeMap::new();
    let mut bone_thresholds = BTreeMap::new();
    for freq in PTA4_FREQS_HZ {
        air_thresholds.insert(
            freq,
            ThresholdPoint {
                freq_hz: freq,
                path: ConductionPath::AirUnmasked,
                threshold_db_hl: air_db_hl,
                masking_db_hl: None,
                no_response: false,
            },
        );
        bone_thresholds.insert(
            freq,
            ThresholdPoint {
                freq_hz: freq,
                path: ConductionPath::BoneUnmasked,
                threshold_db_hl: bone_db_hl,
                masking_db_hl: None,
                no_response: false,
            },
        );
    }
    EarAudiogram {
        side,
        air_thresholds,
        bone_thresholds,
    }
}

fn make_valid_model() -> ClinicalAudiometryPtaModel {
    let mut retspl_table = BTreeMap::new();
    retspl_table.insert(
        500,
        RetsplOffsetEntry {
            transducer: TransducerKind::SupraAuralTdh39,
            freq_hz: 500,
            retspl_db_spl: 11.5,
        },
    );
    retspl_table.insert(
        1000,
        RetsplOffsetEntry {
            transducer: TransducerKind::SupraAuralTdh39,
            freq_hz: 1000,
            retspl_db_spl: 7.0,
        },
    );
    retspl_table.insert(
        2000,
        RetsplOffsetEntry {
            transducer: TransducerKind::SupraAuralTdh39,
            freq_hz: 2000,
            retspl_db_spl: 9.0,
        },
    );
    retspl_table.insert(
        4000,
        RetsplOffsetEntry {
            transducer: TransducerKind::SupraAuralTdh39,
            freq_hz: 4000,
            retspl_db_spl: 9.5,
        },
    );
    ClinicalAudiometryPtaModel {
        schema_version: AUDIOMETRY_PTA_SCHEMA_VERSION,
        subject_case_code: String::from("AUD-2026-0001"),
        calibration_cert_code: String::from("CAL-ISO8253-2026-09"),
        left_ear: make_ear_with_uniform(EarSide::Left, 15.0, 10.0),
        right_ear: make_ear_with_uniform(EarSide::Right, 40.0, 35.0),
        retspl_table,
        checksum_fnv1a_64: 0,
    }
}

#[test]
fn pta4_mean_and_abg_classification() -> Result<(), AudiometryPtaError> {
    let normal_ear = make_ear_with_uniform(EarSide::Left, 20.0, 10.0);
    let normal = compute_ear_pta_summary(&normal_ear, 10.0, 40.0)?;
    assert_eq!(normal.side, EarSide::Left);
    assert!((normal.pta4_air_db_hl - 20.0).abs() <= 1.0e-9);
    assert!((normal.pta4_bone_db_hl - 10.0).abs() <= 1.0e-9);
    assert!((normal.mean_air_bone_gap_db - 10.0).abs() <= 1.0e-9);
    assert_eq!(normal.loss_type, HearingLossType::Normal);

    let sensorineural_ear = make_ear_with_uniform(EarSide::Right, 45.0, 35.0);
    let sensorineural = compute_ear_pta_summary(&sensorineural_ear, 30.0, 40.0)?;
    assert!((sensorineural.pta4_air_db_hl - 45.0).abs() <= 1.0e-9);
    assert!((sensorineural.pta4_bone_db_hl - 35.0).abs() <= 1.0e-9);
    assert!((sensorineural.mean_air_bone_gap_db - 10.0).abs() <= 1.0e-9);
    assert_eq!(sensorineural.loss_type, HearingLossType::Sensorineural);

    let conductive_ear = make_ear_with_uniform(EarSide::Left, 35.0, 20.0);
    let conductive = compute_ear_pta_summary(&conductive_ear, 20.0, 40.0)?;
    assert!((conductive.pta4_air_db_hl - 35.0).abs() <= 1.0e-9);
    assert!((conductive.pta4_bone_db_hl - 20.0).abs() <= 1.0e-9);
    assert!((conductive.mean_air_bone_gap_db - 15.0).abs() <= 1.0e-9);
    assert_eq!(conductive.loss_type, HearingLossType::Conductive);

    let mixed_ear = make_ear_with_uniform(EarSide::Right, 55.0, 25.0);
    let mixed = compute_ear_pta_summary(&mixed_ear, 15.0, 40.0)?;
    assert!((mixed.pta4_air_db_hl - 55.0).abs() <= 1.0e-9);
    assert!((mixed.pta4_bone_db_hl - 25.0).abs() <= 1.0e-9);
    assert!((mixed.mean_air_bone_gap_db - 30.0).abs() <= 1.0e-9);
    assert_eq!(mixed.loss_type, HearingLossType::Mixed);

    let mut variable_ear = make_ear_with_uniform(EarSide::Left, 0.0, 0.0);
    let air_vals = [(500, 10.0), (1000, 20.0), (2000, 30.0), (4000, 40.0)];
    let bone_vals = [(500, 5.0), (1000, 10.0), (2000, 15.0), (4000, 20.0)];
    for (freq, val) in air_vals {
        variable_ear.air_thresholds.insert(
            freq,
            ThresholdPoint {
                freq_hz: freq,
                path: ConductionPath::AirMasked,
                threshold_db_hl: val,
                masking_db_hl: Some(40.0),
                no_response: false,
            },
        );
    }
    for (freq, val) in bone_vals {
        variable_ear.bone_thresholds.insert(
            freq,
            ThresholdPoint {
                freq_hz: freq,
                path: ConductionPath::BoneMasked,
                threshold_db_hl: val,
                masking_db_hl: Some(45.0),
                no_response: false,
            },
        );
    }
    let variable = compute_ear_pta_summary(&variable_ear, 10.0, 40.0)?;
    assert!((variable.pta4_air_db_hl - 25.0).abs() <= 1.0e-9);
    assert!((variable.pta4_bone_db_hl - 12.5).abs() <= 1.0e-9);
    assert!((variable.mean_air_bone_gap_db - 12.5).abs() <= 1.0e-9);
    assert_eq!(variable.loss_type, HearingLossType::Sensorineural);

    let mut missing_ear = make_ear_with_uniform(EarSide::Left, 10.0, 5.0);
    missing_ear.bone_thresholds.remove(&4000);
    assert_eq!(
        compute_ear_pta_summary(&missing_ear, 10.0, 40.0),
        Err(AudiometryPtaError::MissingPta4Frequencies)
    );
    Ok(())
}

#[test]
fn masking_recommendation_threshold() -> Result<(), AudiometryPtaError> {
    let ear = make_ear_with_uniform(EarSide::Left, 50.0, 30.0);
    let below = compute_ear_pta_summary(&ear, 10.5, 40.0)?;
    assert!(!below.masking_recommended);

    let exact = compute_ear_pta_summary(&ear, 10.0, 40.0)?;
    assert!(exact.masking_recommended);

    let above = compute_ear_pta_summary(&ear, 5.0, 40.0)?;
    assert!(above.masking_recommended);

    let insert_exact = compute_ear_pta_summary(&ear, -5.0, 55.0)?;
    assert!(insert_exact.masking_recommended);

    let insert_below = compute_ear_pta_summary(&ear, -4.0, 55.0)?;
    assert!(!insert_below.masking_recommended);
    Ok(())
}

#[test]
fn retspl_hl_to_spl_exactness() -> Result<(), AudiometryPtaError> {
    let spl_min = convert_db_hl_to_db_spl(MIN_HEARING_LEVEL_DB_HL, 7.0)?;
    assert!((spl_min - (-3.0)).abs() <= 1.0e-9);

    let spl_zero = convert_db_hl_to_db_spl(0.0, 11.5)?;
    assert!((spl_zero - 11.5).abs() <= 1.0e-9);

    let spl_max = convert_db_hl_to_db_spl(MAX_HEARING_LEVEL_DB_HL, 9.5)?;
    assert!((spl_max - 129.5).abs() <= 1.0e-9);

    assert_eq!(
        convert_db_hl_to_db_spl(-10.5, 7.0),
        Err(AudiometryPtaError::ThresholdOutOfRange)
    );
    assert_eq!(
        convert_db_hl_to_db_spl(120.5, 7.0),
        Err(AudiometryPtaError::ThresholdOutOfRange)
    );
    assert_eq!(
        convert_db_hl_to_db_spl(f64::NAN, 7.0),
        Err(AudiometryPtaError::ThresholdOutOfRange)
    );
    assert_eq!(
        convert_db_hl_to_db_spl(20.0, f64::INFINITY),
        Err(AudiometryPtaError::ThresholdOutOfRange)
    );
    Ok(())
}

#[test]
fn invalid_freq_and_range_errors() -> Result<(), AudiometryPtaError> {
    assert_eq!(
        STANDARD_TEST_FREQS_HZ,
        [125, 250, 500, 1000, 2000, 4000, 6000, 8000]
    );

    let mut empty_case = make_valid_model();
    empty_case.subject_case_code = String::from("   ");
    assert_eq!(
        empty_case.validate(),
        Err(AudiometryPtaError::EmptySubjectCaseCode)
    );

    let mut empty_cert = make_valid_model();
    empty_cert.calibration_cert_code = String::from("");
    assert_eq!(
        empty_cert.validate(),
        Err(AudiometryPtaError::EmptyCalibrationCertCode)
    );

    let mut bad_freq = make_valid_model();
    bad_freq.left_ear.air_thresholds.insert(
        3000,
        ThresholdPoint {
            freq_hz: 3000,
            path: ConductionPath::AirUnmasked,
            threshold_db_hl: 20.0,
            masking_db_hl: None,
            no_response: false,
        },
    );
    assert_eq!(
        bad_freq.validate(),
        Err(AudiometryPtaError::UnsupportedTestFrequency)
    );

    let mut out_of_range = make_valid_model();
    out_of_range.right_ear.bone_thresholds.insert(
        1000,
        ThresholdPoint {
            freq_hz: 1000,
            path: ConductionPath::BoneUnmasked,
            threshold_db_hl: 125.0,
            masking_db_hl: None,
            no_response: true,
        },
    );
    assert_eq!(
        out_of_range.validate(),
        Err(AudiometryPtaError::ThresholdOutOfRange)
    );

    let mut nan_threshold = make_valid_model();
    nan_threshold.left_ear.air_thresholds.insert(
        500,
        ThresholdPoint {
            freq_hz: 500,
            path: ConductionPath::AirUnmasked,
            threshold_db_hl: f64::NAN,
            masking_db_hl: None,
            no_response: false,
        },
    );
    assert_eq!(
        nan_threshold.validate(),
        Err(AudiometryPtaError::ThresholdOutOfRange)
    );
    Ok(())
}

#[test]
fn fnv1a_64_extra_fields_roundtrip_and_tamper() -> Result<(), AudiometryPtaError> {
    assert_eq!(AUDIOMETRY_PTA_EXTRA_KEY, "clinical_audiometry_pta_model_v1");
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);

    let mut model = make_valid_model();
    let digest = model.recompute_checksum()?;
    assert_ne!(digest, 0);
    model.verify_checksum()?;

    let payload = model.to_extra_field_json()?;
    let decoded = ClinicalAudiometryPtaModel::from_extra_field_json(&payload)?;
    assert_eq!(decoded, model);

    let tampered = payload.replace("AUD-2026-0001", "AUD-2026-0002");
    assert!(matches!(
        ClinicalAudiometryPtaModel::from_extra_field_json(&tampered),
        Err(AudiometryPtaError::ChecksumMismatch { .. })
    ));

    let err_text = AudiometryPtaError::EmptySubjectCaseCode.to_string();
    assert_eq!(err_text, "受检档案编号不能为空");
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("clinical_audiometry_pta_model");
    let entries = fs::read_dir(&dir).map_err(|err| err.to_string())?;

    let double_slash = ["/", "/"].concat();
    let block_open = ["/", "*"].concat();
    let block_close = ["*", "/"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_tm = ["trans", "mute"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let kw_uw = ["un", "wrap("].concat();
    let kw_ex = ["ex", "pect("].concat();
    let kw_p = ["pa", "nic!"].concat();
    let kw_td = ["to", "do!"].concat();
    let kw_ui = ["unimple", "mented!"].concat();
    let kw_rg = ["Draw2dColor", "::Rgba"].concat();
    let kw_g = ["g", "en"].concat();

    let forbidden_substrings = [
        double_slash,
        block_open,
        block_close,
        kw_u,
        kw_e,
        kw_tm,
        kw_hm,
        kw_hs,
        kw_uw,
        kw_ex,
        kw_p,
        kw_td,
        kw_ui,
        kw_rg,
    ];

    let mut checked = 0usize;
    for entry_res in entries {
        let entry = entry_res.map_err(|err| err.to_string())?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content = fs::read_to_string(&path).map_err(|err| err.to_string())?;
        for token in &forbidden_substrings {
            if content.contains(token.as_str()) {
                return Err(format!("文件 {} 命中禁用标记 {}", path.display(), token));
            }
        }
        for word in content.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
            if word == kw_g.as_str() {
                return Err(format!("文件 {} 使用了保留字 {}", path.display(), kw_g));
            }
        }
        checked += 1;
    }
    assert_eq!(checked, 5);
    Ok(())
}

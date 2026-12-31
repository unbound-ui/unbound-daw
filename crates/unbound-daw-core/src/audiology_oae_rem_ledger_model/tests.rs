use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::{
    AUDIOLOGY_OAE_REM_EXTRA_KEY, AUDIOLOGY_OAE_REM_SCHEMA_VERSION, AudiologyLedgerError,
    AudiologyOaeRemLedgerModel, MAX_OAE_POINTS, MAX_REM_ENTRIES, OaeFrequencyPoint, OaeModality,
    RealEarFittingPoint, RemPrescriptionFormula, SpeechAudiometryRecord, VerificationVerdict,
    Who2021LossGrade, classify_who_2021_grade, evaluate_oae_point, evaluate_rem_deviation,
    export_audiology_ledger_csv, fnv1a_64,
};

fn build_sample_model() -> Result<AudiologyOaeRemLedgerModel, AudiologyLedgerError> {
    let mut oae_points = BTreeMap::new();
    oae_points.insert(
        1000,
        OaeFrequencyPoint {
            freq_hz: 1000,
            modality: OaeModality::Dpoae2f1MinusF2,
            response_db_spl: 2.5,
            noise_floor_db_spl: -8.0,
            reproducibility: 0.92,
        },
    );
    oae_points.insert(
        2000,
        OaeFrequencyPoint {
            freq_hz: 2000,
            modality: OaeModality::TeoaeClickEvoked,
            response_db_spl: 4.0,
            noise_floor_db_spl: -4.0,
            reproducibility: 0.81,
        },
    );

    let mut rem_points = BTreeMap::new();
    rem_points.insert(
        500,
        RealEarFittingPoint {
            freq_hz: 500,
            reug_db: 2.0,
            reog_db: -3.0,
            rear_measured_db_spl: 68.0,
            rear_target_db_spl: 66.0,
            max_tolerance_db: 3.0,
        },
    );
    rem_points.insert(
        2000,
        RealEarFittingPoint {
            freq_hz: 2000,
            reug_db: 12.5,
            reog_db: -4.0,
            rear_measured_db_spl: 79.0,
            rear_target_db_spl: 74.0,
            max_tolerance_db: 3.0,
        },
    );

    let mut model = AudiologyOaeRemLedgerModel {
        schema_version: AUDIOLOGY_OAE_REM_SCHEMA_VERSION,
        clinic_session_code: String::from("AUD-2026-0001"),
        formula: RemPrescriptionFormula::NalNl2,
        better_ear_pta4_db_hl: 37.5,
        speech_record: SpeechAudiometryRecord {
            srt_db_hl: 35.0,
            wrs_percent: 88.0,
            presentation_level_db_hl: 75.0,
        },
        oae_points,
        rem_points,
        reviewer_note_zh: String::from("复核通过，两千赫兹频点需微调增益"),
        checksum_fnv1a_64: 0,
    };
    let _ = model.recompute_checksum()?;
    Ok(model)
}

#[test]
fn who_2021_grade_boundaries() -> Result<(), AudiologyLedgerError> {
    assert_eq!(classify_who_2021_grade(-10.0)?, Who2021LossGrade::Normal);
    assert_eq!(classify_who_2021_grade(19.99)?, Who2021LossGrade::Normal);
    assert_eq!(classify_who_2021_grade(20.0)?, Who2021LossGrade::Mild);
    assert_eq!(classify_who_2021_grade(34.99)?, Who2021LossGrade::Mild);
    assert_eq!(classify_who_2021_grade(35.0)?, Who2021LossGrade::Moderate);
    assert_eq!(classify_who_2021_grade(49.99)?, Who2021LossGrade::Moderate);
    assert_eq!(
        classify_who_2021_grade(50.0)?,
        Who2021LossGrade::ModeratelySevere
    );
    assert_eq!(
        classify_who_2021_grade(64.99)?,
        Who2021LossGrade::ModeratelySevere
    );
    assert_eq!(classify_who_2021_grade(65.0)?, Who2021LossGrade::Severe);
    assert_eq!(classify_who_2021_grade(79.99)?, Who2021LossGrade::Severe);
    assert_eq!(classify_who_2021_grade(80.0)?, Who2021LossGrade::Profound);
    assert_eq!(classify_who_2021_grade(94.99)?, Who2021LossGrade::Profound);
    assert_eq!(classify_who_2021_grade(95.0)?, Who2021LossGrade::Complete);
    assert_eq!(classify_who_2021_grade(120.0)?, Who2021LossGrade::Complete);

    assert_eq!(
        classify_who_2021_grade(-10.1),
        Err(AudiologyLedgerError::InvalidClinicalMetric)
    );
    assert_eq!(
        classify_who_2021_grade(f64::NAN),
        Err(AudiologyLedgerError::InvalidClinicalMetric)
    );
    assert_eq!(
        classify_who_2021_grade(f64::INFINITY),
        Err(AudiologyLedgerError::InvalidClinicalMetric)
    );
    Ok(())
}

#[test]
fn dpoae_teoae_snr_verdict() -> Result<(), AudiologyLedgerError> {
    let dp_pass = OaeFrequencyPoint {
        freq_hz: 2000,
        modality: OaeModality::Dpoae2f1MinusF2,
        response_db_spl: 0.0,
        noise_floor_db_spl: -6.0,
        reproducibility: 0.5,
    };
    let (snr, verdict) = evaluate_oae_point(&dp_pass)?;
    assert!((snr - 6.0).abs() <= 1e-9);
    assert_eq!(verdict, VerificationVerdict::Pass);

    let dp_border = OaeFrequencyPoint {
        freq_hz: 3000,
        modality: OaeModality::Dpoae2f1MinusF2,
        response_db_spl: -2.0,
        noise_floor_db_spl: -5.0,
        reproducibility: 0.2,
    };
    let (snr, verdict) = evaluate_oae_point(&dp_border)?;
    assert!((snr - 3.0).abs() <= 1e-9);
    assert_eq!(verdict, VerificationVerdict::BorderlineReview);

    let dp_refer = OaeFrequencyPoint {
        freq_hz: 4000,
        modality: OaeModality::Dpoae2f1MinusF2,
        response_db_spl: -3.5,
        noise_floor_db_spl: -6.0,
        reproducibility: 0.9,
    };
    let (_, verdict) = evaluate_oae_point(&dp_refer)?;
    assert_eq!(verdict, VerificationVerdict::ReferRetest);

    let te_pass = OaeFrequencyPoint {
        freq_hz: 1000,
        modality: OaeModality::TeoaeClickEvoked,
        response_db_spl: 2.0,
        noise_floor_db_spl: -4.0,
        reproducibility: 0.7,
    };
    let (_, verdict) = evaluate_oae_point(&te_pass)?;
    assert_eq!(verdict, VerificationVerdict::Pass);

    let te_low_repro = OaeFrequencyPoint {
        freq_hz: 1000,
        modality: OaeModality::TeoaeClickEvoked,
        response_db_spl: 5.0,
        noise_floor_db_spl: -5.0,
        reproducibility: 0.69,
    };
    let (_, verdict) = evaluate_oae_point(&te_low_repro)?;
    assert_eq!(verdict, VerificationVerdict::BorderlineReview);

    let te_invalid = OaeFrequencyPoint {
        freq_hz: 1000,
        modality: OaeModality::TeoaeClickEvoked,
        response_db_spl: f64::NAN,
        noise_floor_db_spl: -5.0,
        reproducibility: 0.8,
    };
    assert_eq!(
        evaluate_oae_point(&te_invalid),
        Err(AudiologyLedgerError::InvalidClinicalMetric)
    );
    Ok(())
}

#[test]
fn rem_reig_target_deviation() -> Result<(), AudiologyLedgerError> {
    let ok_point = RealEarFittingPoint {
        freq_hz: 1000,
        reug_db: 5.0,
        reog_db: -2.0,
        rear_measured_db_spl: 72.5,
        rear_target_db_spl: 70.0,
        max_tolerance_db: 2.5,
    };
    let (reig, err, within) = evaluate_rem_deviation(&ok_point)?;
    assert!((reig - 67.5).abs() <= 1e-9);
    assert!((err - 2.5).abs() <= 1e-9);
    assert!(within);

    let fail_point = RealEarFittingPoint {
        freq_hz: 4000,
        reug_db: 10.0,
        reog_db: -3.0,
        rear_measured_db_spl: 65.0,
        rear_target_db_spl: 70.0,
        max_tolerance_db: 3.0,
    };
    let (reig, err, within) = evaluate_rem_deviation(&fail_point)?;
    assert!((reig - 55.0).abs() <= 1e-9);
    assert!((err + 5.0).abs() <= 1e-9);
    assert!(!within);

    let bad_tol = RealEarFittingPoint {
        max_tolerance_db: 0.0,
        ..ok_point
    };
    assert_eq!(
        evaluate_rem_deviation(&bad_tol),
        Err(AudiologyLedgerError::InvalidClinicalMetric)
    );
    Ok(())
}

#[test]
fn csv_export_utf8_headers() -> Result<(), AudiologyLedgerError> {
    let model = build_sample_model()?;
    let csv = export_audiology_ledger_csv(&model)?;
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(
        lines[0],
        "频点_赫兹,原耳增益_分贝,实测增益_分贝,目标偏差_分贝,验收结论"
    );
    assert_eq!(lines[1], "500,2.00,66.00,2.00,达标");
    assert_eq!(lines[2], "2000,12.50,66.50,5.00,超差待调");
    for line in &lines {
        assert_eq!(line.split(',').count(), 5);
    }
    Ok(())
}

#[test]
fn fnv1a_64_codec_roundtrip() -> Result<(), AudiologyLedgerError> {
    assert_eq!(
        AUDIOLOGY_OAE_REM_EXTRA_KEY,
        "audiology_oae_rem_ledger_model_v1"
    );
    assert_ne!(fnv1a_64(b"abc"), fnv1a_64(b"abd"));

    let model = build_sample_model()?;
    let json = model.to_extra_field_json()?;
    let decoded = AudiologyOaeRemLedgerModel::from_extra_field_json(&json)?;
    assert_eq!(decoded, model);

    let mut tampered = model.clone();
    tampered.better_ear_pta4_db_hl = 38.0;
    let err = tampered.verify_checksum();
    assert!(matches!(
        err,
        Err(AudiologyLedgerError::ChecksumMismatch { .. })
    ));

    let mut empty_code = model.clone();
    empty_code.clinic_session_code = String::from("   ");
    assert_eq!(
        empty_code.validate(),
        Err(AudiologyLedgerError::EmptySessionCode)
    );

    let mut over_oae = model.clone();
    for idx in 0..=MAX_OAE_POINTS {
        let freq = 100 + idx as u32 * 50;
        over_oae.oae_points.insert(
            freq,
            OaeFrequencyPoint {
                freq_hz: freq,
                modality: OaeModality::Dpoae2f1MinusF2,
                response_db_spl: 1.0,
                noise_floor_db_spl: -7.0,
                reproducibility: 0.9,
            },
        );
    }
    assert_eq!(
        over_oae.validate(),
        Err(AudiologyLedgerError::OaeCapacityExceeded)
    );

    let mut over_rem = model;
    for idx in 0..=MAX_REM_ENTRIES {
        let freq = 200 + idx as u32 * 50;
        over_rem.rem_points.insert(
            freq,
            RealEarFittingPoint {
                freq_hz: freq,
                reug_db: 2.0,
                reog_db: -2.0,
                rear_measured_db_spl: 70.0,
                rear_target_db_spl: 70.0,
                max_tolerance_db: 3.0,
            },
        );
    }
    assert_eq!(
        over_rem.validate(),
        Err(AudiologyLedgerError::RemCapacityExceeded)
    );
    Ok(())
}

fn contains_gen_ident(source: &str) -> bool {
    let target = concat!("g", "en");
    let bytes = source.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    while i < len {
        let b = bytes[i];
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            if &source[start..i] == target {
                return true;
            }
        } else {
            i += 1;
        }
    }
    false
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("audiology_oae_rem_ledger_model");
    let forbidden_tokens = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
        concat!("Draw2dColor", "::Rgba"),
    ];
    let entries = fs::read_dir(&dir).map_err(|err| err.to_string())?;
    let mut scanned = 0usize;
    for entry_res in entries {
        let entry = entry_res.map_err(|err| err.to_string())?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        scanned += 1;
        let content = fs::read_to_string(&path).map_err(|err| err.to_string())?;
        for token in forbidden_tokens {
            if content.contains(token) {
                return Err(format!("禁用标记出现在 {}: {}", path.display(), token));
            }
        }
        if contains_gen_ident(&content) {
            return Err(format!("发现保留字标识符在 {}", path.display()));
        }
    }
    if scanned < 5 {
        return Err(format!("扫描到的源码文件数量不足：{}", scanned));
    }
    Ok(())
}

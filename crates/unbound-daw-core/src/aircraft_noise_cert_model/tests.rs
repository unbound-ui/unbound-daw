use super::{
    AIRCRAFT_NOISE_CERT_EXTRA_KEY, AIRCRAFT_NOISE_CERT_SCHEMA_VERSION, AircraftCertError,
    AircraftCertRunRecord, AircraftNoiseCertModel, CertAuditStatus, CertComplianceVerdict,
    CertMeasurementPoint, IcaoNoiseChapter, MAX_CERT_RUNS, THIRD_OCTAVE_BAND_COUNT,
    THIRD_OCTAVE_CENTER_HZ, compute_duration_correction_db, compute_epnl_epndb,
    compute_pnl_from_third_octave, evaluate_aircraft_noise_compliance, export_cert_report_csv,
    fnv1a_64,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn sample_run(
    run_id: u64,
    point: CertMeasurementPoint,
    measured: f64,
    limit: f64,
) -> AircraftCertRunRecord {
    AircraftCertRunRecord {
        run_id,
        aircraft_reg_code: String::from("B-1234"),
        point,
        mtow_tonnes: 78.5,
        engine_count: 2,
        band_spl_db: [72.0; THIRD_OCTAVE_BAND_COUNT],
        duration_10db_down_s: 12.5,
        measured_epnl_epndb: measured,
        limit_epnl_epndb: limit,
        audit_status: CertAuditStatus::PendingSignoff,
        auditor_note_zh: String::from("首轮试飞采样完成"),
    }
}

fn build_model(
    chapter: IcaoNoiseChapter,
    runs_list: Vec<AircraftCertRunRecord>,
) -> Result<AircraftNoiseCertModel, AircraftCertError> {
    let mut runs = BTreeMap::new();
    for run in runs_list {
        runs.insert(run.run_id, run);
    }
    let mut model = AircraftNoiseCertModel {
        schema_version: AIRCRAFT_NOISE_CERT_SCHEMA_VERSION,
        project_code: String::from("AERO-2026-01"),
        chapter,
        runs,
        checksum_fnv1a_64: 0,
    };
    let _ = model.recompute_checksum()?;
    Ok(model)
}

#[test]
fn pnl_third_octave_reference_cases() -> Result<(), AircraftCertError> {
    assert_eq!(
        AIRCRAFT_NOISE_CERT_EXTRA_KEY,
        "aircraft_noise_cert_model_v1"
    );
    assert_eq!(THIRD_OCTAVE_CENTER_HZ[0], 50);
    assert_eq!(THIRD_OCTAVE_CENTER_HZ[THIRD_OCTAVE_BAND_COUNT - 1], 10000);

    let quiet = [35.0; THIRD_OCTAVE_BAND_COUNT];
    let quiet_pnl = compute_pnl_from_third_octave(&quiet)?;
    assert!(quiet_pnl.abs() <= 1.0e-9);

    let mut single_band = [30.0; THIRD_OCTAVE_BAND_COUNT];
    single_band[13] = 80.0;
    let single_pnl = compute_pnl_from_third_octave(&single_band)?;
    assert!((single_pnl - 80.0).abs() <= 1.0e-9);

    let mut invalid = [50.0; THIRD_OCTAVE_BAND_COUNT];
    invalid[0] = 161.0;
    assert_eq!(
        compute_pnl_from_third_octave(&invalid),
        Err(AircraftCertError::InvalidAcousticMetric)
    );

    invalid[0] = f64::NAN;
    assert_eq!(
        compute_pnl_from_third_octave(&invalid),
        Err(AircraftCertError::InvalidAcousticMetric)
    );

    Ok(())
}

#[test]
fn duration_correction_and_epnl_formula() -> Result<(), AircraftCertError> {
    let corr_10s = compute_duration_correction_db(10.0)?;
    assert!(corr_10s.abs() <= 1.0e-9);

    let corr_20s = compute_duration_correction_db(20.0)?;
    assert!((corr_20s - 3.0103).abs() <= 1.0e-4);

    let epnl = compute_epnl_epndb(92.0, 20.0)?;
    assert!((epnl - 95.0103).abs() <= 1.0e-4);

    assert_eq!(
        compute_duration_correction_db(0.0),
        Err(AircraftCertError::InvalidAcousticMetric)
    );
    assert_eq!(
        compute_epnl_epndb(170.0, 10.0),
        Err(AircraftCertError::InvalidAcousticMetric)
    );
    Ok(())
}

#[test]
fn chapter4_chapter14_cumulative_margin() -> Result<(), AircraftCertError> {
    let passing_ch14 = build_model(
        IcaoNoiseChapter::Chapter14,
        vec![
            sample_run(1, CertMeasurementPoint::LateralFullPower, 88.0, 95.0),
            sample_run(2, CertMeasurementPoint::FlyoverTakeoff, 82.0, 89.0),
            sample_run(3, CertMeasurementPoint::ApproachLanding, 91.0, 98.0),
        ],
    )?;
    let report_pass = evaluate_aircraft_noise_compliance(&passing_ch14)?;
    assert!((report_pass.cumulative_margin_epndb - 21.0).abs() <= 1.0e-9);
    assert!((report_pass.required_cumulative_margin_epndb - 17.0).abs() <= 1.0e-9);
    assert_eq!(
        report_pass.overall_verdict,
        CertComplianceVerdict::PassWithMargin
    );

    let marginal_ch14 = build_model(
        IcaoNoiseChapter::Chapter14,
        vec![
            sample_run(1, CertMeasurementPoint::LateralFullPower, 89.0, 95.0),
            sample_run(2, CertMeasurementPoint::FlyoverTakeoff, 83.0, 89.0),
            sample_run(3, CertMeasurementPoint::ApproachLanding, 92.0, 98.0),
        ],
    )?;
    let report_marginal = evaluate_aircraft_noise_compliance(&marginal_ch14)?;
    assert!((report_marginal.cumulative_margin_epndb - 18.0).abs() <= 1.0e-9);
    assert_eq!(
        report_marginal.overall_verdict,
        CertComplianceVerdict::PassMarginal
    );

    let single_point_fail_ch14 = build_model(
        IcaoNoiseChapter::Chapter14,
        vec![
            sample_run(1, CertMeasurementPoint::LateralFullPower, 85.0, 95.0),
            sample_run(2, CertMeasurementPoint::FlyoverTakeoff, 79.0, 89.0),
            sample_run(3, CertMeasurementPoint::ApproachLanding, 97.5, 98.0),
        ],
    )?;
    let report_single_fail = evaluate_aircraft_noise_compliance(&single_point_fail_ch14)?;
    assert_eq!(
        report_single_fail.overall_verdict,
        CertComplianceVerdict::FailedLimitExceeded
    );

    let passing_ch4 = build_model(
        IcaoNoiseChapter::Chapter4,
        vec![
            sample_run(1, CertMeasurementPoint::LateralFullPower, 90.0, 95.0),
            sample_run(2, CertMeasurementPoint::FlyoverTakeoff, 85.0, 89.0),
            sample_run(3, CertMeasurementPoint::ApproachLanding, 94.0, 98.0),
        ],
    )?;
    let report_ch4 = evaluate_aircraft_noise_compliance(&passing_ch4)?;
    assert!((report_ch4.cumulative_margin_epndb - 13.0).abs() <= 1.0e-9);
    assert!((report_ch4.required_cumulative_margin_epndb - 10.0).abs() <= 1.0e-9);
    assert_eq!(
        report_ch4.overall_verdict,
        CertComplianceVerdict::PassWithMargin
    );

    let incomplete = build_model(
        IcaoNoiseChapter::Chapter14,
        vec![
            sample_run(1, CertMeasurementPoint::LateralFullPower, 88.0, 95.0),
            sample_run(2, CertMeasurementPoint::FlyoverTakeoff, 82.0, 89.0),
        ],
    )?;
    assert_eq!(
        evaluate_aircraft_noise_compliance(&incomplete),
        Err(AircraftCertError::IncompleteMeasurementPoints)
    );
    Ok(())
}

#[test]
fn csv_export_utf8_headers() -> Result<(), AircraftCertError> {
    let model = build_model(
        IcaoNoiseChapter::Chapter14,
        vec![
            sample_run(10, CertMeasurementPoint::LateralFullPower, 88.0, 95.0),
            sample_run(11, CertMeasurementPoint::FlyoverTakeoff, 82.0, 89.0),
            sample_run(12, CertMeasurementPoint::ApproachLanding, 91.0, 98.0),
        ],
    )?;
    let csv = export_cert_report_csv(&model)?;
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 4);
    assert_eq!(
        lines[0],
        "记录编号,飞机注册号,测点类型,最大起飞重量_吨,持续时间_秒,实测有效感觉噪声级,适航限值,裕度"
    );
    for line in &lines {
        assert_eq!(line.split(',').count(), 8);
    }
    assert!(lines[1].contains("边线全推力"));
    assert!(lines[2].contains("起飞飞越"));
    assert!(lines[3].contains("进近着陆"));
    Ok(())
}

#[test]
fn fnv1a_64_codec_roundtrip() -> Result<(), AircraftCertError> {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);

    let mut model =
        AircraftNoiseCertModel::new(String::from("CERT-919"), IcaoNoiseChapter::Chapter14)?;
    model.insert_run(sample_run(
        1,
        CertMeasurementPoint::LateralFullPower,
        88.0,
        95.0,
    ))?;
    model.insert_run(sample_run(
        2,
        CertMeasurementPoint::FlyoverTakeoff,
        82.0,
        89.0,
    ))?;
    model.update_audit_status(1, CertAuditStatus::Approved, String::from("已签认通过"))?;
    let expected_sum = model.recompute_checksum()?;

    let encoded = model.to_extra_field_json()?;
    let decoded = AircraftNoiseCertModel::from_extra_field_json(&encoded)?;
    assert_eq!(decoded, model);
    assert_eq!(decoded.checksum_fnv1a_64, expected_sum);

    let tampered = encoded.replace("CERT-919", "CERT-918");
    let err = AircraftNoiseCertModel::from_extra_field_json(&tampered);
    assert!(matches!(
        err,
        Err(AircraftCertError::ChecksumMismatch { .. })
    ));

    assert_eq!(
        model.update_audit_status(999, CertAuditStatus::RejectedRetest, String::from("缺失")),
        Err(AircraftCertError::RunNotFound(999))
    );

    let mut full_model =
        AircraftNoiseCertModel::new(String::from("CAP-TEST"), IcaoNoiseChapter::Chapter4)?;
    for idx in 0..MAX_CERT_RUNS {
        full_model.insert_run(sample_run(
            idx as u64,
            CertMeasurementPoint::LateralFullPower,
            90.0,
            95.0,
        ))?;
    }
    assert_eq!(
        full_model.insert_run(sample_run(
            MAX_CERT_RUNS as u64,
            CertMeasurementPoint::LateralFullPower,
            90.0,
            95.0,
        )),
        Err(AircraftCertError::RunCapacityExceeded)
    );
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let module_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("aircraft_noise_cert_model");
    let w_sl = concat!("/", "/");
    let w_bl = concat!("/", "*");
    let w_pa = concat!("pan", "ic!");
    let w_td = concat!("to", "do!");
    let w_ui = concat!("unimple", "mented!");
    let w_rg = concat!("Draw2dColor::", "Rgba");

    let forbidden_substr = [w_sl, w_bl, w_pa, w_td, w_ui, w_rg];

    let w_u = concat!("un", "safe");
    let w_e = concat!("ex", "tern");
    let w_hm = concat!("Hash", "Map");
    let w_hs = concat!("Hash", "Set");
    let w_uw = concat!("un", "wrap");
    let w_ex = concat!("ex", "pect");
    let w_gn = concat!("g", "en");

    let forbidden_tokens = [w_u, w_e, w_hm, w_hs, w_uw, w_ex, w_gn];

    let entries = fs::read_dir(&module_dir).map_err(|err| err.to_string())?;
    let mut file_count = 0usize;
    for entry in entries {
        let entry = entry.map_err(|err| err.to_string())?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        file_count += 1;
        let content = fs::read_to_string(&path).map_err(|err| err.to_string())?;
        for needle in forbidden_substr {
            assert!(
                !content.contains(needle),
                "违禁词命中：{:?} 出现在 {:?}",
                needle,
                path
            );
        }
        for token in content.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_')) {
            for kw in forbidden_tokens {
                assert!(token != kw, "禁用标识符命中：{:?} 出现在 {:?}", kw, path);
            }
        }
    }
    assert!(file_count >= 5);
    Ok(())
}

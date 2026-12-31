use super::{
    AuscultationFindingClass, AuscultationSiteObservation, CLINICAL_REPORT_EXTRA_KEY,
    CLINICAL_REPORT_SCHEMA_VERSION, ClinicalAcousticThresholds, ClinicalAlertSeverity,
    ClinicalAuscultationReportModel, ClinicalGuidelineProfile, ClinicalReportError,
    ClinicianSignoffStatus, MAX_REPORT_FINDINGS, evaluate_clinical_report,
    evaluate_site_observation, export_clinical_report_csv, fnv1a_64,
};
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use std::fs;
use std::path::Path;

fn sample_thresholds() -> ClinicalAcousticThresholds {
    ClinicalAcousticThresholds::for_guideline(ClinicalGuidelineProfile::CombinedCardiopulmTriage)
}

fn normal_observation(observation_id: u64, site_label_zh: &str) -> AuscultationSiteObservation {
    AuscultationSiteObservation {
        observation_id,
        site_label_zh: String::from(site_label_zh),
        heart_rate_bpm: 74.0,
        systolic_murmur_ratio: 0.08,
        diastolic_murmur_ratio: 0.05,
        wheeze_duty_cycle_pct: 2.0,
        wheeze_duration_ms: 20.0,
        crackle_count_per_breath: 0.4,
        crackle_mean_freq_hz: 320.0,
        signal_quality_index: 0.92,
        signoff_status: ClinicianSignoffStatus::PendingVerification,
        clinician_note_zh: String::from("首轮标准听诊采集完成"),
    }
}

#[test]
fn normal_vs_murmur_vs_wheeze_vs_crackle_classification() -> Result<(), ClinicalReportError> {
    let thresholds = sample_thresholds();

    let normal = normal_observation(1, "二尖瓣心尖听诊区");
    let normal_out = evaluate_site_observation(&normal, &thresholds)?;
    assert_eq!(
        normal_out.finding_class,
        AuscultationFindingClass::NormalVesicularAndHeart
    );
    assert_eq!(normal_out.severity, ClinicalAlertSeverity::NormalReference);

    let mut sys_murmur = normal_observation(2, "主动脉瓣听诊区");
    sys_murmur.systolic_murmur_ratio = 0.42;
    let sys_out = evaluate_site_observation(&sys_murmur, &thresholds)?;
    assert_eq!(
        sys_out.finding_class,
        AuscultationFindingClass::SystolicMurmurSuspect
    );
    assert_eq!(
        sys_out.severity,
        ClinicalAlertSeverity::ClinicalReviewNeeded
    );

    let mut dia_murmur = normal_observation(3, "肺动脉瓣听诊区");
    dia_murmur.diastolic_murmur_ratio = 0.35;
    let dia_out = evaluate_site_observation(&dia_murmur, &thresholds)?;
    assert_eq!(
        dia_out.finding_class,
        AuscultationFindingClass::DiastolicMurmurSuspect
    );
    assert_eq!(dia_out.severity, ClinicalAlertSeverity::PriorityEscalation);

    let mut wheeze = normal_observation(4, "左上肺叶前胸听诊区");
    wheeze.wheeze_duty_cycle_pct = 24.5;
    wheeze.wheeze_duration_ms = 160.0;
    let wheeze_out = evaluate_site_observation(&wheeze, &thresholds)?;
    assert_eq!(
        wheeze_out.finding_class,
        AuscultationFindingClass::ContinuousWheezeSuspect
    );
    assert_eq!(
        wheeze_out.severity,
        ClinicalAlertSeverity::ClinicalReviewNeeded
    );

    let mut short_wheeze = normal_observation(5, "右上肺叶前胸听诊区");
    short_wheeze.wheeze_duty_cycle_pct = 24.5;
    short_wheeze.wheeze_duration_ms = 50.0;
    let short_wheeze_out = evaluate_site_observation(&short_wheeze, &thresholds)?;
    assert_eq!(
        short_wheeze_out.finding_class,
        AuscultationFindingClass::NormalVesicularAndHeart
    );

    let mut mixed = normal_observation(6, "右下肺叶背侧听诊区");
    mixed.systolic_murmur_ratio = 0.40;
    mixed.wheeze_duty_cycle_pct = 18.0;
    mixed.wheeze_duration_ms = 120.0;
    let mixed_out = evaluate_site_observation(&mixed, &thresholds)?;
    assert_eq!(
        mixed_out.finding_class,
        AuscultationFindingClass::MixedAdventitiousSound
    );
    assert_eq!(
        mixed_out.severity,
        ClinicalAlertSeverity::PriorityEscalation
    );

    Ok(())
}

#[test]
fn low_sqi_recapture_guard() -> Result<(), ClinicalReportError> {
    let thresholds = sample_thresholds();
    let mut low_sqi = normal_observation(10, "三尖瓣听诊区");
    low_sqi.systolic_murmur_ratio = 0.65;
    low_sqi.wheeze_duty_cycle_pct = 45.0;
    low_sqi.wheeze_duration_ms = 220.0;
    low_sqi.signal_quality_index = 0.40;

    let outcome = evaluate_site_observation(&low_sqi, &thresholds)?;
    assert_eq!(outcome.observation_id, 10);
    assert_eq!(
        outcome.finding_class,
        AuscultationFindingClass::NormalVesicularAndHeart
    );
    assert_eq!(
        outcome.severity,
        ClinicalAlertSeverity::BorderlineObservation
    );
    assert!(outcome.summary_zh.contains("重新采集"));
    Ok(())
}

#[test]
fn fine_vs_coarse_crackle_freq_split() -> Result<(), ClinicalReportError> {
    let thresholds = sample_thresholds();

    let mut fine = normal_observation(20, "左下肺叶底背侧听诊区");
    fine.crackle_count_per_breath = 4.5;
    fine.crackle_mean_freq_hz = 650.0;
    let fine_out = evaluate_site_observation(&fine, &thresholds)?;
    assert_eq!(
        fine_out.finding_class,
        AuscultationFindingClass::FineCrackleSuspect
    );
    assert_eq!(
        fine_out.severity,
        ClinicalAlertSeverity::ClinicalReviewNeeded
    );

    let mut fine_boundary = normal_observation(21, "右下肺叶底背侧听诊区");
    fine_boundary.crackle_count_per_breath = 2.0;
    fine_boundary.crackle_mean_freq_hz = 500.0;
    let fine_boundary_out = evaluate_site_observation(&fine_boundary, &thresholds)?;
    assert_eq!(
        fine_boundary_out.finding_class,
        AuscultationFindingClass::FineCrackleSuspect
    );

    let mut coarse = normal_observation(22, "肩胛间区右侧听诊区");
    coarse.crackle_count_per_breath = 3.2;
    coarse.crackle_mean_freq_hz = 350.0;
    let coarse_out = evaluate_site_observation(&coarse, &thresholds)?;
    assert_eq!(
        coarse_out.finding_class,
        AuscultationFindingClass::CoarseCrackleSuspect
    );
    assert_eq!(
        coarse_out.severity,
        ClinicalAlertSeverity::ClinicalReviewNeeded
    );

    Ok(())
}

#[test]
fn csv_export_utf8_alignment() -> Result<(), ClinicalReportError> {
    let mut model = ClinicalAuscultationReportModel::new(
        String::from("CASE-2026-001"),
        ClinicalGuidelineProfile::CombinedCardiopulmTriage,
        sample_thresholds(),
    )?;
    model.insert_observation(normal_observation(101, "二尖瓣心尖听诊区"))?;

    let mut low_sqi = normal_observation(102, "三尖瓣听诊区");
    low_sqi.signal_quality_index = 0.35;
    model.insert_observation(low_sqi)?;

    let mut wheeze = normal_observation(103, "左上肺叶,前胸听诊区");
    wheeze.wheeze_duty_cycle_pct = 28.0;
    wheeze.wheeze_duration_ms = 140.0;
    model.insert_observation(wheeze)?;

    let mut dia = normal_observation(104, "主动脉瓣听诊区");
    dia.diastolic_murmur_ratio = 0.48;
    model.insert_observation(dia)?;

    let _ = model.recompute_checksum()?;
    let outcomes = evaluate_clinical_report(&model)?;
    assert_eq!(outcomes.len(), 4);

    let csv = export_clinical_report_csv(&model)?;
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 5);
    assert_eq!(
        lines[0],
        "观测编号,听诊点位,心率_次每分,收缩期杂音比,舒张期杂音比,哮鸣音占比_百分数,湿啰音计数,信号质量指数,判定等级"
    );
    for line in &lines {
        assert_eq!(line.split(',').count(), 9);
    }
    assert!(lines[1].ends_with(",正常参考"));
    assert!(lines[2].ends_with(",边缘复采"));
    assert!(lines[3].ends_with(",临床复核"));
    assert!(lines[4].ends_with(",优先预警"));
    Ok(())
}

#[test]
fn fnv1a_64_codec_roundtrip() -> Result<(), ClinicalReportError> {
    assert_eq!(
        CLINICAL_REPORT_EXTRA_KEY,
        "clinical_auscultation_report_model_v1"
    );
    assert_eq!(CLINICAL_REPORT_SCHEMA_VERSION, 1);
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);

    let mut model = ClinicalAuscultationReportModel::new(
        String::from("CASE-CARDIOPULM-88"),
        ClinicalGuidelineProfile::ErsRespiratoryStandard,
        ClinicalAcousticThresholds::for_guideline(ClinicalGuidelineProfile::ErsRespiratoryStandard),
    )?;
    model.insert_observation(normal_observation(1, "二尖瓣心尖听诊区"))?;
    model.insert_observation(normal_observation(2, "右下肺叶背侧听诊区"))?;
    model.update_signoff_status(
        1,
        ClinicianSignoffStatus::VerifiedArchived,
        String::from("主治医师复核签认归档"),
    )?;
    let digest = model.recompute_checksum()?;

    let encoded = model.to_extra_field_json()?;
    let decoded = ClinicalAuscultationReportModel::from_extra_field_json(&encoded)?;
    assert_eq!(decoded, model);
    assert_eq!(decoded.checksum_fnv1a_64, digest);

    let tampered = encoded.replace("CASE-CARDIOPULM-88", "CASE-CARDIOPULM-89");
    let tamper_err = ClinicalAuscultationReportModel::from_extra_field_json(&tampered);
    assert!(matches!(
        tamper_err,
        Err(ClinicalReportError::ChecksumMismatch { .. })
    ));

    let project_name = NonEmptyString::new(String::from("心肺听诊临床归档工程"))
        .map_err(|err| ClinicalReportError::CodecFailed(err.to_string()))?;
    let bpm =
        BpmMilli::new(120_000).map_err(|err| ClinicalReportError::CodecFailed(err.to_string()))?;
    let sig = TimeSignature::new(4, BeatUnit::Quarter)
        .map_err(|err| ClinicalReportError::CodecFailed(err.to_string()))?;
    let mut project = Project::new(project_name, Timebase::new(bpm, sig));
    assert_eq!(
        ClinicalAuscultationReportModel::load_from_project(&project)?,
        None
    );
    model.save_to_project(&mut project)?;
    assert!(project.extra_fields.contains_key(CLINICAL_REPORT_EXTRA_KEY));
    let loaded = ClinicalAuscultationReportModel::load_from_project(&project)?;
    assert_eq!(loaded, Some(model.clone()));

    let tampered_project_payload = encoded.replace("二尖瓣心尖听诊区", "二尖瓣心尖听诊点");
    project.extra_fields.insert(
        String::from(CLINICAL_REPORT_EXTRA_KEY),
        serde_json::Value::String(tampered_project_payload),
    );
    let tampered_project_err = ClinicalAuscultationReportModel::load_from_project(&project);
    assert!(matches!(
        tampered_project_err,
        Err(ClinicalReportError::ChecksumMismatch { .. })
    ));

    Ok(())
}

#[test]
fn boundary_and_non_finite_metric_rejection() -> Result<(), ClinicalReportError> {
    let thresholds = sample_thresholds();

    let empty_id_err = ClinicalAuscultationReportModel::new(
        String::from("   "),
        ClinicalGuidelineProfile::CardiologyMurmurScreening,
        thresholds,
    );
    assert_eq!(empty_id_err, Err(ClinicalReportError::EmptyArchiveCaseId));

    let mut bad_threshold = thresholds;
    bad_threshold.murmur_energy_ratio_threshold = f64::NAN;
    assert_eq!(
        evaluate_site_observation(&normal_observation(1, "心尖区"), &bad_threshold),
        Err(ClinicalReportError::InvalidThreshold)
    );

    let mut bad_sqi_threshold = thresholds;
    bad_sqi_threshold.min_signal_quality_index = 1.2;
    assert_eq!(
        evaluate_site_observation(&normal_observation(1, "心尖区"), &bad_sqi_threshold),
        Err(ClinicalReportError::InvalidThreshold)
    );

    let mut nan_obs = normal_observation(2, "心尖区");
    nan_obs.heart_rate_bpm = f64::NAN;
    assert_eq!(
        evaluate_site_observation(&nan_obs, &thresholds),
        Err(ClinicalReportError::InvalidObservationMetric)
    );

    let mut inf_obs = normal_observation(3, "心尖区");
    inf_obs.systolic_murmur_ratio = f64::INFINITY;
    assert_eq!(
        evaluate_site_observation(&inf_obs, &thresholds),
        Err(ClinicalReportError::InvalidObservationMetric)
    );

    let mut pct_obs = normal_observation(4, "心尖区");
    pct_obs.wheeze_duty_cycle_pct = 100.5;
    assert_eq!(
        evaluate_site_observation(&pct_obs, &thresholds),
        Err(ClinicalReportError::InvalidObservationMetric)
    );

    let mut neg_sqi_obs = normal_observation(5, "心尖区");
    neg_sqi_obs.signal_quality_index = -0.1;
    assert_eq!(
        evaluate_site_observation(&neg_sqi_obs, &thresholds),
        Err(ClinicalReportError::InvalidObservationMetric)
    );

    let mut model = ClinicalAuscultationReportModel::new(
        String::from("CASE-CAP-TEST"),
        ClinicalGuidelineProfile::CombinedCardiopulmTriage,
        thresholds,
    )?;
    assert_eq!(
        model.update_signoff_status(
            999,
            ClinicianSignoffStatus::RecaptureRequested,
            String::from("缺失记录"),
        ),
        Err(ClinicalReportError::ObservationNotFound(999))
    );

    for idx in 0..MAX_REPORT_FINDINGS {
        model.insert_observation(normal_observation(idx as u64, "标准听诊区"))?;
    }
    assert_eq!(
        model.insert_observation(normal_observation(MAX_REPORT_FINDINGS as u64, "超限听诊区")),
        Err(ClinicalReportError::ObservationCapacityExceeded)
    );

    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let module_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("clinical_auscultation_report_model");
    let w_sl = concat!("/", "/");
    let w_bl = concat!("/", "*");
    let w_br = concat!("*", "/");
    let w_pa = concat!("pan", "ic!");
    let w_td = concat!("to", "do!");
    let w_ui = concat!("unimple", "mented!");
    let w_rg = concat!("Draw2dColor::", "Rgba");

    let forbidden_substr = [w_sl, w_bl, w_br, w_pa, w_td, w_ui, w_rg];

    let w_u = concat!("un", "safe");
    let w_e = concat!("ex", "tern");
    let w_tm = concat!("trans", "mute");
    let w_hm = concat!("Hash", "Map");
    let w_hs = concat!("Hash", "Set");
    let w_uw = concat!("un", "wrap");
    let w_ex = concat!("ex", "pect");
    let w_gn = concat!("g", "en");

    let forbidden_tokens = [w_u, w_e, w_tm, w_hm, w_hs, w_uw, w_ex, w_gn];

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

use super::{
    BARK_BAND_COUNT, MAX_SQ_RUNS, PsychoacousticSoundQualityModel, SOUND_QUALITY_EXTRA_KEY,
    SOUND_QUALITY_SCHEMA_VERSION, SoundQualityError, SoundQualityGrade, SoundQualityRunEntry,
    SoundQualityStandard, SoundQualityThreshold, SqReviewStatus, compute_din45692_sharpness_acum,
    compute_zwicker_total_loudness_sone, evaluate_sound_quality_run, export_sound_quality_csv,
    fnv1a_64,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn default_threshold() -> SoundQualityThreshold {
    SoundQualityThreshold {
        max_loudness_sone: 20.0,
        max_sharpness_acum: 2.0,
        max_tonal_prominence_db: 12.0,
    }
}

fn make_run(
    run_id: u64,
    test_condition_zh: &str,
    sweep_rpm_peak: f64,
    specific_loudness_sone_per_bark: [f64; BARK_BAND_COUNT],
    tonal_prominence_db: f64,
) -> SoundQualityRunEntry {
    SoundQualityRunEntry {
        run_id,
        test_condition_zh: String::from(test_condition_zh),
        sweep_rpm_peak,
        specific_loudness_sone_per_bark,
        tonal_prominence_db,
        review_status: SqReviewStatus::PendingReview,
        reviewer_note_zh: String::from("待人工复核"),
    }
}

#[test]
fn zwicker_loudness_sum_accuracy() -> Result<(), SoundQualityError> {
    let zeros = [0.0; BARK_BAND_COUNT];
    assert!((compute_zwicker_total_loudness_sone(&zeros)? - 0.0).abs() <= 1.0e-12);

    let mut bands = [0.0; BARK_BAND_COUNT];
    for (idx, item) in bands.iter_mut().enumerate() {
        *item = (idx + 1) as f64 * 0.25;
    }
    let expected = 0.25 * (24.0 * 25.0 / 2.0);
    assert!((compute_zwicker_total_loudness_sone(&bands)? - expected).abs() <= 1.0e-12);

    let mut negative = zeros;
    negative[3] = -0.01;
    assert_eq!(
        compute_zwicker_total_loudness_sone(&negative),
        Err(SoundQualityError::InvalidSpecificLoudness)
    );

    let mut nan_band = zeros;
    nan_band[0] = f64::NAN;
    assert_eq!(
        compute_zwicker_total_loudness_sone(&nan_band),
        Err(SoundQualityError::InvalidSpecificLoudness)
    );

    let mut inf_band = zeros;
    inf_band[23] = f64::INFINITY;
    assert_eq!(
        compute_zwicker_total_loudness_sone(&inf_band),
        Err(SoundQualityError::InvalidSpecificLoudness)
    );
    Ok(())
}

#[test]
fn din45692_sharpness_hf_weighting() -> Result<(), SoundQualityError> {
    let zeros = [0.0; BARK_BAND_COUNT];
    assert!((compute_din45692_sharpness_acum(&zeros)? - 0.0).abs() <= 1.0e-12);

    let mut low_freq = [0.0; BARK_BAND_COUNT];
    for item in low_freq.iter_mut().take(8) {
        *item = 1.5;
    }

    let mut high_freq = [0.0; BARK_BAND_COUNT];
    for item in high_freq.iter_mut().skip(17) {
        *item = 12.0 / 7.0;
    }

    let low_total = compute_zwicker_total_loudness_sone(&low_freq)?;
    let high_total = compute_zwicker_total_loudness_sone(&high_freq)?;
    assert!((low_total - high_total).abs() <= 1.0e-9);

    let low_sharpness = compute_din45692_sharpness_acum(&low_freq)?;
    let high_sharpness = compute_din45692_sharpness_acum(&high_freq)?;
    assert!(high_sharpness > low_sharpness);

    let mut single_band_10 = [0.0; BARK_BAND_COUNT];
    single_band_10[9] = 4.0;
    let sharp_10 = compute_din45692_sharpness_acum(&single_band_10)?;
    assert!((sharp_10 - 1.1).abs() <= 1.0e-12);
    Ok(())
}

#[test]
fn sound_quality_grade_boundaries() -> Result<(), SoundQualityError> {
    let threshold = default_threshold();

    let mut excellent_bands = [0.0; BARK_BAND_COUNT];
    excellent_bands[5] = 10.0;
    let excellent = evaluate_sound_quality_run(
        &make_run(1, "全油门低速加速", 6000.0, excellent_bands, 8.0),
        &threshold,
    )?;
    assert_eq!(excellent.grade, SoundQualityGrade::Excellent);

    let mut acceptable_bands = [0.0; BARK_BAND_COUNT];
    acceptable_bands[5] = 18.0;
    let acceptable = evaluate_sound_quality_run(
        &make_run(2, "高速稳态巡航", 10000.0, acceptable_bands, 10.0),
        &threshold,
    )?;
    assert_eq!(acceptable.grade, SoundQualityGrade::Acceptable);

    let mut marginal_loudness = [0.0; BARK_BAND_COUNT];
    marginal_loudness[5] = 22.0;
    let marginal = evaluate_sound_quality_run(
        &make_run(3, "急加速峰值工况", 12000.0, marginal_loudness, 9.0),
        &threshold,
    )?;
    assert_eq!(marginal.grade, SoundQualityGrade::MarginalWarning);

    let marginal_tonal = evaluate_sound_quality_run(
        &make_run(4, "单频啸叫边缘", 9500.0, excellent_bands, 15.0),
        &threshold,
    )?;
    assert_eq!(marginal_tonal.grade, SoundQualityGrade::MarginalWarning);

    let mut failed_two_bands = [0.0; BARK_BAND_COUNT];
    failed_two_bands[20] = 22.0;
    let failed_two = evaluate_sound_quality_run(
        &make_run(5, "高频重载啸叫", 14500.0, failed_two_bands, 8.0),
        &threshold,
    )?;
    assert_eq!(failed_two.grade, SoundQualityGrade::FailedReject);

    let failed_three = evaluate_sound_quality_run(
        &make_run(6, "全指标越限工况", 16000.0, failed_two_bands, 18.0),
        &threshold,
    )?;
    assert_eq!(failed_three.grade, SoundQualityGrade::FailedReject);

    let bad_threshold = SoundQualityThreshold {
        max_loudness_sone: 0.0,
        max_sharpness_acum: 2.0,
        max_tonal_prominence_db: 12.0,
    };
    assert_eq!(
        evaluate_sound_quality_run(
            &make_run(7, "无效限值", 5000.0, excellent_bands, 5.0),
            &bad_threshold
        ),
        Err(SoundQualityError::InvalidThreshold)
    );
    Ok(())
}

#[test]
fn csv_export_utf8_headers() -> Result<(), SoundQualityError> {
    let mut runs = BTreeMap::new();
    let mut excellent_bands = [0.0; BARK_BAND_COUNT];
    excellent_bands[4] = 8.0;
    runs.insert(1, make_run(1, "全油门加速", 8000.0, excellent_bands, 6.5));
    let mut quoted_bands = [0.0; BARK_BAND_COUNT];
    quoted_bands[20] = 24.0;
    runs.insert(2, make_run(2, "能量回收,滑行", 11000.0, quoted_bands, 16.0));

    let model = PsychoacousticSoundQualityModel {
        schema_version: SOUND_QUALITY_SCHEMA_VERSION,
        campaign_code: String::from("AUTONVH-2026-01"),
        standard: SoundQualityStandard::Iso532Zwicker,
        thresholds: default_threshold(),
        runs,
        checksum_fnv1a_64: 0,
    };

    let csv = export_sound_quality_csv(&model)?;
    let mut lines = csv.lines();
    let header = match lines.next() {
        Some(line) => line,
        None => return Err(SoundQualityError::CodecFailed(String::from("缺少表头"))),
    };
    assert_eq!(
        header,
        "记录编号,试车工况,峰值转速,总响度_宋,尖锐度_阿库姆,纯音突显比_分贝,评级结论"
    );
    let header_cols = header.split(',').count();
    assert_eq!(header_cols, 7);

    let row1 = match lines.next() {
        Some(line) => line,
        None => return Err(SoundQualityError::CodecFailed(String::from("缺少首行数据"))),
    };
    assert_eq!(row1.split(',').count(), header_cols);
    assert!(row1.starts_with("1,全油门加速,8000,8.00,"));
    assert!(row1.ends_with(",6.50,优良"));

    let row2 = match lines.next() {
        Some(line) => line,
        None => return Err(SoundQualityError::CodecFailed(String::from("缺少次行数据"))),
    };
    assert!(row2.starts_with("2,\"能量回收,滑行\",11000,24.00,"));
    assert!(row2.ends_with(",16.00,不合格"));
    assert!(lines.next().is_none());
    Ok(())
}

#[test]
fn fnv1a_64_codec_roundtrip() -> Result<(), SoundQualityError> {
    assert_eq!(
        SOUND_QUALITY_EXTRA_KEY,
        "psychoacoustic_sound_quality_model_v1"
    );
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);

    let mut runs = BTreeMap::new();
    let mut bands = [0.0; BARK_BAND_COUNT];
    bands[8] = 5.5;
    runs.insert(42, make_run(42, "台架稳态扫频", 7200.0, bands, 7.2));

    let mut model = PsychoacousticSoundQualityModel {
        schema_version: SOUND_QUALITY_SCHEMA_VERSION,
        campaign_code: String::from("SQ-2026-A"),
        standard: SoundQualityStandard::Din45692Sharpness,
        thresholds: default_threshold(),
        runs,
        checksum_fnv1a_64: 0,
    };

    let digest = model.recompute_checksum()?;
    assert_ne!(digest, 0);
    model.verify_checksum()?;

    let payload = model.to_extra_field_json()?;
    let decoded = PsychoacousticSoundQualityModel::from_extra_field_json(&payload)?;
    assert_eq!(decoded, model);

    let tampered = payload.replace("SQ-2026-A", "SQ-2026-B");
    assert!(matches!(
        PsychoacousticSoundQualityModel::from_extra_field_json(&tampered),
        Err(SoundQualityError::ChecksumMismatch { .. })
    ));

    let mut empty_campaign = model.clone();
    empty_campaign.campaign_code = String::from("   ");
    assert_eq!(
        empty_campaign.validate(),
        Err(SoundQualityError::EmptyCampaignCode)
    );

    let mut full_runs = BTreeMap::new();
    for id in 0..=(MAX_SQ_RUNS as u64) {
        full_runs.insert(id, make_run(id, "容量测试", 3000.0, bands, 4.0));
    }
    let overflow_model = PsychoacousticSoundQualityModel {
        schema_version: SOUND_QUALITY_SCHEMA_VERSION,
        campaign_code: String::from("SQ-OVERFLOW"),
        standard: SoundQualityStandard::OemInternalWhineSpec,
        thresholds: default_threshold(),
        runs: full_runs,
        checksum_fnv1a_64: 0,
    };
    assert_eq!(
        overflow_model.validate(),
        Err(SoundQualityError::RunCapacityExceeded)
    );
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("psychoacoustic_sound_quality_model");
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

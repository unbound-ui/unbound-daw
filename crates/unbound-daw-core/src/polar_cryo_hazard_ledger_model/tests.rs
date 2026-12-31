use super::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn sample_observation(event_id: u64, station: &str) -> CryoEventObservation {
    CryoEventObservation {
        event_id,
        station_label_zh: String::from(station),
        dominant_freq_hz: 35.0,
        duration_s: 1.2,
        sta_lta_peak: 5.2,
        spectral_flatness: 0.62,
        radiated_energy_log10_j: 4.1,
        permafrost_ae_rate_per_min: 2.0,
        active_layer_temp_c: -6.5,
        snr_db: 14.0,
        dispatch_status: StationDispatchStatus::PendingFieldReview,
        observer_note_zh: String::from("待科考站值守复核"),
    }
}

fn contains_identifier_token(source: &str, keyword: &str) -> bool {
    let mut start = 0;
    while let Some(pos) = source[start..].find(keyword) {
        let abs_start = start + pos;
        let abs_end = abs_start + keyword.len();
        let prev_is_ident = source[..abs_start]
            .chars()
            .next_back()
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_');
        let next_is_ident = source[abs_end..]
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_');
        if !prev_is_ident && !next_is_ident {
            return true;
        }
        start = abs_end;
    }
    false
}

#[test]
fn five_cryo_event_categories_classification() -> Result<(), PolarHazardLedgerError> {
    let thresholds = CryoHazardThresholds::default();

    let icequake = sample_observation(1, "冰面地震站甲");
    let eval_icequake = classify_and_assess_cryo_event(&icequake, &thresholds)?;
    assert_eq!(
        eval_icequake.category,
        CryoEventCategory::CrevasseIcequakeImpulse
    );
    assert_eq!(
        eval_icequake.severity,
        PolarHazardSeverity::ThawAccelerationWatch
    );
    assert_eq!(eval_icequake.response_window_min, 240);

    let mut calving = sample_observation(2, "冰舌前缘水听站");
    calving.dominant_freq_hz = 4.5;
    calving.duration_s = 22.0;
    calving.sta_lta_peak = 2.8;
    calving.spectral_flatness = 0.52;
    calving.radiated_energy_log10_j = 7.4;
    let eval_calving = classify_and_assess_cryo_event(&calving, &thresholds)?;
    assert_eq!(
        eval_calving.category,
        CryoEventCategory::GlacierFrontCalving
    );
    assert_eq!(
        eval_calving.severity,
        PolarHazardSeverity::CalvingOutburstWarning
    );
    assert_eq!(eval_calving.response_window_min, 30);

    let mut tremor = sample_observation(3, "冰下水道钻孔站");
    tremor.dominant_freq_hz = 5.0;
    tremor.duration_s = 45.0;
    tremor.sta_lta_peak = 2.1;
    tremor.spectral_flatness = 0.18;
    tremor.radiated_energy_log10_j = 4.8;
    let eval_tremor = classify_and_assess_cryo_event(&tremor, &thresholds)?;
    assert_eq!(
        eval_tremor.category,
        CryoEventCategory::SubglacialConduitTremor
    );
    assert_eq!(
        eval_tremor.severity,
        PolarHazardSeverity::CalvingOutburstWarning
    );
    assert_eq!(eval_tremor.response_window_min, 60);

    let mut thaw_slump = sample_observation(4, "冻土活动层探头站");
    thaw_slump.dominant_freq_hz = 165.0;
    thaw_slump.duration_s = 8.0;
    thaw_slump.sta_lta_peak = 2.4;
    thaw_slump.spectral_flatness = 0.58;
    thaw_slump.radiated_energy_log10_j = 3.2;
    thaw_slump.permafrost_ae_rate_per_min = 24.0;
    thaw_slump.active_layer_temp_c = 0.3;
    let eval_thaw = classify_and_assess_cryo_event(&thaw_slump, &thresholds)?;
    assert_eq!(
        eval_thaw.category,
        CryoEventCategory::PermafrostThawSlumpAe
    );
    assert_eq!(
        eval_thaw.severity,
        PolarHazardSeverity::ThawAccelerationWatch
    );
    assert_eq!(eval_thaw.response_window_min, 180);

    let mut glof = sample_observation(5, "冰湖坝前联合站");
    glof.dominant_freq_hz = 6.0;
    glof.duration_s = 60.0;
    glof.sta_lta_peak = 6.5;
    glof.spectral_flatness = 0.22;
    glof.radiated_energy_log10_j = 8.1;
    let eval_glof = classify_and_assess_cryo_event(&glof, &thresholds)?;
    assert_eq!(
        eval_glof.category,
        CryoEventCategory::GlacialLakeOutburstPrecursor
    );
    assert_eq!(
        eval_glof.severity,
        PolarHazardSeverity::PolarEmergencyEvacuation
    );
    assert_eq!(eval_glof.response_window_min, 15);
    Ok(())
}

#[test]
fn low_snr_weather_noise_filter() -> Result<(), PolarHazardLedgerError> {
    let thresholds = CryoHazardThresholds::default();
    let mut windy = sample_observation(11, "暴风雪外围站");
    windy.dominant_freq_hz = 6.0;
    windy.duration_s = 60.0;
    windy.sta_lta_peak = 8.0;
    windy.spectral_flatness = 0.12;
    windy.radiated_energy_log10_j = 9.0;
    windy.snr_db = 2.5;

    let eval = classify_and_assess_cryo_event(&windy, &thresholds)?;
    assert_eq!(eval.category, CryoEventCategory::BackgroundIceNoise);
    assert_eq!(eval.severity, PolarHazardSeverity::RoutineObservation);
    assert_eq!(eval.response_window_min, 720);
    Ok(())
}

#[test]
fn glof_precursor_emergency_escalation() -> Result<(), PolarHazardLedgerError> {
    let thresholds = CryoHazardThresholds::default();
    let mut precursor = sample_observation(21, "冰湖溃决前沿站");
    precursor.dominant_freq_hz = 4.0;
    precursor.duration_s = 40.0;
    precursor.sta_lta_peak = thresholds.icequake_sta_lta_min;
    precursor.spectral_flatness = thresholds.tremor_flatness_max;
    precursor.radiated_energy_log10_j = thresholds.calving_energy_log10_min;
    precursor.snr_db = thresholds.min_snr_db;

    let eval = classify_and_assess_cryo_event(&precursor, &thresholds)?;
    assert_eq!(
        eval.category,
        CryoEventCategory::GlacialLakeOutburstPrecursor
    );
    assert_eq!(
        eval.severity,
        PolarHazardSeverity::PolarEmergencyEvacuation
    );
    assert_eq!(eval.response_window_min, 15);
    Ok(())
}

#[test]
fn invalid_threshold_rejection() {
    let base = CryoHazardThresholds::default();

    let mut bad_sta_lta = base;
    bad_sta_lta.icequake_sta_lta_min = 1.0;
    assert_eq!(
        validate_cryo_thresholds(&bad_sta_lta),
        Err(PolarHazardLedgerError::InvalidThreshold)
    );

    let mut bad_flatness = base;
    bad_flatness.tremor_flatness_max = 1.2;
    assert_eq!(
        validate_cryo_thresholds(&bad_flatness),
        Err(PolarHazardLedgerError::InvalidThreshold)
    );

    let mut bad_temp = base;
    bad_temp.permafrost_thaw_temp_c = f64::NAN;
    assert_eq!(
        validate_cryo_thresholds(&bad_temp),
        Err(PolarHazardLedgerError::InvalidThreshold)
    );

    let mut bad_snr = base;
    bad_snr.min_snr_db = -1.0;
    assert_eq!(
        validate_cryo_thresholds(&bad_snr),
        Err(PolarHazardLedgerError::InvalidThreshold)
    );

    let mut bad_obs = sample_observation(31, "异常测站");
    bad_obs.spectral_flatness = 1.5;
    assert_eq!(
        classify_and_assess_cryo_event(&bad_obs, &base),
        Err(PolarHazardLedgerError::InvalidObservationMetric)
    );
}

#[test]
fn csv_export_utf8_headers_and_alignment() -> Result<(), PolarHazardLedgerError> {
    let mut events = BTreeMap::new();
    events.insert(1, sample_observation(1, "冰舌北侧站"));
    let mut glof = sample_observation(2, "冰湖坝前站");
    glof.dominant_freq_hz = 5.5;
    glof.duration_s = 50.0;
    glof.sta_lta_peak = 7.2;
    glof.spectral_flatness = 0.2;
    glof.radiated_energy_log10_j = 8.4;
    events.insert(2, glof);

    let mut model = PolarCryoHazardLedgerModel {
        schema_version: POLAR_HAZARD_SCHEMA_VERSION,
        expedition_season_code: String::from("南极第42次观测季"),
        standard: PolarMonitoringStandard::GaphazGlacierOutburstGuide,
        thresholds: CryoHazardThresholds::default(),
        events,
        checksum_fnv1a_64: 0,
    };
    let _ = model.recompute_checksum()?;

    let csv = export_polar_hazard_csv(&model)?;
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(
        lines[0],
        "事件编号,监测台站,事件类别,主频_赫兹,持续时长_秒,短长窗比峰值,谱平坦度,辐射能对数,冻土温度_摄氏度,响应时限_分,预警等级"
    );
    for line in &lines {
        assert_eq!(line.split(',').count(), 11);
    }
    assert!(lines[1].contains("冰裂脉冲"));
    assert!(lines[2].contains("冰湖溃决前兆"));
    assert!(lines[2].contains("紧急避险"));
    Ok(())
}

#[test]
fn fnv1a_64_codec_roundtrip_and_tamper() -> Result<(), PolarHazardLedgerError> {
    let mut model = PolarCryoHazardLedgerModel {
        schema_version: POLAR_HAZARD_SCHEMA_VERSION,
        expedition_season_code: String::from("北极斯瓦尔巴联合季"),
        standard: PolarMonitoringStandard::WmoGlobalCryosphereWatch,
        thresholds: CryoHazardThresholds::default(),
        events: BTreeMap::new(),
        checksum_fnv1a_64: 0,
    };
    model.upsert_event(sample_observation(101, "主冰川东脊站"))?;
    let digest_before = model.checksum_fnv1a_64;
    assert_ne!(digest_before, 0);

    let updated = model.update_dispatch_status(
        101,
        StationDispatchStatus::ConfirmedHazardAlert,
        String::from("已由科考站值守员确认"),
    )?;
    assert!(updated);
    assert_ne!(model.checksum_fnv1a_64, digest_before);

    let json = model.to_extra_field_json()?;
    let restored = PolarCryoHazardLedgerModel::from_extra_field_json(&json)?;
    assert_eq!(restored, model);
    assert_eq!(POLAR_HAZARD_EXTRA_KEY, "polar_cryo_hazard_ledger_model_v1");

    let tampered = json.replace("主冰川东脊站", "主冰川西脊站");
    assert!(matches!(
        PolarCryoHazardLedgerModel::from_extra_field_json(&tampered),
        Err(PolarHazardLedgerError::ChecksumMismatch { .. })
    ));

    let missing_season = PolarCryoHazardLedgerModel {
        schema_version: POLAR_HAZARD_SCHEMA_VERSION,
        expedition_season_code: String::from("   "),
        standard: PolarMonitoringStandard::ScarAntarcticCryoseismic,
        thresholds: CryoHazardThresholds::default(),
        events: BTreeMap::new(),
        checksum_fnv1a_64: 0,
    };
    assert_eq!(
        missing_season.validate(),
        Err(PolarHazardLedgerError::EmptySeasonCode)
    );
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("polar_cryo_hazard_ledger_model");
    let forbidden_tokens = [
        concat!("/", "/"),
        concat!("/", "/", "/"),
        concat!("/", "/", "!"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("un", "safe"),
        concat!("ext", "ern"),
        concat!("trans", "mute"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("exp", "ect("),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimp", "lemented!"),
        concat!("Draw2dColor::", "Rgba"),
    ];
    let reserved_kw = concat!("g", "en");

    let mut checked_files = 0usize;
    for entry in fs::read_dir(&dir)? {
        let path = entry?.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let content = fs::read_to_string(&path)?;
        for token in forbidden_tokens {
            assert!(
                !content.contains(token),
                "发现禁用片段 {token} 于文件 {}",
                path.display()
            );
        }
        assert!(
            !contains_identifier_token(&content, reserved_kw),
            "发现保留关键字标识符 {reserved_kw} 于文件 {}",
            path.display()
        );
    }
    assert_eq!(checked_files, 5);
    Ok(())
}

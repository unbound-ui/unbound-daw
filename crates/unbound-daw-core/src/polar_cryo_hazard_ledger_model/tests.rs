use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::polar_cryo_hazard_ledger_model::{
    CryoEventCategory, CryoEventObservation, CryoHazardThresholds, MAX_CRYO_HAZARD_EVENTS,
    POLAR_HAZARD_EXTRA_KEY, POLAR_HAZARD_SCHEMA_VERSION, PolarCryoHazardLedgerModel,
    PolarHazardLedgerError, PolarHazardSeverity, PolarMonitoringStandard, StationDispatchStatus,
    classify_and_assess_cryo_event, export_polar_hazard_csv, fnv1a_64, validate_cryo_thresholds,
};

struct ObsSpec {
    event_id: u64,
    dominant_freq_hz: f64,
    duration_s: f64,
    sta_lta_peak: f64,
    spectral_flatness: f64,
    radiated_energy_log10_j: f64,
    permafrost_ae_rate_per_min: f64,
    active_layer_temp_c: f64,
    snr_db: f64,
}

fn build_observation(spec: ObsSpec) -> CryoEventObservation {
    CryoEventObservation {
        event_id: spec.event_id,
        station_label_zh: String::from("极地冰舌一号观测站"),
        dominant_freq_hz: spec.dominant_freq_hz,
        duration_s: spec.duration_s,
        sta_lta_peak: spec.sta_lta_peak,
        spectral_flatness: spec.spectral_flatness,
        radiated_energy_log10_j: spec.radiated_energy_log10_j,
        permafrost_ae_rate_per_min: spec.permafrost_ae_rate_per_min,
        active_layer_temp_c: spec.active_layer_temp_c,
        snr_db: spec.snr_db,
        dispatch_status: StationDispatchStatus::PendingFieldReview,
        observer_note_zh: String::from("自动化台阵监测触发"),
    }
}

fn contains_standalone_ident(source: &str, ident: &str) -> bool {
    let bytes = source.as_bytes();
    let target = ident.as_bytes();
    if target.is_empty() || target.len() > bytes.len() {
        return false;
    }
    for idx in 0..=bytes.len() - target.len() {
        if &bytes[idx..idx + target.len()] == target {
            let prev_is_ident =
                idx > 0 && (bytes[idx - 1].is_ascii_alphanumeric() || bytes[idx - 1] == b'_');
            let next_idx = idx + target.len();
            let next_is_ident = next_idx < bytes.len()
                && (bytes[next_idx].is_ascii_alphanumeric() || bytes[next_idx] == b'_');
            if !prev_is_ident && !next_is_ident {
                return true;
            }
        }
    }
    false
}

#[test]
fn five_cryo_event_categories_classification() -> Result<(), PolarHazardLedgerError> {
    let thresholds = CryoHazardThresholds::default();

    let icequake = build_observation(ObsSpec {
        event_id: 1,
        dominant_freq_hz: 35.0,
        duration_s: 1.2,
        sta_lta_peak: 4.8,
        spectral_flatness: 0.72,
        radiated_energy_log10_j: 5.2,
        permafrost_ae_rate_per_min: 1.0,
        active_layer_temp_c: -12.0,
        snr_db: 14.0,
    });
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

    let calving = build_observation(ObsSpec {
        event_id: 2,
        dominant_freq_hz: 4.5,
        duration_s: 42.0,
        sta_lta_peak: 2.2,
        spectral_flatness: 0.55,
        radiated_energy_log10_j: 8.6,
        permafrost_ae_rate_per_min: 0.0,
        active_layer_temp_c: -8.0,
        snr_db: 18.0,
    });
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

    let tremor = build_observation(ObsSpec {
        event_id: 3,
        dominant_freq_hz: 5.0,
        duration_s: 95.0,
        sta_lta_peak: 1.8,
        spectral_flatness: 0.22,
        radiated_energy_log10_j: 6.2,
        permafrost_ae_rate_per_min: 0.0,
        active_layer_temp_c: -5.0,
        snr_db: 16.0,
    });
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

    let thaw_slump = build_observation(ObsSpec {
        event_id: 4,
        dominant_freq_hz: 165.0,
        duration_s: 18.0,
        sta_lta_peak: 1.9,
        spectral_flatness: 0.68,
        radiated_energy_log10_j: 4.5,
        permafrost_ae_rate_per_min: 24.0,
        active_layer_temp_c: 0.4,
        snr_db: 12.0,
    });
    let eval_thaw = classify_and_assess_cryo_event(&thaw_slump, &thresholds)?;
    assert_eq!(eval_thaw.category, CryoEventCategory::PermafrostThawSlumpAe);
    assert_eq!(
        eval_thaw.severity,
        PolarHazardSeverity::ThawAccelerationWatch
    );
    assert_eq!(eval_thaw.response_window_min, 180);

    let glof = build_observation(ObsSpec {
        event_id: 5,
        dominant_freq_hz: 4.0,
        duration_s: 120.0,
        sta_lta_peak: 5.5,
        spectral_flatness: 0.18,
        radiated_energy_log10_j: 8.9,
        permafrost_ae_rate_per_min: 0.0,
        active_layer_temp_c: -2.0,
        snr_db: 22.0,
    });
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

    let quiet = build_observation(ObsSpec {
        event_id: 6,
        dominant_freq_hz: 55.0,
        duration_s: 12.0,
        sta_lta_peak: 1.2,
        spectral_flatness: 0.80,
        radiated_energy_log10_j: 3.0,
        permafrost_ae_rate_per_min: 2.0,
        active_layer_temp_c: -14.0,
        snr_db: 10.0,
    });
    let eval_quiet = classify_and_assess_cryo_event(&quiet, &thresholds)?;
    assert_eq!(eval_quiet.category, CryoEventCategory::BackgroundIceNoise);
    assert_eq!(eval_quiet.severity, PolarHazardSeverity::RoutineObservation);
    assert_eq!(eval_quiet.response_window_min, 720);

    Ok(())
}

#[test]
fn low_snr_weather_noise_filter() -> Result<(), PolarHazardLedgerError> {
    let thresholds = CryoHazardThresholds::default();
    let noisy_glof = build_observation(ObsSpec {
        event_id: 10,
        dominant_freq_hz: 4.0,
        duration_s: 120.0,
        sta_lta_peak: 8.0,
        spectral_flatness: 0.12,
        radiated_energy_log10_j: 9.5,
        permafrost_ae_rate_per_min: 30.0,
        active_layer_temp_c: 1.0,
        snr_db: 5.99,
    });
    let eval = classify_and_assess_cryo_event(&noisy_glof, &thresholds)?;
    assert_eq!(eval.category, CryoEventCategory::BackgroundIceNoise);
    assert_eq!(eval.severity, PolarHazardSeverity::RoutineObservation);
    assert_eq!(eval.response_window_min, 720);
    assert!(eval.verdict_zh.contains("信噪比"));
    Ok(())
}

#[test]
fn glof_precursor_emergency_escalation() -> Result<(), PolarHazardLedgerError> {
    let thresholds = CryoHazardThresholds::default();
    let precursor = build_observation(ObsSpec {
        event_id: 99,
        dominant_freq_hz: 6.5,
        duration_s: 45.0,
        sta_lta_peak: 3.5,
        spectral_flatness: 0.35,
        radiated_energy_log10_j: 7.5,
        permafrost_ae_rate_per_min: 0.0,
        active_layer_temp_c: -3.0,
        snr_db: 12.0,
    });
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
    assert!(eval.verdict_zh.contains("紧急避险"));
    Ok(())
}

#[test]
fn invalid_threshold_rejection() {
    let base = CryoHazardThresholds::default();
    assert!(validate_cryo_thresholds(&base).is_ok());

    let mut bad = base;
    bad.icequake_sta_lta_min = 1.0;
    assert_eq!(
        validate_cryo_thresholds(&bad),
        Err(PolarHazardLedgerError::InvalidThreshold)
    );

    bad = base;
    bad.calving_duration_min_s = 0.0;
    assert_eq!(
        validate_cryo_thresholds(&bad),
        Err(PolarHazardLedgerError::InvalidThreshold)
    );

    bad = base;
    bad.calving_energy_log10_min = f64::NAN;
    assert_eq!(
        validate_cryo_thresholds(&bad),
        Err(PolarHazardLedgerError::InvalidThreshold)
    );

    bad = base;
    bad.tremor_flatness_max = 1.2;
    assert_eq!(
        validate_cryo_thresholds(&bad),
        Err(PolarHazardLedgerError::InvalidThreshold)
    );

    bad = base;
    bad.tremor_duration_min_s = -5.0;
    assert_eq!(
        validate_cryo_thresholds(&bad),
        Err(PolarHazardLedgerError::InvalidThreshold)
    );

    bad = base;
    bad.permafrost_ae_rate_per_min = 0.0;
    assert_eq!(
        validate_cryo_thresholds(&bad),
        Err(PolarHazardLedgerError::InvalidThreshold)
    );

    bad = base;
    bad.permafrost_thaw_temp_c = 15.0;
    assert_eq!(
        validate_cryo_thresholds(&bad),
        Err(PolarHazardLedgerError::InvalidThreshold)
    );

    bad = base;
    bad.min_snr_db = -1.0;
    assert_eq!(
        validate_cryo_thresholds(&bad),
        Err(PolarHazardLedgerError::InvalidThreshold)
    );
}

#[test]
fn invalid_observation_metrics_and_ledger_bounds() {
    let thresholds = CryoHazardThresholds::default();
    let bad_freq = build_observation(ObsSpec {
        event_id: 1,
        dominant_freq_hz: -1.0,
        duration_s: 10.0,
        sta_lta_peak: 2.0,
        spectral_flatness: 0.5,
        radiated_energy_log10_j: 5.0,
        permafrost_ae_rate_per_min: 0.0,
        active_layer_temp_c: -5.0,
        snr_db: 10.0,
    });
    assert_eq!(
        classify_and_assess_cryo_event(&bad_freq, &thresholds),
        Err(PolarHazardLedgerError::InvalidObservationMetric)
    );

    let bad_flatness = build_observation(ObsSpec {
        event_id: 2,
        dominant_freq_hz: 10.0,
        duration_s: 10.0,
        sta_lta_peak: 2.0,
        spectral_flatness: 1.5,
        radiated_energy_log10_j: 5.0,
        permafrost_ae_rate_per_min: 0.0,
        active_layer_temp_c: -5.0,
        snr_db: 10.0,
    });
    assert_eq!(
        classify_and_assess_cryo_event(&bad_flatness, &thresholds),
        Err(PolarHazardLedgerError::InvalidObservationMetric)
    );

    let bad_nan = build_observation(ObsSpec {
        event_id: 3,
        dominant_freq_hz: 10.0,
        duration_s: f64::NAN,
        sta_lta_peak: 2.0,
        spectral_flatness: 0.5,
        radiated_energy_log10_j: 5.0,
        permafrost_ae_rate_per_min: 0.0,
        active_layer_temp_c: -5.0,
        snr_db: 10.0,
    });
    assert_eq!(
        classify_and_assess_cryo_event(&bad_nan, &thresholds),
        Err(PolarHazardLedgerError::InvalidObservationMetric)
    );

    let mut empty_season = PolarCryoHazardLedgerModel::default_polar_ledger();
    empty_season.expedition_season_code = String::from("   ");
    assert_eq!(
        empty_season.validate(),
        Err(PolarHazardLedgerError::EmptySeasonCode)
    );

    let mut overflow = PolarCryoHazardLedgerModel::default_polar_ledger();
    for idx in 0..=MAX_CRYO_HAZARD_EVENTS {
        let id = idx as u64 + 1;
        overflow.events.insert(
            id,
            build_observation(ObsSpec {
                event_id: id,
                dominant_freq_hz: 35.0,
                duration_s: 1.0,
                sta_lta_peak: 4.0,
                spectral_flatness: 0.5,
                radiated_energy_log10_j: 5.0,
                permafrost_ae_rate_per_min: 0.0,
                active_layer_temp_c: -10.0,
                snr_db: 12.0,
            }),
        );
    }
    assert_eq!(
        overflow.validate(),
        Err(PolarHazardLedgerError::EventCapacityExceeded)
    );
}

#[test]
fn csv_export_utf8_headers_and_alignment() -> Result<(), PolarHazardLedgerError> {
    let mut model = PolarCryoHazardLedgerModel::default_polar_ledger();
    model.events.insert(
        1,
        build_observation(ObsSpec {
            event_id: 1,
            dominant_freq_hz: 35.0,
            duration_s: 1.2,
            sta_lta_peak: 4.8,
            spectral_flatness: 0.72,
            radiated_energy_log10_j: 5.2,
            permafrost_ae_rate_per_min: 1.0,
            active_layer_temp_c: -12.0,
            snr_db: 14.0,
        }),
    );
    model.events.insert(
        2,
        build_observation(ObsSpec {
            event_id: 2,
            dominant_freq_hz: 4.5,
            duration_s: 42.0,
            sta_lta_peak: 2.2,
            spectral_flatness: 0.55,
            radiated_energy_log10_j: 8.6,
            permafrost_ae_rate_per_min: 0.0,
            active_layer_temp_c: -8.0,
            snr_db: 18.0,
        }),
    );
    model.events.insert(
        3,
        build_observation(ObsSpec {
            event_id: 3,
            dominant_freq_hz: 5.0,
            duration_s: 95.0,
            sta_lta_peak: 1.8,
            spectral_flatness: 0.22,
            radiated_energy_log10_j: 6.2,
            permafrost_ae_rate_per_min: 0.0,
            active_layer_temp_c: -5.0,
            snr_db: 16.0,
        }),
    );
    model.events.insert(
        4,
        build_observation(ObsSpec {
            event_id: 4,
            dominant_freq_hz: 165.0,
            duration_s: 18.0,
            sta_lta_peak: 1.9,
            spectral_flatness: 0.68,
            radiated_energy_log10_j: 4.5,
            permafrost_ae_rate_per_min: 24.0,
            active_layer_temp_c: 0.4,
            snr_db: 12.0,
        }),
    );
    model.events.insert(
        5,
        build_observation(ObsSpec {
            event_id: 5,
            dominant_freq_hz: 4.0,
            duration_s: 120.0,
            sta_lta_peak: 5.5,
            spectral_flatness: 0.18,
            radiated_energy_log10_j: 8.9,
            permafrost_ae_rate_per_min: 0.0,
            active_layer_temp_c: -2.0,
            snr_db: 22.0,
        }),
    );

    let csv = export_polar_hazard_csv(&model)?;
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 6);
    assert_eq!(
        lines[0],
        "事件编号,监测台站,事件类别,主频_赫兹,持续时长_秒,短长窗比峰值,谱平坦度,辐射能对数,冻土温度_摄氏度,响应时限_分,预警等级"
    );
    for line in &lines {
        assert_eq!(line.split(',').count(), 11);
    }
    assert!(lines[1].contains("冰裂脉冲"));
    assert!(lines[2].contains("冰川崩解"));
    assert!(lines[3].contains("冰下水道震颤"));
    assert!(lines[4].contains("冻土融沉微裂"));
    assert!(lines[5].contains("冰湖溃决前兆"));
    assert!(lines[5].contains("紧急避险"));
    Ok(())
}

#[test]
fn fnv1a_64_codec_roundtrip_and_tamper() -> Result<(), PolarHazardLedgerError> {
    assert_eq!(POLAR_HAZARD_EXTRA_KEY, "polar_cryo_hazard_ledger_model_v1");
    assert_eq!(POLAR_HAZARD_SCHEMA_VERSION, 1);
    assert_eq!(fnv1a_64(b"cryo"), fnv1a_64(b"cryo"));

    let mut model = PolarCryoHazardLedgerModel {
        schema_version: POLAR_HAZARD_SCHEMA_VERSION,
        expedition_season_code: String::from("南极越冬第四十一季"),
        standard: PolarMonitoringStandard::GaphazGlacierOutburstGuide,
        thresholds: CryoHazardThresholds::default(),
        events: BTreeMap::new(),
        checksum_fnv1a_64: 0,
    };
    model.events.insert(
        42,
        build_observation(ObsSpec {
            event_id: 42,
            dominant_freq_hz: 4.0,
            duration_s: 120.0,
            sta_lta_peak: 5.5,
            spectral_flatness: 0.18,
            radiated_energy_log10_j: 8.9,
            permafrost_ae_rate_per_min: 0.0,
            active_layer_temp_c: -2.0,
            snr_db: 22.0,
        }),
    );
    let digest = model.recompute_checksum()?;
    assert_ne!(digest, 0);
    model.verify_checksum()?;

    let encoded = model.to_extra_field_json()?;
    let decoded = PolarCryoHazardLedgerModel::from_extra_field_json(&encoded)?;
    assert_eq!(decoded, model);

    let tampered = encoded.replace("南极越冬第四十一季", "南极越冬第四十二季");
    assert_ne!(tampered, encoded);
    let err = PolarCryoHazardLedgerModel::from_extra_field_json(&tampered);
    assert!(matches!(
        err,
        Err(PolarHazardLedgerError::ChecksumMismatch { .. })
    ));
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("polar_cryo_hazard_ledger_model");
    let entries = fs::read_dir(&dir).map_err(|err| err.to_string())?;

    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let kw_unsafe = ["un", "safe"].concat();
    let kw_extern = ["ex", "tern"].concat();
    let kw_transmute = ["trans", "mute"].concat();
    let kw_hashmap = ["Hash", "Map"].concat();
    let kw_hashset = ["Hash", "Set"].concat();
    let kw_unwrap = ["un", "wrap("].concat();
    let kw_expect = ["ex", "pect("].concat();
    let kw_panic = ["pan", "ic!"].concat();
    let kw_todo = ["to", "do!"].concat();
    let kw_unimpl = ["unimple", "mented!"].concat();
    let kw_rgba = ["Draw2dColor::", "Rgba"].concat();
    let kw_gen = ["g", "en"].concat();

    let banned = [
        slash_slash,
        slash_star,
        star_slash,
        kw_unsafe,
        kw_extern,
        kw_transmute,
        kw_hashmap,
        kw_hashset,
        kw_unwrap,
        kw_expect,
        kw_panic,
        kw_todo,
        kw_unimpl,
        kw_rgba,
    ];

    let mut file_count = 0usize;
    for entry_res in entries {
        let entry = entry_res.map_err(|err| err.to_string())?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        file_count += 1;
        let content = fs::read_to_string(&path).map_err(|err| err.to_string())?;
        for token in &banned {
            assert!(
                !content.contains(token),
                "文件 {:?} 包含禁用词条 {}",
                path,
                token
            );
        }
        assert!(
            !contains_standalone_ident(&content, &kw_gen),
            "文件 {:?} 包含禁用保留字 {}",
            path,
            kw_gen
        );
    }
    assert_eq!(file_count, 5);
    Ok(())
}
